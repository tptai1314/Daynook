use std::collections::{BTreeMap, HashMap};

use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;

pub const MAX_LIFE_AREA_NAME_LEN: usize = 60;
pub const MAX_GOAL_TITLE_LEN: usize = 200;
pub const MAX_GOAL_DESCRIPTION_LEN: usize = 2_000;
pub const MAX_STEP_TITLE_LEN: usize = 200;
pub const MAX_STEPS_PER_GOAL: usize = 30;
pub const DAILY_EFFORT_WINDOW_DAYS: i64 = 28;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GoalStatus {
    Active,
    Completed,
    Archived,
}

impl GoalStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Active => "active",
            Self::Completed => "completed",
            Self::Archived => "archived",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "active" => Ok(Self::Active),
            "completed" => Ok(Self::Completed),
            "archived" => Ok(Self::Archived),
            _ => Err(DomainError::single_field(
                "status",
                "Trạng thái mục tiêu không hợp lệ (chỉ hỗ trợ active, completed hoặc archived)",
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LifeArea {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub color_token: String,
    pub icon: String,
    pub is_default: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LifeAreaBalance {
    pub life_area_id: Uuid,
    pub name: String,
    pub goal_count: i64,
    pub avg_progress_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GoalStep {
    pub id: Uuid,
    pub goal_id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub due_date: Option<NaiveDate>,
    pub is_completed: bool,
    pub completed_at: Option<DateTime<Utc>>,
    pub sort_order: i32,
    pub pushed_task_date: Option<NaiveDate>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Goal {
    pub id: Uuid,
    pub user_id: Uuid,
    pub life_area_id: Uuid,
    pub title: String,
    pub description: String,
    pub start_date: NaiveDate,
    pub due_date: NaiveDate,
    pub status: GoalStatus,
    pub completed_at: Option<DateTime<Utc>>,
    pub steps: Vec<GoalStep>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyEffortPoint {
    pub date: NaiveDate,
    pub count: i32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GoalDetail {
    pub id: Uuid,
    pub life_area_id: Uuid,
    pub title: String,
    pub description: String,
    pub start_date: NaiveDate,
    pub due_date: NaiveDate,
    pub status: GoalStatus,
    pub progress_pct: f64,
    pub elapsed_time_pct: f64,
    pub is_behind_schedule: bool,
    pub is_overdue: bool,
    pub steps: Vec<GoalStep>,
    pub daily_effort_28d: Vec<DailyEffortPoint>,
}

/// Validates and trims a life area name (1..=60 characters).
pub fn validate_life_area_name(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::single_field(
            "name",
            "Tên lĩnh vực không được để trống",
        ));
    }
    if trimmed.chars().count() > MAX_LIFE_AREA_NAME_LEN {
        return Err(DomainError::single_field(
            "name",
            "Tên lĩnh vực không được vượt quá 60 ký tự",
        ));
    }
    Ok(trimmed.to_string())
}

/// Validates non-empty color token / icon identifiers.
pub fn validate_non_empty_token(
    raw: &str,
    field: &'static str,
    label: &str,
) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.len() > 60 {
        return Err(DomainError::single_field(
            field,
            format!("{label} không hợp lệ"),
        ));
    }
    Ok(trimmed.to_string())
}

/// Validates goal title, description, and date range (`due_date >= start_date`).
pub fn validate_goal_fields(
    title: &str,
    description: &str,
    start_date: NaiveDate,
    due_date: NaiveDate,
) -> Result<(String, String), DomainError> {
    let mut errors = BTreeMap::new();

    let trimmed_title = title.trim();
    if trimmed_title.is_empty() {
        errors.insert(
            "title".to_string(),
            "Tiêu đề mục tiêu không được để trống".to_string(),
        );
    } else if trimmed_title.chars().count() > MAX_GOAL_TITLE_LEN {
        errors.insert(
            "title".to_string(),
            "Tiêu đề mục tiêu không được vượt quá 200 ký tự".to_string(),
        );
    }

    if description.chars().count() > MAX_GOAL_DESCRIPTION_LEN {
        errors.insert(
            "description".to_string(),
            "Mô tả mục tiêu không được vượt quá 2.000 ký tự".to_string(),
        );
    }

    if due_date < start_date {
        errors.insert(
            "due_date".to_string(),
            "Ngày hạn hoàn thành phải lớn hơn hoặc bằng ngày bắt đầu".to_string(),
        );
    }

    if !errors.is_empty() {
        return Err(DomainError::validation(
            "Thông tin mục tiêu chưa hợp lệ. Vui lòng kiểm tra lại.",
            errors,
        ));
    }

    Ok((trimmed_title.to_string(), description.to_string()))
}

/// Validates goal step title (1..=200 chars).
pub fn validate_step_title(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::single_field(
            "title",
            "Tiêu đề bước thực hiện không được để trống",
        ));
    }
    if trimmed.chars().count() > MAX_STEP_TITLE_LEN {
        return Err(DomainError::single_field(
            "title",
            "Tiêu đề bước thực hiện không được vượt quá 200 ký tự",
        ));
    }
    Ok(trimmed.to_string())
}

/// Enforces maximum 30 active steps per goal.
pub fn validate_step_count(current_active_count: usize) -> Result<(), DomainError> {
    if current_active_count >= MAX_STEPS_PER_GOAL {
        return Err(DomainError::single_field(
            "steps",
            "Mỗi mục tiêu chỉ được chứa tối đa 30 bước thực hiện",
        ));
    }
    Ok(())
}

/// Computes `progress_pct` (0.0..=100.0, rounded to 1 decimal place):
/// `(completed_steps / total_steps) * 100` (if no steps, `100.0` when completed else `0.0`).
pub fn calculate_goal_progress_pct(goal: &Goal) -> f64 {
    let active_steps: Vec<&GoalStep> = goal
        .steps
        .iter()
        .filter(|s| s.deleted_at.is_none())
        .collect();
    if active_steps.is_empty() {
        return if goal.status == GoalStatus::Completed {
            100.0
        } else {
            0.0
        };
    }

    let completed = active_steps.iter().filter(|s| s.is_completed).count();
    let pct = (completed as f64 / active_steps.len() as f64) * 100.0;
    round_1(pct)
}

/// Computes `elapsed_time_pct` clamped to `0.0..=100.0` based on `(today - start_date) / max(1, due_date - start_date)`.
pub fn calculate_elapsed_time_pct(
    start_date: NaiveDate,
    due_date: NaiveDate,
    today: NaiveDate,
) -> f64 {
    if today <= start_date {
        return 0.0;
    }
    if today >= due_date {
        return 100.0;
    }
    let total_days = (due_date - start_date).num_days().max(1) as f64;
    let elapsed_days = (today - start_date).num_days().max(0) as f64;
    let pct = ((elapsed_days / total_days) * 100.0).clamp(0.0, 100.0);
    round_1(pct)
}

/// Builds a 28-day continuous daily effort grid ending on `today` (inclusive).
pub fn build_daily_effort_28d(
    today: NaiveDate,
    effort_counts: &HashMap<NaiveDate, i32>,
) -> Vec<DailyEffortPoint> {
    let start = today - Duration::days(DAILY_EFFORT_WINDOW_DAYS - 1);
    (0..DAILY_EFFORT_WINDOW_DAYS)
        .map(|offset| {
            let date = start + Duration::days(offset);
            DailyEffortPoint {
                date,
                count: effort_counts.get(&date).copied().unwrap_or(0),
            }
        })
        .collect()
}

/// Computes full derived `GoalDetail` including progress bar, elapsed-time bar,
/// orange behind-schedule alert (`is_behind_schedule`), red overdue alert (`is_overdue`),
/// and 28-day daily effort grid.
pub fn build_goal_detail(
    goal: Goal,
    today: NaiveDate,
    effort_counts: &HashMap<NaiveDate, i32>,
) -> GoalDetail {
    let mut steps: Vec<GoalStep> = goal
        .steps
        .iter()
        .filter(|s| s.deleted_at.is_none())
        .cloned()
        .collect();
    steps.sort_by(|a, b| {
        a.sort_order
            .cmp(&b.sort_order)
            .then_with(|| a.created_at.cmp(&b.created_at))
            .then_with(|| a.id.cmp(&b.id))
    });

    let progress_pct = calculate_goal_progress_pct(&goal);
    let elapsed_time_pct = calculate_elapsed_time_pct(goal.start_date, goal.due_date, today);
    let is_behind_schedule =
        goal.status == GoalStatus::Active && progress_pct < elapsed_time_pct;
    let is_overdue = goal.status == GoalStatus::Active && today > goal.due_date;
    let daily_effort_28d = build_daily_effort_28d(today, effort_counts);

    GoalDetail {
        id: goal.id,
        life_area_id: goal.life_area_id,
        title: goal.title,
        description: goal.description,
        start_date: goal.start_date,
        due_date: goal.due_date,
        status: goal.status,
        progress_pct,
        elapsed_time_pct,
        is_behind_schedule,
        is_overdue,
        steps,
        daily_effort_28d,
    }
}

/// Calculates Life Area Balance distribution across all active life areas.
pub fn calculate_life_area_balance(
    areas: &[LifeArea],
    goals: &[Goal],
) -> Vec<LifeAreaBalance> {
    areas
        .iter()
        .filter(|a| a.deleted_at.is_none())
        .map(|area| {
            let matching: Vec<&Goal> = goals
                .iter()
                .filter(|g| {
                    g.deleted_at.is_none()
                        && g.status != GoalStatus::Archived
                        && g.life_area_id == area.id
                })
                .collect();
            let goal_count = i64::try_from(matching.len()).unwrap_or(0);
            let avg_progress_pct = if matching.is_empty() {
                0.0
            } else {
                let sum: f64 = matching
                    .iter()
                    .map(|g| calculate_goal_progress_pct(g))
                    .sum();
                round_1(sum / matching.len() as f64)
            };

            LifeAreaBalance {
                life_area_id: area.id,
                name: area.name.clone(),
                goal_count,
                avg_progress_pct,
            }
        })
        .collect()
}

fn round_1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}
