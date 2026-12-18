use std::collections::HashMap;

use serde::{Deserialize, Serialize};

use super::common::ProxyConfig;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum ThemeMode {
    Dark,
    Light,
    #[default]
    System,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub enum SplitDirection {
    #[default]
    Horizontal,
    Vertical,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub theme: ThemeMode,
    pub split_direction: SplitDirection,
    pub default_timeout_ms: u64,
    pub default_verify_tls: bool,
    pub proxy: ProxyConfig,
    pub recent_workspaces: Vec<String>,
    pub last_workspace: Option<String>,
    #[serde(default)]
    pub active_environments: HashMap<String, String>,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            theme: ThemeMode::System,
            split_direction: SplitDirection::Horizontal,
            default_timeout_ms: 30_000,
            default_verify_tls: true,
            proxy: ProxyConfig::System,
            recent_workspaces: Vec::new(),
            last_workspace: None,
            active_environments: HashMap::new(),
        }
    }
}
