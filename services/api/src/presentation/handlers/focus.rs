use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::Json;

use crate::domain::focus::FocusStatsRange;
use crate::presentation::dto::focus_dto::{
    CreateFocusSessionRequest, FocusSessionResultDto, FocusStatsQuery, FocusStatsResponse,
};
use crate::presentation::error::ApiError;
use crate::presentation::middleware::auth::{AppState, AuthenticatedUser};
use crate::service::focus_service::RecordFocusSessionInput;

/// `POST /api/v1/focus/sessions`
pub async fn record_focus_session(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(body): Json<CreateFocusSessionRequest>,
) -> Result<(StatusCode, Json<FocusSessionResultDto>), ApiError> {
    let result = state
        .focus_service
        .record_session(
            user.user_id,
            RecordFocusSessionInput {
                id: body.id,
                task_id: body.task_id,
                goal_id: body.goal_id,
                focus_date: body.focus_date,
                started_at: body.started_at,
                ended_at: body.ended_at,
                planned_seconds: body.planned_seconds,
                actual_seconds: body.actual_seconds,
                status: body.status,
                mark_linked_completed: body.mark_linked_completed,
            },
        )
        .await?;

    Ok((StatusCode::CREATED, Json(result.into())))
}

/// `GET /api/v1/focus/stats?range=7d|30d|12m&today=YYYY-MM-DD&tz=...`
pub async fn get_focus_stats(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Query(query): Query<FocusStatsQuery>,
) -> Result<Json<FocusStatsResponse>, ApiError> {
    let range = FocusStatsRange::parse(&query.range)?;
    let stats = state
        .focus_service
        .get_stats(user.user_id, range, query.today, query.tz.as_deref())
        .await?;

    Ok(Json(stats.into()))
}
