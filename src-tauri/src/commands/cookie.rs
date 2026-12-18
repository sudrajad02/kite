use tauri::State;

use crate::error::KiteError;
use crate::models::cookie::CookieRecord;
use crate::AppState;

#[tauri::command]
pub async fn list_cookies(
    domain_filter: Option<String>,
    state: State<'_, AppState>,
) -> Result<Vec<CookieRecord>, KiteError> {
    state.db.list_cookies(domain_filter.as_deref())
}

#[tauri::command]
pub async fn upsert_cookie(
    cookie: CookieRecord,
    state: State<'_, AppState>,
) -> Result<(), KiteError> {
    state.db.upsert_cookie(&cookie)
}

#[tauri::command]
pub async fn delete_cookie(id: String, state: State<'_, AppState>) -> Result<(), KiteError> {
    state.db.delete_cookie(&id)
}

#[tauri::command]
pub async fn clear_cookies(
    domain: Option<String>,
    state: State<'_, AppState>,
) -> Result<(), KiteError> {
    state.db.clear_cookies(domain.as_deref())
}
