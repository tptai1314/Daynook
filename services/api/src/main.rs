use std::sync::Arc;
use std::time::Duration;

use daynook_api::config::AppConfig;
use daynook_api::domain::clock::{Clock, SystemClock};
use daynook_api::presentation::middleware::auth::AppState;
use daynook_api::presentation::router::build_router;
use daynook_api::repository::notifier::smtp_notifier::SmtpEmailNotifier;
use daynook_api::repository::notifier::webhook_notifier::WebhookFeedbackNotifier;
use daynook_api::repository::postgres::focus_repo::PgFocusRepo;
use daynook_api::repository::postgres::goal_repo::PgGoalRepo;
use daynook_api::repository::postgres::habit_repo::PgHabitRepo;
use daynook_api::repository::postgres::plan_repo::PgPlanRepo;
use daynook_api::repository::postgres::preferences_audio_repo::PgPreferencesAudioRepo;
use daynook_api::repository::postgres::sync_analytics_repo::PgSyncAnalyticsRepo;
use daynook_api::repository::postgres::task_repo::PgTaskRepo;
use daynook_api::repository::postgres::user_repo::PgUserRepo;
use daynook_api::service::analytics_service::AnalyticsService;
use daynook_api::service::audio_service::AudioService;
use daynook_api::service::auth_service::{AuthService, AuthSettings};
use daynook_api::service::export_service::ExportService;
use daynook_api::service::focus_service::FocusService;
use daynook_api::service::goal_service::GoalService;
use daynook_api::service::habit_service::HabitService;
use daynook_api::service::plan_service::PlanService;
use daynook_api::service::preferences_service::PreferencesService;
use daynook_api::service::support_service::SupportService;
use daynook_api::service::sync_service::SyncService;
use daynook_api::service::task_service::TaskService;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

#[tokio::main]
async fn main() {
    // Load local .env if present (process environment variables always take precedence).
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("info,daynook_api=debug")),
        )
        .init();

    let config = match AppConfig::from_env() {
        Ok(cfg) => Arc::new(cfg),
        Err(err) => {
            tracing::error!(error = %err, "Khởi động thất bại do thiếu hoặc sai cấu hình biến môi trường");
            std::process::exit(1);
        }
    };

    tracing::info!(config = ?config, "Đã nạp cấu hình Daynook API");

    let pool = match PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(Duration::from_secs(20))
        .connect(&config.database_url)
        .await
    {
        Ok(p) => p,
        Err(err) => {
            tracing::error!(error = %err, "Không thể kết nối cơ sở dữ liệu PostgreSQL");
            std::process::exit(1);
        }
    };

    if let Err(err) = sqlx::migrate!("./migrations").run(&pool).await {
        tracing::error!(error = %err, "Chạy SQLx migrations thất bại");
        std::process::exit(1);
    }

    let clock: Arc<dyn Clock> = Arc::new(SystemClock);
    let user_repo = Arc::new(PgUserRepo::new(pool.clone()));
    let task_repo = Arc::new(PgTaskRepo::new(pool.clone()));
    let goal_repo = Arc::new(PgGoalRepo::new(pool.clone()));
    let habit_repo = Arc::new(PgHabitRepo::new(pool.clone()));
    let plan_repo = Arc::new(PgPlanRepo::new(pool.clone()));
    let focus_repo = Arc::new(PgFocusRepo::new(pool.clone()));
    let sync_analytics_repo = Arc::new(PgSyncAnalyticsRepo::new(pool.clone()));
    let prefs_audio_repo = Arc::new(PgPreferencesAudioRepo::new(pool));
    let email_notifier = Arc::new(SmtpEmailNotifier::new(config.smtp.clone()));
    let webhook_notifier = Arc::new(WebhookFeedbackNotifier::new(
        config.feedback_webhook_url.clone(),
    ));
    let auth_settings = AuthSettings::from(config.as_ref());
    let auth_service = Arc::new(AuthService::with_clock(
        user_repo,
        email_notifier,
        Arc::clone(&clock),
        auth_settings,
    ));
    let task_service = Arc::new(TaskService::with_clock(
        task_repo.clone(),
        Arc::clone(&clock),
    ));
    let goal_service = Arc::new(GoalService::with_clock(
        goal_repo.clone(),
        Arc::clone(&clock),
    ));
    let habit_service = Arc::new(HabitService::with_clock(
        habit_repo,
        Arc::clone(&clock),
    ));
    let plan_service = Arc::new(PlanService::with_clock(
        plan_repo,
        task_repo.clone(),
        goal_repo.clone(),
        Arc::clone(&clock),
    ));
    let focus_service = Arc::new(FocusService::with_clock(
        focus_repo,
        task_repo,
        goal_repo,
        Arc::clone(&clock),
    ));
    let analytics_service = Arc::new(AnalyticsService::new(sync_analytics_repo.clone()));
    let sync_service = Arc::new(SyncService::with_clock(
        sync_analytics_repo.clone(),
        Arc::clone(&clock),
    ));
    let export_service = Arc::new(ExportService::new(sync_analytics_repo.clone()));
    let support_service = Arc::new(SupportService::with_clock(
        sync_analytics_repo,
        Some(webhook_notifier),
        Arc::clone(&clock),
    ));
    let preferences_service = Arc::new(PreferencesService::with_clock(
        prefs_audio_repo.clone(),
        Arc::clone(&clock),
    ));
    let audio_service = Arc::new(AudioService::with_clock(
        prefs_audio_repo,
        Arc::clone(&clock),
    ));

    let state = AppState {
        auth_service,
        task_service,
        goal_service,
        habit_service,
        plan_service,
        focus_service,
        analytics_service,
        sync_service,
        export_service,
        support_service,
        preferences_service,
        audio_service,
        clock,
        config: Arc::clone(&config),
    };

    let app = match build_router(state) {
        Ok(router) => router,
        Err(err) => {
            tracing::error!(error = %err, "Khởi tạo HTTP router thất bại");
            std::process::exit(1);
        }
    };

    let bind_addr = config.bind_address();
    let listener = match TcpListener::bind(&bind_addr).await {
        Ok(l) => l,
        Err(err) => {
            tracing::error!(error = %err, addr = %bind_addr, "Không thể mở cổng lắng nghe");
            std::process::exit(1);
        }
    };

    tracing::info!(addr = %bind_addr, "Daynook API đang lắng nghe kết nối");
    if let Err(err) = axum::serve(listener, app).await {
        tracing::error!(error = %err, "Máy chủ HTTP gặp lỗi khi chạy");
        std::process::exit(1);
    }
}
