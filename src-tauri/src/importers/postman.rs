use std::collections::HashSet;
use std::path::Path;

use chrono::Utc;
use serde_json::Value;
use uuid::Uuid;

use crate::error::KiteError;
use crate::importers::{allocate_unique_yaml_path, slugify};
use crate::models::common::{
    ApiKeyLocation, AuthConfig, BodyConfig, HeaderPair, KeyValue, MultipartField,
    MultipartFieldKind, RequestKind,
};
use crate::models::importer::ImportSummary;
use crate::models::script::ScriptConfig;
use crate::models::workspace::{HttpRequestData, RequestDocument, ResponseExample};
use crate::storage::workspace;

pub fn import_postman_v21(
    workspace_root: &Path,
    json_content: &str,
    target_folder: Option<&str>,
) -> Result<ImportSummary, KiteError> {
    let root: Value = serde_json::from_str(json_content)?;
    let info = root.get("info").and_then(Value::as_object).ok_or_else(|| {
        KiteError::InvalidRequest("Missing 'info' object in Postman v2.1 collection".to_string())
    })?;

    let source_name = info
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("Postman Collection")
        .to_string();

    let base_folder = target_folder
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| slugify(&source_name));

    workspace::create_folder(workspace_root, &base_folder)?;

    let mut used_paths = HashSet::new();
    let mut imported_requests = 0usize;
    let mut created_folders = 1usize;
    let mut skipped = Vec::new();

    if let Some(items) = root.get("item").and_then(Value::as_array) {
        import_items(
            workspace_root,
            &base_folder,
            items,
            &mut used_paths,
            &mut imported_requests,
            &mut created_folders,
            &mut skipped,
        )?;
    }

    Ok(ImportSummary {
        source_name,
        imported_requests,
        created_folders,
        skipped,
        target_folder: base_folder,
    })
}

fn import_items(
    workspace_root: &Path,
    current_folder: &str,
    items: &[Value],
    used_paths: &mut HashSet<String>,
    imported_requests: &mut usize,
    created_folders: &mut usize,
    skipped: &mut Vec<String>,
) -> Result<(), KiteError> {
    for item in items {
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("Untitled")
            .to_string();

        if let Some(children) = item.get("item").and_then(Value::as_array) {
            let sub_slug = slugify(&name);
            let sub_folder = if current_folder.is_empty() {
                sub_slug
            } else {
                format!("{current_folder}/{sub_slug}")
            };
            workspace::create_folder(workspace_root, &sub_folder)?;
            *created_folders += 1;
            import_items(
                workspace_root,
                &sub_folder,
                children,
                used_paths,
                imported_requests,
                created_folders,
                skipped,
            )?;
            continue;
        }

        let Some(req_obj) = item.get("request") else {
            skipped.push(name);
            continue;
        };

        let doc = convert_postman_request(&name, req_obj, item.get("event"), item.get("response"))?;
        let rel_path = allocate_unique_yaml_path(current_folder, &name, used_paths);
        workspace::save_request_file(workspace_root, &rel_path, &doc)?;
        *imported_requests += 1;
    }
    Ok(())
}

fn convert_postman_request(
    name: &str,
    req_val: &Value,
    events_val: Option<&Value>,
    responses_val: Option<&Value>,
) -> Result<RequestDocument, KiteError> {
    let examples = parse_postman_examples(responses_val);

    if let Some(url_str) = req_val.as_str() {
        return Ok(RequestDocument {
            version: 1,
            kind: RequestKind::Http,
            name: name.to_string(),
            http: Some(HttpRequestData {
                method: "GET".to_string(),
                url: url_str.to_string(),
                params: vec![],
                headers: vec![],
                auth: AuthConfig::None,
                body: BodyConfig::None,
                timeout_ms: 30_000,
                verify_tls: true,
                follow_redirects: true,
                use_cookie_jar: true,
            }),
            sse: None,
            ws: None,
            scripts: None,
            examples,
        });
    }

    let method = req_val
        .get("method")
        .and_then(Value::as_str)
        .unwrap_or("GET")
        .trim()
        .to_ascii_uppercase();

    let (url, params) = parse_postman_url(req_val.get("url"));
    let headers = parse_postman_kv_array(req_val.get("header"));
    let auth = parse_postman_auth(req_val.get("auth"));
    let body = parse_postman_body(req_val.get("body"), &headers);
    let scripts = parse_postman_scripts(events_val);

    Ok(RequestDocument {
        version: 1,
        kind: RequestKind::Http,
        name: name.to_string(),
        http: Some(HttpRequestData {
            method,
            url,
            params,
            headers,
            auth,
            body,
            timeout_ms: 30_000,
            verify_tls: true,
            follow_redirects: true,
            use_cookie_jar: true,
        }),
        sse: None,
        ws: None,
        scripts,
        examples,
    })
}

fn parse_postman_url(url_val: Option<&Value>) -> (String, Vec<KeyValue>) {
    let Some(val) = url_val else {
        return (String::new(), Vec::new());
    };
    if let Some(raw) = val.as_str() {
        return (raw.to_string(), Vec::new());
    }

    let params = parse_postman_kv_array(val.get("query"));

    if let Some(raw) = val.get("raw").and_then(Value::as_str) {
        let base = raw.split('?').next().unwrap_or(raw).to_string();
        return (base, params);
    }

    let protocol = val
        .get("protocol")
        .and_then(Value::as_str)
        .unwrap_or("https");
    let host = val
        .get("host")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(".")
        })
        .unwrap_or_default();
    let path = val
        .get("path")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("/")
        })
        .unwrap_or_default();

    let assembled = if host.is_empty() {
        path
    } else if path.is_empty() {
        format!("{protocol}://{host}")
    } else {
        format!("{protocol}://{host}/{path}")
    };

    (assembled, params)
}

fn parse_postman_kv_array(arr_val: Option<&Value>) -> Vec<KeyValue> {
    let Some(arr) = arr_val.and_then(Value::as_array) else {
        return Vec::new();
    };
    arr.iter()
        .filter_map(|item| {
            let key = item.get("key").and_then(Value::as_str)?.to_string();
            let value = item
                .get("value")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let disabled = item
                .get("disabled")
                .and_then(Value::as_bool)
                .unwrap_or(false);
            Some(KeyValue {
                id: Uuid::new_v4().to_string(),
                key,
                value,
                enabled: !disabled,
            })
        })
        .collect()
}

fn find_auth_attr(arr: &[Value], target_key: &str) -> String {
    arr.iter()
        .find(|entry| entry.get("key").and_then(Value::as_str) == Some(target_key))
        .and_then(|entry| entry.get("value").and_then(Value::as_str))
        .unwrap_or("")
        .to_string()
}

fn parse_postman_auth(auth_val: Option<&Value>) -> AuthConfig {
    let Some(auth) = auth_val.and_then(Value::as_object) else {
        return AuthConfig::None;
    };
    let kind = auth.get("type").and_then(Value::as_str).unwrap_or("noauth");
    match kind {
        "bearer" => {
            let arr = auth.get("bearer").and_then(Value::as_array);
            let token = arr.map(|a| find_auth_attr(a, "token")).unwrap_or_default();
            AuthConfig::Bearer { token }
        }
        "basic" => {
            let arr = auth.get("basic").and_then(Value::as_array);
            let username = arr
                .map(|a| find_auth_attr(a, "username"))
                .unwrap_or_default();
            let password = arr
                .map(|a| find_auth_attr(a, "password"))
                .unwrap_or_default();
            AuthConfig::Basic { username, password }
        }
        "apikey" => {
            let arr = auth.get("apikey").and_then(Value::as_array);
            let key = arr.map(|a| find_auth_attr(a, "key")).unwrap_or_default();
            let value = arr.map(|a| find_auth_attr(a, "value")).unwrap_or_default();
            let in_loc = arr.map(|a| find_auth_attr(a, "in")).unwrap_or_default();
            AuthConfig::ApiKey {
                key,
                value,
                add_to: if in_loc.eq_ignore_ascii_case("query") {
                    ApiKeyLocation::Query
                } else {
                    ApiKeyLocation::Header
                },
            }
        }
        _ => AuthConfig::None,
    }
}

fn parse_postman_body(body_val: Option<&Value>, headers: &[KeyValue]) -> BodyConfig {
    let Some(body) = body_val.and_then(Value::as_object) else {
        return BodyConfig::None;
    };
    let mode = body.get("mode").and_then(Value::as_str).unwrap_or("none");
    match mode {
        "raw" => {
            let content = body
                .get("raw")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            let lang = body
                .get("options")
                .and_then(|o| o.get("raw"))
                .and_then(|r| r.get("language"))
                .and_then(Value::as_str)
                .unwrap_or("");
            let ct = headers
                .iter()
                .find(|h| h.enabled && h.key.eq_ignore_ascii_case("content-type"))
                .map(|h| h.value.to_ascii_lowercase())
                .unwrap_or_default();

            if lang == "json" || ct.contains("json") {
                BodyConfig::Json { content }
            } else {
                BodyConfig::Raw {
                    content,
                    content_type: match lang {
                        "xml" => "application/xml".to_string(),
                        "html" => "text/html".to_string(),
                        "javascript" => "application/javascript".to_string(),
                        _ if !ct.is_empty() => ct,
                        _ => "text/plain".to_string(),
                    },
                }
            }
        }
        "urlencoded" => BodyConfig::FormUrlEncoded {
            fields: parse_postman_kv_array(body.get("urlencoded")),
        },
        "formdata" => {
            let fields = body
                .get("formdata")
                .and_then(Value::as_array)
                .map(|arr| {
                    arr.iter()
                        .filter_map(|item| {
                            let key = item.get("key").and_then(Value::as_str)?.to_string();
                            let disabled = item
                                .get("disabled")
                                .and_then(Value::as_bool)
                                .unwrap_or(false);
                            let kind_str =
                                item.get("type").and_then(Value::as_str).unwrap_or("text");
                            if kind_str == "file" {
                                let file_path = item
                                    .get("src")
                                    .and_then(|s| {
                                        s.as_str().or_else(|| {
                                            s.as_array()
                                                .and_then(|a| a.first())
                                                .and_then(Value::as_str)
                                        })
                                    })
                                    .map(ToString::to_string);
                                Some(MultipartField {
                                    id: Uuid::new_v4().to_string(),
                                    key,
                                    value: String::new(),
                                    kind: MultipartFieldKind::File,
                                    file_path,
                                    content_type: item
                                        .get("contentType")
                                        .and_then(Value::as_str)
                                        .map(ToString::to_string),
                                    enabled: !disabled,
                                })
                            } else {
                                Some(MultipartField {
                                    id: Uuid::new_v4().to_string(),
                                    key,
                                    value: item
                                        .get("value")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string(),
                                    kind: MultipartFieldKind::Text,
                                    file_path: None,
                                    content_type: None,
                                    enabled: !disabled,
                                })
                            }
                        })
                        .collect()
                })
                .unwrap_or_default();
            BodyConfig::Multipart { fields }
        }
        "file" => {
            let file_path = body
                .get("file")
                .and_then(|f| f.get("src"))
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_string();
            BodyConfig::Binary { file_path }
        }
        _ => BodyConfig::None,
    }
}

fn parse_postman_scripts(events_val: Option<&Value>) -> Option<ScriptConfig> {
    let arr = events_val.and_then(Value::as_array)?;
    let mut pre: Option<String> = None;
    let mut post: Option<String> = None;

    for ev in arr {
        let listen = ev.get("listen").and_then(Value::as_str).unwrap_or("");
        let exec = ev
            .get("script")
            .and_then(|s| s.get("exec"))
            .and_then(Value::as_array)
            .map(|lines| {
                lines
                    .iter()
                    .filter_map(Value::as_str)
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .filter(|s| !s.trim().is_empty());

        match listen {
            "prerequest" => pre = exec,
            "test" => post = exec,
            _ => {}
        }
    }

    if pre.is_none() && post.is_none() {
        None
    } else {
        Some(ScriptConfig {
            pre_request: pre,
            post_response: post,
        })
    }
}

fn parse_postman_response_headers(header_val: Option<&Value>) -> Vec<HeaderPair> {
    let Some(val) = header_val else {
        return Vec::new();
    };
    if let Some(arr) = val.as_array() {
        return arr
            .iter()
            .filter_map(|item| {
                if item
                    .get("disabled")
                    .and_then(Value::as_bool)
                    .unwrap_or(false)
                {
                    return None;
                }
                let key = item
                    .get("key")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())?
                    .to_string();
                let value = item
                    .get("value")
                    .and_then(Value::as_str)
                    .unwrap_or("")
                    .to_string();
                Some(HeaderPair { key, value })
            })
            .collect();
    }
    if let Some(raw) = val.as_str() {
        return raw
            .lines()
            .filter_map(|line| {
                let (k, v) = line.split_once(':')?;
                let key = k.trim();
                if key.is_empty() {
                    return None;
                }
                Some(HeaderPair {
                    key: key.to_string(),
                    value: v.trim().to_string(),
                })
            })
            .collect();
    }
    Vec::new()
}

fn parse_postman_examples(responses_val: Option<&Value>) -> Vec<ResponseExample> {
    let Some(arr) = responses_val.and_then(Value::as_array) else {
        return Vec::new();
    };
    let now_ms = Utc::now().timestamp_millis();
    let mut examples = Vec::new();

    for (idx, entry) in arr.iter().enumerate() {
        let Some(obj) = entry.as_object() else {
            continue;
        };

        let status = obj
            .get("code")
            .and_then(|v| {
                v.as_u64()
                    .and_then(|n| u16::try_from(n).ok())
                    .or_else(|| v.as_str().and_then(|s| s.trim().parse::<u16>().ok()))
            })
            .unwrap_or(200);

        let status_text = obj
            .get("status")
            .and_then(Value::as_str)
            .map(str::trim)
            .unwrap_or("")
            .to_string();

        let name = obj
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string)
            .unwrap_or_else(|| {
                if !status_text.is_empty() {
                    format!("{status} {status_text}")
                } else {
                    format!("Example {}", idx + 1)
                }
            });

        let headers = parse_postman_response_headers(obj.get("header"));

        let content_type = headers
            .iter()
            .find(|h| h.key.eq_ignore_ascii_case("content-type"))
            .map(|h| h.value.trim().to_string())
            .filter(|s| !s.is_empty())
            .or_else(|| {
                let lang = obj
                    .get("_postman_previewlanguage")
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .unwrap_or("");
                match lang.to_ascii_lowercase().as_str() {
                    "json" => Some("application/json".to_string()),
                    "xml" => Some("application/xml".to_string()),
                    "html" => Some("text/html".to_string()),
                    "javascript" => Some("application/javascript".to_string()),
                    "text" => Some("text/plain".to_string()),
                    _ => None,
                }
            });

        let body = match obj.get("body") {
            Some(Value::String(s)) => s.clone(),
            Some(Value::Null) | None => String::new(),
            Some(other) => {
                serde_json::to_string_pretty(other).unwrap_or_else(|_| other.to_string())
            }
        };

        examples.push(ResponseExample {
            id: Uuid::new_v4().to_string(),
            name,
            status,
            status_text,
            headers,
            content_type,
            body,
            created_at_ms: now_ms + idx as i64,
        });
    }

    examples
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_import_postman_v21_nested_folders_to_yaml() {
        let dir = tempdir().expect("tempdir");
        workspace::init_workspace(dir.path(), "PM Import").expect("init");

        let collection = r#"{
          "info": {
            "name": "Acme API",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
          },
          "item": [
            {
              "name": "Users",
              "item": [
                {
                  "name": "Create User",
                  "event": [
                    {
                      "listen": "prerequest",
                      "script": { "exec": ["req.setHeader('X-Id', crypto.uuid());"] }
                    }
                  ],
                  "request": {
                    "method": "POST",
                    "auth": {
                      "type": "bearer",
                      "bearer": [{ "key": "token", "value": "{{api_key}}" }]
                    },
                    "header": [{ "key": "Content-Type", "value": "application/json" }],
                    "url": {
                      "raw": "https://api.acme.dev/v1/users?role=admin",
                      "query": [{ "key": "role", "value": "admin" }]
                    },
                    "body": {
                      "mode": "raw",
                      "raw": "{\"name\":\"Ada\"}",
                      "options": { "raw": { "language": "json" } }
                    }
                  }
                }
              ]
            },
            {
              "name": "Health Check",
              "request": {
                "method": "GET",
                "url": "https://api.acme.dev/health"
              }
            }
          ]
        }"#;

        let summary = import_postman_v21(dir.path(), collection, None).expect("import pm");
        assert_eq!(summary.source_name, "Acme API");
        assert_eq!(summary.target_folder, "acme-api");
        assert_eq!(summary.imported_requests, 2);
        assert_eq!(summary.created_folders, 2);

        let loaded = workspace::load_request_file(dir.path(), "acme-api/users/create-user.yaml")
            .expect("load created");
        assert_eq!(loaded.name, "Create User");
        let h = loaded.http.expect("http");
        assert_eq!(h.method, "POST");
        assert_eq!(h.url, "https://api.acme.dev/v1/users");
        assert_eq!(h.params[0].key, "role");
        assert_eq!(
            h.auth,
            AuthConfig::Bearer {
                token: "{{api_key}}".into()
            }
        );
        assert!(loaded.scripts.unwrap().pre_request.is_some());
    }

    #[test]
    fn test_import_postman_v21_preserves_response_examples() {
        let dir = tempdir().expect("tempdir");
        workspace::init_workspace(dir.path(), "PM Examples").expect("init");

        let collection = r#"{
          "info": {
            "name": "Example API",
            "schema": "https://schema.getpostman.com/json/collection/v2.1.0/collection.json"
          },
          "item": [
            {
              "name": "Get Profile",
              "request": {
                "method": "GET",
                "url": "https://api.acme.dev/v1/profile"
              },
              "response": [
                {
                  "name": "Success Profile",
                  "status": "OK",
                  "code": 200,
                  "_postman_previewlanguage": "json",
                  "header": [
                    { "key": "Content-Type", "value": "application/json; charset=utf-8" },
                    { "key": "X-Request-Id", "value": "abc-123" }
                  ],
                  "body": "{\"id\":1,\"name\":\"Ada\"}"
                },
                {
                  "name": "",
                  "status": "Not Found",
                  "code": 404,
                  "_postman_previewlanguage": "json",
                  "header": null,
                  "body": "{\"error\":\"missing\"}"
                }
              ]
            }
          ]
        }"#;

        let summary = import_postman_v21(dir.path(), collection, None).expect("import pm");
        assert_eq!(summary.imported_requests, 1);

        let loaded = workspace::load_request_file(dir.path(), "example-api/get-profile.yaml")
            .expect("load profile");
        assert_eq!(loaded.examples.len(), 2);

        let ex0 = &loaded.examples[0];
        assert_eq!(ex0.name, "Success Profile");
        assert_eq!(ex0.status, 200);
        assert_eq!(ex0.status_text, "OK");
        assert_eq!(
            ex0.content_type.as_deref(),
            Some("application/json; charset=utf-8")
        );
        assert_eq!(ex0.headers.len(), 2);
        assert_eq!(ex0.body, "{\"id\":1,\"name\":\"Ada\"}");

        let ex1 = &loaded.examples[1];
        assert_eq!(ex1.name, "404 Not Found");
        assert_eq!(ex1.status, 404);
        assert_eq!(ex1.status_text, "Not Found");
        assert_eq!(ex1.content_type.as_deref(), Some("application/json"));
        assert!(ex1.headers.is_empty());
        assert_eq!(ex1.body, "{\"error\":\"missing\"}");

        let tree = workspace::list_workspace_tree(dir.path()).expect("tree");
        assert_eq!(tree[0].children[0].examples.len(), 2);
        assert_eq!(tree[0].children[0].examples[0].name, "Success Profile");
        assert_eq!(tree[0].children[0].examples[1].status, 404);
    }
}
