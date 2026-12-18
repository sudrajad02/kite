use serde::{Deserialize, Serialize};

use super::common::RequestKind;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub timestamp_ms: i64,
    pub kind: RequestKind,
    pub method: Option<String>,
    pub url: String,
    pub status: Option<u16>,
    pub duration_ms: Option<u64>,
    pub size_bytes: Option<u64>,
    pub request_snapshot_json: String,
    pub response_meta_json: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct HistoryQuery {
    pub search: Option<String>,
    pub kind: Option<RequestKind>,
    pub limit: Option<u32>,
}
