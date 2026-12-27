#![allow(clippy::panic)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use daynook_api::domain::error::DomainError;
use daynook_api::domain::goal::{Goal, GoalStatus, GoalStep, LifeArea};
use daynook_api::domain::task::{Task, TaskPriority};
use daynook_api::service::goal_service::{
    CreateGoalCommand, CreateGoalStepCommand, CreateLifeAreaCommand, GoalService,
    UpdateGoalStepCommand,
};
use daynook_api::service::ports::GoalRepository;
use uuid::Uuid;

#[derive(Default)]
struct FakeGoalStore {
    areas: HashMap<Uuid, LifeArea>,
    goals: HashMap<Uuid, Goal>,
    synced_tasks: HashMap<Uuid, Task>, // keyed by task_id
    daily_effort: HashMap<Uuid, HashMap<NaiveDate, i32>>,
}

#[derive(Default)]
struct FakeGoalRepo {
    store: Mutex<FakeGoalStore>,
}

impl FakeGoalRepo {
    fn lock_store(&self) -> std::sync::MutexGuard<'_, FakeGoalStore> {
        self.store.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn seed_effort(&self, goal_id: Uuid, date: NaiveDate, count: i32) {
        self.lock_store()
            .daily_effort
            .entry(goal_id)
            .or_default()
            .insert(date, count);
    }

    fn active_tasks_for_step(&self, step_id: Uuid) -> Vec<Task> {
        self.lock_store()
            .synced_tasks
            .values()
            .filter(|t| t.deleted_at.is_none() && t.goal_step_id == Some(step_id))
            .cloned()
            .collect()
    }
}

#[async_trait]
impl GoalRepository for FakeGoalRepo {
    async fn list_life_areas(&self, user_id: Uuid) -> Result<Vec<LifeArea>, DomainError> {
        Ok(self
            .lock_store()
            .areas
            .values()
            .filter(|a| a.user_id == user_id && a.deleted_at.is_none())
            .cloned()
            .collect())
    }

    async fn find_life_area_by_id(
        &self,
        user_id: Uuid,
        life_area_id: Uuid,
    ) -> Result<Option<LifeArea>, DomainError> {
        Ok(self
            .lock_store()
            .areas
            .get(&life_area_id)
            .filter(|a| a.user_id == user_id && a.deleted_at.is_none())
            .cloned())
    }

    async fn create_life_area(&self, area: &LifeArea) -> Result<LifeArea, DomainError> {
        self.lock_store().areas.insert(area.id, area.clone());
        Ok(area.clone())
    }

    async fn list_goals_with_steps(&self, user_id: Uuid) -> Result<Vec<Goal>, DomainError> {
        let store = self.lock_store();
        Ok(store
            .goals
            .values()
            .filter(|g| g.user_id == user_id && g.deleted_at.is_none())
            .map(|g| {
                let mut cloned = g.clone();
                cloned.steps.retain(|s| s.deleted_at.is_none());
                for step in &mut cloned.steps {
                    step.pushed_task_date = store
                        .synced_tasks
                        .values()
                        .find(|t| t.deleted_at.is_none() && t.goal_step_id == Some(step.id))
                        .map(|t| t.scheduled_date);
                }
                cloned
            })
            .collect())
    }

    async fn find_goal_by_id(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
    ) -> Result<Option<Goal>, DomainError> {
        let store = self.lock_store();
        Ok(store
            .goals
            .get(&goal_id)
            .filter(|g| g.user_id == user_id && g.deleted_at.is_none())
            .map(|g| {
                let mut cloned = g.clone();
                cloned.steps.retain(|s| s.deleted_at.is_none());
                cloned
            }))
    }

    async fn create_goal(&self, goal: &Goal) -> Result<Goal, DomainError> {
        self.lock_store().goals.insert(goal.id, goal.clone());
        Ok(goal.clone())
    }

    async fn update_goal(&self, goal: &Goal) -> Result<Goal, DomainError> {
        self.lock_store().goals.insert(goal.id, goal.clone());
        Ok(goal.clone())
    }

    async fn soft_delete_goal_cascade(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut store = self.lock_store();
        let mut step_ids = Vec::new();
        if let Some(goal) = store.goals.get_mut(&goal_id) {
            if goal.user_id == user_id && goal.deleted_at.is_none() {
                goal.deleted_at = Some(deleted_at);
                for s in &mut goal.steps {
                    s.deleted_at = Some(deleted_at);
                    step_ids.push(s.id);
                }
            } else {
                return Ok(false);
            }
        } else {
            return Ok(false);
        }

        for task in store.synced_tasks.values_mut() {
            if task.user_id == user_id
                && task
                    .goal_step_id
                    .is_some_and(|sid| step_ids.contains(&sid))
            {
                task.deleted_at = Some(deleted_at);
            }
        }
        Ok(true)
    }

    async fn create_goal_step(&self, step: &GoalStep) -> Result<GoalStep, DomainError> {
        let mut store = self.lock_store();
        if let Some(goal) = store.goals.get_mut(&step.goal_id) {
            goal.steps.push(step.clone());
        }
        Ok(step.clone())
    }

    async fn update_goal_step_with_task_sync(
        &self,
        step: &GoalStep,
        sync_completion: Option<bool>,
    ) -> Result<GoalStep, DomainError> {
        let mut store = self.lock_store();
        if let Some(goal) = store.goals.get_mut(&step.goal_id) {
            if let Some(slot) = goal.steps.iter_mut().find(|s| s.id == step.id) {
                *slot = step.clone();
            }
        }
        if let Some(is_done) = sync_completion {
            for task in store.synced_tasks.values_mut() {
                if task.user_id == step.user_id
                    && task.deleted_at.is_none()
                    && task.goal_step_id == Some(step.id)
                {
                    task.is_completed = is_done;
                    task.completed_at = step.completed_at;
                }
            }
        }
        Ok(step.clone())
    }

    async fn soft_delete_goal_step_cascade(
        &self,
        user_id: Uuid,
        goal_id: Uuid,
        step_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut store = self.lock_store();
        let mut found = false;
        if let Some(goal) = store.goals.get_mut(&goal_id) {
            if goal.user_id == user_id && goal.deleted_at.is_none() {
                if let Some(s) = goal
                    .steps
                    .iter_mut()
                    .find(|s| s.id == step_id && s.deleted_at.is_none())
                {
                    s.deleted_at = Some(deleted_at);
                    found = true;
                }
            }
        }
        if found {
            for task in store.synced_tasks.values_mut() {
                if task.user_id == user_id && task.goal_step_id == Some(step_id) {
                    task.deleted_at = Some(deleted_at);
                }
            }
        }
        Ok(found)
    }

    async fn push_step_to_day(
        &self,
        user_id: Uuid,
        step: &GoalStep,
        scheduled_date: NaiveDate,
        now: DateTime<Utc>,
    ) -> Result<Task, DomainError> {
        let mut store = self.lock_store();
        if let Some(existing) = store
            .synced_tasks
            .values_mut()
            .find(|t| t.user_id == user_id && t.deleted_at.is_none() && t.goal_step_id == Some(step.id))
        {
            existing.scheduled_date = scheduled_date;
            existing.title = step.title.clone();
            existing.is_completed = step.is_completed;
            existing.updated_at = now;
            return Ok(existing.clone());
        }

        let task = Task {
            id: Uuid::new_v4(),
            user_id,
            title: step.title.clone(),
            scheduled_date,
            due_time: None,
            priority: TaskPriority::Normal,
            manual_order: 1.0,
            is_completed: step.is_completed,
            completed_at: step.completed_at,
            reminder_minutes: None,
            goal_step_id: Some(step.id),
            recurrence_rule_id: None,
            occurrence_date: None,
            subtasks: Vec::new(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };
        store.synced_tasks.insert(task.id, task.clone());
        Ok(task)
    }

    async fn get_daily_effort_28d(
        &self,
        _user_id: Uuid,
        _start_date: NaiveDate,
        _end_date: NaiveDate,
    ) -> Result<HashMap<Uuid, HashMap<NaiveDate, i32>>, DomainError> {
        Ok(self.lock_store().daily_effort.clone())
    }
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    NaiveDate::from_ymd_opt(y, m, day).unwrap_or_else(|| panic!("invalid test date"))
}

#[tokio::test]
async fn life_areas_balance_orange_behind_alert_red_overdue_and_28d_effort() {
    let repo = Arc::new(FakeGoalRepo::default());
    let service = GoalService::new(repo.clone());
    let uid = Uuid::new_v4();
    let today = d(2026, 12, 27);

    // Create custom life area + reject duplicate name (case-insensitive)
    let area = service
        .create_life_area(
            uid,
            CreateLifeAreaCommand {
                name: "Sáng tạo nội dung".to_string(),
                color_token: "indigo".to_string(),
                icon: "pen-tool".to_string(),
            },
        )
        .await
        .unwrap_or_else(|e| panic!("create area failed: {e}"));

    let dup = service
        .create_life_area(
            uid,
            CreateLifeAreaCommand {
                name: "  sáng tạo nội dung ".to_string(),
                color_token: "indigo".to_string(),
                icon: "pen-tool".to_string(),
            },
        )
        .await;
    assert!(matches!(dup, Err(DomainError::Conflict(_))));

    // Goal 1: 10-day span from Dec 20 -> Dec 30; on Dec 27 elapsed = 70%.
    // With 1/4 steps done = 25% < 70% => orange behind-schedule alert true, not overdue.
    let g1 = service
        .create_goal(
            uid,
            CreateGoalCommand {
                life_area_id: area.id,
                title: "Viết series Rust Clean Architecture".to_string(),
                description: "4 bài viết chuyên sâu".to_string(),
                start_date: d(2026, 12, 20),
                due_date: d(2026, 12, 30),
            },
            today,
        )
        .await
        .unwrap_or_else(|e| panic!("create g1 failed: {e}"));

    let step1 = service
        .add_step(
            uid,
            g1.id,
            CreateGoalStepCommand {
                title: "Bài 1: Domain thuần".to_string(),
                due_date: Some(d(2026, 12, 22)),
            },
        )
        .await
        .unwrap_or_else(|e| panic!("add step1 failed: {e}"));
    for i in 2..=4 {
        let _ = service
            .add_step(
                uid,
                g1.id,
                CreateGoalStepCommand {
                    title: format!("Bài {i}"),
                    due_date: Some(d(2026, 12, 29)),
                },
            )
            .await
            .unwrap_or_else(|e| panic!("add step failed: {e}"));
    }

    let _ = service
        .update_step(
            uid,
            g1.id,
            step1.id,
            UpdateGoalStepCommand {
                is_completed: Some(true),
                ..Default::default()
            },
        )
        .await
        .unwrap_or_else(|e| panic!("complete step1 failed: {e}"));

    // Goal 2: due Dec 20 (past due on Dec 27) => is_overdue = true (red alert)
    let g2 = service
        .create_goal(
            uid,
            CreateGoalCommand {
                life_area_id: area.id,
                title: "Hoàn thành khóa SQLx".to_string(),
                description: "".to_string(),
                start_date: d(2026, 12, 1),
                due_date: d(2026, 12, 20),
            },
            today,
        )
        .await
        .unwrap_or_else(|e| panic!("create g2 failed: {e}"));

    repo.seed_effort(g1.id, d(2026, 12, 26), 2);
    repo.seed_effort(g1.id, d(2026, 12, 27), 1);

    let goals = service
        .list_goals(uid, today)
        .await
        .unwrap_or_else(|e| panic!("list_goals failed: {e}"));
    assert_eq!(goals.len(), 2);

    let detail1 = goals
        .iter()
        .find(|g| g.id == g1.id)
        .unwrap_or_else(|| panic!("g1 missing"));
    assert_eq!(detail1.progress_pct, 25.0);
    assert_eq!(detail1.elapsed_time_pct, 70.0);
    assert!(detail1.is_behind_schedule);
    assert!(!detail1.is_overdue);
    assert_eq!(detail1.daily_effort_28d.len(), 28);
    assert_eq!(detail1.daily_effort_28d.last().map(|p| p.count), Some(1));

    let detail2 = goals
        .iter()
        .find(|g| g.id == g2.id)
        .unwrap_or_else(|| panic!("g2 missing"));
    assert!(detail2.is_overdue);
    assert!(detail2.is_behind_schedule);
    assert_eq!(detail2.status, GoalStatus::Active);

    // Life Area Balance averages g1 (25%) and g2 (0%) => 12.5%
    let overview = service
        .list_life_areas_overview(uid)
        .await
        .unwrap_or_else(|e| panic!("overview failed: {e}"));
    assert_eq!(overview.balance.len(), 1);
    assert_eq!(overview.balance[0].goal_count, 2);
    assert_eq!(overview.balance[0].avg_progress_pct, 12.5);
}

#[tokio::test]
async fn step_30_cap_push_to_day_two_way_sync_and_cascade_cleanup_work() {
    let repo = Arc::new(FakeGoalRepo::default());
    let service = GoalService::new(repo.clone());
    let uid = Uuid::new_v4();
    let today = d(2026, 12, 27);

    let area = service
        .create_life_area(
            uid,
            CreateLifeAreaCommand {
                name: "Sự nghiệp".to_string(),
                color_token: "blue".to_string(),
                icon: "briefcase".to_string(),
            },
        )
        .await
        .unwrap_or_else(|e| panic!("area failed: {e}"));

    let goal = service
        .create_goal(
            uid,
            CreateGoalCommand {
                life_area_id: area.id,
                title: "Ra mắt Daynook v1".to_string(),
                description: "".to_string(),
                start_date: d(2026, 12, 1),
                due_date: d(2027, 1, 31),
            },
            today,
        )
        .await
        .unwrap_or_else(|e| panic!("goal failed: {e}"));

    // Add 30 steps -> succeed; 31st step -> rejected with Validation error
    let mut first_step_id = Uuid::nil();
    for i in 1..=30 {
        let step = service
            .add_step(
                uid,
                goal.id,
                CreateGoalStepCommand {
                    title: format!("Bước {i}"),
                    due_date: None,
                },
            )
            .await
            .unwrap_or_else(|e| panic!("step {i} failed: {e}"));
        if i == 1 {
            first_step_id = step.id;
        }
    }

    let step_31 = service
        .add_step(
            uid,
            goal.id,
            CreateGoalStepCommand {
                title: "Bước 31 vượt giới hạn".to_string(),
                due_date: None,
            },
        )
        .await;
    assert!(matches!(step_31, Err(DomainError::Validation { .. })));

    // 1-tap push step 1 to Today
    let pushed = service
        .push_step_to_day(uid, goal.id, first_step_id, today)
        .await
        .unwrap_or_else(|e| panic!("push_step_to_day failed: {e}"));
    assert_eq!(pushed.goal_step_id, Some(first_step_id));
    assert!(!pushed.is_completed);

    // Toggling step completion propagates to linked Today task
    let _ = service
        .update_step(
            uid,
            goal.id,
            first_step_id,
            UpdateGoalStepCommand {
                is_completed: Some(true),
                ..Default::default()
            },
        )
        .await
        .unwrap_or_else(|e| panic!("toggle step failed: {e}"));
    let synced_tasks = repo.active_tasks_for_step(first_step_id);
    assert_eq!(synced_tasks.len(), 1);
    assert!(synced_tasks[0].is_completed);

    // Deleting step soft-deletes linked Today task so no orphan remains
    assert!(service
        .delete_step(uid, goal.id, first_step_id)
        .await
        .is_ok());
    assert!(repo.active_tasks_for_step(first_step_id).is_empty());
}
