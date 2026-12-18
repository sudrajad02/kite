use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::STANDARD as BASE64_STANDARD;
use base64::Engine;
use chrono::Utc;
use futures_util::StreamExt;
use reqwest::header::{HeaderMap, HeaderName, HeaderValue};
use reqwest::multipart::{Form, Part};
use reqwest::{Method, Proxy, RequestBuilder};
use tokio::io::AsyncWriteExt;
use tokio::sync::Mutex;
use tokio_util::sync::CancellationToken;
use url::Url;
use uuid::Uuid;

use crate::engines::cookies::{build_cookie_header, parse_set_cookie};
use crate::error::KiteError;
use crate::models::common::{
    ApiKeyLocation, AuthConfig, BodyConfig, HeaderPair, KeyValue, MultipartFieldKind, ProxyConfig,
};
use crate::models::cookie::CookieRecord;
use crate::models::http::{HttpRequestSpec, HttpResponse, HttpTiming};

/// Threshold above which HTTP responses are streamed directly to a temp file (5 MB).
pub const LARGE_RESPONSE_THRESHOLD_BYTES: usize = 5 * 1024 * 1024;

/// Maximum preview payload returned to the UI when a response exceeds the threshold (256 KB).
pub const PREVIEW_BYTES: usize = 256 * 1024;

#[derive(Clone, Default)]
pub struct HttpManager {
    active: Arc<Mutex<HashMap<String, CancellationToken>>>,
}

impl HttpManager {
    pub fn new() -> Self {
        Self::default()
    }

    pub async fn register(&self, request_id: String) -> CancellationToken {
        let token = CancellationToken::new();
        let mut guard = self.active.lock().await;
        if let Some(prev) = guard.insert(request_id, token.clone()) {
            prev.cancel();
        }
        token
    }

    pub async fn unregister(&self, request_id: &str) {
        let mut guard = self.active.lock().await;
        guard.remove(request_id);
    }

    pub async fn cancel(&self, request_id: &str) -> bool {
        let mut guard = self.active.lock().await;
        if let Some(token) = guard.remove(request_id) {
            token.cancel();
            true
        } else {
            false
        }
    }

    pub async fn cancel_all(&self) {
        let mut guard = self.active.lock().await;
        for (_, token) in guard.drain() {
            token.cancel();
        }
    }

    pub async fn execute(
        &self,
        spec: HttpRequestSpec,
        temp_dir: PathBuf,
    ) -> Result<HttpResponse, KiteError> {
        self.execute_with_cookies(spec, temp_dir, Vec::new()).await
    }

    pub async fn execute_with_cookies(
        &self,
        spec: HttpRequestSpec,
        temp_dir: PathBuf,
        jar_cookies: Vec<CookieRecord>,
    ) -> Result<HttpResponse, KiteError> {
        let req_id = spec.request_id.clone();
        let cancel = self.register(req_id.clone()).await;
        let result = execute_http_with_cookies(spec, cancel, temp_dir, jar_cookies).await;
        self.unregister(&req_id).await;
        result
    }
}

pub fn build_reqwest_client(
    timeout_ms: Option<u64>,
    verify_tls: bool,
    follow_redirects: bool,
    proxy: &ProxyConfig,
) -> Result<reqwest::Client, KiteError> {
    let mut builder = reqwest::Client::builder()
        .danger_accept_invalid_certs(!verify_tls)
        .redirect(if follow_redirects {
            reqwest::redirect::Policy::limited(10)
        } else {
            reqwest::redirect::Policy::none()
        });

    if let Some(ms) = timeout_ms {
        if ms > 0 {
            builder = builder.timeout(Duration::from_millis(ms));
        }
    }

    match proxy {
        ProxyConfig::System => {}
        ProxyConfig::None => {
            builder = builder.no_proxy();
        }
        ProxyConfig::Custom { url } => {
            let trimmed = url.trim();
            if trimmed.is_empty() {
                return Err(KiteError::InvalidRequest(
                    "Custom proxy URL cannot be empty".to_string(),
                ));
            }
            let proxy_obj = Proxy::all(trimmed).map_err(|e| {
                KiteError::InvalidRequest(format!("Invalid proxy URL '{trimmed}': {e}"))
            })?;
            builder = builder.proxy(proxy_obj);
        }
    }

    builder
        .build()
        .map_err(|e| KiteError::Network(format!("Failed to construct HTTP client: {e}")))
}

pub fn build_url_with_params(
    raw_url: &str,
    params: &[KeyValue],
    auth: &AuthConfig,
) -> Result<Url, KiteError> {
    let trimmed = raw_url.trim();
    if trimmed.is_empty() {
        return Err(KiteError::InvalidRequest("URL cannot be empty".to_string()));
    }

    let mut url = Url::parse(trimmed)
        .map_err(|e| KiteError::InvalidRequest(format!("Invalid URL '{trimmed}': {e}")))?;

    match url.scheme() {
        "http" | "https" => {}
        other => {
            return Err(KiteError::InvalidRequest(format!(
                "Unsupported URL scheme '{other}' for HTTP request"
            )));
        }
    }

    let has_params = params.iter().any(|p| p.enabled && !p.key.trim().is_empty());
    let has_query_auth = matches!(
        auth,
        AuthConfig::ApiKey {
            key,
            add_to: ApiKeyLocation::Query,
            ..
        } if !key.trim().is_empty()
    );

    if has_params || has_query_auth {
        let mut pairs = url.query_pairs_mut();
        for param in params {
            if param.enabled && !param.key.trim().is_empty() {
                pairs.append_pair(param.key.trim(), &param.value);
            }
        }
        if let AuthConfig::ApiKey {
            key,
            value,
            add_to: ApiKeyLocation::Query,
        } = auth
        {
            if !key.trim().is_empty() {
                pairs.append_pair(key.trim(), value);
            }
        }
    }

    Ok(url)
}

pub fn build_header_map(headers: &[KeyValue], auth: &AuthConfig) -> Result<HeaderMap, KiteError> {
    let mut map = HeaderMap::new();

    for kv in headers {
        if !kv.enabled {
            continue;
        }
        let key_str = kv.key.trim();
        if key_str.is_empty() {
            continue;
        }
        let name = HeaderName::from_bytes(key_str.as_bytes()).map_err(|e| {
            KiteError::InvalidRequest(format!("Invalid header name '{key_str}': {e}"))
        })?;
        let val = HeaderValue::from_str(&kv.value).map_err(|e| {
            KiteError::InvalidRequest(format!("Invalid header value for '{key_str}': {e}"))
        })?;
        map.append(name, val);
    }

    match auth {
        AuthConfig::None => {}
        AuthConfig::Bearer { token } => {
            if !token.is_empty() {
                let val = HeaderValue::from_str(&format!("Bearer {token}")).map_err(|e| {
                    KiteError::InvalidRequest(format!("Invalid Bearer token header: {e}"))
                })?;
                map.insert(reqwest::header::AUTHORIZATION, val);
            }
        }
        AuthConfig::Basic { username, password } => {
            let encoded = BASE64_STANDARD.encode(format!("{username}:{password}"));
            let val = HeaderValue::from_str(&format!("Basic {encoded}")).map_err(|e| {
                KiteError::InvalidRequest(format!("Invalid Basic auth header: {e}"))
            })?;
            map.insert(reqwest::header::AUTHORIZATION, val);
        }
        AuthConfig::ApiKey {
            key,
            value,
            add_to: ApiKeyLocation::Header,
        } => {
            let key_str = key.trim();
            if !key_str.is_empty() {
                let name = HeaderName::from_bytes(key_str.as_bytes()).map_err(|e| {
                    KiteError::InvalidRequest(format!(
                        "Invalid API key header name '{key_str}': {e}"
                    ))
                })?;
                let val = HeaderValue::from_str(value).map_err(|e| {
                    KiteError::InvalidRequest(format!(
                        "Invalid API key header value for '{key_str}': {e}"
                    ))
                })?;
                map.insert(name, val);
            }
        }
        AuthConfig::ApiKey {
            add_to: ApiKeyLocation::Query,
            ..
        } => {}
    }

    Ok(map)
}

pub async fn apply_body(
    mut builder: RequestBuilder,
    body: &BodyConfig,
    headers: &HeaderMap,
) -> Result<RequestBuilder, KiteError> {
    let has_content_type = headers.contains_key(reqwest::header::CONTENT_TYPE);

    match body {
        BodyConfig::None => Ok(builder),
        BodyConfig::Json { content } => {
            if !has_content_type {
                builder = builder.header(reqwest::header::CONTENT_TYPE, "application/json");
            }
            Ok(builder.body(content.clone()))
        }
        BodyConfig::Raw {
            content,
            content_type,
        } => {
            if !has_content_type && !content_type.trim().is_empty() {
                builder = builder.header(reqwest::header::CONTENT_TYPE, content_type.trim());
            }
            Ok(builder.body(content.clone()))
        }
        BodyConfig::FormUrlEncoded { fields } => {
            let pairs: Vec<(&str, &str)> = fields
                .iter()
                .filter(|f| f.enabled && !f.key.trim().is_empty())
                .map(|f| (f.key.trim(), f.value.as_str()))
                .collect();
            Ok(builder.form(&pairs))
        }
        BodyConfig::Multipart { fields } => {
            let mut form = Form::new();
            for field in fields {
                if !field.enabled || field.key.trim().is_empty() {
                    continue;
                }
                let field_name = field.key.trim().to_string();
                match field.kind {
                    MultipartFieldKind::Text => {
                        let mut part = Part::text(field.value.clone());
                        if let Some(ct) = &field.content_type {
                            let ct_trim = ct.trim();
                            if !ct_trim.is_empty() {
                                part = part.mime_str(ct_trim).map_err(|e| {
                                    KiteError::InvalidRequest(format!(
                                        "Invalid MIME type '{ct_trim}' for field '{field_name}': {e}"
                                    ))
                                })?;
                            }
                        }
                        form = form.part(field_name, part);
                    }
                    MultipartFieldKind::File => {
                        let path_str = field
                            .file_path
                            .as_deref()
                            .map(str::trim)
                            .filter(|p| !p.is_empty())
                            .ok_or_else(|| {
                                KiteError::InvalidRequest(format!(
                                    "Multipart file field '{field_name}' is missing a file path"
                                ))
                            })?;
                        let path = PathBuf::from(path_str);
                        let file_bytes = tokio::fs::read(&path).await.map_err(|e| {
                            KiteError::InvalidRequest(format!(
                                "Failed to read multipart file '{path_str}': {e}"
                            ))
                        })?;
                        let file_name = path
                            .file_name()
                            .and_then(|n| n.to_str())
                            .unwrap_or("upload.bin")
                            .to_string();
                        let guessed_mime = field
                            .content_type
                            .as_deref()
                            .map(str::trim)
                            .filter(|s| !s.is_empty())
                            .map(ToString::to_string)
                            .unwrap_or_else(|| {
                                mime_guess::from_path(&path)
                                    .first_or_octet_stream()
                                    .essence_str()
                                    .to_string()
                            });
                        let part = Part::bytes(file_bytes)
                            .file_name(file_name)
                            .mime_str(&guessed_mime)
                            .map_err(|e| {
                                KiteError::InvalidRequest(format!(
                                    "Invalid MIME type '{guessed_mime}' for '{path_str}': {e}"
                                ))
                            })?;
                        form = form.part(field_name, part);
                    }
                }
            }
            Ok(builder.multipart(form))
        }
        BodyConfig::Binary { file_path } => {
            let trimmed = file_path.trim();
            if trimmed.is_empty() {
                return Err(KiteError::InvalidRequest(
                    "Binary body is missing a file path".to_string(),
                ));
            }
            let data = tokio::fs::read(trimmed).await.map_err(|e| {
                KiteError::InvalidRequest(format!(
                    "Failed to read binary body file '{trimmed}': {e}"
                ))
            })?;
            if !has_content_type {
                let mime = mime_guess::from_path(trimmed)
                    .first_or_octet_stream()
                    .essence_str()
                    .to_string();
                builder = builder.header(reqwest::header::CONTENT_TYPE, mime);
            }
            Ok(builder.body(data))
        }
    }
}

pub fn map_reqwest_error(err: reqwest::Error) -> KiteError {
    if err.is_timeout() {
        KiteError::Timeout(err.to_string())
    } else if err.is_builder() {
        KiteError::InvalidRequest(err.to_string())
    } else {
        let msg = err.to_string();
        if msg.to_lowercase().contains("tls")
            || msg.to_lowercase().contains("certificate")
            || msg.to_lowercase().contains("rustls")
        {
            KiteError::Tls(msg)
        } else {
            KiteError::Network(msg)
        }
    }
}

pub fn headers_to_pairs(headers: &HeaderMap) -> Vec<HeaderPair> {
    headers
        .iter()
        .map(|(k, v)| HeaderPair {
            key: k.as_str().to_string(),
            value: String::from_utf8_lossy(v.as_bytes()).to_string(),
        })
        .collect()
}

pub fn format_http_version(version: reqwest::Version) -> String {
    match version {
        reqwest::Version::HTTP_09 => "HTTP/0.9".to_string(),
        reqwest::Version::HTTP_10 => "HTTP/1.0".to_string(),
        reqwest::Version::HTTP_11 => "HTTP/1.1".to_string(),
        reqwest::Version::HTTP_2 => "HTTP/2".to_string(),
        reqwest::Version::HTTP_3 => "HTTP/3".to_string(),
        _ => "HTTP".to_string(),
    }
}

fn is_likely_binary(content_type: Option<&str>, bytes: &[u8]) -> bool {
    if let Some(ct) = content_type {
        let lower = ct.to_ascii_lowercase();
        if lower.starts_with("text/")
            || lower.contains("json")
            || lower.contains("xml")
            || lower.contains("yaml")
            || lower.contains("javascript")
            || lower.contains("ecmascript")
            || lower.contains("x-www-form-urlencoded")
            || lower.contains("svg")
        {
            return false;
        }
        if lower.starts_with("image/")
            || lower.starts_with("audio/")
            || lower.starts_with("video/")
            || lower.contains("octet-stream")
            || lower.contains("pdf")
            || lower.contains("zip")
            || lower.contains("gzip")
            || lower.contains("protobuf")
        {
            return true;
        }
    }

    if bytes.is_empty() {
        return false;
    }

    let sample_len = bytes.len().min(8192);
    let sample = &bytes[..sample_len];
    if sample.contains(&0) {
        return true;
    }
    std::str::from_utf8(sample).is_err()
}

pub async fn execute_http(
    spec: HttpRequestSpec,
    cancel: CancellationToken,
    temp_dir: PathBuf,
) -> Result<HttpResponse, KiteError> {
    execute_http_with_cookies(spec, cancel, temp_dir, Vec::new()).await
}

pub async fn execute_http_with_cookies(
    spec: HttpRequestSpec,
    cancel: CancellationToken,
    temp_dir: PathBuf,
    jar_cookies: Vec<CookieRecord>,
) -> Result<HttpResponse, KiteError> {
    let method_str = spec.method.trim().to_ascii_uppercase();
    if method_str.is_empty() {
        return Err(KiteError::InvalidRequest(
            "HTTP method cannot be empty".to_string(),
        ));
    }
    let method = Method::from_bytes(method_str.as_bytes()).map_err(|e| {
        KiteError::InvalidRequest(format!("Invalid HTTP method '{method_str}': {e}"))
    })?;

    let url = build_url_with_params(&spec.url, &spec.params, &spec.auth)?;
    let mut headers = build_header_map(&spec.headers, &spec.auth)?;

    let sent_cookies = if spec.use_cookie_jar && !jar_cookies.is_empty() {
        let jar_header = build_cookie_header(&jar_cookies);
        let merged = match headers
            .get(reqwest::header::COOKIE)
            .and_then(|v| v.to_str().ok())
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            Some(existing) => format!("{existing}; {jar_header}"),
            None => jar_header,
        };
        if let Ok(val) = HeaderValue::from_str(&merged) {
            headers.insert(reqwest::header::COOKIE, val);
        }
        jar_cookies
    } else {
        Vec::new()
    };

    let timeout_opt = if spec.timeout_ms > 0 {
        Some(spec.timeout_ms)
    } else {
        None
    };

    let client = build_reqwest_client(
        timeout_opt,
        spec.verify_tls,
        spec.follow_redirects,
        &spec.proxy,
    )?;

    let builder = client.request(method, url).headers(headers.clone());
    let builder = apply_body(builder, &spec.body, &headers).await?;

    let started = Instant::now();
    let response = tokio::select! {
        _ = cancel.cancelled() => {
            return Err(KiteError::Cancelled);
        }
        res = builder.send() => {
            res.map_err(map_reqwest_error)?
        }
    };

    let ttfb_ms = started.elapsed().as_millis() as u64;
    let status = response.status();
    let status_code = status.as_u16();
    let status_text = status.canonical_reason().unwrap_or("").to_string();
    let http_version = format_http_version(response.version());
    let final_url_parsed = response.url().clone();
    let final_url = final_url_parsed.to_string();
    let resp_headers = headers_to_pairs(response.headers());
    let now_secs = Utc::now().timestamp();
    let received_cookies: Vec<CookieRecord> = response
        .headers()
        .get_all(reqwest::header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .filter_map(|raw| parse_set_cookie(raw, &final_url_parsed, now_secs))
        .collect();
    let content_type = response
        .headers()
        .get(reqwest::header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(ToString::to_string);

    let download_start = Instant::now();
    let mut stream = response.bytes_stream();
    let mut memory_buf: Vec<u8> = Vec::new();
    let mut preview_buf: Vec<u8> = Vec::new();
    let mut temp_file: Option<(tokio::fs::File, PathBuf)> = None;
    let mut total_size: u64 = 0;

    loop {
        let next_chunk = tokio::select! {
            _ = cancel.cancelled() => {
                if let Some((file, path)) = temp_file.take() {
                    drop(file);
                    let _ = tokio::fs::remove_file(path).await;
                }
                return Err(KiteError::Cancelled);
            }
            item = stream.next() => item,
        };

        let Some(chunk_res) = next_chunk else {
            break;
        };
        let chunk = chunk_res.map_err(map_reqwest_error)?;
        total_size += chunk.len() as u64;

        if preview_buf.len() < PREVIEW_BYTES {
            let remaining = PREVIEW_BYTES - preview_buf.len();
            let take = remaining.min(chunk.len());
            preview_buf.extend_from_slice(&chunk[..take]);
        }

        if let Some((ref mut file, _)) = temp_file {
            file.write_all(&chunk).await?;
        } else if memory_buf.len() + chunk.len() > LARGE_RESPONSE_THRESHOLD_BYTES {
            tokio::fs::create_dir_all(&temp_dir).await?;
            let temp_path = temp_dir.join(format!("{}.kite-resp", Uuid::new_v4()));
            let mut file = tokio::fs::File::create(&temp_path).await?;
            if !memory_buf.is_empty() {
                file.write_all(&memory_buf).await?;
                memory_buf.clear();
                memory_buf.shrink_to_fit();
            }
            file.write_all(&chunk).await?;
            temp_file = Some((file, temp_path));
        } else {
            memory_buf.extend_from_slice(&chunk);
        }
    }

    let download_ms = download_start.elapsed().as_millis() as u64;
    let total_ms = started.elapsed().as_millis() as u64;

    let (is_truncated, mut temp_file_path, preview_slice) = match temp_file {
        Some((mut file, path)) => {
            file.flush().await?;
            (
                true,
                Some(path.to_string_lossy().to_string()),
                preview_buf.as_slice(),
            )
        }
        None => (false, None, memory_buf.as_slice()),
    };

    let is_binary = is_likely_binary(content_type.as_deref(), preview_slice);
    if is_binary && temp_file_path.is_none() && !memory_buf.is_empty() {
        tokio::fs::create_dir_all(&temp_dir).await?;
        let temp_path = temp_dir.join(format!("{}.kite-resp", Uuid::new_v4()));
        tokio::fs::write(&temp_path, &memory_buf).await?;
        temp_file_path = Some(temp_path.to_string_lossy().to_string());
    }
    let body_text = if is_binary {
        format!(
            "[Binary payload: {} bytes{}]",
            total_size,
            content_type
                .as_deref()
                .map(|ct| format!(", {ct}"))
                .unwrap_or_default()
        )
    } else {
        String::from_utf8_lossy(preview_slice).to_string()
    };

    Ok(HttpResponse {
        status: status_code,
        status_text,
        http_version,
        headers: resp_headers,
        content_type,
        body_text,
        is_binary,
        size_bytes: total_size,
        is_truncated,
        preview_bytes: preview_slice.len() as u64,
        temp_file_path,
        timing: HttpTiming {
            ttfb_ms,
            download_ms,
            total_ms,
        },
        final_url,
        sent_cookies,
        received_cookies,
        script_report: None,
    })
}

fn validate_temp_file_path(temp_dir: &Path, raw_path: &str) -> Result<PathBuf, KiteError> {
    let canonical_dir = std::fs::canonicalize(temp_dir).map_err(|e| {
        KiteError::NotFound(format!("Temporary response directory unavailable: {e}"))
    })?;
    let canonical_file = std::fs::canonicalize(raw_path)
        .map_err(|e| KiteError::NotFound(format!("Temporary response file not found: {e}")))?;
    if !canonical_file.starts_with(&canonical_dir) {
        return Err(KiteError::PathTraversal(raw_path.to_string()));
    }
    Ok(canonical_file)
}

pub async fn read_temp_response_full(temp_dir: &Path, raw_path: &str) -> Result<String, KiteError> {
    let path = validate_temp_file_path(temp_dir, raw_path)?;
    let bytes = tokio::fs::read(&path).await?;
    Ok(String::from_utf8_lossy(&bytes).to_string())
}

pub async fn save_temp_response_to(
    temp_dir: &Path,
    raw_temp_path: &str,
    dest_path: &str,
) -> Result<u64, KiteError> {
    let src = validate_temp_file_path(temp_dir, raw_temp_path)?;
    let dest = PathBuf::from(dest_path);
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }
    let copied = tokio::fs::copy(&src, &dest).await?;
    Ok(copied)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::common::MultipartField;
    use std::io::Write;
    use tempfile::tempdir;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    async fn read_http_request(socket: &mut tokio::net::TcpStream) -> (String, String, Vec<u8>) {
        let mut buf = Vec::new();
        let mut tmp = [0u8; 4096];
        let header_end;
        loop {
            let n = socket.read(&mut tmp).await.expect("read socket");
            if n == 0 {
                header_end = buf.len();
                break;
            }
            buf.extend_from_slice(&tmp[..n]);
            if let Some(pos) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
                header_end = pos + 4;
                break;
            }
        }

        let head_str = String::from_utf8_lossy(&buf[..header_end]).to_string();
        let content_length = head_str
            .lines()
            .find_map(|line| {
                let (name, val) = line.split_once(':')?;
                if name.trim().eq_ignore_ascii_case("content-length") {
                    val.trim().parse::<usize>().ok()
                } else {
                    None
                }
            })
            .unwrap_or(0);

        let mut body = buf[header_end..].to_vec();
        while body.len() < content_length {
            let n = socket.read(&mut tmp).await.expect("read body");
            if n == 0 {
                break;
            }
            body.extend_from_slice(&tmp[..n]);
        }
        body.truncate(content_length);

        let first_line = head_str.lines().next().unwrap_or("").to_string();
        (first_line, head_str, body)
    }

    fn base_spec(url: String) -> HttpRequestSpec {
        HttpRequestSpec {
            request_id: Uuid::new_v4().to_string(),
            method: "GET".to_string(),
            url,
            params: vec![],
            headers: vec![],
            auth: AuthConfig::None,
            body: BodyConfig::None,
            timeout_ms: 5000,
            verify_tls: true,
            follow_redirects: true,
            proxy: ProxyConfig::None,
            use_cookie_jar: true,
            workspace_root: None,
            env_slug: None,
            scripts: None,
        }
    }

    #[tokio::test]
    async fn test_http_crud_and_custom_method() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            for _ in 0..8 {
                let (mut socket, _) = listener.accept().await.expect("accept");
                let (first_line, headers, body) = read_http_request(&mut socket).await;
                let payload = serde_json::json!({
                    "requestLine": first_line,
                    "hasCustomHeader": headers.to_lowercase().contains("x-test: kite"),
                    "body": String::from_utf8_lossy(&body),
                })
                .to_string();

                let resp = if first_line.starts_with("HEAD ") {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                        payload.len()
                    )
                } else {
                    format!(
                        "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                        payload.len(),
                        payload
                    )
                };
                socket.write_all(resp.as_bytes()).await.expect("write");
            }
        });

        let tmp = tempdir().expect("tempdir");
        let methods = [
            "GET", "POST", "PUT", "PATCH", "DELETE", "HEAD", "OPTIONS", "PURGE",
        ];

        for method in methods {
            let mut spec = base_spec(format!("http://{addr}/items"));
            spec.method = method.to_string();
            spec.params = vec![KeyValue {
                id: "1".into(),
                key: "q".into(),
                value: "kite".into(),
                enabled: true,
            }];
            spec.headers = vec![KeyValue {
                id: "2".into(),
                key: "X-Test".into(),
                value: "kite".into(),
                enabled: true,
            }];
            if matches!(method, "POST" | "PUT" | "PATCH") {
                spec.body = BodyConfig::Json {
                    content: r#"{"ok":true}"#.to_string(),
                };
            }

            let resp = execute_http(spec, CancellationToken::new(), tmp.path().to_path_buf())
                .await
                .expect("execute_http");
            assert_eq!(resp.status, 200);
            if method != "HEAD" {
                let parsed: serde_json::Value =
                    serde_json::from_str(&resp.body_text).expect("json body");
                assert!(parsed["requestLine"]
                    .as_str()
                    .unwrap_or("")
                    .starts_with(&format!("{method} /items?q=kite")));
                assert_eq!(parsed["hasCustomHeader"], true);
            }
        }

        server.await.expect("server");
    }

    #[tokio::test]
    async fn test_http_auth_and_bodies() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            for _ in 0..5 {
                let (mut socket, _) = listener.accept().await.expect("accept");
                let (first_line, headers, body) = read_http_request(&mut socket).await;
                let payload = serde_json::json!({
                    "requestLine": first_line,
                    "headers": headers,
                    "body": String::from_utf8_lossy(&body),
                })
                .to_string();
                let resp = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                    payload.len(),
                    payload
                );
                socket.write_all(resp.as_bytes()).await.expect("write");
            }
        });

        let tmp = tempdir().expect("tempdir");

        // 1. Bearer + FormUrlEncoded
        let mut spec1 = base_spec(format!("http://{addr}/form"));
        spec1.method = "POST".into();
        spec1.auth = AuthConfig::Bearer {
            token: "secret123".into(),
        };
        spec1.body = BodyConfig::FormUrlEncoded {
            fields: vec![KeyValue {
                id: "1".into(),
                key: "user".into(),
                value: "ada".into(),
                enabled: true,
            }],
        };
        let r1 = execute_http(spec1, CancellationToken::new(), tmp.path().to_path_buf())
            .await
            .expect("r1");
        let j1: serde_json::Value = serde_json::from_str(&r1.body_text).expect("j1");
        assert!(j1["headers"].as_str().unwrap().contains("Bearer secret123"));
        assert_eq!(j1["body"], "user=ada");

        // 2. Basic + Raw
        let mut spec2 = base_spec(format!("http://{addr}/raw"));
        spec2.method = "POST".into();
        spec2.auth = AuthConfig::Basic {
            username: "alice".into(),
            password: "pw".into(),
        };
        spec2.body = BodyConfig::Raw {
            content: "hello raw".into(),
            content_type: "text/plain".into(),
        };
        let r2 = execute_http(spec2, CancellationToken::new(), tmp.path().to_path_buf())
            .await
            .expect("r2");
        let j2: serde_json::Value = serde_json::from_str(&r2.body_text).expect("j2");
        assert!(j2["headers"].as_str().unwrap().contains("Basic "));
        assert_eq!(j2["body"], "hello raw");

        // 3. ApiKey Header + Multipart (text + file)
        let mut upload_file = tempfile::NamedTempFile::new().expect("upload file");
        upload_file.write_all(b"file-content-abc").expect("write");
        let mut spec3 = base_spec(format!("http://{addr}/multi"));
        spec3.method = "POST".into();
        spec3.auth = AuthConfig::ApiKey {
            key: "X-Api-Key".into(),
            value: "key-999".into(),
            add_to: ApiKeyLocation::Header,
        };
        spec3.body = BodyConfig::Multipart {
            fields: vec![
                MultipartField {
                    id: "1".into(),
                    key: "note".into(),
                    value: "hi".into(),
                    kind: MultipartFieldKind::Text,
                    file_path: None,
                    content_type: None,
                    enabled: true,
                },
                MultipartField {
                    id: "2".into(),
                    key: "doc".into(),
                    value: "".into(),
                    kind: MultipartFieldKind::File,
                    file_path: Some(upload_file.path().to_string_lossy().to_string()),
                    content_type: Some("text/plain".into()),
                    enabled: true,
                },
            ],
        };
        let r3 = execute_http(spec3, CancellationToken::new(), tmp.path().to_path_buf())
            .await
            .expect("r3");
        let j3: serde_json::Value = serde_json::from_str(&r3.body_text).expect("j3");
        assert!(j3["headers"].as_str().unwrap().contains("key-999"));
        assert!(j3["body"].as_str().unwrap().contains("file-content-abc"));

        // 4. ApiKey Query + Binary file
        let mut bin_file = tempfile::NamedTempFile::new().expect("bin file");
        bin_file.write_all(b"BINARY_BYTES_XYZ").expect("write");
        let mut spec4 = base_spec(format!("http://{addr}/bin"));
        spec4.method = "PUT".into();
        spec4.auth = AuthConfig::ApiKey {
            key: "api_key".into(),
            value: "qtoken".into(),
            add_to: ApiKeyLocation::Query,
        };
        spec4.body = BodyConfig::Binary {
            file_path: bin_file.path().to_string_lossy().to_string(),
        };
        let r4 = execute_http(spec4, CancellationToken::new(), tmp.path().to_path_buf())
            .await
            .expect("r4");
        let j4: serde_json::Value = serde_json::from_str(&r4.body_text).expect("j4");
        assert!(j4["requestLine"]
            .as_str()
            .unwrap()
            .contains("api_key=qtoken"));
        assert_eq!(j4["body"], "BINARY_BYTES_XYZ");

        // 5. Redirect check
        let mut spec5 = base_spec(format!("http://{addr}/end"));
        spec5.follow_redirects = false;
        let r5 = execute_http(spec5, CancellationToken::new(), tmp.path().to_path_buf())
            .await
            .expect("r5");
        assert_eq!(r5.status, 200);

        server.await.expect("server");
    }

    #[tokio::test]
    async fn test_http_timeout_and_cancel() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        let _server = tokio::spawn(async move {
            loop {
                let Ok((mut socket, _)) = listener.accept().await else {
                    break;
                };
                tokio::spawn(async move {
                    let _ = read_http_request(&mut socket).await;
                    tokio::time::sleep(Duration::from_secs(3)).await;
                });
            }
        });

        let tmp = tempdir().expect("tempdir");

        let mut timeout_spec = base_spec(format!("http://{addr}/slow"));
        timeout_spec.timeout_ms = 120;
        let err = execute_http(
            timeout_spec,
            CancellationToken::new(),
            tmp.path().to_path_buf(),
        )
        .await
        .expect_err("should timeout");
        assert_eq!(err.code(), "TIMEOUT");

        let cancel_spec = base_spec(format!("http://{addr}/slow"));
        let token = CancellationToken::new();
        let token_clone = token.clone();
        tokio::spawn(async move {
            tokio::time::sleep(Duration::from_millis(60)).await;
            token_clone.cancel();
        });
        let err2 = execute_http(cancel_spec, token, tmp.path().to_path_buf())
            .await
            .expect_err("should cancel");
        assert_eq!(err2.code(), "CANCELLED");
    }

    #[tokio::test]
    async fn test_large_response_guard() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        let total_len = 5_767_168usize; // 5.5 MB
        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept");
            let _ = read_http_request(&mut socket).await;
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: text/plain\r\nContent-Length: {total_len}\r\nConnection: close\r\n\r\n"
            );
            socket.write_all(header.as_bytes()).await.expect("hdr");
            let chunk = vec![b'A'; 65536];
            let mut written = 0;
            while written < total_len {
                let to_write = (total_len - written).min(chunk.len());
                socket.write_all(&chunk[..to_write]).await.expect("chunk");
                written += to_write;
            }
        });

        let tmp = tempdir().expect("tempdir");
        let mut spec = base_spec(format!("http://{addr}/large"));
        spec.timeout_ms = 15_000;
        let resp = execute_http(spec, CancellationToken::new(), tmp.path().to_path_buf())
            .await
            .expect("large resp");

        assert!(resp.is_truncated);
        assert_eq!(resp.size_bytes, total_len as u64);
        assert_eq!(resp.preview_bytes, PREVIEW_BYTES as u64);
        assert_eq!(resp.body_text.len(), PREVIEW_BYTES);
        let temp_path = resp.temp_file_path.clone().expect("temp file path");

        let full = read_temp_response_full(tmp.path(), &temp_path)
            .await
            .expect("read full");
        assert_eq!(full.len(), total_len);

        let dest = tmp.path().join("exported.txt");
        let copied = save_temp_response_to(tmp.path(), &temp_path, &dest.to_string_lossy())
            .await
            .expect("save temp");
        assert_eq!(copied, total_len as u64);

        server.await.expect("server");
    }

    #[tokio::test]
    async fn test_http_cookie_jar_roundtrip() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");

        let server = tokio::spawn(async move {
            // Request 1: issues Set-Cookie
            let (mut s1, _) = listener.accept().await.expect("accept 1");
            let _ = read_http_request(&mut s1).await;
            let resp1 = "HTTP/1.1 200 OK\r\nSet-Cookie: sid=abc123; Path=/; HttpOnly\r\nContent-Length: 2\r\nConnection: close\r\n\r\nok";
            s1.write_all(resp1.as_bytes()).await.expect("write 1");

            // Request 2: echoes Cookie header
            let (mut s2, _) = listener.accept().await.expect("accept 2");
            let (_, headers2, _) = read_http_request(&mut s2).await;
            let cookie_val = headers2
                .lines()
                .find_map(|l| {
                    let (k, v) = l.split_once(':')?;
                    if k.trim().eq_ignore_ascii_case("cookie") {
                        Some(v.trim().to_string())
                    } else {
                        None
                    }
                })
                .unwrap_or_default();
            let resp2 = format!(
                "HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{}",
                cookie_val.len(),
                cookie_val
            );
            s2.write_all(resp2.as_bytes()).await.expect("write 2");
        });

        let tmp = tempdir().expect("tempdir");
        let r1 = execute_http_with_cookies(
            base_spec(format!("http://{addr}/login")),
            CancellationToken::new(),
            tmp.path().to_path_buf(),
            Vec::new(),
        )
        .await
        .expect("r1");
        assert_eq!(r1.received_cookies.len(), 1);
        assert_eq!(r1.received_cookies[0].name, "sid");
        assert_eq!(r1.received_cookies[0].value, "abc123");
        assert!(r1.received_cookies[0].http_only);

        let r2 = execute_http_with_cookies(
            base_spec(format!("http://{addr}/me")),
            CancellationToken::new(),
            tmp.path().to_path_buf(),
            r1.received_cookies,
        )
        .await
        .expect("r2");
        assert_eq!(r2.sent_cookies.len(), 1);
        assert_eq!(r2.body_text, "sid=abc123");

        server.await.expect("server");
    }

    #[tokio::test]
    async fn test_small_binary_response_persists_temp_file() {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let binary_payload: Vec<u8> =
            vec![0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x01];
        let expected = binary_payload.clone();

        let server = tokio::spawn(async move {
            let (mut socket, _) = listener.accept().await.expect("accept");
            let _ = read_http_request(&mut socket).await;
            let header = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: image/png\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                binary_payload.len()
            );
            socket.write_all(header.as_bytes()).await.expect("hdr");
            socket.write_all(&binary_payload).await.expect("body");
        });

        let tmp = tempdir().expect("tempdir");
        let resp = execute_http(
            base_spec(format!("http://{addr}/icon.png")),
            CancellationToken::new(),
            tmp.path().to_path_buf(),
        )
        .await
        .expect("binary resp");

        assert!(resp.is_binary);
        assert!(!resp.is_truncated);
        let temp_path = resp
            .temp_file_path
            .expect("temp file path for small binary");
        let dest = tmp.path().join("icon.png");
        let copied = save_temp_response_to(tmp.path(), &temp_path, &dest.to_string_lossy())
            .await
            .expect("save binary");
        assert_eq!(copied, expected.len() as u64);
        assert_eq!(std::fs::read(dest).expect("read saved"), expected);

        server.await.expect("server");
    }
}
