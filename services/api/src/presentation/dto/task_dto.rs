use chrono::{NaiveDate, NaiveTime};
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;
use crate::domain::task::{
    MovedBacklogTask, RecurrenceRule, RecurrenceRuleType, Subtask, Task, TaskPriority,
    TodayReorderGroup, TodayView,
};

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

pub fn parse_optional_time(
    raw: Option<&str>,
    field_name: &'static str,
) -> Result<Option<NaiveTime>, DomainError> {
    let Some(s) = raw.map(str::trim).filter(|v| !v.is_empty()) else {
        return Ok(None);
    };
    NaiveTime::parse_from_str(s, "%H:%M")
        .or_else(|_| NaiveTime::parse_from_str(s, "%H:%M:%S"))
        .map(Some)
        .map_err(|_| {
            DomainError::single_field(
                field_name,
                "Định dạng giờ không hợp lệ (cần theo dạng HH:MM, ví dụ: 09:30)",
            )
        })
}

pub fn format_optional_time(time: Option<NaiveTime>) -> Option<String> {
    time.map(|t| t.format("%H:%M").to_string())
}

#[derive(Debug, Deserialize)]
pub struct TodayQuery {
    pub date: NaiveDate,
}

#[derive(Debug, Default, Deserialize)]
pub struct PaginationQuery {
    pub limit: Option<u32>,
    pub offset: Option<u32>,
}

#[derive(Debug, Deserialize)]
pub struct RecurrenceRuleInputDto {
    pub rule_type: RecurrenceRuleType,
    pub weekdays: Option<Vec<i16>>,
    pub day_of_month: Option<i16>,
    pub nth_week: Option<i16>,
    pub nth_weekday: Option<i16>,
    pub interval_days: Option<i32>,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTaskRequestDto {
    pub id: Option<Uuid>,
    pub title: String,
    pub scheduled_date: NaiveDate,
    pub due_time: Option<String>,
    pub priority: Option<TaskPriority>,
    pub reminder_minutes: Option<i16>,
    pub recurrence: Option<RecurrenceRuleInputDto>,
    pub subtasks: Option<Vec<String>>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTaskRequestDto {
    pub title: Option<String>,
    pub scheduled_date: Option<NaiveDate>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub due_time: Option<Option<String>>,
    pub priority: Option<TaskPriority>,
    pub is_completed: Option<bool>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub reminder_minutes: Option<Option<i16>>,
}

#[derive(Debug, Deserialize)]
pub struct ReorderTasksRequestDto {
    pub scheduled_date: NaiveDate,
    pub group: TodayReorderGroup,
    pub ordered_task_ids: Vec<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct RolloverBacklogRequestDto {
    pub target_date: NaiveDate,
}

#[derive(Debug, Serialize)]
pub struct MovedBacklogTaskDto {
    pub task_id: Uuid,
    pub previous_date: NaiveDate,
}

#[derive(Debug, Serialize)]
pub struct RolloverBacklogResponseDto {
    pub moved_tasks: Vec<MovedBacklogTaskDto>,
}

impl From<MovedBacklogTask> for MovedBacklogTaskDto {
    fn from(m: MovedBacklogTask) -> Self {
        Self {
            task_id: m.task_id,
            previous_date: m.previous_date,
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateSubtaskRequestDto {
    pub title: String,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSubtaskRequestDto {
    pub title: Option<String>,
    pub is_completed: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateRecurrenceRuleRequestDto {
    pub rule_type: Option<RecurrenceRuleType>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub weekdays: Option<Option<Vec<i16>>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub day_of_month: Option<Option<i16>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub nth_week: Option<Option<i16>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub nth_weekday: Option<Option<i16>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub interval_days: Option<Option<i32>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub end_date: Option<Option<NaiveDate>>,
    pub template_title: Option<String>,
    pub template_priority: Option<TaskPriority>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub template_due_time: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub template_reminder_minutes: Option<Option<i16>>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertDailyNoteRequestDto {
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct DailyNoteResponseDto {
    pub note_date: NaiveDate,
    pub content: String,
}

#[derive(Debug, Serialize)]
pub struct SubtaskResponseDto {
    pub id: Uuid,
    pub title: String,
    pub is_completed: bool,
    pub sort_order: i32,
}

impl From<Subtask> for SubtaskResponseDto {
    fn from(s: Subtask) -> Self {
        Self {
            id: s.id,
            title: s.title,
            is_completed: s.is_completed,
            sort_order: s.sort_order,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TaskResponseDto {
    pub id: Uuid,
    pub title: String,
    pub scheduled_date: NaiveDate,
    pub due_time: Option<String>,
    pub priority: TaskPriority,
    pub manual_order: f64,
    pub is_completed: bool,
    pub reminder_minutes: Option<i16>,
    pub goal_step_id: Option<Uuid>,
    pub recurrence_rule_id: Option<Uuid>,
    pub subtasks: Vec<SubtaskResponseDto>,
}

impl From<Task> for TaskResponseDto {
    fn from(t: Task) -> Self {
        Self {
            id: t.id,
            title: t.title,
            scheduled_date: t.scheduled_date,
            due_time: format_optional_time(t.due_time),
            priority: t.priority,
            manual_order: t.manual_order,
            is_completed: t.is_completed,
            reminder_minutes: t.reminder_minutes,
            goal_step_id: t.goal_step_id,
            recurrence_rule_id: t.recurrence_rule_id,
            subtasks: t.subtasks.into_iter().map(SubtaskResponseDto::from).collect(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct TodayViewResponseDto {
    pub date: NaiveDate,
    pub up_next_task: Option<TaskResponseDto>,
    pub tasks: Vec<TaskResponseDto>,
    pub daily_note: String,
    pub overdue_backlog_count: i64,
    pub completion_pct: f64,
}

impl From<TodayView> for TodayViewResponseDto {
    fn from(v: TodayView) -> Self {
        Self {
            date: v.date,
            up_next_task: v.up_next_task.map(TaskResponseDto::from),
            tasks: v.tasks.into_iter().map(TaskResponseDto::from).collect(),
            daily_note: v.daily_note,
            overdue_backlog_count: v.overdue_backlog_count,
            completion_pct: v.completion_pct,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct RecurrenceRuleResponseDto {
    pub id: Uuid,
    pub rule_type: RecurrenceRuleType,
    pub weekdays: Option<Vec<i16>>,
    pub day_of_month: Option<i16>,
    pub nth_week: Option<i16>,
    pub nth_weekday: Option<i16>,
    pub interval_days: Option<i32>,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
    pub template_title: String,
    pub template_priority: TaskPriority,
    pub template_due_time: Option<String>,
    pub template_reminder_minutes: Option<i16>,
}

impl From<RecurrenceRule> for RecurrenceRuleResponseDto {
    fn from(r: RecurrenceRule) -> Self {
        Self {
            id: r.id,
            rule_type: r.rule_type,
            weekdays: r.weekdays,
            day_of_month: r.day_of_month,
            nth_week: r.nth_week,
            nth_weekday: r.nth_weekday,
            interval_days: r.interval_days,
            start_date: r.start_date,
            end_date: r.end_date,
            template_title: r.template_title,
            template_priority: r.template_priority,
            template_due_time: format_optional_time(r.template_due_time),
            template_reminder_minutes: r.template_reminder_minutes,
        }
    }
}
