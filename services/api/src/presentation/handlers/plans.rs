use std::str::FromStr;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use chrono_tz::Tz;
use uuid::Uuid;

use crate::domain::auth::DEFAULT_TIMEZONE;
use crate::domain::planning::YearlyItemPriority;
use crate::presentation::dto::plan_dto::{
    CreateYearlyMonthItemRequestDto, UpdateYearlyMonthItemRequestDto,
    UpsertWeeklyDayNoteRequestDto, UpsertWeeklyNoteRequestDto, UpsertYearlyMetadataRequestDto,
    WeeklyDayNoteResponseDto, WeeklyNoteResponseDto, WeeklyPlanQuery, WeeklyPlanResponseDto,
    YearlyMetadataResponseDto, YearlyMonthItemResponseDto, YearlyPlanResponseDto,
};
use crate::presentation::error::ApiError;
use crate::presentation::middleware::auth::{AppState, AuthenticatedUser};
use crate::service::plan_service::{
    CreateMonthItemCommand, UpdateMonthItemCommand, UpsertMonthSubtaskInput,
};

async fn user_local_today(state: &AppState, user_id: Uuid) -> Result<NaiveDate, ApiError> {
    let profile = state.auth_service.get_profile(user_id).await?;
    let tz = Tz::from_str(&profile.timezone)
        .or_else(|_| Tz::from_str(DEFAULT_TIMEZONE))
        .unwrap_or(chrono_tz::UTC);
    Ok(state.clock.now_utc().with_timezone(&tz).date_naive())
}

pub async fn get_weekly_plan(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Query(query): Query<WeeklyPlanQuery>,
) -> Result<Json<WeeklyPlanResponseDto>, ApiError> {
    let today = user_local_today(&state, auth_user.user_id).await?;
    let plan = state
        .plan_service
        .get_weekly_plan(auth_user.user_id, query.week_start, today)
        .await?;
    Ok(Json(WeeklyPlanResponseDto::from(plan)))
}

pub async fn upsert_weekly_note(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Json(payload): Json<UpsertWeeklyNoteRequestDto>,
) -> Result<Json<WeeklyNoteResponseDto>, ApiError> {
    let saved = state
        .plan_service
        .upsert_weekly_note(
            auth_user.user_id,
            payload.week_start_date,
            &payload.weekly_note,
        )
        .await?;
    Ok(Json(WeeklyNoteResponseDto {
        week_start_date: saved.week_start_date,
        weekly_note: saved.weekly_note,
    }))
}

pub async fn upsert_weekly_day_note(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(date): Path<NaiveDate>,
    Json(payload): Json<UpsertWeeklyDayNoteRequestDto>,
) -> Result<Json<WeeklyDayNoteResponseDto>, ApiError> {
    let saved = state
        .plan_service
        .upsert_weekly_day_note(auth_user.user_id, date, &payload.content)
        .await?;
    Ok(Json(WeeklyDayNoteResponseDto {
        note_date: saved.note_date,
        content: saved.content,
    }))
}

pub async fn get_yearly_plan(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(year): Path<i16>,
) -> Result<Json<YearlyPlanResponseDto>, ApiError> {
    let today = user_local_today(&state, auth_user.user_id).await?;
    let plan = state
        .plan_service
        .get_yearly_plan(auth_user.user_id, year, today)
        .await?;
    Ok(Json(YearlyPlanResponseDto::from(plan)))
}

pub async fn upsert_yearly_metadata(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(year): Path<i16>,
    Json(payload): Json<UpsertYearlyMetadataRequestDto>,
) -> Result<Json<YearlyMetadataResponseDto>, ApiError> {
    let saved = state
        .plan_service
        .upsert_yearly_metadata(
            auth_user.user_id,
            year,
            payload.keyword_of_year,
            payload.vision,
        )
        .await?;
    Ok(Json(YearlyMetadataResponseDto {
        year: saved.year,
        keyword_of_year: saved.keyword_of_year,
        vision: saved.vision,
    }))
}

pub async fn add_yearly_month_item(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path((year, month)): Path<(i16, i16)>,
    Json(payload): Json<CreateYearlyMonthItemRequestDto>,
) -> Result<(StatusCode, Json<YearlyMonthItemResponseDto>), ApiError> {
    let created = state
        .plan_service
        .add_yearly_month_item(
            auth_user.user_id,
            year,
            month,
            CreateMonthItemCommand {
                title: payload.title,
                priority: payload.priority.unwrap_or(YearlyItemPriority::Normal),
            },
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(YearlyMonthItemResponseDto::from(created)),
    ))
}

pub async fn update_yearly_month_item(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(item_id): Path<Uuid>,
    Json(payload): Json<UpdateYearlyMonthItemRequestDto>,
) -> Result<Json<YearlyMonthItemResponseDto>, ApiError> {
    let subtasks = payload.subtasks.map(|list| {
        list.into_iter()
            .map(|s| UpsertMonthSubtaskInput {
                id: s.id,
                title: s.title,
                is_completed: s.is_completed,
            })
            .collect()
    });

    let updated = state
        .plan_service
        .update_yearly_month_item(
            auth_user.user_id,
            item_id,
            UpdateMonthItemCommand {
                title: payload.title,
                priority: payload.priority,
                is_completed: payload.is_completed,
                subtasks,
            },
        )
        .await?;
    Ok(Json(YearlyMonthItemResponseDto::from(updated)))
}

pub async fn delete_yearly_month_item(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(item_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .plan_service
        .delete_yearly_month_item(auth_user.user_id, item_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
