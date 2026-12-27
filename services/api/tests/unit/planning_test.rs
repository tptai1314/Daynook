#![allow(clippy::panic)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use daynook_api::domain::error::DomainError;
use daynook_api::domain::goal::{Goal, GoalStatus, GoalStep, LifeArea};
use daynook_api::domain::planning::{
    DeadlineEntityType, WeeklyDayNote, WeeklyPlan, YearlyItemPriority, YearlyMonthItem,
    YearlyMonthSubtask, YearlyPlan,
};
use daynook_api::domain::task::{
    DailyNote, MovedBacklogTask, RecurrenceRule, RecurrenceRuleType, Subtask, Task, TaskPriority,
};
use daynook_api::service::plan_service::{
    CreateMonthItemCommand, PlanService, UpdateMonthItemCommand, UpsertMonthSubtaskInput,
};
use daynook_api::service::ports::{GoalRepository, PlanRepository, TaskRepository};
use uuid::Uuid;

#[derive(Default)]
struct FakePlanStore {
    weekly_plans: HashMap<(Uuid, NaiveDate), WeeklyPlan>,
    weekly_day_notes: HashMap<(Uuid, NaiveDate), WeeklyDayNote>,
    yearly_plans: HashMap<(Uuid, i16), YearlyPlan>,
    month_items: HashMap<Uuid, YearlyMonthItem>,
}

#[derive(Default)]
struct FakePlanRepo {
    store: Mutex<FakePlanStore>,
}

impl FakePlanRepo {
    fn lock(&self) -> std::sync::MutexGuard<'_, FakePlanStore> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }
}

#[async_trait]
impl PlanRepository for FakePlanRepo {
    async fn get_weekly_plan(
        &self,
        user_id: Uuid,
        week_start_date: NaiveDate,
    ) -> Result<Option<WeeklyPlan>, DomainError> {
        Ok(self.lock().weekly_plans.get(&(user_id, week_start_date)).cloned())
    }

    async fn upsert_weekly_plan(&self, plan: &WeeklyPlan) -> Result<WeeklyPlan, DomainError> {
        self.lock()
            .weekly_plans
            .insert((plan.user_id, plan.week_start_date), plan.clone());
        Ok(plan.clone())
    }

    async fn list_weekly_day_notes_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<WeeklyDayNote>, DomainError> {
        Ok(self
            .lock()
            .weekly_day_notes
            .values()
            .filter(|n| n.user_id == user_id && n.note_date >= start_date && n.note_date <= end_date)
            .cloned()
            .collect())
    }

    async fn upsert_weekly_day_note(
        &self,
        note: &WeeklyDayNote,
    ) -> Result<WeeklyDayNote, DomainError> {
        self.lock()
            .weekly_day_notes
            .insert((note.user_id, note.note_date), note.clone());
        Ok(note.clone())
    }

    async fn get_yearly_plan(
        &self,
        user_id: Uuid,
        year: i16,
    ) -> Result<Option<YearlyPlan>, DomainError> {
        Ok(self.lock().yearly_plans.get(&(user_id, year)).cloned())
    }

    async fn upsert_yearly_plan(&self, plan: &YearlyPlan) -> Result<YearlyPlan, DomainError> {
        self.lock()
            .yearly_plans
            .insert((plan.user_id, plan.year), plan.clone());
        Ok(plan.clone())
    }

    async fn list_yearly_month_items(
        &self,
        user_id: Uuid,
        yearly_plan_id: Uuid,
    ) -> Result<Vec<YearlyMonthItem>, DomainError> {
        Ok(self
            .lock()
            .month_items
            .values()
            .filter(|i| {
                i.user_id == user_id && i.yearly_plan_id == yearly_plan_id && i.deleted_at.is_none()
            })
            .cloned()
            .collect())
    }

    async fn find_yearly_month_item_by_id(
        &self,
        user_id: Uuid,
        item_id: Uuid,
    ) -> Result<Option<YearlyMonthItem>, DomainError> {
        Ok(self
            .lock()
            .month_items
            .get(&item_id)
            .filter(|i| i.user_id == user_id && i.deleted_at.is_none())
            .cloned())
    }

    async fn create_yearly_month_item(
        &self,
        item: &YearlyMonthItem,
    ) -> Result<YearlyMonthItem, DomainError> {
        self.lock().month_items.insert(item.id, item.clone());
        Ok(item.clone())
    }

    async fn update_yearly_month_item(
        &self,
        item: &YearlyMonthItem,
        replaced_subtasks: Option<&[YearlyMonthSubtask]>,
    ) -> Result<YearlyMonthItem, DomainError> {
        let mut updated = item.clone();
        if let Some(subs) = replaced_subtasks {
            updated.subtasks = subs.to_vec();
        }
        self.lock().month_items.insert(updated.id, updated.clone());
        Ok(updated)
    }

    async fn soft_delete_yearly_month_item(
        &self,
        user_id: Uuid,
        item_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut store = self.lock();
        if let Some(item) = store.month_items.get_mut(&item_id) {
            if item.user_id == user_id && item.deleted_at.is_none() {
                item.deleted_at = Some(deleted_at);
                return Ok(true);
            }
        }
        Ok(false)
    }
}

#[derive(Default)]
struct MiniTaskRepo {
    tasks: Mutex<Vec<Task>>,
    rules: Mutex<Vec<RecurrenceRule>>,
}

#[async_trait]
impl TaskRepository for MiniTaskRepo {
    async fn list_tasks_for_date(&self, uid: Uuid, date: NaiveDate) -> Result<Vec<Task>, DomainError> {
        Ok(self
            .tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|t| t.user_id == uid && t.scheduled_date == date && t.deleted_at.is_none())
            .cloned()
            .collect())
    }
    async fn list_tasks_in_date_range(
        &self,
        uid: Uuid,
        start: NaiveDate,
        end: NaiveDate,
    ) -> Result<Vec<Task>, DomainError> {
        Ok(self
            .tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|t| {
                t.user_id == uid
                    && t.deleted_at.is_none()
                    && t.scheduled_date >= start
                    && t.scheduled_date <= end
            })
            .cloned()
            .collect())
    }
    async fn count_overdue_backlog(&self, _: Uuid, _: NaiveDate) -> Result<i64, DomainError> {
        Ok(0)
    }
    async fn find_task_by_id(&self, _: Uuid, _: Uuid, _: bool) -> Result<Option<Task>, DomainError> {
        Ok(None)
    }
    async fn create_task(&self, task: &Task) -> Result<Task, DomainError> {
        self.tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(task.clone());
        Ok(task.clone())
    }
    async fn update_task(&self, task: &Task) -> Result<Task, DomainError> {
        Ok(task.clone())
    }
    async fn soft_delete_task(&self, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn restore_task(&self, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<Option<Task>, DomainError> {
        Ok(None)
    }
    async fn update_task_orders(&self, _: Uuid, _: &[(Uuid, f64)], _: DateTime<Utc>) -> Result<(), DomainError> {
        Ok(())
    }
    async fn rollover_backlog(&self, _: Uuid, _: NaiveDate, _: DateTime<Utc>) -> Result<Vec<MovedBacklogTask>, DomainError> {
        Ok(vec![])
    }
    async fn create_subtask(&self, sub: &Subtask) -> Result<Subtask, DomainError> {
        Ok(sub.clone())
    }
    async fn update_subtask(&self, sub: &Subtask) -> Result<Subtask, DomainError> {
        Ok(sub.clone())
    }
    async fn soft_delete_subtask(&self, _: Uuid, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn create_recurrence_rule(&self, rule: &RecurrenceRule) -> Result<RecurrenceRule, DomainError> {
        self.rules
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .push(rule.clone());
        Ok(rule.clone())
    }
    async fn list_recurrence_rules(&self, uid: Uuid) -> Result<Vec<RecurrenceRule>, DomainError> {
        Ok(self
            .rules
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|r| r.user_id == uid && r.deleted_at.is_none())
            .cloned()
            .collect())
    }
    async fn find_recurrence_rule_by_id(&self, _: Uuid, _: Uuid) -> Result<Option<RecurrenceRule>, DomainError> {
        Ok(None)
    }
    async fn update_recurrence_rule(&self, rule: &RecurrenceRule) -> Result<RecurrenceRule, DomainError> {
        Ok(rule.clone())
    }
    async fn soft_delete_recurrence_rule(&self, _: Uuid, _: Uuid, _: DateTime<Utc>) -> Result<bool, DomainError> {
        Ok(false)
    }
    async fn has_recurrence_occurrence(
        &self,
        uid: Uuid,
        rule_id: Uuid,
        occ_date: NaiveDate,
    ) -> Result<bool, DomainError> {
        Ok(self
            .tasks
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .any(|t| {
                t.user_id == uid
                    && t.recurrence_rule_id == Some(rule_id)
                    && t.occurrence_date == Some(occ_date)
            }))
    }
    async fn get_daily_note(&self, _: Uuid, _: NaiveDate) -> Result<Option<DailyNote>, DomainError> {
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

#[derive(Default)]
struct MiniGoalRepo {
    goals: Mutex<Vec<Goal>>,
}

#[async_trait]
impl GoalRepository for MiniGoalRepo {
    async fn list_life_areas(&self, _: Uuid) -> Result<Vec<LifeArea>, DomainError> {
        Ok(vec![])
    }
    async fn find_life_area_by_id(&self, _: Uuid, _: Uuid) -> Result<Option<LifeArea>, DomainError> {
        Ok(None)
    }
    async fn create_life_area(&self, a: &LifeArea) -> Result<LifeArea, DomainError> {
        Ok(a.clone())
    }
    async fn list_goals_with_steps(&self, uid: Uuid) -> Result<Vec<Goal>, DomainError> {
        Ok(self
            .goals
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .filter(|g| g.user_id == uid && g.deleted_at.is_none())
            .cloned()
            .collect())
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
    async fn push_step_to_day(&self, _: Uuid, _: &GoalStep, _: NaiveDate, _: DateTime<Utc>) -> Result<Task, DomainError> {
        Err(DomainError::NotFound("unused".to_string()))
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
    NaiveDate::from_ymd_opt(y, m, day).unwrap_or_else(|| panic!("invalid date"))
}

#[tokio::test]
async fn weekly_plan_aggregates_7_days_recurring_tasks_flags_notes_and_commentary() {
    let plan_repo = Arc::new(FakePlanRepo::default());
    let task_repo = Arc::new(MiniTaskRepo::default());
    let goal_repo = Arc::new(MiniGoalRepo::default());
    let service = PlanService::new(plan_repo, task_repo.clone(), goal_repo.clone());

    let uid = Uuid::new_v4();
    let monday = d(2026, 12, 21); // Mon Dec 21 .. Sun Dec 27
    let today = d(2026, 12, 27);
    let now = Utc::now();

    // Previous week: 1/2 completed = 50%
    task_repo
        .tasks
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .extend([
            Task {
                id: Uuid::new_v4(),
                user_id: uid,
                title: "Tuần trước 1".to_string(),
                scheduled_date: d(2026, 12, 15),
                due_time: None,
                priority: TaskPriority::Normal,
                manual_order: 1.0,
                is_completed: true,
                completed_at: Some(now),
                reminder_minutes: None,
                goal_step_id: None,
                recurrence_rule_id: None,
                occurrence_date: None,
                subtasks: vec![],
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
            Task {
                id: Uuid::new_v4(),
                user_id: uid,
                title: "Tuần trước 2".to_string(),
                scheduled_date: d(2026, 12, 16),
                due_time: None,
                priority: TaskPriority::Normal,
                manual_order: 2.0,
                is_completed: false,
                completed_at: None,
                reminder_minutes: None,
                goal_step_id: None,
                recurrence_rule_id: None,
                occurrence_date: None,
                subtasks: vec![],
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
            // Current week: 1 completed task on Tuesday
            Task {
                id: Uuid::new_v4(),
                user_id: uid,
                title: "Review PR tuần này".to_string(),
                scheduled_date: d(2026, 12, 22),
                due_time: None,
                priority: TaskPriority::UrgentImportant,
                manual_order: 1.0,
                is_completed: true,
                completed_at: Some(now),
                reminder_minutes: None,
                goal_step_id: None,
                recurrence_rule_id: None,
                occurrence_date: None,
                subtasks: vec![],
                created_at: now,
                updated_at: now,
                deleted_at: None,
            },
        ]);

    // Recurring task every Monday (Dec 21) -> auto-materializes on Monday card
    task_repo
        .rules
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(RecurrenceRule {
            id: Uuid::new_v4(),
            user_id: uid,
            rule_type: RecurrenceRuleType::WeeklyDays,
            weekdays: Some(vec![1]),
            day_of_month: None,
            nth_week: None,
            nth_weekday: None,
            interval_days: None,
            start_date: d(2026, 12, 1),
            end_date: None,
            template_title: "Lên kế hoạch đầu tuần".to_string(),
            template_priority: TaskPriority::Normal,
            template_due_time: None,
            template_reminder_minutes: None,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        });

    // Goal with due date on Dec 25 (overdue on Dec 27) + step due Dec 23
    let goal_id = Uuid::new_v4();
    goal_repo
        .goals
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Goal {
            id: goal_id,
            user_id: uid,
            life_area_id: Uuid::new_v4(),
            title: "Đạt chứng chỉ Rust".to_string(),
            description: "".to_string(),
            start_date: d(2026, 12, 1),
            due_date: d(2026, 12, 25),
            status: GoalStatus::Active,
            completed_at: None,
            steps: vec![GoalStep {
                id: Uuid::new_v4(),
                goal_id,
                user_id: uid,
                title: "Làm đề thi thử".to_string(),
                due_date: Some(d(2026, 12, 23)),
                is_completed: false,
                completed_at: None,
                sort_order: 1,
                pushed_task_date: None,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            }],
            created_at: now,
            updated_at: now,
            deleted_at: None,
        });

    // Day note 1,000-char limit enforcement
    assert!(service
        .upsert_weekly_day_note(uid, d(2026, 12, 22), &"a".repeat(1_000))
        .await
        .is_ok());
    let too_long = service
        .upsert_weekly_day_note(uid, d(2026, 12, 22), &"a".repeat(1_001))
        .await;
    assert!(matches!(too_long, Err(DomainError::Validation { .. })));

    assert!(service
        .upsert_weekly_note(uid, monday, "Tập trung hoàn thiện Phase 4")
        .await
        .is_ok());

    // Passing Wednesday Dec 23 normalizes cleanly to Monday Dec 21 (ISO week starts Monday)
    let view = service
        .get_weekly_plan(uid, d(2026, 12, 23), today)
        .await
        .unwrap_or_else(|e| panic!("weekly plan failed: {e}"));

    assert_eq!(view.week_start_date, monday);
    assert_eq!(view.days.len(), 7);
    assert_eq!(view.weekly_note, "Tập trung hoàn thiện Phase 4");
    assert_eq!(view.days[0].tasks.len(), 1); // Materialized Monday recurring task
    assert_eq!(view.days[1].day_note.len(), 1_000);
    // Dec 23 (index 2) has goal_step flag; Dec 25 (index 4) has overdue goal flag
    assert_eq!(
        view.days[2].deadline_flags[0].entity_type,
        DeadlineEntityType::GoalStep
    );
    assert_eq!(
        view.days[4].deadline_flags[0].entity_type,
        DeadlineEntityType::Goal
    );
    assert!(view.days[4].deadline_flags[0].is_overdue);
    assert_eq!(view.previous_week_completion_pct, 50.0);
    assert_eq!(view.current_week_completion_pct, 50.0); // 1 done / 2 total
    assert!(view.comparison_commentary.contains("ổn định"));
}

#[tokio::test]
async fn yearly_plan_computes_annual_progress_ring_combining_monthly_items_and_goals() {
    let plan_repo = Arc::new(FakePlanRepo::default());
    let task_repo = Arc::new(MiniTaskRepo::default());
    let goal_repo = Arc::new(MiniGoalRepo::default());
    let service = PlanService::new(plan_repo, task_repo, goal_repo.clone());

    let uid = Uuid::new_v4();
    let today = d(2026, 12, 27);
    let now = Utc::now();

    assert!(service
        .upsert_yearly_metadata(
            uid,
            2026,
            Some("Bền bỉ & Tối giản".to_string()),
            Some("Xây dựng nhịp sống kỷ luật và ra mắt sản phẩm cá nhân.".to_string()),
        )
        .await
        .is_ok());

    // Month item with 2 subtasks (1 done, 1 open => 50%)
    let item = service
        .add_yearly_month_item(
            uid,
            2026,
            12,
            CreateMonthItemCommand {
                title: "Tổng kết tài chính năm".to_string(),
                priority: YearlyItemPriority::High,
            },
        )
        .await
        .unwrap_or_else(|e| panic!("add month item failed: {e}"));

    let updated_item = service
        .update_yearly_month_item(
            uid,
            item.id,
            UpdateMonthItemCommand {
                subtasks: Some(vec![
                    UpsertMonthSubtaskInput {
                        id: None,
                        title: "Kiểm kê thu chi".to_string(),
                        is_completed: true,
                    },
                    UpsertMonthSubtaskInput {
                        id: None,
                        title: "Lập ngân sách 2027".to_string(),
                        is_completed: false,
                    },
                ]),
                ..Default::default()
            },
        )
        .await
        .unwrap_or_else(|e| panic!("update month item failed: {e}"));
    assert_eq!(updated_item.progress_pct, 50.0);

    // Year 2026 goal with 100% progress (2/2 steps done), due Dec 2026
    let goal_id = Uuid::new_v4();
    goal_repo
        .goals
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .push(Goal {
            id: goal_id,
            user_id: uid,
            life_area_id: Uuid::new_v4(),
            title: "Chạy bộ 500km".to_string(),
            description: "".to_string(),
            start_date: d(2026, 1, 1),
            due_date: d(2026, 12, 20),
            status: GoalStatus::Active,
            completed_at: None,
            steps: vec![
                GoalStep {
                    id: Uuid::new_v4(),
                    goal_id,
                    user_id: uid,
                    title: "250km đầu".to_string(),
                    due_date: Some(d(2026, 6, 30)),
                    is_completed: true,
                    completed_at: Some(now),
                    sort_order: 1,
                    pushed_task_date: None,
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                },
                GoalStep {
                    id: Uuid::new_v4(),
                    goal_id,
                    user_id: uid,
                    title: "250km sau".to_string(),
                    due_date: Some(d(2026, 12, 15)),
                    is_completed: true,
                    completed_at: Some(now),
                    sort_order: 2,
                    pushed_task_date: None,
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                },
            ],
            created_at: now,
            updated_at: now,
            deleted_at: None,
        });

    let yearly = service
        .get_yearly_plan(uid, 2026, today)
        .await
        .unwrap_or_else(|e| panic!("yearly plan failed: {e}"));

    assert_eq!(yearly.months.len(), 12);
    assert_eq!(yearly.keyword_of_year, "Bền bỉ & Tối giản");
    // Annual progress ring = average(month item 50%, goal 100%) = 75.0%
    assert_eq!(yearly.annual_progress_pct, 75.0);
    // Month 12 (index 11) has 1 month item + 2 deadlines (goal + Dec step)
    assert_eq!(yearly.months[11].items.len(), 1);
    assert_eq!(yearly.months[11].goal_deadlines.len(), 2);
    assert!(yearly.months[11]
        .goal_deadlines
        .iter()
        .any(|dl| dl.entity_type == DeadlineEntityType::Goal && dl.is_overdue));
    // Month 6 (index 5) has the June step deadline
    assert_eq!(yearly.months[5].goal_deadlines.len(), 1);
}
