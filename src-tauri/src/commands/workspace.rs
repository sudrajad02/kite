use std::path::PathBuf;

use tauri::State;

use crate::error::KiteError;
use crate::models::workspace::{RequestDocument, WorkspaceInfo, WorkspaceTreeNode};
use crate::storage::workspace;
use crate::AppState;

#[tauri::command]
pub async fn get_default_workspace(state: State<'_, AppState>) -> Result<WorkspaceInfo, KiteError> {
    workspace::seed_default_workspace(&state.default_workspace_dir)
}

#[tauri::command]
pub async fn init_workspace(dir: String, name: String) -> Result<WorkspaceInfo, KiteError> {
    workspace::init_workspace(&PathBuf::from(dir), &name)
}

#[tauri::command]
pub async fn open_workspace(dir: String) -> Result<WorkspaceInfo, KiteError> {
    workspace::open_workspace(&PathBuf::from(dir))
}

#[tauri::command]
pub async fn rename_workspace(dir: String, new_name: String) -> Result<WorkspaceInfo, KiteError> {
    workspace::rename_workspace(&PathBuf::from(dir), &new_name)
}

#[tauri::command]
pub async fn list_workspace_tree(dir: String) -> Result<Vec<WorkspaceTreeNode>, KiteError> {
    workspace::list_workspace_tree(&PathBuf::from(dir))
}

#[tauri::command]
pub async fn load_request_file(
    workspace_root: String,
    rel_path: String,
) -> Result<RequestDocument, KiteError> {
    workspace::load_request_file(&PathBuf::from(workspace_root), &rel_path)
}

#[tauri::command]
pub async fn save_request_file(
    workspace_root: String,
    rel_path: String,
    doc: RequestDocument,
) -> Result<(), KiteError> {
    workspace::save_request_file(&PathBuf::from(workspace_root), &rel_path, &doc)
}

#[tauri::command]
pub async fn create_workspace_folder(
    workspace_root: String,
    rel_path: String,
) -> Result<(), KiteError> {
    workspace::create_folder(&PathBuf::from(workspace_root), &rel_path)
}

#[tauri::command]
pub async fn delete_workspace_entry(
    workspace_root: String,
    rel_path: String,
) -> Result<(), KiteError> {
    workspace::delete_entry(&PathBuf::from(workspace_root), &rel_path)
}

#[tauri::command]
pub async fn rename_workspace_entry(
    workspace_root: String,
    old_rel_path: String,
    new_rel_path: String,
) -> Result<(), KiteError> {
    workspace::rename_entry(&PathBuf::from(workspace_root), &old_rel_path, &new_rel_path)
}

#[tauri::command]
pub async fn move_workspace_entry(
    workspace_root: String,
    source_rel_path: String,
    target_folder_rel_path: String,
    target_index: Option<usize>,
) -> Result<String, KiteError> {
    workspace::move_entry(
        &PathBuf::from(workspace_root),
        &source_rel_path,
        &target_folder_rel_path,
        target_index,
    )
}

#[tauri::command]
pub async fn export_text_file(dest_path: String, content: String) -> Result<u64, KiteError> {
    let dest = PathBuf::from(&dest_path);
    if let Some(parent) = dest.parent() {
        if !parent.as_os_str().is_empty() {
            tokio::fs::create_dir_all(parent).await?;
        }
    }
    let len = content.len() as u64;
    tokio::fs::write(&dest, content.as_bytes()).await?;
    Ok(len)
}
