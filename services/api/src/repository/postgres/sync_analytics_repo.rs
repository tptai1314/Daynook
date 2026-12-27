use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use serde_json::{json, Map, Value};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::analytics::{AnalyticsDataset, ExportWorkbookSnapshot};
use crate::domain::error::DomainError;
use crate::domain::focus::{FocusSession, FocusSessionStatus};
use crate::domain::goal::{Goal, GoalStatus, GoalStep, LifeArea};
use crate::domain::habit::{Habit, HabitLog, HabitScheduleType, HabitType, NumericTargetMode};
use crate::domain::planning::{
    WeeklyDayNote, WeeklyPlan, YearlyItemPriority, YearlyMonthItem, YearlyMonthSubtask, YearlyPlan,
};
use crate::domain::sync::{
    merge_field_level, parse_field_timestamps, serialize_field_timestamps, FeedbackSubmission,
    NotificationStatus, SyncAction, SyncEntityChange, SyncOperationInput, SyncPullResult,
};
use crate::domain::task::{Subtask, Task, TaskPriority};
use crate::service::ports::{AnalyticsRepository, SupportRepository, SyncRepository};

pub struct PgSyncAnalyticsRepo {
    pool: PgPool,
}

impl PgSyncAnalyticsRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl AnalyticsRepository for PgSyncAnalyticsRepo {
    async fn fetch_analytics_dataset(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<AnalyticsDataset, DomainError> {
        let tasks_q = sqlx::query(
            r#"
            SELECT id, user_id, title, scheduled_date, due_time, priority, manual_order,
                   is_completed, completed_at, reminder_minutes, goal_step_id,
                   recurrence_rule_id, occurrence_date, created_at, updated_at, deleted_at
            FROM tasks
            WHERE user_id = $1 AND deleted_at IS NULL
              AND scheduled_date BETWEEN $2 AND $3
            ORDER BY scheduled_date ASC
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool);

        let habits_q = sqlx::query(
            r#"
            SELECT id, user_id, name, habit_type, schedule_type, schedule_weekdays,
                   schedule_interval_days, start_date, unit, target_mode, target_value,
                   sort_order, is_archived, created_at, updated_at, deleted_at
            FROM habits
            WHERE user_id = $1 AND deleted_at IS NULL AND is_archived = false
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let habit_logs_q = sqlx::query(
            r#"
            SELECT id, habit_id, user_id, log_date, is_checked, numeric_value,
                   created_at, updated_at, deleted_at
            FROM habit_logs
            WHERE user_id = $1 AND deleted_at IS NULL
              AND log_date BETWEEN $2 AND $3
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool);

        let focus_q = sqlx::query(
            r#"
            SELECT id, user_id, task_id, goal_id, focus_date, started_at, ended_at,
                   planned_seconds, actual_seconds, status, created_at, updated_at, deleted_at
            FROM focus_sessions
            WHERE user_id = $1 AND deleted_at IS NULL
              AND focus_date BETWEEN $2 AND $3
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool);

        let (task_rows, habit_rows, log_rows, focus_rows) =
            tokio::try_join!(tasks_q, habits_q, habit_logs_q, focus_q)
                .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải dữ liệu thống kê: {e}")))?;

        let tasks = task_rows
            .iter()
            .map(|r| map_task_basic(r, Vec::new()))
            .collect::<Result<Vec<_>, _>>()?;
        let habits = habit_rows
            .iter()
            .map(map_habit)
            .collect::<Result<Vec<_>, _>>()?;
        let habit_logs = log_rows
            .iter()
            .map(map_habit_log)
            .collect::<Result<Vec<_>, _>>()?;
        let focus_sessions = focus_rows
            .iter()
            .map(map_focus_session)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(AnalyticsDataset {
            tasks,
            habits,
            habit_logs,
            focus_sessions,
        })
    }

    async fn fetch_export_snapshot(
        &self,
        user_id: Uuid,
    ) -> Result<ExportWorkbookSnapshot, DomainError> {
        let tasks_q = sqlx::query(
            r#"
            SELECT id, user_id, title, scheduled_date, due_time, priority, manual_order,
                   is_completed, completed_at, reminder_minutes, goal_step_id,
                   recurrence_rule_id, occurrence_date, created_at, updated_at, deleted_at
            FROM tasks
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY scheduled_date DESC, manual_order ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let subtasks_q = sqlx::query(
            r#"
            SELECT id, task_id, user_id, title, is_completed, sort_order, created_at, updated_at, deleted_at
            FROM subtasks
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY sort_order ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let areas_q = sqlx::query(
            r#"
            SELECT id, user_id, name, color_token, icon, is_default, sort_order, created_at, updated_at, deleted_at
            FROM life_areas
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY sort_order ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let goals_q = sqlx::query(
            r#"
            SELECT id, user_id, life_area_id, title, description, start_date, due_date,
                   status, completed_at, created_at, updated_at, deleted_at
            FROM goals
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY due_date ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let steps_q = sqlx::query(
            r#"
            SELECT id, goal_id, user_id, title, due_date, is_completed, completed_at,
                   sort_order, created_at, updated_at, deleted_at
            FROM goal_steps
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY sort_order ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let habits_q = sqlx::query(
            r#"
            SELECT id, user_id, name, habit_type, schedule_type, schedule_weekdays,
                   schedule_interval_days, start_date, unit, target_mode, target_value,
                   sort_order, is_archived, created_at, updated_at, deleted_at
            FROM habits
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY sort_order ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let habit_logs_q = sqlx::query(
            r#"
            SELECT id, habit_id, user_id, log_date, is_checked, numeric_value,
                   created_at, updated_at, deleted_at
            FROM habit_logs
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY log_date DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let weekly_plans_q = sqlx::query(
            r#"
            SELECT id, user_id, week_start_date, weekly_note, created_at, updated_at, deleted_at
            FROM weekly_plans
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY week_start_date DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let weekly_day_notes_q = sqlx::query(
            r#"
            SELECT id, user_id, note_date, content, created_at, updated_at, deleted_at
            FROM weekly_day_notes
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY note_date DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let yearly_plans_q = sqlx::query(
            r#"
            SELECT id, user_id, year, keyword_of_year, vision, created_at, updated_at, deleted_at
            FROM yearly_plans
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY year DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let yearly_items_q = sqlx::query(
            r#"
            SELECT id, yearly_plan_id, user_id, month, title, priority, is_completed,
                   sort_order, created_at, updated_at, deleted_at
            FROM yearly_month_items
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY month ASC, sort_order ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let focus_q = sqlx::query(
            r#"
            SELECT id, user_id, task_id, goal_id, focus_date, started_at, ended_at,
                   planned_seconds, actual_seconds, status, created_at, updated_at, deleted_at
            FROM focus_sessions
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY started_at DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let (
            task_rows,
            subtask_rows,
            area_rows,
            goal_rows,
            step_rows,
            habit_rows,
            log_rows,
            weekly_rows,
            day_note_rows,
            yearly_rows,
            yearly_item_rows,
            focus_rows,
        ) = tokio::try_join!(
            tasks_q,
            subtasks_q,
            areas_q,
            goals_q,
            steps_q,
            habits_q,
            habit_logs_q,
            weekly_plans_q,
            weekly_day_notes_q,
            yearly_plans_q,
            yearly_items_q,
            focus_q
        )
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải dữ liệu xuất Excel: {e}")))?;

        let mut subs_by_task: HashMap<Uuid, Vec<Subtask>> = HashMap::new();
        for r in &subtask_rows {
            let sub = Subtask {
                id: get_col(r, "id")?,
                task_id: get_col(r, "task_id")?,
                user_id: get_col(r, "user_id")?,
                title: get_col(r, "title")?,
                is_completed: get_col(r, "is_completed")?,
                sort_order: get_col(r, "sort_order")?,
                created_at: get_col(r, "created_at")?,
                updated_at: get_col(r, "updated_at")?,
                deleted_at: get_col(r, "deleted_at")?,
            };
            subs_by_task.entry(sub.task_id).or_default().push(sub);
        }

        let tasks = task_rows
            .iter()
            .map(|r| {
                let tid: Uuid = get_col(r, "id")?;
                let subs = subs_by_task.remove(&tid).unwrap_or_default();
                map_task_basic(r, subs)
            })
            .collect::<Result<Vec<_>, _>>()?;

        let life_areas = area_rows
            .iter()
            .map(|r| {
                Ok(LifeArea {
                    id: get_col(r, "id")?,
                    user_id: get_col(r, "user_id")?,
                    name: get_col(r, "name")?,
                    color_token: get_col(r, "color_token")?,
                    icon: get_col(r, "icon")?,
                    is_default: get_col(r, "is_default")?,
                    sort_order: get_col(r, "sort_order")?,
                    created_at: get_col(r, "created_at")?,
                    updated_at: get_col(r, "updated_at")?,
                    deleted_at: get_col(r, "deleted_at")?,
                })
            })
            .collect::<Result<Vec<_>, DomainError>>()?;

        let mut steps_by_goal: HashMap<Uuid, Vec<GoalStep>> = HashMap::new();
        for r in &step_rows {
            let st = GoalStep {
                id: get_col(r, "id")?,
                goal_id: get_col(r, "goal_id")?,
                user_id: get_col(r, "user_id")?,
                title: get_col(r, "title")?,
                due_date: get_col(r, "due_date")?,
                is_completed: get_col(r, "is_completed")?,
                completed_at: get_col(r, "completed_at")?,
                sort_order: get_col(r, "sort_order")?,
                pushed_task_date: None,
                created_at: get_col(r, "created_at")?,
                updated_at: get_col(r, "updated_at")?,
                deleted_at: get_col(r, "deleted_at")?,
            };
            steps_by_goal.entry(st.goal_id).or_default().push(st);
        }

        let goals = goal_rows
            .iter()
            .map(|r| {
                let gid: Uuid = get_col(r, "id")?;
                let status_raw: String = get_col(r, "status")?;
                Ok(Goal {
                    id: gid,
                    user_id: get_col(r, "user_id")?,
                    life_area_id: get_col(r, "life_area_id")?,
                    title: get_col(r, "title")?,
                    description: get_col(r, "description")?,
                    start_date: get_col(r, "start_date")?,
                    due_date: get_col(r, "due_date")?,
                    status: GoalStatus::parse(&status_raw)?,
                    completed_at: get_col(r, "completed_at")?,
                    steps: steps_by_goal.remove(&gid).unwrap_or_default(),
                    created_at: get_col(r, "created_at")?,
                    updated_at: get_col(r, "updated_at")?,
                    deleted_at: get_col(r, "deleted_at")?,
                })
            })
            .collect::<Result<Vec<_>, DomainError>>()?;

        let habits = habit_rows
            .iter()
            .map(map_habit)
            .collect::<Result<Vec<_>, _>>()?;
        let habit_logs = log_rows
            .iter()
            .map(map_habit_log)
            .collect::<Result<Vec<_>, _>>()?;

        let weekly_plans = weekly_rows
            .iter()
            .map(|r| {
                Ok(WeeklyPlan {
                    id: get_col(r, "id")?,
                    user_id: get_col(r, "user_id")?,
                    week_start_date: get_col(r, "week_start_date")?,
                    weekly_note: get_col(r, "weekly_note")?,
                    updated_at: get_col(r, "updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, DomainError>>()?;

        let weekly_day_notes = day_note_rows
            .iter()
            .map(|r| {
                Ok(WeeklyDayNote {
                    id: get_col(r, "id")?,
                    user_id: get_col(r, "user_id")?,
                    note_date: get_col(r, "note_date")?,
                    content: get_col(r, "content")?,
                    updated_at: get_col(r, "updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, DomainError>>()?;

        let yearly_plans = yearly_rows
            .iter()
            .map(|r| {
                Ok(YearlyPlan {
                    id: get_col(r, "id")?,
                    user_id: get_col(r, "user_id")?,
                    year: get_col(r, "year")?,
                    keyword_of_year: get_col(r, "keyword_of_year")?,
                    vision: get_col(r, "vision")?,
                    updated_at: get_col(r, "updated_at")?,
                })
            })
            .collect::<Result<Vec<_>, DomainError>>()?;

        let yearly_month_items = yearly_item_rows
            .iter()
            .map(|r| {
                let prio_raw: String = get_col(r, "priority")?;
                Ok(YearlyMonthItem {
                    id: get_col(r, "id")?,
                    yearly_plan_id: get_col(r, "yearly_plan_id")?,
                    user_id: get_col(r, "user_id")?,
                    month: get_col(r, "month")?,
                    title: get_col(r, "title")?,
                    priority: YearlyItemPriority::parse(&prio_raw)?,
                    is_completed: get_col(r, "is_completed")?,
                    sort_order: get_col(r, "sort_order")?,
                    subtasks: Vec::<YearlyMonthSubtask>::new(),
                    created_at: get_col(r, "created_at")?,
                    updated_at: get_col(r, "updated_at")?,
                    deleted_at: get_col(r, "deleted_at")?,
                })
            })
            .collect::<Result<Vec<_>, DomainError>>()?;

        let focus_sessions = focus_rows
            .iter()
            .map(map_focus_session)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(ExportWorkbookSnapshot {
            tasks,
            life_areas,
            goals,
            habits,
            habit_logs,
            weekly_plans,
            weekly_day_notes,
            yearly_plans,
            yearly_month_items,
            focus_sessions,
        })
    }
}

#[async_trait]
impl SyncRepository for PgSyncAnalyticsRepo {
    async fn has_processed_op(&self, user_id: Uuid, op_id: Uuid) -> Result<bool, DomainError> {
        let found: Option<Uuid> = sqlx::query_scalar(
            "SELECT op_id FROM sync_operations WHERE op_id = $1 AND user_id = $2",
        )
        .bind(op_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi kiểm tra sync_operations: {e}")))?;

        Ok(found.is_some())
    }

    async fn apply_field_level_operation(
        &self,
        user_id: Uuid,
        op: &SyncOperationInput,
        now: DateTime<Utc>,
    ) -> Result<Option<SyncEntityChange>, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("Không thể mở transaction sync: {e}")))?;

        let change = match op.entity_type.as_str() {
            "task" => apply_task_sync(&mut tx, user_id, op, now).await?,
            "daily_note" => apply_daily_note_sync(&mut tx, user_id, op, now).await?,
            "weekly_day_note" => apply_weekly_day_note_sync(&mut tx, user_id, op, now).await?,
            _ => None,
        };

        let seq = change.as_ref().map_or(0, |c| c.sync_seq);
        sqlx::query(
            r#"
            INSERT INTO sync_operations (op_id, user_id, entity_type, entity_id, processed_at, sync_seq)
            VALUES ($1, $2, $3, $4, $5, $6)
            ON CONFLICT (op_id) DO NOTHING
            "#,
        )
        .bind(op.op_id)
        .bind(user_id)
        .bind(&op.entity_type)
        .bind(op.entity_id)
        .bind(now)
        .bind(seq)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi ghi sync_operations: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi commit transaction sync: {e}")))?;

        Ok(change)
    }

    async fn get_latest_sync_seq(&self, user_id: Uuid) -> Result<i64, DomainError> {
        let seq: i64 = sqlx::query_scalar(
            r#"
            SELECT GREATEST(
                COALESCE((SELECT MAX(sync_seq) FROM tasks WHERE user_id = $1), 0),
                COALESCE((SELECT MAX(sync_seq) FROM daily_notes WHERE user_id = $1), 0),
                COALESCE((SELECT MAX(sync_seq) FROM weekly_day_notes WHERE user_id = $1), 0),
                COALESCE((SELECT MAX(sync_seq) FROM goals WHERE user_id = $1), 0),
                COALESCE((SELECT MAX(sync_seq) FROM habits WHERE user_id = $1), 0),
                COALESCE((SELECT MAX(sync_seq) FROM habit_logs WHERE user_id = $1), 0),
                COALESCE((SELECT MAX(sync_seq) FROM focus_sessions WHERE user_id = $1), 0)
            )::BIGINT
            "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi lấy sync_seq mới nhất: {e}")))?;

        Ok(seq)
    }

    async fn pull_changes_since(
        &self,
        user_id: Uuid,
        since_seq: i64,
        limit: i64,
    ) -> Result<SyncPullResult, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT entity_type, entity_id, sync_seq, deleted, payload
            FROM (
                SELECT 'task'::TEXT AS entity_type,
                       id AS entity_id,
                       sync_seq,
                       (deleted_at IS NOT NULL) AS deleted,
                       jsonb_build_object(
                           'id', id,
                           'title', title,
                           'scheduled_date', scheduled_date,
                           'priority', priority,
                           'is_completed', is_completed,
                           'updated_at', updated_at
                       ) AS payload
                FROM tasks
                WHERE user_id = $1 AND sync_seq > $2

                UNION ALL

                SELECT 'daily_note'::TEXT AS entity_type,
                       id AS entity_id,
                       sync_seq,
                       (deleted_at IS NOT NULL) AS deleted,
                       jsonb_build_object(
                           'id', id,
                           'note_date', note_date,
                           'content', content,
                           'updated_at', updated_at
                       ) AS payload
                FROM daily_notes
                WHERE user_id = $1 AND sync_seq > $2

                UNION ALL

                SELECT 'weekly_day_note'::TEXT AS entity_type,
                       id AS entity_id,
                       sync_seq,
                       (deleted_at IS NOT NULL) AS deleted,
                       jsonb_build_object(
                           'id', id,
                           'note_date', note_date,
                           'content', content,
                           'updated_at', updated_at
                       ) AS payload
                FROM weekly_day_notes
                WHERE user_id = $1 AND sync_seq > $2
            ) AS combined
            ORDER BY sync_seq ASC
            LIMIT $3
            "#,
        )
        .bind(user_id)
        .bind(since_seq)
        .bind(limit.clamp(1, 500))
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải thay đổi đồng bộ: {e}")))?;

        let mut changes = Vec::with_capacity(rows.len());
        let mut max_seq = since_seq;
        for row in &rows {
            let seq: i64 = get_col(row, "sync_seq")?;
            if seq > max_seq {
                max_seq = seq;
            }
            changes.push(SyncEntityChange {
                entity_type: get_col(row, "entity_type")?,
                entity_id: get_col(row, "entity_id")?,
                sync_seq: seq,
                deleted: get_col(row, "deleted")?,
                payload: get_col(row, "payload")?,
            });
        }

        let latest_seq = self.get_latest_sync_seq(user_id).await?.max(max_seq);

        Ok(SyncPullResult {
            latest_seq,
            changes,
        })
    }
}

#[async_trait]
impl SupportRepository for PgSyncAnalyticsRepo {
    async fn create_feedback(
        &self,
        submission: &FeedbackSubmission,
    ) -> Result<FeedbackSubmission, DomainError> {
        sqlx::query(
            r#"
            INSERT INTO feedback_submissions (
                id, user_id, category, subject, message, client_context,
                notification_status, created_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(submission.id)
        .bind(submission.user_id)
        .bind(submission.category.as_str())
        .bind(&submission.subject)
        .bind(&submission.message)
        .bind(&submission.client_context)
        .bind(submission.notification_status.as_str())
        .bind(submission.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi lưu góp ý/báo lỗi: {e}")))?;

        Ok(submission.clone())
    }

    async fn update_feedback_notification_status(
        &self,
        submission_id: Uuid,
        status: NotificationStatus,
    ) -> Result<(), DomainError> {
        sqlx::query(
            "UPDATE feedback_submissions SET notification_status = $2 WHERE id = $1",
        )
        .bind(submission_id)
        .bind(status.as_str())
        .execute(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("Lỗi cập nhật trạng thái thông báo góp ý: {e}"))
        })?;
        Ok(())
    }
}

async fn apply_task_sync(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    op: &SyncOperationInput,
    now: DateTime<Utc>,
) -> Result<Option<SyncEntityChange>, DomainError> {
    let existing = sqlx::query(
        r#"
        SELECT id, title, scheduled_date, due_time, priority, is_completed,
               deleted_at, field_timestamps
        FROM tasks
        WHERE id = $1 AND user_id = $2
        "#,
    )
    .bind(op.entity_id)
    .bind(user_id)
    .fetch_optional(&mut **tx)
    .await
    .map_err(|e| DomainError::Infrastructure(format!("Lỗi đọc task đồng bộ: {e}")))?;

    if op.action == SyncAction::Delete {
        let Some(_) = existing else {
            return Ok(None);
        };
        let seq: i64 = sqlx::query_scalar(
            r#"
            UPDATE tasks
            SET deleted_at = $3, updated_at = $3, sync_seq = nextval('global_sync_seq')
            WHERE id = $1 AND user_id = $2
            RETURNING sync_seq
            "#,
        )
        .bind(op.entity_id)
        .bind(user_id)
        .bind(now)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi xóa mềm task đồng bộ: {e}")))?;

        return Ok(Some(SyncEntityChange {
            entity_type: "task".to_string(),
            entity_id: op.entity_id,
            sync_seq: seq,
            deleted: true,
            payload: json!({ "id": op.entity_id }),
        }));
    }

    if let Some(row) = existing {
        let cur_title: String = get_col(&row, "title")?;
        let cur_date: NaiveDate = get_col(&row, "scheduled_date")?;
        let cur_time: Option<NaiveTime> = get_col(&row, "due_time")?;
        let cur_priority: String = get_col(&row, "priority")?;
        let cur_completed: bool = get_col(&row, "is_completed")?;
        let raw_ts: Value = get_col(&row, "field_timestamps")?;

        let mut existing_map = Map::new();
        existing_map.insert("title".into(), json!(cur_title));
        existing_map.insert("scheduled_date".into(), json!(cur_date.to_string()));
        existing_map.insert(
            "due_time".into(),
            cur_time
                .map(|t| json!(t.format("%H:%M").to_string()))
                .unwrap_or(Value::Null),
        );
        existing_map.insert("priority".into(), json!(cur_priority));
        existing_map.insert("is_completed".into(), json!(cur_completed));

        let ts_map = parse_field_timestamps(&raw_ts);
        let outcome = merge_field_level(
            &existing_map,
            &ts_map,
            &op.changed_fields,
            op.client_updated_at,
        );

        let next_title = outcome
            .merged_fields
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.chars().count() <= 200)
            .unwrap_or(&cur_title)
            .to_string();
        let next_date = outcome
            .merged_fields
            .get("scheduled_date")
            .and_then(Value::as_str)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .unwrap_or(cur_date);
        let next_priority = outcome
            .merged_fields
            .get("priority")
            .and_then(Value::as_str)
            .filter(|p| *p == "urgent_important" || *p == "normal")
            .unwrap_or(&cur_priority)
            .to_string();
        let next_completed = outcome
            .merged_fields
            .get("is_completed")
            .and_then(Value::as_bool)
            .unwrap_or(cur_completed);
        let next_ts_json = serialize_field_timestamps(&outcome.merged_timestamps);

        let seq: i64 = sqlx::query_scalar(
            r#"
            UPDATE tasks
            SET title = $3,
                scheduled_date = $4,
                priority = $5,
                is_completed = $6,
                completed_at = CASE WHEN $6 THEN COALESCE(completed_at, $7) ELSE NULL END,
                updated_at = $7,
                field_timestamps = $8,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $1 AND user_id = $2
            RETURNING sync_seq
            "#,
        )
        .bind(op.entity_id)
        .bind(user_id)
        .bind(&next_title)
        .bind(next_date)
        .bind(&next_priority)
        .bind(next_completed)
        .bind(now)
        .bind(next_ts_json)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi hợp nhất task đồng bộ: {e}")))?;

        Ok(Some(SyncEntityChange {
            entity_type: "task".to_string(),
            entity_id: op.entity_id,
            sync_seq: seq,
            deleted: false,
            payload: json!({
                "id": op.entity_id,
                "title": next_title,
                "scheduled_date": next_date,
                "priority": next_priority,
                "is_completed": next_completed,
            }),
        }))
    } else {
        // Insert new task created while offline
        let title = op
            .changed_fields
            .get("title")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty() && s.chars().count() <= 200)
            .ok_or_else(|| {
                DomainError::single_field("title", "Đầu việc đồng bộ mới cần có tiêu đề hợp lệ.")
            })?;
        let scheduled_date = op
            .changed_fields
            .get("scheduled_date")
            .and_then(Value::as_str)
            .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
            .unwrap_or_else(|| now.date_naive());
        let priority = op
            .changed_fields
            .get("priority")
            .and_then(Value::as_str)
            .filter(|p| *p == "urgent_important" || *p == "normal")
            .unwrap_or("normal");
        let is_completed = op
            .changed_fields
            .get("is_completed")
            .and_then(Value::as_bool)
            .unwrap_or(false);

        let mut ts_map = HashMap::new();
        for k in op.changed_fields.keys() {
            ts_map.insert(k.clone(), op.client_updated_at);
        }
        let ts_json = serialize_field_timestamps(&ts_map);

        let seq: i64 = sqlx::query_scalar(
            r#"
            INSERT INTO tasks (
                id, user_id, title, scheduled_date, priority, is_completed,
                completed_at, created_at, updated_at, field_timestamps
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $8, $9)
            RETURNING sync_seq
            "#,
        )
        .bind(op.entity_id)
        .bind(user_id)
        .bind(title)
        .bind(scheduled_date)
        .bind(priority)
        .bind(is_completed)
        .bind(if is_completed { Some(now) } else { None })
        .bind(now)
        .bind(ts_json)
        .fetch_one(&mut **tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi chèn task ngoại tuyến: {e}")))?;

        Ok(Some(SyncEntityChange {
            entity_type: "task".to_string(),
            entity_id: op.entity_id,
            sync_seq: seq,
            deleted: false,
            payload: json!({
                "id": op.entity_id,
                "title": title,
                "scheduled_date": scheduled_date,
                "priority": priority,
                "is_completed": is_completed,
            }),
        }))
    }
}

async fn apply_daily_note_sync(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    op: &SyncOperationInput,
    now: DateTime<Utc>,
) -> Result<Option<SyncEntityChange>, DomainError> {
    let note_date = op
        .changed_fields
        .get("note_date")
        .and_then(Value::as_str)
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| now.date_naive());
    let content = op
        .changed_fields
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(10_000)
        .collect::<String>();

    let seq: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO daily_notes (id, user_id, note_date, content, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $5)
        ON CONFLICT (user_id, note_date)
        DO UPDATE SET content = EXCLUDED.content,
                      updated_at = EXCLUDED.updated_at,
                      deleted_at = NULL,
                      sync_seq = nextval('global_sync_seq')
        RETURNING sync_seq
        "#,
    )
    .bind(op.entity_id)
    .bind(user_id)
    .bind(note_date)
    .bind(&content)
    .bind(now)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| DomainError::Infrastructure(format!("Lỗi đồng bộ ghi chú ngày: {e}")))?;

    Ok(Some(SyncEntityChange {
        entity_type: "daily_note".to_string(),
        entity_id: op.entity_id,
        sync_seq: seq,
        deleted: false,
        payload: json!({ "note_date": note_date, "content": content }),
    }))
}

async fn apply_weekly_day_note_sync(
    tx: &mut sqlx::Transaction<'_, sqlx::Postgres>,
    user_id: Uuid,
    op: &SyncOperationInput,
    now: DateTime<Utc>,
) -> Result<Option<SyncEntityChange>, DomainError> {
    let note_date = op
        .changed_fields
        .get("note_date")
        .and_then(Value::as_str)
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
        .unwrap_or_else(|| now.date_naive());
    let content = op
        .changed_fields
        .get("content")
        .and_then(Value::as_str)
        .unwrap_or("")
        .chars()
        .take(1_000)
        .collect::<String>();

    let seq: i64 = sqlx::query_scalar(
        r#"
        INSERT INTO weekly_day_notes (id, user_id, note_date, content, created_at, updated_at)
        VALUES ($1, $2, $3, $4, $5, $5)
        ON CONFLICT (user_id, note_date)
        DO UPDATE SET content = EXCLUDED.content,
                      updated_at = EXCLUDED.updated_at,
                      deleted_at = NULL,
                      sync_seq = nextval('global_sync_seq')
        RETURNING sync_seq
        "#,
    )
    .bind(op.entity_id)
    .bind(user_id)
    .bind(note_date)
    .bind(&content)
    .bind(now)
    .fetch_one(&mut **tx)
    .await
    .map_err(|e| DomainError::Infrastructure(format!("Lỗi đồng bộ ghi chú kế hoạch tuần: {e}")))?;

    Ok(Some(SyncEntityChange {
        entity_type: "weekly_day_note".to_string(),
        entity_id: op.entity_id,
        sync_seq: seq,
        deleted: false,
        payload: json!({ "note_date": note_date, "content": content }),
    }))
}

fn get_col<'r, T>(row: &'r sqlx::postgres::PgRow, col: &str) -> Result<T, DomainError>
where
    T: sqlx::Decode<'r, sqlx::Postgres> + sqlx::Type<sqlx::Postgres>,
{
    row.try_get(col)
        .map_err(|e| DomainError::Infrastructure(e.to_string()))
}

fn map_task_basic(row: &sqlx::postgres::PgRow, subtasks: Vec<Subtask>) -> Result<Task, DomainError> {
    let prio_raw: String = get_col(row, "priority")?;
    Ok(Task {
        id: get_col(row, "id")?,
        user_id: get_col(row, "user_id")?,
        title: get_col(row, "title")?,
        scheduled_date: get_col(row, "scheduled_date")?,
        due_time: get_col(row, "due_time")?,
        priority: TaskPriority::parse(&prio_raw)?,
        manual_order: get_col(row, "manual_order")?,
        is_completed: get_col(row, "is_completed")?,
        completed_at: get_col(row, "completed_at")?,
        reminder_minutes: get_col(row, "reminder_minutes")?,
        goal_step_id: get_col(row, "goal_step_id")?,
        recurrence_rule_id: get_col(row, "recurrence_rule_id")?,
        occurrence_date: get_col(row, "occurrence_date")?,
        subtasks,
        created_at: get_col(row, "created_at")?,
        updated_at: get_col(row, "updated_at")?,
        deleted_at: get_col(row, "deleted_at")?,
    })
}

fn map_habit(row: &sqlx::postgres::PgRow) -> Result<Habit, DomainError> {
    let ht: String = get_col(row, "habit_type")?;
    let st: String = get_col(row, "schedule_type")?;
    let tm: Option<String> = get_col(row, "target_mode")?;
    let target_mode = match tm {
        Some(raw) => Some(NumericTargetMode::parse(&raw)?),
        None => None,
    };
    Ok(Habit {
        id: get_col(row, "id")?,
        user_id: get_col(row, "user_id")?,
        name: get_col(row, "name")?,
        habit_type: HabitType::parse(&ht)?,
        schedule_type: HabitScheduleType::parse(&st)?,
        schedule_weekdays: get_col(row, "schedule_weekdays")?,
        schedule_interval_days: get_col(row, "schedule_interval_days")?,
        start_date: get_col(row, "start_date")?,
        unit: get_col(row, "unit")?,
        target_mode,
        target_value: get_col(row, "target_value")?,
        sort_order: get_col(row, "sort_order")?,
        is_archived: get_col(row, "is_archived")?,
        created_at: get_col(row, "created_at")?,
        updated_at: get_col(row, "updated_at")?,
        deleted_at: get_col(row, "deleted_at")?,
    })
}

fn map_habit_log(row: &sqlx::postgres::PgRow) -> Result<HabitLog, DomainError> {
    Ok(HabitLog {
        id: get_col(row, "id")?,
        habit_id: get_col(row, "habit_id")?,
        user_id: get_col(row, "user_id")?,
        log_date: get_col(row, "log_date")?,
        is_checked: get_col(row, "is_checked")?,
        numeric_value: get_col(row, "numeric_value")?,
        created_at: get_col(row, "created_at")?,
        updated_at: get_col(row, "updated_at")?,
        deleted_at: get_col(row, "deleted_at")?,
    })
}

fn map_focus_session(row: &sqlx::postgres::PgRow) -> Result<FocusSession, DomainError> {
    let st: String = get_col(row, "status")?;
    Ok(FocusSession {
        id: get_col(row, "id")?,
        user_id: get_col(row, "user_id")?,
        task_id: get_col(row, "task_id")?,
        goal_id: get_col(row, "goal_id")?,
        focus_date: get_col(row, "focus_date")?,
        started_at: get_col(row, "started_at")?,
        ended_at: get_col(row, "ended_at")?,
        planned_seconds: get_col(row, "planned_seconds")?,
        actual_seconds: get_col(row, "actual_seconds")?,
        status: FocusSessionStatus::parse(&st)?,
        created_at: get_col(row, "created_at")?,
        updated_at: get_col(row, "updated_at")?,
        deleted_at: get_col(row, "deleted_at")?,
    })
}
