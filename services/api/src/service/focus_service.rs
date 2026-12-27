use std::sync::Arc;

use chrono::{DateTime, Duration, NaiveDate, Utc};
use uuid::Uuid;

use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::focus::{
    build_focus_chart_series, calculate_focus_streak, calculate_peak_hour_label,
    classify_forest_stage, focus_range_bounds, validate_focus_session, FocusSession,
    FocusSessionResult, FocusSessionStatus, FocusStatsRange, FocusStatsView,
};
use crate::domain::goal::GoalStatus;
use crate::service::ports::{FocusRepository, GoalRepository, TaskRepository};

const RECENT_SESSIONS_LIMIT: i64 = 25;

#[derive(Debug, Clone)]
pub struct RecordFocusSessionInput {
    pub id: Option<Uuid>,
    pub task_id: Option<Uuid>,
    pub goal_id: Option<Uuid>,
    pub focus_date: NaiveDate,
    pub started_at: DateTime<Utc>,
    pub ended_at: DateTime<Utc>,
    pub planned_seconds: i32,
    pub actual_seconds: i32,
    pub status: FocusSessionStatus,
    pub mark_linked_completed: bool,
}

pub struct FocusService {
    focus_repo: Arc<dyn FocusRepository>,
    task_repo: Arc<dyn TaskRepository>,
    goal_repo: Arc<dyn GoalRepository>,
    clock: Arc<dyn Clock>,
}

impl FocusService {
    pub fn new(
        focus_repo: Arc<dyn FocusRepository>,
        task_repo: Arc<dyn TaskRepository>,
        goal_repo: Arc<dyn GoalRepository>,
    ) -> Self {
        Self::with_clock(focus_repo, task_repo, goal_repo, Arc::new(SystemClock))
    }

    pub fn with_clock(
        focus_repo: Arc<dyn FocusRepository>,
        task_repo: Arc<dyn TaskRepository>,
        goal_repo: Arc<dyn GoalRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            focus_repo,
            task_repo,
            goal_repo,
            clock,
        }
    }

    /// Records a completed or partial (>= 5-minute) focus session, optionally cascades
    /// completion to the linked Task (with 2-way Goal Step sync) or Goal, and returns
    /// the updated daily Forest stage.
    pub async fn record_session(
        &self,
        user_id: Uuid,
        input: RecordFocusSessionInput,
    ) -> Result<FocusSessionResult, DomainError> {
        validate_focus_session(
            input.planned_seconds,
            input.actual_seconds,
            input.started_at,
            input.ended_at,
        )?;

        // Enforce strict ownership for any attached task_id or goal_id
        let linked_task = match input.task_id {
            Some(tid) => {
                let task = self
                    .task_repo
                    .find_task_by_id(user_id, tid, false)
                    .await?
                    .ok_or_else(|| {
                        DomainError::NotFound(
                            "Không tìm thấy đầu việc đính kèm thuộc tài khoản của bạn.".to_string(),
                        )
                    })?;
                Some(task)
            }
            None => None,
        };

        let linked_goal = match input.goal_id {
            Some(gid) => {
                let goal = self
                    .goal_repo
                    .find_goal_by_id(user_id, gid)
                    .await?
                    .ok_or_else(|| {
                        DomainError::NotFound(
                            "Không tìm thấy mục tiêu đính kèm thuộc tài khoản của bạn.".to_string(),
                        )
                    })?;
                Some(goal)
            }
            None => None,
        };

        let now = self.clock.now_utc();
        let session_id = input.id.unwrap_or_else(Uuid::now_v7);
        let session = FocusSession {
            id: session_id,
            user_id,
            task_id: input.task_id,
            goal_id: input.goal_id,
            focus_date: input.focus_date,
            started_at: input.started_at,
            ended_at: input.ended_at,
            planned_seconds: input.planned_seconds,
            actual_seconds: input.actual_seconds,
            status: input.status,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let persisted = self.focus_repo.create_session(&session).await?;

        // Optional completion cascade ("Xong việc này chưa?")
        if input.mark_linked_completed {
            if let Some(mut task) = linked_task {
                if !task.is_completed {
                    task.is_completed = true;
                    task.completed_at = Some(now);
                    task.updated_at = now;
                    self.task_repo.update_task(&task).await?;
                    if let Some(step_id) = task.goal_step_id {
                        self.task_repo
                            .sync_goal_step_completion(user_id, step_id, true, Some(now), now)
                            .await?;
                    }
                }
            } else if let Some(mut goal) = linked_goal {
                if goal.status != GoalStatus::Completed {
                    goal.status = GoalStatus::Completed;
                    goal.completed_at = Some(now);
                    goal.updated_at = now;
                    self.goal_repo.update_goal(&goal).await?;
                }
            }
        }

        let today_seconds = self
            .focus_repo
            .sum_actual_seconds_for_date(user_id, input.focus_date)
            .await?;
        let today_total_minutes = (today_seconds / 60) as i32;
        let daily_forest_stage = classify_forest_stage(today_total_minutes);

        Ok(FocusSessionResult {
            session_id: persisted.id,
            today_total_minutes,
            daily_forest_stage,
        })
    }

    /// Returns today's 5-stage Forest status, active focus streak, peak productive hour,
    /// `7d`/`30d`/`12m` chart series, and recent session history.
    pub async fn get_stats(
        &self,
        user_id: Uuid,
        range: FocusStatsRange,
        today: NaiveDate,
        timezone: Option<&str>,
    ) -> Result<FocusStatsView, DomainError> {
        let (range_start, range_end) = focus_range_bounds(range, today);
        // Ensure peak-hour analysis has at least a 30-day window even when viewing 7d chart
        let query_start = range_start.min(today - Duration::days(29));

        let (today_seconds, sessions, active_dates, recent_sessions) = tokio::try_join!(
            self.focus_repo.sum_actual_seconds_for_date(user_id, today),
            self.focus_repo
                .list_sessions_in_range(user_id, query_start, range_end),
            self.focus_repo.list_active_focus_dates(user_id, today),
            self.focus_repo
                .list_recent_sessions_with_titles(user_id, RECENT_SESSIONS_LIMIT),
        )?;

        let today_total_minutes = (today_seconds / 60) as i32;
        let daily_forest_stage = classify_forest_stage(today_total_minutes);
        let focus_streak_days = calculate_focus_streak(&active_dates, today);
        let peak_hour_label = calculate_peak_hour_label(&sessions, timezone);
        let chart_series = build_focus_chart_series(range, today, &sessions);

        Ok(FocusStatsView {
            today_total_minutes,
            daily_forest_stage,
            focus_streak_days,
            peak_hour_label,
            chart_series,
            recent_sessions,
        })
    }
}
