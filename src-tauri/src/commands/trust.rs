use std::path::PathBuf;

use tauri::State;

use crate::error::KiteError;
use crate::models::script::WorkspaceTrustStatus;
use crate::storage::workspace;
use crate::AppState;

#[tauri::command]
pub async fn get_workspace_trust_status(
    workspace_root: String,
    state: State<'_, AppState>,
) -> Result<WorkspaceTrustStatus, KiteError> {
    let trimmed = workspace_root.trim();
    if trimmed.is_empty() {
        return Err(KiteError::Workspace(
            "Workspace path cannot be empty".to_string(),
        ));
    }
    let trusted_at_ms = state.db.is_workspace_trusted(trimmed)?;
    let has_scripts = workspace::workspace_has_scripts(&PathBuf::from(trimmed)).unwrap_or(false);
    Ok(WorkspaceTrustStatus {
        workspace_root: trimmed.to_string(),
        trusted: trusted_at_ms.is_some(),
        has_scripts,
        trusted_at_ms,
    })
}

#[tauri::command]
pub async fn set_workspace_trust(
    workspace_root: String,
    trusted: bool,
    state: State<'_, AppState>,
) -> Result<WorkspaceTrustStatus, KiteError> {
    let trimmed = workspace_root.trim();
    if trimmed.is_empty() {
        return Err(KiteError::Workspace(
            "Workspace path cannot be empty".to_string(),
        ));
    }
    let trusted_at_ms = state.db.set_workspace_trusted(trimmed, trusted)?;
    let has_scripts = workspace::workspace_has_scripts(&PathBuf::from(trimmed)).unwrap_or(false);
    Ok(WorkspaceTrustStatus {
        workspace_root: trimmed.to_string(),
        trusted: trusted_at_ms.is_some(),
        has_scripts,
        trusted_at_ms,
    })
}
