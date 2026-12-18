use std::path::PathBuf;

use crate::error::KiteError;
use crate::models::environment::{EnvironmentData, EnvironmentSummary};
use crate::storage::workspace;

#[tauri::command]
pub async fn list_environments(
    workspace_root: String,
) -> Result<Vec<EnvironmentSummary>, KiteError> {
    workspace::list_environments(&PathBuf::from(workspace_root))
}

#[tauri::command]
pub async fn load_environment(
    workspace_root: String,
    slug: String,
) -> Result<EnvironmentData, KiteError> {
    workspace::load_environment(&PathBuf::from(workspace_root), &slug)
}

#[tauri::command]
pub async fn save_environment(
    workspace_root: String,
    env: EnvironmentData,
) -> Result<EnvironmentData, KiteError> {
    workspace::save_environment(&PathBuf::from(workspace_root), &env)
}

#[tauri::command]
pub async fn delete_environment(workspace_root: String, slug: String) -> Result<(), KiteError> {
    workspace::delete_environment(&PathBuf::from(workspace_root), &slug)
}
