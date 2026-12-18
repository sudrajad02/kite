use std::collections::BTreeMap;
use std::fs;
use std::path::{Component, Path, PathBuf};

use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::error::KiteError;
use crate::models::common::{
    ApiKeyLocation, AuthConfig, BodyConfig, HeaderPair, KeyValue, MultipartField,
    MultipartFieldKind, RequestKind,
};
use crate::models::environment::{EnvVariable, EnvironmentData, EnvironmentSummary};
use crate::models::script::{EnvMutation, ScriptConfig};
use crate::models::workspace::{
    HttpRequestData, RequestDocument, ResponseExample, SseConfigData, WorkspaceExampleSummary,
    WorkspaceInfo, WorkspaceNodeKind, WorkspaceTreeNode, WsPresetData, WsRequestData,
};
use crate::models::ws::WsPayloadFormat;

const GITIGNORE_SECRETS_ENTRY: &str = ".kite/secrets.*.yaml";
const FOLDER_META_FILE: &str = "_folder.yaml";

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct YamlFolderMeta {
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    order: Vec<String>,
    #[serde(flatten)]
    extra: BTreeMap<String, serde_yaml_ng::Value>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlWorkspaceConfig {
    version: u32,
    name: String,
    #[serde(default)]
    environments: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum YamlKind {
    Http,
    Sse,
    Ws,
}

impl From<RequestKind> for YamlKind {
    fn from(value: RequestKind) -> Self {
        match value {
            RequestKind::Http => Self::Http,
            RequestKind::Sse => Self::Sse,
            RequestKind::Ws => Self::Ws,
        }
    }
}

impl From<YamlKind> for RequestKind {
    fn from(value: YamlKind) -> Self {
        match value {
            YamlKind::Http => Self::Http,
            YamlKind::Sse => Self::Sse,
            YamlKind::Ws => Self::Ws,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlKeyValue {
    key: String,
    value: String,
    #[serde(default = "default_true")]
    enabled: bool,
}

fn default_true() -> bool {
    true
}

fn default_timeout_ms() -> u64 {
    30_000
}

fn default_retry_ms() -> u64 {
    3_000
}

fn default_ws_reconnect_ms() -> u64 {
    3_000
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum YamlApiKeyAddTo {
    Header,
    Query,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
enum YamlAuth {
    #[default]
    None,
    Bearer {
        token: String,
    },
    Basic {
        username: String,
        password: String,
    },
    ApiKey {
        key: String,
        value: String,
        add_to: YamlApiKeyAddTo,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
enum YamlMultipartKind {
    #[default]
    Text,
    File,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlMultipartField {
    key: String,
    #[serde(default)]
    value: String,
    #[serde(default)]
    kind: YamlMultipartKind,
    #[serde(skip_serializing_if = "Option::is_none")]
    file_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    content_type: Option<String>,
    #[serde(default = "default_true")]
    enabled: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(tag = "type", rename_all = "snake_case")]
enum YamlBody {
    #[default]
    None,
    Json {
        content: String,
    },
    Raw {
        content: String,
        content_type: String,
    },
    FormUrlencoded {
        #[serde(default)]
        fields: Vec<YamlKeyValue>,
    },
    Multipart {
        #[serde(default)]
        fields: Vec<YamlMultipartField>,
    },
    Binary {
        file_path: String,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlHttpSection {
    method: String,
    url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    params: Vec<YamlKeyValue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    headers: Vec<YamlKeyValue>,
    #[serde(default)]
    auth: YamlAuth,
    #[serde(default)]
    body: YamlBody,
    #[serde(default = "default_timeout_ms")]
    timeout_ms: u64,
    #[serde(default = "default_true")]
    verify_tls: bool,
    #[serde(default = "default_true")]
    follow_redirects: bool,
    #[serde(default = "default_true")]
    use_cookie_jar: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlSseSection {
    #[serde(default)]
    auto_reconnect: bool,
    #[serde(default = "default_retry_ms")]
    retry_ms: u64,
    #[serde(skip_serializing_if = "Option::is_none")]
    last_event_id: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
enum YamlWsFormat {
    Text,
    Json,
    BinaryHex,
    BinaryBase64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlWsPreset {
    name: String,
    format: YamlWsFormat,
    payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlWsSection {
    url: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    headers: Vec<YamlKeyValue>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    subprotocols: Vec<String>,
    #[serde(default)]
    auth: YamlAuth,
    #[serde(default = "default_true")]
    verify_tls: bool,
    #[serde(default)]
    auto_reconnect: bool,
    #[serde(default = "default_ws_reconnect_ms")]
    reconnect_delay_ms: u64,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    presets: Vec<YamlWsPreset>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct YamlScriptsSection {
    #[serde(skip_serializing_if = "Option::is_none")]
    pre_request: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    post_response: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlHeaderPair {
    key: String,
    value: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlResponseExample {
    name: String,
    status: u16,
    #[serde(default)]
    status_text: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    headers: Vec<YamlHeaderPair>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    content_type: Option<String>,
    #[serde(default)]
    body: String,
    #[serde(default)]
    created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct YamlRequestFile {
    version: u32,
    kind: YamlKind,
    name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    http: Option<YamlHttpSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    sse: Option<YamlSseSection>,
    #[serde(skip_serializing_if = "Option::is_none")]
    ws: Option<YamlWsSection>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    scripts: Option<YamlScriptsSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    examples: Vec<YamlResponseExample>,
}

fn to_yaml_kv(items: &[KeyValue]) -> Vec<YamlKeyValue> {
    items
        .iter()
        .map(|kv| YamlKeyValue {
            key: kv.key.clone(),
            value: kv.value.clone(),
            enabled: kv.enabled,
        })
        .collect()
}

fn from_yaml_kv(items: Vec<YamlKeyValue>) -> Vec<KeyValue> {
    items
        .into_iter()
        .map(|kv| KeyValue {
            id: Uuid::new_v4().to_string(),
            key: kv.key,
            value: kv.value,
            enabled: kv.enabled,
        })
        .collect()
}

fn to_yaml_auth(auth: &AuthConfig) -> YamlAuth {
    match auth {
        AuthConfig::None => YamlAuth::None,
        AuthConfig::Bearer { token } => YamlAuth::Bearer {
            token: token.clone(),
        },
        AuthConfig::Basic { username, password } => YamlAuth::Basic {
            username: username.clone(),
            password: password.clone(),
        },
        AuthConfig::ApiKey { key, value, add_to } => YamlAuth::ApiKey {
            key: key.clone(),
            value: value.clone(),
            add_to: match add_to {
                ApiKeyLocation::Header => YamlApiKeyAddTo::Header,
                ApiKeyLocation::Query => YamlApiKeyAddTo::Query,
            },
        },
    }
}

fn from_yaml_auth(auth: YamlAuth) -> AuthConfig {
    match auth {
        YamlAuth::None => AuthConfig::None,
        YamlAuth::Bearer { token } => AuthConfig::Bearer { token },
        YamlAuth::Basic { username, password } => AuthConfig::Basic { username, password },
        YamlAuth::ApiKey { key, value, add_to } => AuthConfig::ApiKey {
            key,
            value,
            add_to: match add_to {
                YamlApiKeyAddTo::Header => ApiKeyLocation::Header,
                YamlApiKeyAddTo::Query => ApiKeyLocation::Query,
            },
        },
    }
}

fn to_yaml_body(body: &BodyConfig) -> YamlBody {
    match body {
        BodyConfig::None => YamlBody::None,
        BodyConfig::Json { content } => YamlBody::Json {
            content: content.clone(),
        },
        BodyConfig::Raw {
            content,
            content_type,
        } => YamlBody::Raw {
            content: content.clone(),
            content_type: content_type.clone(),
        },
        BodyConfig::FormUrlEncoded { fields } => YamlBody::FormUrlencoded {
            fields: to_yaml_kv(fields),
        },
        BodyConfig::Multipart { fields } => YamlBody::Multipart {
            fields: fields
                .iter()
                .map(|f| YamlMultipartField {
                    key: f.key.clone(),
                    value: f.value.clone(),
                    kind: match f.kind {
                        MultipartFieldKind::Text => YamlMultipartKind::Text,
                        MultipartFieldKind::File => YamlMultipartKind::File,
                    },
                    file_path: f.file_path.clone(),
                    content_type: f.content_type.clone(),
                    enabled: f.enabled,
                })
                .collect(),
        },
        BodyConfig::Binary { file_path } => YamlBody::Binary {
            file_path: file_path.clone(),
        },
    }
}

fn from_yaml_body(body: YamlBody) -> BodyConfig {
    match body {
        YamlBody::None => BodyConfig::None,
        YamlBody::Json { content } => BodyConfig::Json { content },
        YamlBody::Raw {
            content,
            content_type,
        } => BodyConfig::Raw {
            content,
            content_type,
        },
        YamlBody::FormUrlencoded { fields } => BodyConfig::FormUrlEncoded {
            fields: from_yaml_kv(fields),
        },
        YamlBody::Multipart { fields } => BodyConfig::Multipart {
            fields: fields
                .into_iter()
                .map(|f| MultipartField {
                    id: Uuid::new_v4().to_string(),
                    key: f.key,
                    value: f.value,
                    kind: match f.kind {
                        YamlMultipartKind::Text => MultipartFieldKind::Text,
                        YamlMultipartKind::File => MultipartFieldKind::File,
                    },
                    file_path: f.file_path,
                    content_type: f.content_type,
                    enabled: f.enabled,
                })
                .collect(),
        },
        YamlBody::Binary { file_path } => BodyConfig::Binary { file_path },
    }
}

fn doc_to_yaml(doc: &RequestDocument) -> YamlRequestFile {
    YamlRequestFile {
        version: doc.version.max(1),
        kind: doc.kind.into(),
        name: doc.name.clone(),
        http: doc.http.as_ref().map(|h| YamlHttpSection {
            method: h.method.clone(),
            url: h.url.clone(),
            params: to_yaml_kv(&h.params),
            headers: to_yaml_kv(&h.headers),
            auth: to_yaml_auth(&h.auth),
            body: to_yaml_body(&h.body),
            timeout_ms: h.timeout_ms,
            verify_tls: h.verify_tls,
            follow_redirects: h.follow_redirects,
            use_cookie_jar: h.use_cookie_jar,
        }),
        sse: doc.sse.as_ref().map(|s| YamlSseSection {
            auto_reconnect: s.auto_reconnect,
            retry_ms: s.retry_ms,
            last_event_id: s.last_event_id.clone(),
        }),
        ws: doc.ws.as_ref().map(|w| YamlWsSection {
            url: w.url.clone(),
            headers: to_yaml_kv(&w.headers),
            subprotocols: w.subprotocols.clone(),
            auth: to_yaml_auth(&w.auth),
            verify_tls: w.verify_tls,
            auto_reconnect: w.auto_reconnect,
            reconnect_delay_ms: w.reconnect_delay_ms,
            presets: w
                .presets
                .iter()
                .map(|p| YamlWsPreset {
                    name: p.name.clone(),
                    format: match p.format {
                        WsPayloadFormat::Text => YamlWsFormat::Text,
                        WsPayloadFormat::Json => YamlWsFormat::Json,
                        WsPayloadFormat::BinaryHex => YamlWsFormat::BinaryHex,
                        WsPayloadFormat::BinaryBase64 => YamlWsFormat::BinaryBase64,
                    },
                    payload: p.payload.clone(),
                })
                .collect(),
        }),
        scripts: doc.scripts.as_ref().and_then(|sc| {
            if sc.is_empty() {
                None
            } else {
                Some(YamlScriptsSection {
                    pre_request: sc.pre_request.clone().filter(|s| !s.trim().is_empty()),
                    post_response: sc.post_response.clone().filter(|s| !s.trim().is_empty()),
                })
            }
        }),
        examples: doc
            .examples
            .iter()
            .map(|ex| YamlResponseExample {
                name: ex.name.clone(),
                status: ex.status,
                status_text: ex.status_text.clone(),
                headers: ex
                    .headers
                    .iter()
                    .map(|h| YamlHeaderPair {
                        key: h.key.clone(),
                        value: h.value.clone(),
                    })
                    .collect(),
                content_type: ex.content_type.clone(),
                body: ex.body.clone(),
                created_at_ms: ex.created_at_ms,
            })
            .collect(),
    }
}

fn yaml_to_doc(file: YamlRequestFile) -> RequestDocument {
    RequestDocument {
        version: file.version,
        kind: file.kind.into(),
        name: file.name,
        http: file.http.map(|h| HttpRequestData {
            method: h.method,
            url: h.url,
            params: from_yaml_kv(h.params),
            headers: from_yaml_kv(h.headers),
            auth: from_yaml_auth(h.auth),
            body: from_yaml_body(h.body),
            timeout_ms: h.timeout_ms,
            verify_tls: h.verify_tls,
            follow_redirects: h.follow_redirects,
            use_cookie_jar: h.use_cookie_jar,
        }),
        sse: file.sse.map(|s| SseConfigData {
            auto_reconnect: s.auto_reconnect,
            retry_ms: s.retry_ms,
            last_event_id: s.last_event_id,
        }),
        ws: file.ws.map(|w| WsRequestData {
            url: w.url,
            headers: from_yaml_kv(w.headers),
            subprotocols: w.subprotocols,
            auth: from_yaml_auth(w.auth),
            verify_tls: w.verify_tls,
            auto_reconnect: w.auto_reconnect,
            reconnect_delay_ms: w.reconnect_delay_ms,
            presets: w
                .presets
                .into_iter()
                .map(|p| WsPresetData {
                    name: p.name,
                    format: match p.format {
                        YamlWsFormat::Text => WsPayloadFormat::Text,
                        YamlWsFormat::Json => WsPayloadFormat::Json,
                        YamlWsFormat::BinaryHex => WsPayloadFormat::BinaryHex,
                        YamlWsFormat::BinaryBase64 => WsPayloadFormat::BinaryBase64,
                    },
                    payload: p.payload,
                })
                .collect(),
        }),
        scripts: file.scripts.map(|sc| ScriptConfig {
            pre_request: sc.pre_request,
            post_response: sc.post_response,
        }),
        examples: file
            .examples
            .into_iter()
            .map(|ex| ResponseExample {
                id: Uuid::new_v4().to_string(),
                name: ex.name,
                status: ex.status,
                status_text: ex.status_text,
                headers: ex
                    .headers
                    .into_iter()
                    .map(|h| HeaderPair {
                        key: h.key,
                        value: h.value,
                    })
                    .collect(),
                content_type: ex.content_type,
                body: ex.body,
                created_at_ms: ex.created_at_ms,
            })
            .collect(),
    }
}

/// Ensures `.gitignore` contains `.kite/secrets.*.yaml` without duplicating the entry.
pub fn ensure_gitignore(workspace_root: &Path) -> Result<(), KiteError> {
    let gitignore_path = workspace_root.join(".gitignore");
    let existing = if gitignore_path.exists() {
        fs::read_to_string(&gitignore_path)?
    } else {
        String::new()
    };

    let has_entry = existing
        .lines()
        .any(|line| line.trim() == GITIGNORE_SECRETS_ENTRY);
    if !has_entry {
        let mut updated = existing;
        if !updated.is_empty() && !updated.ends_with('\n') {
            updated.push('\n');
        }
        updated.push_str(GITIGNORE_SECRETS_ENTRY);
        updated.push('\n');
        fs::write(&gitignore_path, updated)?;
    }

    Ok(())
}

/// Initializes a new Kite workspace folder with `kite.yaml`, `collections/`, `environments/`, `.kite/`, and `.gitignore`.
pub fn init_workspace(dir: &Path, name: &str) -> Result<WorkspaceInfo, KiteError> {
    let trimmed_name = name.trim();
    if trimmed_name.is_empty() {
        return Err(KiteError::Workspace(
            "Workspace name cannot be empty".to_string(),
        ));
    }

    fs::create_dir_all(dir)?;
    fs::create_dir_all(dir.join("collections"))?;
    fs::create_dir_all(dir.join("environments"))?;
    fs::create_dir_all(dir.join(".kite"))?;
    ensure_gitignore(dir)?;

    let cfg = YamlWorkspaceConfig {
        version: 1,
        name: trimmed_name.to_string(),
        environments: vec![],
    };
    let cfg_path = dir.join("kite.yaml");
    if !cfg_path.exists() {
        let yaml = serde_yaml_ng::to_string(&cfg)?;
        fs::write(&cfg_path, yaml)?;
    }

    open_workspace(dir)
}

/// Seeds a ready-to-use default workspace with example HTTP, SSE, and WebSocket requests if `kite.yaml` is missing.
pub fn seed_default_workspace(dir: &Path) -> Result<WorkspaceInfo, KiteError> {
    if dir.join("kite.yaml").exists() {
        return open_workspace(dir);
    }

    init_workspace(dir, "Default Workspace")?;
    create_folder(dir, "examples")?;

    let http_doc = RequestDocument {
        version: 1,
        kind: RequestKind::Http,
        name: "Get Sample JSON".to_string(),
        http: Some(HttpRequestData {
            method: "GET".to_string(),
            url: "https://httpbin.org/get".to_string(),
            params: vec![KeyValue {
                id: Uuid::new_v4().to_string(),
                key: "client".to_string(),
                value: "kite".to_string(),
                enabled: true,
            }],
            headers: vec![KeyValue {
                id: Uuid::new_v4().to_string(),
                key: "Accept".to_string(),
                value: "application/json".to_string(),
                enabled: true,
            }],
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
        examples: Vec::new(),
    };
    save_request_file(dir, "examples/get-sample.yaml", &http_doc)?;

    let sse_doc = RequestDocument {
        version: 1,
        kind: RequestKind::Sse,
        name: "SSE POST Stream".to_string(),
        http: Some(HttpRequestData {
            method: "POST".to_string(),
            url: "https://echo.websocket.events/.sse".to_string(),
            params: vec![],
            headers: vec![KeyValue {
                id: Uuid::new_v4().to_string(),
                key: "Content-Type".to_string(),
                value: "application/json".to_string(),
                enabled: true,
            }],
            auth: AuthConfig::None,
            body: BodyConfig::Json {
                content: "{\n  \"stream\": true,\n  \"prompt\": \"Hello from Kite\"\n}".to_string(),
            },
            timeout_ms: 30_000,
            verify_tls: true,
            follow_redirects: true,
            use_cookie_jar: true,
        }),
        sse: Some(SseConfigData {
            auto_reconnect: true,
            retry_ms: 3000,
            last_event_id: None,
        }),
        ws: None,
        scripts: None,
        examples: Vec::new(),
    };
    save_request_file(dir, "examples/sse-stream.yaml", &sse_doc)?;

    let ws_doc = RequestDocument {
        version: 1,
        kind: RequestKind::Ws,
        name: "WebSocket Echo".to_string(),
        http: None,
        sse: None,
        ws: Some(WsRequestData {
            url: "wss://echo.websocket.events".to_string(),
            headers: vec![],
            subprotocols: vec![],
            auth: AuthConfig::None,
            verify_tls: true,
            auto_reconnect: false,
            reconnect_delay_ms: 3000,
            presets: vec![],
        }),
        scripts: None,
        examples: Vec::new(),
    };
    save_request_file(dir, "examples/ws-echo.yaml", &ws_doc)?;

    save_environment(
        dir,
        &EnvironmentData {
            slug: "dev".to_string(),
            name: "Development".to_string(),
            variables: vec![
                EnvVariable {
                    id: Uuid::new_v4().to_string(),
                    key: "base_url".to_string(),
                    value: "https://httpbin.org".to_string(),
                    is_secret: false,
                },
                EnvVariable {
                    id: Uuid::new_v4().to_string(),
                    key: "ws_url".to_string(),
                    value: "wss://echo.websocket.events".to_string(),
                    is_secret: false,
                },
                EnvVariable {
                    id: Uuid::new_v4().to_string(),
                    key: "api_key".to_string(),
                    value: String::new(),
                    is_secret: true,
                },
            ],
        },
    )?;

    open_workspace(dir)
}

pub fn open_workspace(dir: &Path) -> Result<WorkspaceInfo, KiteError> {
    let cfg_path = dir.join("kite.yaml");
    if !cfg_path.exists() {
        return Err(KiteError::Workspace(format!(
            "No kite.yaml found in '{}'",
            dir.display()
        )));
    }

    let raw = fs::read_to_string(&cfg_path)?;
    let cfg: YamlWorkspaceConfig = serde_yaml_ng::from_str(&raw)?;
    fs::create_dir_all(dir.join("collections"))?;
    ensure_gitignore(dir)?;

    let tree = list_workspace_tree(dir)?;
    let canonical_root = fs::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());

    Ok(WorkspaceInfo {
        root_path: canonical_root.to_string_lossy().to_string(),
        name: cfg.name,
        environments: cfg.environments,
        tree,
    })
}

/// Renames the workspace display name inside `kite.yaml` without moving its directory on disk.
pub fn rename_workspace(dir: &Path, new_name: &str) -> Result<WorkspaceInfo, KiteError> {
    let trimmed = new_name.trim();
    if trimmed.is_empty() {
        return Err(KiteError::Workspace(
            "Workspace name cannot be empty".to_string(),
        ));
    }

    let cfg_path = dir.join("kite.yaml");
    if !cfg_path.exists() {
        return Err(KiteError::Workspace(format!(
            "No kite.yaml found in '{}'",
            dir.display()
        )));
    }

    let raw = fs::read_to_string(&cfg_path)?;
    let mut cfg: YamlWorkspaceConfig = serde_yaml_ng::from_str(&raw)?;
    cfg.name = trimmed.to_string();
    let yaml = serde_yaml_ng::to_string(&cfg)?;
    fs::write(&cfg_path, yaml)?;

    open_workspace(dir)
}

fn entry_name_from_rel(rel_path: &str) -> &str {
    rel_path.rsplit('/').next().unwrap_or(rel_path)
}

fn read_folder_meta(dir: &Path) -> YamlFolderMeta {
    let meta_path = dir.join(FOLDER_META_FILE);
    if !meta_path.exists() {
        return YamlFolderMeta::default();
    }
    fs::read_to_string(&meta_path)
        .ok()
        .and_then(|raw| serde_yaml_ng::from_str::<YamlFolderMeta>(&raw).ok())
        .unwrap_or_default()
}

fn write_folder_meta(dir: &Path, meta: &YamlFolderMeta) -> Result<(), KiteError> {
    let meta_path = dir.join(FOLDER_META_FILE);
    if meta.order.is_empty() && meta.extra.is_empty() {
        if meta_path.exists() {
            fs::remove_file(&meta_path)?;
        }
        return Ok(());
    }
    let yaml = serde_yaml_ng::to_string(meta)?;
    fs::write(&meta_path, yaml)?;
    Ok(())
}

fn save_folder_order(dir: &Path, order: Vec<String>) -> Result<(), KiteError> {
    let mut meta = read_folder_meta(dir);
    meta.order = order;
    write_folder_meta(dir, &meta)
}

fn remove_from_folder_order_if_present(dir: &Path, entry_name: &str) -> Result<(), KiteError> {
    if !dir.join(FOLDER_META_FILE).exists() {
        return Ok(());
    }
    let mut meta = read_folder_meta(dir);
    let prev_len = meta.order.len();
    meta.order.retain(|item| item != entry_name);
    if meta.order.len() != prev_len {
        write_folder_meta(dir, &meta)?;
    }
    Ok(())
}

fn sync_folder_order_on_rename(
    old_parent: Option<&Path>,
    old_name: &str,
    new_parent: Option<&Path>,
    new_name: &str,
) -> Result<(), KiteError> {
    match (old_parent, new_parent) {
        (Some(op), Some(np)) if op == np => {
            if op.join(FOLDER_META_FILE).exists() {
                let mut meta = read_folder_meta(op);
                let mut changed = false;
                for item in &mut meta.order {
                    if item == old_name {
                        *item = new_name.to_string();
                        changed = true;
                    }
                }
                if changed {
                    write_folder_meta(op, &meta)?;
                }
            }
        }
        (op, np) => {
            if let Some(dir) = op {
                remove_from_folder_order_if_present(dir, old_name)?;
            }
            if let Some(dir) = np {
                if dir.join(FOLDER_META_FILE).exists() {
                    let mut meta = read_folder_meta(dir);
                    if !meta.order.iter().any(|item| item == new_name) {
                        meta.order.push(new_name.to_string());
                        write_folder_meta(dir, &meta)?;
                    }
                }
            }
        }
    }
    Ok(())
}

pub fn list_workspace_tree(workspace_root: &Path) -> Result<Vec<WorkspaceTreeNode>, KiteError> {
    let collections_dir = workspace_root.join("collections");
    if !collections_dir.exists() {
        return Ok(Vec::new());
    }
    scan_dir_entries(&collections_dir, &collections_dir, true)
}

fn scan_dir_entries(
    collections_root: &Path,
    current_dir: &Path,
    recurse: bool,
) -> Result<Vec<WorkspaceTreeNode>, KiteError> {
    let mut items = Vec::new();

    for entry in fs::read_dir(current_dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();

        if file_name.starts_with('.') {
            continue;
        }

        let rel = path
            .strip_prefix(collections_root)
            .map_err(|e| KiteError::Workspace(e.to_string()))?
            .to_string_lossy()
            .replace('\\', "/");

        if path.is_dir() {
            let children = if recurse {
                scan_dir_entries(collections_root, &path, true)?
            } else {
                Vec::new()
            };
            items.push(WorkspaceTreeNode {
                node_type: WorkspaceNodeKind::Folder,
                rel_path: rel,
                name: file_name,
                kind: None,
                method: None,
                children,
                examples: Vec::new(),
            });
        } else if (file_name.ends_with(".yaml") || file_name.ends_with(".yml"))
            && file_name != FOLDER_META_FILE
        {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_yaml_ng::from_str::<YamlRequestFile>(&raw) {
                    let method = parsed.http.as_ref().map(|h| h.method.clone());
                    let examples = parsed
                        .examples
                        .into_iter()
                        .map(|ex| WorkspaceExampleSummary {
                            name: ex.name,
                            status: ex.status,
                        })
                        .collect();
                    items.push(WorkspaceTreeNode {
                        node_type: WorkspaceNodeKind::Request,
                        rel_path: rel,
                        name: parsed.name,
                        kind: Some(parsed.kind.into()),
                        method,
                        children: Vec::new(),
                        examples,
                    });
                }
            }
        }
    }

    let meta = read_folder_meta(current_dir);
    let mut order_map: std::collections::HashMap<&str, usize> = std::collections::HashMap::new();
    for (idx, name) in meta.order.iter().enumerate() {
        order_map.entry(name.as_str()).or_insert(idx);
    }

    items.sort_by(|a, b| {
        let a_key = entry_name_from_rel(&a.rel_path);
        let b_key = entry_name_from_rel(&b.rel_path);
        match (order_map.get(a_key), order_map.get(b_key)) {
            (Some(ai), Some(bi)) => ai.cmp(bi),
            (Some(_), None) => std::cmp::Ordering::Less,
            (None, Some(_)) => std::cmp::Ordering::Greater,
            (None, None) => {
                let a_rank = usize::from(a.node_type != WorkspaceNodeKind::Folder);
                let b_rank = usize::from(b.node_type != WorkspaceNodeKind::Folder);
                a_rank
                    .cmp(&b_rank)
                    .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                    .then_with(|| a_key.to_lowercase().cmp(&b_key.to_lowercase()))
            }
        }
    });
    Ok(items)
}

fn normalized_rel_segments(rel_path: &str) -> Result<Vec<String>, KiteError> {
    let trimmed = rel_path.trim().replace('\\', "/");
    if trimmed.is_empty() {
        return Err(KiteError::PathTraversal("Path cannot be empty".to_string()));
    }

    let rel = Path::new(&trimmed);
    if rel.is_absolute() {
        return Err(KiteError::PathTraversal(rel_path.to_string()));
    }

    let mut segments = Vec::new();
    for comp in rel.components() {
        match comp {
            Component::Normal(part) => segments.push(part.to_string_lossy().to_string()),
            Component::CurDir => {}
            Component::ParentDir | Component::RootDir | Component::Prefix(_) => {
                return Err(KiteError::PathTraversal(rel_path.to_string()));
            }
        }
    }

    if segments.is_empty() {
        return Err(KiteError::PathTraversal("Path cannot be empty".to_string()));
    }

    Ok(segments)
}

/// Validates that `rel_path` stays strictly inside `<workspace_root>/collections`.
fn resolve_safe_collection_path(
    workspace_root: &Path,
    rel_path: &str,
    must_exist: bool,
) -> Result<PathBuf, KiteError> {
    let segments = normalized_rel_segments(rel_path)?;
    let mut normalized_rel = PathBuf::new();
    for seg in segments {
        normalized_rel.push(seg);
    }

    let collections_dir = workspace_root.join("collections");
    fs::create_dir_all(&collections_dir)?;
    let canonical_collections = fs::canonicalize(&collections_dir)?;
    let target = canonical_collections.join(&normalized_rel);

    if must_exist {
        if !target.exists() {
            return Err(KiteError::NotFound(rel_path.to_string()));
        }
        let canonical_target = fs::canonicalize(&target)?;
        if !canonical_target.starts_with(&canonical_collections) {
            return Err(KiteError::PathTraversal(rel_path.to_string()));
        }
        Ok(canonical_target)
    } else {
        // Walk up until an existing ancestor is found and verify it resolves inside collections.
        let mut probe = target.as_path();
        while !probe.exists() {
            match probe.parent() {
                Some(parent) => probe = parent,
                None => return Err(KiteError::PathTraversal(rel_path.to_string())),
            }
        }
        let canonical_ancestor = fs::canonicalize(probe)?;
        if !canonical_ancestor.starts_with(&canonical_collections) {
            return Err(KiteError::PathTraversal(rel_path.to_string()));
        }
        Ok(target)
    }
}

pub fn load_request_file(
    workspace_root: &Path,
    rel_path: &str,
) -> Result<RequestDocument, KiteError> {
    let target = resolve_safe_collection_path(workspace_root, rel_path, true)?;
    let raw = fs::read_to_string(target)?;
    let parsed: YamlRequestFile = serde_yaml_ng::from_str(&raw)?;
    Ok(yaml_to_doc(parsed))
}

pub fn save_request_file(
    workspace_root: &Path,
    rel_path: &str,
    doc: &RequestDocument,
) -> Result<(), KiteError> {
    let normalized = if rel_path.ends_with(".yaml") || rel_path.ends_with(".yml") {
        rel_path.to_string()
    } else {
        format!("{rel_path}.yaml")
    };
    let target = resolve_safe_collection_path(workspace_root, &normalized, false)?;
    if let Some(parent) = target.parent() {
        fs::create_dir_all(parent)?;
    }
    let yaml_struct = doc_to_yaml(doc);
    let yaml = serde_yaml_ng::to_string(&yaml_struct)?;
    fs::write(target, yaml)?;
    Ok(())
}

pub fn create_folder(workspace_root: &Path, rel_path: &str) -> Result<(), KiteError> {
    let target = resolve_safe_collection_path(workspace_root, rel_path, false)?;
    fs::create_dir_all(target)?;
    Ok(())
}

pub fn delete_entry(workspace_root: &Path, rel_path: &str) -> Result<(), KiteError> {
    let target = resolve_safe_collection_path(workspace_root, rel_path, true)?;
    let parent_dir = target.parent().map(|p| p.to_path_buf());
    let entry_name = target.file_name().map(|n| n.to_string_lossy().to_string());
    if target.is_dir() {
        fs::remove_dir_all(&target)?;
    } else {
        fs::remove_file(&target)?;
    }
    if let (Some(parent), Some(name)) = (parent_dir.as_deref(), entry_name.as_deref()) {
        remove_from_folder_order_if_present(parent, name)?;
    }
    Ok(())
}

pub fn rename_entry(
    workspace_root: &Path,
    old_rel_path: &str,
    new_rel_path: &str,
) -> Result<(), KiteError> {
    let old_segments = normalized_rel_segments(old_rel_path)?;
    let new_segments = normalized_rel_segments(new_rel_path)?;
    let old_target = resolve_safe_collection_path(workspace_root, old_rel_path, true)?;
    let new_target = resolve_safe_collection_path(workspace_root, new_rel_path, false)?;

    if old_target.is_dir()
        && new_segments.len() > old_segments.len()
        && new_segments[..old_segments.len()] == old_segments[..]
    {
        return Err(KiteError::Workspace(
            "Cannot move a folder into itself or a subfolder".to_string(),
        ));
    }

    if new_target.exists() {
        return Err(KiteError::Workspace(format!(
            "Target '{new_rel_path}' already exists"
        )));
    }
    if let Some(parent) = new_target.parent() {
        fs::create_dir_all(parent)?;
    }
    let old_parent = old_target.parent().map(|p| p.to_path_buf());
    let new_parent = new_target.parent().map(|p| p.to_path_buf());
    let old_name = old_segments.last().cloned().unwrap_or_default();
    let new_name = new_segments.last().cloned().unwrap_or_default();
    fs::rename(&old_target, &new_target)?;
    sync_folder_order_on_rename(
        old_parent.as_deref(),
        &old_name,
        new_parent.as_deref(),
        &new_name,
    )?;
    Ok(())
}

/// Moves a request or folder to `target_folder_rel_path` (empty = root `collections/`)
/// and/or reorders it at `target_index` (slot index in the pre-move child list) via `_folder.yaml`.
pub fn move_entry(
    workspace_root: &Path,
    source_rel_path: &str,
    target_folder_rel_path: &str,
    target_index: Option<usize>,
) -> Result<String, KiteError> {
    let source_segments = normalized_rel_segments(source_rel_path)?;
    let source_name = source_segments
        .last()
        .cloned()
        .ok_or_else(|| KiteError::PathTraversal(source_rel_path.to_string()))?;
    let source_parent_rel = if source_segments.len() > 1 {
        source_segments[..source_segments.len() - 1].join("/")
    } else {
        String::new()
    };

    let source_target = resolve_safe_collection_path(workspace_root, source_rel_path, true)?;

    let collections_dir = workspace_root.join("collections");
    fs::create_dir_all(&collections_dir)?;
    let canonical_collections = fs::canonicalize(&collections_dir)?;

    let (target_segments, target_folder_rel, target_dir) =
        if target_folder_rel_path.trim().is_empty() {
            (Vec::new(), String::new(), canonical_collections.clone())
        } else {
            let segs = normalized_rel_segments(target_folder_rel_path)?;
            let joined = segs.join("/");
            let dir = resolve_safe_collection_path(workspace_root, &joined, true)?;
            if !dir.is_dir() {
                return Err(KiteError::Workspace(format!(
                    "Target '{joined}' is not a folder"
                )));
            }
            (segs, joined, dir)
        };

    if source_target.is_dir()
        && target_segments.len() >= source_segments.len()
        && target_segments[..source_segments.len()] == source_segments[..]
    {
        return Err(KiteError::Workspace(
            "Cannot move a folder into itself or a subfolder".to_string(),
        ));
    }

    let new_rel_path = if target_folder_rel.is_empty() {
        source_name.clone()
    } else {
        format!("{target_folder_rel}/{source_name}")
    };

    let mut target_entries: Vec<String> =
        scan_dir_entries(&canonical_collections, &target_dir, false)?
            .into_iter()
            .map(|n| entry_name_from_rel(&n.rel_path).to_string())
            .collect();

    if source_parent_rel == target_folder_rel {
        if let Some(old_idx) = target_entries.iter().position(|n| n == &source_name) {
            let mut insert_idx = target_index
                .unwrap_or(target_entries.len())
                .min(target_entries.len());
            if insert_idx > old_idx {
                insert_idx -= 1;
            }
            let item = target_entries.remove(old_idx);
            target_entries.insert(insert_idx.min(target_entries.len()), item);
            save_folder_order(&target_dir, target_entries)?;
        }
        return Ok(new_rel_path);
    }

    let new_target = resolve_safe_collection_path(workspace_root, &new_rel_path, false)?;
    if new_target.exists() {
        return Err(KiteError::Workspace(format!(
            "Target '{new_rel_path}' already exists"
        )));
    }

    let source_parent_dir = source_target.parent().map(|p| p.to_path_buf());
    fs::rename(&source_target, &new_target)?;
    if let Some(sp) = source_parent_dir.as_deref() {
        remove_from_folder_order_if_present(sp, &source_name)?;
    }

    let has_custom_order = target_dir.join(FOLDER_META_FILE).exists();
    if has_custom_order || target_index.is_some() {
        let insert_idx = target_index
            .unwrap_or(target_entries.len())
            .min(target_entries.len());
        target_entries.insert(insert_idx, source_name);
        save_folder_order(&target_dir, target_entries)?;
    }

    Ok(new_rel_path)
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
struct YamlEnvironmentFile {
    name: String,
    #[serde(default)]
    variables: BTreeMap<String, String>,
    #[serde(default)]
    secrets: Vec<String>,
}

pub fn validate_env_slug(slug: &str) -> Result<String, KiteError> {
    let normalized = slug.trim().to_ascii_lowercase();
    if normalized.is_empty()
        || !normalized
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err(KiteError::PathTraversal(format!(
            "Invalid environment slug '{slug}'"
        )));
    }
    Ok(normalized)
}

fn read_secret_map(
    workspace_root: &Path,
    slug: &str,
) -> Result<BTreeMap<String, String>, KiteError> {
    let secret_path = workspace_root
        .join(".kite")
        .join(format!("secrets.{slug}.yaml"));
    if !secret_path.exists() {
        return Ok(BTreeMap::new());
    }
    let raw = fs::read_to_string(&secret_path)?;
    if raw.trim().is_empty() {
        return Ok(BTreeMap::new());
    }
    let map: BTreeMap<String, String> = serde_yaml_ng::from_str(&raw)?;
    Ok(map)
}

fn sync_workspace_environments(workspace_root: &Path) -> Result<Vec<String>, KiteError> {
    let env_dir = workspace_root.join("environments");
    let mut slugs = Vec::new();
    if env_dir.exists() {
        for entry in fs::read_dir(&env_dir)? {
            let entry = entry?;
            let path = entry.path();
            if path.is_file() {
                if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
                    if ext == "yaml" || ext == "yml" {
                        if let Some(stem) = path.file_stem().and_then(|s| s.to_str()) {
                            if let Ok(valid) = validate_env_slug(stem) {
                                slugs.push(valid);
                            }
                        }
                    }
                }
            }
        }
    }
    slugs.sort();
    slugs.dedup();

    let cfg_path = workspace_root.join("kite.yaml");
    if cfg_path.exists() {
        let raw = fs::read_to_string(&cfg_path)?;
        let mut cfg: YamlWorkspaceConfig = serde_yaml_ng::from_str(&raw)?;
        cfg.environments = slugs.clone();
        let yaml = serde_yaml_ng::to_string(&cfg)?;
        fs::write(&cfg_path, yaml)?;
    }

    Ok(slugs)
}

pub fn list_environments(workspace_root: &Path) -> Result<Vec<EnvironmentSummary>, KiteError> {
    let env_dir = workspace_root.join("environments");
    if !env_dir.exists() {
        return Ok(Vec::new());
    }

    let mut summaries = Vec::new();
    for entry in fs::read_dir(&env_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let Some(ext) = path.extension().and_then(|e| e.to_str()) else {
            continue;
        };
        if ext != "yaml" && ext != "yml" {
            continue;
        }
        let Some(stem) = path.file_stem().and_then(|s| s.to_str()) else {
            continue;
        };
        let Ok(slug) = validate_env_slug(stem) else {
            continue;
        };
        if let Ok(raw) = fs::read_to_string(&path) {
            if let Ok(parsed) = serde_yaml_ng::from_str::<YamlEnvironmentFile>(&raw) {
                summaries.push(EnvironmentSummary {
                    slug,
                    name: parsed.name,
                    variable_count: parsed.variables.len(),
                    secret_count: parsed.secrets.len(),
                });
            }
        }
    }

    summaries.sort_by_key(|s| s.slug.clone());
    Ok(summaries)
}

pub fn load_environment(workspace_root: &Path, slug: &str) -> Result<EnvironmentData, KiteError> {
    let valid_slug = validate_env_slug(slug)?;
    let env_path = workspace_root
        .join("environments")
        .join(format!("{valid_slug}.yaml"));
    if !env_path.exists() {
        return Err(KiteError::NotFound(format!(
            "Environment '{valid_slug}' not found"
        )));
    }

    let raw = fs::read_to_string(&env_path)?;
    let parsed: YamlEnvironmentFile = serde_yaml_ng::from_str(&raw)?;
    let secrets_map = read_secret_map(workspace_root, &valid_slug)?;

    let mut variables = Vec::with_capacity(parsed.variables.len() + parsed.secrets.len());
    for (k, v) in parsed.variables {
        variables.push(EnvVariable {
            id: Uuid::new_v4().to_string(),
            key: k,
            value: v,
            is_secret: false,
        });
    }
    for key in parsed.secrets {
        let val = secrets_map.get(&key).cloned().unwrap_or_default();
        variables.push(EnvVariable {
            id: Uuid::new_v4().to_string(),
            key,
            value: val,
            is_secret: true,
        });
    }

    Ok(EnvironmentData {
        slug: valid_slug,
        name: parsed.name,
        variables,
    })
}

/// Saves public variables & secret key names to `environments/<slug>.yaml` and
/// writes raw secret values strictly to gitignored `.kite/secrets.<slug>.yaml`.
pub fn save_environment(
    workspace_root: &Path,
    env: &EnvironmentData,
) -> Result<EnvironmentData, KiteError> {
    let valid_slug = validate_env_slug(&env.slug)?;
    let display_name = env.name.trim();
    if display_name.is_empty() {
        return Err(KiteError::Workspace(
            "Environment name cannot be empty".to_string(),
        ));
    }

    fs::create_dir_all(workspace_root.join("environments"))?;
    fs::create_dir_all(workspace_root.join(".kite"))?;
    ensure_gitignore(workspace_root)?;

    let mut public_vars = BTreeMap::new();
    let mut secret_keys = Vec::new();
    let mut secret_values = BTreeMap::new();

    for var in &env.variables {
        let key = var.key.trim();
        if key.is_empty() {
            continue;
        }
        if var.is_secret {
            if !secret_keys.contains(&key.to_string()) {
                secret_keys.push(key.to_string());
            }
            secret_values.insert(key.to_string(), var.value.clone());
        } else {
            public_vars.insert(key.to_string(), var.value.clone());
        }
    }

    let public_file = YamlEnvironmentFile {
        name: display_name.to_string(),
        variables: public_vars,
        secrets: secret_keys,
    };
    let env_path = workspace_root
        .join("environments")
        .join(format!("{valid_slug}.yaml"));
    let public_yaml = serde_yaml_ng::to_string(&public_file)?;
    fs::write(&env_path, public_yaml)?;

    let secret_path = workspace_root
        .join(".kite")
        .join(format!("secrets.{valid_slug}.yaml"));
    if secret_values.is_empty() {
        if secret_path.exists() {
            fs::remove_file(&secret_path)?;
        }
    } else {
        let secret_yaml = serde_yaml_ng::to_string(&secret_values)?;
        fs::write(&secret_path, secret_yaml)?;
    }

    sync_workspace_environments(workspace_root)?;
    load_environment(workspace_root, &valid_slug)
}

pub fn delete_environment(workspace_root: &Path, slug: &str) -> Result<(), KiteError> {
    let valid_slug = validate_env_slug(slug)?;
    let env_path = workspace_root
        .join("environments")
        .join(format!("{valid_slug}.yaml"));
    if env_path.exists() {
        fs::remove_file(&env_path)?;
    }
    let secret_path = workspace_root
        .join(".kite")
        .join(format!("secrets.{valid_slug}.yaml"));
    if secret_path.exists() {
        fs::remove_file(&secret_path)?;
    }
    sync_workspace_environments(workspace_root)?;
    Ok(())
}

/// Scans `collections/` recursively to check whether any request YAML contains scripts.
pub fn workspace_has_scripts(workspace_root: &Path) -> Result<bool, KiteError> {
    let collections_dir = workspace_root.join("collections");
    if !collections_dir.exists() {
        return Ok(false);
    }
    dir_has_scripts(&collections_dir)
}

fn dir_has_scripts(dir: &Path) -> Result<bool, KiteError> {
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        let file_name = entry.file_name().to_string_lossy().to_string();
        if file_name.starts_with('.') {
            continue;
        }
        if path.is_dir() {
            if dir_has_scripts(&path)? {
                return Ok(true);
            }
        } else if (file_name.ends_with(".yaml") || file_name.ends_with(".yml"))
            && file_name != FOLDER_META_FILE
        {
            if let Ok(raw) = fs::read_to_string(&path) {
                if let Ok(parsed) = serde_yaml_ng::from_str::<YamlRequestFile>(&raw) {
                    if let Some(sc) = parsed.scripts {
                        let has_pre = sc
                            .pre_request
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty());
                        let has_post = sc
                            .post_response
                            .as_deref()
                            .is_some_and(|s| !s.trim().is_empty());
                        if has_pre || has_post {
                            return Ok(true);
                        }
                    }
                }
            }
        }
    }
    Ok(false)
}

/// Applies script-originated `env.set` / `env.setSecret` mutations cleanly while keeping secrets git-safe.
pub fn apply_env_mutations(
    workspace_root: &Path,
    slug: &str,
    mutations: &[EnvMutation],
) -> Result<EnvironmentData, KiteError> {
    let mut env = load_environment(workspace_root, slug)?;
    for m in mutations {
        let key = m.key.trim();
        if key.is_empty() {
            continue;
        }
        if let Some(existing) = env.variables.iter_mut().find(|v| v.key == key) {
            existing.value = m.value.clone();
            existing.is_secret = m.is_secret;
        } else {
            env.variables.push(EnvVariable {
                id: Uuid::new_v4().to_string(),
                key: key.to_string(),
                value: m.value.clone(),
                is_secret: m.is_secret,
            });
        }
    }
    save_environment(workspace_root, &env)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn test_init_workspace_gitignore_and_roundtrip() {
        let dir = tempdir().expect("tempdir");
        let info = init_workspace(dir.path(), "My API").expect("init");
        assert_eq!(info.name, "My API");
        assert!(dir.path().join("kite.yaml").exists());
        assert!(dir.path().join("collections").exists());
        assert!(dir.path().join("environments").exists());
        assert!(dir.path().join(".kite").exists());

        let gitignore = fs::read_to_string(dir.path().join(".gitignore")).expect("gitignore");
        assert!(gitignore.contains(".kite/secrets.*.yaml"));
        // Calling ensure_gitignore again should not duplicate the line.
        ensure_gitignore(dir.path()).expect("ensure again");
        let gitignore2 = fs::read_to_string(dir.path().join(".gitignore")).expect("gitignore2");
        assert_eq!(
            gitignore2
                .lines()
                .filter(|l| l.trim() == ".kite/secrets.*.yaml")
                .count(),
            1
        );

        create_folder(dir.path(), "users").expect("create folder");

        let http_doc = RequestDocument {
            version: 1,
            kind: RequestKind::Http,
            name: "List Users".into(),
            http: Some(HttpRequestData {
                method: "GET".into(),
                url: "https://api.example.com/users".into(),
                params: vec![],
                headers: vec![KeyValue {
                    id: "1".into(),
                    key: "Accept".into(),
                    value: "application/json".into(),
                    enabled: true,
                }],
                auth: AuthConfig::Bearer {
                    token: "tok".into(),
                },
                body: BodyConfig::None,
                timeout_ms: 15000,
                verify_tls: true,
                follow_redirects: true,
                use_cookie_jar: true,
            }),
            sse: None,
            ws: None,
            scripts: None,
            examples: Vec::new(),
        };
        save_request_file(dir.path(), "users/list-users.yaml", &http_doc).expect("save http");

        let sse_doc = RequestDocument {
            version: 1,
            kind: RequestKind::Sse,
            name: "Chat Stream".into(),
            http: Some(HttpRequestData {
                method: "POST".into(),
                url: "https://api.example.com/chat".into(),
                params: vec![],
                headers: vec![],
                auth: AuthConfig::None,
                body: BodyConfig::Json {
                    content: r#"{"stream":true}"#.into(),
                },
                timeout_ms: 30000,
                verify_tls: true,
                follow_redirects: true,
                use_cookie_jar: true,
            }),
            sse: Some(SseConfigData {
                auto_reconnect: true,
                retry_ms: 2500,
                last_event_id: None,
            }),
            ws: None,
            scripts: None,
            examples: Vec::new(),
        };
        save_request_file(dir.path(), "chat-stream.yaml", &sse_doc).expect("save sse");

        let ws_doc = RequestDocument {
            version: 1,
            kind: RequestKind::Ws,
            name: "Realtime".into(),
            http: None,
            sse: None,
            ws: Some(WsRequestData {
                url: "wss://api.example.com/ws".into(),
                headers: vec![],
                subprotocols: vec!["chat.v1".into()],
                auth: AuthConfig::None,
                verify_tls: true,
                auto_reconnect: false,
                reconnect_delay_ms: 3000,
                presets: vec![WsPresetData {
                    name: "Join".into(),
                    format: WsPayloadFormat::Json,
                    payload: r#"{"type":"join"}"#.into(),
                }],
            }),
            scripts: None,
            examples: Vec::new(),
        };
        save_request_file(dir.path(), "realtime.yaml", &ws_doc).expect("save ws");

        let loaded_http =
            load_request_file(dir.path(), "users/list-users.yaml").expect("load http");
        assert_eq!(loaded_http.name, "List Users");
        assert_eq!(loaded_http.kind, RequestKind::Http);
        assert_eq!(loaded_http.http.unwrap().method, "GET");

        let loaded_sse = load_request_file(dir.path(), "chat-stream.yaml").expect("load sse");
        assert_eq!(loaded_sse.kind, RequestKind::Sse);
        assert_eq!(loaded_sse.sse.unwrap().retry_ms, 2500);

        let loaded_ws = load_request_file(dir.path(), "realtime.yaml").expect("load ws");
        assert_eq!(loaded_ws.kind, RequestKind::Ws);
        assert_eq!(loaded_ws.ws.unwrap().subprotocols, vec!["chat.v1"]);

        let tree = list_workspace_tree(dir.path()).expect("tree");
        assert_eq!(tree.len(), 3);
        assert_eq!(tree[0].node_type, WorkspaceNodeKind::Folder);
        assert_eq!(tree[0].name, "users");
        assert_eq!(tree[0].children.len(), 1);
    }

    #[test]
    fn test_path_traversal_rejected() {
        let dir = tempdir().expect("tempdir");
        init_workspace(dir.path(), "Safe").expect("init");

        let err1 = load_request_file(dir.path(), "../kite.yaml").expect_err("reject ..");
        assert_eq!(err1.code(), "PATH_TRAVERSAL");

        let err2 = save_request_file(
            dir.path(),
            "/tmp/evil.yaml",
            &RequestDocument {
                version: 1,
                kind: RequestKind::Http,
                name: "Evil".into(),
                http: None,
                sse: None,
                ws: None,
                scripts: None,
                examples: Vec::new(),
            },
        )
        .expect_err("reject abs");
        assert_eq!(err2.code(), "PATH_TRAVERSAL");
    }

    #[test]
    fn test_git_safe_secrets_environment_crud() {
        let dir = tempdir().expect("tempdir");
        init_workspace(dir.path(), "SecTest").expect("init");

        let env = EnvironmentData {
            slug: "staging".into(),
            name: "Staging".into(),
            variables: vec![
                EnvVariable {
                    id: "1".into(),
                    key: "base_url".into(),
                    value: "https://staging.kite.dev".into(),
                    is_secret: false,
                },
                EnvVariable {
                    id: "2".into(),
                    key: "api_key".into(),
                    value: "ULTRA_SECRET_VALUE_999".into(),
                    is_secret: true,
                },
            ],
        };

        let saved = save_environment(dir.path(), &env).expect("save env");
        assert_eq!(saved.variables.len(), 2);

        let public_yaml =
            fs::read_to_string(dir.path().join("environments/staging.yaml")).expect("pub yaml");
        assert!(public_yaml.contains("https://staging.kite.dev"));
        assert!(public_yaml.contains("api_key"));
        assert!(
            !public_yaml.contains("ULTRA_SECRET_VALUE_999"),
            "Secret value leaked into public YAML!"
        );

        let secret_yaml =
            fs::read_to_string(dir.path().join(".kite/secrets.staging.yaml")).expect("sec yaml");
        assert!(secret_yaml.contains("ULTRA_SECRET_VALUE_999"));

        let gitignore = fs::read_to_string(dir.path().join(".gitignore")).expect("gitignore");
        assert!(gitignore.contains(".kite/secrets.*.yaml"));

        let summaries = list_environments(dir.path()).expect("list envs");
        assert_eq!(summaries.len(), 1);
        assert_eq!(summaries[0].variable_count, 1);
        assert_eq!(summaries[0].secret_count, 1);

        let loaded = load_environment(dir.path(), "staging").expect("load env");
        assert_eq!(
            loaded
                .variables
                .iter()
                .find(|v| v.key == "api_key")
                .unwrap()
                .value,
            "ULTRA_SECRET_VALUE_999"
        );

        let bad_slug = validate_env_slug("../evil").expect_err("bad slug");
        assert_eq!(bad_slug.code(), "PATH_TRAVERSAL");

        delete_environment(dir.path(), "staging").expect("delete env");
        assert!(!dir.path().join("environments/staging.yaml").exists());
        assert!(!dir.path().join(".kite/secrets.staging.yaml").exists());
    }

    #[test]
    fn test_yaml_scripts_roundtrip_and_detection() {
        let dir = tempdir().expect("tempdir");
        init_workspace(dir.path(), "ScriptsTest").expect("init");
        assert!(!workspace_has_scripts(dir.path()).expect("no scripts initially"));

        save_environment(
            dir.path(),
            &EnvironmentData {
                slug: "dev".into(),
                name: "Dev".into(),
                variables: vec![],
            },
        )
        .expect("save dev");

        let doc = RequestDocument {
            version: 1,
            kind: RequestKind::Http,
            name: "Auth Call".into(),
            http: Some(HttpRequestData {
                method: "GET".into(),
                url: "https://example.com".into(),
                params: vec![],
                headers: vec![],
                auth: AuthConfig::None,
                body: BodyConfig::None,
                timeout_ms: 5000,
                verify_tls: true,
                follow_redirects: true,
                use_cookie_jar: true,
            }),
            sse: None,
            ws: None,
            scripts: Some(ScriptConfig {
                pre_request: Some("req.setHeader('X-Id', crypto.uuid());".into()),
                post_response: Some("test('ok', () => expect(res).toHaveStatus(200));".into()),
            }),
            examples: Vec::new(),
        };

        save_request_file(dir.path(), "auth/login.yaml", &doc).expect("save with scripts");
        assert!(workspace_has_scripts(dir.path()).expect("has scripts"));

        let loaded = load_request_file(dir.path(), "auth/login.yaml").expect("load with scripts");
        let scripts = loaded.scripts.expect("scripts");
        assert!(scripts.pre_request.unwrap().contains("crypto.uuid"));
        assert!(scripts.post_response.unwrap().contains("toHaveStatus"));

        apply_env_mutations(
            dir.path(),
            "dev",
            &[
                EnvMutation {
                    key: "user_id".into(),
                    value: "42".into(),
                    is_secret: false,
                },
                EnvMutation {
                    key: "access_token".into(),
                    value: "SECRET_JWT_XYZ".into(),
                    is_secret: true,
                },
            ],
        )
        .expect("apply mutations");

        let pub_yaml = fs::read_to_string(dir.path().join("environments/dev.yaml")).expect("pub");
        assert!(pub_yaml.contains("user_id"));
        assert!(!pub_yaml.contains("SECRET_JWT_XYZ"));
        let sec_yaml = fs::read_to_string(dir.path().join(".kite/secrets.dev.yaml")).expect("sec");
        assert!(sec_yaml.contains("SECRET_JWT_XYZ"));
    }

    #[test]
    fn test_rename_workspace() {
        let dir = tempdir().expect("tempdir");
        init_workspace(dir.path(), "Old Name").expect("init");
        create_folder(dir.path(), "orders").expect("folder");

        let renamed = rename_workspace(dir.path(), "  New Fancy API  ").expect("rename");
        assert_eq!(renamed.name, "New Fancy API");
        assert_eq!(renamed.tree.len(), 1);
        assert_eq!(renamed.tree[0].name, "orders");

        let reopened = open_workspace(dir.path()).expect("reopen");
        assert_eq!(reopened.name, "New Fancy API");

        let err = rename_workspace(dir.path(), "   ").expect_err("empty rejected");
        assert_eq!(err.code(), "WORKSPACE_ERROR");
    }

    #[test]
    fn test_request_examples_yaml_roundtrip_and_tree_summary() {
        let dir = tempdir().expect("tempdir");
        init_workspace(dir.path(), "ExamplesTest").expect("init");

        let doc = RequestDocument {
            version: 1,
            kind: RequestKind::Http,
            name: "Get Profile".into(),
            http: Some(HttpRequestData {
                method: "GET".into(),
                url: "https://api.example.com/me".into(),
                params: vec![],
                headers: vec![],
                auth: AuthConfig::None,
                body: BodyConfig::None,
                timeout_ms: 10_000,
                verify_tls: true,
                follow_redirects: true,
                use_cookie_jar: true,
            }),
            sse: None,
            ws: None,
            scripts: None,
            examples: vec![
                ResponseExample {
                    id: "ex-1".into(),
                    name: "200 OK - Success".into(),
                    status: 200,
                    status_text: "OK".into(),
                    headers: vec![HeaderPair {
                        key: "content-type".into(),
                        value: "application/json".into(),
                    }],
                    content_type: Some("application/json".into()),
                    body: r#"{"id":1,"name":"Ada"}"#.into(),
                    created_at_ms: 1_700_000_000_000,
                },
                ResponseExample {
                    id: "ex-2".into(),
                    name: "404 Not Found".into(),
                    status: 404,
                    status_text: "Not Found".into(),
                    headers: vec![],
                    content_type: Some("application/json".into()),
                    body: r#"{"error":"not_found"}"#.into(),
                    created_at_ms: 1_700_000_005_000,
                },
            ],
        };

        save_request_file(dir.path(), "users/get-profile.yaml", &doc).expect("save");
        let loaded = load_request_file(dir.path(), "users/get-profile.yaml").expect("load");
        assert_eq!(loaded.examples.len(), 2);
        assert_eq!(loaded.examples[0].name, "200 OK - Success");
        assert_eq!(loaded.examples[0].status, 200);
        assert_eq!(loaded.examples[0].headers.len(), 1);
        assert_eq!(loaded.examples[1].status, 404);

        let tree = list_workspace_tree(dir.path()).expect("tree");
        let req_node = &tree[0].children[0];
        assert_eq!(req_node.examples.len(), 2);
        assert_eq!(req_node.examples[0].name, "200 OK - Success");
        assert_eq!(req_node.examples[0].status, 200);
        assert_eq!(req_node.examples[1].status, 404);
    }

    #[test]
    fn test_move_requests_and_folders_guards() {
        let dir = tempdir().expect("tempdir");
        init_workspace(dir.path(), "MoveTest").expect("init");
        create_folder(dir.path(), "source/nested").expect("source/nested");
        create_folder(dir.path(), "target").expect("target");

        let make_req = |name: &str| RequestDocument {
            version: 1,
            kind: RequestKind::Http,
            name: name.into(),
            http: Some(HttpRequestData {
                method: "GET".into(),
                url: "https://example.com".into(),
                params: vec![],
                headers: vec![],
                auth: AuthConfig::None,
                body: BodyConfig::None,
                timeout_ms: 5000,
                verify_tls: true,
                follow_redirects: true,
                use_cookie_jar: true,
            }),
            sse: None,
            ws: None,
            scripts: None,
            examples: Vec::new(),
        };

        save_request_file(dir.path(), "source/nested/ping.yaml", &make_req("Ping"))
            .expect("save ping");
        save_request_file(dir.path(), "target/ping.yaml", &make_req("Existing Ping"))
            .expect("save collision");

        // Moving request to root succeeds.
        rename_entry(dir.path(), "source/nested/ping.yaml", "ping.yaml").expect("move to root");
        assert!(dir.path().join("collections/ping.yaml").exists());
        assert!(!dir
            .path()
            .join("collections/source/nested/ping.yaml")
            .exists());

        // Moving onto an existing filename in target fails cleanly without overwriting.
        let collision_err = rename_entry(dir.path(), "ping.yaml", "target/ping.yaml")
            .expect_err("collision rejected");
        assert_eq!(collision_err.code(), "WORKSPACE_ERROR");
        assert_eq!(
            load_request_file(dir.path(), "target/ping.yaml")
                .expect("existing intact")
                .name,
            "Existing Ping"
        );

        // Moving folder into itself or a descendant subfolder is rejected before creating directories.
        let self_err = rename_entry(dir.path(), "source", "source/nested/source")
            .expect_err("descendant move rejected");
        assert_eq!(self_err.code(), "WORKSPACE_ERROR");
        assert!(!dir.path().join("collections/source/nested/source").exists());

        // Moving folder into sibling target folder succeeds.
        rename_entry(dir.path(), "source", "target/source").expect("move folder into target");
        assert!(dir.path().join("collections/target/source/nested").is_dir());
    }

    #[test]
    fn test_move_entry_custom_ordering_and_cross_folder_insert() {
        let dir = tempdir().expect("tempdir");
        init_workspace(dir.path(), "OrderTest").expect("init");
        create_folder(dir.path(), "alpha").expect("alpha");

        let make_req = |name: &str| RequestDocument {
            version: 1,
            kind: RequestKind::Http,
            name: name.into(),
            http: Some(HttpRequestData {
                method: "GET".into(),
                url: "https://example.com".into(),
                params: vec![],
                headers: vec![],
                auth: AuthConfig::None,
                body: BodyConfig::None,
                timeout_ms: 5000,
                verify_tls: true,
                follow_redirects: true,
                use_cookie_jar: true,
            }),
            sse: None,
            ws: None,
            scripts: None,
            examples: Vec::new(),
        };

        save_request_file(dir.path(), "one.yaml", &make_req("One")).expect("one");
        save_request_file(dir.path(), "two.yaml", &make_req("Two")).expect("two");
        save_request_file(dir.path(), "alpha/inside.yaml", &make_req("Inside")).expect("inside");

        // Initial default order: [alpha, one.yaml, two.yaml]
        let initial: Vec<String> = list_workspace_tree(dir.path())
            .expect("tree")
            .into_iter()
            .map(|n| n.rel_path)
            .collect();
        assert_eq!(initial, vec!["alpha", "one.yaml", "two.yaml"]);

        // Reorder two.yaml to index 0 (before alpha folder).
        let moved_rel = move_entry(dir.path(), "two.yaml", "", Some(0)).expect("reorder two to 0");
        assert_eq!(moved_rel, "two.yaml");
        let after_first: Vec<String> = list_workspace_tree(dir.path())
            .expect("tree")
            .into_iter()
            .map(|n| n.rel_path)
            .collect();
        assert_eq!(after_first, vec!["two.yaml", "alpha", "one.yaml"]);

        // Reorder two.yaml forward to slot 3 (after one.yaml).
        move_entry(dir.path(), "two.yaml", "", Some(3)).expect("reorder two to end");
        let after_end: Vec<String> = list_workspace_tree(dir.path())
            .expect("tree")
            .into_iter()
            .map(|n| n.rel_path)
            .collect();
        assert_eq!(after_end, vec!["alpha", "one.yaml", "two.yaml"]);

        // Move alpha/inside.yaml out to root at index 1 (between alpha and one.yaml).
        let moved_out =
            move_entry(dir.path(), "alpha/inside.yaml", "", Some(1)).expect("move out at 1");
        assert_eq!(moved_out, "inside.yaml");
        let after_cross: Vec<String> = list_workspace_tree(dir.path())
            .expect("tree")
            .into_iter()
            .map(|n| n.rel_path)
            .collect();
        assert_eq!(
            after_cross,
            vec!["alpha", "inside.yaml", "one.yaml", "two.yaml"]
        );

        // Renaming inside.yaml keeps its custom position.
        rename_entry(dir.path(), "inside.yaml", "renamed.yaml").expect("rename keeps order");
        let after_rename: Vec<String> = list_workspace_tree(dir.path())
            .expect("tree")
            .into_iter()
            .map(|n| n.rel_path)
            .collect();
        assert_eq!(
            after_rename,
            vec!["alpha", "renamed.yaml", "one.yaml", "two.yaml"]
        );

        // Deleting renamed.yaml cleans up _folder.yaml order.
        delete_entry(dir.path(), "renamed.yaml").expect("delete");
        let after_delete: Vec<String> = list_workspace_tree(dir.path())
            .expect("tree")
            .into_iter()
            .map(|n| n.rel_path)
            .collect();
        assert_eq!(after_delete, vec!["alpha", "one.yaml", "two.yaml"]);
    }
}
