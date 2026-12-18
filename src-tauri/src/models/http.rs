use serde::{Deserialize, Serialize};

use super::common::{AuthConfig, BodyConfig, HeaderPair, KeyValue, ProxyConfig};
use super::cookie::CookieRecord;
use super::script::{ScriptConfig, ScriptExecutionReport};

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpRequestSpec {
    pub request_id: String,
    pub method: String,
    pub url: String,
    pub params: Vec<KeyValue>,
    pub headers: Vec<KeyValue>,
    pub auth: AuthConfig,
    pub body: BodyConfig,
    pub timeout_ms: u64,
    pub verify_tls: bool,
    pub follow_redirects: bool,
    pub proxy: ProxyConfig,
    #[serde(default = "default_true")]
    pub use_cookie_jar: bool,
    #[serde(default)]
    pub workspace_root: Option<String>,
    #[serde(default)]
    pub env_slug: Option<String>,
    #[serde(default)]
    pub scripts: Option<ScriptConfig>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpTiming {
    pub ttfb_ms: u64,
    pub download_ms: u64,
    pub total_ms: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HttpResponse {
    pub status: u16,
    pub status_text: String,
    pub http_version: String,
    pub headers: Vec<HeaderPair>,
    pub content_type: Option<String>,
    pub body_text: String,
    pub is_binary: bool,
    pub size_bytes: u64,
    pub is_truncated: bool,
    pub preview_bytes: u64,
    pub temp_file_path: Option<String>,
    pub timing: HttpTiming,
    pub final_url: String,
    pub sent_cookies: Vec<CookieRecord>,
    pub received_cookies: Vec<CookieRecord>,
    #[serde(default)]
    pub script_report: Option<ScriptExecutionReport>,
}
