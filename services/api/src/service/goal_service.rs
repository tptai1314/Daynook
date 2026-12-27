use std::collections::HashMap;
use std::sync::Arc;

use chrono::{Duration, NaiveDate};
use uuid::Uuid;

use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::goal::{
    build_goal_detail, calculate_life_area_balance, validate_goal_fields, validate_life_area_name,
    validate_non_empty_token, validate_step_count, validate_step_title, Goal, GoalDetail,
    GoalStatus, GoalStep, LifeArea, LifeAreaBalance, DAILY_EFFORT_WINDOW_DAYS,
};
use crate::domain::task::Task;
use crate::service::ports::GoalRepository;

#[derive(Debug, Clone)]
pub struct LifeAreasOverview {
    pub areas: Vec<LifeArea>,
    pub balance: Vec<LifeAreaBalance>,
}

#[derive(Debug, Clone)]
pub struct CreateLifeAreaCommand {
    pub name: String,
    pub color_token: String,
    pub icon: String,
}

#[derive(Debug, Clone)]
pub struct CreateGoalCommand {
    pub life_area_id: Uuid,
    pub title: String,
    pub description: String,
    pub start_date: NaiveDate,
    pub due_date: NaiveDate,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateGoalCommand {
    pub life_area_id: Option<Uuid>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub status: Option<GoalStatus>,
}

#[derive(Debug, Clone)]
pub struct CreateGoalStepCommand {
    pub title: String,
    pub due_date: Option<NaiveDate>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateGoalStepCommand {
    pub title: Option<String>,
    pub due_date: Option<Option<NaiveDate>>,
    pub is_completed: Option<bool>,
}

pub struct GoalService {
    goal_repo: Arc<dyn GoalRepository>,
    clock: Arc<dyn Clock>,
}

impl GoalService {
    pub fn new(goal_repo: Arc<dyn GoalRepository>) -> Self {
        Self::with_clock(goal_repo, Arc::new(SystemClock))
    }

    pub fn with_clock(goal_repo: Arc<dyn GoalRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { goal_repo, clock }
    }

    pub async fn list_life_areas_overview(
        &self,
        user_id: Uuid,
    ) -> Result<LifeAreasOverview, DomainError> {
        let (mut areas, goals) = tokio::try_join!(
            self.goal_repo.list_life_areas(user_id),
            self.goal_repo.list_goals_with_steps(user_id),
        )?;

        areas.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });

        let balance = calculate_life_area_balance(&areas, &goals);
        Ok(LifeAreasOverview { areas, balance })
    }

    pub async fn create_life_area(
        &self,
        user_id: Uuid,
        cmd: CreateLifeAreaCommand,
    ) -> Result<LifeArea, DomainError> {
        let name = validate_life_area_name(&cmd.name)?;
        let color_token = validate_non_empty_token(&cmd.color_token, "color_token", "Mã màu")?;
        let icon = validate_non_empty_token(&cmd.icon, "icon", "Biểu tượng")?;

        let existing = self.goal_repo.list_life_areas(user_id).await?;
        let lower_target = name.to_lowercase();
        if existing
            .iter()
            .any(|a| a.deleted_at.is_none() && a.name.trim().to_lowercase() == lower_target)
        {
            return Err(DomainError::Conflict(
                "Tên lĩnh vực này đã tồn tại".to_string(),
            ));
        }

        let next_order = existing.iter().map(|a| a.sort_order).max().unwrap_or(0) + 1;
        let now = self.clock.now_utc();
        let area = LifeArea {
            id: Uuid::new_v4(),
            user_id,
            name,
            color_token,
            icon,
            is_default: false,
            sort_order: next_order,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        self.goal_repo.create_life_area(&area).await
    }

    pub async fn list_goals(
        &self,
        user_id: Uuid,
        today: NaiveDate,
    ) -> Result<Vec<GoalDetail>, DomainError> {
        let effort_start = today - Duration::days(DAILY_EFFORT_WINDOW_DAYS - 1);
        let (mut goals, effort_map) = tokio::try_join!(
            self.goal_repo.list_goals_with_steps(user_id),
            self.goal_repo
                .get_daily_effort_28d(user_id, effort_start, today),
        )?;

        goals.sort_by(|a, b| {
            a.due_date
                .cmp(&b.due_date)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });

        let empty_map = HashMap::new();
        Ok(goals
            .into_iter()
            .map(|goal| {
                let counts = effort_map.get(&goal.id).unwrap_or(&empty_map);
                build_goal_detail(goal, today, counts)
            })
            .collect())
    }

    pub async fn create_goal(
        &self,
        user_id: Uuid,
        cmd: CreateGoalCommand,
        today: NaiveDate,
    ) -> Result<GoalDetail, DomainError> {
        let (title, description) =
            validate_goal_fields(&cmd.title, &cmd.description, cmd.start_date, cmd.due_date)?;

        if self
            .goal_repo
            .find_life_area_by_id(user_id, cmd.life_area_id)
            .await?
            .is_none()
        {
            return Err(DomainError::single_field(
                "life_area_id",
                "Không tìm thấy lĩnh vực được chọn",
            ));
        }

        let now = self.clock.now_utc();
        let goal = Goal {
            id: Uuid::new_v4(),
            user_id,
            life_area_id: cmd.life_area_id,
            title,
            description,
            start_date: cmd.start_date,
            due_date: cmd.due_date,
            status: GoalStatus::Active,
            completed_at: None,
            steps: Vec::new(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let created = self.goal_repo.create_goal(&goal).await?;
        Ok(build_goal_detail(created, today, &HashMap::new()))
    }

    pub async fn update_goal(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        cmd: UpdateGoalCommand,
        today: NaiveDate,
    ) -> Result<GoalDetail, DomainError> {
        let mut goal = self
            .goal_repo
            .find_goal_by_id(user_id, goal_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy mục tiêu".to_string()))?;

        if let Some(area_id) = cmd.life_area_id {
            if self
                .goal_repo
                .find_life_area_by_id(user_id, area_id)
                .await?
                .is_none()
            {
                return Err(DomainError::single_field(
                    "life_area_id",
                    "Không tìm thấy lĩnh vực được chọn",
                ));
            }
            goal.life_area_id = area_id;
        }

        let next_title = cmd.title.unwrap_or_else(|| goal.title.clone());
        let next_desc = cmd.description.unwrap_or_else(|| goal.description.clone());
        let next_start = cmd.start_date.unwrap_or(goal.start_date);
        let next_due = cmd.due_date.unwrap_or(goal.due_date);

        let (valid_title, valid_desc) =
            validate_goal_fields(&next_title, &next_desc, next_start, next_due)?;

        let now = self.clock.now_utc();
        goal.title = valid_title;
        goal.description = valid_desc;
        goal.start_date = next_start;
        goal.due_date = next_due;

        if let Some(status) = cmd.status {
            if goal.status != status {
                goal.status = status;
                goal.completed_at = if status == GoalStatus::Completed {
                    Some(now)
                } else {
                    None
                };
            }
        }
        goal.updated_at = now;

        let updated = self.goal_repo.update_goal(&goal).await?;
        let effort_start = today - Duration::days(DAILY_EFFORT_WINDOW_DAYS - 1);
        let effort_map = self
            .goal_repo
            .get_daily_effort_28d(user_id, effort_start, today)
            .await?;
        let empty = HashMap::new();
        let counts = effort_map.get(&updated.id).unwrap_or(&empty);
        Ok(build_goal_detail(updated, today, counts))
    }

    pub async fn delete_goal(&self, user_id: Uuid, goal_id: Uuid) -> Result<(), DomainError> {
        let deleted = self
            .goal_repo
            .soft_delete_goal_cascade(user_id, goal_id, self.clock.now_utc())
            .await?;
        if !deleted {
            return Err(DomainError::NotFound("Không tìm thấy mục tiêu".to_string()));
        }
        Ok(())
    }

    pub async fn add_step(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        cmd: CreateGoalStepCommand,
    ) -> Result<GoalStep, DomainError> {
        let title = validate_step_title(&cmd.title)?;
        let goal = self
            .goal_repo
            .find_goal_by_id(user_id, goal_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy mục tiêu".to_string()))?;

        let active_steps: Vec<&GoalStep> = goal
            .steps
            .iter()
            .filter(|s| s.deleted_at.is_none())
            .collect();
        validate_step_count(active_steps.len())?;

        let next_order = active_steps.iter().map(|s| s.sort_order).max().unwrap_or(0) + 1;
        let now = self.clock.now_utc();
        let step = GoalStep {
            id: Uuid::new_v4(),
            goal_id,
            user_id,
            title,
            due_date: cmd.due_date,
            is_completed: false,
            completed_at: None,
            sort_order: next_order,
            pushed_task_date: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        self.goal_repo.create_goal_step(&step).await
    }

    pub async fn update_step(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        step_id: Uuid,
        cmd: UpdateGoalStepCommand,
    ) -> Result<GoalStep, DomainError> {
        let goal = self
            .goal_repo
            .find_goal_by_id(user_id, goal_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy mục tiêu".to_string()))?;

        let mut step = goal
            .steps
            .into_iter()
            .find(|s| s.id == step_id && s.deleted_at.is_none())
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy bước thực hiện".to_string()))?;

        if let Some(raw_title) = cmd.title {
            step.title = validate_step_title(&raw_title)?;
        }
        if let Some(due_date) = cmd.due_date {
            step.due_date = due_date;
        }

        let now = self.clock.now_utc();
        let mut sync_completion = None;
        if let Some(is_done) = cmd.is_completed {
            if step.is_completed != is_done {
                step.is_completed = is_done;
                step.completed_at = if is_done { Some(now) } else { None };
                sync_completion = Some(is_done);
            }
        }
        step.updated_at = now;

        self.goal_repo
            .update_goal_step_with_task_sync(&step, sync_completion)
            .await
    }

    pub async fn delete_step(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        step_id: Uuid,
    ) -> Result<(), DomainError> {
        let deleted = self
            .goal_repo
            .soft_delete_goal_step_cascade(user_id, goal_id, step_id, self.clock.now_utc())
            .await?;
        if !deleted {
            return Err(DomainError::NotFound(
                "Không tìm thấy bước thực hiện".to_string(),
            ));
        }
        Ok(())
    }

    pub async fn push_step_to_day(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        step_id: Uuid,
        scheduled_date: NaiveDate,
    ) -> Result<Task, DomainError> {
        let goal = self
            .goal_repo
            .find_goal_by_id(user_id, goal_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy mục tiêu".to_string()))?;

        let step = goal
            .steps
            .into_iter()
            .find(|s| s.id == step_id && s.deleted_at.is_none())
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy bước thực hiện".to_string()))?;

        self.goal_repo
            .push_step_to_day(user_id, &step, scheduled_date, self.clock.now_utc())
            .await
    }
}
