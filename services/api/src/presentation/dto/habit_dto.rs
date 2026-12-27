use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::habit::{
    Habit, HabitLogCell, HabitMonthItem, HabitMonthSummary, HabitMonthView, HabitScheduleType,
    HabitType, NumericTargetMode,
};

#[derive(Debug, Deserialize)]
pub struct HabitMonthQuery {
    pub month: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateHabitRequest {
    pub name: String,
    pub habit_type: HabitType,
    pub schedule_type: HabitScheduleType,
    #[serde(default)]
    pub schedule_weekdays: Option<Vec<i16>>,
    #[serde(default)]
    pub schedule_interval_days: Option<i32>,
    pub start_date: NaiveDate,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub target_mode: Option<NumericTargetMode>,
    #[serde(default)]
    pub target_value: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateHabitRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub schedule_type: Option<HabitScheduleType>,
    #[serde(default)]
    pub schedule_weekdays: Option<Vec<i16>>,
    #[serde(default)]
    pub schedule_interval_days: Option<i32>,
    #[serde(default)]
    pub start_date: Option<NaiveDate>,
    #[serde(default)]
    pub unit: Option<Option<String>>,
    #[serde(default)]
    pub target_mode: Option<NumericTargetMode>,
    #[serde(default)]
    pub target_value: Option<f64>,
    #[serde(default)]
    pub sort_order: Option<i32>,
    #[serde(default)]
    pub is_archived: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct BulkHabitLogEntryRequest {
    pub habit_id: Uuid,
    pub log_date: NaiveDate,
    #[serde(default)]
    pub is_checked: Option<bool>,
    #[serde(default)]
    pub numeric_value: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct BulkHabitLogsRequest {
    pub entries: Vec<BulkHabitLogEntryRequest>,
}

#[derive(Debug, Serialize)]
pub struct HabitDto {
    pub id: Uuid,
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
}

impl From<Habit> for HabitDto {
    fn from(h: Habit) -> Self {
        Self {
            id: h.id,
            name: h.name,
            habit_type: h.habit_type,
            schedule_type: h.schedule_type,
            schedule_weekdays: h.schedule_weekdays,
            schedule_interval_days: h.schedule_interval_days,
            start_date: h.start_date,
            unit: h.unit,
            target_mode: h.target_mode,
            target_value: h.target_value,
            sort_order: h.sort_order,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct HabitLogCellDto {
    pub log_date: NaiveDate,
    pub is_scheduled: bool,
    pub is_checked: Option<bool>,
    pub numeric_value: Option<f64>,
    pub is_completed: bool,
}

impl From<HabitLogCell> for HabitLogCellDto {
    fn from(c: HabitLogCell) -> Self {
        Self {
            log_date: c.log_date,
            is_scheduled: c.is_scheduled,
            is_checked: c.is_checked,
            numeric_value: c.numeric_value,
            is_completed: c.is_completed,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct HabitMonthItemDto {
    pub habit: HabitDto,
    pub logs: Vec<HabitLogCellDto>,
    pub fair_completion_pct: Option<f64>,
    pub scheduled_days: i32,
    pub completed_days: i32,
    pub longest_streak: i32,
    pub distance_to_target: Option<f64>,
    pub latest_numeric_value: Option<f64>,
}

impl From<HabitMonthItem> for HabitMonthItemDto {
    fn from(item: HabitMonthItem) -> Self {
        Self {
            habit: item.habit.into(),
            logs: item.logs.into_iter().map(Into::into).collect(),
            fair_completion_pct: item.fair_completion_pct,
            scheduled_days: item.scheduled_days,
            completed_days: item.completed_days,
            longest_streak: item.longest_streak,
            distance_to_target: item.distance_to_target,
            latest_numeric_value: item.latest_numeric_value,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct HabitMonthSummaryDto {
    pub overall_completion_pct: Option<f64>,
    pub longest_streak: i32,
    pub most_consistent_habit_name: Option<String>,
}

impl From<HabitMonthSummary> for HabitMonthSummaryDto {
    fn from(s: HabitMonthSummary) -> Self {
        Self {
            overall_completion_pct: s.overall_completion_pct,
            longest_streak: s.longest_streak,
            most_consistent_habit_name: s.most_consistent_habit_name,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct HabitMonthResponse {
    pub month: String,
    pub habits: Vec<HabitMonthItemDto>,
    pub summary: HabitMonthSummaryDto,
}

impl From<HabitMonthView> for HabitMonthResponse {
    fn from(v: HabitMonthView) -> Self {
        Self {
            month: v.month,
            habits: v.habits.into_iter().map(Into::into).collect(),
            summary: v.summary.into(),
        }
    }
}

#[derive(Debug, Serialize)]
pub struct BulkHabitLogsResponse {
    pub updated_count: usize,
}
