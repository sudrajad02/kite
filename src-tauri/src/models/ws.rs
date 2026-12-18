use serde::{Deserialize, Serialize};

use super::common::{AuthConfig, HeaderPair, KeyValue};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WsConnectRequest {
    pub session_id: String,
    pub url: String,
    pub headers: Vec<KeyValue>,
    pub subprotocols: Vec<String>,
    pub auth: AuthConfig,
    pub verify_tls: bool,
    pub auto_reconnect: bool,
    pub reconnect_delay_ms: u64,
    #[serde(default)]
    pub workspace_root: Option<String>,
    #[serde(default)]
    pub env_slug: Option<String>,
    #[serde(default)]
    pub pre_request_script: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WsPayloadFormat {
    Text,
    Json,
    BinaryHex,
    BinaryBase64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WsSendPayload {
    pub session_id: String,
    pub format: WsPayloadFormat,
    pub payload: String,
    #[serde(default)]
    pub workspace_root: Option<String>,
    #[serde(default)]
    pub env_slug: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WsDirection {
    Sent,
    Received,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum WsFrameKind {
    Text,
    Binary,
}

#[derive(Debug, Clone, Serialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum WsStreamEvent {
    #[serde(rename_all = "camelCase")]
    Connected {
        session_id: String,
        url: String,
        negotiated_protocol: Option<String>,
        headers: Vec<HeaderPair>,
        timestamp_ms: i64,
    },
    #[serde(rename_all = "camelCase")]
    Message {
        session_id: String,
        seq: u64,
        direction: WsDirection,
        kind: WsFrameKind,
        text: Option<String>,
        binary_base64: Option<String>,
        binary_hex: Option<String>,
        size_bytes: usize,
        timestamp_ms: i64,
    },
    #[serde(rename_all = "camelCase")]
    Pong {
        session_id: String,
        latency_ms: Option<u64>,
        payload_hex: String,
        timestamp_ms: i64,
    },
    #[serde(rename_all = "camelCase")]
    Reconnecting {
        session_id: String,
        attempt: u32,
        delay_ms: u64,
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
        code: Option<u16>,
        reason: String,
        timestamp_ms: i64,
    },
}
