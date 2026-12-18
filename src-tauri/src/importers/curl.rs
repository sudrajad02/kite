use std::collections::BTreeMap;

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use url::Url;
use uuid::Uuid;

use crate::engines::http::build_url_with_params;
use crate::engines::template::TemplateContext;
use crate::error::KiteError;
use crate::models::common::{
    ApiKeyLocation, AuthConfig, BodyConfig, KeyValue, MultipartField, MultipartFieldKind,
    RequestKind,
};
use crate::models::http::HttpRequestSpec;
use crate::models::importer::CodeExportResult;
use crate::models::workspace::{HttpRequestData, RequestDocument};

/// Tokenizes a shell-formatted cURL command handling quotes, escapes, and line continuations.
pub fn tokenize_curl(input: &str) -> Result<Vec<String>, KiteError> {
    let normalized = input.replace("\\\r\n", " ").replace("\\\n", " ");
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut in_token = false;
    let mut chars = normalized.chars().peekable();

    enum QuoteState {
        None,
        Single,
        Double,
    }
    let mut quote = QuoteState::None;

    while let Some(ch) = chars.next() {
        match quote {
            QuoteState::None => match ch {
                c if c.is_whitespace() => {
                    if in_token {
                        tokens.push(std::mem::take(&mut current));
                        in_token = false;
                    }
                }
                '\'' => {
                    quote = QuoteState::Single;
                    in_token = true;
                }
                '"' => {
                    quote = QuoteState::Double;
                    in_token = true;
                }
                '$' if chars.peek() == Some(&'\'') => {
                    chars.next();
                    quote = QuoteState::Single;
                    in_token = true;
                }
                '\\' => {
                    in_token = true;
                    if let Some(next_ch) = chars.next() {
                        current.push(next_ch);
                    }
                }
                _ => {
                    in_token = true;
                    current.push(ch);
                }
            },
            QuoteState::Single => {
                if ch == '\'' {
                    quote = QuoteState::None;
                } else {
                    current.push(ch);
                }
            }
            QuoteState::Double => match ch {
                '"' => {
                    quote = QuoteState::None;
                }
                '\\' => {
                    if let Some(&next_ch) = chars.peek() {
                        if matches!(next_ch, '"' | '\\' | '$' | '`') {
                            chars.next();
                            current.push(next_ch);
                        } else {
                            current.push('\\');
                        }
                    } else {
                        current.push('\\');
                    }
                }
                _ => current.push(ch),
            },
        }
    }

    if !matches!(quote, QuoteState::None) {
        return Err(KiteError::InvalidRequest(
            "Unterminated quote in cURL command".to_string(),
        ));
    }

    if in_token {
        tokens.push(current);
    }

    Ok(tokens)
}

fn take_opt_val(tokens: &[String], idx: &mut usize, flag: &str) -> Result<String, KiteError> {
    if *idx + 1 >= tokens.len() {
        return Err(KiteError::InvalidRequest(format!(
            "Missing value after cURL flag '{flag}'"
        )));
    }
    *idx += 1;
    Ok(tokens[*idx].clone())
}

fn split_inline_flag<'a>(tok: &'a str, prefix: &str) -> Option<&'a str> {
    tok.strip_prefix(prefix).filter(|rest| !rest.is_empty())
}

/// Parses a `curl ...` command string into a Kite `RequestDocument`.
pub fn parse_curl(input: &str) -> Result<RequestDocument, KiteError> {
    let tokens = tokenize_curl(input)?;
    if tokens.is_empty() {
        return Err(KiteError::InvalidRequest(
            "cURL input cannot be empty".to_string(),
        ));
    }

    let mut idx = 0usize;
    if tokens[0].eq_ignore_ascii_case("curl") {
        idx = 1;
    } else if !tokens[0].starts_with('-') && !tokens[0].contains("://") {
        return Err(KiteError::InvalidRequest(
            "Input does not look like a cURL command".to_string(),
        ));
    }

    let mut explicit_method: Option<String> = None;
    let mut raw_url: Option<String> = None;
    let mut headers: Vec<KeyValue> = Vec::new();
    let mut auth = AuthConfig::None;
    let mut raw_data_parts: Vec<String> = Vec::new();
    let mut urlencoded_parts: Vec<String> = Vec::new();
    let mut form_fields: Vec<MultipartField> = Vec::new();
    let mut binary_file: Option<String> = None;
    let mut force_get = false;
    let mut verify_tls = true;
    let mut follow_redirects = false;
    let mut timeout_ms = 30_000u64;

    while idx < tokens.len() {
        let tok = &tokens[idx];

        if tok == "-X" || tok == "--request" {
            let m = take_opt_val(&tokens, &mut idx, tok)?;
            explicit_method = Some(m.trim().to_ascii_uppercase());
        } else if let Some(val) = tok.strip_prefix("--request=") {
            explicit_method = Some(val.trim().to_ascii_uppercase());
        } else if let Some(val) = split_inline_flag(tok, "-X") {
            explicit_method = Some(val.trim().to_ascii_uppercase());
        } else if tok == "--url" {
            raw_url = Some(take_opt_val(&tokens, &mut idx, tok)?);
        } else if let Some(val) = tok.strip_prefix("--url=") {
            raw_url = Some(val.to_string());
        } else if tok == "-H" || tok == "--header" {
            let h = take_opt_val(&tokens, &mut idx, tok)?;
            push_parsed_header(&h, &mut headers, &mut auth);
        } else if let Some(val) = tok.strip_prefix("--header=") {
            push_parsed_header(val, &mut headers, &mut auth);
        } else if tok == "-A" || tok == "--user-agent" {
            let ua = take_opt_val(&tokens, &mut idx, tok)?;
            headers.push(KeyValue {
                id: Uuid::new_v4().to_string(),
                key: "User-Agent".to_string(),
                value: ua,
                enabled: true,
            });
        } else if tok == "-b" || tok == "--cookie" {
            let cookie = take_opt_val(&tokens, &mut idx, tok)?;
            headers.push(KeyValue {
                id: Uuid::new_v4().to_string(),
                key: "Cookie".to_string(),
                value: cookie,
                enabled: true,
            });
        } else if tok == "-e" || tok == "--referer" {
            let referer = take_opt_val(&tokens, &mut idx, tok)?;
            headers.push(KeyValue {
                id: Uuid::new_v4().to_string(),
                key: "Referer".to_string(),
                value: referer,
                enabled: true,
            });
        } else if tok == "-u" || tok == "--user" {
            let creds = take_opt_val(&tokens, &mut idx, tok)?;
            let (user, pass) = creds.split_once(':').unwrap_or((creds.as_str(), ""));
            auth = AuthConfig::Basic {
                username: user.to_string(),
                password: pass.to_string(),
            };
        } else if matches!(
            tok.as_str(),
            "-d" | "--data" | "--data-raw" | "--data-ascii"
        ) {
            let d = take_opt_val(&tokens, &mut idx, tok)?;
            raw_data_parts.push(d);
        } else if let Some(val) = tok
            .strip_prefix("--data=")
            .or_else(|| tok.strip_prefix("--data-raw="))
        {
            raw_data_parts.push(val.to_string());
        } else if tok == "--data-binary" {
            let d = take_opt_val(&tokens, &mut idx, tok)?;
            if let Some(file) = d.strip_prefix('@') {
                binary_file = Some(file.to_string());
            } else {
                raw_data_parts.push(d);
            }
        } else if tok == "--data-urlencode" {
            let d = take_opt_val(&tokens, &mut idx, tok)?;
            urlencoded_parts.push(d);
        } else if tok == "-F" || tok == "--form" {
            let f = take_opt_val(&tokens, &mut idx, tok)?;
            if let Some(field) = parse_curl_form_field(&f) {
                form_fields.push(field);
            }
        } else if tok == "-G" || tok == "--get" {
            force_get = true;
        } else if tok == "-k" || tok == "--insecure" {
            verify_tls = false;
        } else if tok == "-L" || tok == "--location" {
            follow_redirects = true;
        } else if tok == "-m" || tok == "--max-time" {
            let secs_str = take_opt_val(&tokens, &mut idx, tok)?;
            if let Ok(secs) = secs_str.trim().parse::<f64>() {
                if secs > 0.0 {
                    timeout_ms = (secs * 1000.0) as u64;
                }
            }
        } else if matches!(
            tok.as_str(),
            "-x" | "--proxy"
                | "-o"
                | "--output"
                | "--connect-timeout"
                | "--compressed"
                | "-s"
                | "--silent"
                | "-v"
                | "--verbose"
                | "-i"
                | "--include"
                | "-L"
        ) {
            if matches!(
                tok.as_str(),
                "-x" | "--proxy" | "-o" | "--output" | "--connect-timeout"
            ) {
                let _ = take_opt_val(&tokens, &mut idx, tok)?;
            }
        } else if !tok.starts_with('-') && raw_url.is_none() {
            raw_url = Some(tok.clone());
        }

        idx += 1;
    }

    let raw_url = raw_url
        .ok_or_else(|| KiteError::InvalidRequest("No URL found in cURL command".to_string()))?;

    let normalized_url = if raw_url.contains("://") || raw_url.starts_with("{{") {
        raw_url
    } else {
        format!("https://{raw_url}")
    };

    let (clean_url, mut params) = extract_query_params(&normalized_url);

    let has_body_input = !raw_data_parts.is_empty()
        || !urlencoded_parts.is_empty()
        || !form_fields.is_empty()
        || binary_file.is_some();

    let method = if force_get {
        "GET".to_string()
    } else if let Some(m) = explicit_method {
        m
    } else if has_body_input {
        "POST".to_string()
    } else {
        "GET".to_string()
    };

    let body = if force_get {
        for part in raw_data_parts.into_iter().chain(urlencoded_parts) {
            append_kv_from_form_str(&part, &mut params);
        }
        BodyConfig::None
    } else if let Some(file_path) = binary_file {
        BodyConfig::Binary { file_path }
    } else if !form_fields.is_empty() {
        BodyConfig::Multipart {
            fields: form_fields,
        }
    } else if !urlencoded_parts.is_empty() {
        let mut fields = Vec::new();
        for part in urlencoded_parts {
            append_kv_from_form_str(&part, &mut fields);
        }
        BodyConfig::FormUrlEncoded { fields }
    } else if !raw_data_parts.is_empty() {
        let joined = raw_data_parts.join("&");
        classify_raw_body(joined, &headers)
    } else {
        BodyConfig::None
    };

    let display_name = derive_name_from_url(&method, &clean_url);

    Ok(RequestDocument {
        version: 1,
        kind: RequestKind::Http,
        name: display_name,
        http: Some(HttpRequestData {
            method,
            url: clean_url,
            params,
            headers,
            auth,
            body,
            timeout_ms,
            verify_tls,
            follow_redirects,
            use_cookie_jar: true,
        }),
        sse: None,
        ws: None,
        scripts: None,
        examples: Vec::new(),
    })
}

fn push_parsed_header(raw: &str, headers: &mut Vec<KeyValue>, auth: &mut AuthConfig) {
    let Some((k, v)) = raw.split_once(':') else {
        return;
    };
    let key = k.trim();
    let val = v.trim();
    if key.is_empty() {
        return;
    }

    if key.eq_ignore_ascii_case("authorization") && matches!(auth, AuthConfig::None) {
        if let Some(token) = val
            .strip_prefix("Bearer ")
            .or_else(|| val.strip_prefix("bearer "))
        {
            *auth = AuthConfig::Bearer {
                token: token.trim().to_string(),
            };
            return;
        }
        if let Some(b64) = val
            .strip_prefix("Basic ")
            .or_else(|| val.strip_prefix("basic "))
        {
            if let Ok(decoded) = BASE64_STANDARD.decode(b64.trim()) {
                let text = String::from_utf8_lossy(&decoded);
                if let Some((u, p)) = text.split_once(':') {
                    *auth = AuthConfig::Basic {
                        username: u.to_string(),
                        password: p.to_string(),
                    };
                    return;
                }
            }
        }
    }

    headers.push(KeyValue {
        id: Uuid::new_v4().to_string(),
        key: key.to_string(),
        value: val.to_string(),
        enabled: true,
    });
}

fn parse_curl_form_field(raw: &str) -> Option<MultipartField> {
    let (key, val) = raw.split_once('=')?;
    let key = key.trim();
    if key.is_empty() {
        return None;
    }
    let val = val.trim();
    if let Some(file_spec) = val.strip_prefix('@') {
        let (path, content_type) = match file_spec.split_once(";type=") {
            Some((p, ct)) => (p.trim(), Some(ct.trim().to_string())),
            None => (file_spec.trim(), None),
        };
        Some(MultipartField {
            id: Uuid::new_v4().to_string(),
            key: key.to_string(),
            value: String::new(),
            kind: MultipartFieldKind::File,
            file_path: Some(path.to_string()),
            content_type,
            enabled: true,
        })
    } else {
        Some(MultipartField {
            id: Uuid::new_v4().to_string(),
            key: key.to_string(),
            value: val.to_string(),
            kind: MultipartFieldKind::Text,
            file_path: None,
            content_type: None,
            enabled: true,
        })
    }
}

fn extract_query_params(raw_url: &str) -> (String, Vec<KeyValue>) {
    if let Ok(mut parsed) = Url::parse(raw_url) {
        let params: Vec<KeyValue> = parsed
            .query_pairs()
            .map(|(k, v)| KeyValue {
                id: Uuid::new_v4().to_string(),
                key: k.into_owned(),
                value: v.into_owned(),
                enabled: true,
            })
            .collect();
        parsed.set_query(None);
        return (parsed.to_string(), params);
    }

    if let Some((base, query)) = raw_url.split_once('?') {
        let mut params = Vec::new();
        for pair in query.split('&') {
            if pair.is_empty() {
                continue;
            }
            let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
            params.push(KeyValue {
                id: Uuid::new_v4().to_string(),
                key: k.to_string(),
                value: v.to_string(),
                enabled: true,
            });
        }
        return (base.to_string(), params);
    }

    (raw_url.to_string(), Vec::new())
}

fn append_kv_from_form_str(raw: &str, out: &mut Vec<KeyValue>) {
    for pair in raw.split('&') {
        if pair.is_empty() {
            continue;
        }
        let (k, v) = pair.split_once('=').unwrap_or((pair, ""));
        out.push(KeyValue {
            id: Uuid::new_v4().to_string(),
            key: k.to_string(),
            value: v.to_string(),
            enabled: true,
        });
    }
}

fn classify_raw_body(joined: String, headers: &[KeyValue]) -> BodyConfig {
    let ct = headers
        .iter()
        .find(|h| h.enabled && h.key.eq_ignore_ascii_case("content-type"))
        .map(|h| h.value.to_ascii_lowercase())
        .unwrap_or_default();

    if ct.contains("application/x-www-form-urlencoded") {
        let mut fields = Vec::new();
        append_kv_from_form_str(&joined, &mut fields);
        return BodyConfig::FormUrlEncoded { fields };
    }

    let trimmed = joined.trim_start();
    if (ct.contains("json") || trimmed.starts_with('{') || trimmed.starts_with('['))
        && (serde_json::from_str::<serde_json::Value>(&joined).is_ok() || ct.contains("json"))
    {
        return BodyConfig::Json { content: joined };
    }

    BodyConfig::Raw {
        content: joined,
        content_type: if ct.is_empty() {
            "text/plain".to_string()
        } else {
            ct
        },
    }
}

fn derive_name_from_url(method: &str, clean_url: &str) -> String {
    if let Ok(parsed) = Url::parse(clean_url) {
        let path = parsed.path().trim_matches('/');
        if !path.is_empty() {
            return format!("{method} /{path}");
        }
        if let Some(host) = parsed.host_str() {
            return format!("{method} {host}");
        }
    }
    format!("{method} {clean_url}")
}

fn shell_quote(s: &str) -> String {
    if s.is_empty() {
        return "''".to_string();
    }
    let escaped = s.replace('\'', "'\\''");
    format!("'{escaped}'")
}

fn build_export_url(spec: &HttpRequestSpec) -> String {
    if let Ok(u) = build_url_with_params(&spec.url, &spec.params, &spec.auth) {
        return u.to_string();
    }
    let mut query_parts: Vec<String> = spec
        .params
        .iter()
        .filter(|p| p.enabled && !p.key.trim().is_empty())
        .map(|p| format!("{}={}", p.key.trim(), p.value))
        .collect();
    if let AuthConfig::ApiKey {
        key,
        value,
        add_to: ApiKeyLocation::Query,
    } = &spec.auth
    {
        if !key.trim().is_empty() {
            query_parts.push(format!("{}={}", key.trim(), value));
        }
    }
    if query_parts.is_empty() {
        spec.url.trim().to_string()
    } else if spec.url.contains('?') {
        format!("{}&{}", spec.url.trim(), query_parts.join("&"))
    } else {
        format!("{}?{}", spec.url.trim(), query_parts.join("&"))
    }
}

fn collect_export_headers(spec: &HttpRequestSpec) -> Vec<(String, String)> {
    let mut out: Vec<(String, String)> = spec
        .headers
        .iter()
        .filter(|h| h.enabled && !h.key.trim().is_empty())
        .map(|h| (h.key.trim().to_string(), h.value.clone()))
        .collect();

    let has_auth_hdr = out
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("authorization"));

    match &spec.auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } if !token.is_empty() && !has_auth_hdr => {
            out.push(("Authorization".to_string(), format!("Bearer {token}")));
        }
        AuthConfig::Basic { username, password } if !has_auth_hdr => {
            let enc = BASE64_STANDARD.encode(format!("{username}:{password}"));
            out.push(("Authorization".to_string(), format!("Basic {enc}")));
        }
        AuthConfig::ApiKey {
            key,
            value,
            add_to: ApiKeyLocation::Header,
        } if !key.trim().is_empty() => {
            out.push((key.trim().to_string(), value.clone()));
        }
        _ => {}
    }

    let has_ct = out
        .iter()
        .any(|(k, _)| k.eq_ignore_ascii_case("content-type"));
    if !has_ct {
        match &spec.body {
            BodyConfig::Json { .. } => {
                out.push(("Content-Type".to_string(), "application/json".to_string()));
            }
            BodyConfig::Raw { content_type, .. } if !content_type.trim().is_empty() => {
                out.push(("Content-Type".to_string(), content_type.trim().to_string()));
            }
            BodyConfig::FormUrlEncoded { .. } => {
                out.push((
                    "Content-Type".to_string(),
                    "application/x-www-form-urlencoded".to_string(),
                ));
            }
            _ => {}
        }
    }

    out
}

/// Generates a shell-safe `curl` command from an `HttpRequestSpec`, redacting any active secrets.
pub fn generate_curl(spec: &HttpRequestSpec, redactor: &TemplateContext) -> CodeExportResult {
    let method = spec.method.trim().to_ascii_uppercase();
    let method = if method.is_empty() {
        "GET".to_string()
    } else {
        method
    };
    let url = build_export_url(spec);
    let headers = collect_export_headers(spec);

    let mut lines = vec![format!("curl -X {method} {}", shell_quote(&url))];
    if !spec.verify_tls {
        lines.push("  -k".to_string());
    }
    if spec.follow_redirects {
        lines.push("  -L".to_string());
    }
    for (k, v) in headers {
        lines.push(format!("  -H {}", shell_quote(&format!("{k}: {v}"))));
    }

    match &spec.body {
        BodyConfig::None => {}
        BodyConfig::Json { content } | BodyConfig::Raw { content, .. } => {
            lines.push(format!("  -d {}", shell_quote(content)));
        }
        BodyConfig::FormUrlEncoded { fields } => {
            for f in fields {
                if f.enabled && !f.key.trim().is_empty() {
                    lines.push(format!(
                        "  --data-urlencode {}",
                        shell_quote(&format!("{}={}", f.key.trim(), f.value))
                    ));
                }
            }
        }
        BodyConfig::Multipart { fields } => {
            for f in fields {
                if !f.enabled || f.key.trim().is_empty() {
                    continue;
                }
                match f.kind {
                    MultipartFieldKind::Text => {
                        lines.push(format!(
                            "  -F {}",
                            shell_quote(&format!("{}={}", f.key.trim(), f.value))
                        ));
                    }
                    MultipartFieldKind::File => {
                        let path = f.file_path.as_deref().unwrap_or("/path/to/file");
                        lines.push(format!(
                            "  -F {}",
                            shell_quote(&format!("{}=@{path}", f.key.trim()))
                        ));
                    }
                }
            }
        }
        BodyConfig::Binary { file_path } => {
            lines.push(format!(
                "  --data-binary {}",
                shell_quote(&format!("@{}", file_path.trim()))
            ));
        }
    }

    let raw_code = lines.join(" \\\n");
    let redacted = redactor.redact(&raw_code);
    CodeExportResult {
        redacted_secrets: redacted != raw_code,
        code: redacted,
    }
}

/// Generates a modern JavaScript `fetch()` snippet from an `HttpRequestSpec`, redacting any active secrets.
pub fn generate_fetch(spec: &HttpRequestSpec, redactor: &TemplateContext) -> CodeExportResult {
    let method = spec.method.trim().to_ascii_uppercase();
    let method = if method.is_empty() {
        "GET".to_string()
    } else {
        method
    };
    let url = build_export_url(spec);
    let headers = collect_export_headers(spec);

    let mut header_map = BTreeMap::new();
    for (k, v) in headers {
        header_map.insert(k, v);
    }

    let mut prelude = Vec::new();
    let body_expr: Option<String> = match &spec.body {
        BodyConfig::None => None,
        BodyConfig::Json { content } => {
            if let Ok(parsed) = serde_json::from_str::<serde_json::Value>(content) {
                let pretty =
                    serde_json::to_string_pretty(&parsed).unwrap_or_else(|_| content.clone());
                Some(format!("JSON.stringify({pretty})"))
            } else {
                Some(serde_json::to_string(content).unwrap_or_else(|_| "\"\"".to_string()))
            }
        }
        BodyConfig::Raw { content, .. } => {
            Some(serde_json::to_string(content).unwrap_or_else(|_| "\"\"".to_string()))
        }
        BodyConfig::FormUrlEncoded { fields } => {
            let mut pairs = Vec::new();
            for f in fields {
                if f.enabled && !f.key.trim().is_empty() {
                    pairs.push(format!(
                        "  {}: {}",
                        serde_json::to_string(f.key.trim()).unwrap_or_default(),
                        serde_json::to_string(&f.value).unwrap_or_default()
                    ));
                }
            }
            prelude.push(format!(
                "const params = new URLSearchParams({{\n{}\n}});",
                pairs.join(",\n")
            ));
            Some("params".to_string())
        }
        BodyConfig::Multipart { fields } => {
            prelude.push("const form = new FormData();".to_string());
            for f in fields {
                if !f.enabled || f.key.trim().is_empty() {
                    continue;
                }
                let k = serde_json::to_string(f.key.trim()).unwrap_or_default();
                match f.kind {
                    MultipartFieldKind::Text => {
                        let v = serde_json::to_string(&f.value).unwrap_or_default();
                        prelude.push(format!("form.append({k}, {v});"));
                    }
                    MultipartFieldKind::File => {
                        let p = f.file_path.as_deref().unwrap_or("file.bin");
                        prelude.push(format!("// Attach file: {p}"));
                        prelude.push(format!(
                            "form.append({k}, new Blob([]), {});",
                            serde_json::to_string(p).unwrap_or_default()
                        ));
                    }
                }
            }
            Some("form".to_string())
        }
        BodyConfig::Binary { file_path } => {
            prelude.push(format!("// Binary file payload: {file_path}"));
            Some("new Uint8Array()".to_string())
        }
    };

    let headers_json =
        serde_json::to_string_pretty(&header_map).unwrap_or_else(|_| "{}".to_string());
    let mut opts_lines = vec![format!(
        "  method: {},",
        serde_json::to_string(&method).unwrap_or_default()
    )];
    if !header_map.is_empty() {
        let indented_headers = headers_json.replace('\n', "\n  ");
        opts_lines.push(format!("  headers: {indented_headers},"));
    }
    if let Some(b) = body_expr {
        opts_lines.push(format!("  body: {b},"));
    }

    let url_lit = serde_json::to_string(&url).unwrap_or_else(|_| "\"\"".to_string());
    let mut out = String::new();
    if !prelude.is_empty() {
        out.push_str(&prelude.join("\n"));
        out.push_str("\n\n");
    }
    out.push_str(&format!(
        "const response = await fetch({url_lit}, {{\n{}\n}});\nconst data = await response.text();\nconsole.log(response.status, data);",
        opts_lines.join("\n")
    ));

    let redacted = redactor.redact(&out);
    CodeExportResult {
        redacted_secrets: redacted != out,
        code: redacted,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::common::ProxyConfig;
    use crate::models::environment::{EnvVariable, EnvironmentData};

    #[test]
    fn test_parse_curl_multiline_json_bearer_and_query() {
        let cmd = r#"
        curl -X POST 'https://api.example.com/v1/chat?model=gpt-4o&stream=true' \
          -H 'Authorization: Bearer tok_live_123' \
          -H 'Content-Type: application/json' \
          -H 'X-Trace: abc' \
          -k \
          -L \
          -m 15 \
          -d '{"prompt":"hello"}'
        "#;

        let doc = parse_curl(cmd).expect("parse curl");
        assert_eq!(doc.kind, RequestKind::Http);
        let h = doc.http.expect("http");
        assert_eq!(h.method, "POST");
        assert_eq!(h.url, "https://api.example.com/v1/chat");
        assert_eq!(h.params.len(), 2);
        assert_eq!(h.params[0].key, "model");
        assert_eq!(h.params[0].value, "gpt-4o");
        assert!(!h.verify_tls);
        assert!(h.follow_redirects);
        assert_eq!(h.timeout_ms, 15_000);
        assert_eq!(
            h.auth,
            AuthConfig::Bearer {
                token: "tok_live_123".into()
            }
        );
        assert_eq!(
            h.body,
            BodyConfig::Json {
                content: r#"{"prompt":"hello"}"#.into()
            }
        );
    }

    #[test]
    fn test_parse_curl_form_and_multipart() {
        let cmd_form = r#"curl -F "name=kite" -F "avatar=@/tmp/pic.png;type=image/png" https://up.example.com/upload"#;
        let doc = parse_curl(cmd_form).expect("parse multipart");
        let h = doc.http.expect("http");
        assert_eq!(h.method, "POST");
        match h.body {
            BodyConfig::Multipart { fields } => {
                assert_eq!(fields.len(), 2);
                assert_eq!(fields[0].kind, MultipartFieldKind::Text);
                assert_eq!(fields[1].kind, MultipartFieldKind::File);
                assert_eq!(fields[1].file_path.as_deref(), Some("/tmp/pic.png"));
                assert_eq!(fields[1].content_type.as_deref(), Some("image/png"));
            }
            other => panic!("expected multipart, got {other:?}"),
        }

        let cmd_get = r#"curl -G --data-urlencode "q=rust tauri" https://search.example.com/find"#;
        let doc2 = parse_curl(cmd_get).expect("parse -G");
        let h2 = doc2.http.expect("http2");
        assert_eq!(h2.method, "GET");
        assert_eq!(h2.params[0].key, "q");
        assert_eq!(h2.params[0].value, "rust tauri");
    }

    #[test]
    fn test_generate_curl_and_fetch_with_secret_redaction() {
        let ctx = TemplateContext::from_environment(&EnvironmentData {
            slug: "prod".into(),
            name: "Production".into(),
            variables: vec![EnvVariable {
                id: "1".into(),
                key: "api_key".into(),
                value: "sk_live_SECRET_98765".into(),
                is_secret: true,
            }],
        });

        let spec = HttpRequestSpec {
            request_id: "r1".into(),
            method: "POST".into(),
            url: "https://api.kite.dev/items".into(),
            params: vec![KeyValue {
                id: "p1".into(),
                key: "limit".into(),
                value: "10".into(),
                enabled: true,
            }],
            headers: vec![],
            auth: AuthConfig::Bearer {
                token: "sk_live_SECRET_98765".into(),
            },
            body: BodyConfig::Json {
                content: r#"{"name":"demo"}"#.into(),
            },
            timeout_ms: 10_000,
            verify_tls: true,
            follow_redirects: true,
            proxy: ProxyConfig::None,
            use_cookie_jar: true,
            workspace_root: None,
            env_slug: None,
            scripts: None,
        };

        let curl_out = generate_curl(&spec, &ctx);
        assert!(curl_out.redacted_secrets);
        assert!(!curl_out.code.contains("sk_live_SECRET_98765"));
        assert!(curl_out.code.contains("[REDACTED]"));
        assert!(curl_out
            .code
            .contains("https://api.kite.dev/items?limit=10"));

        let fetch_out = generate_fetch(&spec, &ctx);
        assert!(fetch_out.redacted_secrets);
        assert!(!fetch_out.code.contains("sk_live_SECRET_98765"));
        assert!(fetch_out
            .code
            .contains("fetch(\"https://api.kite.dev/items?limit=10\""));
    }
}
