#![allow(clippy::panic)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::body::Body;
use axum::http::{header, Method, Request, StatusCode};
use chrono::{DateTime, Duration, Utc};
use daynook_api::config::AppConfig;
use daynook_api::domain::analytics::{AnalyticsDataset, ExportWorkbookSnapshot};
use daynook_api::domain::audio::{AudioTrack, FavoriteAudio};
use daynook_api::domain::auth::{
    DefaultLifeAreaSeed, DefaultPreferencesSeed, PasswordResetTokenRecord, RefreshTokenRecord, User,
};
use daynook_api::domain::clock::{Clock, SystemClock};
use daynook_api::domain::error::DomainError;
use daynook_api::domain::focus::{FocusSession, RecentFocusSession};
use daynook_api::domain::goal::{Goal, GoalStep, LifeArea};
use daynook_api::domain::habit::{Habit, HabitLog};
use daynook_api::domain::planning::{
    WeeklyDayNote, WeeklyPlan, YearlyMonthItem, YearlyMonthSubtask, YearlyPlan,
};
use daynook_api::domain::preferences::UserPreferences;
use daynook_api::domain::sync::{
    FeedbackSubmission, NotificationStatus, SyncEntityChange, SyncOperationInput, SyncPullResult,
};
use daynook_api::domain::task::{DailyNote, MovedBacklogTask, RecurrenceRule, Subtask, Task};
use daynook_api::presentation::middleware::auth::AppState;
use daynook_api::presentation::router::build_router;
use daynook_api::service::analytics_service::AnalyticsService;
use daynook_api::service::audio_service::AudioService;
use daynook_api::service::auth_service::{AuthService, AuthSettings};
use daynook_api::service::export_service::ExportService;
use daynook_api::service::focus_service::FocusService;
use daynook_api::service::goal_service::GoalService;
use daynook_api::service::habit_service::HabitService;
use daynook_api::service::plan_service::PlanService;
use daynook_api::service::ports::{
    AnalyticsRepository, AudioRepository, EmailNotifier, FocusRepository, GoalRepository,
    HabitRepository, PlanRepository, PreferencesRepository, SupportRepository, SyncRepository,
    TaskRepository, UserRepository,
};
use daynook_api::service::preferences_service::PreferencesService;
use daynook_api::service::support_service::SupportService;
use daynook_api::service::sync_service::SyncService;
use daynook_api::service::task_service::TaskService;
use http_body_util::BodyExt;
use tower::ServiceExt;
use uuid::Uuid;

#[derive(Default)]
struct FakeDb {
    users: HashMap<Uuid, User>,
    preferences: HashMap<Uuid, DefaultPreferencesSeed>,
    life_areas: HashMap<Uuid, Vec<DefaultLifeAreaSeed>>,
    refresh_tokens: HashMap<String, RefreshTokenRecord>,
    reset_tokens: HashMap<String, PasswordResetTokenRecord>,
}

#[derive(Default)]
struct FakeUserRepo {
    db: Mutex<FakeDb>,
}

impl FakeUserRepo {
    fn lock_db(&self) -> std::sync::MutexGuard<'_, FakeDb> {
        self.db.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn seeded_areas_for(&self, user_id: Uuid) -> Vec<DefaultLifeAreaSeed> {
        self.lock_db()
            .life_areas
            .get(&user_id)
            .cloned()
            .unwrap_or_default()
    }

    fn has_preferences(&self, user_id: Uuid) -> bool {
        self.lock_db().preferences.contains_key(&user_id)
    }

    fn active_refresh_count(&self, user_id: Uuid) -> usize {
        let now = Utc::now();
        self.lock_db()
            .refresh_tokens
            .values()
            .filter(|t| t.user_id == user_id && t.is_active(now))
            .count()
    }

    fn expire_all_reset_tokens(&self) {
        let past = Utc::now() - Duration::minutes(1);
        for token in self.lock_db().reset_tokens.values_mut() {
            token.expires_at = past;
        }
    }
}

#[async_trait]
impl UserRepository for FakeUserRepo {
    async fn find_by_email(&self, email: &str) -> Result<Option<User>, DomainError> {
        Ok(self
            .lock_db()
            .users
            .values()
            .find(|u| u.email == email)
            .cloned())
    }

    async fn find_by_id(&self, user_id: Uuid) -> Result<Option<User>, DomainError> {
        Ok(self.lock_db().users.get(&user_id).cloned())
    }

    async fn create_user_with_zero_setup(
        &self,
        user: &User,
        preferences: &DefaultPreferencesSeed,
        default_areas: &[DefaultLifeAreaSeed],
    ) -> Result<User, DomainError> {
        let mut db = self.lock_db();
        if db.users.values().any(|u| u.email == user.email) {
            return Err(DomainError::Conflict("Email đã tồn tại".to_string()));
        }
        db.users.insert(user.id, user.clone());
        db.preferences.insert(user.id, preferences.clone());
        db.life_areas.insert(user.id, default_areas.to_vec());
        Ok(user.clone())
    }

    async fn update_password_hash(
        &self,
        user_id: Uuid,
        new_password_hash: &str,
        updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        let mut db = self.lock_db();
        if let Some(user) = db.users.get_mut(&user_id) {
            user.password_hash = new_password_hash.to_string();
            user.updated_at = updated_at;
        }
        Ok(())
    }

    async fn store_refresh_token(&self, token: &RefreshTokenRecord) -> Result<(), DomainError> {
        self.lock_db()
            .refresh_tokens
            .insert(token.token_hash.clone(), token.clone());
        Ok(())
    }

    async fn find_refresh_token_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<RefreshTokenRecord>, DomainError> {
        Ok(self.lock_db().refresh_tokens.get(token_hash).cloned())
    }

    async fn revoke_refresh_token(
        &self,
        token_hash: &str,
        revoked_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        if let Some(record) = self.lock_db().refresh_tokens.get_mut(token_hash) {
            record.revoked_at = Some(revoked_at);
        }
        Ok(())
    }

    async fn revoke_all_user_refresh_tokens(
        &self,
        user_id: Uuid,
        revoked_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        for record in self.lock_db().refresh_tokens.values_mut() {
            if record.user_id == user_id && record.revoked_at.is_none() {
                record.revoked_at = Some(revoked_at);
            }
        }
        Ok(())
    }

    async fn store_password_reset_token(
        &self,
        token: &PasswordResetTokenRecord,
    ) -> Result<(), DomainError> {
        self.lock_db()
            .reset_tokens
            .insert(token.token_hash.clone(), token.clone());
        Ok(())
    }

    async fn find_password_reset_token_by_hash(
        &self,
        token_hash: &str,
    ) -> Result<Option<PasswordResetTokenRecord>, DomainError> {
        Ok(self.lock_db().reset_tokens.get(token_hash).cloned())
    }

    async fn mark_password_reset_token_used(
        &self,
        token_id: Uuid,
        used_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        for record in self.lock_db().reset_tokens.values_mut() {
            if record.id == token_id {
                record.used_at = Some(used_at);
            }
        }
        Ok(())
    }
}

#[derive(Default)]
struct FakeEmailNotifier {
    sent_reset_links: Mutex<Vec<(String, String)>>,
}

impl FakeEmailNotifier {
    fn reset_links(&self) -> Vec<(String, String)> {
        self.sent_reset_links
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

#[async_trait]
impl EmailNotifier for FakeEmailNotifier {
    async fn send_password_reset_email(
        &self,
        recipient_email: &str,
        reset_link: &str,
    ) -> Result<(), DomainError> {
        self.sent_reset_links
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push((recipient_email.to_string(), reset_link.to_string()));
        Ok(())
    }

    async fn send_feedback_notification(
        &self,
        _category: &str,
        _subject: &str,
        _message: &str,
        _user_email: &str,
    ) -> Result<(), DomainError> {
        Ok(())
    }
}

struct FakeClock {
    current: Mutex<DateTime<Utc>>,
}

impl FakeClock {
    fn new(initial: DateTime<Utc>) -> Self {
        Self {
            current: Mutex::new(initial),
        }
    }

    fn advance(&self, delta: Duration) {
        let mut guard = self.current.lock().unwrap_or_else(|e| e.into_inner());
        *guard += delta;
    }
}

impl Clock for FakeClock {
    fn now_utc(&self) -> DateTime<Utc> {
        *self.current.lock().unwrap_or_else(|e| e.into_inner())
    }
}

fn build_test_service_with_clock(
    clock: Arc<FakeClock>,
    max_attempts: u32,
    window_secs: u64,
) -> (AuthService, Arc<FakeUserRepo>, Arc<FakeEmailNotifier>) {
    let repo = Arc::new(FakeUserRepo::default());
    let notifier = Arc::new(FakeEmailNotifier::default());
    let settings = AuthSettings {
        jwt_secret: "unit_test_jwt_secret_not_for_production_01".to_string(),
        jwt_refresh_secret: "unit_test_refresh_secret_not_for_prod_02".to_string(),
        access_token_ttl_minutes: 15,
        refresh_token_ttl_days: 14,
        password_reset_ttl_minutes: 30,
        app_public_url: "http://localhost:3000".to_string(),
        rate_limit_max_attempts: max_attempts,
        rate_limit_window_secs: window_secs,
    };
    let service = AuthService::with_clock(repo.clone(), notifier.clone(), clock, settings);
    (service, repo, notifier)
}

fn build_test_service() -> (AuthService, Arc<FakeUserRepo>, Arc<FakeEmailNotifier>) {
    let clock = Arc::new(FakeClock::new(Utc::now()));
    build_test_service_with_clock(clock, 5, 60)
}

#[tokio::test]
async fn register_seeds_zero_setup_workspace_and_issues_valid_tokens() {
    let (service, repo, _) = build_test_service();

    let session = service
        .register(
            "  Minh.Nguyen@Example.COM ",
            "MatKhauAnToan123!",
            Some("  Minh Nguyễn "),
            Some("Asia/Ho_Chi_Minh"),
        )
        .await;

    assert!(session.is_ok(), "register should succeed");
    let Ok(session) = session else {
        return;
    };

    assert_eq!(session.profile.email, "minh.nguyen@example.com");
    assert_eq!(session.profile.display_name, "Minh Nguyễn");
    assert_eq!(session.profile.timezone, "Asia/Ho_Chi_Minh");

    // Zero-setup check: default preferences + 6 default Vietnamese life areas
    assert!(repo.has_preferences(session.profile.id));
    let areas = repo.seeded_areas_for(session.profile.id);
    assert_eq!(areas.len(), 6);
    let area_names: Vec<&str> = areas.iter().map(|a| a.name).collect();
    assert_eq!(
        area_names,
        vec![
            "Sức khỏe",
            "Tài chính",
            "Sự nghiệp",
            "Phát triển bản thân",
            "Mối quan hệ",
            "Học tập",
        ]
    );
    assert!(areas.iter().all(|a| a.is_default));

    // Verify password stored as Argon2id hash (not plaintext)
    let stored = repo.find_by_id(session.profile.id).await.ok().flatten();
    assert!(stored.is_some());
    if let Some(u) = stored {
        assert!(u.password_hash.starts_with("$argon2id$"));
        assert_ne!(u.password_hash, "MatKhauAnToan123!");
    }

    // Verify JWT access token decodes to the registered user
    let claims = service.verify_access_token(&session.tokens.access_token);
    assert!(claims.is_ok());
    if let Ok(c) = claims {
        assert_eq!(c.sub, session.profile.id);
        assert_eq!(c.email, "minh.nguyen@example.com");
    }
}

#[tokio::test]
async fn register_rejects_invalid_fields_and_duplicate_email() {
    let (service, _, _) = build_test_service();

    let bad = service
        .register("not-an-email", "123", Some(&"a".repeat(101)), Some("Invalid/TZ"))
        .await;
    assert!(matches!(bad, Err(DomainError::Validation { .. })));
    if let Err(DomainError::Validation { field_errors, .. }) = bad {
        assert!(field_errors.contains_key("email"));
        assert!(field_errors.contains_key("password"));
        assert!(field_errors.contains_key("display_name"));
        assert!(field_errors.contains_key("timezone"));
    }

    let first = service
        .register("dup@example.com", "ValidPass123!", None, None)
        .await;
    assert!(first.is_ok());

    let duplicate = service
        .register("DUP@example.com", "ValidPass123!", None, None)
        .await;
    assert!(matches!(duplicate, Err(DomainError::Conflict(_))));
}

#[tokio::test]
async fn login_verifies_argon2_password_and_rejects_wrong_credentials() {
    let (service, _, _) = build_test_service();
    let _ = service
        .register("user@example.com", "CorrectPass123", Some("Lan"), None)
        .await;

    let ok_login = service.login("USER@example.com", "CorrectPass123").await;
    assert!(ok_login.is_ok());

    let wrong_pw = service.login("user@example.com", "WrongPass123").await;
    assert!(matches!(wrong_pw, Err(DomainError::Unauthorized(_))));

    let unknown_email = service.login("ghost@example.com", "CorrectPass123").await;
    assert!(matches!(unknown_email, Err(DomainError::Unauthorized(_))));
}

#[tokio::test]
async fn refresh_rotates_tokens_and_rejects_reused_or_logged_out_tokens() {
    let (service, repo, _) = build_test_service();
    let Ok(session) = service
        .register("rotate@example.com", "RotatePass123", None, None)
        .await
    else {
        panic!("expected register to succeed");
    };

    let old_refresh = session.tokens.refresh_token.clone();
    let rotated = service.refresh(&old_refresh).await;
    assert!(rotated.is_ok());
    let Ok(new_tokens) = rotated else {
        return;
    };
    assert_ne!(new_tokens.refresh_token, old_refresh);
    assert_eq!(repo.active_refresh_count(session.profile.id), 1);

    // Reusing old revoked refresh token must fail and revoke all active sessions
    let reuse = service.refresh(&old_refresh).await;
    assert!(matches!(reuse, Err(DomainError::Unauthorized(_))));
    assert_eq!(repo.active_refresh_count(session.profile.id), 0);

    // Login again and test logout revocation
    let Ok(session2) = service.login("rotate@example.com", "RotatePass123").await else {
        panic!("expected login to succeed");
    };
    assert_eq!(repo.active_refresh_count(session.profile.id), 1);
    assert!(service
        .logout(Some(&session2.tokens.refresh_token))
        .await
        .is_ok());
    assert_eq!(repo.active_refresh_count(session.profile.id), 0);
}

#[tokio::test]
async fn change_password_validates_current_password_and_revokes_other_sessions() {
    let (service, repo, _) = build_test_service();
    let Ok(session1) = service
        .register("change@example.com", "OldPassword123", None, None)
        .await
    else {
        panic!("expected register to succeed");
    };
    let Ok(session2) = service
        .login("change@example.com", "OldPassword123")
        .await
    else {
        panic!("expected second login to succeed");
    };
    assert_eq!(repo.active_refresh_count(session1.profile.id), 2);

    // Wrong current password must fail
    let bad = service
        .change_password(session1.profile.id, "NotOldPass", "NewPassword456")
        .await;
    assert!(matches!(bad, Err(DomainError::Unauthorized(_))));

    // Valid password change revokes all old sessions and issues 1 new session
    let changed = service
        .change_password(session1.profile.id, "OldPassword123", "NewPassword456")
        .await;
    assert!(changed.is_ok());
    assert_eq!(repo.active_refresh_count(session1.profile.id), 1);

    // Old refresh token from session2 is no longer valid
    assert!(matches!(
        service.refresh(&session2.tokens.refresh_token).await,
        Err(DomainError::Unauthorized(_))
    ));

    // Old password rejected, new password accepted
    assert!(service
        .login("change@example.com", "OldPassword123")
        .await
        .is_err());
    assert!(service
        .login("change@example.com", "NewPassword456")
        .await
        .is_ok());
}

#[tokio::test]
async fn forgot_and_reset_password_flow_is_single_use_and_time_limited() {
    let (service, repo, notifier) = build_test_service();
    let Ok(session) = service
        .register("reset@example.com", "InitialPass123", None, None)
        .await
    else {
        panic!("expected register to succeed");
    };

    // Unknown email succeeds generically without dispatching email
    assert!(service.forgot_password("unknown@example.com").await.is_ok());
    assert!(notifier.reset_links().is_empty());

    // Known email dispatches reset link containing token
    assert!(service.forgot_password("reset@example.com").await.is_ok());
    let links = notifier.reset_links();
    assert_eq!(links.len(), 1);
    let raw_token = links[0]
        .1
        .split("token=")
        .nth(1)
        .unwrap_or_default()
        .to_string();
    assert!(raw_token.len() >= 32);

    // Reset password succeeds, revokes sessions, and consumes token
    assert!(service
        .reset_password(&raw_token, "BrandNewPass789")
        .await
        .is_ok());
    assert_eq!(repo.active_refresh_count(session.profile.id), 0);

    // Reusing the same token must fail
    let second_use = service
        .reset_password(&raw_token, "AnotherPass999")
        .await;
    assert!(matches!(second_use, Err(DomainError::Validation { .. })));

    // Expired token must fail
    assert!(service.forgot_password("reset@example.com").await.is_ok());
    let links2 = notifier.reset_links();
    let expired_token = links2[1]
        .1
        .split("token=")
        .nth(1)
        .unwrap_or_default()
        .to_string();
    repo.expire_all_reset_tokens();
    let expired_res = service
        .reset_password(&expired_token, "AnotherPass999")
        .await;
    assert!(matches!(expired_res, Err(DomainError::Validation { .. })));

    // Login works with the newly reset password
    assert!(service
        .login("reset@example.com", "BrandNewPass789")
        .await
        .is_ok());
}

struct NoopTaskRepo;

#[async_trait]
impl TaskRepository for NoopTaskRepo {
    async fn list_tasks_for_date(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
    ) -> Result<Vec<Task>, DomainError> {
        Ok(vec![])
    }
    async fn list_tasks_in_date_range(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
        _: chrono::NaiveDate,
    ) -> Result<Vec<Task>, DomainError> {
        Ok(vec![])
    }
    async fn count_overdue_backlog(&self, _: Uuid, _: chrono::NaiveDate) -> Result<i64, DomainError> {
        Ok(0)
    }
    async fn find_task_by_id(&self, _: Uuid, _: Uuid, _: bool) -> Result<Option<Task>, DomainError> {
        Ok(None)
    }
    async fn create_task(&self, task: &Task) -> Result<Task, DomainError> {
        Ok(task.clone())
    }
    async fn update_task(&self, task: &Task) -> Result<Task, DomainError> {
        Ok(task.clone())
    }
    async fn soft_delete_task(&self, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn restore_task(
        &self,
        _: Uuid,
        _: Uuid,
        _: DateTime<Utc>,
    ) -> Result<Option<Task>, DomainError> {
        Ok(None)
    }
    async fn update_task_orders(
        &self,
        _: Uuid,
        _: &[(Uuid, f64)],
        _: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        Ok(())
    }
    async fn rollover_backlog(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
        _: DateTime<Utc>,
    ) -> Result<Vec<MovedBacklogTask>, DomainError> {
        Ok(vec![])
    }
    async fn create_subtask(&self, sub: &Subtask) -> Result<Subtask, DomainError> {
        Ok(sub.clone())
    }
    async fn update_subtask(&self, sub: &Subtask) -> Result<Subtask, DomainError> {
        Ok(sub.clone())
    }
    async fn soft_delete_subtask(
        &self,
        _: Uuid,
        _: Uuid,
        _: Uuid,
        _: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn create_recurrence_rule(&self, r: &RecurrenceRule) -> Result<RecurrenceRule, DomainError> {
        Ok(r.clone())
    }
    async fn list_recurrence_rules(&self, _: Uuid) -> Result<Vec<RecurrenceRule>, DomainError> {
        Ok(vec![])
    }
    async fn find_recurrence_rule_by_id(
        &self,
        _: Uuid,
        _: Uuid,
    ) -> Result<Option<RecurrenceRule>, DomainError> {
        Ok(None)
    }
    async fn update_recurrence_rule(&self, r: &RecurrenceRule) -> Result<RecurrenceRule, DomainError> {
        Ok(r.clone())
    }
    async fn soft_delete_recurrence_rule(
        &self,
        _: Uuid,
        _: Uuid,
        _: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn has_recurrence_occurrence(
        &self,
        _: Uuid,
        _: Uuid,
        _: chrono::NaiveDate,
    ) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn get_daily_note(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
    ) -> Result<Option<DailyNote>, DomainError> {
        Ok(None)
    }
    async fn upsert_daily_note(&self, note: &DailyNote) -> Result<DailyNote, DomainError> {
        Ok(note.clone())
    }
    async fn sync_goal_step_completion(
        &self,
        _: Uuid,
        _: Uuid,
        _: bool,
        _: Option<DateTime<Utc>>,
        _: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        Ok(())
    }
}

struct NoopGoalRepo;

#[async_trait]
impl GoalRepository for NoopGoalRepo {
    async fn list_life_areas(&self, _: Uuid) -> Result<Vec<LifeArea>, DomainError> {
        Ok(vec![])
    }
    async fn find_life_area_by_id(&self, _: Uuid, _: Uuid) -> Result<Option<LifeArea>, DomainError> {
        Ok(None)
    }
    async fn create_life_area(&self, a: &LifeArea) -> Result<LifeArea, DomainError> {
        Ok(a.clone())
    }
    async fn list_goals_with_steps(&self, _: Uuid) -> Result<Vec<Goal>, DomainError> {
        Ok(vec![])
    }
    async fn find_goal_by_id(&self, _: Uuid, _: Uuid) -> Result<Option<Goal>, DomainError> {
        Ok(None)
    }
    async fn create_goal(&self, g: &Goal) -> Result<Goal, DomainError> {
        Ok(g.clone())
    }
    async fn update_goal(&self, g: &Goal) -> Result<Goal, DomainError> {
        Ok(g.clone())
    }
    async fn soft_delete_goal_cascade(&self, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn create_goal_step(&self, s: &GoalStep) -> Result<GoalStep, DomainError> {
        Ok(s.clone())
    }
    async fn update_goal_step_with_task_sync(&self, s: &GoalStep, _: Option<bool>) -> Result<GoalStep, DomainError> {
        Ok(s.clone())
    }
    async fn soft_delete_goal_step_cascade(&self, _: Uuid, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn push_step_to_day(
        &self,
        _: Uuid,
        _: &GoalStep,
        _: chrono::NaiveDate,
        _: DateTime<Utc>,
    ) -> Result<Task, DomainError> {
        Err(DomainError::NotFound("noop".to_string()))
    }
    async fn get_daily_effort_28d(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
        _: chrono::NaiveDate,
    ) -> Result<HashMap<Uuid, HashMap<chrono::NaiveDate, i32>>, DomainError> {
        Ok(HashMap::new())
    }
}

struct NoopPlanRepo;

#[async_trait]
impl PlanRepository for NoopPlanRepo {
    async fn get_weekly_plan(&self, _: Uuid, _: chrono::NaiveDate) -> Result<Option<WeeklyPlan>, DomainError> {
        Ok(None)
    }
    async fn upsert_weekly_plan(&self, p: &WeeklyPlan) -> Result<WeeklyPlan, DomainError> {
        Ok(p.clone())
    }
    async fn list_weekly_day_notes_in_range(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
        _: chrono::NaiveDate,
    ) -> Result<Vec<WeeklyDayNote>, DomainError> {
        Ok(vec![])
    }
    async fn upsert_weekly_day_note(&self, n: &WeeklyDayNote) -> Result<WeeklyDayNote, DomainError> {
        Ok(n.clone())
    }
    async fn get_yearly_plan(&self, _: Uuid, _: i16) -> Result<Option<YearlyPlan>, DomainError> {
        Ok(None)
    }
    async fn upsert_yearly_plan(&self, p: &YearlyPlan) -> Result<YearlyPlan, DomainError> {
        Ok(p.clone())
    }
    async fn list_yearly_month_items(&self, _: Uuid, _: Uuid) -> Result<Vec<YearlyMonthItem>, DomainError> {
        Ok(vec![])
    }
    async fn find_yearly_month_item_by_id(&self, _: Uuid, _: Uuid) -> Result<Option<YearlyMonthItem>, DomainError> {
        Ok(None)
    }
    async fn create_yearly_month_item(&self, i: &YearlyMonthItem) -> Result<YearlyMonthItem, DomainError> {
        Ok(i.clone())
    }
    async fn update_yearly_month_item(
        &self,
        i: &YearlyMonthItem,
        _: Option<&[YearlyMonthSubtask]>,
    ) -> Result<YearlyMonthItem, DomainError> {
        Ok(i.clone())
    }
    async fn soft_delete_yearly_month_item(&self, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<bool, DomainError> {
        Ok(false)
    }
}

struct NoopHabitRepo;

#[async_trait]
impl HabitRepository for NoopHabitRepo {
    async fn list_habits(&self, _: Uuid) -> Result<Vec<Habit>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_habit_by_id(&self, _: Uuid, _: Uuid) -> Result<Option<Habit>, DomainError> {
        Ok(None)
    }
    async fn create_habit(&self, h: &Habit) -> Result<Habit, DomainError> {
        Ok(h.clone())
    }
    async fn update_habit(&self, h: &Habit) -> Result<Habit, DomainError> {
        Ok(h.clone())
    }
    async fn soft_delete_habit(&self, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn list_logs_in_range(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
        _: chrono::NaiveDate,
    ) -> Result<Vec<HabitLog>, DomainError> {
        Ok(Vec::new())
    }
    async fn bulk_upsert_logs(&self, _: Uuid, _: &[HabitLog]) -> Result<Vec<HabitLog>, DomainError> {
        Ok(Vec::new())
    }
}

struct NoopFocusRepo;

#[async_trait]
impl FocusRepository for NoopFocusRepo {
    async fn create_session(&self, s: &FocusSession) -> Result<FocusSession, DomainError> {
        Ok(s.clone())
    }
    async fn sum_actual_seconds_for_date(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
    ) -> Result<i64, DomainError> {
        Ok(0)
    }
    async fn list_sessions_in_range(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
        _: chrono::NaiveDate,
    ) -> Result<Vec<FocusSession>, DomainError> {
        Ok(Vec::new())
    }
    async fn list_active_focus_dates(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
    ) -> Result<Vec<chrono::NaiveDate>, DomainError> {
        Ok(Vec::new())
    }
    async fn list_recent_sessions_with_titles(
        &self,
        _: Uuid,
        _: i64,
    ) -> Result<Vec<RecentFocusSession>, DomainError> {
        Ok(Vec::new())
    }
}

struct NoopSyncAnalyticsRepo;

#[async_trait]
impl AnalyticsRepository for NoopSyncAnalyticsRepo {
    async fn fetch_analytics_dataset(
        &self,
        _: Uuid,
        _: chrono::NaiveDate,
        _: chrono::NaiveDate,
    ) -> Result<AnalyticsDataset, DomainError> {
        Ok(AnalyticsDataset::default())
    }
    async fn fetch_export_snapshot(&self, _: Uuid) -> Result<ExportWorkbookSnapshot, DomainError> {
        Ok(ExportWorkbookSnapshot::default())
    }
}

#[async_trait]
impl SyncRepository for NoopSyncAnalyticsRepo {
    async fn has_processed_op(&self, _: Uuid, _: Uuid) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn apply_field_level_operation(
        &self,
        _: Uuid,
        _: &SyncOperationInput,
        _: DateTime<Utc>,
    ) -> Result<Option<SyncEntityChange>, DomainError> {
        Ok(None)
    }
    async fn get_latest_sync_seq(&self, _: Uuid) -> Result<i64, DomainError> {
        Ok(0)
    }
    async fn pull_changes_since(
        &self,
        _: Uuid,
        since_seq: i64,
        _: i64,
    ) -> Result<SyncPullResult, DomainError> {
        Ok(SyncPullResult {
            latest_seq: since_seq,
            changes: Vec::new(),
        })
    }
}

#[async_trait]
impl SupportRepository for NoopSyncAnalyticsRepo {
    async fn create_feedback(
        &self,
        s: &FeedbackSubmission,
    ) -> Result<FeedbackSubmission, DomainError> {
        Ok(s.clone())
    }
    async fn update_feedback_notification_status(
        &self,
        _: Uuid,
        _: NotificationStatus,
    ) -> Result<(), DomainError> {
        Ok(())
    }
}

struct NoopPrefsAudioRepo;

#[async_trait]
impl PreferencesRepository for NoopPrefsAudioRepo {
    async fn get_preferences(&self, _: Uuid) -> Result<Option<UserPreferences>, DomainError> {
        Ok(None)
    }
    async fn upsert_preferences(
        &self,
        p: &UserPreferences,
    ) -> Result<UserPreferences, DomainError> {
        Ok(p.clone())
    }
}

#[async_trait]
impl AudioRepository for NoopPrefsAudioRepo {
    async fn list_builtin_tracks(&self) -> Result<Vec<AudioTrack>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_builtin_track_by_id(&self, _: Uuid) -> Result<Option<AudioTrack>, DomainError> {
        Ok(None)
    }
    async fn list_favorite_audios(&self, _: Uuid) -> Result<Vec<FavoriteAudio>, DomainError> {
        Ok(Vec::new())
    }
    async fn create_favorite_audio(&self, f: &FavoriteAudio) -> Result<FavoriteAudio, DomainError> {
        Ok(f.clone())
    }
    async fn soft_delete_favorite_audio(
        &self,
        _: Uuid,
        _: Uuid,
        _: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        Ok(false)
    }
}

#[tokio::test]
async fn router_enforces_csrf_guard_and_sets_httponly_auth_cookies() {
    let (service, _, _) = build_test_service();
    let test_env = HashMap::from([
        (
            "DATABASE_URL",
            "postgres://placeholder@localhost:5432/daynook_test".to_string(),
        ),
        (
            "JWT_SECRET",
            "unit_test_jwt_secret_not_for_production_01".to_string(),
        ),
        (
            "JWT_REFRESH_SECRET",
            "unit_test_refresh_secret_not_for_prod_02".to_string(),
        ),
        ("CORS_ORIGIN", "http://localhost:3000".to_string()),
    ]);
    let Ok(cfg) = AppConfig::from_lookup(|k| test_env.get(k).cloned()) else {
        panic!("expected test AppConfig to build");
    };

    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let task_repo = Arc::new(NoopTaskRepo);
    let goal_repo = Arc::new(NoopGoalRepo);
    let habit_repo = Arc::new(NoopHabitRepo);
    let plan_repo = Arc::new(NoopPlanRepo);
    let focus_repo = Arc::new(NoopFocusRepo);
    let sync_analytics_repo = Arc::new(NoopSyncAnalyticsRepo);
    let prefs_audio_repo = Arc::new(NoopPrefsAudioRepo);
    let state = AppState {
        auth_service: Arc::new(service),
        task_service: Arc::new(TaskService::with_clock(
            task_repo.clone(),
            Arc::clone(&clock),
        )),
        goal_service: Arc::new(GoalService::with_clock(
            goal_repo.clone(),
            Arc::clone(&clock),
        )),
        habit_service: Arc::new(HabitService::with_clock(
            habit_repo,
            Arc::clone(&clock),
        )),
        plan_service: Arc::new(PlanService::with_clock(
            plan_repo,
            task_repo.clone(),
            goal_repo.clone(),
            Arc::clone(&clock),
        )),
        focus_service: Arc::new(FocusService::with_clock(
            focus_repo,
            task_repo,
            goal_repo,
            Arc::clone(&clock),
        )),
        analytics_service: Arc::new(AnalyticsService::new(sync_analytics_repo.clone())),
        sync_service: Arc::new(SyncService::with_clock(
            sync_analytics_repo.clone(),
            Arc::clone(&clock),
        )),
        export_service: Arc::new(ExportService::new(sync_analytics_repo.clone())),
        support_service: Arc::new(SupportService::with_clock(
            sync_analytics_repo,
            None,
            Arc::clone(&clock),
        )),
        preferences_service: Arc::new(PreferencesService::with_clock(
            prefs_audio_repo.clone(),
            Arc::clone(&clock),
        )),
        audio_service: Arc::new(AudioService::with_clock(
            prefs_audio_repo,
            Arc::clone(&clock),
        )),
        clock,
        config: Arc::new(cfg),
    };
    let Ok(app) = build_router(state) else {
        panic!("expected router to build");
    };

    // 1. Health check returns 200 OK and stamps X-Request-Id & X-API-Version headers
    let Ok(health_req) = Request::builder()
        .method(Method::GET)
        .uri("/api/v1/health")
        .header("x-request-id", "req-custom-123")
        .body(Body::empty())
    else {
        panic!("request build failed");
    };
    let Ok(health_res) = app.clone().oneshot(health_req).await;
    assert_eq!(health_res.status(), StatusCode::OK);
    assert_eq!(
        health_res
            .headers()
            .get("x-request-id")
            .and_then(|v| v.to_str().ok()),
        Some("req-custom-123")
    );
    assert_eq!(
        health_res
            .headers()
            .get("x-api-version")
            .and_then(|v| v.to_str().ok()),
        Some("1.0")
    );

    // 2. Mutating request without X-Requested-With: Daynook is rejected with 403
    let register_body = serde_json::json!({
        "email": "cookie@example.com",
        "password": "CookiePass123!",
        "display_name": "Cookie User"
    })
    .to_string();

    let Ok(no_csrf_req) = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(register_body.clone()))
    else {
        panic!("request build failed");
    };
    let Ok(no_csrf_res) = app.clone().oneshot(no_csrf_req).await;
    assert_eq!(no_csrf_res.status(), StatusCode::FORBIDDEN);

    // 3. Valid register request returns 201 and sets HttpOnly access & refresh cookies
    let Ok(valid_req) = Request::builder()
        .method(Method::POST)
        .uri("/api/v1/auth/register")
        .header(header::CONTENT_TYPE, "application/json")
        .header("x-requested-with", "Daynook")
        .body(Body::from(register_body))
    else {
        panic!("request build failed");
    };
    let Ok(valid_res) = app.clone().oneshot(valid_req).await;
    assert_eq!(valid_res.status(), StatusCode::CREATED);

    let set_cookies: Vec<String> = valid_res
        .headers()
        .get_all(header::SET_COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok().map(String::from))
        .collect();
    assert!(
        set_cookies
            .iter()
            .any(|c| c.starts_with("daynook_access=") && c.contains("HttpOnly")),
        "expected HttpOnly daynook_access cookie"
    );
    assert!(
        set_cookies
            .iter()
            .any(|c| c.starts_with("daynook_refresh=") && c.contains("HttpOnly")),
        "expected HttpOnly daynook_refresh cookie"
    );

    let Ok(collected) = valid_res.into_body().collect().await else {
        panic!("body collect failed");
    };
    let body_text = String::from_utf8_lossy(&collected.to_bytes()).to_string();
    assert!(body_text.contains("cookie@example.com"));
    assert!(!body_text.contains("password_hash"));
}

#[tokio::test]
async fn login_rate_limiter_blocks_brute_force_and_fake_clock_controls_expiry() {
    let clock = Arc::new(FakeClock::new(Utc::now()));
    let (service, _, _) = build_test_service_with_clock(Arc::clone(&clock), 3, 60);

    let Ok(registered) = service
        .register("ratelimit@example.com", "StrongPass123!", None, None)
        .await
    else {
        panic!("register should succeed");
    };

    // Token is valid now, but expires deterministically after advancing FakeClock +16 minutes
    assert!(service
        .verify_access_token(&registered.tokens.access_token)
        .is_ok());
    clock.advance(Duration::minutes(16));
    assert!(matches!(
        service.verify_access_token(&registered.tokens.access_token),
        Err(DomainError::Unauthorized(_))
    ));

    // 3 consecutive failed logins exhaust the 3-attempt window
    for _ in 0..3 {
        let attempt = service.login("ratelimit@example.com", "WrongPass!").await;
        assert!(matches!(attempt, Err(DomainError::Unauthorized(_))));
    }

    // 4th attempt (even with right password!) is blocked with TooManyRequests + Retry-After
    let blocked = service
        .login("ratelimit@example.com", "StrongPass123!")
        .await;
    assert!(matches!(
        blocked,
        Err(DomainError::TooManyRequests {
            retry_after_seconds,
            ..
        }) if retry_after_seconds > 0 && retry_after_seconds <= 60
    ));

    // Advancing FakeClock past the 60s window lifts the lockout automatically
    clock.advance(Duration::seconds(61));
    let recovered = service
        .login("ratelimit@example.com", "StrongPass123!")
        .await;
    assert!(recovered.is_ok());
}
