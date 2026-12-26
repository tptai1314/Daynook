use async_trait::async_trait;
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use crate::domain::auth::{
    DefaultLifeAreaSeed, DefaultPreferencesSeed, PasswordResetTokenRecord, RefreshTokenRecord, User,
};
use crate::domain::error::DomainError;
use crate::service::ports::UserRepository;

pub struct PgUserRepo {
    pool: PgPool,
}

impl PgUserRepo {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

#[async_trait]
impl UserRepository for PgUserRepo {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, email, password_hash, display_name, timezone, created_at, updated_at
            FROM users
            WHERE email = $1
            "#,
        )
        .bind(email)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("find_by_email failed: {e}")))?;

        row.map(map_user_row).transpose()
    }

    async fn find_by_id(&self, user_id: Uuid) -> Result<Option<User>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, email, password_hash, display_name, timezone, created_at, updated_at
            FROM users
            WHERE id = $1
            "#,
        )
        .bind(user_id)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("find_by_id failed: {e}")))?;

        row.map(map_user_row).transpose()
    }

    async fn create_user_with_zero_setup(
        &self,
        user: &User,
        preferences: &DefaultPreferencesSeed,
        default_areas: &[DefaultLifeAreaSeed],
    ) -> Result<User, DomainError> {
        let mut tx = self
            .pool
            .begin()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("begin tx failed: {e}")))?;

        let insert_user = sqlx::query(
            r#"
            INSERT INTO users (id, email, password_hash, display_name, timezone, created_at, updated_at)
            VALUES ($1, $2, $3, $4, $5, $6, $7)
            "#,
        )
        .bind(user.id)
        .bind(&user.email)
        .bind(&user.password_hash)
        .bind(&user.display_name)
        .bind(&user.timezone)
        .bind(user.created_at)
        .bind(user.updated_at)
        .execute(&mut *tx)
        .await;

        if let Err(err) = insert_user {
            if is_unique_violation(&err) {
                return Err(DomainError::Conflict(
                    "Email này đã được sử dụng cho một tài khoản khác".to_string(),
                ));
            }
            return Err(DomainError::Infrastructure(format!(
                "insert user failed: {err}"
            )));
        }

        sqlx::query(
            r#"
            INSERT INTO user_preferences (
                user_id,
                aesthetic_mode,
                color_palette,
                theme_mode,
                block_orders,
                pomodoro_alarm_volume,
                goal_group_by_area,
                updated_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
            "#,
        )
        .bind(user.id)
        .bind(&preferences.aesthetic_mode)
        .bind(&preferences.color_palette)
        .bind(&preferences.theme_mode)
        .bind(&preferences.block_orders)
        .bind(preferences.pomodoro_alarm_volume)
        .bind(preferences.goal_group_by_area)
        .bind(user.created_at)
        .execute(&mut *tx)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("insert user_preferences failed: {e}")))?;

        for area in default_areas {
            sqlx::query(
                r#"
                INSERT INTO life_areas (
                    id,
                    user_id,
                    name,
                    color_token,
                    icon,
                    is_default,
                    sort_order,
                    created_at,
                    updated_at
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9)
                "#,
            )
            .bind(area.id)
            .bind(user.id)
            .bind(area.name)
            .bind(area.color_token)
            .bind(area.icon)
            .bind(area.is_default)
            .bind(area.sort_order)
            .bind(user.created_at)
            .bind(user.updated_at)
            .execute(&mut *tx)
            .await
            .map_err(|e| DomainError::Infrastructure(format!("insert life_area failed: {e}")))?;
        }

        tx.commit()
            .await
            .map_err(|e| DomainError::Infrastructure(format!("commit tx failed: {e}")))?;

        Ok(user.clone())
    }

    async fn update_password_hash(
        &self,
        user_id: Uuid,
        new_password_hash: &str,
        updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            UPDATE users
            SET password_hash = $1, updated_at = $2
            WHERE id = $3
            "#,
        )
        .bind(new_password_hash)
        .bind(updated_at)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("update_password_hash failed: {e}")))?;

        Ok(())
    }

    async fn store_refresh_token(&self, token: &RefreshTokenRecord) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO refresh_tokens (id, user_id, token_hash, expires_at, revoked_at, created_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(token.id)
        .bind(token.user_id)
        .bind(&token.token_hash)
        .bind(token.expires_at)
        .bind(token.revoked_at)
        .bind(token.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("store_refresh_token failed: {e}")))?;

        Ok(())
    }

    async fn find_refresh_token_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<RefreshTokenRecord>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, expires_at, revoked_at, created_at
            FROM refresh_tokens
            WHERE token_hash = $1
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("find_refresh_token_by_hash failed: {e}"))
        })?;

        row.map(|r| {
            Ok(RefreshTokenRecord {
                id: r
                    .try_get("id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                user_id: r
                    .try_get("user_id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                token_hash: r
                    .try_get("token_hash")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                expires_at: r
                    .try_get("expires_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                revoked_at: r
                    .try_get("revoked_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                created_at: r
                    .try_get("created_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            })
        })
        .transpose()
    }

    async fn revoke_refresh_token(
        &self,
        token_hash: &str,
        revoked_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            UPDATE refresh_tokens
            SET revoked_at = $1
            WHERE token_hash = $2 AND revoked_at IS NULL
            "#,
        )
        .bind(revoked_at)
        .bind(token_hash)
        .execute(&self.pool)
        .await
        .map_err(|e| DomainError::Infrastructure(format!("revoke_refresh_token failed: {e}")))?;

        Ok(())
    }

    async fn revoke_all_user_refresh_tokens(
        &self,
        user_id: Uuid,
        revoked_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            UPDATE refresh_tokens
            SET revoked_at = $1
            WHERE user_id = $2 AND revoked_at IS NULL
            "#,
        )
        .bind(revoked_at)
        .bind(user_id)
        .execute(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("revoke_all_user_refresh_tokens failed: {e}"))
        })?;

        Ok(())
    }

    async fn store_password_reset_token(
        &self,
        token: &PasswordResetTokenRecord,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            INSERT INTO password_reset_tokens (id, user_id, token_hash, expires_at, used_at, created_at)
            VALUES ($1, $2, $3, $4, $5, $6)
            "#,
        )
        .bind(token.id)
        .bind(token.user_id)
        .bind(&token.token_hash)
        .bind(token.expires_at)
        .bind(token.used_at)
        .bind(token.created_at)
        .execute(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("store_password_reset_token failed: {e}"))
        })?;

        Ok(())
    }

    async fn find_password_reset_token_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<PasswordResetTokenRecord>, DomainError> {
        let row = sqlx::query(
            r#"
            SELECT id, user_id, token_hash, expires_at, used_at, created_at
            FROM password_reset_tokens
            WHERE token_hash = $1
            "#,
        )
        .bind(token_hash)
        .fetch_optional(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("find_password_reset_token_by_hash failed: {e}"))
        })?;

        row.map(|r| {
            Ok(PasswordResetTokenRecord {
                id: r
                    .try_get("id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                user_id: r
                    .try_get("user_id")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                token_hash: r
                    .try_get("token_hash")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                expires_at: r
                    .try_get("expires_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                used_at: r
                    .try_get("used_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
                created_at: r
                    .try_get("created_at")
                    .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
            })
        })
        .transpose()
    }

    async fn mark_password_reset_token_used(
        &self,
        token_id: Uuid,
        used_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        sqlx::query(
            r#"
            UPDATE password_reset_tokens
            SET used_at = $1
            WHERE id = $2 AND used_at IS NULL
            "#,
        )
        .bind(used_at)
        .bind(token_id)
        .execute(&self.pool)
        .await
        .map_err(|e| {
            DomainError::Infrastructure(format!("mark_password_reset_token_used failed: {e}"))
        })?;

        Ok(())
    }
}

fn map_user_row(row: sqlx::postgres::PgRow) -> Result<User, DomainError> {
    Ok(User {
        id: row
            .try_get("id")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        email: row
            .try_get("email")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        password_hash: row
            .try_get("password_hash")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        display_name: row
            .try_get("display_name")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        timezone: row
            .try_get("timezone")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        created_at: row
            .try_get("created_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
        updated_at: row
            .try_get("updated_at")
            .map_err(|e| DomainError::Infrastructure(e.to_string()))?,
    })
}

fn is_unique_violation(err: &sqlx::Error) -> bool {
    matches!(
        err,
        sqlx::Error::Database(db_err) if db_err.code().as_deref() == Some("23505")
    )
}
