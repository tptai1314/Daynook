use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::planning::{
    DeadlineEntityType, DeadlineFlag, WeeklyDayCard, WeeklyPlanView, YearlyGoalDeadline,
    YearlyItemPriority, YearlyMonthBucket, YearlyMonthItemView, YearlyMonthSubtask, YearlyPlanView,
};
use crate::presentation::dto::task_dto::TaskResponseDto;

#[derive(Debug, Deserialize)]
pub struct WeeklyPlanQuery {
    pub week_start: NaiveDate,
}

#[derive(Debug, Deserialize)]
pub struct UpsertWeeklyNoteRequestDto {
    pub week_start_date: NaiveDate,
    pub weekly_note: String,
}

#[derive(Debug, Serialize)]
pub struct WeeklyNoteResponseDto {
    pub week_start_date: NaiveDate,
    pub weekly_note: String,
}

#[derive(Debug, Deserialize)]
pub struct UpsertWeeklyDayNoteRequestDto {
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct WeeklyDayNoteResponseDto {
    pub note_date: NaiveDate,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct DeadlineFlagDto {
    pub entity_type: DeadlineEntityType,
    pub entity_id: Uuid,
    pub title: String,
    pub is_overdue: bool,
}

impl From<DeadlineFlag> for DeadlineFlagDto {
    fn from(f: DeadlineFlag) -> Self {
        Self {
            entity_type: f.entity_type,
            entity_id: f.entity_id,
            title: f.title,
            is_overdue: f.is_overdue,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct WeeklyDayCardDto {
    pub date: NaiveDate,
    pub tasks: Vec<TaskResponseDto>,
    pub deadline_flags: Vec<DeadlineFlagDto>,
    pub day_note: String,
    pub completion_pct: f64,
}

impl From<WeeklyDayCard> for WeeklyDayCardDto {
    fn from(c: WeeklyDayCard) -> Self {
        Self {
            date: c.date,
            tasks: c.tasks.into_iter().map(TaskResponseDto::from).collect(),
            deadline_flags: c
                .deadline_flags
                .into_iter()
                .map(DeadlineFlagDto::from)
                .collect(),
            day_note: c.day_note,
            completion_pct: c.completion_pct,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct WeeklyPlanResponseDto {
    pub week_start_date: NaiveDate,
    pub weekly_note: String,
    pub days: Vec<WeeklyDayCardDto>,
    pub previous_week_completion_pct: f64,
    pub current_week_completion_pct: f64,
    pub comparison_commentary: String,
}

impl From<WeeklyPlanView> for WeeklyPlanResponseDto {
    fn from(v: WeeklyPlanView) -> Self {
        Self {
            week_start_date: v.week_start_date,
            weekly_note: v.weekly_note,
            days: v.days.into_iter().map(WeeklyDayCardDto::from).collect(),
            previous_week_completion_pct: v.previous_week_completion_pct,
            current_week_completion_pct: v.current_week_completion_pct,
            comparison_commentary: v.comparison_commentary,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct UpsertYearlyMetadataRequestDto {
    pub keyword_of_year: Option<String>,
    pub vision: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct YearlyMetadataResponseDto {
    pub year: i16,
    pub keyword_of_year: String,
    pub vision: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateYearlyMonthItemRequestDto {
    pub title: String,
    pub priority: Option<YearlyItemPriority>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertYearlyMonthSubtaskDto {
    pub id: Option<Uuid>,
    pub title: String,
    pub is_completed: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateYearlyMonthItemRequestDto {
    pub title: Option<String>,
    pub priority: Option<YearlyItemPriority>,
    pub is_completed: Option<bool>,
    pub subtasks: Option<Vec<UpsertYearlyMonthSubtaskDto>>,
}

#[derive(Debug, Serialize)]
pub struct YearlyMonthSubtaskResponseDto {
    pub id: Uuid,
    pub title: String,
    pub is_completed: bool,
    pub sort_order: i32,
}

impl From<YearlyMonthSubtask> for YearlyMonthSubtaskResponseDto {
    fn from(s: YearlyMonthSubtask) -> Self {
        Self {
            id: s.id,
            title: s.title,
            is_completed: s.is_completed,
            sort_order: s.sort_order,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct YearlyMonthItemResponseDto {
    pub id: Uuid,
    pub title: String,
    pub priority: YearlyItemPriority,
    pub is_completed: bool,
    pub progress_pct: f64,
    pub subtasks: Vec<YearlyMonthSubtaskResponseDto>,
}

impl From<YearlyMonthItemView> for YearlyMonthItemResponseDto {
    fn from(i: YearlyMonthItemView) -> Self {
        Self {
            id: i.id,
            title: i.title,
            priority: i.priority,
            is_completed: i.is_completed,
            progress_pct: i.progress_pct,
            subtasks: i
                .subtasks
                .into_iter()
                .map(YearlyMonthSubtaskResponseDto::from)
                .collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct YearlyGoalDeadlineDto {
    pub entity_type: DeadlineEntityType,
    pub goal_id: Uuid,
    pub step_id: Option<Uuid>,
    pub title: String,
    pub due_date: NaiveDate,
    pub is_overdue: bool,
    pub progress_pct: f64,
}

impl From<YearlyGoalDeadline> for YearlyGoalDeadlineDto {
    fn from(d: YearlyGoalDeadline) -> Self {
        Self {
            entity_type: d.entity_type,
            goal_id: d.goal_id,
            step_id: d.step_id,
            title: d.title,
            due_date: d.due_date,
            is_overdue: d.is_overdue,
            progress_pct: d.progress_pct,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct YearlyMonthBucketDto {
    pub month: i16,
    pub items: Vec<YearlyMonthItemResponseDto>,
    pub goal_deadlines: Vec<YearlyGoalDeadlineDto>,
}

impl From<YearlyMonthBucket> for YearlyMonthBucketDto {
    fn from(b: YearlyMonthBucket) -> Self {
        Self {
            month: b.month,
            items: b
                .items
                .into_iter()
                .map(YearlyMonthItemResponseDto::from)
                .collect(),
            goal_deadlines: b
                .goal_deadlines
                .into_iter()
                .map(YearlyGoalDeadlineDto::from)
                .collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct YearlyPlanResponseDto {
    pub year: i16,
    pub keyword_of_year: String,
    pub vision: String,
    pub annual_progress_pct: f64,
    pub months: Vec<YearlyMonthBucketDto>,
}

impl From<YearlyPlanView> for YearlyPlanResponseDto {
    fn from(v: YearlyPlanView) -> Self {
        Self {
            year: v.year,
            keyword_of_year: v.keyword_of_year,
            vision: v.vision,
            annual_progress_pct: v.annual_progress_pct,
            months: v
                .months
                .into_iter()
                .map(YearlyMonthBucketDto::from)
                .collect(),
        }
    }
}
