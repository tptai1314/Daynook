use std::cmp::Ordering;
use std::collections::BTreeMap;

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;

pub const MAX_TASK_TITLE_LEN: usize = 200;
pub const MAX_SUBTASKS_PER_TASK: usize = 100;
pub const MAX_DAILY_NOTE_LEN: usize = 10_000;
pub const ALLOWED_REMINDER_MINUTES: [i16; 4] = [5, 10, 15, 30];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TaskPriority {
    UrgentImportant,
    Normal,
}

impl TaskPriority {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::UrgentImportant => "urgent_important",
            Self::Normal => "normal",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "urgent_important" => Ok(Self::UrgentImportant),
            "normal" => Ok(Self::Normal),
            _ => Err(DomainError::single_field(
                "priority",
                "Mức ưu tiên không hợp lệ (chỉ hỗ trợ urgent_important hoặc normal)",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RecurrenceRuleType {
    WeeklyDays,
    MonthlyDay,
    MonthlyNthWeekday,
    EveryNDays,
}

impl RecurrenceRuleType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::WeeklyDays => "weekly_days",
            Self::MonthlyDay => "monthly_day",
            Self::MonthlyNthWeekday => "monthly_nth_weekday",
            Self::EveryNDays => "every_n_days",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw {
            "weekly_days" => Ok(Self::WeeklyDays),
            "monthly_day" => Ok(Self::MonthlyDay),
            "monthly_nth_weekday" => Ok(Self::MonthlyNthWeekday),
            "every_n_days" => Ok(Self::EveryNDays),
            _ => Err(DomainError::single_field(
                "rule_type",
                "Kiểu lặp lại không hợp lệ",
            )),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TodayReorderGroup {
    UrgentImportant,
    NormalUntimed,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Subtask {
    pub id: Uuid,
    pub task_id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub is_completed: bool,
    pub sort_order: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Task {
    pub id: Uuid,
    pub user_id: Uuid,
    pub title: String,
    pub scheduled_date: NaiveDate,
    pub due_time: Option<NaiveTime>,
    pub priority: TaskPriority,
    pub manual_order: f64,
    pub is_completed: bool,
    pub completed_at: Option<DateTime<Utc>>,
    pub reminder_minutes: Option<i16>,
    pub goal_step_id: Option<Uuid>,
    pub recurrence_rule_id: Option<Uuid>,
    pub occurrence_date: Option<NaiveDate>,
    pub subtasks: Vec<Subtask>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecurrenceRule {
    pub id: Uuid,
    pub user_id: Uuid,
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
    pub template_due_time: Option<NaiveTime>,
    pub template_reminder_minutes: Option<i16>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DailyNote {
    pub id: Uuid,
    pub user_id: Uuid,
    pub note_date: NaiveDate,
    pub content: String,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MovedBacklogTask {
    pub task_id: Uuid,
    pub previous_date: NaiveDate,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TodayView {
    pub date: NaiveDate,
    pub up_next_task: Option<Task>,
    pub tasks: Vec<Task>,
    pub daily_note: String,
    pub overdue_backlog_count: i64,
    pub completion_pct: f64,
}

/// Validates and trims a task or subtask title (1..=200 chars).
pub fn validate_title(raw: &str, field_name: &'static str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(DomainError::single_field(
            field_name,
            "Tiêu đề không được để trống",
        ));
    }
    if trimmed.chars().count() > MAX_TASK_TITLE_LEN {
        return Err(DomainError::single_field(
            field_name,
            "Tiêu đề không được vượt quá 200 ký tự",
        ));
    }
    Ok(trimmed.to_string())
}

/// Validates reminder lead minutes (must be None or one of 5, 10, 15, 30).
pub fn validate_reminder_minutes(minutes: Option<i16>) -> Result<Option<i16>, DomainError> {
    if let Some(m) = minutes {
        if !ALLOWED_REMINDER_MINUTES.contains(&m) {
            return Err(DomainError::single_field(
                "reminder_minutes",
                "Thời gian nhắc nhở chỉ hỗ trợ 5, 10, 15 hoặc 30 phút",
            ));
        }
    }
    Ok(minutes)
}

/// Validates daily note content length (<= 10,000 characters).
pub fn validate_daily_note_content(content: &str) -> Result<(), DomainError> {
    if content.chars().count() > MAX_DAILY_NOTE_LEN {
        return Err(DomainError::single_field(
            "content",
            "Ghi chú trong ngày không được vượt quá 10.000 ký tự",
        ));
    }
    Ok(())
}

/// Validates subtask count limit (<= 100 active subtasks per task).
pub fn validate_subtask_count(current_count: usize, adding: usize) -> Result<(), DomainError> {
    if current_count.saturating_add(adding) > MAX_SUBTASKS_PER_TASK {
        return Err(DomainError::single_field(
            "subtasks",
            "Mỗi công việc chỉ được chứa tối đa 100 việc con",
        ));
    }
    Ok(())
}

/// Validates recurrence rule parameters for all 4 supported rule types.
pub fn validate_recurrence_rule(rule: &RecurrenceRule) -> Result<(), DomainError> {
    let mut errors = BTreeMap::new();

    if let Err(DomainError::Validation { field_errors, .. }) =
        validate_title(&rule.template_title, "template_title")
    {
        errors.extend(field_errors);
    }

    if let Err(DomainError::Validation { field_errors, .. }) =
        validate_reminder_minutes(rule.template_reminder_minutes)
    {
        errors.extend(field_errors);
    }

    if let Some(end_date) = rule.end_date {
        if end_date < rule.start_date {
            errors.insert(
                "end_date".to_string(),
                "Ngày kết thúc lặp lại phải lớn hơn hoặc bằng ngày bắt đầu".to_string(),
            );
        }
    }

    match rule.rule_type {
        RecurrenceRuleType::WeeklyDays => match &rule.weekdays {
            Some(days) if !days.is_empty() && days.iter().all(|d| (1..=7).contains(d)) => {}
            _ => {
                errors.insert(
                    "weekdays".to_string(),
                    "Vui lòng chọn ít nhất một thứ hợp lệ trong tuần (T2=1 đến CN=7)".to_string(),
                );
            }
        },
        RecurrenceRuleType::MonthlyDay => match rule.day_of_month {
            Some(d) if (1..=31).contains(&d) => {}
            _ => {
                errors.insert(
                    "day_of_month".to_string(),
                    "Ngày trong tháng phải nằm trong khoảng từ 1 đến 31".to_string(),
                );
            }
        },
        RecurrenceRuleType::MonthlyNthWeekday => {
            if !rule.nth_week.is_some_and(|w| (1..=5).contains(&w)) {
                errors.insert(
                    "nth_week".to_string(),
                    "Tuần thứ trong tháng phải nằm trong khoảng 1 đến 5 (5 = lần cuối)".to_string(),
                );
            }
            if !rule.nth_weekday.is_some_and(|d| (1..=7).contains(&d)) {
                errors.insert(
                    "nth_weekday".to_string(),
                    "Thứ trong tuần phải nằm trong khoảng 1 đến 7".to_string(),
                );
            }
        }
        RecurrenceRuleType::EveryNDays => match rule.interval_days {
            Some(n) if n >= 1 => {}
            _ => {
                errors.insert(
                    "interval_days".to_string(),
                    "Chu kỳ cách quãng phải lớn hơn hoặc bằng 1 ngày".to_string(),
                );
            }
        },
    }

    if !errors.is_empty() {
        return Err(DomainError::validation(
            "Quy tắc lặp lại chưa hợp lệ. Vui lòng kiểm tra lại.",
            errors,
        ));
    }

    Ok(())
}

/// Evaluates whether a recurrence rule fires on a given calendar date.
/// Handles month-end clamping for `MonthlyDay` (days 29..=31 in shorter months)
/// and `nth_week == 5` (last weekday occurrence of the month) for `MonthlyNthWeekday`.
pub fn recurrence_matches_date(rule: &RecurrenceRule, date: NaiveDate) -> bool {
    if rule.deleted_at.is_some() || date < rule.start_date {
        return false;
    }
    if let Some(end_date) = rule.end_date {
        if date > end_date {
            return false;
        }
    }

    match rule.rule_type {
        RecurrenceRuleType::WeeklyDays => {
            let iso_day = i16::try_from(date.weekday().number_from_monday()).unwrap_or(0);
            rule.weekdays
                .as_ref()
                .is_some_and(|days| days.contains(&iso_day))
        }
        RecurrenceRuleType::MonthlyDay => {
            let Some(target_day) = rule.day_of_month else {
                return false;
            };
            let max_day = days_in_month(date.year(), date.month());
            let effective_day = u32::try_from(target_day).unwrap_or(1).min(max_day);
            date.day() == effective_day
        }
        RecurrenceRuleType::MonthlyNthWeekday => {
            let (Some(nth_week), Some(nth_weekday)) = (rule.nth_week, rule.nth_weekday) else {
                return false;
            };
            let iso_day = i16::try_from(date.weekday().number_from_monday()).unwrap_or(0);
            if iso_day != nth_weekday {
                return false;
            }
            if nth_week == 5 {
                // Last occurrence of this weekday in the month: adding 7 days leaves the month.
                let max_day = days_in_month(date.year(), date.month());
                date.day() + 7 > max_day
            } else {
                let occurrence_index = ((date.day() - 1) / 7) + 1;
                u32::try_from(nth_week).ok() == Some(occurrence_index)
            }
        }
        RecurrenceRuleType::EveryNDays => {
            let Some(interval) = rule.interval_days else {
                return false;
            };
            if interval < 1 {
                return false;
            }
            let diff_days = (date - rule.start_date).num_days();
            diff_days >= 0 && (diff_days % i64::from(interval) == 0)
        }
    }
}

/// Returns the number of calendar days in a given `(year, month)`.
pub fn days_in_month(year: i32, month: u32) -> u32 {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    let first_of_next = NaiveDate::from_ymd_opt(next_year, next_month, 1);
    let first_of_curr = NaiveDate::from_ymd_opt(year, month, 1);
    match (first_of_curr, first_of_next) {
        (Some(curr), Some(next)) => u32::try_from((next - curr).num_days()).unwrap_or(30),
        _ => 30,
    }
}

/// Determines the fixed Today smart-sort group rank:
/// 0 = Incomplete Urgent/Important (manual_order)
/// 1 = Incomplete Normal with due_time (due_time ASC)
/// 2 = Incomplete Normal untimed (manual_order)
/// 3 = Completed (Auto-sink at bottom)
pub fn task_group_rank(task: &Task) -> u8 {
    if task.is_completed {
        return 3;
    }
    if task.priority == TaskPriority::UrgentImportant {
        return 0;
    }
    if task.due_time.is_some() {
        return 1;
    }
    2
}

/// Checks whether a task is allowed to be reordered via 6-dot Drag & Drop in the specified group.
pub fn task_belongs_to_reorder_group(task: &Task, group: TodayReorderGroup) -> bool {
    if task.is_completed || task.deleted_at.is_some() {
        return false;
    }
    match group {
        TodayReorderGroup::UrgentImportant => task.priority == TaskPriority::UrgentImportant,
        TodayReorderGroup::NormalUntimed => {
            task.priority == TaskPriority::Normal && task.due_time.is_none()
        }
    }
}

/// Sorts Today tasks into the 4 smart groups in place.
pub fn smart_sort_today_tasks(tasks: &mut [Task]) {
    for task in tasks.iter_mut() {
        task.subtasks.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });
    }

    tasks.sort_by(|a, b| {
        let rank_a = task_group_rank(a);
        let rank_b = task_group_rank(b);
        if rank_a != rank_b {
            return rank_a.cmp(&rank_b);
        }

        match rank_a {
            // Timed incomplete tasks sorted strictly by due_time ASC, with deterministic tie-breakers
            1 => a
                .due_time
                .cmp(&b.due_time)
                .then_with(|| cmp_f64(a.manual_order, b.manual_order))
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id)),
            // Completed tasks (Auto-sink): most recently completed at top of completed group
            3 => b
                .completed_at
                .cmp(&a.completed_at)
                .then_with(|| cmp_f64(a.manual_order, b.manual_order))
                .then_with(|| a.id.cmp(&b.id)),
            // Urgent/Important & Normal untimed: manual 6-dot drag order
            _ => cmp_f64(a.manual_order, b.manual_order)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id)),
        }
    });
}

/// Selects the "Up Next" ("Việc kế tiếp") task:
/// picks the earliest incomplete timed task at or after `now_time` (if provided),
/// or falls back to the earliest incomplete timed task of the day.
pub fn select_up_next_task(tasks: &[Task], now_time: Option<NaiveTime>) -> Option<Task> {
    let mut timed_incomplete: Vec<&Task> = tasks
        .iter()
        .filter(|t| !t.is_completed && t.deleted_at.is_none() && t.due_time.is_some())
        .collect();

    if timed_incomplete.is_empty() {
        return None;
    }

    timed_incomplete.sort_by(|a, b| {
        a.due_time
            .cmp(&b.due_time)
            .then_with(|| cmp_f64(a.manual_order, b.manual_order))
            .then_with(|| a.id.cmp(&b.id))
    });

    if let Some(current) = now_time {
        if let Some(upcoming) = timed_incomplete
            .iter()
            .find(|t| t.due_time.is_some_and(|dt| dt >= current))
        {
            return Some((*upcoming).clone());
        }
    }

    timed_incomplete.first().map(|t| (*t).clone())
}

/// Computes daily completion percentage (0.0..=100.0, rounded to 1 decimal place).
pub fn calculate_completion_pct(tasks: &[Task]) -> f64 {
    let active: Vec<&Task> = tasks.iter().filter(|t| t.deleted_at.is_none()).collect();
    if active.is_empty() {
        return 0.0;
    }
    let completed = active.iter().filter(|t| t.is_completed).count();
    let pct = (completed as f64 / active.len() as f64) * 100.0;
    (pct * 10.0).round() / 10.0
}

/// Evaluates whether a parent task should auto-complete (100% subtasks done) or revert to incomplete.
/// Returns `None` when there are no active subtasks.
pub fn compute_parent_completion_from_subtasks(subtasks: &[Subtask]) -> Option<bool> {
    let active: Vec<&Subtask> = subtasks.iter().filter(|s| s.deleted_at.is_none()).collect();
    if active.is_empty() {
        return None;
    }
    Some(active.iter().all(|s| s.is_completed))
}

fn cmp_f64(a: f64, b: f64) -> Ordering {
    a.partial_cmp(&b).unwrap_or(Ordering::Equal)
}
