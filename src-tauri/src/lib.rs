pub mod commands;
pub mod engines;
pub mod error;
pub mod importers;
pub mod models;
pub mod storage;

use std::path::PathBuf;
use std::sync::Arc;

use tauri::{Manager, RunEvent};

use crate::engines::http::HttpManager;
use crate::engines::sse::SseManager;
use crate::engines::ws::WsManager;
use crate::storage::db::Database;

pub struct AppState {
    pub http_manager: HttpManager,
    pub sse_manager: SseManager,
    pub ws_manager: WsManager,
    pub db: Arc<Database>,
    pub temp_dir: PathBuf,
    pub default_workspace_dir: PathBuf,
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let _ = rustls::crypto::aws_lc_rs::default_provider().install_default();

    let app = tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .setup(|app| {
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;

            let temp_dir = app_data_dir.join("tmp-responses");
            std::fs::create_dir_all(&temp_dir)?;

            let default_workspace_dir = app_data_dir.join("default-workspace");
            let db_path = app_data_dir.join("kite.db");
            let db = Arc::new(Database::open(&db_path)?);

            let state = AppState {
                http_manager: HttpManager::new(),
                sse_manager: SseManager::new(),
                ws_manager: WsManager::new(),
                db,
                temp_dir,
                default_workspace_dir,
            };

            app.manage(state);
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::http::send_http_request,
            commands::http::cancel_http_request,
            commands::http::load_full_response_file,
            commands::http::save_response_file,
            commands::sse::sse_connect,
            commands::sse::sse_disconnect,
            commands::ws::ws_connect,
            commands::ws::ws_send,
            commands::ws::ws_ping,
            commands::ws::ws_disconnect,
            commands::workspace::get_default_workspace,
            commands::workspace::init_workspace,
            commands::workspace::open_workspace,
            commands::workspace::rename_workspace,
            commands::workspace::list_workspace_tree,
            commands::workspace::load_request_file,
            commands::workspace::save_request_file,
            commands::workspace::create_workspace_folder,
            commands::workspace::delete_workspace_entry,
            commands::workspace::rename_workspace_entry,
            commands::workspace::move_workspace_entry,
            commands::workspace::export_text_file,
            commands::environment::list_environments,
            commands::environment::load_environment,
            commands::environment::save_environment,
            commands::environment::delete_environment,
            commands::cookie::list_cookies,
            commands::cookie::upsert_cookie,
            commands::cookie::delete_cookie,
            commands::cookie::clear_cookies,
            commands::trust::get_workspace_trust_status,
            commands::trust::set_workspace_trust,
            commands::importer::parse_curl_command,
            commands::importer::export_as_curl,
            commands::importer::export_as_fetch,
            commands::importer::import_postman_file,
            commands::importer::import_openapi_file,
            commands::history::list_history,
            commands::history::get_history_entry,
            commands::history::delete_history_entry,
            commands::history::clear_history,
            commands::settings::get_app_settings,
            commands::settings::save_app_settings,
        ])
        .build(tauri::generate_context!())
        .map_err(|e| format!("Failed to build Tauri application: {e}"));

    let app = match app {
        Ok(a) => a,
        Err(msg) => {
            eprintln!("{msg}");
            std::process::exit(1);
        }
    };

    app.run(|app_handle, event| {
        if let RunEvent::Exit = event {
            if let Some(state) = app_handle.try_state::<AppState>() {
                let http = state.http_manager.clone();
                let sse = state.sse_manager.clone();
                let ws = state.ws_manager.clone();
                let temp_dir = state.temp_dir.clone();
                tauri::async_runtime::block_on(async move {
                    http.cancel_all().await;
                    sse.disconnect_all().await;
                    ws.disconnect_all().await;
                });
                let _ = std::fs::remove_dir_all(&temp_dir);
            }
        }
    });
}
