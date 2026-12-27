use chrono::NaiveDate;
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use crate::domain::goal::{
    DailyEffortPoint, GoalDetail, GoalStatus, GoalStep, LifeArea, LifeAreaBalance,
};
use crate::service::goal_service::LifeAreasOverview;

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
pub struct GoalsQuery {
    pub today: NaiveDate,
}

#[derive(Debug, Deserialize)]
pub struct CreateLifeAreaRequestDto {
    pub name: String,
    pub color_token: String,
    pub icon: String,
}

#[derive(Debug, Serialize)]
pub struct LifeAreaResponseDto {
    pub id: Uuid,
    pub name: String,
    pub color_token: String,
    pub icon: String,
    pub is_default: bool,
}

impl From<LifeArea> for LifeAreaResponseDto {
    fn from(a: LifeArea) -> Self {
        Self {
            id: a.id,
            name: a.name,
            color_token: a.color_token,
            icon: a.icon,
            is_default: a.is_default,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LifeAreaBalanceDto {
    pub life_area_id: Uuid,
    pub name: String,
    pub goal_count: i64,
    pub avg_progress_pct: f64,
}

impl From<LifeAreaBalance> for LifeAreaBalanceDto {
    fn from(b: LifeAreaBalance) -> Self {
        Self {
            life_area_id: b.life_area_id,
            name: b.name,
            goal_count: b.goal_count,
            avg_progress_pct: b.avg_progress_pct,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct LifeAreasOverviewResponseDto {
    pub areas: Vec<LifeAreaResponseDto>,
    pub balance: Vec<LifeAreaBalanceDto>,
}

impl From<LifeAreasOverview> for LifeAreasOverviewResponseDto {
    fn from(o: LifeAreasOverview) -> Self {
        Self {
            areas: o.areas.into_iter().map(LifeAreaResponseDto::from).collect(),
            balance: o
                .balance
                .into_iter()
                .map(LifeAreaBalanceDto::from)
                .collect(),
        }
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateGoalRequestDto {
    pub life_area_id: Uuid,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub start_date: NaiveDate,
    pub due_date: NaiveDate,
}

#[derive(Debug, Deserialize)]
pub struct UpdateGoalRequestDto {
    pub life_area_id: Option<Uuid>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub start_date: Option<NaiveDate>,
    pub due_date: Option<NaiveDate>,
    pub status: Option<GoalStatus>,
}

#[derive(Debug, Deserialize)]
pub struct CreateGoalStepRequestDto {
    pub title: String,
    pub due_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateGoalStepRequestDto {
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub due_date: Option<Option<NaiveDate>>,
    pub is_completed: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct PushStepToDayRequestDto {
    pub scheduled_date: NaiveDate,
}

#[derive(Debug, Serialize)]
pub struct GoalStepResponseDto {
    pub id: Uuid,
    pub goal_id: Uuid,
    pub title: String,
    pub due_date: Option<NaiveDate>,
    pub is_completed: bool,
    pub sort_order: i32,
    pub pushed_task_date: Option<NaiveDate>,
}

impl From<GoalStep> for GoalStepResponseDto {
    fn from(s: GoalStep) -> Self {
        Self {
            id: s.id,
            goal_id: s.goal_id,
            title: s.title,
            due_date: s.due_date,
            is_completed: s.is_completed,
            sort_order: s.sort_order,
            pushed_task_date: s.pushed_task_date,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct DailyEffortPointDto {
    pub date: NaiveDate,
    pub count: i32,
}

impl From<DailyEffortPoint> for DailyEffortPointDto {
    fn from(p: DailyEffortPoint) -> Self {
        Self {
            date: p.date,
            count: p.count,
        }
    }
}

#[derive(Debug, Serialize)]
pub struct GoalDetailResponseDto {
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
    pub steps: Vec<GoalStepResponseDto>,
    pub daily_effort_28d: Vec<DailyEffortPointDto>,
}

impl From<GoalDetail> for GoalDetailResponseDto {
    fn from(g: GoalDetail) -> Self {
        Self {
            id: g.id,
            life_area_id: g.life_area_id,
            title: g.title,
            description: g.description,
            start_date: g.start_date,
            due_date: g.due_date,
            status: g.status,
            progress_pct: g.progress_pct,
            elapsed_time_pct: g.elapsed_time_pct,
            is_behind_schedule: g.is_behind_schedule,
            is_overdue: g.is_overdue,
            steps: g.steps.into_iter().map(GoalStepResponseDto::from).collect(),
            daily_effort_28d: g
                .daily_effort_28d
                .into_iter()
                .map(DailyEffortPointDto::from)
                .collect(),
        }
    }
}
