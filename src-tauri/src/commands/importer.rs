use std::path::PathBuf;

use crate::commands::load_template_context;
use crate::error::KiteError;
use crate::importers::{curl, openapi, postman};
use crate::models::http::HttpRequestSpec;
use crate::models::importer::{CodeExportResult, ImportSummary};
use crate::models::workspace::RequestDocument;

#[tauri::command]
pub async fn parse_curl_command(curl: String) -> Result<RequestDocument, KiteError> {
    curl::parse_curl(&curl)
}

#[tauri::command]
pub async fn export_as_curl(spec: HttpRequestSpec) -> Result<CodeExportResult, KiteError> {
    let ctx = load_template_context(spec.workspace_root.as_deref(), spec.env_slug.as_deref());
    Ok(curl::generate_curl(&spec, &ctx))
}

#[tauri::command]
pub async fn export_as_fetch(spec: HttpRequestSpec) -> Result<CodeExportResult, KiteError> {
    let ctx = load_template_context(spec.workspace_root.as_deref(), spec.env_slug.as_deref());
    Ok(curl::generate_fetch(&spec, &ctx))
}

#[tauri::command]
pub async fn import_postman_file(
    workspace_root: String,
    file_path: String,
    target_folder: Option<String>,
) -> Result<ImportSummary, KiteError> {
    let content = tokio::fs::read_to_string(&file_path).await?;
    postman::import_postman_v21(
        &PathBuf::from(workspace_root),
        &content,
        target_folder.as_deref(),
    )
}

#[tauri::command]
pub async fn import_openapi_file(
    workspace_root: String,
    file_path: String,
    target_folder: Option<String>,
) -> Result<ImportSummary, KiteError> {
    let content = tokio::fs::read_to_string(&file_path).await?;
    openapi::import_openapi_3(
        &PathBuf::from(workspace_root),
        &content,
        target_folder.as_deref(),
    )
}
