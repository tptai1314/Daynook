use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::domain::auth::{
    DefaultLifeAreaSeed, DefaultPreferencesSeed, PasswordResetTokenRecord, RefreshTokenRecord, User,
};
use crate::domain::error::DomainError;
use crate::domain::pagination::{Page, PaginationParams};
use crate::domain::task::{DailyNote, MovedBacklogTask, RecurrenceRule, Subtask, Task};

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
#[async_trait]
pub trait TaskRepository: Send + Sync {
    async fn list_tasks_for_date(
        &self,
        user_id: Uuid,
        scheduled_date: NaiveDate,
    ) -> Result<Vec<Task>, DomainError>;

    async fn count_overdue_backlog(
        &self,
        user_id: Uuid,
        before_date: NaiveDate,
    ) -> Result<i64, DomainError>;

    async fn find_task_by_id(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        include_deleted: bool,
    ) -> Result<Option<Task>, DomainError>;

    async fn create_task(&self, task: &Task) -> Result<Task, DomainError>;

    async fn update_task(&self, task: &Task) -> Result<Task, DomainError>;

    async fn soft_delete_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError>;

    async fn restore_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        restored_at: DateTime<Utc>,
    ) -> Result<Option<Task>, DomainError>;

    async fn update_task_orders(
        &self,
        user_id: Uuid,
        orders: &[(Uuid, f64)],
        updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError>;

    async fn rollover_backlog(
        &self,
        user_id: Uuid,
        target_date: NaiveDate,
        updated_at: DateTime<Utc>,
    ) -> Result<Vec<MovedBacklogTask>, DomainError>;

    async fn create_subtask(&self, subtask: &Subtask) -> Result<Subtask, DomainError>;

    async fn update_subtask(&self, subtask: &Subtask) -> Result<Subtask, DomainError>;

    async fn soft_delete_subtask(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        subtask_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError>;

    async fn create_recurrence_rule(
        &self,
        rule: &RecurrenceRule,
    ) -> Result<RecurrenceRule, DomainError>;

    async fn list_recurrence_rules(&self, user_id: Uuid) -> Result<Vec<RecurrenceRule>, DomainError>;

    async fn list_recurrence_rules_paginated(
        &self,
        user_id: Uuid,
        pagination: PaginationParams,
    ) -> Result<Page<RecurrenceRule>, DomainError> {
        let all = self.list_recurrence_rules(user_id).await?;
        let total = u64::try_from(all.len()).unwrap_or(0);
        let start = usize::try_from(pagination.offset).unwrap_or(usize::MAX);
        let limit = usize::try_from(pagination.limit).unwrap_or(50);
        let items = all.into_iter().skip(start).take(limit).collect();
        Ok(Page {
            items,
            total,
            limit: pagination.limit,
            offset: pagination.offset,
        })
    }

    async fn find_recurrence_rule_by_id(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
    ) -> Result<Option<RecurrenceRule>, DomainError>;

    async fn update_recurrence_rule(
        &self,
        rule: &RecurrenceRule,
    ) -> Result<RecurrenceRule, DomainError>;

    async fn soft_delete_recurrence_rule(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError>;

    /// Checks whether any task (active or soft-deleted) was already generated for `(rule_id, occurrence_date)`.
    async fn has_recurrence_occurrence(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
        occurrence_date: NaiveDate,
    ) -> Result<bool, DomainError>;

    async fn get_daily_note(
        &self,
        user_id: Uuid,
        note_date: NaiveDate,
    ) -> Result<Option<DailyNote>, DomainError>;

    async fn upsert_daily_note(&self, note: &DailyNote) -> Result<DailyNote, DomainError>;

    /// 2-way synchronization hook updating a linked `goal_step`'s completion status when a synced task toggles.
    async fn sync_goal_step_completion(
        &self,
        user_id: Uuid,
        goal_step_id: Uuid,
        is_completed: bool,
        completed_at: Option<DateTime<Utc>>,
        updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError>;
}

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
