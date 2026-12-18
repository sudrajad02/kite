use serde::{Deserialize, Serialize};

use super::common::{AuthConfig, BodyConfig, HeaderPair, KeyValue, RequestKind};
use super::script::ScriptConfig;
use super::ws::WsPayloadFormat;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceInfo {
    pub root_path: String,
    pub name: String,
    pub environments: Vec<String>,
    pub tree: Vec<WorkspaceTreeNode>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WorkspaceNodeKind {
    Folder,
    Request,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceExampleSummary {
    pub name: String,
    pub status: u16,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceTreeNode {
    pub node_type: WorkspaceNodeKind,
    pub rel_path: String,
    pub name: String,
    pub kind: Option<RequestKind>,
    pub method: Option<String>,
    pub children: Vec<WorkspaceTreeNode>,
    #[serde(default)]
    pub examples: Vec<WorkspaceExampleSummary>,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpRequestData {
    pub method: String,
    pub url: String,
    pub params: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub auth: AuthConfig,
    pub body: BodyConfig,
    pub timeout_ms: u64,
    pub verify_tls: bool,
    pub follow_redirects: bool,
    #[serde(default = "default_true")]
    pub use_cookie_jar: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SseConfigData {
    pub auto_reconnect: bool,
    pub retry_ms: u64,
    pub last_event_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WsPresetData {
    pub name: String,
    pub format: WsPayloadFormat,
    pub payload: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WsRequestData {
    pub url: String,
    pub headers: Vec<KeyValue>,
    pub subprotocols: Vec<String>,
    pub auth: AuthConfig,
    pub verify_tls: bool,
    pub auto_reconnect: bool,
    pub reconnect_delay_ms: u64,
    pub presets: Vec<WsPresetData>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResponseExample {
    pub id: String,
    pub name: String,
    pub status: u16,
    pub status_text: String,
    pub headers: Vec<HeaderPair>,
    pub content_type: Option<String>,
    pub body: String,
    pub created_at_ms: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RequestDocument {
    pub version: u32,
    pub kind: RequestKind,
    pub name: String,
    pub http: Option<HttpRequestData>,
    pub sse: Option<SseConfigData>,
    pub ws: Option<WsRequestData>,
    #[serde(default)]
    pub scripts: Option<ScriptConfig>,
    #[serde(default)]
    pub examples: Vec<ResponseExample>,
}
