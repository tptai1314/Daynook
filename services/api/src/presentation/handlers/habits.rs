use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use uuid::Uuid;

use crate::presentation::dto::habit_dto::{
    BulkHabitLogsRequest, BulkHabitLogsResponse, CreateHabitRequest, HabitDto, HabitMonthQuery,
    HabitMonthResponse, UpdateHabitRequest,
};
use crate::presentation::error::ApiError;
use crate::presentation::middleware::auth::{AppState, AuthenticatedUser};
use crate::service::habit_service::{BulkHabitLogInput, CreateHabitInput, UpdateHabitInput};

/// `GET /api/v1/habits?month=YYYY-MM`
pub async fn get_habits_month(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Query(query): Query<HabitMonthQuery>,
) -> Result<Json<HabitMonthResponse>, ApiError> {
    let view = state
        .habit_service
        .get_month_view(user.user_id, &query.month)
        .await?;
    Ok(Json(view.into()))
}

/// `POST /api/v1/habits`
pub async fn create_habit(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(body): Json<CreateHabitRequest>,
) -> Result<(StatusCode, Json<HabitDto>), ApiError> {
    let habit = state
        .habit_service
        .create_habit(
            user.user_id,
            CreateHabitInput {
                name: body.name,
                habit_type: body.habit_type,
                schedule_type: body.schedule_type,
                schedule_weekdays: body.schedule_weekdays,
                schedule_interval_days: body.schedule_interval_days,
                start_date: body.start_date,
                unit: body.unit,
                target_mode: body.target_mode,
                target_value: body.target_value,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(habit.into())))
}

/// `PATCH /api/v1/habits/{habitId}`
pub async fn update_habit(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(habit_id): Path<Uuid>,
    Json(body): Json<UpdateHabitRequest>,
) -> Result<Json<HabitDto>, ApiError> {
    let habit = state
        .habit_service
        .update_habit(
            user.user_id,
            habit_id,
            UpdateHabitInput {
                name: body.name,
                schedule_type: body.schedule_type,
                schedule_weekdays: body.schedule_weekdays,
                schedule_interval_days: body.schedule_interval_days,
                start_date: body.start_date,
                unit: body.unit,
                target_mode: body.target_mode,
                target_value: body.target_value,
                sort_order: body.sort_order,
                is_archived: body.is_archived,
            },
        )
        .await?;
    Ok(Json(habit.into()))
}

/// `DELETE /api/v1/habits/{habitId}`
pub async fn delete_habit(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Path(habit_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .habit_service
        .delete_habit(user.user_id, habit_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

/// `PUT /api/v1/habits/logs/bulk`
pub async fn bulk_upsert_habit_logs(
    State(state): State<AppState>,
    user: AuthenticatedUser,
    Json(body): Json<BulkHabitLogsRequest>,
) -> Result<Json<BulkHabitLogsResponse>, ApiError> {
    let entries = body
        .entries
        .into_iter()
        .map(|e| BulkHabitLogInput {
            habit_id: e.habit_id,
            log_date: e.log_date,
            is_checked: e.is_checked,
            numeric_value: e.numeric_value,
        })
        .collect();

    let saved = state
        .habit_service
        .bulk_upsert_logs(user.user_id, entries)
        .await?;

    Ok(Json(BulkHabitLogsResponse {
        updated_count: saved.len(),
    }))
}
