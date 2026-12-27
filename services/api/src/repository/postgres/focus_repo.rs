use async_trait::async_trait;
use chrono::NaiveDate;
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::error::DomainError;
use crate::domain::focus::{FocusSession, FocusSessionStatus, RecentFocusSession};
use crate::service::ports::FocusRepository;

pub struct PgFocusRepo {
    pool: PgPool,
}

impl PgFocusRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn map_session_row(row: &sqlx::postgres::PgRow) -> Result<FocusSession, DomainError> {
    let status_raw: String = row
        .try_get("status")
        .map_err(|e| DomainError::Infrastructure(e.to_string()))?;

    Ok(FocusSession {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        user_id: row
            .try_get("user_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        task_id: row
            .try_get("task_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        goal_id: row
            .try_get("goal_id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        focus_date: row
            .try_get("focus_date")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        started_at: row
            .try_get("started_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        ended_at: row
            .try_get("ended_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        planned_seconds: row
            .try_get("planned_seconds")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        actual_seconds: row
            .try_get("actual_seconds")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        status: FocusSessionStatus::parse(&status_raw)?,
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
impl FocusRepository for PgFocusRepo {
    async fn create_session(&self, session: &FocusSession) -> Result<FocusSession, DomainError> {
        // Idempotent insert by client-generated or server-generated session UUID
        let inserted = sqlx::query(
            r#"
            INSERT INTO focus_sessions (
                id, user_id, task_id, goal_id, focus_date, started_at, ended_at,
                planned_seconds, actual_seconds, status, created_at, updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
            ON CONFLICT (id) DO NOTHING
            RETURNING id, user_id, task_id, goal_id, focus_date, started_at, ended_at,
                      planned_seconds, actual_seconds, status, created_at, updated_at, deleted_at
            "#,
        )
        .bind(session.id)
        .bind(session.user_id)
        .bind(session.task_id)
        .bind(session.goal_id)
        .bind(session.focus_date)
        .bind(session.started_at)
        .bind(session.ended_at)
        .bind(session.planned_seconds)
        .bind(session.actual_seconds)
        .bind(session.status.as_str())
        .bind(session.created_at)
        .bind(session.updated_at)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi lưu phiên tập trung: {e}")))?;

        if let Some(row) = inserted {
            return map_session_row(&row);
        }

        // Duplicate replay: return existing owned row if present
        let existing = sqlx::query(
            r#"
            SELECT id, user_id, task_id, goal_id, focus_date, started_at, ended_at,
                   planned_seconds, actual_seconds, status, created_at, updated_at, deleted_at
            FROM focus_sessions
            WHERE id = $1 AND user_id = $2
            "#,
        )
        .bind(session.id)
        .bind(session.user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi đọc lại phiên tập trung: {e}")))?
        .ok_or_else(|| DomainError::Conflict("Mã phiên tập trung đã tồn tại.".to_string()))?;

        map_session_row(&existing)
    }

    async fn sum_actual_seconds_for_date(
        &self,
        user_id: Uuid,
        focus_date: NaiveDate,
    ) -> Result<i64, DomainError> {
        let total: i64 = sqlx::query_scalar(
            r#"
            SELECT COALESCE(SUM(actual_seconds), 0)::BIGINT
            FROM focus_sessions
            WHERE user_id = $1
              AND focus_date = $2
              AND deleted_at IS NULL
            "#,
        )
        .bind(user_id)
        .bind(focus_date)
        .fetch_one(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tính tổng thời gian tập trung: {e}")))?;

        Ok(total)
    }

    async fn list_sessions_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<FocusSession>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT id, user_id, task_id, goal_id, focus_date, started_at, ended_at,
                   planned_seconds, actual_seconds, status, created_at, updated_at, deleted_at
            FROM focus_sessions
            WHERE user_id = $1
              AND deleted_at IS NULL
              AND focus_date BETWEEN $2 AND $3
            ORDER BY started_at ASC
            "#,
        )
        .bind(user_id)
        .bind(start_date)
        .bind(end_date)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải lịch sử tập trung: {e}")))?;

        rows.iter().map(map_session_row).collect()
    }

    async fn list_active_focus_dates(
        &self,
        user_id: Uuid,
        up_to: NaiveDate,
    ) -> Result<Vec<NaiveDate>, DomainError> {
        let dates: Vec<NaiveDate> = sqlx::query_scalar(
            r#"
            SELECT DISTINCT focus_date
            FROM focus_sessions
            WHERE user_id = $1
              AND deleted_at IS NULL
              AND focus_date <= $2
            ORDER BY focus_date DESC
            "#,
        )
        .bind(user_id)
        .bind(up_to)
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tính chuỗi ngày tập trung: {e}")))?;

        Ok(dates)
    }

    async fn list_recent_sessions_with_titles(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> Result<Vec<RecentFocusSession>, DomainError> {
        let rows = sqlx::query(
            r#"
            SELECT fs.id,
                   fs.focus_date,
                   fs.started_at,
                   fs.actual_seconds,
                   fs.status,
                   COALESCE(t.title, g.title) AS linked_title
            FROM focus_sessions fs
            LEFT JOIN tasks t
                   ON t.id = fs.task_id AND t.user_id = fs.user_id
            LEFT JOIN goals g
                   ON g.id = fs.goal_id AND g.user_id = fs.user_id
            WHERE fs.user_id = $1
              AND fs.deleted_at IS NULL
            ORDER BY fs.started_at DESC, fs.id DESC
            LIMIT $2
            "#,
        )
        .bind(user_id)
        .bind(limit.clamp(1, 100))
        .fetch_all(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("Lỗi tải các phiên gần đây: {e}")))?;

        rows.iter()
            .map(|row| {
                let status_raw: String = row
                    .try_get("status")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?;
                Ok(RecentFocusSession {
                    id: row
                        .try_get("id")
                        .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                    focus_date: row
                        .try_get("focus_date")
                        .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                    started_at: row
                        .try_get("started_at")
                        .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                    actual_seconds: row
                        .try_get("actual_seconds")
                        .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                    status: FocusSessionStatus::parse(&status_raw)?,
                    linked_title: row
                        .try_get("linked_title")
                        .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                })
            })
            .collect()
    }
}
