use std::{sync::Arc, time::Duration};

use axum::{
    Json,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
    response::{IntoResponse, Response},
};
use rand::RngCore;
use serde::Deserialize;

use super::{AppState, admin::CreateSessionBody};
use crate::terminal::{
    agent::{ChatMessage, MessageContent, execute_agent_turn},
    manager::{ResolveSessionError, SessionView, TerminalManager, TerminalSelector},
    session::{TerminalSession, capture_session_plain, send_session_paste},
};

#[derive(Debug, Deserialize, Default)]
pub struct ListTerminalsQuery {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub alive: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct RenameTerminalBody {
    pub name: String,
}

#[derive(Debug, Deserialize, Default)]
pub struct ReadMessagesQuery {
    #[serde(default)]
    pub index: Option<u64>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(default = "default_read_lines")]
    pub lines: u32,
    #[serde(default)]
    pub since_seq: Option<u64>,
    #[serde(default)]
    pub tail: Option<usize>,
}

impl ReadMessagesQuery {
    fn selector(&self) -> TerminalSelector {
        TerminalSelector {
            index: self.index,
            id: self.id.clone(),
            name: self.name.clone(),
            target: self.target.clone(),
        }
    }
}

fn default_read_lines() -> u32 {
    200
}

#[derive(Debug, Deserialize)]
pub struct SendTerminalMessageBody {
    #[serde(default)]
    pub index: Option<u64>,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub target: Option<String>,
    #[serde(alias = "text", alias = "content")]
    pub message: String,
    #[serde(default = "default_true")]
    pub send_enter: bool,
    #[serde(default)]
    pub wait_reply: bool,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

impl SendTerminalMessageBody {
    fn selector(&self) -> TerminalSelector {
        TerminalSelector {
            index: self.index,
            id: self.id.clone(),
            name: self.name.clone(),
            target: self.target.clone(),
        }
    }
}

fn default_true() -> bool {
    true
}

fn error_response(status: StatusCode, message: impl Into<String>) -> Response {
    (
        status,
        Json(serde_json::json!({
            "ok": false,
            "error": message.into(),
        })),
    )
        .into_response()
}

pub fn check_terminal_api_auth(state: &AppState, headers: &HeaderMap) -> Result<(), Response> {
    let supplied_key =
        headers.contains_key("authorization") || headers.contains_key("x-api-key");
    if supplied_key {
        if state.config.authenticate_headers(headers).is_none() {
            return Err(error_response(
                StatusCode::UNAUTHORIZED,
                "Invalid API key",
            ));
        }
        return Ok(());
    }
    if state.config.terminal_api_require_auth {
        return Err(error_response(
            StatusCode::UNAUTHORIZED,
            "API key required for terminal API",
        ));
    }
    Ok(())
}

pub fn resolve_error_response(err: ResolveSessionError) -> Response {
    match err {
        ResolveSessionError::NotFound(msg) => error_response(StatusCode::NOT_FOUND, msg),
        ResolveSessionError::Ambiguous { query, matches } => (
            StatusCode::CONFLICT,
            Json(serde_json::json!({
                "ok": false,
                "error": format!("multiple terminals match '{query}'; specify index or id"),
                "query": query,
                "matches": matches,
            })),
        )
            .into_response(),
    }
}

pub async fn list_terminals(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ListTerminalsQuery>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let mgr = state.terminal_manager.clone();
    let mut list: Vec<SessionView> =
        match tokio::task::spawn_blocking(move || mgr.list_session_views()).await {
            Ok(v) => v,
            Err(err) => {
                return error_response(
                    StatusCode::INTERNAL_SERVER_ERROR,
                    format!("list terminals task failed: {err}"),
                );
            }
        };

    if let Some(name_filter) = query.name.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        let lower = name_filter.to_ascii_lowercase();
        list.retain(|v| {
            v.name.eq_ignore_ascii_case(name_filter) || v.name.to_ascii_lowercase().contains(&lower)
        });
    }
    if let Some(alive_filter) = query.alive {
        list.retain(|v| v.alive == alive_filter);
    }

    Json(serde_json::json!({
        "ok": true,
        "count": list.len(),
        "terminals": list,
    }))
    .into_response()
}

pub async fn create_terminal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<CreateSessionBody>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let mgr = state.terminal_manager.clone();
    let params = body.into_params();
    match tokio::task::spawn_blocking(move || {
        let session = mgr.create_session(params)?;
        Ok::<_, anyhow::Error>(TerminalManager::build_session_view(&session))
    })
    .await
    {
        Ok(Ok(terminal)) => (
            StatusCode::CREATED,
            Json(serde_json::json!({
                "ok": true,
                "terminal": terminal,
            })),
        )
            .into_response(),
        Ok(Err(err)) => error_response(StatusCode::BAD_REQUEST, format!("{err:#}")),
        Err(err) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("create terminal task failed: {err}"),
        ),
    }
}

pub async fn get_terminal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(target): Path<String>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let session = match state.terminal_manager.resolve_session(&target) {
        Ok(s) => s,
        Err(err) => return resolve_error_response(err),
    };

    match tokio::task::spawn_blocking(move || TerminalManager::build_session_view(&session)).await {
        Ok(terminal) => Json(serde_json::json!({
            "ok": true,
            "terminal": terminal,
        }))
        .into_response(),
        Err(err) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("get terminal task failed: {err}"),
        ),
    }
}

pub async fn rename_terminal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(target): Path<String>,
    Json(body): Json<RenameTerminalBody>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let trimmed = body.name.trim().to_string();
    if trimmed.is_empty() {
        return error_response(StatusCode::BAD_REQUEST, "name must not be empty");
    }

    let session = match state.terminal_manager.rename_session(&target, &trimmed) {
        Ok(s) => s,
        Err(err) => return resolve_error_response(err),
    };

    match tokio::task::spawn_blocking(move || TerminalManager::build_session_view(&session)).await {
        Ok(terminal) => Json(serde_json::json!({
            "ok": true,
            "terminal": terminal,
        }))
        .into_response(),
        Err(err) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("rename terminal task failed: {err}"),
        ),
    }
}

pub async fn delete_terminal(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(target): Path<String>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let session = match state.terminal_manager.resolve_session(&target) {
        Ok(s) => s,
        Err(err) => return resolve_error_response(err),
    };
    let index = session.index;
    let sid = session.id.clone();
    let name = session.name();
    let mgr = state.terminal_manager.clone();
    let delete_id = sid.clone();

    match tokio::task::spawn_blocking(move || mgr.delete_session(&delete_id)).await {
        Ok(Ok(true)) => Json(serde_json::json!({
            "ok": true,
            "deleted": true,
            "index": index,
            "id": sid,
            "name": name,
        }))
        .into_response(),
        Ok(Ok(false)) => error_response(StatusCode::NOT_FOUND, "terminal session not found"),
        Ok(Err(err)) => error_response(StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}")),
        Err(err) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("delete terminal task failed: {err}"),
        ),
    }
}

pub async fn read_terminal_messages_by_target(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(target): Path<String>,
    Query(query): Query<ReadMessagesQuery>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let session = match state.terminal_manager.resolve_session(&target) {
        Ok(s) => s,
        Err(err) => return resolve_error_response(err),
    };
    read_messages_inner(session, query).await
}

pub async fn read_terminal_messages_by_query(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<ReadMessagesQuery>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let session = match state
        .terminal_manager
        .resolve_session_by_selector(&query.selector())
    {
        Ok(s) => s,
        Err(err) => return resolve_error_response(err),
    };
    read_messages_inner(session, query).await
}

async fn read_messages_inner(session: Arc<TerminalSession>, query: ReadMessagesQuery) -> Response {
    let lines = query.lines.clamp(1, 5000);
    let tail = query.tail.filter(|&t| t > 0).map(|t| t.min(5000));
    let since_seq = query.since_seq;

    let res = tokio::task::spawn_blocking(move || {
        let pane_text = capture_session_plain(&session, lines)?;
        let view = TerminalManager::build_session_view(&session);
        let delta = since_seq.map(|seq| session.plain_chunks_after(seq));
        let last_output_at = session.last_output_at_ms();
        Ok::<_, anyhow::Error>((view, pane_text, delta, last_output_at))
    })
    .await;

    match res {
        Ok(Ok((view, mut text, delta, last_output_at))) => {
            if let Some(tail_n) = tail {
                let non_empty: Vec<&str> =
                    text.lines().filter(|l| !l.trim().is_empty()).collect();
                let start = non_empty.len().saturating_sub(tail_n);
                text = non_empty[start..].join("\n");
            }
            let line_count = text.lines().count();
            let mut body = serde_json::json!({
                "ok": true,
                "terminal": {
                    "index": view.index,
                    "id": view.id,
                    "name": view.name,
                    "model_alias": view.model_alias,
                    "alive": view.alive,
                    "busy": view.busy,
                    "detected_agent": view.detected_agent,
                    "detected_model": view.detected_model,
                },
                "output_seq": view.output_seq,
                "last_output_at": last_output_at,
                "line_count": line_count,
                "text": text,
            });
            if let Some((latest_seq, delta_text)) = delta {
                if let Some(obj) = body.as_object_mut() {
                    obj.insert("since_seq".to_string(), serde_json::json!(since_seq));
                    obj.insert("delta_seq".to_string(), serde_json::json!(latest_seq));
                    obj.insert("delta_text".to_string(), serde_json::json!(delta_text));
                }
            }
            Json(body).into_response()
        }
        Ok(Err(err)) => error_response(StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}")),
        Err(err) => error_response(
            StatusCode::INTERNAL_SERVER_ERROR,
            format!("read terminal messages task failed: {err}"),
        ),
    }
}

pub async fn send_terminal_message_by_target(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(target): Path<String>,
    Json(body): Json<SendTerminalMessageBody>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let session = match state.terminal_manager.resolve_session(&target) {
        Ok(s) => s,
        Err(err) => return resolve_error_response(err),
    };
    send_message_inner(state, session, body).await
}

pub async fn send_terminal_message_by_body(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(body): Json<SendTerminalMessageBody>,
) -> Response {
    if let Err(resp) = check_terminal_api_auth(&state, &headers) {
        return resp;
    }

    let session = match state
        .terminal_manager
        .resolve_session_by_selector(&body.selector())
    {
        Ok(s) => s,
        Err(err) => return resolve_error_response(err),
    };
    send_message_inner(state, session, body).await
}

async fn send_message_inner(
    state: AppState,
    session: Arc<TerminalSession>,
    body: SendTerminalMessageBody,
) -> Response {
    if body.wait_reply {
        if body.message.trim().is_empty() {
            return error_response(
                StatusCode::BAD_REQUEST,
                "message must not be empty when wait_reply is true",
            );
        }
        let messages = vec![ChatMessage {
            role: "user".to_string(),
            content: MessageContent::Text(body.message),
        }];
        let timeout = Duration::from_secs(
            body.timeout_secs
                .unwrap_or(state.config.request_timeout_secs)
                .clamp(5, 3600),
        );
        let idle_quiesce = Duration::from_millis(state.config.idle_quiesce_ms);
        let req_id = generate_request_id();
        let term_ref = serde_json::json!({
            "index": session.index,
            "id": session.id,
            "name": session.name(),
        });

        match execute_agent_turn(
            session.clone(),
            &messages,
            None,
            None,
            None,
            false,
            timeout,
            idle_quiesce,
            req_id,
        )
        .await
        {
            Ok(outcome) if outcome.is_error => (
                StatusCode::BAD_GATEWAY,
                Json(serde_json::json!({
                    "ok": false,
                    "error": outcome.reply,
                    "terminal": term_ref,
                    "detected_agent": outcome.detected_agent.label(),
                    "detected_model": outcome.detected_model,
                    "detected_effort": outcome.detected_effort,
                    "elapsed_ms": outcome.elapsed_ms,
                    "output_seq": session.current_output_seq(),
                })),
            )
                .into_response(),
            Ok(outcome) => Json(serde_json::json!({
                "ok": true,
                "terminal": term_ref,
                "reply": outcome.reply,
                "detected_agent": outcome.detected_agent.label(),
                "detected_model": outcome.detected_model,
                "detected_effort": outcome.detected_effort,
                "usage": outcome.usage,
                "elapsed_ms": outcome.elapsed_ms,
                "output_seq": session.current_output_seq(),
            }))
            .into_response(),
            Err(err) => {
                let status = if err.to_string().contains("timed out") {
                    StatusCode::GATEWAY_TIMEOUT
                } else {
                    StatusCode::BAD_GATEWAY
                };
                error_response(status, format!("{err:#}"))
            }
        }
    } else {
        if body.message.is_empty() && !body.send_enter {
            return error_response(
                StatusCode::BAD_REQUEST,
                "message is empty and send_enter is false",
            );
        }
        let sent_chars = body.message.chars().count();
        let seq_before = session.current_output_seq();
        let term_index = session.index;
        let term_id = session.id.clone();
        let term_name = session.name();
        let text = body.message;
        let send_enter = body.send_enter;
        let sess_clone = session.clone();

        match tokio::task::spawn_blocking(move || send_session_paste(&sess_clone, &text, send_enter))
            .await
        {
            Ok(Ok(())) => Json(serde_json::json!({
                "ok": true,
                "terminal": {
                    "index": term_index,
                    "id": term_id,
                    "name": term_name,
                },
                "sent_chars": sent_chars,
                "send_enter": send_enter,
                "output_seq_before": seq_before,
                "output_seq_after": session.current_output_seq(),
            }))
            .into_response(),
            Ok(Err(err)) => {
                error_response(StatusCode::INTERNAL_SERVER_ERROR, format!("{err:#}"))
            }
            Err(err) => error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("send terminal message task failed: {err}"),
            ),
        }
    }
}

fn generate_request_id() -> String {
    let mut bytes = [0u8; 6];
    rand::thread_rng().fill_bytes(&mut bytes);
    format!(
        "termmsg-{}",
        bytes.iter().map(|b| format!("{b:02x}")).collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        config::AppConfig,
        routes::{build_router, build_terminal_api_router},
        terminal::manager::TerminalManager,
    };

    #[test]
    fn deserializes_send_body_aliases_and_selectors() {
        let b1: SendTerminalMessageBody = serde_json::from_str(
            r#"{"index": 2, "text": "hello world", "send_enter": false}"#,
        )
        .unwrap();
        assert_eq!(b1.index, Some(2));
        assert_eq!(b1.message, "hello world");
        assert!(!b1.send_enter);
        assert!(!b1.wait_reply);

        let b2: SendTerminalMessageBody = serde_json::from_str(
            r#"{"name": "coder", "content": "status?", "wait_reply": true, "timeout_secs": 30}"#,
        )
        .unwrap();
        assert_eq!(b2.name.as_deref(), Some("coder"));
        assert_eq!(b2.message, "status?");
        assert!(b2.send_enter);
        assert!(b2.wait_reply);
        assert_eq!(b2.timeout_secs, Some(30));
    }

    #[test]
    fn builds_main_and_terminal_api_routers_without_route_conflicts() {
        let dir = std::env::temp_dir().join(format!("gp_router_test_{}", std::process::id()));
        let _ = std::fs::create_dir_all(&dir);
        let cfg_path = dir.join("config.json");
        std::fs::write(
            &cfg_path,
            r#"{"api_keys":["gp-demo-key"],"models":[]}"#,
        )
        .unwrap();
        unsafe {
            std::env::set_var("GEMINI_PROXY_DATA_DIR", &dir);
            std::env::set_var("GEMINI_PROXY_CONFIG", &cfg_path);
        }
        // Build routers directly using TerminalManager::new on temp dir and minimal AppConfig.
        let manager = TerminalManager::new(&dir).unwrap();
        let config = Arc::new(AppConfig::load().unwrap());
        let state = AppState {
            config,
            terminal_manager: manager,
        };
        let _main = build_router(state.clone());
        let _term = build_terminal_api_router(state);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
