use chrono::{DateTime, Datelike, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;

pub const MAX_HABIT_NAME_LEN: usize = 120;
pub const MAX_HABIT_UNIT_LEN: usize = 30;
pub const MAX_BULK_LOG_ENTRIES: usize = 500;

/// Tracking format for a habit.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HabitType {
    Tick,
    Numeric,
}

impl HabitType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Tick => "tick",
            Self::Numeric => "numeric",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "tick" => Ok(Self::Tick),
            "numeric" => Ok(Self::Numeric),
            _ => Err(DomainError::single_field(
                "habit_type",
                "Loại thói quen không hợp lệ (chỉ hỗ trợ 'tick' hoặc 'numeric').",
            )),
        }
    }
}

/// Schedule pattern determining which calendar dates are scheduled for Fair Calculation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HabitScheduleType {
    Daily,
    WeeklyDays,
    EveryNDays,
}

impl HabitScheduleType {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Daily => "daily",
            Self::WeeklyDays => "weekly_days",
            Self::EveryNDays => "every_n_days",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "daily" => Ok(Self::Daily),
            "weekly_days" => Ok(Self::WeeklyDays),
            "every_n_days" => Ok(Self::EveryNDays),
            _ => Err(DomainError::single_field(
                "schedule_type",
                "Lịch lặp thói quen không hợp lệ (chỉ hỗ trợ 'daily', 'weekly_days' hoặc 'every_n_days').",
            )),
        }
    }
}

/// Threshold evaluation mode for numeric habits.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NumericTargetMode {
    Min,
    Max,
    Exact,
}

impl NumericTargetMode {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Min => "min",
            Self::Max => "max",
            Self::Exact => "exact",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "min" => Ok(Self::Min),
            "max" => Ok(Self::Max),
            "exact" => Ok(Self::Exact),
            _ => Err(DomainError::single_field(
                "target_mode",
                "Kiểu ngưỡng định lượng không hợp lệ (chỉ hỗ trợ 'min', 'max' hoặc 'exact').",
            )),
        }
    }
}

/// Persisted Habit entity.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Habit {
    pub id: Uuid,
    pub user_id: Uuid,
    pub name: String,
    pub habit_type: HabitType,
    pub schedule_type: HabitScheduleType,
    pub schedule_weekdays: Option<Vec<i16>>,
    pub schedule_interval_days: Option<i32>,
    pub start_date: NaiveDate,
    pub unit: Option<String>,
    pub target_mode: Option<NumericTargetMode>,
    pub target_value: Option<f64>,
    pub sort_order: i32,
    pub is_archived: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Persisted daily habit log entry.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HabitLog {
    pub id: Uuid,
    pub habit_id: Uuid,
    pub user_id: Uuid,
    pub log_date: NaiveDate,
    pub is_checked: Option<bool>,
    pub numeric_value: Option<f64>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Derived daily cell in the monthly habit matrix.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HabitLogCell {
    pub log_date: NaiveDate,
    pub is_scheduled: bool,
    pub is_checked: Option<bool>,
    pub numeric_value: Option<f64>,
    pub is_completed: bool,
}

/// Monthly fair-calculated stats and daily cells for a single habit.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HabitMonthItem {
    pub habit: Habit,
    pub logs: Vec<HabitLogCell>,
    pub fair_completion_pct: Option<f64>,
    pub scheduled_days: i32,
    pub completed_days: i32,
    pub longest_streak: i32,
    pub distance_to_target: Option<f64>,
    pub latest_numeric_value: Option<f64>,
}

/// Monthly aggregate KPI summary across all active habits.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HabitMonthSummary {
    pub overall_completion_pct: Option<f64>,
    pub longest_streak: i32,
    pub most_consistent_habit_name: Option<String>,
}

/// Full monthly payload for the Habit Tracker screen.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HabitMonthView {
    pub month: String,
    pub habits: Vec<HabitMonthItem>,
    pub summary: HabitMonthSummary,
}

/// Normalized schedule tuple returned by `validate_schedule`.
pub type ValidatedSchedule = (Option<Vec<i16>>, Option<i32>);

/// Normalized numeric target tuple returned by `validate_numeric_config`.
pub type ValidatedNumericConfig = (Option<String>, Option<NumericTargetMode>, Option<f64>);

pub fn validate_habit_name(raw: &str) -> Result<String, DomainError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len == 0 || len > MAX_HABIT_NAME_LEN {
        return Err(DomainError::single_field(
            "name",
            format!("Tên thói quen phải từ 1 đến {MAX_HABIT_NAME_LEN} ký tự."),
        ));
    }
    Ok(trimmed.to_string())
}

pub fn validate_schedule(
    schedule_type: HabitScheduleType,
    weekdays: Option<Vec<i16>>,
    interval_days: Option<i32>,
) -> Result<ValidatedSchedule, DomainError> {
    match schedule_type {
        HabitScheduleType::Daily => Ok((None, None)),
        HabitScheduleType::WeeklyDays => {
            let mut days = weekdays.unwrap_or_default();
            if days.is_empty() {
                return Err(DomainError::single_field(
                    "schedule_weekdays",
                    "Vui lòng chọn ít nhất một thứ trong tuần.",
                ));
            }
            if days.iter().any(|&d| !(1..=7).contains(&d)) {
                return Err(DomainError::single_field(
                    "schedule_weekdays",
                    "Thứ trong tuần phải nằm trong khoảng từ 1 (Thứ 2) đến 7 (Chủ nhật).",
                ));
            }
            days.sort_unstable();
            days.dedup();
            Ok((Some(days), None))
        }
        HabitScheduleType::EveryNDays => {
            let Some(n) = interval_days else {
                return Err(DomainError::single_field(
                    "schedule_interval_days",
                    "Vui lòng nhập chu kỳ lặp (số ngày ≥ 1).",
                ));
            };
            if !(1..=365).contains(&n) {
                return Err(DomainError::single_field(
                    "schedule_interval_days",
                    "Chu kỳ lặp phải từ 1 đến 365 ngày.",
                ));
            }
            Ok((None, Some(n)))
        }
    }
}

pub fn validate_numeric_config(
    habit_type: HabitType,
    unit: Option<String>,
    target_mode: Option<NumericTargetMode>,
    target_value: Option<f64>,
) -> Result<ValidatedNumericConfig, DomainError> {
    match habit_type {
        HabitType::Tick => Ok((None, None, None)),
        HabitType::Numeric => {
            let clean_unit = match unit {
                Some(raw) => {
                    let trimmed = raw.trim();
                    if trimmed.chars().count() > MAX_HABIT_UNIT_LEN {
                        return Err(DomainError::single_field(
                            "unit",
                            format!("Đơn vị đo không được vượt quá {MAX_HABIT_UNIT_LEN} ký tự."),
                        ));
                    }
                    if trimmed.is_empty() {
                        None
                    } else {
                        Some(trimmed.to_string())
                    }
                }
                None => None,
            };

            let Some(mode) = target_mode else {
                return Err(DomainError::single_field(
                    "target_mode",
                    "Thói quen định lượng cần chọn kiểu mục tiêu (Tối thiểu, Tối đa hoặc Con số đích).",
                ));
            };

            let Some(val) = target_value else {
                return Err(DomainError::single_field(
                    "target_value",
                    "Thói quen định lượng cần nhập giá trị mục tiêu hợp lệ.",
                ));
            };
            if !val.is_finite() {
                return Err(DomainError::single_field(
                    "target_value",
                    "Giá trị mục tiêu phải là một số hữu hạn hợp lệ.",
                ));
            }

            Ok((clean_unit, Some(mode), Some(val)))
        }
    }
}

/// Parses `YYYY-MM` into `(year, month, first_day, last_day)`.
pub fn parse_year_month(raw: &str) -> Result<(i32, u32, NaiveDate, NaiveDate), DomainError> {
    let trimmed = raw.trim();
    let parts: Vec<&str> = trimmed.split('-').collect();
    if parts.len() != 2 || parts[0].len() != 4 || parts[1].len() != 2 {
        return Err(DomainError::single_field(
            "month",
            "Tháng không hợp lệ. Vui lòng dùng định dạng YYYY-MM (ví dụ: 2026-12).",
        ));
    }

    let year: i32 = parts[0].parse().map_err(|_| {
        DomainError::single_field("month", "Năm không hợp lệ trong tham số month.")
    })?;
    let month: u32 = parts[1].parse().map_err(|_| {
        DomainError::single_field("month", "Tháng phải nằm trong khoảng 01 đến 12.")
    })?;

    if !(2000..=2100).contains(&year) || !(1..=12).contains(&month) {
        return Err(DomainError::single_field(
            "month",
            "Tháng phải nằm trong khoảng năm 2000–2100 và tháng 01–12.",
        ));
    }

    let first_day = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or_else(|| DomainError::single_field("month", "Ngày đầu tháng không hợp lệ."))?;
    let last_day = last_day_of_month(year, month)
        .ok_or_else(|| DomainError::single_field("month", "Ngày cuối tháng không hợp lệ."))?;

    Ok((year, month, first_day, last_day))
}

pub fn last_day_of_month(year: i32, month: u32) -> Option<NaiveDate> {
    let (next_year, next_month) = if month == 12 {
        (year + 1, 1)
    } else {
        (year, month + 1)
    };
    NaiveDate::from_ymd_opt(next_year, next_month, 1)?.pred_opt()
}

/// Determines whether `habit` is scheduled on `date` for Fair Calculation.
/// Days before `habit.start_date` are always unscheduled.
pub fn is_habit_scheduled_on(habit: &Habit, date: NaiveDate) -> bool {
    if date < habit.start_date {
        return false;
    }

    match habit.schedule_type {
        HabitScheduleType::Daily => true,
        HabitScheduleType::WeeklyDays => {
            let iso_weekday = date.weekday().number_from_monday() as i16;
            habit
                .schedule_weekdays
                .as_ref()
                .is_some_and(|days| days.contains(&iso_weekday))
        }
        HabitScheduleType::EveryNDays => {
            let Some(interval) = habit.schedule_interval_days else {
                return false;
            };
            if interval < 1 {
                return false;
            }
            let diff = (date - habit.start_date).num_days();
            diff >= 0 && diff % i64::from(interval) == 0
        }
    }
}

/// Evaluates whether a single day's log satisfies the habit's completion rule.
pub fn is_habit_day_completed(habit: &Habit, log: Option<&HabitLog>) -> bool {
    let Some(entry) = log else {
        return false;
    };

    match habit.habit_type {
        HabitType::Tick => entry.is_checked == Some(true),
        HabitType::Numeric => {
            let Some(value) = entry.numeric_value else {
                return false;
            };
            if !value.is_finite() {
                return false;
            }
            match (habit.target_mode, habit.target_value) {
                (Some(NumericTargetMode::Min), Some(target)) => value >= target,
                (Some(NumericTargetMode::Max), Some(target)) => value <= target,
                // Exact target: logging any valid finite measurement on a scheduled day
                // counts toward fair completion rate & streak; progress is shown via distance_to_target.
                (Some(NumericTargetMode::Exact), Some(_)) => true,
                _ => false,
            }
        }
    }
}

/// Fair completion percentage excluding unscheduled days from the denominator.
/// Returns `None` safely when `scheduled_days == 0`.
pub fn calculate_fair_completion_pct(scheduled_days: i32, completed_days: i32) -> Option<f64> {
    if scheduled_days <= 0 {
        return None;
    }
    let ratio = (f64::from(completed_days) / f64::from(scheduled_days)) * 100.0;
    Some((ratio * 10.0).round() / 10.0)
}

/// Computes the longest consecutive streak across scheduled days only.
/// Unscheduled days are skipped without breaking an active streak.
pub fn calculate_longest_streak(cells: &[HabitLogCell]) -> i32 {
    let mut best = 0_i32;
    let mut current = 0_i32;

    for cell in cells {
        if !cell.is_scheduled {
            continue;
        }
        if cell.is_completed {
            current += 1;
            if current > best {
                best = current;
            }
        } else {
            current = 0;
        }
    }

    best
}

/// Computes the latest logged numeric value and distance to target for a numeric habit.
/// - `exact`: `abs(latest - target)`
/// - `min`: `max(0, target - latest)`
/// - `max`: `max(0, latest - target)`
pub fn calculate_numeric_progress(habit: &Habit, cells: &[HabitLogCell]) -> (Option<f64>, Option<f64>) {
    if habit.habit_type != HabitType::Numeric {
        return (None, None);
    }

    let latest = cells
        .iter()
        .rev()
        .find_map(|cell| cell.numeric_value.filter(|v| v.is_finite()));

    let Some(latest_val) = latest else {
        return (None, None);
    };

    let Some(target) = habit.target_value else {
        return (Some(latest_val), None);
    };

    let raw_distance = match habit.target_mode {
        Some(NumericTargetMode::Exact) => (latest_val - target).abs(),
        Some(NumericTargetMode::Min) => (target - latest_val).max(0.0),
        Some(NumericTargetMode::Max) => (latest_val - target).max(0.0),
        None => return (Some(latest_val), None),
    };

    let rounded = (raw_distance * 100.0).round() / 100.0;
    (Some(latest_val), Some(rounded))
}

/// Picks the most consistent habit in the month (highest fair completion %, then most completed days,
/// then longest streak). Requires at least 1 scheduled and 1 completed day.
pub fn select_most_consistent_habit(items: &[HabitMonthItem]) -> Option<String> {
    items
        .iter()
        .filter(|item| item.scheduled_days > 0 && item.completed_days > 0)
        .max_by(|a, b| {
            let pct_a = a.fair_completion_pct.unwrap_or(0.0);
            let pct_b = b.fair_completion_pct.unwrap_or(0.0);
            pct_a
                .total_cmp(&pct_b)
                .then_with(|| a.completed_days.cmp(&b.completed_days))
                .then_with(|| a.longest_streak.cmp(&b.longest_streak))
                .then_with(|| b.habit.sort_order.cmp(&a.habit.sort_order))
        })
        .map(|item| item.habit.name.clone())
}
