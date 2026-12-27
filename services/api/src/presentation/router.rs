use std::time::Instant;

use axum::extract::Request;
use axum::http::{HeaderName, HeaderValue};
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, patch, post, put};
use axum::Router;
use tracing::Instrument;
use uuid::Uuid;

use crate::config::ConfigError;
use crate::presentation::handlers::{auth, today};
use crate::presentation::middleware::auth::{
    build_cors_layer, csrf_guard, AppState, API_VERSION_HEADER_NAME, API_VERSION_VALUE,
    REQUEST_ID_HEADER_NAME,
};

fn extract_or_generate_request_id(req: &Request) -> String {
    req.headers()
        .get(REQUEST_ID_HEADER_NAME)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|val| {
            !val.is_empty()
                && val.len() <= 64
                && val
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
        .map(ToOwned::to_owned)
        .unwrap_or_else(|| Uuid::new_v4().to_string())
}

/// Attaches a unique `request_id` structured tracing span to every request, logs HTTP
/// method/path/status/latency at `INFO` level (never logging cookies, tokens, or bodies),
/// and stamps `X-Request-Id` + `X-API-Version` headers onto every response.
async fn http_access_log(req: Request, next: Next) -> Response {
    let request_id = extract_or_generate_request_id(&req);
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let started = Instant::now();

    let span = tracing::info_span!(
        "http_request",
        request_id = %request_id,
        method = %method,
        path = %path,
    );

    let mut response = async move {
        let res = next.run(req).await;
        let status = res.status().as_u16();
        let elapsed_ms = started.elapsed().as_millis();
        tracing::info!(status = status, elapsed_ms = elapsed_ms, "HTTP");
        res
    }
    .instrument(span)
    .await;

    if let Ok(req_id_val) = HeaderValue::from_str(&request_id) {
        response.headers_mut().insert(
            HeaderName::from_static(REQUEST_ID_HEADER_NAME),
            req_id_val,
        );
    }
    response.headers_mut().insert(
        HeaderName::from_static(API_VERSION_HEADER_NAME),
        HeaderValue::from_static(API_VERSION_VALUE),
    );

    response
}

/// Build the root HTTP router mounted under `/api/v1` with CSRF guard and strict CORS.
pub fn build_router(state: AppState) -> Result<Router, ConfigError> {
    let cors = build_cors_layer(&state.config)?;

    let api_v1 = Router::new()
        .route("/health", get(auth::health))
        // Auth
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/auth/change-password", post(auth::change_password))
        .route("/auth/forgot-password", post(auth::forgot_password))
        .route("/auth/reset-password", post(auth::reset_password))
        // MOD-01: Today, Tasks, Subtasks, Recurrence & Daily Notes
        .route("/today", get(today::get_today))
        .route("/tasks", post(today::create_task))
        .route("/tasks/reorder", post(today::reorder_tasks))
        .route("/tasks/rollover-backlog", post(today::rollover_backlog))
        .route(
            "/tasks/{taskId}",
            patch(today::update_task).delete(today::delete_task),
        )
        .route("/tasks/{taskId}/restore", post(today::restore_task))
        .route("/tasks/{taskId}/duplicate", post(today::duplicate_task))
        .route("/tasks/{taskId}/subtasks", post(today::add_subtask))
        .route(
            "/tasks/{taskId}/subtasks/{subtaskId}",
            patch(today::update_subtask).delete(today::delete_subtask),
        )
        .route("/recurrence-rules", get(today::list_recurrence_rules))
        .route(
            "/recurrence-rules/{ruleId}",
            patch(today::update_recurrence_rule).delete(today::delete_recurrence_rule),
        )
        .route("/daily-notes/{date}", put(today::upsert_daily_note));

    Ok(Router::new()
        .nest("/api/v1", api_v1)
        .layer(middleware::from_fn(csrf_guard))
        .layer(cors)
        .layer(middleware::from_fn(http_access_log))
        .with_state(state))
}
