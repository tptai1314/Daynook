use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::Json;
use uuid::Uuid;

use crate::presentation::dto::preferences_audio_dto::{
    AudioCatalogResponse, CreateFavoriteAudioRequest, FavoriteAudioDto, UpdatePreferencesRequest,
    UserPreferencesDto,
};
use crate::presentation::error::ApiError;
use crate::presentation::middleware::auth::{AppState, AuthenticatedUser};
use crate::service::audio_service::AddFavoriteAudioInput;
use crate::service::preferences_service::UpdatePreferencesInput;

/// `GET /api/v1/preferences`
pub async fn get_preferences(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<Json<UserPreferencesDto>, ApiError> {
    let prefs = state.preferences_service.get_preferences(user.user_id).await?;
    Ok(Json(prefs.into()))
}

/// `PATCH /api/v1/preferences`
pub async fn update_preferences(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(body): Json<UpdatePreferencesRequest>,
) -> Result<Json<UserPreferencesDto>, ApiError> {
    let prefs = state
        .preferences_service
        .update_preferences(
            user.user_id,
            UpdatePreferencesInput {
                aesthetic_mode: body.aesthetic_mode,
                color_palette: body.color_palette,
                theme_mode: body.theme_mode,
                block_orders: body.block_orders,
                pomodoro_alarm_volume: body.pomodoro_alarm_volume,
                goal_group_by_area: body.goal_group_by_area,
            },
        )
        .await?;
    Ok(Json(prefs.into()))
}

/// `GET /api/v1/audio/tracks`
pub async fn get_audio_catalog(
    State(state): State<AppState>,
    user: AuthenticatedUser,
) -> Result<Json<AudioCatalogResponse>, ApiError> {
    let catalog = state.audio_service.get_catalog(user.user_id).await?;
    Ok(Json(catalog.into()))
}

/// `POST /api/v1/audio/favorites`
pub async fn add_favorite_audio(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(body): Json<CreateFavoriteAudioRequest>,
) -> Result<(StatusCode, Json<FavoriteAudioDto>), ApiError> {
    let fav = state
        .audio_service
        .add_favorite(
            user.user_id,
            AddFavoriteAudioInput {
                source_type: body.source_type,
                audio_track_id: body.audio_track_id,
                youtube_url: body.youtube_url,
                custom_title: body.custom_title,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(fav.into())))
}

/// `DELETE /api/v1/audio/favorites/{favoriteId}`
pub async fn delete_favorite_audio(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(favorite_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .audio_service
        .remove_favorite(user.user_id, favorite_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
