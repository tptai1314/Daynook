use std::str::FromStr;

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::Json;
use chrono::NaiveDate;
use chrono_tz::Tz;
use uuid::Uuid;

use crate::domain::auth::DEFAULT_TIMEZONE;
use crate::presentation::dto::goal_dto::{
    CreateGoalRequestDto, CreateGoalStepRequestDto, CreateLifeAreaRequestDto,
    GoalDetailResponseDto, GoalStepResponseDto, GoalsQuery, LifeAreaResponseDto,
    LifeAreasOverviewResponseDto, PushStepToDayRequestDto, UpdateGoalRequestDto,
    UpdateGoalStepRequestDto,
};
use crate::presentation::dto::task_dto::TaskResponseDto;
use crate::presentation::error::ApiError;
use crate::presentation::middleware::auth::{AppState, AuthenticatedUser};
use crate::service::goal_service::{
    CreateGoalCommand, CreateGoalStepCommand, CreateLifeAreaCommand, UpdateGoalCommand,
    UpdateGoalStepCommand,
};

async fn user_local_today(state: &AppState, user_id: Uuid) -> Result<NaiveDate, ApiError> {
    let profile = state.auth_service.get_profile(user_id).await?;
    let tz = Tz::from_str(&profile.timezone)
        .or_else(|_| Tz::from_str(DEFAULT_TIMEZONE))
        .unwrap_or(chrono_tz::UTC);
    Ok(state.clock.now_utc().with_timezone(&tz).date_naive())
}

pub async fn list_life_areas(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
) -> Result<Json<LifeAreasOverviewResponseDto>, ApiError> {
    let overview = state
        .goal_service
        .list_life_areas_overview(auth_user.user_id)
        .await?;
    Ok(Json(LifeAreasOverviewResponseDto::from(overview)))
}

pub async fn create_life_area(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Json(payload): Json<CreateLifeAreaRequestDto>,
) -> Result<(StatusCode, Json<LifeAreaResponseDto>), ApiError> {
    let created = state
        .goal_service
        .create_life_area(
            auth_user.user_id,
            CreateLifeAreaCommand {
                name: payload.name,
                color_token: payload.color_token,
                icon: payload.icon,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(LifeAreaResponseDto::from(created))))
}

pub async fn list_goals(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Query(query): Query<GoalsQuery>,
) -> Result<Json<Vec<GoalDetailResponseDto>>, ApiError> {
    let goals = state
        .goal_service
        .list_goals(auth_user.user_id, query.today)
        .await?;
    Ok(Json(
        goals.into_iter().map(GoalDetailResponseDto::from).collect(),
    ))
}

pub async fn create_goal(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Json(payload): Json<CreateGoalRequestDto>,
) -> Result<(StatusCode, Json<GoalDetailResponseDto>), ApiError> {
    let today = user_local_today(&state, auth_user.user_id).await?;
    let created = state
        .goal_service
        .create_goal(
            auth_user.user_id,
            CreateGoalCommand {
                life_area_id: payload.life_area_id,
                title: payload.title,
                description: payload.description,
                start_date: payload.start_date,
                due_date: payload.due_date,
            },
            today,
        )
        .await?;
    Ok((
        StatusCode::CREATED,
        Json(GoalDetailResponseDto::from(created)),
    ))
}

pub async fn update_goal(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(goal_id): Path<Uuid>,
    Json(payload): Json<UpdateGoalRequestDto>,
) -> Result<Json<GoalDetailResponseDto>, ApiError> {
    let today = user_local_today(&state, auth_user.user_id).await?;
    let updated = state
        .goal_service
        .update_goal(
            auth_user.user_id,
            goal_id,
            UpdateGoalCommand {
                life_area_id: payload.life_area_id,
                title: payload.title,
                description: payload.description,
                start_date: payload.start_date,
                due_date: payload.due_date,
                status: payload.status,
            },
            today,
        )
        .await?;
    Ok(Json(GoalDetailResponseDto::from(updated)))
}

pub async fn delete_goal(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(goal_id): Path<Uuid>,
) -> Result<StatusCode, ApiError> {
    state
        .goal_service
        .delete_goal(auth_user.user_id, goal_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn add_goal_step(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path(goal_id): Path<Uuid>,
    Json(payload): Json<CreateGoalStepRequestDto>,
) -> Result<(StatusCode, Json<GoalStepResponseDto>), ApiError> {
    let created = state
        .goal_service
        .add_step(
            auth_user.user_id,
            goal_id,
            CreateGoalStepCommand {
                title: payload.title,
                due_date: payload.due_date,
            },
        )
        .await?;
    Ok((StatusCode::CREATED, Json(GoalStepResponseDto::from(created))))
}

pub async fn update_goal_step(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path((goal_id, step_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<UpdateGoalStepRequestDto>,
) -> Result<Json<GoalStepResponseDto>, ApiError> {
    let updated = state
        .goal_service
        .update_step(
            auth_user.user_id,
            goal_id,
            step_id,
            UpdateGoalStepCommand {
                title: payload.title,
                due_date: payload.due_date,
                is_completed: payload.is_completed,
            },
        )
        .await?;
    Ok(Json(GoalStepResponseDto::from(updated)))
}

pub async fn delete_goal_step(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path((goal_id, step_id)): Path<(Uuid, Uuid)>,
) -> Result<StatusCode, ApiError> {
    state
        .goal_service
        .delete_step(auth_user.user_id, goal_id, step_id)
        .await?;
    Ok(StatusCode::NO_CONTENT)
}

pub async fn push_step_to_day(
    State(state): State<AppState>,
    auth_user: AuthenticatedUser,
    Path((goal_id, step_id)): Path<(Uuid, Uuid)>,
    Json(payload): Json<PushStepToDayRequestDto>,
) -> Result<(StatusCode, Json<TaskResponseDto>), ApiError> {
    let task = state
        .goal_service
        .push_step_to_day(auth_user.user_id, goal_id, step_id, payload.scheduled_date)
        .await?;
    Ok((StatusCode::CREATED, Json(TaskResponseDto::from(task))))
}
