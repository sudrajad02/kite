use tauri::State;

use crate::error::KiteError;
use crate::models::history::{HistoryEntry, HistoryQuery};
use crate::AppState;

#[tauri::command]
pub async fn list_history(
    query: HistoryQuery,
    state: State<'_, AppState>,
) -> Result<Vec<HistoryEntry>, KiteError> {
    state.db.list_history(&query)
}

#[tauri::command]
pub async fn get_history_entry(
    id: String,
    state: State<'_, AppState>,
) -> Result<Option<HistoryEntry>, KiteError> {
    state.db.get_history(&id)
}

#[tauri::command]
pub async fn delete_history_entry(id: String, state: State<'_, AppState>) -> Result<(), KiteError> {
    state.db.delete_history(&id)
}

#[tauri::command]
pub async fn clear_history(state: State<'_, AppState>) -> Result<(), KiteError> {
    state.db.clear_history()
}
