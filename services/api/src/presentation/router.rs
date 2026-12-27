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
use crate::presentation::handlers::{
    analytics_sync_support, auth, focus, goals, habits, plans, preferences_audio, today,
};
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
        .route("/daily-notes/{date}", put(today::upsert_daily_note))
        // MOD-02: Goals & Life Areas
        .route(
            "/life-areas",
            get(goals::list_life_areas).post(goals::create_life_area),
        )
        .route("/goals", get(goals::list_goals).post(goals::create_goal))
        .route(
            "/goals/{goalId}",
            patch(goals::update_goal).delete(goals::delete_goal),
        )
        .route("/goals/{goalId}/steps", post(goals::add_goal_step))
        .route(
            "/goals/{goalId}/steps/{stepId}",
            patch(goals::update_goal_step).delete(goals::delete_goal_step),
        )
        .route(
            "/goals/{goalId}/steps/{stepId}/push-to-day",
            post(goals::push_step_to_day),
        )
        // MOD-03: Habit Tracker
        .route("/habits", get(habits::get_habits_month).post(habits::create_habit))
        .route(
            "/habits/{habitId}",
            patch(habits::update_habit).delete(habits::delete_habit),
        )
        .route("/habits/logs/bulk", put(habits::bulk_upsert_habit_logs))
        // MOD-04: Weekly & Yearly Planning
        .route("/plans/weekly", get(plans::get_weekly_plan))
        .route("/plans/weekly/note", put(plans::upsert_weekly_note))
        .route(
            "/plans/weekly/day-notes/{date}",
            put(plans::upsert_weekly_day_note),
        )
        .route(
            "/plans/yearly/{year}",
            get(plans::get_yearly_plan).put(plans::upsert_yearly_metadata),
        )
        .route(
            "/plans/yearly/{year}/months/{month}/items",
            post(plans::add_yearly_month_item),
        )
        .route(
            "/plans/yearly/items/{itemId}",
            patch(plans::update_yearly_month_item).delete(plans::delete_yearly_month_item),
        )
        // MOD-05: Deep Focus (Pomodoro & Daily Forest)
        .route("/focus/sessions", post(focus::record_focus_session))
        .route("/focus/stats", get(focus::get_focus_stats))
        // MOD-06: Analytics, Export, Multi-Device Sync & Support
        .route(
            "/analytics/overview",
            get(analytics_sync_support::get_analytics_overview),
        )
        .route("/export/excel", get(analytics_sync_support::export_excel))
        .route("/sync/push", post(analytics_sync_support::sync_push))
        .route("/sync/pull", get(analytics_sync_support::sync_pull))
        .route(
            "/support/tutorials",
            get(analytics_sync_support::list_support_tutorials),
        )
        .route(
            "/support/feedback",
            post(analytics_sync_support::submit_support_feedback),
        )
        // Preferences & Embedded Audio Player
        .route(
            "/preferences",
            get(preferences_audio::get_preferences).patch(preferences_audio::update_preferences),
        )
        .route("/audio/tracks", get(preferences_audio::get_audio_catalog))
        .route(
            "/audio/favorites",
            post(preferences_audio::add_favorite_audio),
        )
        .route(
            "/audio/favorites/{favoriteId}",
            axum::routing::delete(preferences_audio::delete_favorite_audio),
        );

    Ok(Router::new()
        .nest("/api/v1", api_v1)
        .layer(middleware::from_fn(csrf_guard))
        .layer(cors)
        .layer(middleware::from_fn(http_access_log))
        .with_state(state))
}
