#![allow(clippy::panic)]

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use daynook_api::domain::analytics::{
    analytics_period_windows, compute_rebalanced_composite_score, AnalyticsDataset, AnalyticsRange,
    ExportWorkbookSnapshot,
};
use daynook_api::domain::clock::Clock;
use daynook_api::domain::error::DomainError;
use daynook_api::domain::focus::{FocusSession, FocusSessionStatus};
use daynook_api::domain::goal::{Goal, GoalStatus, LifeArea};
use daynook_api::domain::habit::{Habit, HabitLog, HabitScheduleType, HabitType};
use daynook_api::domain::sync::{
    merge_field_level, FeedbackCategory, FeedbackSubmission, NotificationStatus, SyncAction,
    SyncEntityChange, SyncOperationInput, SyncPullResult,
};
use daynook_api::domain::task::{Task, TaskPriority};
use daynook_api::service::analytics_service::AnalyticsService;
use daynook_api::service::export_service::ExportService;
use daynook_api::service::ports::{
    AnalyticsRepository, FeedbackNotifier, SupportRepository, SyncRepository,
};
use daynook_api::service::support_service::{SubmitFeedbackInput, SupportService};
use daynook_api::service::sync_service::SyncService;
use serde_json::{json, Map, Value};
use uuid::Uuid;

struct FixedClock(DateTime<Utc>);
impl Clock for FixedClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.0
    }
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    match NaiveDate::from_ymd_opt(y, m, day) {
        Some(v) => v,
        None => panic!("invalid date"),
    }
}

fn dt(rfc: &str) -> DateTime<Utc> {
    match DateTime::parse_from_rfc3339(rfc) {
        Ok(v) => v.with_timezone(&Utc),
        Err(_) => panic!("invalid timestamp"),
    }
}

#[derive(Default)]
struct FakeAnalyticsRepo {
    dataset: AnalyticsDataset,
    snapshot: ExportWorkbookSnapshot,
}

#[async_trait]
impl AnalyticsRepository for FakeAnalyticsRepo {
    async fn fetch_analytics_dataset(
        &self,
        _: Uuid,
        _: NaiveDate,
        _: NaiveDate,
    ) -> Result<AnalyticsDataset, DomainError> {
        Ok(self.dataset.clone())
    }

    async fn fetch_export_snapshot(
        &self,
        _: Uuid,
    ) -> Result<ExportWorkbookSnapshot, DomainError> {
        Ok(self.snapshot.clone())
    }
}

#[derive(Clone, Default)]
struct StoredSyncEntity {
    fields: Map<String, Value>,
    timestamps: HashMap<String, DateTime<Utc>>,
    sync_seq: i64,
    deleted: bool,
}

#[derive(Default)]
struct FakeSyncStore {
    processed_ops: HashSet<(Uuid, Uuid)>,
    seq: i64,
    entities: HashMap<(String, Uuid), StoredSyncEntity>,
}

#[derive(Clone, Default)]
struct FakeSyncRepo {
    store: Arc<Mutex<FakeSyncStore>>,
}

#[async_trait]
impl SyncRepository for FakeSyncRepo {
    async fn has_processed_op(&self, user_id: Uuid, op_id: Uuid) -> Result<bool, DomainError> {
        let g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(g.processed_ops.contains(&(user_id, op_id)))
    }

    async fn apply_field_level_operation(
        &self,
        user_id: Uuid,
        op: &SyncOperationInput,
        _now: DateTime<Utc>,
    ) -> Result<Option<SyncEntityChange>, DomainError> {
        let mut g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        g.seq += 1;
        let next_seq = g.seq;
        g.processed_ops.insert((user_id, op.op_id));

        let key = (op.entity_type.clone(), op.entity_id);
        let existing = g.entities.get(&key).cloned().unwrap_or_default();

        let deleted = op.action == SyncAction::Delete;
        let outcome = merge_field_level(
            &existing.fields,
            &existing.timestamps,
            &op.changed_fields,
            op.client_updated_at,
        );

        let payload = Value::Object(outcome.merged_fields.clone());
        g.entities.insert(
            key,
            StoredSyncEntity {
                fields: outcome.merged_fields,
                timestamps: outcome.merged_timestamps,
                sync_seq: next_seq,
                deleted,
            },
        );

        Ok(Some(SyncEntityChange {
            entity_type: op.entity_type.clone(),
            entity_id: op.entity_id,
            sync_seq: next_seq,
            deleted,
            payload,
        }))
    }

    async fn get_latest_sync_seq(&self, _: Uuid) -> Result<i64, DomainError> {
        let g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(g.seq)
    }

    async fn pull_changes_since(
        &self,
        _: Uuid,
        since_seq: i64,
        _: i64,
    ) -> Result<SyncPullResult, DomainError> {
        let g = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let mut changes = Vec::new();
        for ((etype, eid), rec) in &g.entities {
            if rec.sync_seq > since_seq {
                changes.push(SyncEntityChange {
                    entity_type: etype.clone(),
                    entity_id: *eid,
                    sync_seq: rec.sync_seq,
                    deleted: rec.deleted,
                    payload: Value::Object(rec.fields.clone()),
                });
            }
        }
        changes.sort_by_key(|c| c.sync_seq);
        Ok(SyncPullResult {
            latest_seq: g.seq,
            changes,
        })
    }
}

#[derive(Clone, Default)]
struct FakeSupportRepo {
    submissions: Arc<Mutex<Vec<FeedbackSubmission>>>,
}

#[async_trait]
impl SupportRepository for FakeSupportRepo {
    async fn create_feedback(
        &self,
        submission: &FeedbackSubmission,
    ) -> Result<FeedbackSubmission, DomainError> {
        let mut g = self
            .submissions
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        g.push(submission.clone());
        Ok(submission.clone())
    }

    async fn update_feedback_notification_status(
        &self,
        submission_id: Uuid,
        status: NotificationStatus,
    ) -> Result<(), DomainError> {
        let mut g = self
            .submissions
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        if let Some(item) = g.iter_mut().find(|s| s.id == submission_id) {
            item.notification_status = status;
        }
        Ok(())
    }
}

struct FailingWebhookNotifier;

#[async_trait]
impl FeedbackNotifier for FailingWebhookNotifier {
    async fn notify_feedback(&self, _: &FeedbackSubmission) -> Result<NotificationStatus, DomainError> {
        Err(DomainError::Infrastructure("webhook timeout".to_string()))
    }
}

#[tokio::test]
async fn analytics_covers_five_timeframes_period_deltas_and_rebalanced_mon_sun_score() {
    let today = d(2026, 12, 27); // Sunday
    // Verify all 5 timeframe window lengths are non-overlapping
    for (range, expected_days) in [
        (AnalyticsRange::Weeks4, 28),
        (AnalyticsRange::Weeks8, 56),
        (AnalyticsRange::Weeks12, 84),
        (AnalyticsRange::Months6, 180),
        (AnalyticsRange::Year1, 365),
    ] {
        let (curr, prev) = analytics_period_windows(range, today);
        assert_eq!((curr.end - curr.start).num_days() + 1, expected_days);
        assert_eq!((prev.end - prev.start).num_days() + 1, expected_days);
        assert_eq!(prev.end.succ_opt(), Some(curr.start));
    }

    // Rebalancing unit check: when only Tasks (80%) & Habits (100%) exist, composite = 90.0
    assert_eq!(compute_rebalanced_composite_score(Some(80.0), Some(100.0), None), 90.0);
    assert_eq!(compute_rebalanced_composite_score(None, None, None), 0.0);

    let user_id = Uuid::now_v7();
    let now = dt("2026-12-27T10:00:00Z");
    let habit_id = Uuid::now_v7();

    // Seed data: Wednesday Dec 23 (current 4w) has 100% task, 100% habit, and 120m focus -> strong best weekday!
    // Previous period (Nov 15) has 1 incomplete task and 30m focus -> current period delta should be positive.
    let dataset = AnalyticsDataset {
        tasks: vec![
            Task {
                id: Uuid::now_v7(),
                user_id,
                title: "Việc Thứ 4".to_string(),
                scheduled_date: d(2026, 12, 23), // Wednesday
                due_time: None,
                priority: TaskPriority::Normal,
                manual_order: 1.0,
                is_completed: true,
                completed_at: Some(now),
                reminder_minutes: None,
                goal_step_id: None,
                recurrence_rule_id: None,
                occurrence_date: None,
                subtasks: Vec::new(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
            Task {
                id: Uuid::now_v7(),
                user_id,
                title: "Việc kỳ trước".to_string(),
                scheduled_date: d(2026, 11, 15),
                due_time: None,
                priority: TaskPriority::Normal,
                manual_order: 1.0,
                is_completed: false,
                completed_at: None,
                reminder_minutes: None,
                goal_step_id: None,
                recurrence_rule_id: None,
                occurrence_date: None,
                subtasks: Vec::new(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
        ],
        habits: vec![Habit {
            id: habit_id,
            user_id,
            name: "Đọc sách Thứ 4".to_string(),
            habit_type: HabitType::Tick,
            schedule_type: HabitScheduleType::WeeklyDays,
            schedule_weekdays: Some(vec![3]), // Wednesday only
            schedule_interval_days: None,
            start_date: d(2026, 12, 20),
            unit: None,
            target_mode: None,
            target_value: None,
            sort_order: 0,
            is_archived: false,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }],
        habit_logs: vec![HabitLog {
            id: Uuid::now_v7(),
            habit_id,
            user_id,
            log_date: d(2026, 12, 23),
            is_checked: Some(true),
            numeric_value: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }],
        focus_sessions: vec![
            FocusSession {
                id: Uuid::now_v7(),
                user_id,
                task_id: None,
                goal_id: None,
                focus_date: d(2026, 12, 23),
                started_at: dt("2026-12-23T09:00:00Z"),
                ended_at: dt("2026-12-23T11:00:00Z"),
                planned_seconds: 7200,
                actual_seconds: 7200, // 120m
                status: FocusSessionStatus::Completed,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
            FocusSession {
                id: Uuid::now_v7(),
                user_id,
                task_id: None,
                goal_id: None,
                focus_date: d(2026, 11, 15),
                started_at: dt("2026-11-15T09:00:00Z"),
                ended_at: dt("2026-11-15T09:30:00Z"),
                planned_seconds: 1800,
                actual_seconds: 1800, // 30m
                status: FocusSessionStatus::Completed,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
        ],
    };

    let repo = Arc::new(FakeAnalyticsRepo {
        dataset,
        snapshot: ExportWorkbookSnapshot::default(),
    });
    let service = AnalyticsService::new(repo);

    let Ok(overview) = service
        .get_overview(user_id, AnalyticsRange::Weeks4, today)
        .await
    else {
        panic!("analytics overview failed");
    };

    assert_eq!(overview.weekday_performance.len(), 7);
    assert_eq!(overview.current_period.tasks_completed, 1);
    assert_eq!(overview.current_period.task_completion_pct, 100.0);
    assert_eq!(overview.current_period.habit_completion_pct, 100.0);
    assert_eq!(overview.current_period.total_focus_minutes, 120);
    assert_eq!(overview.previous_period.total_focus_minutes, 30);
    assert_eq!(overview.delta_pct.focus_minutes_delta_pct, 300.0);
    assert!(overview.delta_pct.composite_score_delta > 0.0);
    assert_eq!(overview.best_weekday.as_deref(), Some("Thứ 4"));
}

#[tokio::test]
async fn sync_merges_distinct_fields_across_two_devices_and_is_idempotent_on_op_id() {
    let repo = FakeSyncRepo::default();
    let clock = Arc::new(FixedClock(dt("2026-12-27T10:00:00Z")));
    let service = SyncService::with_clock(Arc::new(repo), clock);
    let user_id = Uuid::now_v7();
    let task_id = Uuid::now_v7();

    // Device A updates title at 10:01
    let op_a = Uuid::now_v7();
    let mut fields_a = Map::new();
    fields_a.insert("title".to_string(), json!("Tiêu đề từ máy tính"));
    fields_a.insert("priority".to_string(), json!("normal"));

    let Ok(push_a) = service
        .push_operations(
            user_id,
            vec![SyncOperationInput {
                op_id: op_a,
                entity_type: "task".to_string(),
                entity_id: task_id,
                action: SyncAction::Upsert,
                changed_fields: fields_a,
                client_updated_at: dt("2026-12-27T10:01:00Z"),
            }],
        )
        .await
    else {
        panic!("push A failed");
    };
    assert_eq!(push_a.applied_op_ids, vec![op_a]);

    // Device B (offline earlier at 10:00:30) updates is_completed=true AND tries an older title
    let op_b = Uuid::now_v7();
    let mut fields_b = Map::new();
    fields_b.insert("is_completed".to_string(), json!(true));
    fields_b.insert("title".to_string(), json!("Tiêu đề cũ từ điện thoại"));

    let Ok(push_b) = service
        .push_operations(
            user_id,
            vec![SyncOperationInput {
                op_id: op_b,
                entity_type: "task".to_string(),
                entity_id: task_id,
                action: SyncAction::Upsert,
                changed_fields: fields_b,
                client_updated_at: dt("2026-12-27T10:00:30Z"),
            }],
        )
        .await
    else {
        panic!("push B failed");
    };

    // Merged entity MUST keep Device A's newer title AND accept Device B's distinct is_completed=true!
    let merged = push_b
        .merged_entities
        .first()
        .unwrap_or_else(|| panic!("expected merged entity"));
    assert_eq!(merged.payload["title"], json!("Tiêu đề từ máy tính"));
    assert_eq!(merged.payload["is_completed"], json!(true));

    // Replaying op_b must be idempotent (does not bump sync_seq)
    let seq_before = push_b.latest_seq;
    let Ok(replay) = service
        .push_operations(
            user_id,
            vec![SyncOperationInput {
                op_id: op_b,
                entity_type: "task".to_string(),
                entity_id: task_id,
                action: SyncAction::Upsert,
                changed_fields: Map::new(),
                client_updated_at: dt("2026-12-27T10:00:30Z"),
            }],
        )
        .await
    else {
        panic!("replay failed");
    };
    assert_eq!(replay.latest_seq, seq_before);
    assert_eq!(replay.applied_op_ids, vec![op_b]);

    // Pull since_seq = 0 returns the converged entity
    let Ok(pulled) = service.pull_changes(user_id, 0).await else {
        panic!("pull failed");
    };
    assert_eq!(pulled.changes.len(), 1);
    assert_eq!(
        pulled.changes[0].payload["is_completed"],
        json!(true)
    );
}

#[tokio::test]
async fn export_generates_valid_six_sheet_xlsx_workbook() {
    let user_id = Uuid::now_v7();
    let now = dt("2026-12-27T10:00:00Z");
    let area_id = Uuid::now_v7();

    let snapshot = ExportWorkbookSnapshot {
        life_areas: vec![LifeArea {
            id: area_id,
            user_id,
            name: "Sự nghiệp".to_string(),
            color_token: "bamboo".to_string(),
            icon: "briefcase".to_string(),
            is_default: true,
            sort_order: 1,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }],
        goals: vec![Goal {
            id: Uuid::now_v7(),
            user_id,
            life_area_id: area_id,
            title: "Ra mắt Daynook".to_string(),
            description: String::new(),
            start_date: d(2026, 12, 1),
            due_date: d(2026, 12, 31),
            status: GoalStatus::Active,
            completed_at: None,
            steps: Vec::new(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        }],
        ..Default::default()
    };

    let repo = Arc::new(FakeAnalyticsRepo {
        dataset: AnalyticsDataset::default(),
        snapshot,
    });
    let export_service = ExportService::new(repo);
    let Ok(bytes) = export_service.export_user_workbook(user_id).await else {
        panic!("excel export failed");
    };

    // Valid OOXML (.xlsx) ZIP archive starts with PK\x03\x04 and contains all 6 worksheets
    assert!(bytes.len() > 2000);
    assert_eq!(&bytes[0..4], b"PK\x03\x04");
    let raw_ascii = String::from_utf8_lossy(&bytes);
    assert!(raw_ascii.contains("sheet1.xml"));
    assert!(raw_ascii.contains("sheet6.xml"));
}

#[tokio::test]
async fn support_feedback_is_db_first_and_survives_notifier_failure() {
    let repo = FakeSupportRepo::default();
    let clock = Arc::new(FixedClock(dt("2026-12-27T10:00:00Z")));
    let service = SupportService::with_clock(
        Arc::new(repo.clone()),
        Some(Arc::new(FailingWebhookNotifier)),
        clock,
    );

    // Tutorial chapters cover all 6 modules
    let chapters = service.list_tutorial_chapters();
    assert_eq!(chapters.len(), 6);
    assert_eq!(chapters[0].module_code, "MOD-01");
    assert_eq!(chapters[5].module_code, "MOD-06");

    // Validation rejects blank subject/message
    let bad = service
        .submit_feedback(
            Uuid::now_v7(),
            SubmitFeedbackInput {
                category: FeedbackCategory::Bug,
                subject: "   ".to_string(),
                message: "Chi tiết".to_string(),
                client_context: json!({}),
            },
        )
        .await;
    assert!(matches!(bad, Err(DomainError::Validation { .. })));

    // Valid submission succeeds even when outbound webhook notifier fails!
    let Ok(saved) = service
        .submit_feedback(
            Uuid::now_v7(),
            SubmitFeedbackInput {
                category: FeedbackCategory::Feedback,
                subject: "Góp ý giao diện".to_string(),
                message: "Rất thích chế độ vẽ tay Bullet Journal!".to_string(),
                client_context: json!({ "viewport": "desktop" }),
            },
        )
        .await
    else {
        panic!("feedback submission must succeed even if webhook fails");
    };

    assert_eq!(saved.notification_status, NotificationStatus::Failed);
    let Ok(guard) = repo.submissions.lock() else {
        panic!("lock failed");
    };
    assert_eq!(guard.len(), 1);
    assert_eq!(guard[0].subject, "Góp ý giao diện");
}
