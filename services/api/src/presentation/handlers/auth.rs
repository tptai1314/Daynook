use axum::extract::State;
use axum::http::StatusCode;
use axum::Json;
use axum_extra::extract::CookieJar;

use crate::presentation::dto::auth_dto::{
    ChangePasswordRequest, ForgotPasswordRequest, HealthResponse, LoginRequest, RegisterRequest,
    ResetPasswordRequest, UserProfileResponse,
};
use crate::presentation::error::ApiError;
use crate::presentation::middleware::auth::{
    attach_auth_cookies, clear_auth_cookies, AppState, AuthenticatedUser, REFRESH_COOKIE_NAME,
};

pub async fn health() -> Json<HealthResponse> {
    Json(HealthResponse { status: "ok" })
}

pub async fn register(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<RegisterRequest>,
) -> Result<(StatusCode, CookieJar, Json<UserProfileResponse>), ApiError> {
    let session = state
        .auth_service
        .register(
            &payload.email,
            &payload.password,
            payload.display_name.as_deref(),
            payload.timezone.as_deref(),
        )
        .await?;

    let updated_jar = attach_auth_cookies(jar, &session.tokens, &state.config);
    Ok((
        StatusCode::CREATED,
        updated_jar,
        Json(UserProfileResponse::from(session.profile)),
    ))
}

pub async fn login(
    State(state): State<AppState>,
    jar: CookieJar,
    Json(payload): Json<LoginRequest>,
) -> Result<(StatusCode, CookieJar, Json<UserProfileResponse>), ApiError> {
    let session = state
        .auth_service
        .login(&payload.email, &payload.password)
        .await?;

    let updated_jar = attach_auth_cookies(jar, &session.tokens, &state.config);
    Ok((
        StatusCode::OK,
        updated_jar,
        Json(UserProfileResponse::from(session.profile)),
    ))
}

pub async fn refresh(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(StatusCode, CookieJar), ApiError> {
    let raw_refresh = jar
        .get(REFRESH_COOKIE_NAME)
        .map(|c| c.value().to_string())
        .unwrap_or_default();

    let new_tokens = state.auth_service.refresh(&raw_refresh).await?;
    let updated_jar = attach_auth_cookies(jar, &new_tokens, &state.config);
    Ok((StatusCode::NO_CONTENT, updated_jar))
}

pub async fn logout(
    State(state): State<AppState>,
    jar: CookieJar,
) -> Result<(StatusCode, CookieJar), ApiError> {
    let raw_refresh = jar.get(REFRESH_COOKIE_NAME).map(|c| c.value().to_string());
    state.auth_service.logout(raw_refresh.as_deref()).await?;

    let cleared_jar = clear_auth_cookies(jar, &state.config);
    Ok((StatusCode::NO_CONTENT, cleared_jar))
}

pub async fn me(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
) -> Result<Json<UserProfileResponse>, ApiError> {
    let profile = state.auth_service.get_profile(auth_user.user_id).await?;
    Ok(Json(UserProfileResponse::from(profile)))
}

pub async fn change_password(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    jar: CookieJar,
    Json(payload): Json<ChangePasswordRequest>,
) -> Result<(StatusCode, CookieJar), ApiError> {
    let fresh_tokens = state
        .auth_service
        .change_password(
            auth_user.user_id,
            &payload.current_password,
            &payload.new_password,
        )
        .await?;

    let updated_jar = attach_auth_cookies(jar, &fresh_tokens, &state.config);
    Ok((StatusCode::NO_CONTENT, updated_jar))
}

pub async fn forgot_password(
    State(state): State<AppState>,
    Json(payload): Json<ForgotPasswordRequest>,
) -> Result<StatusCode, ApiError> {
    state.auth_service.forgot_password(&payload.email).await?;
    Ok(StatusCode::ACCEPTED)
}

pub async fn reset_password(
    State(state): State<AppState>,
    Json(payload): Json<ResetPasswordRequest>,
) -> Result<StatusCode, ApiError> {
    state
        .auth_service
        .reset_password(&payload.token, &payload.new_password)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
