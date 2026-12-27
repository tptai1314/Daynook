use std::collections::HashMap;

use chrono::{Datelike, Duration, NaiveDate};
use serde::{Deserialize, Serialize};

use crate::domain::error::DomainError;
use crate::domain::focus::FocusSession;
use crate::domain::goal::{Goal, LifeArea};
use crate::domain::habit::{
    calculate_fair_completion_pct, is_habit_day_completed, is_habit_scheduled_on, Habit, HabitLog,
};
use crate::domain::planning::{WeeklyDayNote, WeeklyPlan, YearlyMonthItem, YearlyPlan};
use crate::domain::task::Task;

/// Daily focus benchmark (120 minutes = 2h deep work) mapped to 100 points in the normalized composite score.
pub const DAILY_FOCUS_BENCHMARK_MINUTES: f64 = 120.0;

/// Supported analytics reporting timeframes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum AnalyticsRange {
    #[serde(rename = "4w")]
    Weeks4,
    #[serde(rename = "8w")]
    Weeks8,
    #[serde(rename = "12w")]
    Weeks12,
    #[serde(rename = "6m")]
    Months6,
    #[serde(rename = "1y")]
    Year1,
}

impl AnalyticsRange {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "4w" => Ok(Self::Weeks4),
            "8w" => Ok(Self::Weeks8),
            "12w" => Ok(Self::Weeks12),
            "6m" => Ok(Self::Months6),
            "1y" => Ok(Self::Year1),
            _ => Err(DomainError::single_field(
                "range",
                "Khung thời gian báo cáo không hợp lệ (chỉ hỗ trợ 4w, 8w, 12w, 6m, 1y).",
            )),
        }
    }

    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Weeks4 => "4w",
            Self::Weeks8 => "8w",
            Self::Weeks12 => "12w",
            Self::Months6 => "6m",
            Self::Year1 => "1y",
        }
    }

    pub fn window_days(&self) -> i64 {
        match self {
            Self::Weeks4 => 28,
            Self::Weeks8 => 56,
            Self::Weeks12 => 84,
            Self::Months6 => 180,
            Self::Year1 => 365,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PeriodWindow {
    pub start: NaiveDate,
    pub end: NaiveDate,
}

/// Computes `(current_period, previous_period)` non-overlapping windows of equal length ending on `today`.
pub fn analytics_period_windows(
    range: AnalyticsRange,
    today: NaiveDate,
) -> (PeriodWindow, PeriodWindow) {
    let days = range.window_days();
    let current = PeriodWindow {
        start: today - Duration::days(days - 1),
        end: today,
    };
    let prev_end = current.start - Duration::days(1);
    let previous = PeriodWindow {
        start: prev_end - Duration::days(days - 1),
        end: prev_end,
    };
    (current, previous)
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeriodMetrics {
    pub task_completion_pct: f64,
    pub tasks_completed: i32,
    pub habit_completion_pct: f64,
    pub total_focus_minutes: i32,
    pub composite_score: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PeriodDelta {
    pub tasks_pct_delta: f64,
    pub habits_pct_delta: f64,
    pub focus_minutes_delta_pct: f64,
    pub composite_score_delta: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WeekdayPerformance {
    pub weekday: i16,
    pub label: String,
    pub composite_score: f64,
    pub task_completion_pct: Option<f64>,
    pub habit_completion_pct: Option<f64>,
    pub avg_focus_minutes: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnalyticsOverview {
    pub range: AnalyticsRange,
    pub current_period: PeriodMetrics,
    pub previous_period: PeriodMetrics,
    pub delta_pct: PeriodDelta,
    pub weekday_performance: Vec<WeekdayPerformance>,
    pub best_weekday: Option<String>,
}

/// Raw dataset fetched from PostgreSQL for analytics computation.
#[derive(Debug, Clone, Default)]
pub struct AnalyticsDataset {
    pub tasks: Vec<Task>,
    pub habits: Vec<Habit>,
    pub habit_logs: Vec<HabitLog>,
    pub focus_sessions: Vec<FocusSession>,
}

/// Complete snapshot of all user entities for 6-sheet Excel `.xlsx` export.
#[derive(Debug, Clone, Default)]
pub struct ExportWorkbookSnapshot {
    pub tasks: Vec<Task>,
    pub life_areas: Vec<LifeArea>,
    pub goals: Vec<Goal>,
    pub habits: Vec<Habit>,
    pub habit_logs: Vec<HabitLog>,
    pub weekly_plans: Vec<WeeklyPlan>,
    pub weekly_day_notes: Vec<WeeklyDayNote>,
    pub yearly_plans: Vec<YearlyPlan>,
    pub yearly_month_items: Vec<YearlyMonthItem>,
    pub focus_sessions: Vec<FocusSession>,
}

fn round1(v: f64) -> f64 {
    (v * 10.0).round() / 10.0
}

/// Normalizes daily average focus minutes into a 0–100 score.
pub fn normalize_focus_score(avg_daily_minutes: f64) -> f64 {
    if avg_daily_minutes <= 0.0 || !avg_daily_minutes.is_finite() {
        return 0.0;
    }
    round1(((avg_daily_minutes / DAILY_FOCUS_BENCHMARK_MINUTES) * 100.0).min(100.0))
}

/// Computes a normalized 0–100 composite productivity score across whichever sources have data
/// (equal weights automatically rebalanced across active sources; returns 0.0 if all are None).
pub fn compute_rebalanced_composite_score(
    task_pct: Option<f64>,
    habit_pct: Option<f64>,
    focus_score: Option<f64>,
) -> f64 {
    let mut sum = 0.0;
    let mut count = 0_u32;

    if let Some(v) = task_pct.filter(|x| x.is_finite()) {
        sum += v.clamp(0.0, 100.0);
        count += 1;
    }
    if let Some(v) = habit_pct.filter(|x| x.is_finite()) {
        sum += v.clamp(0.0, 100.0);
        count += 1;
    }
    if let Some(v) = focus_score.filter(|x| x.is_finite()) {
        sum += v.clamp(0.0, 100.0);
        count += 1;
    }

    if count == 0 {
        return 0.0;
    }

    round1(sum / f64::from(count))
}

/// Computes aggregated metrics for a single inclusive period window.
pub fn compute_period_metrics(window: PeriodWindow, dataset: &AnalyticsDataset) -> PeriodMetrics {
    // 1. Tasks
    let mut tasks_total = 0_i32;
    let mut tasks_completed = 0_i32;
    for t in &dataset.tasks {
        if t.scheduled_date >= window.start && t.scheduled_date <= window.end {
            tasks_total += 1;
            if t.is_completed {
                tasks_completed += 1;
            }
        }
    }
    let task_pct_opt = if tasks_total > 0 {
        Some(round1((f64::from(tasks_completed) / f64::from(tasks_total)) * 100.0))
    } else {
        None
    };

    // 2. Habits (Fair Calculation excluding unscheduled days)
    let log_map: HashMap<(uuid::Uuid, NaiveDate), &HabitLog> = dataset
        .habit_logs
        .iter()
        .map(|l| ((l.habit_id, l.log_date), l))
        .collect();

    let mut habit_scheduled = 0_i32;
    let mut habit_completed = 0_i32;
    let mut cursor = window.start;
    while cursor <= window.end {
        for habit in &dataset.habits {
            if is_habit_scheduled_on(habit, cursor) {
                habit_scheduled += 1;
                let log = log_map.get(&(habit.id, cursor)).copied();
                if is_habit_day_completed(habit, log) {
                    habit_completed += 1;
                }
            }
        }
        cursor += Duration::days(1);
    }
    let habit_pct_opt = calculate_fair_completion_pct(habit_scheduled, habit_completed);

    // 3. Focus Sessions
    let mut total_focus_secs = 0_i64;
    let mut active_focus_days = 0_i32;
    let mut focus_secs_by_day: HashMap<NaiveDate, i64> = HashMap::new();
    for s in &dataset.focus_sessions {
        if s.focus_date >= window.start && s.focus_date <= window.end {
            total_focus_secs += i64::from(s.actual_seconds);
            *focus_secs_by_day.entry(s.focus_date).or_insert(0) += i64::from(s.actual_seconds);
        }
    }
    let total_focus_minutes = (total_focus_secs / 60) as i32;
    for &secs in focus_secs_by_day.values() {
        if secs > 0 {
            active_focus_days += 1;
        }
    }

    let window_day_count = ((window.end - window.start).num_days() + 1).max(1) as f64;
    let focus_score_opt = if active_focus_days > 0 {
        let avg_daily_mins = f64::from(total_focus_minutes) / window_day_count;
        Some(normalize_focus_score(avg_daily_mins))
    } else {
        None
    };

    let composite_score =
        compute_rebalanced_composite_score(task_pct_opt, habit_pct_opt, focus_score_opt);

    PeriodMetrics {
        task_completion_pct: task_pct_opt.unwrap_or(0.0),
        tasks_completed,
        habit_completion_pct: habit_pct_opt.unwrap_or(0.0),
        total_focus_minutes,
        composite_score,
    }
}

/// Computes period-over-period deltas (percentage-point deltas for rates/scores, relative % for minutes).
pub fn compute_period_delta(current: &PeriodMetrics, previous: &PeriodMetrics) -> PeriodDelta {
    let focus_minutes_delta_pct = if previous.total_focus_minutes == 0 {
        if current.total_focus_minutes > 0 {
            100.0
        } else {
            0.0
        }
    } else {
        round1(
            ((f64::from(current.total_focus_minutes - previous.total_focus_minutes))
                / f64::from(previous.total_focus_minutes))
                * 100.0,
        )
    };

    PeriodDelta {
        tasks_pct_delta: round1(current.task_completion_pct - previous.task_completion_pct),
        habits_pct_delta: round1(current.habit_completion_pct - previous.habit_completion_pct),
        focus_minutes_delta_pct,
        composite_score_delta: round1(current.composite_score - previous.composite_score),
    }
}

fn weekday_short_label(iso_weekday: i16) -> &'static str {
    match iso_weekday {
        1 => "T2",
        2 => "T3",
        3 => "T4",
        4 => "T5",
        5 => "T6",
        6 => "T7",
        _ => "CN",
    }
}

fn weekday_full_label(iso_weekday: i16) -> &'static str {
    match iso_weekday {
        1 => "Thứ 2",
        2 => "Thứ 3",
        3 => "Thứ 4",
        4 => "Thứ 5",
        5 => "Thứ 6",
        6 => "Thứ 7",
        _ => "Chủ nhật",
    }
}

/// Computes Mon–Sun (1..=7) normalized 0–100 composite performance breakdown and selects the best weekday.
pub fn compute_weekday_breakdown(
    window: PeriodWindow,
    dataset: &AnalyticsDataset,
) -> (Vec<WeekdayPerformance>, Option<String>) {
    let log_map: HashMap<(uuid::Uuid, NaiveDate), &HabitLog> = dataset
        .habit_logs
        .iter()
        .map(|l| ((l.habit_id, l.log_date), l))
        .collect();

    let mut day_occurrences = [0_i32; 7];
    let mut task_total = [0_i32; 7];
    let mut task_done = [0_i32; 7];
    let mut habit_sched = [0_i32; 7];
    let mut habit_done = [0_i32; 7];
    let mut focus_secs = [0_i64; 7];

    let mut cursor = window.start;
    while cursor <= window.end {
        let idx = (cursor.weekday().number_from_monday() - 1) as usize;
        day_occurrences[idx] += 1;

        for habit in &dataset.habits {
            if is_habit_scheduled_on(habit, cursor) {
                habit_sched[idx] += 1;
                let log = log_map.get(&(habit.id, cursor)).copied();
                if is_habit_day_completed(habit, log) {
                    habit_done[idx] += 1;
                }
            }
        }
        cursor += Duration::days(1);
    }

    for t in &dataset.tasks {
        if t.scheduled_date >= window.start && t.scheduled_date <= window.end {
            let idx = (t.scheduled_date.weekday().number_from_monday() - 1) as usize;
            task_total[idx] += 1;
            if t.is_completed {
                task_done[idx] += 1;
            }
        }
    }

    for s in &dataset.focus_sessions {
        if s.focus_date >= window.start && s.focus_date <= window.end {
            let idx = (s.focus_date.weekday().number_from_monday() - 1) as usize;
            focus_secs[idx] += i64::from(s.actual_seconds);
        }
    }

    let mut rows = Vec::with_capacity(7);
    let mut best: Option<(i16, f64)> = None;

    for idx in 0..7_usize {
        let weekday = (idx + 1) as i16;
        let occ = day_occurrences[idx].max(1);
        let t_pct = if task_total[idx] > 0 {
            Some(round1(
                (f64::from(task_done[idx]) / f64::from(task_total[idx])) * 100.0,
            ))
        } else {
            None
        };
        let h_pct = calculate_fair_completion_pct(habit_sched[idx], habit_done[idx]);
        let avg_focus_minutes = round1((focus_secs[idx] as f64 / 60.0) / f64::from(occ));
        let focus_score = if focus_secs[idx] > 0 {
            Some(normalize_focus_score(avg_focus_minutes))
        } else {
            None
        };

        let composite_score = compute_rebalanced_composite_score(t_pct, h_pct, focus_score);
        if composite_score > 0.0 {
            match best {
                Some((_, best_score)) if composite_score <= best_score => {}
                _ => best = Some((weekday, composite_score)),
            }
        }

        rows.push(WeekdayPerformance {
            weekday,
            label: weekday_short_label(weekday).to_string(),
            composite_score,
            task_completion_pct: t_pct,
            habit_completion_pct: h_pct,
            avg_focus_minutes,
        });
    }

    let best_weekday = best.map(|(w, _)| weekday_full_label(w).to_string());
    (rows, best_weekday)
}
