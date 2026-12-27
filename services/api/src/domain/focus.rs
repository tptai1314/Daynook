use std::collections::{HashMap, HashSet};

use chrono::{DateTime, Datelike, Duration, NaiveDate, Timelike, Utc};
use chrono_tz::Tz;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::error::DomainError;

pub const MIN_PLANNED_SECONDS: i32 = 60;
pub const MAX_PLANNED_SECONDS: i32 = 14_400; // 4 hours
pub const MIN_CREDITED_ACTUAL_SECONDS: i32 = 300; // 5-minute credit rule
pub const MAX_ACTUAL_SECONDS: i32 = 28_800; // 8 hours sanity bound

/// Outcome status of a recorded focus session.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusSessionStatus {
    Completed,
    StoppedPartial,
}

impl FocusSessionStatus {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::StoppedPartial => "stopped_partial",
        }
    }

    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "completed" => Ok(Self::Completed),
            "stopped_partial" => Ok(Self::StoppedPartial),
            _ => Err(DomainError::single_field(
                "status",
                "Trạng thái phiên tập trung không hợp lệ (chỉ hỗ trợ 'completed' hoặc 'stopped_partial').",
            )),
        }
    }
}

/// Daily 5-stage Forest growth classification based on accumulated focus minutes in a local day.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ForestStage {
    Seed,
    Sprout,
    Bloom,
    Fruit,
    Forest,
}

impl ForestStage {
    pub fn as_str(&self) -> &'static str {
        match self {
            Self::Seed => "seed",
            Self::Sprout => "sprout",
            Self::Bloom => "bloom",
            Self::Fruit => "fruit",
            Self::Forest => "forest",
        }
    }
}

/// Time range selector for Deep Focus analytics charts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FocusStatsRange {
    #[serde(rename = "7d")]
    Days7,
    #[serde(rename = "30d")]
    Days30,
    #[serde(rename = "12m")]
    Months12,
}

impl FocusStatsRange {
    pub fn parse(raw: &str) -> Result<Self, DomainError> {
        match raw.trim() {
            "7d" => Ok(Self::Days7),
            "30d" => Ok(Self::Days30),
            "12m" => Ok(Self::Months12),
            _ => Err(DomainError::single_field(
                "range",
                "Khung thời gian thống kê không hợp lệ (chỉ hỗ trợ '7d', '30d' hoặc '12m').",
            )),
        }
    }
}

/// Persisted Pomodoro focus session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusSession {
    pub id: Uuid,
    pub user_id: Uuid,
    pub task_id: Option<Uuid>,
    pub goal_id: Option<Uuid>,
    pub focus_date: NaiveDate,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub planned_seconds: i32,
    pub actual_seconds: i32,
    pub status: FocusSessionStatus,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub deleted_at: Option<DateTime<Utc>>,
}

/// Result returned immediately after recording a focus session.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusSessionResult {
    pub session_id: Uuid,
    pub today_total_minutes: i32,
    pub daily_forest_stage: ForestStage,
}

/// Single point in the 7d / 30d / 12m focus chart series.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusChartPoint {
    pub label: String,
    pub minutes: i32,
    pub stage: ForestStage,
}

/// Enriched session history row with linked task/goal title (loaded via single SQL JOIN).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RecentFocusSession {
    pub id: Uuid,
    pub focus_date: NaiveDate,
    pub started_at: DateTime<Utc>,
    pub actual_seconds: i32,
    pub status: FocusSessionStatus,
    pub linked_title: Option<String>,
}

/// Aggregated statistics payload for MOD-05 Deep Focus.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FocusStatsView {
    pub today_total_minutes: i32,
    pub daily_forest_stage: ForestStage,
    pub focus_streak_days: i32,
    pub peak_hour_label: Option<String>,
    pub chart_series: Vec<FocusChartPoint>,
    pub recent_sessions: Vec<RecentFocusSession>,
}

/// Classifies daily accumulated focus minutes into the 5-stage Forest model:
/// - `< 25` -> `Seed` (Hạt giống)
/// - `25 .. < 60` -> `Sprout` (Nảy mầm)
/// - `60 .. < 120` -> `Bloom` (Ra hoa)
/// - `120 .. < 240` -> `Fruit` (Kết trái)
/// - `>= 240` -> `Forest` (Khu rừng)
pub fn classify_forest_stage(total_minutes: i32) -> ForestStage {
    if total_minutes < 25 {
        ForestStage::Seed
    } else if total_minutes < 60 {
        ForestStage::Sprout
    } else if total_minutes < 120 {
        ForestStage::Bloom
    } else if total_minutes < 240 {
        ForestStage::Fruit
    } else {
        ForestStage::Forest
    }
}

/// Enforces all Pomodoro session invariants including the strict >= 5-minute credit rule.
pub fn validate_focus_session(
    planned_seconds: i32,
    actual_seconds: i32,
    started_at: DateTime<Utc>,
    ended_at: DateTime<Utc>,
) -> Result<(), DomainError> {
    if !(MIN_PLANNED_SECONDS..=MAX_PLANNED_SECONDS).contains(&planned_seconds) {
        return Err(DomainError::single_field(
            "planned_seconds",
            format!(
                "Thời lượng dự kiến phải từ {} đến {} giây.",
                MIN_PLANNED_SECONDS, MAX_PLANNED_SECONDS
            ),
        ));
    }

    if actual_seconds < MIN_CREDITED_ACTUAL_SECONDS {
        return Err(DomainError::single_field(
            "actual_seconds",
            "Phiên tập trung dưới 5 phút (300 giây) không được ghi nhận vào thành quả.",
        ));
    }

    if actual_seconds > MAX_ACTUAL_SECONDS {
        return Err(DomainError::single_field(
            "actual_seconds",
            "Thời lượng tập trung thực tế vượt quá giới hạn hợp lệ cho một phiên.",
        ));
    }

    if ended_at < started_at {
        return Err(DomainError::single_field(
            "ended_at",
            "Thời điểm kết thúc phiên không được nhỏ hơn thời điểm bắt đầu.",
        ));
    }

    Ok(())
}

/// Computes the active consecutive-day focus streak up to `today`.
/// If `today` has not been focused yet, checks starting from `today - 1` so an ongoing
/// multi-day streak stays visible until the end of the current day.
pub fn calculate_focus_streak(active_dates: &[NaiveDate], today: NaiveDate) -> i32 {
    if active_dates.is_empty() {
        return 0;
    }

    let date_set: HashSet<NaiveDate> = active_dates.iter().copied().collect();
    let mut cursor = if date_set.contains(&today) {
        today
    } else if let Some(yesterday) = today.pred_opt() {
        if date_set.contains(&yesterday) {
            yesterday
        } else {
            return 0;
        }
    } else {
        return 0;
    };

    let mut streak = 0_i32;
    while date_set.contains(&cursor) {
        streak += 1;
        match cursor.pred_opt() {
            Some(prev) => cursor = prev,
            None => break,
        }
    }

    streak
}

/// Identifies the 1-hour slot (e.g. `"09:00 - 10:00"`) with the highest accumulated focus seconds,
/// converted into the user's IANA timezone (defaults to UTC if unspecified or invalid).
pub fn calculate_peak_hour_label(
    sessions: &[FocusSession],
    timezone: Option<&str>,
) -> Option<String> {
    if sessions.is_empty() {
        return None;
    }

    let parsed_tz: Option<Tz> = timezone.and_then(|name| name.trim().parse::<Tz>().ok());
    let mut seconds_by_hour: [i64; 24] = [0; 24];

    for session in sessions {
        let hour = match parsed_tz {
            Some(tz) => session.started_at.with_timezone(&tz).hour() as usize,
            None => session.started_at.hour() as usize,
        };
        if hour < 24 {
            seconds_by_hour[hour] += i64::from(session.actual_seconds);
        }
    }

    let mut best_hour: Option<usize> = None;
    let mut best_seconds = 0_i64;
    for (hour, &secs) in seconds_by_hour.iter().enumerate() {
        if secs > best_seconds {
            best_seconds = secs;
            best_hour = Some(hour);
        }
    }

    best_hour.map(|h| {
        let next_h = (h + 1) % 24;
        format!("{h:02}:00 - {next_h:02}:00")
    })
}

/// Computes the inclusive `[start_date, end_date]` query window needed for `range` ending on `today`.
pub fn focus_range_bounds(range: FocusStatsRange, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    match range {
        FocusStatsRange::Days7 => (today - Duration::days(6), today),
        FocusStatsRange::Days30 => (today - Duration::days(29), today),
        FocusStatsRange::Months12 => {
            let (start_y, start_m) = shift_year_month(today.year(), today.month(), -11);
            let start_date =
                NaiveDate::from_ymd_opt(start_y, start_m, 1).unwrap_or(today - Duration::days(364));
            (start_date, today)
        }
    }
}

/// Aggregates focus sessions into chronological chart points for `7d`, `30d`, or `12m`.
pub fn build_focus_chart_series(
    range: FocusStatsRange,
    today: NaiveDate,
    sessions: &[FocusSession],
) -> Vec<FocusChartPoint> {
    match range {
        FocusStatsRange::Days7 | FocusStatsRange::Days30 => {
            let days = if range == FocusStatsRange::Days7 { 7 } else { 30 };
            let start = today - Duration::days(i64::from(days) - 1);

            let mut secs_by_date: HashMap<NaiveDate, i64> = HashMap::new();
            for s in sessions {
                if s.focus_date >= start && s.focus_date <= today {
                    *secs_by_date.entry(s.focus_date).or_insert(0) += i64::from(s.actual_seconds);
                }
            }

            let mut out = Vec::with_capacity(days as usize);
            for offset in 0..days {
                let dt = start + Duration::days(i64::from(offset));
                let mins = (secs_by_date.get(&dt).copied().unwrap_or(0) / 60) as i32;
                out.push(FocusChartPoint {
                    label: format!("{:02}/{:02}", dt.day(), dt.month()),
                    minutes: mins,
                    stage: classify_forest_stage(mins),
                });
            }
            out
        }
        FocusStatsRange::Months12 => {
            let mut secs_by_ym: HashMap<(i32, u32), i64> = HashMap::new();
            let mut daily_secs_by_ym: HashMap<(i32, u32), HashMap<NaiveDate, i64>> = HashMap::new();
            for s in sessions {
                let key = (s.focus_date.year(), s.focus_date.month());
                *secs_by_ym.entry(key).or_insert(0) += i64::from(s.actual_seconds);
                *daily_secs_by_ym
                    .entry(key)
                    .or_default()
                    .entry(s.focus_date)
                    .or_insert(0) += i64::from(s.actual_seconds);
            }

            let mut out = Vec::with_capacity(12);
            for back in (0..12_i32).rev() {
                let (y, m) = shift_year_month(today.year(), today.month(), -back);
                let total_mins = (secs_by_ym.get(&(y, m)).copied().unwrap_or(0) / 60) as i32;
                // Stage reflects the peak daily tree achieved in that month
                let best_day_mins = daily_secs_by_ym
                    .get(&(y, m))
                    .and_then(|days| days.values().copied().max())
                    .map_or(0, |secs| (secs / 60) as i32);

                out.push(FocusChartPoint {
                    label: format!("{m:02}/{y}"),
                    minutes: total_mins,
                    stage: classify_forest_stage(best_day_mins),
                });
            }
            out
        }
    }
}

fn shift_year_month(year: i32, month: u32, delta_months: i32) -> (i32, u32) {
    let total = year * 12 + (month as i32 - 1) + delta_months;
    let new_year = total.div_euclid(12);
    let new_month = (total.rem_euclid(12) + 1) as u32;
    (new_year, new_month)
}
