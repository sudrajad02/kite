use chrono::Utc;
use tauri::State;
use uuid::Uuid;

use crate::commands::{
    load_template_context, persist_script_env_mutations, verify_workspace_trusted_for_scripts,
};
use crate::engines::http::{build_url_with_params, read_temp_response_full, save_temp_response_to};
use crate::engines::script::{
    apply_script_mutations_to_http, http_spec_to_script_input, run_post_response_script,
    run_pre_request_script, ScriptResponseInput,
};
use crate::error::KiteError;
use crate::models::common::RequestKind;
use crate::models::history::HistoryEntry;
use crate::models::http::{HttpRequestSpec, HttpResponse};
use crate::models::script::ScriptExecutionReport;
use crate::AppState;

#[tauri::command]
pub async fn send_http_request(
    spec: HttpRequestSpec,
    state: State<'_, AppState>,
) -> Result<HttpResponse, KiteError> {
    let mut ctx = load_template_context(spec.workspace_root.as_deref(), spec.env_slug.as_deref());
    let unresolved_snapshot = ctx.redact(&serde_json::to_string(&spec)?);
    let mut resolved = ctx.resolve_http_spec(&spec);

    let mut report = ScriptExecutionReport::default();

    if let Some(pre_script) = spec
        .scripts
        .as_ref()
        .and_then(|s| s.pre_request.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        verify_workspace_trusted_for_scripts(spec.workspace_root.as_deref(), &state.db)?;
        let req_input = http_spec_to_script_input(&resolved);
        let outcome =
            run_pre_request_script(pre_script.to_string(), req_input, ctx.variables().clone())
                .await?;

        report.pre_request_ran = true;
        report.duration_ms += outcome.duration_ms;
        report.env_updates_count += outcome.env_mutations.len();
        persist_script_env_mutations(
            &mut ctx,
            spec.workspace_root.as_deref(),
            spec.env_slug.as_deref(),
            &outcome.env_mutations,
        );

        for mut entry in outcome.console {
            entry.message = ctx.redact(&entry.message);
            report.console.push(entry);
        }

        if let Some(err_msg) = outcome.error {
            return Err(KiteError::Script(ctx.redact(&err_msg)));
        }

        if let Some(mutated) = outcome.mutated_req {
            apply_script_mutations_to_http(&mut resolved, &mutated);
            resolved = ctx.resolve_http_spec(&resolved);
        }
    }

    let method = resolved.method.trim().to_ascii_uppercase();
    let url = resolved.url.trim().to_string();

    let jar_cookies = if resolved.use_cookie_jar {
        if let Ok(parsed_url) =
            build_url_with_params(&resolved.url, &resolved.params, &resolved.auth)
        {
            state
                .db
                .get_cookies_for_url(&parsed_url)
                .unwrap_or_default()
        } else {
            Vec::new()
        }
    } else {
        Vec::new()
    };

    let use_jar = resolved.use_cookie_jar;
    let post_req_input = http_spec_to_script_input(&resolved);
    let mut resp = state
        .http_manager
        .execute_with_cookies(resolved, state.temp_dir.clone(), jar_cookies)
        .await
        .map_err(|e| ctx.redact_error(e))?;

    if use_jar {
        for cookie in &resp.received_cookies {
            let _ = state.db.upsert_cookie(cookie);
        }
    }

    if let Some(post_script) = spec
        .scripts
        .as_ref()
        .and_then(|s| s.post_response.as_deref())
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        verify_workspace_trusted_for_scripts(spec.workspace_root.as_deref(), &state.db)?;
        let res_input = ScriptResponseInput {
            status: resp.status,
            status_text: resp.status_text.clone(),
            headers: resp
                .headers
                .iter()
                .map(|h| (h.key.clone(), h.value.clone()))
                .collect(),
            body: if resp.is_binary {
                String::new()
            } else {
                resp.body_text.clone()
            },
            duration_ms: resp.timing.total_ms,
            size_bytes: resp.size_bytes,
        };

        let outcome = run_post_response_script(
            post_script.to_string(),
            post_req_input,
            res_input,
            ctx.variables().clone(),
        )
        .await?;

        report.post_response_ran = true;
        report.duration_ms += outcome.duration_ms;
        report.env_updates_count += outcome.env_mutations.len();
        persist_script_env_mutations(
            &mut ctx,
            spec.workspace_root.as_deref(),
            spec.env_slug.as_deref(),
            &outcome.env_mutations,
        );

        for mut entry in outcome.console {
            entry.message = ctx.redact(&entry.message);
            report.console.push(entry);
        }
        for mut t in outcome.tests {
            t.error = t.error.map(|e| ctx.redact(&e));
            report.tests.push(t);
        }
        if let Some(err_msg) = outcome.error {
            report.error = Some(ctx.redact(&err_msg));
        }
    }

    if report.pre_request_ran || report.post_response_ran {
        resp.script_report = Some(report);
    }

    let meta_json = serde_json::json!({
        "status": resp.status,
        "statusText": resp.status_text,
        "httpVersion": resp.http_version,
        "contentType": resp.content_type,
        "timing": resp.timing,
    })
    .to_string();

    let entry = HistoryEntry {
        id: Uuid::new_v4().to_string(),
        timestamp_ms: Utc::now().timestamp_millis(),
        kind: RequestKind::Http,
        method: Some(method),
        url: ctx.redact(&url),
        status: Some(resp.status),
        duration_ms: Some(resp.timing.total_ms),
        size_bytes: Some(resp.size_bytes),
        request_snapshot_json: unresolved_snapshot,
        response_meta_json: Some(meta_json),
    };
    let _ = state.db.insert_history(&entry);

    Ok(resp)
}

#[tauri::command]
pub async fn cancel_http_request(
    request_id: String,
    state: State<'_, AppState>,
) -> Result<bool, KiteError> {
    Ok(state.http_manager.cancel(&request_id).await)
}

#[tauri::command]
pub async fn load_full_response_file(
    temp_file_path: String,
    state: State<'_, AppState>,
) -> Result<String, KiteError> {
    read_temp_response_full(&state.temp_dir, &temp_file_path).await
}

#[tauri::command]
pub async fn save_response_file(
    temp_file_path: String,
    dest_path: String,
    state: State<'_, AppState>,
) -> Result<u64, KiteError> {
    save_temp_response_to(&state.temp_dir, &temp_file_path, &dest_path).await
}
