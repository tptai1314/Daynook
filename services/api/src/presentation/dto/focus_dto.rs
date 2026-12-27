use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::domain::focus::{
    FocusChartPoint, FocusSessionResult, FocusSessionStatus, FocusStatsView, ForestStage,
    RecentFocusSession,
};

#[derive(Debug, Deserialize)]
pub struct CreateFocusSessionRequest {
    #[serde(default)]
    pub id: Option<Uuid>,
    #[serde(default)]
    pub task_id: Option<Uuid>,
    #[serde(default)]
    pub goal_id: Option<Uuid>,
    pub focus_date: NaiveDate,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub planned_seconds: i32,
    pub actual_seconds: i32,
    pub status: FocusSessionStatus,
    #[serde(default)]
    pub mark_linked_completed: bool,
}

#[derive(Debug, Deserialize)]
pub struct FocusStatsQuery {
    pub range: String,
    pub today: NaiveDate,
    #[serde(default)]
    pub tz: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct FocusSessionResultDto {
    pub session_id: Uuid,
    pub today_total_minutes: i32,
    pub daily_forest_stage: ForestStage,
}

impl From<FocusSessionResult> for FocusSessionResultDto {
    fn from(r: FocusSessionResult) -> Self {
        Self {
            session_id: r.session_id,
            today_total_minutes: r.today_total_minutes,
            daily_forest_stage: r.daily_forest_stage,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct FocusChartPointDto {
    pub label: String,
    pub minutes: i32,
    pub stage: ForestStage,
}

impl From<FocusChartPoint> for FocusChartPointDto {
    fn from(p: FocusChartPoint) -> Self {
        Self {
            label: p.label,
            minutes: p.minutes,
            stage: p.stage,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct RecentFocusSessionDto {
    pub id: Uuid,
    pub focus_date: NaiveDate,
    pub started_at: DateTime<Utc>,
    pub actual_seconds: i32,
    pub status: FocusSessionStatus,
    pub linked_title: Option<String>,
}

impl From<RecentFocusSession> for RecentFocusSessionDto {
    fn from(s: RecentFocusSession) -> Self {
        Self {
            id: s.id,
            focus_date: s.focus_date,
            started_at: s.started_at,
            actual_seconds: s.actual_seconds,
            status: s.status,
            linked_title: s.linked_title,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct FocusStatsResponse {
    pub today_total_minutes: i32,
    pub daily_forest_stage: ForestStage,
    pub focus_streak_days: i32,
    pub peak_hour_label: Option<String>,
    pub chart_series: Vec<FocusChartPointDto>,
    pub recent_sessions: Vec<RecentFocusSessionDto>,
}

impl From<FocusStatsView> for FocusStatsResponse {
    fn from(v: FocusStatsView) -> Self {
        Self {
            today_total_minutes: v.today_total_minutes,
            daily_forest_stage: v.daily_forest_stage,
            focus_streak_days: v.focus_streak_days,
            peak_hour_label: v.peak_hour_label,
            chart_series: v.chart_series.into_iter().map(Into::into).collect(),
            recent_sessions: v.recent_sessions.into_iter().map(Into::into).collect(),
        }
    }
}
