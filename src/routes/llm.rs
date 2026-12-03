use std::{convert::Infallible, sync::Arc, time::Duration};

use axum::{
    Json,
    extract::{Path, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode},
    response::{
        IntoResponse, Response,
        sse::{Event, KeepAlive, Sse},
    },
};
use futures_util::stream;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use tracing::{error, info, warn};

use super::AppState;
use crate::{
    config::{AuthenticatedKey, ModelSpec},
    terminal::{
        account_rotation::{current_active_codebuddy_account_id, rotate_codebuddy_account},
        agent::{
            AgentTurnOutcome, ChatMessage, DetectedAgent, MessageContent, TurnUsage,
            canonical_messages_hash, execute_agent_turn, pane_has_quota_exhausted,
        },
        manager::{AcquireError, TurnMode},
        session::{TerminalSession, now_millis},
    },
};

const MAX_ACCOUNT_ROTATIONS: usize = 2;

#[derive(Debug, Deserialize, Default)]
pub struct ReasoningConfig {
    #[serde(default)]
    pub effort: Option<String>,
}

#[derive(Debug, Deserialize, Default)]
pub struct StreamOptions {
    #[serde(default)]
    pub include_usage: bool,
}

#[derive(Debug, Deserialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub stream_options: Option<StreamOptions>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub reasoning: Option<ReasoningConfig>,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

#[derive(Debug, Deserialize)]
pub struct ResponsesRequest {
    pub model: String,
    #[serde(default)]
    pub instructions: Option<String>,
    #[serde(default)]
    pub input: Value,
    #[serde(default)]
    pub previous_response_id: Option<String>,
    #[serde(default)]
    pub stream: bool,
    #[serde(default)]
    pub reasoning: Option<ReasoningConfig>,
    #[serde(default)]
    pub reasoning_effort: Option<String>,
    #[serde(default)]
    pub timeout_secs: Option<u64>,
}

fn normalize_reasoning_effort(
    direct: Option<&str>,
    nested: Option<&ReasoningConfig>,
) -> Option<String> {
    direct
        .or_else(|| nested.and_then(|r| r.effort.as_deref()))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_ascii_lowercase())
}

#[derive(Debug, Serialize)]
struct OpenAiErrorEnvelope {
    error: OpenAiErrorBody,
}

#[derive(Debug, Serialize)]
struct OpenAiErrorBody {
    message: String,
    #[serde(rename = "type")]
    error_type: &'static str,
    param: Option<&'static str>,
    code: &'static str,
}

fn openai_error(
    status: StatusCode,
    message: impl Into<String>,
    error_type: &'static str,
    code: &'static str,
) -> Response {
    (
        status,
        Json(OpenAiErrorEnvelope {
            error: OpenAiErrorBody {
                message: message.into(),
                error_type,
                param: None,
                code,
            },
        }),
    )
        .into_response()
}

fn map_acquire_error(err: AcquireError) -> Response {
    match err {
        AcquireError::Forbidden(msg) => {
            openai_error(StatusCode::FORBIDDEN, msg, "invalid_request_error", "model_not_allowed")
        }
        AcquireError::ModelNotFound(msg) => {
            openai_error(StatusCode::NOT_FOUND, msg, "invalid_request_error", "model_not_found")
        }
        AcquireError::PreviousResponseNotFound(msg) => openai_error(
            StatusCode::NOT_FOUND,
            msg,
            "invalid_request_error",
            "previous_response_not_found",
        ),
        AcquireError::TooManyBusySessions(msg) => openai_error(
            StatusCode::TOO_MANY_REQUESTS,
            msg,
            "rate_limit_error",
            "too_many_busy_sessions",
        ),
        AcquireError::Internal(err) => openai_error(
            StatusCode::BAD_GATEWAY,
            format!("{err:#}"),
            "server_error",
            "launch_failed",
        ),
    }
}

struct TurnExecutionResult {
    session: Arc<TerminalSession>,
    mode: TurnMode,
    outcome: AgentTurnOutcome,
    rotated_account_id: Option<String>,
}

#[allow(clippy::too_many_arguments)]
async fn run_turn_with_model_and_rotation(
    state: &AppState,
    auth_key: &AuthenticatedKey,
    model_spec: Option<&ModelSpec>,
    desired_reasoning_effort: Option<&str>,
    full_messages: &[ChatMessage],
    mut session: Arc<TerminalSession>,
    mut mode: TurnMode,
    mut messages_to_send: Vec<ChatMessage>,
    explicit_conv_id: Option<&str>,
    timeout: Duration,
    idle_quiesce: Duration,
    req_id: &str,
) -> std::result::Result<TurnExecutionResult, Response> {
    let desired_model = model_spec.and_then(|s| s.upstream_model.as_deref());
    let switch_model_command = model_spec.and_then(|s| s.switch_model_command.as_deref());
    let mut tried_account_ids: Vec<String> = Vec::new();
    let mut rotated_account_id: Option<String> = None;

    for attempt in 0..=MAX_ACCOUNT_ROTATIONS {
        let allow_switch_when_unknown = mode == TurnMode::Continue || !session.managed;
        let outcome = match execute_agent_turn(
            session.clone(),
            &messages_to_send,
            desired_model,
            desired_reasoning_effort,
            switch_model_command,
            allow_switch_when_unknown,
            timeout,
            idle_quiesce,
            format!("{req_id}-a{attempt}"),
        )
        .await
        {
            Ok(outcome) => outcome,
            Err(err) => {
                error!(request_id = %req_id, session_id = %session.id, "agent turn failed: {err:#}");
                let status = if err.to_string().contains("timed out") {
                    StatusCode::GATEWAY_TIMEOUT
                } else {
                    StatusCode::BAD_GATEWAY
                };
                return Err(openai_error(
                    status,
                    format!("{err:#}"),
                    "server_error",
                    "agent_error",
                ));
            }
        };

        let quota_hit = pane_has_quota_exhausted(&outcome.reply)
            .or_else(|| pane_has_quota_exhausted(&outcome.pane_tail));

        if let Some(marker) = quota_hit {
            if outcome.detected_agent == DetectedAgent::CodeBuddy && attempt < MAX_ACCOUNT_ROTATIONS
            {
                if let Some(spec) = model_spec {
                    let tried_snapshot = tried_account_ids.clone();
                    let rotate_res = tokio::task::spawn_blocking(move || {
                        let mut tried = tried_snapshot;
                        if let Some(active_id) = current_active_codebuddy_account_id() {
                            if !tried.contains(&active_id) {
                                tried.push(active_id);
                            }
                        }
                        let rotated = rotate_codebuddy_account(&tried)?;
                        Ok::<_, anyhow::Error>((tried, rotated))
                    })
                    .await;

                    if let Ok(Ok((new_tried, Some(rotated)))) = rotate_res {
                        tried_account_ids = new_tried;
                        tried_account_ids.push(rotated.account_id.clone());
                        warn!(
                            request_id = %req_id,
                            session_id = %session.id,
                            marker,
                            new_account = %rotated.account_id,
                            "quota exhausted detected; rotated CodeBuddy account and respawning tmux session"
                        );
                        let mgr = state.terminal_manager.clone();
                        let old_sid = session.id.clone();
                        let auth_clone = auth_key.clone();
                        let spec_clone = spec.clone();
                        let conv_clone = explicit_conv_id.map(str::to_string);
                        match tokio::task::spawn_blocking(move || {
                            mgr.replace_exhausted_session(
                                &old_sid,
                                &auth_clone,
                                &spec_clone,
                                conv_clone.as_deref(),
                            )
                        })
                        .await
                        {
                            Ok(Ok(fresh_session)) => {
                                session = fresh_session;
                                mode = TurnMode::New;
                                messages_to_send = full_messages.to_vec();
                                rotated_account_id = Some(rotated.account_id);
                                continue;
                            }
                            Ok(Err(err)) => return Err(map_acquire_error(err)),
                            Err(err) => {
                                return Err(openai_error(
                                    StatusCode::BAD_GATEWAY,
                                    format!("failed to respawn session after rotation: {err}"),
                                    "server_error",
                                    "rotation_respawn_failed",
                                ));
                            }
                        }
                    }
                }
            }
        }

        return Ok(TurnExecutionResult {
            session,
            mode,
            outcome,
            rotated_account_id,
        });
    }

    Err(openai_error(
        StatusCode::TOO_MANY_REQUESTS,
        "all CodeBuddy accounts exhausted quota",
        "rate_limit_error",
        "quota_exhausted",
    ))
}

pub async fn list_models(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let Some(auth_key) = state.config.authenticate_headers(&headers) else {
        return openai_error(
            StatusCode::UNAUTHORIZED,
            "Invalid or missing API key",
            "invalid_request_error",
            "invalid_api_key",
        );
    };

    let created = now_millis() / 1000;
    let mut seen = std::collections::HashSet::new();
    let mut data: Vec<Value> = Vec::new();

    for spec in state.config.list_models() {
        let can_canonical = auth_key.can_access_model(&spec.id);
        let owned_by = spec.upstream_provider.as_deref().unwrap_or("any-cli-proxy");
        if can_canonical && seen.insert(spec.id.clone()) {
            data.push(serde_json::json!({
                "id": spec.id,
                "object": "model",
                "created": created,
                "owned_by": owned_by,
            }));
        }
        for alias in &spec.aliases {
            if (can_canonical || auth_key.can_access_model(alias)) && seen.insert(alias.clone()) {
                data.push(serde_json::json!({
                    "id": alias,
                    "object": "model",
                    "created": created,
                    "owned_by": owned_by,
                }));
            }
        }
    }

    for s in state.terminal_manager.list_sessions() {
        if !auth_key.can_access_model(&s.model_alias) {
            continue;
        }
        if let Some(ref owner) = s.owner_key_id {
            if owner != &auth_key.id {
                continue;
            }
        }
        if seen.insert(s.model_alias.clone()) {
            data.push(serde_json::json!({
                "id": s.model_alias,
                "object": "model",
                "created": created,
                "owned_by": "any-cli-proxy",
            }));
        }
    }

    Json(serde_json::json!({
        "object": "list",
        "data": data,
    }))
    .into_response()
}

pub async fn retrieve_model(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(model_id): Path<String>,
) -> Response {
    let Some(auth_key) = state.config.authenticate_headers(&headers) else {
        return openai_error(
            StatusCode::UNAUTHORIZED,
            "Invalid or missing API key",
            "invalid_request_error",
            "invalid_api_key",
        );
    };

    let created = now_millis() / 1000;
    let target = model_id.trim();

    if let Some(spec) = state.config.find_model(target) {
        if !auth_key.can_access_model(&spec.id) && !auth_key.can_access_model(target) {
            return openai_error(
                StatusCode::FORBIDDEN,
                format!("API key '{}' is not permitted to access model '{}'", auth_key.name, target),
                "invalid_request_error",
                "model_not_allowed",
            );
        }
        let resolved_id = if spec.id.eq_ignore_ascii_case(target) {
            spec.id.clone()
        } else if let Some(alias) = spec.aliases.iter().find(|a| a.eq_ignore_ascii_case(target)) {
            alias.clone()
        } else if let Some(up) = spec
            .upstream_model
            .as_deref()
            .filter(|u| u.eq_ignore_ascii_case(target))
        {
            up.to_string()
        } else {
            target.to_string()
        };
        let owned_by = spec.upstream_provider.as_deref().unwrap_or("any-cli-proxy");
        return Json(serde_json::json!({
            "id": resolved_id,
            "object": "model",
            "created": created,
            "owned_by": owned_by,
        }))
        .into_response();
    }

    for s in state.terminal_manager.list_sessions() {
        if s.model_alias == target || s.id == target {
            if !auth_key.can_access_model(&s.model_alias) {
                return openai_error(
                    StatusCode::FORBIDDEN,
                    format!(
                        "API key '{}' is not permitted to access model '{}'",
                        auth_key.name, s.model_alias
                    ),
                    "invalid_request_error",
                    "model_not_allowed",
                );
            }
            if let Some(ref owner) = s.owner_key_id {
                if owner != &auth_key.id {
                    continue;
                }
            }
            return Json(serde_json::json!({
                "id": s.model_alias,
                "object": "model",
                "created": created,
                "owned_by": "any-cli-proxy",
            }))
            .into_response();
        }
    }

    openai_error(
        StatusCode::NOT_FOUND,
        format!("The model `{target}` does not exist"),
        "invalid_request_error",
        "model_not_found",
    )
}

pub async fn chat_completions(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ChatCompletionRequest>,
) -> Response {
    let Some(auth_key) = state.config.authenticate_headers(&headers) else {
        return openai_error(
            StatusCode::UNAUTHORIZED,
            "Invalid or missing API key",
            "invalid_request_error",
            "invalid_api_key",
        );
    };

    if req.messages.is_empty() {
        return openai_error(
            StatusCode::BAD_REQUEST,
            "messages must be a non-empty array",
            "invalid_request_error",
            "invalid_messages",
        );
    }

    let explicit_conv_id = headers
        .get("x-conversation-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let model_spec = state.config.find_model(&req.model);
    let acquired = match state.terminal_manager.acquire_session_for_turn(
        &auth_key,
        &req.model,
        model_spec.as_ref(),
        &req.messages,
        None,
        explicit_conv_id.as_deref(),
        state.config.default_session_id.as_deref(),
    ) {
        Ok(acq) => acq,
        Err(err) => return map_acquire_error(err),
    };

    let req_id = generate_id("chatcmpl-");
    let timeout = Duration::from_secs(
        req.timeout_secs
            .unwrap_or(state.config.request_timeout_secs)
            .clamp(5, 3600),
    );
    let idle_quiesce = Duration::from_millis(state.config.idle_quiesce_ms);
    let requested_effort =
        normalize_reasoning_effort(req.reasoning_effort.as_deref(), req.reasoning.as_ref());

    info!(
        request_id = %req_id,
        key_id = %auth_key.id,
        session_id = %acquired.session.id,
        model = %req.model,
        reasoning_effort = ?requested_effort,
        turn_mode = acquired.mode.as_str(),
        stream = req.stream,
        endpoint = "chat_completions",
        "dispatching LLM API request to tmux terminal agent"
    );

    let exec = match run_turn_with_model_and_rotation(
        &state,
        &auth_key,
        model_spec.as_ref(),
        requested_effort.as_deref(),
        &req.messages,
        acquired.session,
        acquired.mode,
        acquired.messages_to_send,
        explicit_conv_id.as_deref(),
        timeout,
        idle_quiesce,
        &req_id,
    )
    .await
    {
        Ok(res) => res,
        Err(err_resp) => return err_resp,
    };

    if exec.outcome.is_error {
        let mut err_resp = openai_error(
            StatusCode::BAD_GATEWAY,
            exec.outcome.reply.clone(),
            "server_error",
            "upstream_agent_error",
        );
        attach_observability_headers(
            &mut err_resp,
            &exec.session.id,
            exec.mode.as_str(),
            exec.outcome.detected_model.as_deref(),
            requested_effort.as_deref(),
            exec.outcome.detected_effort.as_deref(),
            exec.outcome.switched_model.as_deref(),
            exec.rotated_account_id.as_deref(),
        );
        return err_resp;
    }

    let mut full_after_turn = req.messages.clone();
    full_after_turn.push(ChatMessage {
        role: "assistant".to_string(),
        content: MessageContent::Text(exec.outcome.reply.clone()),
    });
    let new_hash = canonical_messages_hash(&full_after_turn);
    exec.session
        .record_turn(new_hash, None, explicit_conv_id);
    let _ = state.terminal_manager.persist_sessions();

    let created = now_millis() / 1000;
    let prompt_tokens = exec
        .outcome
        .usage
        .map(|u| u.input_tokens as usize)
        .unwrap_or_else(|| estimate_prompt_tokens(&req.messages));
    let completion_tokens = exec
        .outcome
        .usage
        .map(|u| u.output_tokens as usize)
        .unwrap_or_else(|| estimate_tokens(&exec.outcome.reply));
    let include_usage = req
        .stream_options
        .as_ref()
        .is_some_and(|opts| opts.include_usage);

    let mut resp = if req.stream {
        let usage_json = include_usage.then(|| {
            build_chat_usage_json(prompt_tokens, completion_tokens, exec.outcome.usage)
        });
        let chunks = build_sse_chunks_with_usage(
            &req_id,
            created,
            &req.model,
            &exec.outcome.reply,
            include_usage,
            usage_json,
        );
        let sse_stream = stream::iter(
            chunks
                .into_iter()
                .map(|payload| Ok::<Event, Infallible>(Event::default().data(payload))),
        );
        Sse::new(sse_stream)
            .keep_alive(KeepAlive::default())
            .into_response()
    } else {
        let response = build_chat_completion_json_with_usage(
            &req_id,
            created,
            &req.model,
            &exec.outcome.reply,
            prompt_tokens,
            completion_tokens,
            exec.outcome.usage,
        );
        Json(response).into_response()
    };

    attach_observability_headers(
        &mut resp,
        &exec.session.id,
        exec.mode.as_str(),
        exec.outcome.detected_model.as_deref(),
        requested_effort.as_deref(),
        exec.outcome.detected_effort.as_deref(),
        exec.outcome.switched_model.as_deref(),
        exec.rotated_account_id.as_deref(),
    );
    resp
}

pub async fn responses(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<ResponsesRequest>,
) -> Response {
    let Some(auth_key) = state.config.authenticate_headers(&headers) else {
        return openai_error(
            StatusCode::UNAUTHORIZED,
            "Invalid or missing API key",
            "invalid_request_error",
            "invalid_api_key",
        );
    };

    let messages = responses_to_chat_messages(req.instructions.as_deref(), &req.input);
    if messages.is_empty() {
        return openai_error(
            StatusCode::BAD_REQUEST,
            "input must not be empty",
            "invalid_request_error",
            "invalid_input",
        );
    }

    let explicit_conv_id = headers
        .get("x-conversation-id")
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string);

    let model_spec = state.config.find_model(&req.model);
    let acquired = match state.terminal_manager.acquire_session_for_turn(
        &auth_key,
        &req.model,
        model_spec.as_ref(),
        &messages,
        req.previous_response_id.as_deref(),
        explicit_conv_id.as_deref(),
        state.config.default_session_id.as_deref(),
    ) {
        Ok(acq) => acq,
        Err(err) => return map_acquire_error(err),
    };

    let req_id = generate_id("resp_");
    let timeout = Duration::from_secs(
        req.timeout_secs
            .unwrap_or(state.config.request_timeout_secs)
            .clamp(5, 3600),
    );
    let idle_quiesce = Duration::from_millis(state.config.idle_quiesce_ms);
    let requested_effort =
        normalize_reasoning_effort(req.reasoning_effort.as_deref(), req.reasoning.as_ref());

    info!(
        request_id = %req_id,
        key_id = %auth_key.id,
        session_id = %acquired.session.id,
        model = %req.model,
        reasoning_effort = ?requested_effort,
        turn_mode = acquired.mode.as_str(),
        stream = req.stream,
        endpoint = "responses",
        "dispatching Responses API request to tmux terminal agent"
    );

    let exec = match run_turn_with_model_and_rotation(
        &state,
        &auth_key,
        model_spec.as_ref(),
        requested_effort.as_deref(),
        &messages,
        acquired.session,
        acquired.mode,
        acquired.messages_to_send,
        explicit_conv_id.as_deref(),
        timeout,
        idle_quiesce,
        &req_id,
    )
    .await
    {
        Ok(res) => res,
        Err(err_resp) => return err_resp,
    };

    if exec.outcome.is_error {
        let mut err_resp = openai_error(
            StatusCode::BAD_GATEWAY,
            exec.outcome.reply.clone(),
            "server_error",
            "upstream_agent_error",
        );
        attach_observability_headers(
            &mut err_resp,
            &exec.session.id,
            exec.mode.as_str(),
            exec.outcome.detected_model.as_deref(),
            requested_effort.as_deref(),
            exec.outcome.detected_effort.as_deref(),
            exec.outcome.switched_model.as_deref(),
            exec.rotated_account_id.as_deref(),
        );
        return err_resp;
    }

    let mut full_after_turn = messages.clone();
    full_after_turn.push(ChatMessage {
        role: "assistant".to_string(),
        content: MessageContent::Text(exec.outcome.reply.clone()),
    });
    let new_hash = canonical_messages_hash(&full_after_turn);
    exec.session
        .record_turn(new_hash, Some(req_id.clone()), explicit_conv_id);
    let _ = state.terminal_manager.persist_sessions();

    let created = now_millis() / 1000;
    let prompt_tokens = exec
        .outcome
        .usage
        .map(|u| u.input_tokens as usize)
        .unwrap_or_else(|| estimate_prompt_tokens(&messages));
    let completion_tokens = exec
        .outcome
        .usage
        .map(|u| u.output_tokens as usize)
        .unwrap_or_else(|| estimate_tokens(&exec.outcome.reply));

    let effective_effort = exec
        .outcome
        .detected_effort
        .as_deref()
        .or(requested_effort.as_deref());
    let resp_meta = ResponsesMeta {
        instructions: req.instructions.as_deref(),
        previous_response_id: req.previous_response_id.as_deref(),
        reasoning_effort: effective_effort,
    };

    let mut resp = if req.stream {
        let events = build_responses_sse_events_with_meta(
            &req_id,
            created,
            &req.model,
            &exec.outcome.reply,
            prompt_tokens,
            completion_tokens,
            exec.outcome.usage,
            &resp_meta,
        );
        let sse_stream = stream::iter(events.into_iter().map(|(evt_name, payload)| {
            let event = match evt_name {
                Some(name) => Event::default().event(name).data(payload),
                None => Event::default().data(payload),
            };
            Ok::<Event, Infallible>(event)
        }));
        Sse::new(sse_stream)
            .keep_alive(KeepAlive::default())
            .into_response()
    } else {
        let response = build_responses_json_with_meta(
            &req_id,
            created,
            &req.model,
            &exec.outcome.reply,
            prompt_tokens,
            completion_tokens,
            exec.outcome.usage,
            &resp_meta,
        );
        Json(response).into_response()
    };

    attach_observability_headers(
        &mut resp,
        &exec.session.id,
        exec.mode.as_str(),
        exec.outcome.detected_model.as_deref(),
        requested_effort.as_deref(),
        exec.outcome.detected_effort.as_deref(),
        exec.outcome.switched_model.as_deref(),
        exec.rotated_account_id.as_deref(),
    );
    resp
}

#[allow(clippy::too_many_arguments)]
fn attach_observability_headers(
    resp: &mut Response,
    session_id: &str,
    turn_mode: &str,
    detected_model: Option<&str>,
    requested_effort: Option<&str>,
    detected_effort: Option<&str>,
    switched_model: Option<&str>,
    rotated_account_id: Option<&str>,
) {
    if let Ok(val) = HeaderValue::from_str(session_id) {
        resp.headers_mut()
            .insert(HeaderName::from_static("x-any-cli-proxy-session-id"), val);
    }
    if let Ok(val) = HeaderValue::from_str(turn_mode) {
        resp.headers_mut()
            .insert(HeaderName::from_static("x-any-cli-proxy-turn-mode"), val);
    }
    if let Some(m) = detected_model {
        if let Ok(val) = HeaderValue::from_str(m) {
            resp.headers_mut()
                .insert(HeaderName::from_static("x-any-cli-proxy-detected-model"), val);
        }
    }
    if let Some(e) = requested_effort {
        if let Ok(val) = HeaderValue::from_str(e) {
            resp.headers_mut().insert(
                HeaderName::from_static("x-any-cli-proxy-requested-effort"),
                val,
            );
        }
    }
    if let Some(e) = detected_effort {
        if let Ok(val) = HeaderValue::from_str(e) {
            resp.headers_mut().insert(
                HeaderName::from_static("x-any-cli-proxy-detected-effort"),
                val,
            );
        }
    }
    if let Some(m) = switched_model {
        if let Ok(val) = HeaderValue::from_str(m) {
            resp.headers_mut()
                .insert(HeaderName::from_static("x-any-cli-proxy-model-switched"), val);
        }
    }
    if let Some(acc) = rotated_account_id {
        if let Ok(val) = HeaderValue::from_str(acc) {
            resp.headers_mut()
                .insert(HeaderName::from_static("x-any-cli-proxy-account-rotated"), val);
        }
    }
}

pub fn responses_to_chat_messages(instructions: Option<&str>, input: &Value) -> Vec<ChatMessage> {
    let mut messages = Vec::new();
    if let Some(inst) = instructions.map(str::trim).filter(|s| !s.is_empty()) {
        messages.push(ChatMessage {
            role: "system".to_string(),
            content: MessageContent::Text(inst.to_string()),
        });
    }

    match input {
        Value::String(s) => {
            let trimmed = s.trim();
            if !trimmed.is_empty() {
                messages.push(ChatMessage {
                    role: "user".to_string(),
                    content: MessageContent::Text(trimmed.to_string()),
                });
            }
        }
        Value::Array(items) => {
            for item in items {
                if let Some(s) = item.as_str() {
                    let trimmed = s.trim();
                    if !trimmed.is_empty() {
                        messages.push(ChatMessage {
                            role: "user".to_string(),
                            content: MessageContent::Text(trimmed.to_string()),
                        });
                    }
                    continue;
                }
                let role = item
                    .get("role")
                    .and_then(Value::as_str)
                    .unwrap_or("user")
                    .to_string();
                let text = extract_responses_item_text(item);
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    messages.push(ChatMessage {
                        role,
                        content: MessageContent::Text(trimmed.to_string()),
                    });
                }
            }
        }
        Value::Object(_) => {
            let text = extract_responses_item_text(input);
            let trimmed = text.trim();
            if !trimmed.is_empty() {
                let role = input
                    .get("role")
                    .and_then(Value::as_str)
                    .unwrap_or("user")
                    .to_string();
                messages.push(ChatMessage {
                    role,
                    content: MessageContent::Text(trimmed.to_string()),
                });
            }
        }
        _ => {}
    }

    messages
}

fn extract_responses_item_text(item: &Value) -> String {
    if let Some(s) = item.get("text").and_then(Value::as_str) {
        return s.to_string();
    }
    match item.get("content") {
        Some(Value::String(s)) => s.clone(),
        Some(Value::Array(parts)) => parts
            .iter()
            .filter_map(|part| {
                part.get("text")
                    .and_then(Value::as_str)
                    .or_else(|| part.as_str())
            })
            .collect::<Vec<_>>()
            .join("\n"),
        _ => String::new(),
    }
}

const SYSTEM_FINGERPRINT: &str = "fp_any_cli_proxy";

#[derive(Debug, Default, Clone)]
pub struct ResponsesMeta<'a> {
    pub instructions: Option<&'a str>,
    pub previous_response_id: Option<&'a str>,
    pub reasoning_effort: Option<&'a str>,
}

pub fn build_chat_usage_json(
    prompt_tokens: usize,
    completion_tokens: usize,
    native_usage: Option<TurnUsage>,
) -> Value {
    let (prompt, completion, total, cached, reasoning) = match native_usage {
        Some(u) => (
            u.input_tokens as usize,
            u.output_tokens as usize,
            u.total_tokens as usize,
            u.cached_input_tokens as usize,
            u.reasoning_output_tokens as usize,
        ),
        None => (
            prompt_tokens,
            completion_tokens,
            prompt_tokens + completion_tokens,
            0,
            0,
        ),
    };
    serde_json::json!({
        "prompt_tokens": prompt,
        "completion_tokens": completion,
        "total_tokens": total,
        "prompt_tokens_details": {
            "cached_tokens": cached,
            "audio_tokens": 0,
        },
        "completion_tokens_details": {
            "reasoning_tokens": reasoning,
            "audio_tokens": 0,
            "accepted_prediction_tokens": 0,
            "rejected_prediction_tokens": 0,
        }
    })
}

pub fn build_chat_completion_json(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    prompt_tokens: usize,
    completion_tokens: usize,
) -> Value {
    build_chat_completion_json_with_usage(
        id,
        created,
        model,
        content,
        prompt_tokens,
        completion_tokens,
        None,
    )
}

pub fn build_chat_completion_json_with_usage(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    prompt_tokens: usize,
    completion_tokens: usize,
    native_usage: Option<TurnUsage>,
) -> Value {
    let usage = build_chat_usage_json(prompt_tokens, completion_tokens, native_usage);
    serde_json::json!({
        "id": id,
        "object": "chat.completion",
        "created": created,
        "model": model,
        "service_tier": "default",
        "system_fingerprint": SYSTEM_FINGERPRINT,
        "choices": [
            {
                "index": 0,
                "message": {
                    "role": "assistant",
                    "content": content,
                    "refusal": null,
                },
                "logprobs": null,
                "finish_reason": "stop",
            }
        ],
        "usage": usage
    })
}

pub fn build_sse_chunks(id: &str, created: u64, model: &str, content: &str) -> Vec<String> {
    build_sse_chunks_with_usage(id, created, model, content, false, None)
}

pub fn build_sse_chunks_with_usage(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    include_usage: bool,
    usage: Option<Value>,
) -> Vec<String> {
    let mut payloads = Vec::new();
    let make_chunk = |delta: Value, finish_reason: Option<&str>| {
        let mut obj = serde_json::json!({
            "id": id,
            "object": "chat.completion.chunk",
            "created": created,
            "model": model,
            "service_tier": "default",
            "system_fingerprint": SYSTEM_FINGERPRINT,
            "choices": [{
                "index": 0,
                "delta": delta,
                "logprobs": null,
                "finish_reason": finish_reason,
            }]
        });
        if include_usage {
            if let Some(map) = obj.as_object_mut() {
                map.insert("usage".to_string(), Value::Null);
            }
        }
        obj.to_string()
    };

    payloads.push(make_chunk(
        serde_json::json!({ "role": "assistant", "content": "", "refusal": null }),
        None,
    ));

    if !content.is_empty() {
        payloads.push(make_chunk(serde_json::json!({ "content": content }), None));
    }

    payloads.push(make_chunk(serde_json::json!({}), Some("stop")));

    if include_usage {
        if let Some(usage_val) = usage {
            payloads.push(
                serde_json::json!({
                    "id": id,
                    "object": "chat.completion.chunk",
                    "created": created,
                    "model": model,
                    "service_tier": "default",
                    "system_fingerprint": SYSTEM_FINGERPRINT,
                    "choices": [],
                    "usage": usage_val,
                })
                .to_string(),
            );
        }
    }

    payloads.push("[DONE]".to_string());
    payloads
}

pub fn build_responses_usage_json(
    input_tokens: usize,
    output_tokens: usize,
    native_usage: Option<TurnUsage>,
) -> Value {
    let (input, output, total, cached, reasoning) = match native_usage {
        Some(u) => (
            u.input_tokens as usize,
            u.output_tokens as usize,
            u.total_tokens as usize,
            u.cached_input_tokens as usize,
            u.reasoning_output_tokens as usize,
        ),
        None => (
            input_tokens,
            output_tokens,
            input_tokens + output_tokens,
            0,
            0,
        ),
    };
    serde_json::json!({
        "input_tokens": input,
        "input_tokens_details": {
            "cached_tokens": cached,
        },
        "output_tokens": output,
        "output_tokens_details": {
            "reasoning_tokens": reasoning,
        },
        "total_tokens": total,
    })
}

fn build_responses_envelope(
    id: &str,
    created: u64,
    model: &str,
    status: &str,
    output: Value,
    output_text: Option<&str>,
    usage: Value,
    meta: &ResponsesMeta<'_>,
) -> Value {
    let mut obj = serde_json::json!({
        "id": id,
        "object": "response",
        "created_at": created,
        "status": status,
        "error": null,
        "incomplete_details": null,
        "instructions": meta.instructions,
        "max_output_tokens": null,
        "model": model,
        "output": output,
        "parallel_tool_calls": true,
        "previous_response_id": meta.previous_response_id,
        "reasoning": {
            "effort": meta.reasoning_effort,
            "summary": null,
        },
        "service_tier": "default",
        "temperature": 1.0,
        "text": {
            "format": {
                "type": "text",
            }
        },
        "tool_choice": "auto",
        "tools": [],
        "top_p": 1.0,
        "truncation": "disabled",
        "usage": usage,
        "metadata": {},
    });
    if let Some(txt) = output_text {
        if let Some(map) = obj.as_object_mut() {
            map.insert("output_text".to_string(), Value::String(txt.to_string()));
        }
    }
    obj
}

pub fn build_responses_json(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    input_tokens: usize,
    output_tokens: usize,
) -> Value {
    build_responses_json_with_usage(
        id,
        created,
        model,
        content,
        input_tokens,
        output_tokens,
        None,
    )
}

pub fn build_responses_json_with_usage(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    input_tokens: usize,
    output_tokens: usize,
    native_usage: Option<TurnUsage>,
) -> Value {
    build_responses_json_with_meta(
        id,
        created,
        model,
        content,
        input_tokens,
        output_tokens,
        native_usage,
        &ResponsesMeta::default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_responses_json_with_meta(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    input_tokens: usize,
    output_tokens: usize,
    native_usage: Option<TurnUsage>,
    meta: &ResponsesMeta<'_>,
) -> Value {
    let usage = build_responses_usage_json(input_tokens, output_tokens, native_usage);
    let item_id = format!("msg_{}", id.trim_start_matches("resp_"));
    let output = serde_json::json!([
        {
            "id": item_id,
            "type": "message",
            "status": "completed",
            "role": "assistant",
            "content": [
                {
                    "type": "output_text",
                    "text": content,
                    "annotations": [],
                }
            ]
        }
    ]);
    build_responses_envelope(
        id,
        created,
        model,
        "completed",
        output,
        Some(content),
        usage,
        meta,
    )
}

pub fn build_responses_sse_events(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    input_tokens: usize,
    output_tokens: usize,
) -> Vec<(Option<&'static str>, String)> {
    build_responses_sse_events_with_usage(
        id,
        created,
        model,
        content,
        input_tokens,
        output_tokens,
        None,
    )
}

pub fn build_responses_sse_events_with_usage(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    input_tokens: usize,
    output_tokens: usize,
    native_usage: Option<TurnUsage>,
) -> Vec<(Option<&'static str>, String)> {
    build_responses_sse_events_with_meta(
        id,
        created,
        model,
        content,
        input_tokens,
        output_tokens,
        native_usage,
        &ResponsesMeta::default(),
    )
}

#[allow(clippy::too_many_arguments)]
pub fn build_responses_sse_events_with_meta(
    id: &str,
    created: u64,
    model: &str,
    content: &str,
    input_tokens: usize,
    output_tokens: usize,
    native_usage: Option<TurnUsage>,
    meta: &ResponsesMeta<'_>,
) -> Vec<(Option<&'static str>, String)> {
    let mut events = Vec::new();
    let mut seq: u64 = 0;
    let mut next_seq = || {
        let s = seq;
        seq += 1;
        s
    };

    let item_id = format!("msg_{}", id.trim_start_matches("resp_"));
    let in_progress_resp = build_responses_envelope(
        id,
        created,
        model,
        "in_progress",
        serde_json::json!([]),
        None,
        Value::Null,
        meta,
    );

    events.push((
        Some("response.created"),
        serde_json::json!({
            "type": "response.created",
            "sequence_number": next_seq(),
            "response": in_progress_resp,
        })
        .to_string(),
    ));

    events.push((
        Some("response.in_progress"),
        serde_json::json!({
            "type": "response.in_progress",
            "sequence_number": next_seq(),
            "response": in_progress_resp,
        })
        .to_string(),
    ));

    events.push((
        Some("response.output_item.added"),
        serde_json::json!({
            "type": "response.output_item.added",
            "sequence_number": next_seq(),
            "output_index": 0,
            "item": {
                "id": item_id,
                "type": "message",
                "status": "in_progress",
                "role": "assistant",
                "content": [],
            }
        })
        .to_string(),
    ));

    events.push((
        Some("response.content_part.added"),
        serde_json::json!({
            "type": "response.content_part.added",
            "sequence_number": next_seq(),
            "item_id": item_id,
            "output_index": 0,
            "content_index": 0,
            "part": {
                "type": "output_text",
                "text": "",
                "annotations": [],
            }
        })
        .to_string(),
    ));

    if !content.is_empty() {
        events.push((
            Some("response.output_text.delta"),
            serde_json::json!({
                "type": "response.output_text.delta",
                "sequence_number": next_seq(),
                "item_id": item_id,
                "output_index": 0,
                "content_index": 0,
                "delta": content,
            })
            .to_string(),
        ));
    }

    events.push((
        Some("response.output_text.done"),
        serde_json::json!({
            "type": "response.output_text.done",
            "sequence_number": next_seq(),
            "item_id": item_id,
            "output_index": 0,
            "content_index": 0,
            "text": content,
        })
        .to_string(),
    ));

    events.push((
        Some("response.content_part.done"),
        serde_json::json!({
            "type": "response.content_part.done",
            "sequence_number": next_seq(),
            "item_id": item_id,
            "output_index": 0,
            "content_index": 0,
            "part": {
                "type": "output_text",
                "text": content,
                "annotations": [],
            }
        })
        .to_string(),
    ));

    events.push((
        Some("response.output_item.done"),
        serde_json::json!({
            "type": "response.output_item.done",
            "sequence_number": next_seq(),
            "output_index": 0,
            "item": {
                "id": item_id,
                "type": "message",
                "status": "completed",
                "role": "assistant",
                "content": [
                    {
                        "type": "output_text",
                        "text": content,
                        "annotations": [],
                    }
                ]
            }
        })
        .to_string(),
    ));

    events.push((
        Some("response.completed"),
        serde_json::json!({
            "type": "response.completed",
            "sequence_number": next_seq(),
            "response": build_responses_json_with_meta(
                id,
                created,
                model,
                content,
                input_tokens,
                output_tokens,
                native_usage,
                meta,
            ),
        })
        .to_string(),
    ));

    events
}

fn generate_id(prefix: &str) -> String {
    let mut bytes = [0u8; 8];
    rand::thread_rng().fill_bytes(&mut bytes);
    let hex: String = bytes.iter().map(|b| format!("{b:02x}")).collect();
    format!("{prefix}{hex}")
}

fn estimate_tokens(text: &str) -> usize {
    text.chars().count().div_ceil(4).max(1)
}

fn estimate_prompt_tokens(messages: &[ChatMessage]) -> usize {
    messages
        .iter()
        .map(|m| estimate_tokens(&m.content.as_plain_text()))
        .sum()
}

#[allow(dead_code)]
fn _unused_path_marker(_p: Path<String>) {}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builds_valid_openai_chat_completion_response() {
        let json = build_chat_completion_json("chatcmpl-1", 1000, "agy-1", "hello", 4, 2);
        assert_eq!(json["object"], "chat.completion");
        assert_eq!(json["model"], "agy-1");
        assert_eq!(json["service_tier"], "default");
        assert_eq!(json["system_fingerprint"], "fp_any_cli_proxy");
        assert_eq!(json["choices"][0]["message"]["role"], "assistant");
        assert_eq!(json["choices"][0]["message"]["content"], "hello");
        assert!(json["choices"][0]["message"]["refusal"].is_null());
        assert!(json["choices"][0]["logprobs"].is_null());
        assert_eq!(json["choices"][0]["finish_reason"], "stop");
        assert_eq!(json["usage"]["total_tokens"], 6);
        assert_eq!(json["usage"]["prompt_tokens_details"]["cached_tokens"], 0);
        assert_eq!(
            json["usage"]["completion_tokens_details"]["reasoning_tokens"],
            0
        );
    }

    #[test]
    fn builds_valid_sse_chunks_ending_with_done() {
        let chunks = build_sse_chunks("chatcmpl-2", 1000, "agy-1", "hi");
        assert_eq!(chunks.len(), 4);
        let first: Value = serde_json::from_str(&chunks[0]).unwrap();
        assert_eq!(first["object"], "chat.completion.chunk");
        assert_eq!(first["choices"][0]["delta"]["role"], "assistant");
        assert_eq!(first["choices"][0]["delta"]["content"], "");
        assert!(first["choices"][0]["delta"]["refusal"].is_null());
        assert!(first["choices"][0]["logprobs"].is_null());
        let second: Value = serde_json::from_str(&chunks[1]).unwrap();
        assert_eq!(second["choices"][0]["delta"]["content"], "hi");
        let third: Value = serde_json::from_str(&chunks[2]).unwrap();
        assert_eq!(third["choices"][0]["finish_reason"], "stop");
        assert_eq!(chunks[3], "[DONE]");

        let usage_json = build_chat_usage_json(10, 5, None);
        let chunks_u =
            build_sse_chunks_with_usage("chatcmpl-3", 1000, "agy-1", "hi", true, Some(usage_json));
        assert_eq!(chunks_u.len(), 5);
        let c0: Value = serde_json::from_str(&chunks_u[0]).unwrap();
        assert!(c0.get("usage").unwrap().is_null());
        let c3: Value = serde_json::from_str(&chunks_u[3]).unwrap();
        assert_eq!(c3["choices"].as_array().unwrap().len(), 0);
        assert_eq!(c3["usage"]["total_tokens"], 15);
        assert_eq!(chunks_u[4], "[DONE]");
    }

    #[test]
    fn parses_responses_string_and_array_inputs() {
        let msgs = responses_to_chat_messages(Some("be brief"), &Value::String("ping".into()));
        assert_eq!(msgs.len(), 2);
        assert_eq!(msgs[0].role, "system");
        assert_eq!(msgs[1].role, "user");
        assert_eq!(msgs[1].content.as_plain_text(), "ping");

        let array_input = serde_json::json!([
            {
                "type": "message",
                "role": "user",
                "content": [{ "type": "input_text", "text": "hello responses" }]
            }
        ]);
        let msgs2 = responses_to_chat_messages(None, &array_input);
        assert_eq!(msgs2.len(), 1);
        assert_eq!(msgs2[0].content.as_plain_text(), "hello responses");
    }

    #[test]
    fn builds_valid_responses_json_and_sse() {
        let meta = ResponsesMeta {
            instructions: Some("be concise"),
            previous_response_id: Some("resp_prev"),
            reasoning_effort: Some("low"),
        };
        let json = build_responses_json_with_meta(
            "resp_1",
            1000,
            "gemini-proxy-agent",
            "pong",
            2,
            1,
            None,
            &meta,
        );
        assert_eq!(json["object"], "response");
        assert_eq!(json["status"], "completed");
        assert!(json["error"].is_null());
        assert_eq!(json["instructions"], "be concise");
        assert_eq!(json["previous_response_id"], "resp_prev");
        assert_eq!(json["reasoning"]["effort"], "low");
        assert_eq!(json["output_text"], "pong");
        assert_eq!(json["output"][0]["id"], "msg_1");
        assert_eq!(json["output"][0]["content"][0]["text"], "pong");
        assert_eq!(json["usage"]["input_tokens_details"]["cached_tokens"], 0);
        assert_eq!(json["usage"]["output_tokens_details"]["reasoning_tokens"], 0);

        let events = build_responses_sse_events_with_meta(
            "resp_2",
            1000,
            "gemini-proxy-agent",
            "pong",
            2,
            1,
            None,
            &meta,
        );
        let names: Vec<_> = events.iter().map(|(n, _)| *n).collect();
        assert_eq!(
            names,
            vec![
                Some("response.created"),
                Some("response.in_progress"),
                Some("response.output_item.added"),
                Some("response.content_part.added"),
                Some("response.output_text.delta"),
                Some("response.output_text.done"),
                Some("response.content_part.done"),
                Some("response.output_item.done"),
                Some("response.completed"),
            ]
        );
        for (idx, (_, payload)) in events.iter().enumerate() {
            let parsed: Value = serde_json::from_str(payload).unwrap();
            assert_eq!(parsed["sequence_number"], idx as u64);
        }
        let added: Value = serde_json::from_str(&events[2].1).unwrap();
        assert_eq!(added["item"]["id"], "msg_2");
        let done: Value = serde_json::from_str(&events[8].1).unwrap();
        assert_eq!(done["response"]["output"][0]["id"], "msg_2");
        assert_eq!(done["response"]["reasoning"]["effort"], "low");
    }

    #[test]
    fn parses_reasoning_effort_from_chat_and_responses_requests() {
        let chat: ChatCompletionRequest = serde_json::from_str(
            r#"{"model":"gpt-5.6-sol","reasoning_effort":"MAX","messages":[{"role":"user","content":"hi"}]}"#,
        )
        .unwrap();
        assert_eq!(
            normalize_reasoning_effort(chat.reasoning_effort.as_deref(), chat.reasoning.as_ref())
                .as_deref(),
            Some("max")
        );

        let resp_req: ResponsesRequest = serde_json::from_str(
            r#"{"model":"gpt-5.6-sol","reasoning":{"effort":"xhigh"},"input":"hi"}"#,
        )
        .unwrap();
        assert_eq!(
            normalize_reasoning_effort(
                resp_req.reasoning_effort.as_deref(),
                resp_req.reasoning.as_ref()
            )
            .as_deref(),
            Some("xhigh")
        );
    }

    #[test]
    fn builds_chat_and_responses_with_real_native_usage_details() {
        let usage = TurnUsage {
            input_tokens: 2500,
            cached_input_tokens: 400,
            output_tokens: 25,
            reasoning_output_tokens: 13,
            total_tokens: 2525,
        };
        let chat = build_chat_completion_json_with_usage(
            "chatcmpl-u1",
            1000,
            "gpt-5.6-sol",
            "OK",
            0,
            0,
            Some(usage),
        );
        assert_eq!(chat["usage"]["prompt_tokens"], 2500);
        assert_eq!(chat["usage"]["completion_tokens"], 25);
        assert_eq!(chat["usage"]["total_tokens"], 2525);
        assert_eq!(chat["usage"]["prompt_tokens_details"]["cached_tokens"], 400);
        assert_eq!(
            chat["usage"]["completion_tokens_details"]["reasoning_tokens"],
            13
        );

        let resp = build_responses_json_with_usage(
            "resp_u1",
            1000,
            "gpt-5.6-sol",
            "OK",
            0,
            0,
            Some(usage),
        );
        assert_eq!(resp["usage"]["input_tokens"], 2500);
        assert_eq!(resp["usage"]["output_tokens"], 25);
        assert_eq!(resp["usage"]["total_tokens"], 2525);
        assert_eq!(resp["usage"]["input_tokens_details"]["cached_tokens"], 400);
        assert_eq!(
            resp["usage"]["output_tokens_details"]["reasoning_tokens"],
            13
        );
    }
}
