#![allow(clippy::panic)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, NaiveTime, Utc};
use daynook_api::domain::error::DomainError;
use daynook_api::domain::task::{
    recurrence_matches_date, DailyNote, MovedBacklogTask, RecurrenceRule, RecurrenceRuleType,
    Subtask, Task, TaskPriority, TodayReorderGroup,
};
use daynook_api::service::ports::TaskRepository;
use daynook_api::service::task_service::{
    CreateTaskCommand, RecurrenceRuleCommand, TaskService, UpdateRecurrenceRuleCommand,
    UpdateSubtaskCommand, UpdateTaskCommand,
};
use uuid::Uuid;

#[derive(Default)]
struct FakeTaskStore {
    tasks: HashMap<Uuid, Task>,
    rules: HashMap<Uuid, RecurrenceRule>,
    daily_notes: HashMap<(Uuid, NaiveDate), DailyNote>,
    synced_goal_steps: Vec<(Uuid, bool)>,
}

#[derive(Default)]
struct FakeTaskRepo {
    store: Mutex<FakeTaskStore>,
}

impl FakeTaskRepo {
    fn lock_store(&self) -> std::sync::MutexGuard<'_, FakeTaskStore> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn insert_raw_task(&self, task: Task) {
        self.lock_store().tasks.insert(task.id, task);
    }

    fn synced_steps(&self) -> Vec<(Uuid, bool)> {
        self.lock_store().synced_goal_steps.clone()
    }
}

#[async_trait]
impl TaskRepository for FakeTaskRepo {
    async fn list_tasks_for_date(
        &self,
        user_id: Uuid,
        scheduled_date: NaiveDate,
    ) -> Result<Vec<Task>, DomainError> {
        let store = self.lock_store();
        Ok(store
            .tasks
            .values()
            .filter(|t| {
                t.user_id == user_id
                    && t.scheduled_date == scheduled_date
                    && t.deleted_at.is_none()
            })
            .map(|t| {
                let mut cloned = t.clone();
                cloned.subtasks.retain(|s| s.deleted_at.is_none());
                cloned
            })
            .collect())
    }

    async fn list_tasks_in_date_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<Task>, DomainError> {
        let store = self.lock_store();
        Ok(store
            .tasks
            .values()
            .filter(|t| {
                t.user_id == user_id
                    && t.scheduled_date >= start_date
                    && t.scheduled_date <= end_date
                    && t.deleted_at.is_none()
            })
            .map(|t| {
                let mut cloned = t.clone();
                cloned.subtasks.retain(|s| s.deleted_at.is_none());
                cloned
            })
            .collect())
    }

    async fn count_overdue_backlog(
        &self,
        user_id: Uuid,
        before_date: NaiveDate,
    ) -> Result<i64, DomainError> {
        let store = self.lock_store();
        let count = store
            .tasks
            .values()
            .filter(|t| {
                t.user_id == user_id
                    && t.deleted_at.is_none()
                    && !t.is_completed
                    && t.scheduled_date < before_date
            })
            .count();
        Ok(i64::try_from(count).unwrap_or(0))
    }

    async fn find_task_by_id(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        include_deleted: bool,
    ) -> Result<Option<Task>, DomainError> {
        let store = self.lock_store();
        Ok(store
            .tasks
            .get(&task_id)
            .filter(|t| t.user_id == user_id && (include_deleted || t.deleted_at.is_none()))
            .map(|t| {
                let mut cloned = t.clone();
                cloned.subtasks.retain(|s| s.deleted_at.is_none());
                cloned
            }))
    }

    async fn create_task(&self, task: &Task) -> Result<Task, DomainError> {
        let mut store = self.lock_store();
        if let (Some(rule_id), Some(occ_date)) = (task.recurrence_rule_id, task.occurrence_date) {
            let dup = store.tasks.values().any(|t| {
                t.deleted_at.is_none()
                    && t.recurrence_rule_id == Some(rule_id)
                    && t.occurrence_date == Some(occ_date)
            });
            if dup {
                return Err(DomainError::Conflict("Trùng phiên bản lặp lại".to_string()));
            }
        }
        store.tasks.insert(task.id, task.clone());
        Ok(task.clone())
    }

    async fn update_task(&self, task: &Task) -> Result<Task, DomainError> {
        let mut store = self.lock_store();
        store.tasks.insert(task.id, task.clone());
        Ok(task.clone())
    }

    async fn soft_delete_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut store = self.lock_store();
        if let Some(t) = store.tasks.get_mut(&task_id) {
            if t.user_id == user_id && t.deleted_at.is_none() {
                t.deleted_at = Some(deleted_at);
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn restore_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        restored_at: DateTime<Utc>,
    ) -> Result<Option<Task>, DomainError> {
        let mut store = self.lock_store();
        if let Some(t) = store.tasks.get_mut(&task_id) {
            if t.user_id == user_id {
                t.deleted_at = None;
                t.updated_at = restored_at;
                return Ok(Some(t.clone()));
            }
        }
        Ok(None)
    }

    async fn update_task_orders(
        &self,
        user_id: Uuid,
        orders: &[(Uuid, f64)],
        updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        let mut store = self.lock_store();
        for (id, order) in orders {
            if let Some(t) = store.tasks.get_mut(id) {
                if t.user_id == user_id {
                    t.manual_order = *order;
                    t.updated_at = updated_at;
                }
            }
        }
        Ok(())
    }

    async fn rollover_backlog(
        &self,
        user_id: Uuid,
        target_date: NaiveDate,
        updated_at: DateTime<Utc>,
    ) -> Result<Vec<MovedBacklogTask>, DomainError> {
        let mut store = self.lock_store();
        let mut moved = Vec::new();
        for task in store.tasks.values_mut() {
            if task.user_id == user_id
                && task.deleted_at.is_none()
                && !task.is_completed
                && task.scheduled_date < target_date
            {
                moved.push(MovedBacklogTask {
                    task_id: task.id,
                    previous_date: task.scheduled_date,
                });
                task.scheduled_date = target_date;
                task.updated_at = updated_at;
            }
        }
        Ok(moved)
    }

    async fn create_subtask(&self, subtask: &Subtask) -> Result<Subtask, DomainError> {
        let mut store = self.lock_store();
        if let Some(parent) = store.tasks.get_mut(&subtask.task_id) {
            parent.subtasks.push(subtask.clone());
        }
        Ok(subtask.clone())
    }

    async fn update_subtask(&self, subtask: &Subtask) -> Result<Subtask, DomainError> {
        let mut store = self.lock_store();
        if let Some(parent) = store.tasks.get_mut(&subtask.task_id) {
            if let Some(slot) = parent.subtasks.iter_mut().find(|s| s.id == subtask.id) {
                *slot = subtask.clone();
            }
        }
        Ok(subtask.clone())
    }

    async fn soft_delete_subtask(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        subtask_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut store = self.lock_store();
        if let Some(parent) = store.tasks.get_mut(&task_id) {
            if parent.user_id == user_id {
                if let Some(sub) = parent
                    .subtasks
                    .iter_mut()
                    .find(|s| s.id == subtask_id && s.deleted_at.is_none())
                {
                    sub.deleted_at = Some(deleted_at);
                    return Ok(true);
                }
            }
        }
        Ok(false)
    }

    async fn create_recurrence_rule(
        &self,
        rule: &RecurrenceRule,
    ) -> Result<RecurrenceRule, DomainError> {
        self.lock_store().rules.insert(rule.id, rule.clone());
        Ok(rule.clone())
    }

    async fn list_recurrence_rules(&self, user_id: Uuid) -> Result<Vec<RecurrenceRule>, DomainError> {
        let store = self.lock_store();
        Ok(store
            .rules
            .values()
            .filter(|r| r.user_id == user_id && r.deleted_at.is_none())
            .cloned()
            .collect())
    }

    async fn find_recurrence_rule_by_id(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
    ) -> Result<Option<RecurrenceRule>, DomainError> {
        let store = self.lock_store();
        Ok(store
            .rules
            .get(&rule_id)
            .filter(|r| r.user_id == user_id && r.deleted_at.is_none())
            .cloned())
    }

    async fn update_recurrence_rule(
        &self,
        rule: &RecurrenceRule,
    ) -> Result<RecurrenceRule, DomainError> {
        self.lock_store().rules.insert(rule.id, rule.clone());
        Ok(rule.clone())
    }

    async fn soft_delete_recurrence_rule(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut store = self.lock_store();
        if let Some(r) = store.rules.get_mut(&rule_id) {
            if r.user_id == user_id && r.deleted_at.is_none() {
                r.deleted_at = Some(deleted_at);
                return Ok(true);
            }
        }
        Ok(false)
    }

    async fn has_recurrence_occurrence(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
        occurrence_date: NaiveDate,
    ) -> Result<bool, DomainError> {
        let store = self.lock_store();
        Ok(store.tasks.values().any(|t| {
            t.user_id == user_id
                && t.recurrence_rule_id == Some(rule_id)
                && t.occurrence_date == Some(occurrence_date)
        }))
    }

    async fn get_daily_note(
        &self,
        user_id: Uuid,
        note_date: NaiveDate,
    ) -> Result<Option<DailyNote>, DomainError> {
        Ok(self
            .lock_store()
            .daily_notes
            .get(&(user_id, note_date))
            .cloned())
    }

    async fn upsert_daily_note(&self, note: &DailyNote) -> Result<DailyNote, DomainError> {
        self.lock_store()
            .daily_notes
            .insert((note.user_id, note.note_date), note.clone());
        Ok(note.clone())
    }

    async fn sync_goal_step_completion(
        &self,
        _user_id: Uuid,
        goal_step_id: Uuid,
        is_completed: bool,
        _completed_at: Option<DateTime<Utc>>,
        _updated_at: DateTime<Utc>,
    ) -> Result<(), DomainError> {
        self.lock_store()
            .synced_goal_steps
            .push((goal_step_id, is_completed));
        Ok(())
    }
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap_or_else(|| panic!("invalid test date"))
}

fn t(h: u32, m: u32) -> NaiveTime {
    NaiveTime::from_hms_opt(h, m, 0).unwrap_or_else(|| panic!("invalid test time"))
}

#[tokio::test]
async fn today_view_smart_sorts_four_groups_and_selects_up_next() {
    let repo = Arc::new(FakeTaskRepo::default());
    let service = TaskService::new(repo);
    let uid = Uuid::new_v4();
    let today = d(2026, 12, 26);

    // Create in scrambled order
    let normal_untimed = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Mua đồ dùng sổ tay".to_string(),
                scheduled_date: today,
                due_time: None,
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create failed: {e}"));

    let timed_late = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Họp chiều 15:00".to_string(),
                scheduled_date: today,
                due_time: Some(t(15, 0)),
                priority: TaskPriority::Normal,
                reminder_minutes: Some(15),
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create failed: {e}"));

    let timed_early = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Gửi báo cáo 09:30".to_string(),
                scheduled_date: today,
                due_time: Some(t(9, 30)),
                priority: TaskPriority::Normal,
                reminder_minutes: Some(10),
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create failed: {e}"));

    let urgent = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Nộp hồ sơ khẩn".to_string(),
                scheduled_date: today,
                due_time: None,
                priority: TaskPriority::UrgentImportant,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create failed: {e}"));

    let done_task = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Chạy bộ sáng".to_string(),
                scheduled_date: today,
                due_time: Some(t(6, 30)),
                priority: TaskPriority::UrgentImportant,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create failed: {e}"));

    let _ = service
        .update_task(
            uid,
            done_task.id,
            UpdateTaskCommand {
                is_completed: Some(true),
                ..Default::default()
            },
        )
        .await;

    let view = service
        .get_today_view(uid, today, Some(t(10, 0)))
        .await
        .unwrap_or_else(|e| panic!("get_today_view failed: {e}"));

    let ordered_ids: Vec<Uuid> = view.tasks.iter().map(|task| task.id).collect();
    assert_eq!(
        ordered_ids,
        vec![
            urgent.id,
            timed_early.id,
            timed_late.id,
            normal_untimed.id,
            done_task.id,
        ]
    );
    // At 10:00, 09:30 has passed -> Up Next picks 15:00
    assert_eq!(
        view.up_next_task.as_ref().map(|x| x.id),
        Some(timed_late.id)
    );
    assert_eq!(view.completion_pct, 20.0);
}

#[tokio::test]
async fn subtasks_enforce_100_limit_and_auto_complete_or_revert_parent_with_goal_sync() {
    let repo = Arc::new(FakeTaskRepo::default());
    let service = TaskService::new(repo.clone());
    let uid = Uuid::new_v4();
    let today = d(2026, 12, 26);

    // Reject creating a task with 101 initial subtasks
    let too_many = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Quá giới hạn".to_string(),
                scheduled_date: today,
                due_time: None,
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: (0..101).map(|i| format!("Bước {i}")).collect(),
            },
        )
        .await;
    assert!(matches!(too_many, Err(DomainError::Validation { .. })));

    // Create task with 2 subtasks & attach a goal_step_id to verify cascade hook
    let mut created = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Viết bài tổng kết".to_string(),
                scheduled_date: today,
                due_time: None,
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec!["Lập dàn ý".to_string(), "Hoàn thiện nháp".to_string()],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create failed: {e}"));

    let step_id = Uuid::new_v4();
    created.goal_step_id = Some(step_id);
    repo.insert_raw_task(created.clone());

    let s1 = created.subtasks[0].id;
    let s2 = created.subtasks[1].id;

    // Checking first subtask keeps parent incomplete
    let after_s1 = service
        .update_subtask(
            uid,
            created.id,
            s1,
            UpdateSubtaskCommand {
                title: None,
                is_completed: Some(true),
            },
        )
        .await
        .unwrap_or_else(|e| panic!("update_subtask failed: {e}"));
    assert!(!after_s1.is_completed);

    // Checking second subtask reaches 100% -> parent auto-completes + syncs goal step
    let after_s2 = service
        .update_subtask(
            uid,
            created.id,
            s2,
            UpdateSubtaskCommand {
                title: None,
                is_completed: Some(true),
            },
        )
        .await
        .unwrap_or_else(|e| panic!("update_subtask failed: {e}"));
    assert!(after_s2.is_completed);
    assert!(after_s2.completed_at.is_some());

    // Unchecking one subtask reverts parent back to incomplete
    let reverted = service
        .update_subtask(
            uid,
            created.id,
            s1,
            UpdateSubtaskCommand {
                title: None,
                is_completed: Some(false),
            },
        )
        .await
        .unwrap_or_else(|e| panic!("revert failed: {e}"));
    assert!(!reverted.is_completed);
    assert_eq!(repo.synced_steps(), vec![(step_id, true), (step_id, false)]);

    // Fill up to 100 subtasks, then verify 101st is rejected
    for i in 2..100 {
        assert!(service
            .add_subtask(uid, created.id, &format!("Sub {i}"))
            .await
            .is_ok());
    }
    let overflow = service.add_subtask(uid, created.id, "Sub 101").await;
    assert!(matches!(overflow, Err(DomainError::Validation { .. })));
}

#[tokio::test]
async fn recurrence_rules_handle_all_four_modes_month_end_clamping_and_stop() {
    let repo = Arc::new(FakeTaskRepo::default());
    let service = TaskService::new(repo);
    let uid = Uuid::new_v4();

    // 1. Monthly day 31 clamps to Feb 28 (non-leap 2026), Feb 29 (leap 2028), and Apr 30
    let monthly_rule = RecurrenceRule {
        id: Uuid::new_v4(),
        user_id: uid,
        rule_type: RecurrenceRuleType::MonthlyDay,
        weekdays: None,
        day_of_month: Some(31),
        nth_week: None,
        nth_weekday: None,
        interval_days: None,
        start_date: d(2026, 1, 1),
        end_date: None,
        template_title: "Chốt sổ cuối tháng".to_string(),
        template_priority: TaskPriority::Normal,
        template_due_time: None,
        template_reminder_minutes: None,
        created_at: Utc::now(),
        updated_at: Utc::now(),
        deleted_at: None,
    };
    assert!(recurrence_matches_date(&monthly_rule, d(2026, 1, 31)));
    assert!(recurrence_matches_date(&monthly_rule, d(2026, 2, 28)));
    assert!(!recurrence_matches_date(&monthly_rule, d(2026, 2, 27)));
    assert!(recurrence_matches_date(&monthly_rule, d(2028, 2, 29)));
    assert!(recurrence_matches_date(&monthly_rule, d(2026, 4, 30)));

    // 2. Monthly Nth weekday: 1st Monday and Last (5) Friday
    let first_monday = RecurrenceRule {
        rule_type: RecurrenceRuleType::MonthlyNthWeekday,
        day_of_month: None,
        nth_week: Some(1),
        nth_weekday: Some(1), // Mon
        ..monthly_rule.clone()
    };
    assert!(recurrence_matches_date(&first_monday, d(2026, 12, 7))); // Mon Dec 7 2026
    assert!(!recurrence_matches_date(&first_monday, d(2026, 12, 14)));

    let last_friday = RecurrenceRule {
        rule_type: RecurrenceRuleType::MonthlyNthWeekday,
        day_of_month: None,
        nth_week: Some(5),
        nth_weekday: Some(5), // Fri
        ..monthly_rule.clone()
    };
    assert!(recurrence_matches_date(&last_friday, d(2026, 12, 25))); // Last Fri of Dec 2026
    assert!(!recurrence_matches_date(&last_friday, d(2026, 12, 18)));

    // 3. Weekly Mon/Wed/Fri + materialization via service & update/stop preserving history
    let created = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Tập thể dục".to_string(),
                scheduled_date: d(2026, 12, 21), // Monday
                due_time: Some(t(7, 0)),
                priority: TaskPriority::Normal,
                reminder_minutes: Some(10),
                recurrence: Some(RecurrenceRuleCommand {
                    rule_type: RecurrenceRuleType::WeeklyDays,
                    weekdays: Some(vec![1, 3, 5]),
                    day_of_month: None,
                    nth_week: None,
                    nth_weekday: None,
                    interval_days: None,
                    start_date: d(2026, 12, 21),
                    end_date: None,
                }),
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create recurring task failed: {e}"));

    let rule_id = created
        .recurrence_rule_id
        .unwrap_or_else(|| panic!("expected recurrence_rule_id"));

    // Wednesday Dec 23 auto-materializes once (and never duplicates on second call)
    let wed_view_1 = service
        .get_today_view(uid, d(2026, 12, 23), None)
        .await
        .unwrap_or_else(|e| panic!("wed view failed: {e}"));
    assert_eq!(wed_view_1.tasks.len(), 1);
    let wed_view_2 = service
        .get_today_view(uid, d(2026, 12, 23), None)
        .await
        .unwrap_or_else(|e| panic!("wed view 2 failed: {e}"));
    assert_eq!(wed_view_2.tasks.len(), 1);

    // Mark Wednesday completed, then update rule title and verify Friday uses updated title
    let _ = service
        .update_task(
            uid,
            wed_view_1.tasks[0].id,
            UpdateTaskCommand {
                is_completed: Some(true),
                ..Default::default()
            },
        )
        .await;

    let updated_rule = service
        .update_recurrence_rule(
            uid,
            rule_id,
            UpdateRecurrenceRuleCommand {
                template_title: Some("Tập gym buổi sáng".to_string()),
                ..Default::default()
            },
        )
        .await
        .unwrap_or_else(|e| panic!("update rule failed: {e}"));
    assert_eq!(updated_rule.template_title, "Tập gym buổi sáng");

    let fri_view = service
        .get_today_view(uid, d(2026, 12, 25), None)
        .await
        .unwrap_or_else(|e| panic!("fri view failed: {e}"));
    assert_eq!(fri_view.tasks[0].title, "Tập gym buổi sáng");

    // Stop rule -> future Monday Dec 28 has no task, while completed Wednesday remains intact
    assert!(service.stop_recurrence_rule(uid, rule_id).await.is_ok());
    let mon_next = service
        .get_today_view(uid, d(2026, 12, 28), None)
        .await
        .unwrap_or_else(|e| panic!("next mon failed: {e}"));
    assert!(mon_next.tasks.is_empty());

    let wed_preserved = service
        .get_today_view(uid, d(2026, 12, 23), None)
        .await
        .unwrap_or_else(|e| panic!("wed preserved failed: {e}"));
    assert_eq!(wed_preserved.tasks.len(), 1);
    assert!(wed_preserved.tasks[0].is_completed);

    // 4. Every N days
    let every_3_days = RecurrenceRule {
        rule_type: RecurrenceRuleType::EveryNDays,
        day_of_month: None,
        interval_days: Some(3),
        start_date: d(2026, 12, 1),
        ..monthly_rule
    };
    assert!(recurrence_matches_date(&every_3_days, d(2026, 12, 1)));
    assert!(!recurrence_matches_date(&every_3_days, d(2026, 12, 2)));
    assert!(recurrence_matches_date(&every_3_days, d(2026, 12, 4)));
}

#[tokio::test]
async fn rollover_duplicate_restore_reorder_and_daily_note_behave_as_specified() {
    let repo = Arc::new(FakeTaskRepo::default());
    let service = TaskService::new(repo);
    let uid = Uuid::new_v4();
    let yesterday = d(2026, 12, 25);
    let today = d(2026, 12, 26);

    // Backlog rollover moves incomplete prior tasks and returns previous_date for Undo
    let backlog = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Việc tồn hôm qua".to_string(),
                scheduled_date: yesterday,
                due_time: None,
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec!["Mục con 1".to_string()],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create backlog failed: {e}"));

    let moved = service
        .rollover_backlog(uid, today)
        .await
        .unwrap_or_else(|e| panic!("rollover failed: {e}"));
    assert_eq!(moved.len(), 1);
    assert_eq!(moved[0].task_id, backlog.id);
    assert_eq!(moved[0].previous_date, yesterday);

    // Complete subtask on original, then duplicate -> duplicate resets subtasks to incomplete
    let _ = service
        .update_subtask(
            uid,
            backlog.id,
            backlog.subtasks[0].id,
            UpdateSubtaskCommand {
                title: None,
                is_completed: Some(true),
            },
        )
        .await;
    let dup = service
        .duplicate_task(uid, backlog.id)
        .await
        .unwrap_or_else(|e| panic!("duplicate failed: {e}"));
    assert_ne!(dup.id, backlog.id);
    assert!(!dup.is_completed);
    assert_eq!(dup.subtasks.len(), 1);
    assert!(!dup.subtasks[0].is_completed);

    // Soft-delete + restore (Undo toast)
    assert!(service.delete_task(uid, dup.id).await.is_ok());
    let restored = service
        .restore_task(uid, dup.id)
        .await
        .unwrap_or_else(|e| panic!("restore failed: {e}"));
    assert_eq!(restored.id, dup.id);

    // Group-scoped 6-dot reorder: succeeds within NormalUntimed, rejects Timed Normal task
    let untimed_2 = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Việc thường 2".to_string(),
                scheduled_date: today,
                due_time: None,
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create untimed_2 failed: {e}"));

    let timed = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: None,
                title: "Có giờ 14:00".to_string(),
                scheduled_date: today,
                due_time: Some(t(14, 0)),
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create timed failed: {e}"));

    assert!(service
        .reorder_tasks(
            uid,
            today,
            TodayReorderGroup::NormalUntimed,
            &[untimed_2.id, restored.id]
        )
        .await
        .is_ok());

    let bad_reorder = service
        .reorder_tasks(
            uid,
            today,
            TodayReorderGroup::NormalUntimed,
            &[timed.id, untimed_2.id],
        )
        .await;
    assert!(matches!(bad_reorder, Err(DomainError::Validation { .. })));

    // Daily Note upsert & 10,000-char validation
    assert!(service
        .upsert_daily_note(uid, today, "Hôm nay tập trung tốt.")
        .await
        .is_ok());
    let too_long_note = service
        .upsert_daily_note(uid, today, &"x".repeat(10_001))
        .await;
    assert!(matches!(too_long_note, Err(DomainError::Validation { .. })));
}

#[tokio::test]
async fn create_task_is_idempotent_on_client_id_retry_and_recurrence_list_paginates() {
    let repo = Arc::new(FakeTaskRepo::default());
    let service = TaskService::new(repo);
    let uid = Uuid::new_v4();
    let today = d(2026, 12, 27);
    let client_task_id = Uuid::new_v4();

    // First creation with client-provided UUID
    let first = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: Some(client_task_id),
                title: "Gửi email xác nhận".to_string(),
                scheduled_date: today,
                due_time: None,
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("first create failed: {e}"));

    // Retrying with the exact same UUID returns the existing task without creating duplicates
    let retry = service
        .create_task(
            uid,
            CreateTaskCommand {
                id: Some(client_task_id),
                title: "Gửi email xác nhận".to_string(),
                scheduled_date: today,
                due_time: None,
                priority: TaskPriority::Normal,
                reminder_minutes: None,
                recurrence: None,
                subtasks: vec![],
            },
        )
        .await
        .unwrap_or_else(|e| panic!("idempotent retry failed: {e}"));

    assert_eq!(first.id, retry.id);
    let view = service
        .get_today_view(uid, today, None)
        .await
        .unwrap_or_else(|e| panic!("today view failed: {e}"));
    assert_eq!(view.tasks.len(), 1);

    // Seed 3 recurring rules and test pagination + server-side MAX_PAGE_LIMIT=100 clamping
    for i in 1..=3 {
        let _ = service
            .create_task(
                uid,
                CreateTaskCommand {
                    id: None,
                    title: format!("Việc lặp {i}"),
                    scheduled_date: today,
                    due_time: None,
                    priority: TaskPriority::Normal,
                    reminder_minutes: None,
                    recurrence: Some(RecurrenceRuleCommand {
                        rule_type: RecurrenceRuleType::EveryNDays,
                        weekdays: None,
                        day_of_month: None,
                        nth_week: None,
                        nth_weekday: None,
                        interval_days: Some(i),
                        start_date: today,
                        end_date: None,
                    }),
                    subtasks: vec![],
                },
            )
            .await
            .unwrap_or_else(|e| panic!("seed rule {i} failed: {e}"));
    }

    // limit = 0 must be rejected
    assert!(matches!(
        service
            .list_recurrence_rules_paginated(uid, Some(0), Some(0))
            .await,
        Err(DomainError::Validation { .. })
    ));

    // limit = 500 is clamped to 100 on server
    let clamped = service
        .list_recurrence_rules_paginated(uid, Some(500), Some(0))
        .await
        .unwrap_or_else(|e| panic!("clamped page failed: {e}"));
    assert_eq!(clamped.limit, 100);
    assert_eq!(clamped.total, 3);
    assert_eq!(clamped.items.len(), 3);

    // Slice page: limit = 2, offset = 1 -> returns 2 items with total = 3
    let slice = service
        .list_recurrence_rules_paginated(uid, Some(2), Some(1))
        .await
        .unwrap_or_else(|e| panic!("slice page failed: {e}"));
    assert_eq!(slice.total, 3);
    assert_eq!(slice.items.len(), 2);
}
