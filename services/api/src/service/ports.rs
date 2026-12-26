use async_trait::async_trait;
use chrono::{DateTime, Utc};
use uuid::Uuid;

use crate::domain::auth::{
    DefaultLifeAreaSeed, DefaultPreferencesSeed, PasswordResetTokenRecord, RefreshTokenRecord, User,
};
use crate::domain::error::DomainError;

/// Clean Architecture Repository Port for authentication, users, tokens, and zero-setup seeding.
#[async_trait]
pub trait UserRepository: Send + Sync {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, DomainError>;

    async fn find_by_id(&self, user_id: Uuid) -> Result<Option<User>, DomainError>;

    /// Atomically creates the user together with default `user_preferences` and the
    /// 6 default Vietnamese `life_areas`.
    async fn create_user_with_zero_setup(
        &self,
        user: &User,
        preferences: &DefaultPreferencesSeed,
        default_areas: &[DefaultLifeAreaSeed],
    ) -> Result<User, DomainError>;

    async fn update_password_hash(
        &self,
        user_id: Uuid,
        new_password_hash: &str,
        updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError>;

    async fn store_refresh_token(&self, token: &RefreshTokenRecord) -> Result<(), DomainError>;

    async fn find_refresh_token_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<RefreshTokenRecord>, DomainError>;

    async fn revoke_refresh_token(
        &self,
        token_hash: &str,
        revoked_at: DateTime<Utc>,
    ) -> Result<(), DomainError>;

    async fn revoke_all_user_refresh_tokens(
        &self,
        user_id: Uuid,
        revoked_at: DateTime<Utc>,
    ) -> Result<(), DomainError>;

    async fn store_password_reset_token(
        &self,
        token: &PasswordResetTokenRecord,
    ) -> Result<(), DomainError>;

    async fn find_password_reset_token_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<PasswordResetTokenRecord>, DomainError>;

    async fn mark_password_reset_token_used(
        &self,
        token_id: Uuid,
        used_at: DateTime<Utc>,
    ) -> Result<(), DomainError>;
}

/// Optional outbound email notifier port (SMTP / Mailpit).
#[async_trait]
pub trait EmailNotifier: Send + Sync {
    async fn send_password_reset_email(
        &self,
        recipient_email: &str,
        reset_link: &str,
    ) -> Result<(), DomainError>;

    async fn send_feedback_notification(
        &self,
        category: &str,
        subject: &str,
        message: &str,
        user_email: &str,
    ) -> Result<(), DomainError>;
}

/// Optional outbound webhook notifier port (feedback/bug report forwarding).
#[async_trait]
pub trait WebhookNotifier: Send + Sync {
    async fn send_feedback_webhook(
        &self,
        category: &str,
        subject: &str,
        message: &str,
        user_id: Uuid,
    ) -> Result<(), DomainError>;
}

// ----------------------------------------------------------------------------
// Domain Module Repository Ports
// ----------------------------------------------------------------------------

/// Port for user theme, palette, block order, and Pomodoro alarm preferences.
pub trait PreferencesRepository: Send + Sync {}

/// Port for Today tasks, subtasks, recurrence rules, and daily notes.
pub trait TaskRepository: Send + Sync {}

/// Port for life areas, goals, and goal steps with 2-way task linkage.
pub trait GoalRepository: Send + Sync {}

/// Port for Tick/Numeric habits and habit logs.
pub trait HabitRepository: Send + Sync {}

/// Port for weekly & yearly plans, notes, and monthly items.
pub trait PlanRepository: Send + Sync {}

/// Port for Pomodoro focus sessions and daily forest queries.
pub trait FocusRepository: Send + Sync {}

/// Port for multi-timeframe productivity analytics and Excel export snapshots.
pub trait AnalyticsRepository: Send + Sync {}

/// Port for field-level multi-device merge push/pull and idempotent sync log.
pub trait SyncRepository: Send + Sync {}

/// Port for built-in audio tracks and user favorite audios.
pub trait AudioRepository: Send + Sync {}

/// Port for in-app support tutorials and feedback/bug persistence.
pub trait SupportRepository: Send + Sync {}
