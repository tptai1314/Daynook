#![allow(clippy::panic)]

use std::collections::{BTreeSet, HashMap};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, Duration, NaiveDate, Utc};
use daynook_api::domain::clock::Clock;
use daynook_api::domain::error::DomainError;
use daynook_api::domain::focus::{
    classify_forest_stage, FocusSession, FocusSessionStatus, FocusStatsRange, ForestStage,
    RecentFocusSession,
};
use daynook_api::domain::goal::{Goal, GoalStatus, GoalStep, LifeArea};
use daynook_api::domain::task::{
    DailyNote, MovedBacklogTask, RecurrenceRule, Subtask, Task, TaskPriority,
};
use daynook_api::service::focus_service::{FocusService, RecordFocusSessionInput};
use daynook_api::service::ports::{FocusRepository, GoalRepository, TaskRepository};
use uuid::Uuid;

struct FixedClock(DateTime<Utc>);

impl Clock for FixedClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.0
    }
}

#[derive(Default)]
struct InMemoryFocusStore {
    sessions: HashMap<Uuid, FocusSession>,
    tasks: HashMap<Uuid, Task>,
    goals: HashMap<Uuid, Goal>,
    synced_goal_steps: Vec<(Uuid, bool)>,
}

#[derive(Clone, Default)]
struct FakeFocusEnv {
    store: Arc<Mutex<InMemoryFocusStore>>,
}

#[async_trait]
impl FocusRepository for FakeFocusEnv {
    async fn create_session(&self, session: &FocusSession) -> Result<FocusSession, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let entry = guard
            .sessions
            .entry(session.id)
            .or_insert_with(|| session.clone());
        Ok(entry.clone())
    }

    async fn sum_actual_seconds_for_date(
        &self,
        user_id: Uuid,
        focus_date: NaiveDate,
    ) -> Result<i64, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let total: i64 = guard
            .sessions
            .values()
            .filter(|s| {
                s.user_id == user_id && s.deleted_at.is_none() && s.focus_date == focus_date
            })
            .map(|s| i64::from(s.actual_seconds))
            .sum();
        Ok(total)
    }

    async fn list_sessions_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<FocusSession>, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let mut out: Vec<FocusSession> = guard
            .sessions
            .values()
            .filter(|s| {
                s.user_id == user_id
                    && s.deleted_at.is_none()
                    && s.focus_date >= start_date
                    && s.focus_date <= end_date
            })
            .cloned()
            .collect();
        out.sort_by_key(|s| s.started_at);
        Ok(out)
    }

    async fn list_active_focus_dates(
        &self,
        user_id: Uuid,
        up_to: NaiveDate,
    ) -> Result<Vec<NaiveDate>, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let dates: BTreeSet<NaiveDate> = guard
            .sessions
            .values()
            .filter(|s| s.user_id == user_id && s.deleted_at.is_none() && s.focus_date <= up_to)
            .map(|s| s.focus_date)
            .collect();
        Ok(dates.into_iter().collect())
    }

    async fn list_recent_sessions_with_titles(
        &self,
        user_id: Uuid,
        limit: i64,
    ) -> Result<Vec<RecentFocusSession>, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let mut items: Vec<&FocusSession> = guard
            .sessions
            .values()
            .filter(|s| s.user_id == user_id && s.deleted_at.is_none())
            .collect();
        items.sort_by_key(|a| std::cmp::Reverse(a.started_at));
        items.truncate(limit.max(0) as usize);

        Ok(items
            .into_iter()
            .map(|s| {
                let linked_title = s
                    .task_id
                    .and_then(|tid| guard.tasks.get(&tid).map(|t| t.title.clone()))
                    .or_else(|| {
                        s.goal_id
                            .and_then(|gid| guard.goals.get(&gid).map(|g| g.title.clone()))
                    });
                RecentFocusSession {
                    id: s.id,
                    focus_date: s.focus_date,
                    started_at: s.started_at,
                    actual_seconds: s.actual_seconds,
                    status: s.status,
                    linked_title,
                }
            })
            .collect())
    }
}

#[async_trait]
impl TaskRepository for FakeFocusEnv {
    async fn list_tasks_for_date(&self, _: Uuid, _: NaiveDate) -> Result<Vec<Task>, DomainError> {
        Ok(Vec::new())
    }
    async fn list_tasks_in_date_range(
        &self,
        _: Uuid,
        _: NaiveDate,
        _: NaiveDate,
    ) -> Result<Vec<Task>, DomainError> {
        Ok(Vec::new())
    }
    async fn count_overdue_backlog(&self, _: Uuid, _: NaiveDate) -> Result<i64, DomainError> {
        Ok(0)
    }
    async fn find_task_by_id(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        include_deleted: bool,
    ) -> Result<Option<Task>, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(guard
            .tasks
            .get(&task_id)
            .filter(|t| t.user_id == user_id && (include_deleted || t.deleted_at.is_none()))
            .cloned())
    }
    async fn create_task(&self, task: &Task) -> Result<Task, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        guard.tasks.insert(task.id, task.clone());
        Ok(task.clone())
    }
    async fn update_task(&self, task: &Task) -> Result<Task, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        guard.tasks.insert(task.id, task.clone());
        Ok(task.clone())
    }
    async fn soft_delete_task(
        &self,
        _: Uuid,
        _: Uuid,
        _: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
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
        _: NaiveDate,
        _: DateTime<Utc>,
    ) -> Result<Vec<MovedBacklogTask>, DomainError> {
        Ok(Vec::new())
    }
    async fn create_subtask(&self, s: &Subtask) -> Result<Subtask, DomainError> {
        Ok(s.clone())
    }
    async fn update_subtask(&self, s: &Subtask) -> Result<Subtask, DomainError> {
        Ok(s.clone())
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
    async fn list_recurrence_rules(&self, _: Uuid) -> Result<Vec<RecurrenceRule>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_recurrence_rule_by_id(
        &self,
        _: Uuid,
        _: Uuid,
    ) -> Result<Option<RecurrenceRule>, DomainError> {
        Ok(None)
    }
    async fn create_recurrence_rule(
        &self,
        r: &RecurrenceRule,
    ) -> Result<RecurrenceRule, DomainError> {
        Ok(r.clone())
    }
    async fn update_recurrence_rule(
        &self,
        r: &RecurrenceRule,
    ) -> Result<RecurrenceRule, DomainError> {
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
        _: NaiveDate,
    ) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn get_daily_note(&self, _: Uuid, _: NaiveDate) -> Result<Option<DailyNote>, DomainError> {
        Ok(None)
    }
    async fn upsert_daily_note(&self, n: &DailyNote) -> Result<DailyNote, DomainError> {
        Ok(n.clone())
    }
    async fn sync_goal_step_completion(
        &self,
        _: Uuid,
        goal_step_id: Uuid,
        is_completed: bool,
        _: Option<DateTime<Utc>>,
        _: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        guard.synced_goal_steps.push((goal_step_id, is_completed));
        Ok(())
    }
}

#[async_trait]
impl GoalRepository for FakeFocusEnv {
    async fn list_life_areas(&self, _: Uuid) -> Result<Vec<LifeArea>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_life_area_by_id(
        &self,
        _: Uuid,
        _: Uuid,
    ) -> Result<Option<LifeArea>, DomainError> {
        Ok(None)
    }
    async fn create_life_area(&self, a: &LifeArea) -> Result<LifeArea, DomainError> {
        Ok(a.clone())
    }
    async fn list_goals_with_steps(&self, _: Uuid) -> Result<Vec<Goal>, DomainError> {
        Ok(Vec::new())
    }
    async fn find_goal_by_id(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
    ) -> Result<Option<Goal>, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(guard
            .goals
            .get(&goal_id)
            .filter(|g| g.user_id == user_id && g.deleted_at.is_none())
            .cloned())
    }
    async fn create_goal(&self, g: &Goal) -> Result<Goal, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        guard.goals.insert(g.id, g.clone());
        Ok(g.clone())
    }
    async fn update_goal(&self, g: &Goal) -> Result<Goal, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        guard.goals.insert(g.id, g.clone());
        Ok(g.clone())
    }
    async fn soft_delete_goal_cascade(
        &self,
        _: Uuid,
        _: Uuid,
        _: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn create_goal_step(&self, s: &GoalStep) -> Result<GoalStep, DomainError> {
        Ok(s.clone())
    }
    async fn update_goal_step_with_task_sync(
        &self,
        s: &GoalStep,
        _: Option<bool>,
    ) -> Result<GoalStep, DomainError> {
        Ok(s.clone())
    }
    async fn soft_delete_goal_step_cascade(
        &self,
        _: Uuid,
        _: Uuid,
        _: Uuid,
        _: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn push_step_to_day(
        &self,
        _: Uuid,
        _: &GoalStep,
        _: NaiveDate,
        _: DateTime<Utc>,
    ) -> Result<Task, DomainError> {
        Err(DomainError::Infrastructure("unused".into()))
    }
    async fn get_daily_effort_28d(
        &self,
        _: Uuid,
        _: NaiveDate,
        _: NaiveDate,
    ) -> Result<HashMap<Uuid, HashMap<NaiveDate, i32>>, DomainError> {
        Ok(HashMap::new())
    }
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    match NaiveDate::from_ymd_opt(y, m, day) {
        Some(v) => v,
        None => panic!("invalid date"),
    }
}

fn dt(rfc3339: &str) -> DateTime<Utc> {
    match DateTime::parse_from_rfc3339(rfc3339) {
        Ok(v) => v.with_timezone(&Utc),
        Err(_) => panic!("invalid rfc3339"),
    }
}

fn build_service() -> (FocusService, FakeFocusEnv) {
    let env = FakeFocusEnv::default();
    let shared = Arc::new(env.clone());
    let clock = Arc::new(FixedClock(dt("2026-12-20T10:00:00Z")));
    let service = FocusService::with_clock(shared.clone(), shared.clone(), shared, clock);
    (service, env)
}

#[test]
fn daily_forest_five_stage_thresholds_are_exact() {
    assert_eq!(classify_forest_stage(0), ForestStage::Seed);
    assert_eq!(classify_forest_stage(24), ForestStage::Seed);
    assert_eq!(classify_forest_stage(25), ForestStage::Sprout);
    assert_eq!(classify_forest_stage(59), ForestStage::Sprout);
    assert_eq!(classify_forest_stage(60), ForestStage::Bloom);
    assert_eq!(classify_forest_stage(119), ForestStage::Bloom);
    assert_eq!(classify_forest_stage(120), ForestStage::Fruit);
    assert_eq!(classify_forest_stage(239), ForestStage::Fruit);
    assert_eq!(classify_forest_stage(240), ForestStage::Forest);
    assert_eq!(classify_forest_stage(400), ForestStage::Forest);
}

#[tokio::test]
async fn five_minute_credit_rule_and_linked_task_goal_completion_cascade() {
    let (service, env) = build_service();
    let user_id = Uuid::now_v7();
    let other_user_id = Uuid::now_v7();
    let today = d(2026, 12, 20);
    let now = dt("2026-12-20T09:00:00Z");

    // Seed a task linked to a goal step and a standalone goal
    let goal_step_id = Uuid::now_v7();
    let task_id = Uuid::now_v7();
    let goal_id = Uuid::now_v7();
    {
        let Ok(mut guard) = env.store.lock() else {
            panic!("lock failed");
        };
        guard.tasks.insert(
            task_id,
            Task {
                id: task_id,
                user_id,
                title: "Viết báo cáo Q4".to_string(),
                scheduled_date: today,
                due_time: None,
                priority: TaskPriority::Normal,
                manual_order: 1.0,
                is_completed: false,
                completed_at: None,
                reminder_minutes: None,
                goal_step_id: Some(goal_step_id),
                recurrence_rule_id: None,
                occurrence_date: None,
                subtasks: Vec::new(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
        );
        guard.goals.insert(
            goal_id,
            Goal {
                id: goal_id,
                user_id,
                life_area_id: Uuid::now_v7(),
                title: "Hoàn thành khóa học Rust".to_string(),
                description: String::new(),
                start_date: d(2026, 12, 1),
                due_date: d(2026, 12, 31),
                status: GoalStatus::Active,
                completed_at: None,
                steps: Vec::new(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
        );
    }

    // 1. Stopping at 4 minutes (240s) MUST be rejected
    let under_five = service
        .record_session(
            user_id,
            RecordFocusSessionInput {
                id: None,
                task_id: Some(task_id),
                goal_id: None,
                focus_date: today,
                started_at: now,
                ended_at: now + Duration::seconds(240),
                planned_seconds: 1500,
                actual_seconds: 240,
                status: FocusSessionStatus::StoppedPartial,
                mark_linked_completed: false,
            },
        )
        .await;
    assert!(matches!(under_five, Err(DomainError::Validation { .. })));

    // 2. Stopping at 6 minutes (360s) is credited (Seed stage: 6 min < 25)
    let Ok(partial_ok) = service
        .record_session(
            user_id,
            RecordFocusSessionInput {
                id: None,
                task_id: Some(task_id),
                goal_id: None,
                focus_date: today,
                started_at: now,
                ended_at: now + Duration::seconds(360),
                planned_seconds: 1500,
                actual_seconds: 360,
                status: FocusSessionStatus::StoppedPartial,
                mark_linked_completed: false,
            },
        )
        .await
    else {
        panic!("6-min partial session should be credited");
    };
    assert_eq!(partial_ok.today_total_minutes, 6);
    assert_eq!(partial_ok.daily_forest_stage, ForestStage::Seed);

    // 3. Completing 25-min session with mark_linked_completed=true advances tree to Sprout (31 min)
    // AND completes the task + syncs linked goal_step!
    let Ok(completed_ok) = service
        .record_session(
            user_id,
            RecordFocusSessionInput {
                id: None,
                task_id: Some(task_id),
                goal_id: None,
                focus_date: today,
                started_at: now + Duration::minutes(10),
                ended_at: now + Duration::minutes(35),
                planned_seconds: 1500,
                actual_seconds: 1500,
                status: FocusSessionStatus::Completed,
                mark_linked_completed: true,
            },
        )
        .await
    else {
        panic!("25-min completed session failed");
    };
    assert_eq!(completed_ok.today_total_minutes, 31);
    assert_eq!(completed_ok.daily_forest_stage, ForestStage::Sprout);

    {
        let Ok(guard) = env.store.lock() else {
            panic!("lock failed");
        };
        let task = guard
            .tasks
            .get(&task_id)
            .unwrap_or_else(|| panic!("missing task"));
        assert!(task.is_completed);
        assert_eq!(guard.synced_goal_steps, vec![(goal_step_id, true)]);
    }

    // 4. Completing a goal-bound session marks the goal completed
    let Ok(_) = service
        .record_session(
            user_id,
            RecordFocusSessionInput {
                id: None,
                task_id: None,
                goal_id: Some(goal_id),
                focus_date: today,
                started_at: now + Duration::minutes(40),
                ended_at: now + Duration::minutes(90),
                planned_seconds: 3000,
                actual_seconds: 3000,
                status: FocusSessionStatus::Completed,
                mark_linked_completed: true,
            },
        )
        .await
    else {
        panic!("goal-bound session failed");
    };
    {
        let Ok(guard) = env.store.lock() else {
            panic!("lock failed");
        };
        let goal = guard
            .goals
            .get(&goal_id)
            .unwrap_or_else(|| panic!("missing goal"));
        assert_eq!(goal.status, GoalStatus::Completed);
    }

    // 5. Cross-user ownership check: another user cannot bind user_id's task
    let cross_user = service
        .record_session(
            other_user_id,
            RecordFocusSessionInput {
                id: None,
                task_id: Some(task_id),
                goal_id: None,
                focus_date: today,
                started_at: now,
                ended_at: now + Duration::minutes(25),
                planned_seconds: 1500,
                actual_seconds: 1500,
                status: FocusSessionStatus::Completed,
                mark_linked_completed: true,
            },
        )
        .await;
    assert!(matches!(cross_user, Err(DomainError::NotFound(_))));
}

#[tokio::test]
async fn focus_stats_computes_streak_peak_hour_and_7d_30d_12m_series() {
    let (service, _) = build_service();
    let user_id = Uuid::now_v7();
    let today = d(2026, 12, 20);

    // Build a 3-day consecutive streak: Dec 18 (50m at 02:00 UTC = 09:00 Asia/Ho_Chi_Minh),
    // Dec 19 (90m at 02:15 UTC = 09:15 VN), Dec 20 (120m at 02:00 UTC = 09:00 VN + 30m at 13:00 UTC = 20:00 VN)
    let fixtures = [
        (d(2026, 12, 18), dt("2026-12-18T02:00:00Z"), 3000),
        (d(2026, 12, 19), dt("2026-12-19T02:15:00Z"), 5400),
        (d(2026, 12, 20), dt("2026-12-20T02:00:00Z"), 7200),
        (d(2026, 12, 20), dt("2026-12-20T13:00:00Z"), 1800),
    ];

    for (fdate, start, secs) in fixtures {
        let Ok(_) = service
            .record_session(
                user_id,
                RecordFocusSessionInput {
                    id: None,
                    task_id: None,
                    goal_id: None,
                    focus_date: fdate,
                    started_at: start,
                    ended_at: start + Duration::seconds(i64::from(secs)),
                    planned_seconds: secs,
                    actual_seconds: secs,
                    status: FocusSessionStatus::Completed,
                    mark_linked_completed: false,
                },
            )
            .await
        else {
            panic!("fixture insert failed");
        };
    }

    // 7d stats in Asia/Ho_Chi_Minh timezone
    let Ok(stats_7d) = service
        .get_stats(user_id, FocusStatsRange::Days7, today, Some("Asia/Ho_Chi_Minh"))
        .await
    else {
        panic!("get_stats 7d failed");
    };
    assert_eq!(stats_7d.today_total_minutes, 150); // 120 + 30
    assert_eq!(stats_7d.daily_forest_stage, ForestStage::Fruit); // 120..239 -> Fruit
    assert_eq!(stats_7d.focus_streak_days, 3);
    assert_eq!(
        stats_7d.peak_hour_label.as_deref(),
        Some("09:00 - 10:00")
    );
    assert_eq!(stats_7d.chart_series.len(), 7);
    assert_eq!(stats_7d.chart_series.last().map(|p| p.minutes), Some(150));
    assert_eq!(stats_7d.recent_sessions.len(), 4);

    // 30d stats
    let Ok(stats_30d) = service
        .get_stats(user_id, FocusStatsRange::Days30, today, Some("Asia/Ho_Chi_Minh"))
        .await
    else {
        panic!("get_stats 30d failed");
    };
    assert_eq!(stats_30d.chart_series.len(), 30);

    // 12m stats
    let Ok(stats_12m) = service
        .get_stats(
            user_id,
            FocusStatsRange::Months12,
            today,
            Some("Asia/Ho_Chi_Minh"),
        )
        .await
    else {
        panic!("get_stats 12m failed");
    };
    assert_eq!(stats_12m.chart_series.len(), 12);
    assert_eq!(
        stats_12m.chart_series.last().map(|p| (p.label.as_str(), p.minutes)),
        Some(("12/2026", 290)) // 50 + 90 + 150
    );
}
