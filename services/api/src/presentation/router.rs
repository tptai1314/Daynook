use std::time::Instant;

use axum::extract::Request;
use axum::middleware::{self, Next};
use axum::response::Response;
use axum::routing::{get, patch, post, put};
use axum::Router;

use crate::config::ConfigError;
use crate::presentation::handlers::{auth, today};
use crate::presentation::middleware::auth::{build_cors_layer, csrf_guard, AppState};

/// Logs HTTP method, path, response status, and latency in milliseconds at `INFO` level.
/// Never logs cookies, authorization headers, or request bodies.
async fn http_access_log(req: Request, next: Next) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_string();
    let started = Instant::now();

    let response = next.run(req).await;
    let status = response.status().as_u16();
    let elapsed_ms = started.elapsed().as_millis();

    tracing::info!(
        method = %method,
        path = %path,
        status = status,
        elapsed_ms = elapsed_ms,
        "HTTP"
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
