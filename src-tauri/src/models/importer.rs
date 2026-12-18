use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportSummary {
    pub source_name: String,
    pub imported_requests: usize,
    pub created_folders: usize,
    pub skipped: Vec<String>,
    pub target_folder: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CodeExportResult {
    pub code: String,
    pub redacted_secrets: bool,
}
