use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;
use crate::domain::goal::{calculate_goal_progress_pct, Goal, GoalStatus};
use crate::domain::task::Task;

pub const MAX_WEEKLY_NOTE_LEN: usize = 5_000;
pub const MAX_WEEKLY_DAY_NOTE_LEN: usize = 1_000;
pub const MAX_YEARLY_KEYWORD_LEN: usize = 120;
pub const MAX_YEARLY_VISION_LEN: usize = 5_000;
pub const MAX_MONTH_ITEM_TITLE_LEN: usize = 200;
pub const MIN_PLAN_YEAR: i16 = 2000;
pub const MAX_PLAN_YEAR: i16 = 2100;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DeadlineEntityType {
    Goal,
    GoalStep,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeadlineFlag {
    pub entity_type: DeadlineEntityType,
    pub entity_id: Uuid,
    pub title: String,
    pub is_overdue: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeeklyPlan {
    pub id: Uuid,
    pub user_id: Uuid,
    pub week_start_date: NaiveDate,
    pub weekly_note: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WeeklyDayNote {
    pub id: Uuid,
    pub user_id: Uuid,
    pub note_date: NaiveDate,
    pub content: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeeklyDayCard {
    pub date: NaiveDate,
    pub tasks: Vec<Task>,
    pub deadline_flags: Vec<DeadlineFlag>,
    pub day_note: String,
    pub completion_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeeklyPlanView {
    pub week_start_date: NaiveDate,
    pub weekly_note: String,
    pub days: Vec<WeeklyDayCard>,
    pub previous_week_completion_pct: f64,
    pub current_week_completion_pct: f64,
    pub comparison_commentary: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum YearlyItemPriority {
    High,
    Medium,
    Normal,
}

impl YearlyItemPriority {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::High => "high",
            Self::Medium => "medium",
            Self::Normal => "normal",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "high" => Ok(Self::High),
            "medium" => Ok(Self::Medium),
            "normal" => Ok(Self::Normal),
            _ => Err(DomainError::single_field(
                "priority",
                "Mức ưu tiên không hợp lệ (high, medium hoặc normal)",
            )),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearlyPlan {
    pub id: Uuid,
    pub user_id: Uuid,
    pub year: i16,
    pub keyword_of_year: String,
    pub vision: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearlyMonthSubtask {
    pub id: Uuid,
    pub month_item_id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub is_completed: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct YearlyMonthItem {
    pub id: Uuid,
    pub yearly_plan_id: Uuid,
    pub user_id: Uuid,
    pub month: i16,
    pub title: String,
    pub priority: YearlyItemPriority,
    pub is_completed: bool,
    pub sort_order: i32,
    pub subtasks: Vec<YearlyMonthSubtask>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YearlyGoalDeadline {
    pub entity_type: DeadlineEntityType,
    pub goal_id: Uuid,
    pub step_id: Option<Uuid>,
    pub title: String,
    pub due_date: NaiveDate,
    pub is_overdue: bool,
    pub progress_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YearlyMonthItemView {
    pub id: Uuid,
    pub title: String,
    pub priority: YearlyItemPriority,
    pub is_completed: bool,
    pub progress_pct: f64,
    pub subtasks: Vec<YearlyMonthSubtask>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YearlyMonthBucket {
    pub month: i16,
    pub items: Vec<YearlyMonthItemView>,
    pub goal_deadlines: Vec<YearlyGoalDeadline>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct YearlyPlanView {
    pub year: i16,
    pub keyword_of_year: String,
    pub vision: String,
    pub annual_progress_pct: f64,
    pub months: Vec<YearlyMonthBucket>,
}

/// Normalizes any calendar date to the ISO Monday starting its week (Constitution Principle VII).
pub fn normalize_to_monday(date: NaiveDate) -> NaiveDate {
    let days_from_monday = i64::from(date.weekday().num_days_from_monday());
    date - Duration::days(days_from_monday)
}

/// Validates weekly note content (<= 5,000 characters).
pub fn validate_weekly_note(content: &str) -> Result<(), DomainError> {
    if content.chars().count() > MAX_WEEKLY_NOTE_LEN {
        return Err(DomainError::single_field(
            "weekly_note",
            "Ghi chú tuần không được vượt quá 5.000 ký tự",
        ));
    }
    Ok(())
}

/// Validates per-day note on Weekly Plan (strictly <= 1,000 characters).
pub fn validate_weekly_day_note(content: &str) -> Result<(), DomainError> {
    if content.chars().count() > MAX_WEEKLY_DAY_NOTE_LEN {
        return Err(DomainError::single_field(
            "content",
            "Ghi chú ngày trong Kế hoạch tuần không được vượt quá 1.000 ký tự",
        ));
    }
    Ok(())
}

/// Validates plan year (2000..=2100).
pub fn validate_year(year: i16) -> Result<i16, DomainError> {
    if !(MIN_PLAN_YEAR..=MAX_PLAN_YEAR).contains(&year) {
        return Err(DomainError::single_field(
            "year",
            "Năm lập kế hoạch phải nằm trong khoảng 2000 đến 2100",
        ));
    }
    Ok(year)
}

/// Validates month number (1..=12).
pub fn validate_month(month: i16) -> Result<i16, DomainError> {
    if !(1..=12).contains(&month) {
        return Err(DomainError::single_field(
            "month",
            "Tháng phải nằm trong khoảng từ 1 đến 12",
        ));
    }
    Ok(month)
}

/// Validates yearly keyword (<= 120 chars) and vision (<= 5,000 chars).
pub fn validate_yearly_metadata(keyword: &str, vision: &str) -> Result<(), DomainError> {
    let mut errors = BTreeMap::new();
    if keyword.chars().count() > MAX_YEARLY_KEYWORD_LEN {
        errors.insert(
            "keyword_of_year".to_string(),
            "Từ khóa của năm không được vượt quá 120 ký tự".to_string(),
        );
    }
    if vision.chars().count() > MAX_YEARLY_VISION_LEN {
        errors.insert(
            "vision".to_string(),
            "Tầm nhìn năm không được vượt quá 5.000 ký tự".to_string(),
        );
    }
    if !errors.is_empty() {
        return Err(DomainError::validation(
            "Thông tin Kế hoạch năm chưa hợp lệ.",
            errors,
        ));
    }
    Ok(())
}

/// Validates yearly month item or subtask title (1..=200 chars).
pub fn validate_month_item_title(raw: &str, field: &'static str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::single_field(
            field,
            "Tiêu đề đầu mục không được để trống",
        ));
    }
    if trimmed.chars().count() > MAX_MONTH_ITEM_TITLE_LEN {
        return Err(DomainError::single_field(
            field,
            "Tiêu đề đầu mục không được vượt quá 200 ký tự",
        ));
    }
    Ok(trimmed.to_string())
}

/// Computes task completion percentage across a collection of tasks.
pub fn calculate_tasks_completion_pct(tasks: &[Task]) -> f64 {
    let active: Vec<&Task> = tasks.iter().filter(|t| t.deleted_at.is_none()).collect();
    if active.is_empty() {
        return 0.0;
    }
    let done = active.iter().filter(|t| t.is_completed).count();
    round_1((done as f64 / active.len() as f64) * 100.0)
}

/// Generates natural Vietnamese week-over-week progress commentary.
pub fn build_week_comparison_commentary(
    current_pct: f64,
    previous_pct: f64,
    current_task_count: usize,
) -> String {
    if current_task_count == 0 {
        return "Tuần này chưa có công việc nào được lên lịch. Hãy thêm vài mục nhỏ để bắt đầu nhé!"
            .to_string();
    }
    let delta = round_1(current_pct - previous_pct);
    if delta > 0.0 {
        format!(
            "Tiến độ tuần này tăng +{delta:.1}% so với tuần trước ({previous_pct:.1}% → {current_pct:.1}%). Phong độ rất tốt!"
        )
    } else if delta < 0.0 {
        format!(
            "Tiến độ tuần này giảm {delta:.1}% so với tuần trước ({previous_pct:.1}% → {current_pct:.1}%). Hãy ưu tiên các việc quan trọng nhất nhé."
        )
    } else {
        format!(
            "Tiến độ tuần này đang giữ ổn định ở mức {current_pct:.1}% so với tuần trước."
        )
    }
}

/// Computes individual monthly item progress:
/// `(subtasks_done / total_subtasks) * 100`, or `100.0 / 0.0` if no active subtasks.
pub fn calculate_month_item_progress_pct(item: &YearlyMonthItem) -> f64 {
    let active_subs: Vec<&YearlyMonthSubtask> = item
        .subtasks
        .iter()
        .filter(|s| s.deleted_at.is_none())
        .collect();
    if active_subs.is_empty() {
        return if item.is_completed { 100.0 } else { 0.0 };
    }
    let done = active_subs.iter().filter(|s| s.is_completed).count();
    round_1((done as f64 / active_subs.len() as f64) * 100.0)
}

/// Annual Progress Ring formula:
/// Average of every active `yearly_month_item` progress combined with every active/completed
/// `Goal` whose `due_date` falls inside `year` (`0.0` if combined count is 0).
pub fn calculate_annual_progress_pct(
    year: i16,
    month_items: &[YearlyMonthItem],
    goals: &[Goal],
) -> f64 {
    let mut scores: Vec<f64> = month_items
        .iter()
        .filter(|i| i.deleted_at.is_none())
        .map(calculate_month_item_progress_pct)
        .collect();

    for goal in goals {
        if goal.deleted_at.is_none()
            && goal.status != GoalStatus::Archived
            && goal.due_date.year() == i32::from(year)
        {
            scores.push(calculate_goal_progress_pct(goal));
        }
    }

    if scores.is_empty() {
        return 0.0;
    }

    let sum: f64 = scores.iter().sum();
    round_1(sum / scores.len() as f64)
}

/// Collects goal and goal-step deadline flags for a specific calendar date on the Weekly Plan.
pub fn collect_deadline_flags_for_date(
    goals: &[Goal],
    date: NaiveDate,
    today: NaiveDate,
) -> Vec<DeadlineFlag> {
    let mut flags = Vec::new();
    for goal in goals {
        if goal.deleted_at.is_none() && goal.status != GoalStatus::Archived {
            if goal.due_date == date {
                flags.push(DeadlineFlag {
                    entity_type: DeadlineEntityType::Goal,
                    entity_id: goal.id,
                    title: goal.title.clone(),
                    is_overdue: goal.status == GoalStatus::Active && today > goal.due_date,
                });
            }
            for step in &goal.steps {
                if step.deleted_at.is_none() && step.due_date == Some(date) {
                    flags.push(DeadlineFlag {
                        entity_type: DeadlineEntityType::GoalStep,
                        entity_id: step.id,
                        title: format!("{} — {}", goal.title, step.title),
                        is_overdue: !step.is_completed && today > date,
                    });
                }
            }
        }
    }
    flags.sort_by(|a, b| a.title.cmp(&b.title).then_with(|| a.entity_id.cmp(&b.entity_id)));
    flags
}

/// Collects goal and goal-step deadlines falling in `(year, month)` for the Yearly Plan.
pub fn collect_yearly_deadlines_for_month(
    goals: &[Goal],
    year: i16,
    month: i16,
    today: NaiveDate,
) -> Vec<YearlyGoalDeadline> {
    let mut list = Vec::new();
    let target_year = i32::from(year);
    let target_month = u32::try_from(month).unwrap_or(1);

    for goal in goals {
        if goal.deleted_at.is_some() || goal.status == GoalStatus::Archived {
            continue;
        }
        let goal_progress = calculate_goal_progress_pct(goal);

        if goal.due_date.year() == target_year && goal.due_date.month() == target_month {
            list.push(YearlyGoalDeadline {
                entity_type: DeadlineEntityType::Goal,
                goal_id: goal.id,
                step_id: None,
                title: goal.title.clone(),
                due_date: goal.due_date,
                is_overdue: goal.status == GoalStatus::Active && today > goal.due_date,
                progress_pct: goal_progress,
            });
        }

        for step in &goal.steps {
            if step.deleted_at.is_some() {
                continue;
            }
            if let Some(step_due) = step.due_date {
                if step_due.year() == target_year && step_due.month() == target_month {
                    list.push(YearlyGoalDeadline {
                        entity_type: DeadlineEntityType::GoalStep,
                        goal_id: goal.id,
                        step_id: Some(step.id),
                        title: format!("{} — {}", goal.title, step.title),
                        due_date: step_due,
                        is_overdue: !step.is_completed && today > step_due,
                        progress_pct: if step.is_completed { 100.0 } else { 0.0 },
                    });
                }
            }
        }
    }

    list.sort_by(|a, b| {
        a.due_date
            .cmp(&b.due_date)
            .then_with(|| a.title.cmp(&b.title))
            .then_with(|| a.goal_id.cmp(&b.goal_id))
            .then_with(|| a.step_id.cmp(&b.step_id))
    });
    list
}

fn round_1(val: f64) -> f64 {
    (val * 10.0).round() / 10.0
}
