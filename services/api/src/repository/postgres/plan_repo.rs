use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::error::DomainError;
use crate::domain::planning::{
    WeeklyDayNote, WeeklyPlan, YearlyItemPriority, YearlyMonthItem, YearlyMonthSubtask, YearlyPlan,
};
use crate::service::ports::PlanRepository;

pub struct PgPlanRepo {
    pool: PgPool,
}

impl PgPlanRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl PlanRepository for PgPlanRepo {
    async fn get_weekly_plan(
        &self,
        user_id: Uuid,
        week_start_date: NaiveDate,
    ) -> Result<Option<WeeklyPlan>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, week_start_date, weekly_note, updated_at
            FROM weekly_plans
            WHERE user_id = $1 AND week_start_date = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(week_start_date)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("get_weekly_plan failed: {e}")))?;

        row.map(|r| {
            Ok(WeeklyPlan {
                id: r
                    .try_get("id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                user_id: r
                    .try_get("user_id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                week_start_date: r
                    .try_get("week_start_date")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                weekly_note: r
                    .try_get("weekly_note")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                updated_at: r
                    .try_get("updated_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            })
        })
        .transpose()
    }

    async fn upsert_weekly_plan(&self, plan: &WeeklyPlan) -> Result<WeeklyPlan, DomainError> {
        let row = sqlx::query(
            r#"
            INSERT INTO weekly_plans (id, user_id, week_start_date, weekly_note, created_at, updated_at, sync_seq)
            VALUES ($1, $2, $3, $4, $5, $5, nextval('global_sync_seq'))
            ON CONFLICT (user_id, week_start_date)
            DO UPDATE SET
                weekly_note = EXCLUDED.weekly_note,
                updated_at = EXCLUDED.updated_at,
                deleted_at = NULL,
                sync_seq = nextval('global_sync_seq')
            RETURNING id, user_id, week_start_date, weekly_note, updated_at
            "#,
        )
        .bind(plan.id)
        .bind(plan.user_id)
        .bind(plan.week_start_date)
        .bind(&plan.weekly_note)
        .bind(plan.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("upsert_weekly_plan failed: {e}")))?;

        Ok(WeeklyPlan {
            id: row
                .try_get("id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            user_id: row
                .try_get("user_id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            week_start_date: row
                .try_get("week_start_date")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            weekly_note: row
                .try_get("weekly_note")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            updated_at: row
                .try_get("updated_at")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        })
    }

    async fn list_weekly_day_notes_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<WeeklyDayNote>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, note_date, content, updated_at
            FROM weekly_day_notes
            WHERE user_id = $1
              AND note_date BETWEEN $2 AND $3
              AND deleted_at IS NULL
            ORDER BY note_date ASC, id ASC
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("list_weekly_day_notes_in_range failed: {e}"))
        })?;

        rows.iter()
            .map(|r| {
                Ok(WeeklyDayNote {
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
            .collect()
    }

    async fn upsert_weekly_day_note(
        &self,
        note: &WeeklyDayNote,
    ) -> Result<WeeklyDayNote, DomainError> {
        let row = sqlx::query(
            r#"
            INSERT INTO weekly_day_notes (id, user_id, note_date, content, created_at, updated_at, sync_seq)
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
        .map_err(|e| DomainError::Infrastructure(format!("upsert_weekly_day_note failed: {e}")))?;

        Ok(WeeklyDayNote {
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

    async fn get_yearly_plan(
        &self,
        user_id: Uuid,
        year: i16,
    ) -> Result<Option<YearlyPlan>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, year, keyword_of_year, vision, updated_at
            FROM yearly_plans
            WHERE user_id = $1 AND year = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(year)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("get_yearly_plan failed: {e}")))?;

        row.map(|r| {
            Ok(YearlyPlan {
                id: r
                    .try_get("id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                user_id: r
                    .try_get("user_id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                year: r
                    .try_get("year")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                keyword_of_year: r
                    .try_get("keyword_of_year")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                vision: r
                    .try_get("vision")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                updated_at: r
                    .try_get("updated_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            })
        })
        .transpose()
    }

    async fn upsert_yearly_plan(&self, plan: &YearlyPlan) -> Result<YearlyPlan, DomainError> {
        let row = sqlx::query(
            r#"
            INSERT INTO yearly_plans (id, user_id, year, keyword_of_year, vision, created_at, updated_at, sync_seq)
            VALUES ($1, $2, $3, $4, $5, $6, $6, nextval('global_sync_seq'))
            ON CONFLICT (user_id, year)
            DO UPDATE SET
                keyword_of_year = EXCLUDED.keyword_of_year,
                vision = EXCLUDED.vision,
                updated_at = EXCLUDED.updated_at,
                deleted_at = NULL,
                sync_seq = nextval('global_sync_seq')
            RETURNING id, user_id, year, keyword_of_year, vision, updated_at
            "#,
        )
        .bind(plan.id)
        .bind(plan.user_id)
        .bind(plan.year)
        .bind(&plan.keyword_of_year)
        .bind(&plan.vision)
        .bind(plan.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("upsert_yearly_plan failed: {e}")))?;

        Ok(YearlyPlan {
            id: row
                .try_get("id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            user_id: row
                .try_get("user_id")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            year: row
                .try_get("year")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            keyword_of_year: row
                .try_get("keyword_of_year")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            vision: row
                .try_get("vision")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            updated_at: row
                .try_get("updated_at")
                .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        })
    }

    async fn list_yearly_month_items(
        &self,
        user_id: Uuid,
        yearly_plan_id: Uuid,
    ) -> Result<Vec<YearlyMonthItem>, DomainError> {
        let items_fut = sqlx::query(
            r#"
            SELECT id, yearly_plan_id, user_id, month, title, priority, is_completed,
                   sort_order, created_at, updated_at, deleted_at
            FROM yearly_month_items
            WHERE user_id = $1 AND yearly_plan_id = $2 AND deleted_at IS NULL
            ORDER BY month ASC, sort_order ASC, created_at ASC, id ASC
            "#,
        )
        .bind(user_id)
        .bind(yearly_plan_id)
        .fetch_all(&self.pool);

        let subs_fut = sqlx::query(
            r#"
            SELECT s.id, s.month_item_id, s.user_id, s.title, s.is_completed, s.sort_order,
                   s.created_at, s.updated_at, s.deleted_at
            FROM yearly_month_subtasks s
            INNER JOIN yearly_month_items i ON i.id = s.month_item_id
            WHERE s.user_id = $1
              AND i.user_id = $1
              AND i.yearly_plan_id = $2
              AND i.deleted_at IS NULL
              AND s.deleted_at IS NULL
            ORDER BY s.sort_order ASC, s.created_at ASC, s.id ASC
            "#,
        )
        .bind(user_id)
        .bind(yearly_plan_id)
        .fetch_all(&self.pool);

        let (item_rows, sub_rows) = tokio::try_join!(items_fut, subs_fut).map_err(|e| {
            DomainError::Infrastructure(format!("list_yearly_month_items failed: {e}"))
        })?;

        let mut subs_map: HashMap<Uuid, Vec<YearlyMonthSubtask>> = HashMap::new();
        for row in &sub_rows {
            let sub = map_month_subtask_row(row)?;
            subs_map.entry(sub.month_item_id).or_default().push(sub);
        }

        let mut items = Vec::with_capacity(item_rows.len());
        for row in &item_rows {
            let mut item = map_month_item_row(row)?;
            if let Some(subs) = subs_map.remove(&item.id) {
                item.subtasks = subs;
            }
            items.push(item);
        }

        Ok(items)
    }

    async fn find_yearly_month_item_by_id(
        &self,
        user_id: Uuid,
        item_id: Uuid,
    ) -> Result<Option<YearlyMonthItem>, DomainError> {
        let item_fut = sqlx::query(
            r#"
            SELECT id, yearly_plan_id, user_id, month, title, priority, is_completed,
                   sort_order, created_at, updated_at, deleted_at
            FROM yearly_month_items
            WHERE user_id = $1 AND id = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(item_id)
        .fetch_optional(&self.pool);

        let subs_fut = sqlx::query(
            r#"
            SELECT id, month_item_id, user_id, title, is_completed, sort_order,
                   created_at, updated_at, deleted_at
            FROM yearly_month_subtasks
            WHERE user_id = $1 AND month_item_id = $2 AND deleted_at IS NULL
            ORDER BY sort_order ASC, created_at ASC, id ASC
            "#,
        )
        .bind(user_id)
        .bind(item_id)
        .fetch_all(&self.pool);

        let (item_row, sub_rows) = tokio::try_join!(item_fut, subs_fut).map_err(|e| {
            DomainError::Infrastructure(format!("find_yearly_month_item_by_id failed: {e}"))
        })?;

        let Some(row) = item_row else {
            return Ok(None);
        };
        let mut item = map_month_item_row(&row)?;
        item.subtasks = sub_rows
            .iter()
            .map(map_month_subtask_row)
            .collect::<Result<Vec<_>, _>>()?;
        Ok(Some(item))
    }

    async fn create_yearly_month_item(
        &self,
        item: &YearlyMonthItem,
    ) -> Result<YearlyMonthItem, DomainError> {
        sqlx::query(
            r#"
            INSERT INTO yearly_month_items (
                id, yearly_plan_id, user_id, month, title, priority, is_completed,
                sort_order, created_at, updated_at, deleted_at, sync_seq
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, nextval('global_sync_seq'))
            "#,
        )
        .bind(item.id)
        .bind(item.yearly_plan_id)
        .bind(item.user_id)
        .bind(item.month)
        .bind(&item.title)
        .bind(item.priority.as_str())
        .bind(item.is_completed)
        .bind(item.sort_order)
        .bind(item.created_at)
        .bind(item.updated_at)
        .bind(item.deleted_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("create_yearly_month_item failed: {e}")))?;

        Ok(item.clone())
    }

    async fn update_yearly_month_item(
        &self,
        item: &YearlyMonthItem,
        replaced_subtasks: Option<&[YearlyMonthSubtask]>,
    ) -> Result<YearlyMonthItem, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin update_month_item tx: {e}")))?;

        sqlx::query(
            r#"
            UPDATE yearly_month_items
            SET title = $1,
                priority = $2,
                is_completed = $3,
                updated_at = $4,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $5 AND user_id = $6 AND deleted_at IS NULL
            "#,
        )
        .bind(&item.title)
        .bind(item.priority.as_str())
        .bind(item.is_completed)
        .bind(item.updated_at)
        .bind(item.id)
        .bind(item.user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("update_yearly_month_item failed: {e}")))?;

        if let Some(subtasks) = replaced_subtasks {
            sqlx::query(
                r#"
                UPDATE yearly_month_subtasks
                SET deleted_at = $1,
                    updated_at = $1,
                    sync_seq = nextval('global_sync_seq')
                WHERE month_item_id = $2 AND user_id = $3 AND deleted_at IS NULL
                "#,
            )
            .bind(item.updated_at)
            .bind(item.id)
            .bind(item.user_id)
            .execute(&mut *tx)
            .await
            .map_err(|e| {
                DomainError::Infrastructure(format!("soft_delete old month subtasks failed: {e}"))
            })?;

            for sub in subtasks {
                sqlx::query(
                    r#"
                    INSERT INTO yearly_month_subtasks (
                        id, month_item_id, user_id, title, is_completed, sort_order,
                        created_at, updated_at, deleted_at, sync_seq
                    )
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, NULL, nextval('global_sync_seq'))
                    ON CONFLICT (id)
                    DO UPDATE SET
                        title = EXCLUDED.title,
                        is_completed = EXCLUDED.is_completed,
                        sort_order = EXCLUDED.sort_order,
                        updated_at = EXCLUDED.updated_at,
                        deleted_at = NULL,
                        sync_seq = nextval('global_sync_seq')
                    WHERE yearly_month_subtasks.user_id = $3
                    "#,
                )
                .bind(sub.id)
                .bind(sub.month_item_id)
                .bind(sub.user_id)
                .bind(&sub.title)
                .bind(sub.is_completed)
                .bind(sub.sort_order)
                .bind(sub.created_at)
                .bind(sub.updated_at)
                .execute(&mut *tx)
                .await
                .map_err(|e| {
                    DomainError::Infrastructure(format!("upsert month subtask failed: {e}"))
                })?;
            }
        }

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit update_month_item tx: {e}")))?;

        Ok(item.clone())
    }

    async fn soft_delete_yearly_month_item(
        &self,
        user_id: Uuid,
        item_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin delete_month_item tx: {e}")))?;

        let res = sqlx::query(
            r#"
            UPDATE yearly_month_items
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $2 AND user_id = $3 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(item_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("soft_delete_yearly_month_item failed: {e}"))
        })?;

        if res.rows_affected() == 0 {
            let _ = tx.rollback().await;
            return Ok(false);
        }

        sqlx::query(
            r#"
            UPDATE yearly_month_subtasks
            SET deleted_at = $1,
                updated_at = $1,
                sync_seq = nextval('global_sync_seq')
            WHERE month_item_id = $2 AND user_id = $3 AND deleted_at IS NULL
            "#,
        )
        .bind(deleted_at)
        .bind(item_id)
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("cascade delete month subtasks failed: {e}"))
        })?;

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit delete_month_item tx: {e}")))?;

        Ok(true)
    }
}

fn map_month_item_row(row: &sqlx::postgres::PgRow) -> Result<YearlyMonthItem, DomainError> {
    let priority_str: String = row
        .try_get("priority")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    Ok(YearlyMonthItem {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        yearly_plan_id: row
            .try_get("yearly_plan_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        month: row
            .try_get("month")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        title: row
            .try_get("title")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        priority: YearlyItemPriority::parse(&priority_str)?,
        is_completed: row
            .try_get("is_completed")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        sort_order: row
            .try_get("sort_order")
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

fn map_month_subtask_row(row: &sqlx::postgres::PgRow) -> Result<YearlyMonthSubtask, DomainError> {
    Ok(YearlyMonthSubtask {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        month_item_id: row
            .try_get("month_item_id")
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
