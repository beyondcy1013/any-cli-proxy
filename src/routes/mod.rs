pub mod admin;
pub mod llm;
pub mod terminal_api;

use std::sync::Arc;

use axum::{
    Router,
    routing::{delete, get, post},
};
use tower_http::cors::{Any, CorsLayer};

use crate::{config::AppConfig, terminal::manager::TerminalManager};

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<AppConfig>,
    pub terminal_manager: Arc<TerminalManager>,
}

fn terminal_api_routes() -> Router<AppState> {
    Router::new()
        .route(
            "/api/terminals",
            get(terminal_api::list_terminals).post(terminal_api::create_terminal),
        )
        .route(
            "/api/terminals/messages",
            get(terminal_api::read_terminal_messages_by_query)
                .post(terminal_api::send_terminal_message_by_body),
        )
        .route(
            "/api/terminals/read",
            get(terminal_api::read_terminal_messages_by_query),
        )
        .route(
            "/api/terminals/send",
            post(terminal_api::send_terminal_message_by_body),
        )
        .route(
            "/api/terminals/{target}",
            get(terminal_api::get_terminal)
                .patch(terminal_api::rename_terminal)
                .delete(terminal_api::delete_terminal),
        )
        .route(
            "/api/terminals/{target}/messages",
            get(terminal_api::read_terminal_messages_by_target)
                .post(terminal_api::send_terminal_message_by_target),
        )
        .route(
            "/api/terminals/{target}/read",
            get(terminal_api::read_terminal_messages_by_target),
        )
        .route(
            "/api/terminals/{target}/output",
            get(terminal_api::read_terminal_messages_by_target),
        )
        .route(
            "/api/terminals/{target}/send",
            post(terminal_api::send_terminal_message_by_target),
        )
}

pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(admin::health))
        .route("/", get(admin::index_html))
        .route("/index.html", get(admin::index_html))
        .route("/style.css", get(admin::style_css))
        .route("/app.js", get(admin::app_js))
        .route("/vendor/xterm.js", get(admin::xterm_js))
        .route("/vendor/xterm.css", get(admin::xterm_css))
        .route("/vendor/xterm-addon-fit.js", get(admin::xterm_addon_fit_js))
        .route("/api/info", get(admin::get_info))
        .route("/api/models", get(admin::list_model_catalog).post(admin::upsert_model_catalog))
        .route("/api/models/{id}", delete(admin::delete_model_catalog))
        .route("/api/keys", get(admin::list_api_keys).post(admin::upsert_api_key))
        .route("/api/keys/{id}", delete(admin::delete_api_key))
        .route("/api/sessions", get(admin::list_sessions).post(admin::create_session))
        .route("/api/sessions/{id}", delete(admin::delete_session))
        .route("/api/sessions/{id}/input", post(admin::send_session_input))
        .route("/api/sessions/{id}/snapshot", get(admin::get_session_snapshot))
        .route("/ws/terminal/{id}", get(admin::ws_terminal))
        .route("/v1/models", get(llm::list_models))
        .route("/models", get(llm::list_models))
        .route("/v1/models/{id}", get(llm::retrieve_model))
        .route("/models/{id}", get(llm::retrieve_model))
        .route("/v1/chat/completions", post(llm::chat_completions))
        .route("/chat/completions", post(llm::chat_completions))
        .route("/v1/responses", post(llm::responses))
        .route("/responses", post(llm::responses))
        .merge(terminal_api_routes())
        .layer(cors)
        .with_state(state)
}

pub fn build_terminal_api_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(Any)
        .allow_methods(Any)
        .allow_headers(Any);

    Router::new()
        .route("/health", get(admin::health))
        .route("/api/info", get(admin::get_info))
        .merge(terminal_api_routes())
        .layer(cors)
        .with_state(state)
}
