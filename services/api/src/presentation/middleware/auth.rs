use std::sync::Arc;

use axum::extract::{FromRequestParts, Request};
use axum::http::header::{ACCEPT, CONTENT_TYPE, RETRY_AFTER};
use axum::http::request::Parts;
use axum::http::{HeaderName, HeaderValue, Method};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use axum_extra::extract::cookie::{Cookie, SameSite};
use axum_extra::extract::CookieJar;
use cookie::time::Duration as CookieDuration;
use tower_http::cors::CorsLayer;
use uuid::Uuid;

use crate::config::{AppConfig, ConfigError};
use crate::domain::clock::Clock;
use crate::domain::error::DomainError;
use crate::presentation::error::ApiError;
use crate::service::analytics_service::AnalyticsService;
use crate::service::audio_service::AudioService;
use crate::service::auth_service::{AuthService, AuthTokens};
use crate::service::export_service::ExportService;
use crate::service::focus_service::FocusService;
use crate::service::goal_service::GoalService;
use crate::service::habit_service::HabitService;
use crate::service::plan_service::PlanService;
use crate::service::preferences_service::PreferencesService;
use crate::service::support_service::SupportService;
use crate::service::sync_service::SyncService;
use crate::service::task_service::TaskService;

pub const ACCESS_COOKIE_NAME: &str = "daynook_access";
pub const REFRESH_COOKIE_NAME: &str = "daynook_refresh";
pub const CSRF_HEADER_NAME: &str = "x-requested-with";
pub const CSRF_HEADER_VALUE: &str = "Daynook";
pub const REQUEST_ID_HEADER_NAME: &str = "x-request-id";
pub const API_VERSION_HEADER_NAME: &str = "x-api-version";
pub const API_VERSION_VALUE: &str = "1.0";

/// Shared Axum router application state.
#[derive(Clone)]
pub struct AppState {
    pub auth_service: Arc<AuthService>,
    pub task_service: Arc<TaskService>,
    pub goal_service: Arc<GoalService>,
    pub habit_service: Arc<HabitService>,
    pub plan_service: Arc<PlanService>,
    pub focus_service: Arc<FocusService>,
    pub analytics_service: Arc<AnalyticsService>,
    pub sync_service: Arc<SyncService>,
    pub export_service: Arc<ExportService>,
    pub support_service: Arc<SupportService>,
    pub preferences_service: Arc<PreferencesService>,
    pub audio_service: Arc<AudioService>,
    pub clock: Arc<dyn Clock>,
    pub config: Arc<AppConfig>,
}

/// Authenticated user extracted strictly from the `daynook_access` `HttpOnly` JWT cookie.
#[derive(Debug, Clone)]
pub struct AuthenticatedUser {
    pub user_id: Uuid,
    pub email: String,
}

impl FromRequestParts<AppState> for AuthenticatedUser {
    type Rejection = ApiError;

    async fn from_request_parts(
        parts: &mut Parts,
        state: &AppState,
    ) -> Result<Self, Self::Rejection> {
        let jar = CookieJar::from_headers(&parts.headers);
        let access_cookie = jar.get(ACCESS_COOKIE_NAME).ok_or_else(|| {
            ApiError::from(DomainError::Unauthorized(
                "Vui lòng đăng nhập để tiếp tục.".to_string(),
            ))
        })?;

        let claims = state
            .auth_service
            .verify_access_token(access_cookie.value())
            .map_err(ApiError::from)?;

        Ok(Self {
            user_id: claims.sub,
            email: claims.email,
        })
    }
}

/// CSRF guard enforcing `X-Requested-With: Daynook` on all state-changing requests.
pub async fn csrf_guard(req: Request, next: Next) -> Response {
    let is_mutating = matches!(
        *req.method(),
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    );

    if is_mutating {
        let valid_header = req
            .headers()
            .get(CSRF_HEADER_NAME)
            .and_then(|v| v.to_str().ok())
            .is_some_and(|v| v == CSRF_HEADER_VALUE);

        if !valid_header {
            return ApiError::csrf_missing().into_response();
        }
    }

    next.run(req).await
}

/// Attach `HttpOnly`, `SameSite=Lax` access & refresh cookies to response.
pub fn attach_auth_cookies(
    jar: CookieJar,
    tokens: &AuthTokens,
    config: &AppConfig,
) -> CookieJar {
    let access_cookie = Cookie::build((ACCESS_COOKIE_NAME, tokens.access_token.clone()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(config.cookie_secure)
        .max_age(CookieDuration::minutes(config.access_token_ttl_minutes))
        .build();

    let refresh_cookie = Cookie::build((REFRESH_COOKIE_NAME, tokens.refresh_token.clone()))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(config.cookie_secure)
        .max_age(CookieDuration::days(config.refresh_token_ttl_days))
        .build();

    jar.add(access_cookie).add(refresh_cookie)
}

/// Expire both `HttpOnly` auth cookies on logout.
pub fn clear_auth_cookies(jar: CookieJar, config: &AppConfig) -> CookieJar {
    let access_cookie = Cookie::build((ACCESS_COOKIE_NAME, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(config.cookie_secure)
        .max_age(CookieDuration::seconds(0))
        .build();

    let refresh_cookie = Cookie::build((REFRESH_COOKIE_NAME, ""))
        .path("/")
        .http_only(true)
        .same_site(SameSite::Lax)
        .secure(config.cookie_secure)
        .max_age(CookieDuration::seconds(0))
        .build();

    jar.add(access_cookie).add(refresh_cookie)
}

/// Build strict credentialed CORS layer restricted to the configured `CORS_ORIGIN` allowlist.
pub fn build_cors_layer(config: &AppConfig) -> Result<CorsLayer, ConfigError> {
    let mut allowed_origins = Vec::new();
    for origin in config.cors_origin.split(',') {
        let trimmed = origin.trim();
        if trimmed.is_empty() {
            continue;
        }
        let header_val = HeaderValue::from_str(trimmed).map_err(|_| ConfigError::InvalidEnv {
            name: "CORS_ORIGIN",
            reason: format!("origin không hợp lệ: {trimmed}"),
        })?;
        allowed_origins.push(header_val);
    }

    if allowed_origins.is_empty() {
        return Err(ConfigError::MissingEnv("CORS_ORIGIN"));
    }

    let x_requested_with = HeaderName::from_static(CSRF_HEADER_NAME);
    let x_request_id = HeaderName::from_static(REQUEST_ID_HEADER_NAME);
    let x_api_version = HeaderName::from_static(API_VERSION_HEADER_NAME);
    let x_total_count = HeaderName::from_static("x-total-count");
    let x_page_limit = HeaderName::from_static("x-page-limit");
    let x_page_offset = HeaderName::from_static("x-page-offset");

    Ok(CorsLayer::new()
        .allow_origin(allowed_origins)
        .allow_credentials(true)
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            ACCEPT,
            CONTENT_TYPE,
            x_requested_with,
            x_request_id.clone(),
        ])
        .expose_headers([
            x_request_id,
            x_api_version,
            RETRY_AFTER,
            x_total_count,
            x_page_limit,
            x_page_offset,
        ]))
}
