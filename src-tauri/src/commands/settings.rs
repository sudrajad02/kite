use tauri::State;

use crate::error::KiteError;
use crate::models::settings::AppSettings;
use crate::AppState;

#[tauri::command]
pub async fn get_app_settings(state: State<'_, AppState>) -> Result<AppSettings, KiteError> {
    state.db.get_settings()
}

#[tauri::command]
pub async fn save_app_settings(
    settings: AppSettings,
    state: State<'_, AppState>,
) -> Result<(), KiteError> {
    state.db.save_settings(&settings)
}
