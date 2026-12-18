use std::collections::HashSet;
use std::path::Path;

use serde_json::{Map, Value};
use uuid::Uuid;

use crate::error::KiteError;
use crate::importers::{allocate_unique_yaml_path, slugify};
use crate::models::common::{ApiKeyLocation, AuthConfig, BodyConfig, KeyValue, RequestKind};
use crate::models::importer::ImportSummary;
use crate::models::workspace::{HttpRequestData, RequestDocument};
use crate::storage::workspace;

const HTTP_METHODS: [&str; 7] = ["get", "post", "put", "patch", "delete", "head", "options"];

pub fn import_openapi_3(
    workspace_root: &Path,
    raw_content: &str,
    target_folder: Option<&str>,
) -> Result<ImportSummary, KiteError> {
    let spec: Value = match serde_json::from_str(raw_content) {
        Ok(v) => v,
        Err(_) => serde_yaml_ng::from_str(raw_content)?,
    };

    let version = spec
        .get("openapi")
        .and_then(Value::as_str)
        .unwrap_or_default();
    if !version.starts_with("3.") {
        return Err(KiteError::InvalidRequest(
            "Only OpenAPI 3.x specifications are supported".to_string(),
        ));
    }

    let source_name = spec
        .get("info")
        .and_then(|i| i.get("title"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or("OpenAPI Spec")
        .to_string();

    let base_folder = target_folder
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToString::to_string)
        .unwrap_or_else(|| slugify(&source_name));

    workspace::create_folder(workspace_root, &base_folder)?;

    let base_url = resolve_server_base_url(&spec);
    let root_auth = resolve_default_security(&spec, spec.get("security"));

    let mut used_paths = HashSet::new();
    let mut created_folders_set = HashSet::new();
    created_folders_set.insert(base_folder.clone());
    let mut imported_requests = 0usize;
    let mut skipped = Vec::new();

    if let Some(paths_obj) = spec.get("paths").and_then(Value::as_object) {
        for (raw_path, path_item) in paths_obj {
            let Some(path_map) = path_item.as_object() else {
                continue;
            };
            let path_params = path_map.get("parameters").and_then(Value::as_array);
            let kite_path = convert_path_braces(raw_path);

            for method in HTTP_METHODS {
                let Some(op_val) = path_map.get(method) else {
                    continue;
                };
                let Some(op) = op_val.as_object() else {
                    continue;
                };

                let op_name = op
                    .get("summary")
                    .and_then(Value::as_str)
                    .or_else(|| op.get("operationId").and_then(Value::as_str))
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(ToString::to_string)
                    .unwrap_or_else(|| format!("{} {}", method.to_ascii_uppercase(), raw_path));

                let folder = if let Some(tag) = op
                    .get("tags")
                    .and_then(Value::as_array)
                    .and_then(|arr| arr.first())
                    .and_then(Value::as_str)
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    let sub = format!("{base_folder}/{}", slugify(tag));
                    if created_folders_set.insert(sub.clone()) {
                        workspace::create_folder(workspace_root, &sub)?;
                    }
                    sub
                } else {
                    base_folder.clone()
                };

                let op_params = op.get("parameters").and_then(Value::as_array);
                let (query_params, headers) = collect_parameters(&spec, path_params, op_params);
                let auth = op
                    .get("security")
                    .map(|sec| resolve_default_security(&spec, Some(sec)))
                    .unwrap_or_else(|| root_auth.clone());

                let (body, extra_ct) = extract_request_body(&spec, op.get("requestBody"));
                let mut final_headers = headers;
                if let Some(ct) = extra_ct {
                    if !final_headers
                        .iter()
                        .any(|h| h.key.eq_ignore_ascii_case("content-type"))
                    {
                        final_headers.push(KeyValue {
                            id: Uuid::new_v4().to_string(),
                            key: "Content-Type".to_string(),
                            value: ct,
                            enabled: true,
                        });
                    }
                }

                let full_url = join_base_and_path(&base_url, &kite_path);
                let doc = RequestDocument {
                    version: 1,
                    kind: RequestKind::Http,
                    name: op_name.clone(),
                    http: Some(HttpRequestData {
                        method: method.to_ascii_uppercase(),
                        url: full_url,
                        params: query_params,
                        headers: final_headers,
                        auth,
                        body,
                        timeout_ms: 30_000,
                        verify_tls: true,
                        follow_redirects: true,
                        use_cookie_jar: true,
                    }),
                    sse: None,
                    ws: None,
                    scripts: None,
                    examples: Vec::new(),
                };

                let rel_path = allocate_unique_yaml_path(&folder, &op_name, &mut used_paths);
                if let Err(err) = workspace::save_request_file(workspace_root, &rel_path, &doc) {
                    skipped.push(format!("{op_name}: {err}"));
                } else {
                    imported_requests += 1;
                }
            }
        }
    }

    Ok(ImportSummary {
        source_name,
        imported_requests,
        created_folders: created_folders_set.len(),
        skipped,
        target_folder: base_folder,
    })
}

fn resolve_server_base_url(spec: &Value) -> String {
    let Some(server) = spec
        .get("servers")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
    else {
        return "{{base_url}}".to_string();
    };

    let mut url = server
        .get("url")
        .and_then(Value::as_str)
        .unwrap_or("{{base_url}}")
        .trim()
        .to_string();

    if let Some(vars) = server.get("variables").and_then(Value::as_object) {
        for (k, v) in vars {
            if let Some(def) = v.get("default").and_then(Value::as_str) {
                url = url.replace(&format!("{{{k}}}"), def);
            }
        }
    }

    if url == "/" || url.is_empty() {
        "{{base_url}}".to_string()
    } else {
        url.trim_end_matches('/').to_string()
    }
}

fn join_base_and_path(base: &str, path: &str) -> String {
    let clean_base = base.trim_end_matches('/');
    let clean_path = if path.starts_with('/') {
        path.to_string()
    } else {
        format!("/{path}")
    };
    format!("{clean_base}{clean_path}")
}

fn convert_path_braces(raw_path: &str) -> String {
    let mut out = String::with_capacity(raw_path.len() + 8);
    let mut chars = raw_path.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '{' {
            out.push_str("{{");
            for inner in chars.by_ref() {
                if inner == '}' {
                    break;
                }
                out.push(inner);
            }
            out.push_str("}}");
        } else {
            out.push(ch);
        }
    }
    out
}

fn resolve_ref<'a>(root: &'a Value, maybe_obj: &'a Value) -> &'a Value {
    let Some(ref_str) = maybe_obj.get("$ref").and_then(Value::as_str) else {
        return maybe_obj;
    };
    let Some(pointer_path) = ref_str.strip_prefix('#') else {
        return maybe_obj;
    };
    root.pointer(pointer_path).unwrap_or(maybe_obj)
}

fn collect_parameters(
    root: &Value,
    path_params: Option<&Vec<Value>>,
    op_params: Option<&Vec<Value>>,
) -> (Vec<KeyValue>, Vec<KeyValue>) {
    let mut query = Vec::new();
    let mut headers = Vec::new();

    for param_raw in path_params
        .into_iter()
        .flatten()
        .chain(op_params.into_iter().flatten())
    {
        let param = resolve_ref(root, param_raw);
        let Some(name) = param.get("name").and_then(Value::as_str) else {
            continue;
        };
        let location = param.get("in").and_then(Value::as_str).unwrap_or("");
        let required = param
            .get("required")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        let example_val = param
            .get("example")
            .or_else(|| param.get("schema").and_then(|s| s.get("example")))
            .or_else(|| param.get("schema").and_then(|s| s.get("default")))
            .map(scalar_to_string)
            .unwrap_or_default();

        let kv = KeyValue {
            id: Uuid::new_v4().to_string(),
            key: name.to_string(),
            value: example_val,
            enabled: required,
        };

        match location {
            "query" => query.push(kv),
            "header" => headers.push(kv),
            _ => {}
        }
    }

    (query, headers)
}

fn resolve_default_security(root: &Value, security_val: Option<&Value>) -> AuthConfig {
    let Some(sec_arr) = security_val.and_then(Value::as_array) else {
        return AuthConfig::None;
    };
    let Some(first_req) = sec_arr.first().and_then(Value::as_object) else {
        return AuthConfig::None;
    };
    let Some(scheme_name) = first_req.keys().next() else {
        return AuthConfig::None;
    };
    let Some(scheme) = root
        .get("components")
        .and_then(|c| c.get("securitySchemes"))
        .and_then(|s| s.get(scheme_name))
    else {
        return AuthConfig::None;
    };

    let scheme_type = scheme.get("type").and_then(Value::as_str).unwrap_or("");
    match scheme_type {
        "http" => {
            let http_scheme = scheme
                .get("scheme")
                .and_then(Value::as_str)
                .unwrap_or("")
                .to_ascii_lowercase();
            if http_scheme == "bearer" {
                AuthConfig::Bearer {
                    token: "{{api_key}}".to_string(),
                }
            } else if http_scheme == "basic" {
                AuthConfig::Basic {
                    username: "{{username}}".to_string(),
                    password: "{{password}}".to_string(),
                }
            } else {
                AuthConfig::None
            }
        }
        "apiKey" => {
            let key = scheme
                .get("name")
                .and_then(Value::as_str)
                .unwrap_or("X-API-Key")
                .to_string();
            let loc = scheme.get("in").and_then(Value::as_str).unwrap_or("header");
            AuthConfig::ApiKey {
                key,
                value: "{{api_key}}".to_string(),
                add_to: if loc == "query" {
                    ApiKeyLocation::Query
                } else {
                    ApiKeyLocation::Header
                },
            }
        }
        _ => AuthConfig::None,
    }
}

fn extract_request_body(root: &Value, body_val: Option<&Value>) -> (BodyConfig, Option<String>) {
    let Some(raw_rb) = body_val else {
        return (BodyConfig::None, None);
    };
    let rb = resolve_ref(root, raw_rb);
    let Some(content) = rb.get("content").and_then(Value::as_object) else {
        return (BodyConfig::None, None);
    };

    if let Some((ct, media)) = content
        .iter()
        .find(|(k, _)| k.to_ascii_lowercase().contains("json"))
    {
        let example = extract_media_example(root, media);
        let content_str =
            serde_json::to_string_pretty(&example).unwrap_or_else(|_| "{}".to_string());
        return (
            BodyConfig::Json {
                content: content_str,
            },
            Some(ct.clone()),
        );
    }

    if let Some((ct, media)) = content.get_key_value("application/x-www-form-urlencoded") {
        let example = extract_media_example(root, media);
        let fields = example
            .as_object()
            .map(|obj| {
                obj.iter()
                    .map(|(k, v)| KeyValue {
                        id: Uuid::new_v4().to_string(),
                        key: k.clone(),
                        value: scalar_to_string(v),
                        enabled: true,
                    })
                    .collect()
            })
            .unwrap_or_default();
        return (BodyConfig::FormUrlEncoded { fields }, Some(ct.clone()));
    }

    if let Some((ct, media)) = content.iter().next() {
        let example = extract_media_example(root, media);
        let text = match example {
            Value::String(s) => s,
            other => serde_json::to_string_pretty(&other).unwrap_or_default(),
        };
        return (
            BodyConfig::Raw {
                content: text,
                content_type: ct.clone(),
            },
            Some(ct.clone()),
        );
    }

    (BodyConfig::None, None)
}

fn extract_media_example(root: &Value, media: &Value) -> Value {
    if let Some(ex) = media.get("example") {
        return ex.clone();
    }
    if let Some(first_ex) = media
        .get("examples")
        .and_then(Value::as_object)
        .and_then(|m| m.values().next())
        .and_then(|e| resolve_ref(root, e).get("value"))
    {
        return first_ex.clone();
    }
    if let Some(schema) = media.get("schema") {
        let mut visited = HashSet::new();
        return synthesize_schema_value(root, schema, &mut visited, 0);
    }
    Value::Object(Map::new())
}

fn synthesize_schema_value(
    root: &Value,
    schema: &Value,
    visited: &mut HashSet<String>,
    depth: usize,
) -> Value {
    if depth > 6 {
        return Value::Null;
    }

    if let Some(ref_str) = schema.get("$ref").and_then(Value::as_str) {
        if !visited.insert(ref_str.to_string()) {
            return Value::Null;
        }
        let resolved = resolve_ref(root, schema);
        let out = synthesize_schema_value(root, resolved, visited, depth + 1);
        visited.remove(ref_str);
        return out;
    }

    if let Some(ex) = schema.get("example").or_else(|| schema.get("default")) {
        return ex.clone();
    }
    if let Some(first_enum) = schema
        .get("enum")
        .and_then(Value::as_array)
        .and_then(|a| a.first())
    {
        return first_enum.clone();
    }

    let schema_type = schema
        .get("type")
        .and_then(Value::as_str)
        .unwrap_or_else(|| {
            if schema.get("properties").is_some() {
                "object"
            } else if schema.get("items").is_some() {
                "array"
            } else {
                "string"
            }
        });

    match schema_type {
        "object" => {
            let mut obj = Map::new();
            if let Some(props) = schema.get("properties").and_then(Value::as_object) {
                for (k, prop_schema) in props {
                    obj.insert(
                        k.clone(),
                        synthesize_schema_value(root, prop_schema, visited, depth + 1),
                    );
                }
            }
            Value::Object(obj)
        }
        "array" => {
            if let Some(items) = schema.get("items") {
                Value::Array(vec![synthesize_schema_value(
                    root,
                    items,
                    visited,
                    depth + 1,
                )])
            } else {
                Value::Array(Vec::new())
            }
        }
        "integer" | "number" => Value::Number(0.into()),
        "boolean" => Value::Bool(false),
        _ => Value::String(
            schema
                .get("format")
                .and_then(Value::as_str)
                .map(|f| match f {
                    "email" => "user@example.com",
                    "uuid" => "00000000-0000-0000-0000-000000000000",
                    _ => "string",
                })
                .unwrap_or("string")
                .to_string(),
        ),
    }
}

fn scalar_to_string(v: &Value) -> String {
    match v {
        Value::String(s) => s.clone(),
        Value::Number(n) => n.to_string(),
        Value::Bool(b) => b.to_string(),
        Value::Null => String::new(),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_import_openapi_3_yaml_and_json_with_refs() {
        let dir = tempdir().expect("tempdir");
        workspace::init_workspace(dir.path(), "OpenAPI Test").expect("init");

        let yaml_spec = r##"
openapi: 3.0.3
info:
  title: Pet Store
  version: 1.0.0
servers:
  - url: https://pets.example.com/v1
security:
  - bearerAuth: []
components:
  securitySchemes:
    bearerAuth:
      type: http
      scheme: bearer
  schemas:
    NewPet:
      type: object
      properties:
        name:
          type: string
          example: Mochi
        age:
          type: integer
          example: 2
paths:
  /pets/{petId}:
    get:
      summary: Get Pet
      tags:
        - Pets
      parameters:
        - name: petId
          in: path
          required: true
        - name: verbose
          in: query
          required: true
          schema:
            type: boolean
            default: true
      responses:
        "200":
          description: OK
  /pets:
    post:
      summary: Create Pet
      tags:
        - Pets
      requestBody:
        required: true
        content:
          application/json:
            schema:
              $ref: "#/components/schemas/NewPet"
      responses:
        "201":
          description: Created
"##;

        let summary = import_openapi_3(dir.path(), yaml_spec, None).expect("import openapi");
        assert_eq!(summary.source_name, "Pet Store");
        assert_eq!(summary.target_folder, "pet-store");
        assert_eq!(summary.imported_requests, 2);

        let get_pet =
            workspace::load_request_file(dir.path(), "pet-store/pets/get-pet.yaml").expect("get");
        let h_get = get_pet.http.expect("http get");
        assert_eq!(h_get.url, "https://pets.example.com/v1/pets/{{petId}}");
        assert_eq!(h_get.params[0].key, "verbose");
        assert_eq!(h_get.params[0].value, "true");
        assert_eq!(
            h_get.auth,
            AuthConfig::Bearer {
                token: "{{api_key}}".into()
            }
        );

        let create_pet = workspace::load_request_file(dir.path(), "pet-store/pets/create-pet.yaml")
            .expect("create");
        let h_post = create_pet.http.expect("http post");
        assert_eq!(h_post.method, "POST");
        match h_post.body {
            BodyConfig::Json { content } => {
                assert!(content.contains("Mochi"));
                assert!(content.contains("2"));
            }
            other => panic!("expected json body, got {other:?}"),
        }
    }
}
