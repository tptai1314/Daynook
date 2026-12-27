#![allow(clippy::panic)]

use std::env;
use std::sync::Arc;
use std::time::Duration;

use chrono::NaiveDate;
use daynook_api::domain::error::DomainError;
use daynook_api::domain::task::{RecurrenceRuleType, TaskPriority, TodayReorderGroup};
use daynook_api::repository::notifier::smtp_notifier::SmtpEmailNotifier;
use daynook_api::repository::postgres::task_repo::PgTaskRepo;
use daynook_api::repository::postgres::user_repo::PgUserRepo;
use daynook_api::service::auth_service::{AuthService, AuthSettings};
use daynook_api::service::task_service::{
    CreateTaskCommand, RecurrenceRuleCommand, TaskService, UpdateTaskCommand,
};
use sqlx::postgres::PgPoolOptions;
use uuid::Uuid;

/// PostgreSQL Repository & Cross-User Ownership Integration Test.
/// - In CI (`CI=true`), `TEST_DATABASE_URL` is mandatory and fails fast if absent.
/// - During offline local `cargo test` without `TEST_DATABASE_URL`, exits cleanly.
#[tokio::test]
async fn postgres_repositories_enforce_strict_user_ownership_idempotency_and_pagination() {
    let test_db_url = match env::var("TEST_DATABASE_URL") {
        Ok(url) if !url.trim().is_empty() => url,
        _ => {
            let in_ci = env::var("CI")
                .map(|v| v == "true" || v == "1")
                .unwrap_or(false);
            assert!(
                !in_ci,
                "TEST_DATABASE_URL is required when running integration tests in CI"
            );
            eprintln!("Skipping repo_ownership_test: TEST_DATABASE_URL is not set");
            return;
        }
    };

    let pool = PgPoolOptions::new()
        .max_connections(4)
        .acquire_timeout(Duration::from_secs(15))
        .connect(&test_db_url)
        .await
        .unwrap_or_else(|e| panic!("connect TEST_DATABASE_URL failed: {e}"));

    sqlx::migrate!("./migrations")
        .run(&pool)
        .await
        .unwrap_or_else(|e| panic!("run migrations failed: {e}"));

    let user_repo = Arc::new(PgUserRepo::new(pool.clone()));
    let task_repo = Arc::new(PgTaskRepo::new(pool.clone()));
    let notifier = Arc::new(SmtpEmailNotifier::new(None));

    let auth_service = AuthService::new(
        user_repo,
        notifier,
        AuthSettings {
            jwt_secret: "integration_test_jwt_secret_value_32chars".to_string(),
            jwt_refresh_secret: "integration_test_refresh_secret_32chars".to_string(),
            access_token_ttl_minutes: 15,
            refresh_token_ttl_days: 14,
            password_reset_ttl_minutes: 30,
            app_public_url: "http://localhost:3000".to_string(),
            rate_limit_max_attempts: 5,
            rate_limit_window_secs: 60,
        },
    );
    let task_service = TaskService::new(task_repo);

    let run_tag = Uuid::new_v4();
    let owner = auth_service
        .register(
            &format!("owner-{run_tag}@example.com"),
            "OwnerPass123!",
            Some("Owner"),
            None,
        )
        .await
        .unwrap_or_else(|e| panic!("register owner failed: {e}"));

    let intruder = auth_service
        .register(
            &format!("intruder-{run_tag}@example.com"),
            "IntruderPass123!",
            Some("Intruder"),
            None,
        )
        .await
        .unwrap_or_else(|e| panic!("register intruder failed: {e}"));

    let date =
        NaiveDate::from_ymd_opt(2026, 12, 27).unwrap_or_else(|| panic!("invalid date"));
    let fixed_task_id = Uuid::new_v4();

    // 1. Owner creates a task with explicit client UUID + recurrence rule
    let created = task_service
        .create_task(
            owner.profile.id,
            CreateTaskCommand {
                id: Some(fixed_task_id),
                title: "Tài liệu nội bộ của Owner".to_string(),
                scheduled_date: date,
                due_time: None,
                priority: TaskPriority::UrgentImportant,
                reminder_minutes: None,
                recurrence: Some(RecurrenceRuleCommand {
                    rule_type: RecurrenceRuleType::EveryNDays,
                    weekdays: None,
                    day_of_month: None,
                    nth_week: None,
                    nth_weekday: None,
                    interval_days: Some(2),
                    start_date: date,
                    end_date: None,
                }),
                subtasks: vec!["Bước mật 1".to_string()],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("owner create_task failed: {e}"));

    // 2. Idempotent retry by Owner returns the same task without error
    let retry = task_service
        .create_task(
            owner.profile.id,
            CreateTaskCommand {
                id: Some(fixed_task_id),
                title: "Tài liệu nội bộ của Owner".to_string(),
                scheduled_date: date,
                due_time: None,
                priority: TaskPriority::UrgentImportant,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("owner idempotent retry failed: {e}"));
    assert_eq!(retry.id, created.id);

    // 3. Intruder trying to reuse Owner's task UUID is blocked with Conflict (no overwrite!)
    let spoof = task_service
        .create_task(
            intruder.profile.id,
            CreateTaskCommand {
                id: Some(fixed_task_id),
                title: "Ghi đè trái phép".to_string(),
                scheduled_date: date,
                due_time: None,
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await;
    assert!(matches!(spoof, Err(DomainError::Conflict(_))));

    // 4. Intruder cannot see, update, reorder, add subtasks to, or delete Owner's task
    let intruder_view = task_service
        .get_today_view(intruder.profile.id, date, None)
        .await
        .unwrap_or_else(|e| panic!("intruder today view failed: {e}"));
    assert!(intruder_view.tasks.is_empty());

    assert!(matches!(
        task_service
            .update_task(
                intruder.profile.id,
                created.id,
                UpdateTaskCommand {
                    title: Some("Sửa trái phép".to_string()),
                    ..Default::default()
                },
            )
            .await,
        Err(DomainError::NotFound(_))
    ));

    assert!(matches!(
        task_service
            .add_subtask(intruder.profile.id, created.id, "Chèn việc con trái phép")
            .await,
        Err(DomainError::NotFound(_))
    ));

    assert!(matches!(
        task_service
            .reorder_tasks(
                intruder.profile.id,
                date,
                TodayReorderGroup::UrgentImportant,
                &[created.id],
            )
            .await,
        Err(DomainError::Validation { .. })
    ));

    assert!(matches!(
        task_service
            .delete_task(intruder.profile.id, created.id)
            .await,
        Err(DomainError::NotFound(_))
    ));

    // 5. Paginated recurrence rules stay isolated to Owner
    let owner_page = task_service
        .list_recurrence_rules_paginated(owner.profile.id, Some(10), Some(0))
        .await
        .unwrap_or_else(|e| panic!("owner rules page failed: {e}"));
    assert_eq!(owner_page.total, 1);

    let intruder_page = task_service
        .list_recurrence_rules_paginated(intruder.profile.id, Some(10), Some(0))
        .await
        .unwrap_or_else(|e| panic!("intruder rules page failed: {e}"));
    assert_eq!(intruder_page.total, 0);
}
