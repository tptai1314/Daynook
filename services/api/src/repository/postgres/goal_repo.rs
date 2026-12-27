use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::error::DomainError;
use crate::domain::goal::{Goal, GoalStatus, GoalStep, LifeArea};
use crate::domain::task::{Task, TaskPriority};
use crate::service::ports::GoalRepository;

pub struct PgGoalRepo {
    pool: PgPool,
}

impl PgGoalRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl GoalRepository for PgGoalRepo {
    async fn list_life_areas(&self, user_id: Uuid) -> Result<Vec<LifeArea>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, name, color_token, icon, is_default, sort_order,
                   created_at, updated_at, deleted_at
            FROM life_areas
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY sort_order ASC, created_at ASC, id ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("list_life_areas failed: {e}")))?;

        rows.iter().map(map_life_area_row).collect()
    }

    async fn find_life_area_by_id(
        &self,
        user_id: Uuid,
        life_area_id: Uuid,
    ) -> Result<Option<LifeArea>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, name, color_token, icon, is_default, sort_order,
                   created_at, updated_at, deleted_at
            FROM life_areas
            WHERE user_id = $1 AND id = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(life_area_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("find_life_area_by_id failed: {e}")))?;

        row.as_ref().map(map_life_area_row).transpose()
    }

    async fn create_life_area(&self, area: &LifeArea) -> Result<LifeArea, DomainError> {
        let res = sqlx::query(
            r#"
            INSERT INTO life_areas (
                id, user_id, name, color_token, icon, is_default, sort_order,
                created_at, updated_at, deleted_at, sync_seq
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, nextval('global_sync_seq'))
            "#,
        )
        .bind(area.id)
        .bind(area.user_id)
        .bind(&area.name)
        .bind(&area.color_token)
        .bind(&area.icon)
        .bind(area.is_default)
        .bind(area.sort_order)
        .bind(area.created_at)
        .bind(area.updated_at)
        .bind(area.deleted_at)
        .execute(&self.pool)
        .await;

        if let Err(err) = res {
            if is_unique_violation(&err) {
                return Err(DomainError::Conflict(
                    "Tên lĩnh vực này đã tồn tại".to_string(),
                ));
            }
            return Err(DomainError::Infrastructure(format!(
                "create_life_area failed: {err}"
            )));
        }

        Ok(area.clone())
    }

    async fn list_goals_with_steps(&self, user_id: Uuid) -> Result<Vec<Goal>, DomainError> {
        let goals_fut = sqlx::query(
            r#"
            SELECT id, user_id, life_area_id, title, description, start_date, due_date,
                   status, completed_at, created_at, updated_at, deleted_at
            FROM goals
            WHERE user_id = $1 AND deleted_at IS NULL
            ORDER BY due_date ASC, created_at ASC, id ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let steps_fut = sqlx::query(
            r#"
            SELECT gs.id, gs.goal_id, gs.user_id, gs.title, gs.due_date, gs.is_completed,
                   gs.completed_at, gs.sort_order, gs.created_at, gs.updated_at, gs.deleted_at,
                   (
                       SELECT t.scheduled_date
                       FROM tasks t
                       WHERE t.user_id = gs.user_id
                         AND t.goal_step_id = gs.id
                         AND t.deleted_at IS NULL
                       ORDER BY t.updated_at DESC
                       LIMIT 1
                   ) AS pushed_task_date
            FROM goal_steps gs
            WHERE gs.user_id = $1 AND gs.deleted_at IS NULL
            ORDER BY gs.sort_order ASC, gs.created_at ASC, gs.id ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool);

        let (goal_rows, step_rows) = tokio::try_join!(goals_fut, steps_fut).map_err(|e| {
            DomainError::Infrastructure(format!("list_goals_with_steps failed: {e}"))
        })?;

        let mut steps_map: HashMap<Uuid, Vec<GoalStep>> = HashMap::new();
        for row in &step_rows {
            let step = map_goal_step_row(row)?;
            steps_map.entry(step.goal_id).or_default().push(step);
        }

        let mut goals = Vec::with_capacity(goal_rows.len());
        for row in &goal_rows {
            let mut goal = map_goal_row(row)?;
            if let Some(steps) = steps_map.remove(&goal.id) {
                goal.steps = steps;
            }
            goals.push(goal);
        }

        Ok(goals)
    }

    async fn find_goal_by_id(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
    ) -> Result<Option<Goal>, DomainError> {
        let goal_fut = sqlx::query(
            r#"
            SELECT id, user_id, life_area_id, title, description, start_date, due_date,
                   status, completed_at, created_at, updated_at, deleted_at
            FROM goals
            WHERE user_id = $1 AND id = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(goal_id)
        .fetch_optional(&self.pool);

        let steps_fut = sqlx::query(
            r#"
            SELECT gs.id, gs.goal_id, gs.user_id, gs.title, gs.due_date, gs.is_completed,
                   gs.completed_at, gs.sort_order, gs.created_at, gs.updated_at, gs.deleted_at,
                   (
                       SELECT t.scheduled_date
                       FROM tasks t
                       WHERE t.user_id = gs.user_id
                         AND t.goal_step_id = gs.id
                         AND t.deleted_at IS NULL
                       ORDER BY t.updated_at DESC
                       LIMIT 1
                   ) AS pushed_task_date
            FROM goal_steps gs
            WHERE gs.user_id = $1 AND gs.goal_id = $2 AND gs.deleted_at IS NULL
            ORDER BY gs.sort_order ASC, gs.created_at ASC, gs.id ASC
            "#,
        )
        .bind(user_id)
        .bind(goal_id)
        .fetch_all(&self.pool);

        let (goal_row, step_rows) = tokio::try_join!(goal_fut, steps_fut)
            .map_err(|e| DomainError::Infrastructure(format!("find_goal_by_id failed: {e}")))?;

        let Some(row) = goal_row else {
            return Ok(None);
        };
        let mut goal = map_goal_row(&row)?;
        goal.steps = step_rows
            .iter()
            .map(map_goal_step_row)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(goal))
    }

    async fn create_goal(&self, goal: &Goal) -> Result<Goal, DomainError> {
        sqlx::query(
            r#"
            INSERT INTO goals (
                id, user_id, life_area_id, title, description, start_date, due_date,
                status, completed_at, created_at, updated_at, deleted_at, sync_seq
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, nextval('global_sync_seq'))
            "#,
        )
        .bind(goal.id)
        .bind(goal.user_id)
        .bind(goal.life_area_id)
        .bind(&goal.title)
        .bind(&goal.description)
        .bind(goal.start_date)
        .bind(goal.due_date)
        .bind(goal.status.as_str())
        .bind(goal.completed_at)
        .bind(goal.created_at)
        .bind(goal.updated_at)
        .bind(goal.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("create_goal failed: {e}")))?;

        Ok(goal.clone())
    }

    async fn update_goal(&self, goal: &Goal) -> Result<Goal, DomainError> {
        sqlx::query(
            r#"
            UPDATE goals
            SET life_area_id = $1,
                title = $2,
                description = $3,
                start_date = $4,
                due_date = $5,
                status = $6,
                completed_at = $7,
                updated_at = $8,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $9 AND user_id = $10 AND deleted_at IS NULL
            "#,
        )
        .bind(goal.life_area_id)
        .bind(&goal.title)
        .bind(&goal.description)
        .bind(goal.start_date)
        .bind(goal.due_date)
        .bind(goal.status.as_str())
        .bind(goal.completed_at)
        .bind(goal.updated_at)
        .bind(goal.id)
        .bind(goal.user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("update_goal failed: {e}")))?;

        Ok(goal.clone())
    }

    async fn soft_delete_goal_cascade(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin delete_goal tx: {e}")))?;

        let goal_res = sqlx::query(
            r#"
            UPDATE goals
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $2 AND user_id = $3 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(goal_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("soft_delete goal failed: {e}")))?;

        if goal_res.rows_affected() == 0 {
            let _ = tx.rollback().await;
            return Ok(false);
        }

        // Explicitly soft-delete all linked active tasks so multi-device sync converges cleanly.
        sqlx::query(
            r#"
            UPDATE tasks
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE user_id = $2
              AND deleted_at IS NULL
              AND goal_step_id IN (
                  SELECT id FROM goal_steps WHERE goal_id = $3 AND user_id = $2
              )
            "#,
        )
        .bind(deleted_at)
        .bind(user_id)
        .bind(goal_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("cascade tasks soft-delete: {e}")))?;

        sqlx::query(
            r#"
            UPDATE goal_steps
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE goal_id = $2 AND user_id = $3 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(goal_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("cascade steps soft-delete: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit delete_goal tx: {e}")))?;

        Ok(true)
    }

    async fn create_goal_step(&self, step: &GoalStep) -> Result<GoalStep, DomainError> {
        sqlx::query(
            r#"
            INSERT INTO goal_steps (
                id, goal_id, user_id, title, due_date, is_completed, completed_at,
                sort_order, created_at, updated_at, deleted_at, sync_seq
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, nextval('global_sync_seq'))
            "#,
        )
        .bind(step.id)
        .bind(step.goal_id)
        .bind(step.user_id)
        .bind(&step.title)
        .bind(step.due_date)
        .bind(step.is_completed)
        .bind(step.completed_at)
        .bind(step.sort_order)
        .bind(step.created_at)
        .bind(step.updated_at)
        .bind(step.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("create_goal_step failed: {e}")))?;

        Ok(step.clone())
    }

    async fn update_goal_step_with_task_sync(
        &self,
        step: &GoalStep,
        sync_completion: Option<bool>,
    ) -> Result<GoalStep, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin update_step tx: {e}")))?;

        sqlx::query(
            r#"
            UPDATE goal_steps
            SET title = $1,
                due_date = $2,
                is_completed = $3,
                completed_at = $4,
                updated_at = $5,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $6 AND goal_id = $7 AND user_id = $8 AND deleted_at IS NULL
            "#,
        )
        .bind(&step.title)
        .bind(step.due_date)
        .bind(step.is_completed)
        .bind(step.completed_at)
        .bind(step.updated_at)
        .bind(step.id)
        .bind(step.goal_id)
        .bind(step.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("update_goal_step failed: {e}")))?;

        // 2-way sync title & completion status to any linked Today tasks in the same transaction.
        if let Some(is_done) = sync_completion {
            sqlx::query(
                r#"
                UPDATE tasks
                SET title = $1,
                    is_completed = $2,
                    completed_at = $3,
                    updated_at = $4,
                    sync_seq = nextval('global_sync_seq')
                WHERE user_id = $5 AND goal_step_id = $6 AND deleted_at IS NULL
                "#,
            )
            .bind(&step.title)
            .bind(is_done)
            .bind(step.completed_at)
            .bind(step.updated_at)
            .bind(step.user_id)
            .bind(step.id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("sync task from step: {e}")))?;
        } else {
            sqlx::query(
                r#"
                UPDATE tasks
                SET title = $1,
                    updated_at = $2,
                    sync_seq = nextval('global_sync_seq')
                WHERE user_id = $3 AND goal_step_id = $4 AND deleted_at IS NULL
                "#,
            )
            .bind(&step.title)
            .bind(step.updated_at)
            .bind(step.user_id)
            .bind(step.id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("sync task title: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit update_step tx: {e}")))?;

        Ok(step.clone())
    }

    async fn soft_delete_goal_step_cascade(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        step_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin delete_step tx: {e}")))?;

        let step_res = sqlx::query(
            r#"
            UPDATE goal_steps
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $2 AND goal_id = $3 AND user_id = $4 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(step_id)
        .bind(goal_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("soft_delete step failed: {e}")))?;

        if step_res.rows_affected() == 0 {
            let _ = tx.rollback().await;
            return Ok(false);
        }

        sqlx::query(
            r#"
            UPDATE tasks
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE user_id = $2 AND goal_step_id = $3 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(user_id)
        .bind(step_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("cascade step tasks delete: {e}")))?;

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit delete_step tx: {e}")))?;

        Ok(true)
    }

    async fn push_step_to_day(
        &self,
        user_id: Uuid,
        step: &GoalStep,
        scheduled_date: NaiveDate,
        now: DateTime<Utc>,
    ) -> Result<Task, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin push_step tx: {e}")))?;

        let existing = sqlx::query(
            r#"
            SELECT id, user_id, title, scheduled_date, due_time, priority, manual_order,
                   is_completed, completed_at, reminder_minutes, goal_step_id,
                   recurrence_rule_id, occurrence_date, created_at, updated_at, deleted_at
            FROM tasks
            WHERE user_id = $1 AND goal_step_id = $2 AND deleted_at IS NULL
            ORDER BY updated_at DESC
            LIMIT 1
            "#,
        )
        .bind(user_id)
        .bind(step.id)
        .fetch_optional(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("find linked task failed: {e}")))?;

        let task = if let Some(row) = existing {
            let task_id: Uuid = row
                .try_get("id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?;

            sqlx::query(
                r#"
                UPDATE tasks
                SET scheduled_date = $1,
                    title = $2,
                    is_completed = $3,
                    completed_at = $4,
                    updated_at = $5,
                    sync_seq = nextval('global_sync_seq')
                WHERE id = $6 AND user_id = $7
                "#,
            )
            .bind(scheduled_date)
            .bind(&step.title)
            .bind(step.is_completed)
            .bind(step.completed_at)
            .bind(now)
            .bind(task_id)
            .bind(user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("update linked task failed: {e}")))?;

            let mut existing_task = map_linked_task_row(&row)?;
            existing_task.scheduled_date = scheduled_date;
            existing_task.title = step.title.clone();
            existing_task.is_completed = step.is_completed;
            existing_task.completed_at = step.completed_at;
            existing_task.updated_at = now;
            existing_task
        } else {
            let new_task = Task {
                id: Uuid::new_v4(),
                user_id,
                title: step.title.clone(),
                scheduled_date,
                due_time: None,
                priority: TaskPriority::Normal,
                manual_order: 0.0,
                is_completed: step.is_completed,
                completed_at: step.completed_at,
                reminder_minutes: None,
                goal_step_id: Some(step.id),
                recurrence_rule_id: None,
                occurrence_date: None,
                subtasks: Vec::new(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };

            sqlx::query(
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
            .bind(new_task.id)
            .bind(new_task.user_id)
            .bind(&new_task.title)
            .bind(new_task.scheduled_date)
            .bind(new_task.due_time)
            .bind(new_task.priority.as_str())
            .bind(new_task.manual_order)
            .bind(new_task.is_completed)
            .bind(new_task.completed_at)
            .bind(new_task.reminder_minutes)
            .bind(new_task.goal_step_id)
            .bind(new_task.recurrence_rule_id)
            .bind(new_task.occurrence_date)
            .bind(new_task.created_at)
            .bind(new_task.updated_at)
            .bind(new_task.deleted_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("insert linked task failed: {e}")))?;

            new_task
        };

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit push_step tx: {e}")))?;

        Ok(task)
    }

    async fn get_daily_effort_28d(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<HashMap<Uuid, HashMap<NaiveDate, i32>>, DomainError> {
        // Aggregates completed goal steps + direct focus_sessions.goal_id + transitive
        // focus_sessions.task_id -> tasks.goal_step_id -> goal_steps.goal_id in a single query.
        let rows = sqlx::query(
            r#"
            WITH events AS (
                SELECT gs.goal_id AS goal_id,
                       (gs.completed_at AT TIME ZONE COALESCE(u.timezone, 'Asia/Ho_Chi_Minh'))::date AS effort_date
                FROM goal_steps gs
                INNER JOIN users u ON u.id = gs.user_id
                WHERE gs.user_id = $1
                  AND gs.deleted_at IS NULL
                  AND gs.is_completed = true
                  AND gs.completed_at IS NOT NULL

                UNION ALL

                SELECT fs.goal_id AS goal_id,
                       fs.focus_date AS effort_date
                FROM focus_sessions fs
                WHERE fs.user_id = $1
                  AND fs.deleted_at IS NULL
                  AND fs.goal_id IS NOT NULL
                  AND fs.actual_seconds >= 300

                UNION ALL

                SELECT gs.goal_id AS goal_id,
                       fs.focus_date AS effort_date
                FROM focus_sessions fs
                INNER JOIN tasks t ON t.id = fs.task_id AND t.user_id = fs.user_id
                INNER JOIN goal_steps gs ON gs.id = t.goal_step_id AND gs.user_id = fs.user_id
                WHERE fs.user_id = $1
                  AND fs.deleted_at IS NULL
                  AND fs.goal_id IS NULL
                  AND fs.actual_seconds >= 300
            )
            SELECT goal_id, effort_date, COUNT(*)::int AS cnt
            FROM events
            WHERE effort_date BETWEEN $2 AND $3
            GROUP BY goal_id, effort_date
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("get_daily_effort_28d failed: {e}")))?;

        let mut map: HashMap<Uuid, HashMap<NaiveDate, i32>> = HashMap::new();
        for row in rows {
            let goal_id: Uuid = row
                .try_get("goal_id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
            let effort_date: NaiveDate = row
                .try_get("effort_date")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
            let cnt: i32 = row
                .try_get("cnt")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
            map.entry(goal_id).or_default().insert(effort_date, cnt);
        }

        Ok(map)
    }
}

fn map_life_area_row(row: &sqlx::postgres::PgRow) -> Result<LifeArea, DomainError> {
    Ok(LifeArea {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        name: row
            .try_get("name")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        color_token: row
            .try_get("color_token")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        icon: row
            .try_get("icon")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        is_default: row
            .try_get("is_default")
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

fn map_goal_row(row: &sqlx::postgres::PgRow) -> Result<Goal, DomainError> {
    let status_str: String = row
        .try_get("status")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    Ok(Goal {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        life_area_id: row
            .try_get("life_area_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        title: row
            .try_get("title")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        description: row
            .try_get("description")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        start_date: row
            .try_get("start_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        due_date: row
            .try_get("due_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        status: GoalStatus::parse(&status_str)?,
        completed_at: row
            .try_get("completed_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        steps: Vec::new(),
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

fn map_goal_step_row(row: &sqlx::postgres::PgRow) -> Result<GoalStep, DomainError> {
    Ok(GoalStep {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        goal_id: row
            .try_get("goal_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        title: row
            .try_get("title")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        due_date: row
            .try_get("due_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        is_completed: row
            .try_get("is_completed")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        completed_at: row
            .try_get("completed_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        sort_order: row
            .try_get("sort_order")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        pushed_task_date: row
            .try_get("pushed_task_date")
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

fn map_linked_task_row(row: &sqlx::postgres::PgRow) -> Result<Task, DomainError> {
    let priority_str: String = row
        .try_get("priority")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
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
        priority: TaskPriority::parse(&priority_str)?,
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

fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(
        err,
        sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23505")
    )
}
