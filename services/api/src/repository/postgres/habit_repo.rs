use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::error::DomainError;
use crate::domain::habit::{
    Habit, HabitLog, HabitScheduleType, HabitType, NumericTargetMode,
};
use crate::service::ports::HabitRepository;

pub struct PgHabitRepo {
    pool: PgPool,
}

impl PgHabitRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn map_habit_row(row: &sqlx::postgres::PgRow) -> Result<Habit, DomainError> {
    let habit_type_raw: String = row
        .try_get("habit_type")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    let schedule_type_raw: String = row
        .try_get("schedule_type")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
    let target_mode_raw: Option<String> = row
        .try_get("target_mode")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;

    let target_mode = match target_mode_raw {
        Some(raw) => Some(NumericTargetMode::parse(&raw)?),
        None => None,
    };

    Ok(Habit {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        name: row
            .try_get("name")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        habit_type: HabitType::parse(&habit_type_raw)?,
        schedule_type: HabitScheduleType::parse(&schedule_type_raw)?,
        schedule_weekdays: row
            .try_get("schedule_weekdays")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        schedule_interval_days: row
            .try_get("schedule_interval_days")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        start_date: row
            .try_get("start_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        unit: row
            .try_get("unit")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        target_mode,
        target_value: row
            .try_get("target_value")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        sort_order: row
            .try_get("sort_order")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        is_archived: row
            .try_get("is_archived")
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

fn map_habit_log_row(row: &sqlx::postgres::PgRow) -> Result<HabitLog, DomainError> {
    Ok(HabitLog {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        habit_id: row
            .try_get("habit_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        log_date: row
            .try_get("log_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        is_checked: row
            .try_get("is_checked")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        numeric_value: row
            .try_get("numeric_value")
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

#[async_trait]
impl HabitRepository for PgHabitRepo {
    async fn list_habits(&self, user_id: Uuid) -> Result<Vec<Habit>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, name, habit_type, schedule_type, schedule_weekdays,
                   schedule_interval_days, start_date, unit, target_mode, target_value,
                   sort_order, is_archived, created_at, updated_at, deleted_at
            FROM habits
            WHERE user_id = $1 AND deleted_at IS NULL AND is_archived = false
            ORDER BY sort_order ASC, created_at ASC, id ASC
            "#,
        )
        .bind(user_id)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải danh sách thói quen: {e}")))?;

        rows.iter().map(map_habit_row).collect()
    }

    async fn find_habit_by_id(
        &self,
        user_id: Uuid,
        habit_id: Uuid,
    ) -> Result<Option<Habit>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, name, habit_type, schedule_type, schedule_weekdays,
                   schedule_interval_days, start_date, unit, target_mode, target_value,
                   sort_order, is_archived, created_at, updated_at, deleted_at
            FROM habits
            WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(habit_id)
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tìm thói quen: {e}")))?;

        match row {
            Some(r) => Ok(Some(map_habit_row(&r)?)),
            None => Ok(None),
        }
    }

    async fn create_habit(&self, habit: &Habit) -> Result<Habit, DomainError> {
        let row = sqlx::query(
            r#"
            INSERT INTO habits (
                id, user_id, name, habit_type, schedule_type, schedule_weekdays,
                schedule_interval_days, start_date, unit, target_mode, target_value,
                sort_order, is_archived, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14, $15)
            RETURNING id, user_id, name, habit_type, schedule_type, schedule_weekdays,
                      schedule_interval_days, start_date, unit, target_mode, target_value,
                      sort_order, is_archived, created_at, updated_at, deleted_at
            "#,
        )
        .bind(habit.id)
        .bind(habit.user_id)
        .bind(&habit.name)
        .bind(habit.habit_type.as_str())
        .bind(habit.schedule_type.as_str())
        .bind(&habit.schedule_weekdays)
        .bind(habit.schedule_interval_days)
        .bind(habit.start_date)
        .bind(&habit.unit)
        .bind(habit.target_mode.map(|m| m.as_str()))
        .bind(habit.target_value)
        .bind(habit.sort_order)
        .bind(habit.is_archived)
        .bind(habit.created_at)
        .bind(habit.updated_at)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tạo thói quen: {e}")))?;

        map_habit_row(&row)
    }

    async fn update_habit(&self, habit: &Habit) -> Result<Habit, DomainError> {
        let row = sqlx::query(
            r#"
            UPDATE habits
            SET name = $3,
                schedule_type = $4,
                schedule_weekdays = $5,
                schedule_interval_days = $6,
                start_date = $7,
                unit = $8,
                target_mode = $9,
                target_value = $10,
                sort_order = $11,
                is_archived = $12,
                updated_at = $13,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL
            RETURNING id, user_id, name, habit_type, schedule_type, schedule_weekdays,
                      schedule_interval_days, start_date, unit, target_mode, target_value,
                      sort_order, is_archived, created_at, updated_at, deleted_at
            "#,
        )
        .bind(habit.id)
        .bind(habit.user_id)
        .bind(&habit.name)
        .bind(habit.schedule_type.as_str())
        .bind(&habit.schedule_weekdays)
        .bind(habit.schedule_interval_days)
        .bind(habit.start_date)
        .bind(&habit.unit)
        .bind(habit.target_mode.map(|m| m.as_str()))
        .bind(habit.target_value)
        .bind(habit.sort_order)
        .bind(habit.is_archived)
        .bind(habit.updated_at)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi cập nhật thói quen: {e}")))?
        .ok_or_else(|| DomainError::NotFound("Không tìm thấy thói quen.".to_string()))?;

        map_habit_row(&row)
    }

    async fn soft_delete_habit(
        &self,
        user_id: Uuid,
        habit_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let res = sqlx::query(
            r#"
            UPDATE habits
            SET deleted_at = $3,
                updated_at = $3,
                sync_seq = nextval('global_sync_seq')
            WHERE id = $1 AND user_id = $2 AND deleted_at IS NULL
            "#,
        )
        .bind(habit_id)
        .bind(user_id)
        .bind(deleted_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi xóa thói quen: {e}")))?;

        Ok(res.rows_affected() > 0)
    }

    async fn list_logs_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<HabitLog>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, habit_id, user_id, log_date, is_checked, numeric_value,
                   created_at, updated_at, deleted_at
            FROM habit_logs
            WHERE user_id = $1
              AND deleted_at IS NULL
              AND log_date BETWEEN $2 AND $3
            ORDER BY habit_id ASC, log_date ASC
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải nhật ký thói quen: {e}")))?;

        rows.iter().map(map_habit_log_row).collect()
    }

    async fn bulk_upsert_logs(
        &self,
        user_id: Uuid,
        logs: &[HabitLog],
    ) -> Result<Vec<HabitLog>, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("Không thể mở transaction: {e}")))?;

        let mut saved = Vec::with_capacity(logs.len());
        for log in logs {
            let row = sqlx::query(
                r#"
                INSERT INTO habit_logs (
                    id, habit_id, user_id, log_date, is_checked, numeric_value,
                    created_at, updated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
                ON CONFLICT (habit_id, log_date)
                DO UPDATE SET
                    is_checked = EXCLUDED.is_checked,
                    numeric_value = EXCLUDED.numeric_value,
                    updated_at = EXCLUDED.updated_at,
                    deleted_at = NULL,
                    sync_seq = nextval('global_sync_seq')
                WHERE habit_logs.user_id = $3
                RETURNING id, habit_id, user_id, log_date, is_checked, numeric_value,
                          created_at, updated_at, deleted_at
                "#,
            )
            .bind(log.id)
            .bind(log.habit_id)
            .bind(user_id)
            .bind(log.log_date)
            .bind(log.is_checked)
            .bind(log.numeric_value)
            .bind(log.created_at)
            .bind(log.updated_at)
            .fetch_one(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi lưu nhật ký thói quen: {e}")))?;

            saved.push(map_habit_log_row(&row)?);
        }

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("Lỗi xác nhận transaction: {e}")))?;

        Ok(saved)
    }
}
