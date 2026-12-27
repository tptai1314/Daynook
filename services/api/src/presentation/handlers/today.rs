use std::str::FromStr;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderName, HeaderValue, StatusCode};
use axum::Json;
use chrono::NaiveDate;
use chrono_tz::Tz;
use uuid::Uuid;

use crate::domain::auth::DEFAULT_TIMEZONE;
use crate::domain::task::{select_up_next_task, TaskPriority};
use crate::presentation::dto::task_dto::{
    parse_optional_time, CreateSubtaskRequestDto, CreateTaskRequestDto, DailyNoteResponseDto,
    MovedBacklogTaskDto, PaginationQuery, RecurrenceRuleResponseDto, ReorderTasksRequestDto,
    RolloverBacklogRequestDto, RolloverBacklogResponseDto, SubtaskResponseDto, TaskResponseDto,
    TodayQuery, TodayViewResponseDto, UpdateRecurrenceRuleRequestDto, UpdateSubtaskRequestDto,
    UpdateTaskRequestDto, UpsertDailyNoteRequestDto,
};
use crate::presentation::error::ApiError;
use crate::presentation::middleware::auth::{AppState, AuthenticatedUser};
use crate::service::task_service::{
    CreateTaskCommand, RecurrenceRuleCommand, UpdateRecurrenceRuleCommand, UpdateSubtaskCommand,
    UpdateTaskCommand,
};

pub async fn get_today(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Query(query): Query<TodayQuery>,
) -> Result<Json<TodayViewResponseDto>, ApiError> {
    // Fetch user timezone profile and Today view concurrently in one round-trip.
    let (profile, mut view) = tokio::try_join!(
        state.auth_service.get_profile(auth_user.user_id),
        state
            .task_service
            .get_today_view(auth_user.user_id, query.date, None),
    )?;

    let tz = Tz::from_str(&profile.timezone)
        .or_else(|_| Tz::from_str(DEFAULT_TIMEZONE))
        .unwrap_or(chrono_tz::UTC);
    let now_local = state.clock.now_utc().with_timezone(&tz);
    if now_local.date_naive() == query.date {
        view.up_next_task = select_up_next_task(&view.tasks, Some(now_local.time()));
    }

    Ok(Json(TodayViewResponseDto::from(view)))
}

pub async fn create_task(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Json(payload): Json<CreateTaskRequestDto>,
) -> Result<(StatusCode, Json<TaskResponseDto>), ApiError> {
    let due_time = parse_optional_time(payload.due_time.as_deref(), "due_time")?;
    let recurrence = payload.recurrence.map(|r| RecurrenceRuleCommand {
        rule_type: r.rule_type,
        weekdays: r.weekdays,
        day_of_month: r.day_of_month,
        nth_week: r.nth_week,
        nth_weekday: r.nth_weekday,
        interval_days: r.interval_days,
        start_date: r.start_date,
        end_date: r.end_date,
    });

    let created = state
        .task_service
        .create_task(
            auth_user.user_id,
            CreateTaskCommand {
                id: payload.id,
                title: payload.title,
                scheduled_date: payload.scheduled_date,
                due_time,
                priority: payload.priority.unwrap_or(TaskPriority::Normal),
                reminder_minutes: payload.reminder_minutes,
                recurrence,
                subtasks: payload.subtasks.unwrap_or_default(),
            },
        )
        .await?;

    Ok((StatusCode::CREATED, Json(TaskResponseDto::from(created))))
}

pub async fn update_task(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(task_id): Path<Uuid>,
    Json(payload): Json<UpdateTaskRequestDto>,
) -> Result<Json<TaskResponseDto>, ApiError> {
    let parsed_due_time = match payload.due_time {
        None => None,
        Some(None) => Some(None),
        Some(Some(raw)) => Some(parse_optional_time(Some(&raw), "due_time")?),
    };

    let updated = state
        .task_service
        .update_task(
            auth_user.user_id,
            task_id,
            UpdateTaskCommand {
                title: payload.title,
                scheduled_date: payload.scheduled_date,
                due_time: parsed_due_time,
                priority: payload.priority,
                is_completed: payload.is_completed,
                reminder_minutes: payload.reminder_minutes,
            },
        )
        .await?;

    Ok(Json(TaskResponseDto::from(updated)))
}

pub async fn delete_task(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(task_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .task_service
        .delete_task(auth_user.user_id, task_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn restore_task(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(task_id): Path<Uuid>,
) -> Result<Json<TaskResponseDto>, ApiError> {
    let restored = state
        .task_service
        .restore_task(auth_user.user_id, task_id)
        .await?;
    Ok(Json(TaskResponseDto::from(restored)))
}

pub async fn duplicate_task(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(task_id): Path<Uuid>,
) -> Result<(StatusCode, Json<TaskResponseDto>), ApiError> {
    let duplicated = state
        .task_service
        .duplicate_task(auth_user.user_id, task_id)
        .await?;
    Ok((StatusCode::CREATED, Json(TaskResponseDto::from(duplicated))))
}

pub async fn reorder_tasks(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Json(payload): Json<ReorderTasksRequestDto>,
) -> Result<StatusCode, ApiError> {
    state
        .task_service
        .reorder_tasks(
            auth_user.user_id,
            payload.scheduled_date,
            payload.group,
            &payload.ordered_task_ids,
        )
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn rollover_backlog(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Json(payload): Json<RolloverBacklogRequestDto>,
) -> Result<Json<RolloverBacklogResponseDto>, ApiError> {
    let moved = state
        .task_service
        .rollover_backlog(auth_user.user_id, payload.target_date)
        .await?;
    Ok(Json(RolloverBacklogResponseDto {
        moved_tasks: moved.into_iter().map(MovedBacklogTaskDto::from).collect(),
    }))
}

pub async fn add_subtask(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(task_id): Path<Uuid>,
    Json(payload): Json<CreateSubtaskRequestDto>,
) -> Result<(StatusCode, Json<SubtaskResponseDto>), ApiError> {
    let created = state
        .task_service
        .add_subtask(auth_user.user_id, task_id, &payload.title)
        .await?;
    Ok((StatusCode::CREATED, Json(SubtaskResponseDto::from(created))))
}

pub async fn update_subtask(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path((task_id, subtask_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<UpdateSubtaskRequestDto>,
) -> Result<Json<TaskResponseDto>, ApiError> {
    let parent = state
        .task_service
        .update_subtask(
            auth_user.user_id,
            task_id,
            subtask_id,
            UpdateSubtaskCommand {
                title: payload.title,
                is_completed: payload.is_completed,
            },
        )
        .await?;
    Ok(Json(TaskResponseDto::from(parent)))
}

pub async fn delete_subtask(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path((task_id, subtask_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    state
        .task_service
        .delete_subtask(auth_user.user_id, task_id, subtask_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn list_recurrence_rules(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Query(pagination): Query<PaginationQuery>,
) -> Result<(HeaderMap, Json<Vec<RecurrenceRuleResponseDto>>), ApiError> {
    let page = state
        .task_service
        .list_recurrence_rules_paginated(auth_user.user_id, pagination.limit, pagination.offset)
        .await?;

    let mut headers = HeaderMap::new();
    if let Ok(val) = HeaderValue::from_str(&page.total.to_string()) {
        headers.insert(HeaderName::from_static("x-total-count"), val);
    }
    if let Ok(val) = HeaderValue::from_str(&page.limit.to_string()) {
        headers.insert(HeaderName::from_static("x-page-limit"), val);
    }
    if let Ok(val) = HeaderValue::from_str(&page.offset.to_string()) {
        headers.insert(HeaderName::from_static("x-page-offset"), val);
    }

    Ok((
        headers,
        Json(
            page.items
                .into_iter()
                .map(RecurrenceRuleResponseDto::from)
                .collect(),
        ),
    ))
}

pub async fn update_recurrence_rule(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(rule_id): Path<Uuid>,
    Json(payload): Json<UpdateRecurrenceRuleRequestDto>,
) -> Result<Json<RecurrenceRuleResponseDto>, ApiError> {
    let parsed_due_time = match payload.template_due_time {
        None => None,
        Some(None) => Some(None),
        Some(Some(raw)) => Some(parse_optional_time(Some(&raw), "template_due_time")?),
    };

    let updated = state
        .task_service
        .update_recurrence_rule(
            auth_user.user_id,
            rule_id,
            UpdateRecurrenceRuleCommand {
                rule_type: payload.rule_type,
                weekdays: payload.weekdays,
                day_of_month: payload.day_of_month,
                nth_week: payload.nth_week,
                nth_weekday: payload.nth_weekday,
                interval_days: payload.interval_days,
                end_date: payload.end_date,
                template_title: payload.template_title,
                template_priority: payload.template_priority,
                template_due_time: parsed_due_time,
                template_reminder_minutes: payload.template_reminder_minutes,
            },
        )
        .await?;

    Ok(Json(RecurrenceRuleResponseDto::from(updated)))
}

pub async fn delete_recurrence_rule(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(rule_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .task_service
        .stop_recurrence_rule(auth_user.user_id, rule_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn upsert_daily_note(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(date): Path<NaiveDate>,
    Json(payload): Json<UpsertDailyNoteRequestDto>,
) -> Result<Json<DailyNoteResponseDto>, ApiError> {
    let saved = state
        .task_service
        .upsert_daily_note(auth_user.user_id, date, &payload.content)
        .await?;
    Ok(Json(DailyNoteResponseDto {
        note_date: saved.note_date,
        content: saved.content,
    }))
}
