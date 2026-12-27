use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::error::DomainError;
use crate::domain::pagination::{Page, PaginationParams};
use crate::domain::task::{
    DailyNote, MovedBacklogTask, RecurrenceRule, RecurrenceRuleType, Subtask, Task, TaskPriority,
};
use crate::service::ports::TaskRepository;

pub struct PgTaskRepo {
    pool: PgPool,
}

impl PgTaskRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }

    async fn load_subtasks_for_tasks(
        &self,
        user_id: Uuid,
        task_ids: &[Uuid],
    ) -> Result<HashMap<Uuid, Vec<Subtask>>, DomainError> {
        if task_ids.is_empty() {
            return Ok(HashMap::new());
        }

        let rows = sqlx::query(
            r#"
            SELECT id, task_id, user_id, title, is_completed, sort_order, created_at, updated_at, deleted_at
            FROM subtasks
            WHERE user_id = $1
              AND task_id = ANY($2)
              AND deleted_at IS NULL
            ORDER BY sort_order ASC, created_at ASC, id ASC
            "#,
        )
        .bind(user_id)
        .bind(task_ids)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("load_subtasks_for_tasks failed: {e}")))?;

        let mut grouped: HashMap<Uuid, Vec<Subtask>> = HashMap::new();
        for row in rows {
            let sub = map_subtask_row(&row)?;
            grouped.entry(sub.task_id).or_default().push(sub);
        }
        Ok(grouped)
    }
}

#[async_trait]
impl TaskRepository for PgTaskRepo {
    async fn list_tasks_for_date(
        &self,
        user_id: Uuid,
        scheduled_date: NaiveDate,
    ) -> Result<Vec<Task>, DomainError> {
        let tasks_fut = sqlx::query(
            r#"
            SELECT id, user_id, title, scheduled_date, due_time, priority, manual_order,
                   is_completed, completed_at, reminder_minutes, goal_step_id,
                   recurrence_rule_id, occurrence_date, created_at, updated_at, deleted_at
            FROM tasks
            WHERE user_id = $1
              AND scheduled_date = $2
              AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(scheduled_date)
        .fetch_all(&self.pool);

        let subtasks_fut = sqlx::query(
            r#"
            SELECT s.id, s.task_id, s.user_id, s.title, s.is_completed, s.sort_order,
                   s.created_at, s.updated_at, s.deleted_at
            FROM subtasks s
            INNER JOIN tasks t ON t.id = s.task_id
            WHERE s.user_id = $1
              AND t.user_id = $1
              AND t.scheduled_date = $2
              AND t.deleted_at IS NULL
              AND s.deleted_at IS NULL
            ORDER BY s.sort_order ASC, s.created_at ASC, s.id ASC
            "#,
        )
        .bind(user_id)
        .bind(scheduled_date)
        .fetch_all(&self.pool);

        let (task_rows, subtask_rows) = tokio::try_join!(tasks_fut, subtasks_fut)
            .map_err(|e| DomainError::Infrastructure(format!("list_tasks_for_date failed: {e}")))?;

        let mut subtasks_map: HashMap<Uuid, Vec<Subtask>> = HashMap::new();
        for row in &subtask_rows {
            let sub = map_subtask_row(row)?;
            subtasks_map.entry(sub.task_id).or_default().push(sub);
        }

        let mut tasks = Vec::with_capacity(task_rows.len());
        for row in &task_rows {
            let mut task = map_task_row(row)?;
            if let Some(subs) = subtasks_map.remove(&task.id) {
                task.subtasks = subs;
            }
            tasks.push(task);
        }

        Ok(tasks)
    }

    async fn list_tasks_in_date_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<Task>, DomainError> {
        let tasks_fut = sqlx::query(
            r#"
            SELECT id, user_id, title, scheduled_date, due_time, priority, manual_order,
                   is_completed, completed_at, reminder_minutes, goal_step_id,
                   recurrence_rule_id, occurrence_date, created_at, updated_at, deleted_at
            FROM tasks
            WHERE user_id = $1
              AND scheduled_date BETWEEN $2 AND $3
              AND deleted_at IS NULL
            ORDER BY scheduled_date ASC, manual_order ASC, id ASC
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool);

        let subtasks_fut = sqlx::query(
            r#"
            SELECT s.id, s.task_id, s.user_id, s.title, s.is_completed, s.sort_order,
                   s.created_at, s.updated_at, s.deleted_at
            FROM subtasks s
            INNER JOIN tasks t ON t.id = s.task_id
            WHERE s.user_id = $1
              AND t.user_id = $1
              AND t.scheduled_date BETWEEN $2 AND $3
              AND t.deleted_at IS NULL
              AND s.deleted_at IS NULL
            ORDER BY s.sort_order ASC, s.created_at ASC, s.id ASC
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool);

        let (task_rows, subtask_rows) = tokio::try_join!(tasks_fut, subtasks_fut).map_err(|e| {
            DomainError::Infrastructure(format!("list_tasks_in_date_range failed: {e}"))
        })?;

        let mut subtasks_map: HashMap<Uuid, Vec<Subtask>> = HashMap::new();
        for row in &subtask_rows {
            let sub = map_subtask_row(row)?;
            subtasks_map.entry(sub.task_id).or_default().push(sub);
        }

        let mut tasks = Vec::with_capacity(task_rows.len());
        for row in &task_rows {
            let mut task = map_task_row(row)?;
            if let Some(subs) = subtasks_map.remove(&task.id) {
                task.subtasks = subs;
            }
            tasks.push(task);
        }

        Ok(tasks)
    }

    async fn count_overdue_backlog(
        &self,
        user_id: Uuid,
        before_date: NaiveDate,
    ) -> Result<i64, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT COUNT(*) AS cnt
            FROM tasks
            WHERE user_id = $1
              AND scheduled_date < $2
              AND is_completed = false
              AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(before_date)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("count_overdue_backlog failed: {e}")))?;

        row.try_get("cnt")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))
    }

    async fn find_task_by_id(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        include_deleted: bool,
    ) -> Result<Option<Task>, DomainError> {
        let task_fut = sqlx::query(
            r#"
            SELECT id, user_id, title, scheduled_date, due_time, priority, manual_order,
                   is_completed, completed_at, reminder_minutes, goal_step_id,
                   recurrence_rule_id, occurrence_date, created_at, updated_at, deleted_at
            FROM tasks
            WHERE user_id = $1
              AND id = $2
              AND ($3 OR deleted_at IS NULL)
            "#,
        )
        .bind(user_id)
        .bind(task_id)
        .bind(include_deleted)
        .fetch_optional(&self.pool);

        let task_ids = [task_id];
        let subtasks_fut = self.load_subtasks_for_tasks(user_id, &task_ids);

        let (row_res, subtasks_map) = tokio::join!(task_fut, subtasks_fut);
        let row = row_res
            .map_err(|e| DomainError::Infrastructure(format!("find_task_by_id failed: {e}")))?;
        let Some(r) = row else {
            return Ok(None);
        };
        let mut task = map_task_row(&r)?;
        if let Some(subs) = subtasks_map?.remove(&task.id) {
            task.subtasks = subs;
        }
        Ok(Some(task))
    }

    async fn create_task(&self, task: &Task) -> Result<Task, DomainError> {
        // Fast single-round-trip path when no subtasks are attached (no BEGIN/COMMIT overhead).
        if task.subtasks.is_empty() {
            let insert_res = sqlx::query(
                r#"
                INSERT INTO tasks (
                    id, user_id, title, scheduled_date, due_time, priority, manual_order,
                    is_completed, completed_at, reminder_minutes, goal_step_id,
                    recurrence_rule_id, occurrence_date, created_at, updated_at, deleted_at,
                    sync_seq
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, nextval('global_sync_seq'))
                "#,
            )
            .bind(task.id)
            .bind(task.user_id)
            .bind(&task.title)
            .bind(task.scheduled_date)
            .bind(task.due_time)
            .bind(task.priority.as_str())
            .bind(task.manual_order)
            .bind(task.is_completed)
            .bind(task.completed_at)
            .bind(task.reminder_minutes)
            .bind(task.goal_step_id)
            .bind(task.recurrence_rule_id)
            .bind(task.occurrence_date)
            .bind(task.created_at)
            .bind(task.updated_at)
            .bind(task.deleted_at)
            .execute(&self.pool)
            .await;

            if let Err(err) = insert_res {
                if is_unique_violation(&err) {
                    if let Some(existing) =
                        self.find_task_by_id(task.user_id, task.id, false).await?
                    {
                        return Ok(existing);
                    }
                    return Err(DomainError::Conflict(
                        "Công việc này đã tồn tại".to_string(),
                    ));
                }
                return Err(DomainError::Infrastructure(format!(
                    "insert task failed: {err}"
                )));
            }

            return Ok(task.clone());
        }

        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin create_task tx: {e}")))?;

        let insert_res = sqlx::query(
            r#"
            INSERT INTO tasks (
                id, user_id, title, scheduled_date, due_time, priority, manual_order,
                is_completed, completed_at, reminder_minutes, goal_step_id,
                recurrence_rule_id, occurrence_date, created_at, updated_at, deleted_at,
                sync_seq
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, nextval('global_sync_seq'))
            "#,
        )
        .bind(task.id)
        .bind(task.user_id)
        .bind(&task.title)
        .bind(task.scheduled_date)
        .bind(task.due_time)
        .bind(task.priority.as_str())
        .bind(task.manual_order)
        .bind(task.is_completed)
        .bind(task.completed_at)
        .bind(task.reminder_minutes)
        .bind(task.goal_step_id)
        .bind(task.recurrence_rule_id)
        .bind(task.occurrence_date)
        .bind(task.created_at)
        .bind(task.updated_at)
        .bind(task.deleted_at)
        .execute(&mut *tx)
        .await;

        if let Err(err) = insert_res {
            let _ = tx.rollback().await;
            if is_unique_violation(&err) {
                if let Some(existing) = self.find_task_by_id(task.user_id, task.id, false).await? {
                    return Ok(existing);
                }
                return Err(DomainError::Conflict(
                    "Công việc này đã tồn tại".to_string(),
                ));
            }
            return Err(DomainError::Infrastructure(format!(
                "insert task failed: {err}"
            )));
        }

        for sub in &task.subtasks {
            sqlx::query(
                r#"
                INSERT INTO subtasks (
                    id, task_id, user_id, title, is_completed, sort_order,
                    created_at, updated_at, deleted_at, sync_seq
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, nextval('global_sync_seq'))
                "#,
            )
            .bind(sub.id)
            .bind(sub.task_id)
            .bind(sub.user_id)
            .bind(&sub.title)
            .bind(sub.is_completed)
            .bind(sub.sort_order)
            .bind(sub.created_at)
            .bind(sub.updated_at)
            .bind(sub.deleted_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("insert subtask failed: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit create_task tx: {e}")))?;

        Ok(task.clone())
    }

    async fn update_task(&self, task: &Task) -> Result<Task, DomainError> {
        sqlx::query(
            r#"
            UPDATE tasks
            SET title = $1,
                scheduled_date = $2,
                due_time = $3,
                priority = $4,
                manual_order = $5,
                is_completed = $6,
                completed_at = $7,
                reminder_minutes = $8,
                updated_at = $9,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $10 AND user_id = $11 AND deleted_at IS NULL
            "#,
        )
        .bind(&task.title)
        .bind(task.scheduled_date)
        .bind(task.due_time)
        .bind(task.priority.as_str())
        .bind(task.manual_order)
        .bind(task.is_completed)
        .bind(task.completed_at)
        .bind(task.reminder_minutes)
        .bind(task.updated_at)
        .bind(task.id)
        .bind(task.user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("update_task failed: {e}")))?;

        Ok(task.clone())
    }

    async fn soft_delete_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let res = sqlx::query(
            r#"
            UPDATE tasks
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $2 AND user_id = $3 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(task_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("soft_delete_task failed: {e}")))?;

        Ok(res.rows_affected() > 0)
    }

    async fn restore_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        restored_at: DateTime<Utc>,
    ) -> Result<Option<Task>, DomainError> {
        let res = sqlx::query(
            r#"
            UPDATE tasks
            SET deleted_at = NULL,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $2 AND user_id = $3
            "#,
        )
        .bind(restored_at)
        .bind(task_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("restore_task failed: {e}")))?;

        if res.rows_affected() == 0 {
            return Ok(None);
        }

        self.find_task_by_id(user_id, task_id, false).await
    }

    async fn update_task_orders(
        &self,
        user_id: Uuid,
        orders: &[(Uuid, f64)],
        updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin reorder tx: {e}")))?;

        for (task_id, order) in orders {
            sqlx::query(
                r#"
                UPDATE tasks
                SET manual_order = $1,
                    updated_at = $2,
                    sync_seq = nextval('global_sync_seq')
                WHERE id = $3 AND user_id = $4 AND deleted_at IS NULL
                "#,
            )
            .bind(*order)
            .bind(updated_at)
            .bind(*task_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("update_task_order failed: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit reorder tx: {e}")))?;

        Ok(())
    }

    async fn rollover_backlog(
        &self,
        user_id: Uuid,
        target_date: NaiveDate,
        updated_at: DateTime<Utc>,
    ) -> Result<Vec<MovedBacklogTask>, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin rollover tx: {e}")))?;

        let rows = sqlx::query(
            r#"
            SELECT id, scheduled_date
            FROM tasks
            WHERE user_id = $1
              AND scheduled_date < $2
              AND is_completed = false
              AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(target_date)
        .fetch_all(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("select backlog failed: {e}")))?;

        let mut moved = Vec::with_capacity(rows.len());
        let mut ids = Vec::with_capacity(rows.len());
        for row in rows {
            let task_id: Uuid = row
                .try_get("id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
            let previous_date: NaiveDate = row
                .try_get("scheduled_date")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
            ids.push(task_id);
            moved.push(MovedBacklogTask {
                task_id,
                previous_date,
            });
        }

        if !ids.is_empty() {
            sqlx::query(
                r#"
                UPDATE tasks
                SET scheduled_date = $1,
                    updated_at = $2,
                    sync_seq = nextval('global_sync_seq')
                WHERE user_id = $3 AND id = ANY($4)
                "#,
            )
            .bind(target_date)
            .bind(updated_at)
            .bind(user_id)
            .bind(&ids)
            .execute(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("rollover update failed: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit rollover tx: {e}")))?;

        Ok(moved)
    }

    async fn create_subtask(&self, subtask: &Subtask) -> Result<Subtask, DomainError> {
        sqlx::query(
            r#"
            INSERT INTO subtasks (
                id, task_id, user_id, title, is_completed, sort_order,
                created_at, updated_at, deleted_at, sync_seq
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, nextval('global_sync_seq'))
            "#,
        )
        .bind(subtask.id)
        .bind(subtask.task_id)
        .bind(subtask.user_id)
        .bind(&subtask.title)
        .bind(subtask.is_completed)
        .bind(subtask.sort_order)
        .bind(subtask.created_at)
        .bind(subtask.updated_at)
        .bind(subtask.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("create_subtask failed: {e}")))?;

        Ok(subtask.clone())
    }

    async fn update_subtask(&self, subtask: &Subtask) -> Result<Subtask, DomainError> {
        sqlx::query(
            r#"
            UPDATE subtasks
            SET title = $1,
                is_completed = $2,
                sort_order = $3,
                updated_at = $4,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $5 AND task_id = $6 AND user_id = $7 AND deleted_at IS NULL
            "#,
        )
        .bind(&subtask.title)
        .bind(subtask.is_completed)
        .bind(subtask.sort_order)
        .bind(subtask.updated_at)
        .bind(subtask.id)
        .bind(subtask.task_id)
        .bind(subtask.user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("update_subtask failed: {e}")))?;

        Ok(subtask.clone())
    }

    async fn soft_delete_subtask(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        subtask_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let res = sqlx::query(
            r#"
            UPDATE subtasks
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $2 AND task_id = $3 AND user_id = $4 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(subtask_id)
        .bind(task_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("soft_delete_subtask failed: {e}")))?;

        Ok(res.rows_affected() > 0)
    }

    async fn create_recurrence_rule(
        &self,
        rule: &RecurrenceRule,
    ) -> Result<RecurrenceRule, DomainError> {
        sqlx::query(
            r#"
            INSERT INTO recurrence_rules (
                id, user_id, rule_type, weekdays, day_of_month, nth_week, nth_weekday,
                interval_days, start_date, end_date, template_title, template_priority,
                template_due_time, template_reminder_minutes, created_at, updated_at, deleted_at,
                sync_seq
            )
            VALUES (
                $1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15, $16, $17,
                nextval('global_sync_seq')
            )
            "#,
        )
        .bind(rule.id)
        .bind(rule.user_id)
        .bind(rule.rule_type.as_str())
        .bind(&rule.weekdays)
        .bind(rule.day_of_month)
        .bind(rule.nth_week)
        .bind(rule.nth_weekday)
        .bind(rule.interval_days)
        .bind(rule.start_date)
        .bind(rule.end_date)
        .bind(&rule.template_title)
        .bind(rule.template_priority.as_str())
        .bind(rule.template_due_time)
        .bind(rule.template_reminder_minutes)
        .bind(rule.created_at)
        .bind(rule.updated_at)
        .bind(rule.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("create_recurrence_rule failed: {e}")))?;

        Ok(rule.clone())
    }

    async fn list_recurrence_rules(&self, user_id: Uuid) -> Result<Vec<RecurrenceRule>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, rule_type, weekdays, day_of_month, nth_week, nth_weekday,
                   interval_days, start_date, end_date, template_title, template_priority,
                   template_due_time, template_reminder_minutes, created_at, updated_at, deleted_at
            FROM recurrence_rules
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY created_at DESC, id DESC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("list_recurrence_rules failed: {e}")))?;

        rows.iter().map(map_recurrence_row).collect()
    }

    async fn list_recurrence_rules_paginated(
        &self,
        user_id: Uuid,
        pagination: PaginationParams,
    ) -> Result<Page<RecurrenceRule>, DomainError> {
        let count_fut = sqlx::query(
            r#"
            SELECT COUNT(*) AS cnt
            FROM recurrence_rules
            WHERE user_id = $1 AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .fetch_one(&self.pool);

        let rows_fut = sqlx::query(
            r#"
            SELECT id, user_id, rule_type, weekdays, day_of_month, nth_week, nth_weekday,
                   interval_days, start_date, end_date, template_title, template_priority,
                   template_due_time, template_reminder_minutes, created_at, updated_at, deleted_at
            FROM recurrence_rules
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY created_at DESC, id DESC
            LIMIT $2 OFFSET $3
            "#,
        )
        .bind(user_id)
        .bind(i64::from(pagination.limit))
        .bind(i64::from(pagination.offset))
        .fetch_all(&self.pool);

        let (count_row, rows) = tokio::try_join!(count_fut, rows_fut).map_err(|e| {
            DomainError::Infrastructure(format!("list_recurrence_rules_paginated failed: {e}"))
        })?;

        let total_i64: i64 = count_row
            .try_get("cnt")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
        let items = rows
            .iter()
            .map(map_recurrence_row)
            .collect::<Result<Vec<_>, _>>()?;

        Ok(Page {
            items,
            total: u64::try_from(total_i64.max(0)).unwrap_or(0),
            limit: pagination.limit,
            offset: pagination.offset,
        })
    }

    async fn find_recurrence_rule_by_id(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
    ) -> Result<Option<RecurrenceRule>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, rule_type, weekdays, day_of_month, nth_week, nth_weekday,
                   interval_days, start_date, end_date, template_title, template_priority,
                   template_due_time, template_reminder_minutes, created_at, updated_at, deleted_at
            FROM recurrence_rules
            WHERE user_id = $1 AND id = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(rule_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("find_recurrence_rule_by_id failed: {e}"))
        })?;

        row.as_ref().map(map_recurrence_row).transpose()
    }

    async fn update_recurrence_rule(
        &self,
        rule: &RecurrenceRule,
    ) -> Result<RecurrenceRule, DomainError> {
        sqlx::query(
            r#"
            UPDATE recurrence_rules
            SET rule_type = $1,
                weekdays = $2,
                day_of_month = $3,
                nth_week = $4,
                nth_weekday = $5,
                interval_days = $6,
                end_date = $7,
                template_title = $8,
                template_priority = $9,
                template_due_time = $10,
                template_reminder_minutes = $11,
                updated_at = $12,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $13 AND user_id = $14 AND deleted_at IS NULL
            "#,
        )
        .bind(rule.rule_type.as_str())
        .bind(&rule.weekdays)
        .bind(rule.day_of_month)
        .bind(rule.nth_week)
        .bind(rule.nth_weekday)
        .bind(rule.interval_days)
        .bind(rule.end_date)
        .bind(&rule.template_title)
        .bind(rule.template_priority.as_str())
        .bind(rule.template_due_time)
        .bind(rule.template_reminder_minutes)
        .bind(rule.updated_at)
        .bind(rule.id)
        .bind(rule.user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("update_recurrence_rule failed: {e}")))?;

        Ok(rule.clone())
    }

    async fn soft_delete_recurrence_rule(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let res = sqlx::query(
            r#"
            UPDATE recurrence_rules
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $2 AND user_id = $3 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(rule_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("soft_delete_recurrence_rule failed: {e}"))
        })?;

        Ok(res.rows_affected() > 0)
    }

    async fn has_recurrence_occurrence(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
        occurrence_date: NaiveDate,
    ) -> Result<bool, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT EXISTS(
                SELECT 1
                FROM tasks
                WHERE user_id = $1
                  AND recurrence_rule_id = $2
                  AND occurrence_date = $3
            ) AS exists_flag
            "#,
        )
        .bind(user_id)
        .bind(rule_id)
        .bind(occurrence_date)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("has_recurrence_occurrence failed: {e}"))
        })?;

        row.try_get("exists_flag")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))
    }

    async fn get_daily_note(
        &self,
        user_id: Uuid,
        note_date: NaiveDate,
    ) -> Result<Option<DailyNote>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, note_date, content, updated_at
            FROM daily_notes
            WHERE user_id = $1 AND note_date = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(note_date)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("get_daily_note failed: {e}")))?;

        row.map(|r| {
            Ok(DailyNote {
                id: r
                    .try_get("id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                user_id: r
                    .try_get("user_id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                note_date: r
                    .try_get("note_date")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                content: r
                    .try_get("content")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                updated_at: r
                    .try_get("updated_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            })
        })
        .transpose()
    }

    async fn upsert_daily_note(&self, note: &DailyNote) -> Result<DailyNote, DomainError> {
        let row = sqlx::query(
            r#"
            INSERT INTO daily_notes (id, user_id, note_date, content, created_at, updated_at, sync_seq)
            VALUES ($1, $2, $3, $4, $5, $5, nextval('global_sync_seq'))
            ON CONFLICT (user_id, note_date)
            DO UPDATE SET
                content = EXCLUDED.content,
                updated_at = EXCLUDED.updated_at,
                deleted_at = NULL,
                sync_seq = nextval('global_sync_seq')
            RETURNING id, user_id, note_date, content, updated_at
            "#,
        )
        .bind(note.id)
        .bind(note.user_id)
        .bind(note.note_date)
        .bind(&note.content)
        .bind(note.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("upsert_daily_note failed: {e}")))?;

        Ok(DailyNote {
            id: row
                .try_get("id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            user_id: row
                .try_get("user_id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            note_date: row
                .try_get("note_date")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            content: row
                .try_get("content")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            updated_at: row
                .try_get("updated_at")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        })
    }

    async fn sync_goal_step_completion(
        &self,
        user_id: Uuid,
        goal_step_id: Uuid,
        is_completed: bool,
        completed_at: Option<DateTime<Utc>>,
        updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            UPDATE goal_steps
            SET is_completed = $1,
                completed_at = $2,
                updated_at = $3,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $4 AND user_id = $5 AND deleted_at IS NULL
            "#,
        )
        .bind(is_completed)
        .bind(completed_at)
        .bind(updated_at)
        .bind(goal_step_id)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("sync_goal_step_completion failed: {e}")))?;

        Ok(())
    }
}

fn map_task_row(row: &sqlx::postgres::PgRow) -> Result<Task, DomainError> {
    let priority_str: String = row
        .try_get("priority")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    let priority = TaskPriority::parse(&priority_str)?;

    Ok(Task {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        title: row
            .try_get("title")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        scheduled_date: row
            .try_get("scheduled_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        due_time: row
            .try_get("due_time")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        priority,
        manual_order: row
            .try_get("manual_order")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        is_completed: row
            .try_get("is_completed")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        completed_at: row
            .try_get("completed_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        reminder_minutes: row
            .try_get("reminder_minutes")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        goal_step_id: row
            .try_get("goal_step_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        recurrence_rule_id: row
            .try_get("recurrence_rule_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        occurrence_date: row
            .try_get("occurrence_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        subtasks: Vec::new(),
        created_at: row
            .try_get("created_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        deleted_at: row
            .try_get("deleted_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
    })
}

fn map_subtask_row(row: &sqlx::postgres::PgRow) -> Result<Subtask, DomainError> {
    Ok(Subtask {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        task_id: row
            .try_get("task_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        title: row
            .try_get("title")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        is_completed: row
            .try_get("is_completed")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        sort_order: row
            .try_get("sort_order")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        deleted_at: row
            .try_get("deleted_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
    })
}

fn map_recurrence_row(row: &sqlx::postgres::PgRow) -> Result<RecurrenceRule, DomainError> {
    let rule_type_str: String = row
        .try_get("rule_type")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    let priority_str: String = row
        .try_get("template_priority")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;

    Ok(RecurrenceRule {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        rule_type: RecurrenceRuleType::parse(&rule_type_str)?,
        weekdays: row
            .try_get("weekdays")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        day_of_month: row
            .try_get("day_of_month")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        nth_week: row
            .try_get("nth_week")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        nth_weekday: row
            .try_get("nth_weekday")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        interval_days: row
            .try_get("interval_days")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        start_date: row
            .try_get("start_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        end_date: row
            .try_get("end_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        template_title: row
            .try_get("template_title")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        template_priority: TaskPriority::parse(&priority_str)?,
        template_due_time: row
            .try_get("template_due_time")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        template_reminder_minutes: row
            .try_get("template_reminder_minutes")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        deleted_at: row
            .try_get("deleted_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
    })
}

fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(
        err,
        sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23505")
    )
}
