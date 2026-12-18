use serde::{Deserialize, Serialize};

use super::common::{AuthConfig, BodyConfig, HeaderPair, KeyValue, ProxyConfig};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SseConnectRequest {
    pub session_id: String,
    pub method: String,
    pub url: String,
    pub params: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub auth: AuthConfig,
    pub body: BodyConfig,
    pub verify_tls: bool,
    pub proxy: ProxyConfig,
    pub auto_reconnect: bool,
    pub retry_ms: u64,
    pub last_event_id: Option<String>,
    #[serde(default)]
    pub workspace_root: Option<String>,
    #[serde(default)]
    pub env_slug: Option<String>,
    #[serde(default)]
    pub pre_request_script: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum SseStreamEvent {
    #[serde(rename_all = "camelCase")]
    Connected {
        session_id: String,
        status: u16,
        headers: Vec<HeaderPair>,
        timestamp_ms: i64,
    },
    #[serde(rename_all = "camelCase")]
    Event {
        session_id: String,
        seq: u64,
        id: Option<String>,
        event: String,
        data: String,
        retry: Option<u64>,
        timestamp_ms: i64,
    },
    #[serde(rename_all = "camelCase")]
    Reconnecting {
        session_id: String,
        attempt: u32,
        delay_ms: u64,
        last_event_id: Option<String>,
        reason: String,
        timestamp_ms: i64,
    },
    #[serde(rename_all = "camelCase")]
    Error {
        session_id: String,
        message: String,
        timestamp_ms: i64,
    },
    #[serde(rename_all = "camelCase")]
    Closed {
        session_id: String,
        reason: String,
        timestamp_ms: i64,
    },
}
