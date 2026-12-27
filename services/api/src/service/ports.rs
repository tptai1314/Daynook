use std::collections::HashMap;

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

use crate::domain::analytics::{AnalyticsDataset, ExportWorkbookSnapshot};
use crate::domain::audio::{AudioTrack, FavoriteAudio};
use crate::domain::auth::{
    DefaultLifeAreaSeed, DefaultPreferencesSeed, PasswordResetTokenRecord, RefreshTokenRecord, User,
};
use crate::domain::error::DomainError;
use crate::domain::focus::{FocusSession, RecentFocusSession};
use crate::domain::goal::{Goal, GoalStep, LifeArea};
use crate::domain::habit::{Habit, HabitLog};
use crate::domain::pagination::{Page, PaginationParams};
use crate::domain::planning::{
    WeeklyDayNote, WeeklyPlan, YearlyMonthItem, YearlyMonthSubtask, YearlyPlan,
};
use crate::domain::preferences::UserPreferences;
use crate::domain::sync::{
    FeedbackSubmission, NotificationStatus, SyncEntityChange, SyncOperationInput, SyncPullResult,
};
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

/// Port for Today tasks, subtasks, recurrence rules, and daily notes.
#[async_trait]
pub trait TaskRepository: Send + Sync {
    async fn list_tasks_for_date(
        &self,
        user_id: Uuid,
        scheduled_date: NaiveDate,
    ) -> Result<Vec<Task>, DomainError>;

    async fn list_tasks_in_date_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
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
#[async_trait]
pub trait GoalRepository: Send + Sync {
    async fn list_life_areas(&self, user_id: Uuid) -> Result<Vec<LifeArea>, DomainError>;

    async fn find_life_area_by_id(
        &self,
        user_id: Uuid,
        life_area_id: Uuid,
    ) -> Result<Option<LifeArea>, DomainError>;

    async fn create_life_area(&self, area: &LifeArea) -> Result<LifeArea, DomainError>;

    async fn list_goals_with_steps(&self, user_id: Uuid) -> Result<Vec<Goal>, DomainError>;

    async fn find_goal_by_id(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
    ) -> Result<Option<Goal>, DomainError>;

    async fn create_goal(&self, goal: &Goal) -> Result<Goal, DomainError>;

    async fn update_goal(&self, goal: &Goal) -> Result<Goal, DomainError>;

    /// Atomically soft-deletes the goal, its steps, and all linked active tasks, advancing `sync_seq`.
    async fn soft_delete_goal_cascade(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError>;

    async fn create_goal_step(&self, step: &GoalStep) -> Result<GoalStep, DomainError>;

    async fn update_goal_step_with_task_sync(
        &self,
        step: &GoalStep,
        sync_completion: Option<bool>,
    ) -> Result<GoalStep, DomainError>;

    /// Atomically soft-deletes the goal step and all linked active tasks, advancing `sync_seq`.
    async fn soft_delete_goal_step_cascade(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        step_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError>;

    /// Creates or reschedules the linked Today task for a goal step (2-way synced via `goal_step_id`).
    async fn push_step_to_day(
        &self,
        user_id: Uuid,
        step: &GoalStep,
        scheduled_date: NaiveDate,
        now: DateTime<Utc>,
    ) -> Result<Task, DomainError>;

    /// Returns 28-day daily effort counts per `(goal_id -> (date -> count))` covering completed
    /// `goal_steps`, direct `focus_sessions.goal_id`, and transitive `focus_sessions.task_id -> goal_step_id`.
    async fn get_daily_effort_28d(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<HashMap<Uuid, HashMap<NaiveDate, i32>>, DomainError>;
}

/// Port for Tick/Numeric habits and habit logs.
#[async_trait]
pub trait HabitRepository: Send + Sync {
    async fn list_habits(&self, user_id: Uuid) -> Result<Vec<Habit>, DomainError>;

    async fn find_habit_by_id(
        &self,
        user_id: Uuid,
        habit_id: Uuid,
    ) -> Result<Option<Habit>, DomainError>;

    async fn create_habit(&self, habit: &Habit) -> Result<Habit, DomainError>;

    async fn update_habit(&self, habit: &Habit) -> Result<Habit, DomainError>;

    async fn soft_delete_habit(
        &self,
        user_id: Uuid,
        habit_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError>;

    async fn list_logs_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<HabitLog>, DomainError>;

    /// Atomically upserts a batch of habit log entries belonging to `user_id`.
    async fn bulk_upsert_logs(
        &self,
        user_id: Uuid,
        logs: &[HabitLog],
    ) -> Result<Vec<HabitLog>, DomainError>;
}

/// Port for weekly & yearly plans, notes, and monthly items.
#[async_trait]
pub trait PlanRepository: Send + Sync {
    async fn get_weekly_plan(
        &self,
        user_id: Uuid,
        week_start_date: NaiveDate,
    ) -> Result<Option<WeeklyPlan>, DomainError>;

    async fn upsert_weekly_plan(&self, plan: &WeeklyPlan) -> Result<WeeklyPlan, DomainError>;

    async fn list_weekly_day_notes_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<WeeklyDayNote>, DomainError>;

    async fn upsert_weekly_day_note(
        &self,
        note: &WeeklyDayNote,
    ) -> Result<WeeklyDayNote, DomainError>;

    async fn get_yearly_plan(
        &self,
        user_id: Uuid,
        year: i16,
    ) -> Result<Option<YearlyPlan>, DomainError>;

    async fn upsert_yearly_plan(&self, plan: &YearlyPlan) -> Result<YearlyPlan, DomainError>;

    async fn list_yearly_month_items(
        &self,
        user_id: Uuid,
        yearly_plan_id: Uuid,
    ) -> Result<Vec<YearlyMonthItem>, DomainError>;

    async fn find_yearly_month_item_by_id(
        &self,
        user_id: Uuid,
        item_id: Uuid,
    ) -> Result<Option<YearlyMonthItem>, DomainError>;

    async fn create_yearly_month_item(
        &self,
        item: &YearlyMonthItem,
    ) -> Result<YearlyMonthItem, DomainError>;

    async fn update_yearly_month_item(
        &self,
        item: &YearlyMonthItem,
        replaced_subtasks: Option<&[YearlyMonthSubtask]>,
    ) -> Result<YearlyMonthItem, DomainError>;

    async fn soft_delete_yearly_month_item(
        &self,
        user_id: Uuid,
        item_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError>;
}

/// Port for Pomodoro focus sessions and daily forest queries.
#[async_trait]
pub trait FocusRepository: Send + Sync {
    /// Persists a focus session idempotently on `session.id`.
    async fn create_session(&self, session: &FocusSession) -> Result<FocusSession, DomainError>;

    /// Sums `actual_seconds` for a specific user and local `focus_date`.
    async fn sum_actual_seconds_for_date(
        &self,
        user_id: Uuid,
        focus_date: NaiveDate,
    ) -> Result<i64, DomainError>;

    /// Lists active focus sessions within an inclusive `focus_date` window.
    async fn list_sessions_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<FocusSession>, DomainError>;

    /// Lists distinct local `focus_date` values (<= `up_to`) that have >= 5 min credited focus.
    async fn list_active_focus_dates(
        &self,
        user_id: Uuid,
        up_to: NaiveDate,
    ) -> Result<Vec<NaiveDate>, DomainError>;

    /// Lists most recent sessions enriched with linked task/goal titles in a single query.
    async fn list_recent_sessions_with_titles(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> Result<Vec<RecentFocusSession>, DomainError>;
}

/// Port for multi-timeframe productivity analytics and Excel export snapshots.
#[async_trait]
pub trait AnalyticsRepository: Send + Sync {
    async fn fetch_analytics_dataset(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<AnalyticsDataset, DomainError>;

    async fn fetch_export_snapshot(
        &self,
        user_id: Uuid,
    ) -> Result<ExportWorkbookSnapshot, DomainError>;
}

/// Port for field-level multi-device merge push/pull and idempotent sync log.
#[async_trait]
pub trait SyncRepository: Send + Sync {
    async fn has_processed_op(&self, user_id: Uuid, op_id: Uuid) -> Result<bool, DomainError>;

    async fn apply_field_level_operation(
        &self,
        user_id: Uuid,
        op: &SyncOperationInput,
        now: DateTime<Utc>,
    ) -> Result<Option<SyncEntityChange>, DomainError>;

    async fn get_latest_sync_seq(&self, user_id: Uuid) -> Result<i64, DomainError>;

    async fn pull_changes_since(
        &self,
        user_id: Uuid,
        since_seq: i64,
        limit: i64,
    ) -> Result<SyncPullResult, DomainError>;
}

/// Port for user preferences (aesthetic mode, palette, theme, 4-screen block orders, alarm volume).
#[async_trait]
pub trait PreferencesRepository: Send + Sync {
    async fn get_preferences(&self, user_id: Uuid) -> Result<Option<UserPreferences>, DomainError>;

    async fn upsert_preferences(
        &self,
        prefs: &UserPreferences,
    ) -> Result<UserPreferences, DomainError>;
}

/// Port for built-in audio tracks and user favorite audios.
#[async_trait]
pub trait AudioRepository: Send + Sync {
    async fn list_builtin_tracks(&self) -> Result<Vec<AudioTrack>, DomainError>;

    async fn find_builtin_track_by_id(
        &self,
        track_id: Uuid,
    ) -> Result<Option<AudioTrack>, DomainError>;

    async fn list_favorite_audios(&self, user_id: Uuid) -> Result<Vec<FavoriteAudio>, DomainError>;

    async fn create_favorite_audio(
        &self,
        favorite: &FavoriteAudio,
    ) -> Result<FavoriteAudio, DomainError>;

    async fn soft_delete_favorite_audio(
        &self,
        user_id: Uuid,
        favorite_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError>;
}

/// Port for in-app support tutorials and feedback/bug persistence.
#[async_trait]
pub trait SupportRepository: Send + Sync {
    async fn create_feedback(
        &self,
        submission: &FeedbackSubmission,
    ) -> Result<FeedbackSubmission, DomainError>;

    async fn update_feedback_notification_status(
        &self,
        submission_id: Uuid,
        status: NotificationStatus,
    ) -> Result<(), DomainError>;
}

/// Optional outbound notifier port for feedback/bug reports.
#[async_trait]
pub trait FeedbackNotifier: Send + Sync {
    async fn notify_feedback(
        &self,
        submission: &FeedbackSubmission,
    ) -> Result<NotificationStatus, DomainError>;
}
