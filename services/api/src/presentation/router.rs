use axum::middleware;
use axum::routing::{get, post};
use axum::Router;
use tower_http::trace::TraceLayer;

use crate::config::ConfigError;
use crate::presentation::handlers::auth;
use crate::presentation::middleware::auth::{build_cors_layer, csrf_guard, AppState};

/// Build the root HTTP router mounted under `/api/v1` with CSRF guard and strict CORS.
pub fn build_router(state: AppState) -> Result<Router, ConfigError> {
    let cors = build_cors_layer(&state.config)?;

    let api_v1 = Router::new()
        .route("/health", get(auth::health))
        .route("/auth/register", post(auth::register))
        .route("/auth/login", post(auth::login))
        .route("/auth/refresh", post(auth::refresh))
        .route("/auth/logout", post(auth::logout))
        .route("/auth/me", get(auth::me))
        .route("/auth/change-password", post(auth::change_password))
        .route("/auth/forgot-password", post(auth::forgot_password))
        .route("/auth/reset-password", post(auth::reset_password));

    Ok(Router::new()
        .nest("/api/v1", api_v1)
        .layer(middleware::from_fn(csrf_guard))
        .layer(cors)
        .layer(TraceLayer::new_for_http())
        .with_state(state))
}
