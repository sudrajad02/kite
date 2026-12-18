use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScriptConfig {
    pub pre_request: Option<String>,
    pub post_response: Option<String>,
}

impl ScriptConfig {
    pub fn has_pre_request(&self) -> bool {
        self.pre_request
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    }

    pub fn has_post_response(&self) -> bool {
        self.post_response
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    }

    pub fn is_empty(&self) -> bool {
        !self.has_pre_request() && !self.has_post_response()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScriptPhase {
    PreRequest,
    PostResponse,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum ScriptLogLevel {
    Log,
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ScriptConsoleEntry {
    pub level: ScriptLogLevel,
    pub message: String,
    pub timestamp_ms: i64,
    pub phase: ScriptPhase,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TestAssertionResult {
    pub name: String,
    pub passed: bool,
    pub error: Option<String>,
    pub duration_ms: u64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ScriptExecutionReport {
    pub pre_request_ran: bool,
    pub post_response_ran: bool,
    pub console: Vec<ScriptConsoleEntry>,
    pub tests: Vec<TestAssertionResult>,
    pub error: Option<String>,
    pub duration_ms: u64,
    pub env_updates_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WorkspaceTrustStatus {
    pub workspace_root: String,
    pub trusted: bool,
    pub has_scripts: bool,
    pub trusted_at_ms: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EnvMutation {
    pub key: String,
    pub value: String,
    pub is_secret: bool,
}
