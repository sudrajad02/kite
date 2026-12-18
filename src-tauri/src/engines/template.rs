use std::collections::BTreeMap;

use crate::error::KiteError;
use crate::models::common::{AuthConfig, BodyConfig, KeyValue, MultipartField, ProxyConfig};
use crate::models::environment::EnvironmentData;
use crate::models::http::HttpRequestSpec;
use crate::models::sse::SseConnectRequest;
use crate::models::ws::{WsConnectRequest, WsSendPayload};

#[derive(Debug, Clone, Default)]
pub struct TemplateContext {
    variables: BTreeMap<String, String>,
    secret_values: Vec<String>,
}

impl TemplateContext {
    pub fn empty() -> Self {
        Self::default()
    }

    pub fn from_environment(env: &EnvironmentData) -> Self {
        let mut variables = BTreeMap::new();
        let mut secret_values = Vec::new();
        for var in &env.variables {
            let key = var.key.trim();
            if key.is_empty() {
                continue;
            }
            variables.insert(key.to_string(), var.value.clone());
            if var.is_secret && !var.value.is_empty() {
                secret_values.push(var.value.clone());
            }
        }
        // Sort longest-first so shorter secrets do not partially mask longer ones.
        secret_values.sort_by_key(|a| std::cmp::Reverse(a.len()));
        secret_values.dedup();
        Self {
            variables,
            secret_values,
        }
    }

    pub fn variables(&self) -> &BTreeMap<String, String> {
        &self.variables
    }

    pub fn apply_mutation(&mut self, key: &str, value: &str, is_secret: bool) {
        let trimmed = key.trim();
        if trimmed.is_empty() {
            return;
        }
        self.variables
            .insert(trimmed.to_string(), value.to_string());
        if is_secret && !value.is_empty() {
            self.secret_values.push(value.to_string());
            self.secret_values
                .sort_by_key(|a| std::cmp::Reverse(a.len()));
            self.secret_values.dedup();
        }
    }

    /// Single-pass `{{var}}` resolver. Trims inner whitespace; leaves unknown variables untouched.
    pub fn resolve_str(&self, input: &str) -> String {
        if self.variables.is_empty() || !input.contains("{{") {
            return input.to_string();
        }

        let mut out = String::with_capacity(input.len());
        let mut cursor = 0usize;

        while let Some(rel_start) = input[cursor..].find("{{") {
            let start = cursor + rel_start;
            out.push_str(&input[cursor..start]);

            let after_open = start + 2;
            if let Some(rel_end) = input[after_open..].find("}}") {
                let end = after_open + rel_end;
                let raw_name = &input[after_open..end];
                let name = raw_name.trim();
                if !name.is_empty() && !name.contains('{') {
                    if let Some(val) = self.variables.get(name) {
                        out.push_str(val);
                    } else {
                        out.push_str(&input[start..end + 2]);
                    }
                    cursor = end + 2;
                    continue;
                }
            }

            // No matching closing braces or nested braces; emit literal "{{" and advance.
            out.push_str("{{");
            cursor = after_open;
        }

        out.push_str(&input[cursor..]);
        out
    }

    /// Replaces any raw secret value in `text` with `[REDACTED]`.
    pub fn redact(&self, text: &str) -> String {
        if self.secret_values.is_empty() || text.is_empty() {
            return text.to_string();
        }
        let mut out = text.to_string();
        for secret in &self.secret_values {
            if !secret.is_empty() && out.contains(secret) {
                out = out.replace(secret, "[REDACTED]");
            }
        }
        out
    }

    pub fn redact_error(&self, err: KiteError) -> KiteError {
        if self.secret_values.is_empty() {
            return err;
        }
        let redact = |s: String| self.redact(&s);
        match err {
            KiteError::InvalidRequest(m) => KiteError::InvalidRequest(redact(m)),
            KiteError::Network(m) => KiteError::Network(redact(m)),
            KiteError::Timeout(m) => KiteError::Timeout(redact(m)),
            KiteError::Tls(m) => KiteError::Tls(redact(m)),
            KiteError::WebSocket(m) => KiteError::WebSocket(redact(m)),
            KiteError::Workspace(m) => KiteError::Workspace(redact(m)),
            KiteError::Internal(m) => KiteError::Internal(redact(m)),
            other => other,
        }
    }

    fn resolve_kv_list(&self, items: &[KeyValue]) -> Vec<KeyValue> {
        items
            .iter()
            .map(|kv| KeyValue {
                id: kv.id.clone(),
                key: self.resolve_str(&kv.key),
                value: self.resolve_str(&kv.value),
                enabled: kv.enabled,
            })
            .collect()
    }

    fn resolve_auth(&self, auth: &AuthConfig) -> AuthConfig {
        match auth {
            AuthConfig::None => AuthConfig::None,
            AuthConfig::Bearer { token } => AuthConfig::Bearer {
                token: self.resolve_str(token),
            },
            AuthConfig::Basic { username, password } => AuthConfig::Basic {
                username: self.resolve_str(username),
                password: self.resolve_str(password),
            },
            AuthConfig::ApiKey { key, value, add_to } => AuthConfig::ApiKey {
                key: self.resolve_str(key),
                value: self.resolve_str(value),
                add_to: *add_to,
            },
        }
    }

    fn resolve_body(&self, body: &BodyConfig) -> BodyConfig {
        match body {
            BodyConfig::None => BodyConfig::None,
            BodyConfig::Json { content } => BodyConfig::Json {
                content: self.resolve_str(content),
            },
            BodyConfig::Raw {
                content,
                content_type,
            } => BodyConfig::Raw {
                content: self.resolve_str(content),
                content_type: self.resolve_str(content_type),
            },
            BodyConfig::FormUrlEncoded { fields } => BodyConfig::FormUrlEncoded {
                fields: self.resolve_kv_list(fields),
            },
            BodyConfig::Multipart { fields } => BodyConfig::Multipart {
                fields: fields
                    .iter()
                    .map(|f| MultipartField {
                        id: f.id.clone(),
                        key: self.resolve_str(&f.key),
                        value: self.resolve_str(&f.value),
                        kind: f.kind,
                        file_path: f.file_path.as_ref().map(|p| self.resolve_str(p)),
                        content_type: f.content_type.as_ref().map(|c| self.resolve_str(c)),
                        enabled: f.enabled,
                    })
                    .collect(),
            },
            BodyConfig::Binary { file_path } => BodyConfig::Binary {
                file_path: self.resolve_str(file_path),
            },
        }
    }

    fn resolve_proxy(&self, proxy: &ProxyConfig) -> ProxyConfig {
        match proxy {
            ProxyConfig::System => ProxyConfig::System,
            ProxyConfig::None => ProxyConfig::None,
            ProxyConfig::Custom { url } => ProxyConfig::Custom {
                url: self.resolve_str(url),
            },
        }
    }

    pub fn resolve_http_spec(&self, spec: &HttpRequestSpec) -> HttpRequestSpec {
        let mut resolved = spec.clone();
        resolved.method = self.resolve_str(&spec.method);
        resolved.url = self.resolve_str(&spec.url);
        resolved.params = self.resolve_kv_list(&spec.params);
        resolved.headers = self.resolve_kv_list(&spec.headers);
        resolved.auth = self.resolve_auth(&spec.auth);
        resolved.body = self.resolve_body(&spec.body);
        resolved.proxy = self.resolve_proxy(&spec.proxy);
        resolved
    }

    pub fn resolve_sse_request(&self, req: &SseConnectRequest) -> SseConnectRequest {
        let mut resolved = req.clone();
        resolved.method = self.resolve_str(&req.method);
        resolved.url = self.resolve_str(&req.url);
        resolved.params = self.resolve_kv_list(&req.params);
        resolved.headers = self.resolve_kv_list(&req.headers);
        resolved.auth = self.resolve_auth(&req.auth);
        resolved.body = self.resolve_body(&req.body);
        resolved.proxy = self.resolve_proxy(&req.proxy);
        resolved.last_event_id = req.last_event_id.as_ref().map(|id| self.resolve_str(id));
        resolved
    }

    pub fn resolve_ws_request(&self, req: &WsConnectRequest) -> WsConnectRequest {
        let mut resolved = req.clone();
        resolved.url = self.resolve_str(&req.url);
        resolved.headers = self.resolve_kv_list(&req.headers);
        resolved.subprotocols = req
            .subprotocols
            .iter()
            .map(|p| self.resolve_str(p))
            .collect();
        resolved.auth = self.resolve_auth(&req.auth);
        resolved
    }

    pub fn resolve_ws_send_payload(&self, payload: &WsSendPayload) -> WsSendPayload {
        let mut resolved = payload.clone();
        resolved.payload = self.resolve_str(&payload.payload);
        resolved
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::common::ApiKeyLocation;
    use crate::models::environment::EnvVariable;

    fn sample_ctx() -> TemplateContext {
        TemplateContext::from_environment(&EnvironmentData {
            slug: "dev".into(),
            name: "Development".into(),
            variables: vec![
                EnvVariable {
                    id: "1".into(),
                    key: "base_url".into(),
                    value: "https://api.kite.dev".into(),
                    is_secret: false,
                },
                EnvVariable {
                    id: "2".into(),
                    key: "api_key".into(),
                    value: "super_secret_token_123".into(),
                    is_secret: true,
                },
                EnvVariable {
                    id: "3".into(),
                    key: "short_sec".into(),
                    value: "secret".into(),
                    is_secret: true,
                },
            ],
        })
    }

    #[test]
    fn test_resolve_variables_and_unknown() {
        let ctx = sample_ctx();
        assert_eq!(
            ctx.resolve_str("{{base_url}}/v1/{{ missing }}/items?k={{ api_key }}"),
            "https://api.kite.dev/v1/{{ missing }}/items?k=super_secret_token_123"
        );
    }

    #[test]
    fn test_secret_redaction_longest_first() {
        let ctx = sample_ctx();
        let raw = "Error calling with super_secret_token_123 and secret";
        assert_eq!(
            ctx.redact(raw),
            "Error calling with [REDACTED] and [REDACTED]"
        );

        let err = ctx.redact_error(KiteError::Network(
            "failed auth super_secret_token_123".into(),
        ));
        assert!(!err.to_string().contains("super_secret_token_123"));
        assert!(err.to_string().contains("[REDACTED]"));
    }

    #[test]
    fn test_resolve_http_sse_ws() {
        let ctx = sample_ctx();
        let http_spec = HttpRequestSpec {
            request_id: "r1".into(),
            method: "POST".into(),
            url: "{{base_url}}/users".into(),
            params: vec![KeyValue {
                id: "p1".into(),
                key: "token".into(),
                value: "{{api_key}}".into(),
                enabled: true,
            }],
            headers: vec![],
            auth: AuthConfig::ApiKey {
                key: "X-Key".into(),
                value: "{{api_key}}".into(),
                add_to: ApiKeyLocation::Header,
            },
            body: BodyConfig::Json {
                content: r#"{"key":"{{api_key}}"}"#.into(),
            },
            timeout_ms: 5000,
            verify_tls: true,
            follow_redirects: true,
            proxy: ProxyConfig::None,
            use_cookie_jar: true,
            workspace_root: None,
            env_slug: None,
            scripts: None,
        };
        let resolved = ctx.resolve_http_spec(&http_spec);
        assert_eq!(resolved.url, "https://api.kite.dev/users");
        assert_eq!(resolved.params[0].value, "super_secret_token_123");
        if let BodyConfig::Json { content } = resolved.body {
            assert_eq!(content, r#"{"key":"super_secret_token_123"}"#);
        } else {
            panic!("expected json body");
        }

        let ws_payload = WsSendPayload {
            session_id: "s1".into(),
            format: crate::models::ws::WsPayloadFormat::Json,
            payload: r#"{"auth":"{{api_key}}"}"#.into(),
            workspace_root: None,
            env_slug: None,
        };
        let resolved_ws = ctx.resolve_ws_send_payload(&ws_payload);
        assert_eq!(resolved_ws.payload, r#"{"auth":"super_secret_token_123"}"#);
    }
}
