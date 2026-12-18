use chrono::Utc;
use tauri::ipc::Channel;
use tauri::State;
use uuid::Uuid;

use crate::commands::{
    load_template_context, persist_script_env_mutations, verify_workspace_trusted_for_scripts,
};
use crate::engines::script::{
    apply_script_mutations_to_sse, run_pre_request_script, sse_req_to_script_input,
};
use crate::error::KiteError;
use crate::models::common::RequestKind;
use crate::models::history::HistoryEntry;
use crate::models::sse::{SseConnectRequest, SseStreamEvent};
use crate::AppState;

#[tauri::command]
pub async fn sse_connect(
    req: SseConnectRequest,
    on_event: Channel<SseStreamEvent>,
    state: State<'_, AppState>,
) -> Result<(), KiteError> {
    let mut ctx = load_template_context(req.workspace_root.as_deref(), req.env_slug.as_deref());
    let unresolved_snapshot = ctx.redact(&serde_json::to_string(&req)?);
    let mut resolved = ctx.resolve_sse_request(&req);

    if let Some(pre_script) = req
        .pre_request_script
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        verify_workspace_trusted_for_scripts(req.workspace_root.as_deref(), &state.db)?;
        let req_input = sse_req_to_script_input(&resolved);
        let outcome =
            run_pre_request_script(pre_script.to_string(), req_input, ctx.variables().clone())
                .await?;

        persist_script_env_mutations(
            &mut ctx,
            req.workspace_root.as_deref(),
            req.env_slug.as_deref(),
            &outcome.env_mutations,
        );
        if let Some(err_msg) = outcome.error {
            return Err(KiteError::Script(ctx.redact(&err_msg)));
        }
        if let Some(mutated) = outcome.mutated_req {
            apply_script_mutations_to_sse(&mut resolved, &mutated);
            resolved = ctx.resolve_sse_request(&resolved);
        }
    }

    let method = resolved.method.trim().to_ascii_uppercase();
    let url = ctx.redact(resolved.url.trim());

    let ctx_events = ctx.clone();
    state
        .sse_manager
        .connect(resolved, move |ev| {
            let safe_ev = match ev {
                SseStreamEvent::Error {
                    session_id,
                    message,
                    timestamp_ms,
                } => SseStreamEvent::Error {
                    session_id,
                    message: ctx_events.redact(&message),
                    timestamp_ms,
                },
                SseStreamEvent::Reconnecting {
                    session_id,
                    attempt,
                    delay_ms,
                    last_event_id,
                    reason,
                    timestamp_ms,
                } => SseStreamEvent::Reconnecting {
                    session_id,
                    attempt,
                    delay_ms,
                    last_event_id,
                    reason: ctx_events.redact(&reason),
                    timestamp_ms,
                },
                other => other,
            };
            let _ = on_event.send(safe_ev);
        })
        .await
        .map_err(|e| ctx.redact_error(e))?;

    let entry = HistoryEntry {
        id: Uuid::new_v4().to_string(),
        timestamp_ms: Utc::now().timestamp_millis(),
        kind: RequestKind::Sse,
        method: Some(method),
        url,
        status: None,
        duration_ms: None,
        size_bytes: None,
        request_snapshot_json: unresolved_snapshot,
        response_meta_json: None,
    };
    let _ = state.db.insert_history(&entry);

    Ok(())
}

#[tauri::command]
pub async fn sse_disconnect(
    session_id: String,
    state: State<'_, AppState>,
) -> Result<bool, KiteError> {
    Ok(state.sse_manager.disconnect(&session_id).await)
}
