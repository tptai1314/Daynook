#![allow(clippy::panic)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use chrono::{DateTime, NaiveDate, Utc};
use daynook_api::domain::clock::Clock;
use daynook_api::domain::error::DomainError;
use daynook_api::domain::habit::{
    Habit, HabitLog, HabitScheduleType, HabitType, NumericTargetMode,
};
use daynook_api::service::habit_service::{
    BulkHabitLogInput, CreateHabitInput, HabitService, UpdateHabitInput,
};
use daynook_api::service::ports::HabitRepository;
use uuid::Uuid;

#[derive(Default)]
struct InMemoryHabitStore {
    habits: HashMap<Uuid, Habit>,
    logs: HashMap<(Uuid, NaiveDate), HabitLog>,
}

#[derive(Clone, Default)]
struct FakeHabitRepo {
    store: Arc<Mutex<InMemoryHabitStore>>,
}

#[async_trait]
impl HabitRepository for FakeHabitRepo {
    async fn list_habits(&self, user_id: Uuid) -> Result<Vec<Habit>, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let mut items: Vec<Habit> = guard
            .habits
            .values()
            .filter(|h| h.user_id == user_id && h.deleted_at.is_none() && !h.is_archived)
            .cloned()
            .collect();
        items.sort_by(|a, b| {
            a.sort_order
                .cmp(&b.sort_order)
                .then_with(|| a.created_at.cmp(&b.created_at))
                .then_with(|| a.id.cmp(&b.id))
        });
        Ok(items)
    }

    async fn find_habit_by_id(
        &self,
        user_id: Uuid,
        habit_id: Uuid,
    ) -> Result<Option<Habit>, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        Ok(guard
            .habits
            .get(&habit_id)
            .filter(|h| h.user_id == user_id && h.deleted_at.is_none())
            .cloned())
    }

    async fn create_habit(&self, habit: &Habit) -> Result<Habit, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        guard.habits.insert(habit.id, habit.clone());
        Ok(habit.clone())
    }

    async fn update_habit(&self, habit: &Habit) -> Result<Habit, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        guard.habits.insert(habit.id, habit.clone());
        Ok(habit.clone())
    }

    async fn soft_delete_habit(
        &self,
        user_id: Uuid,
        habit_id: Uuid,
        deleted_at: DateTime<Utc>,
    ) -> Result<bool, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let Some(habit) = guard.habits.get_mut(&habit_id) else {
            return Ok(false);
        };
        if habit.user_id != user_id || habit.deleted_at.is_some() {
            return Ok(false);
        }
        habit.deleted_at = Some(deleted_at);
        habit.updated_at = deleted_at;
        Ok(true)
    }

    async fn list_logs_in_range(
        &self,
        user_id: Uuid,
        start_date: NaiveDate,
        end_date: NaiveDate,
    ) -> Result<Vec<HabitLog>, DomainError> {
        let guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let mut out: Vec<HabitLog> = guard
            .logs
            .values()
            .filter(|l| {
                l.user_id == user_id
                    && l.deleted_at.is_none()
                    && l.log_date >= start_date
                    && l.log_date <= end_date
            })
            .cloned()
            .collect();
        out.sort_by_key(|l| (l.habit_id, l.log_date));
        Ok(out)
    }

    async fn bulk_upsert_logs(
        &self,
        user_id: Uuid,
        logs: &[HabitLog],
    ) -> Result<Vec<HabitLog>, DomainError> {
        let mut guard = self
            .store
            .lock()
            .map_err(|_| DomainError::Infrastructure("lock".into()))?;
        let mut saved = Vec::with_capacity(logs.len());
        for log in logs {
            let mut item = log.clone();
            item.user_id = user_id;
            guard.logs.insert((item.habit_id, item.log_date), item.clone());
            saved.push(item);
        }
        Ok(saved)
    }
}

fn d(y: i32, m: u32, day: u32) -> NaiveDate {
    match NaiveDate::from_ymd_opt(y, m, day) {
        Some(v) => v,
        None => panic!("invalid test date"),
    }
}

struct FixedClock(DateTime<Utc>);

impl Clock for FixedClock {
    fn now_utc(&self) -> DateTime<Utc> {
        self.0
    }
}

fn build_service() -> (HabitService, FakeHabitRepo) {
    let repo = FakeHabitRepo::default();
    let clock = Arc::new(FixedClock(
        DateTime::parse_from_rfc3339("2026-12-15T09:00:00Z")
            .map(|dt| dt.with_timezone(&Utc))
            .unwrap_or_else(|_| Utc::now()),
    ));
    let service = HabitService::with_clock(Arc::new(repo.clone()), clock);
    (service, repo)
}

#[tokio::test]
async fn fair_calculation_excludes_unscheduled_days_and_handles_zero_scheduled_safely() {
    let (service, _) = build_service();
    let user_id = Uuid::now_v7();

    // December 2026: Tue Dec 1 .. Thu Dec 31
    // Mon/Wed/Fri in Dec 2026:
    // Mon: 7, 14, 21, 28 (4)
    // Wed: 2, 9, 16, 23, 30 (5)
    // Fri: 4, 11, 18, 25 (4) => total 13 scheduled days
    let Ok(mwf_habit) = service
        .create_habit(
            user_id,
            CreateHabitInput {
                name: "Chạy bộ T2-T4-T6".to_string(),
                habit_type: HabitType::Tick,
                schedule_type: HabitScheduleType::WeeklyDays,
                schedule_weekdays: Some(vec![1, 3, 5]),
                schedule_interval_days: None,
                start_date: d(2026, 12, 1),
                unit: None,
                target_mode: None,
                target_value: None,
            },
        )
        .await
    else {
        panic!("create mwf habit failed");
    };

    // Future habit starting Jan 1, 2027 => 0 scheduled days in Dec 2026
    let Ok(future_habit) = service
        .create_habit(
            user_id,
            CreateHabitInput {
                name: "Thói quen năm sau".to_string(),
                habit_type: HabitType::Tick,
                schedule_type: HabitScheduleType::Daily,
                schedule_weekdays: None,
                schedule_interval_days: None,
                start_date: d(2027, 1, 1),
                unit: None,
                target_mode: None,
                target_value: None,
            },
        )
        .await
    else {
        panic!("create future habit failed");
    };

    // Check 3 consecutive scheduled days (Wed 2, Fri 4, Mon 7) + 1 unscheduled day (Tue 8)
    let Ok(_) = service
        .bulk_upsert_logs(
            user_id,
            vec![
                BulkHabitLogInput {
                    habit_id: mwf_habit.id,
                    log_date: d(2026, 12, 2),
                    is_checked: Some(true),
                    numeric_value: None,
                },
                BulkHabitLogInput {
                    habit_id: mwf_habit.id,
                    log_date: d(2026, 12, 4),
                    is_checked: Some(true),
                    numeric_value: None,
                },
                BulkHabitLogInput {
                    habit_id: mwf_habit.id,
                    log_date: d(2026, 12, 7),
                    is_checked: Some(true),
                    numeric_value: None,
                },
                // Off-schedule day must not inflate denominator or numerator
                BulkHabitLogInput {
                    habit_id: mwf_habit.id,
                    log_date: d(2026, 12, 8),
                    is_checked: Some(true),
                    numeric_value: None,
                },
            ],
        )
        .await
    else {
        panic!("bulk upsert failed");
    };

    let Ok(view) = service.get_month_view(user_id, "2026-12").await else {
        panic!("get_month_view failed");
    };

    let mwf_item = view
        .habits
        .iter()
        .find(|i| i.habit.id == mwf_habit.id)
        .unwrap_or_else(|| panic!("missing mwf habit"));
    assert_eq!(mwf_item.scheduled_days, 13);
    assert_eq!(mwf_item.completed_days, 3);
    // 3 / 13 * 100 = 23.0769 -> 23.1
    assert_eq!(mwf_item.fair_completion_pct, Some(23.1));
    // Unscheduled Thu 3 / Sat 5 / Sun 6 do not break the streak across Wed 2, Fri 4, Mon 7
    assert_eq!(mwf_item.longest_streak, 3);

    let future_item = view
        .habits
        .iter()
        .find(|i| i.habit.id == future_habit.id)
        .unwrap_or_else(|| panic!("missing future habit"));
    assert_eq!(future_item.scheduled_days, 0);
    assert_eq!(future_item.completed_days, 0);
    assert_eq!(future_item.fair_completion_pct, None);
    assert_eq!(future_item.longest_streak, 0);

    // Undo batch restore: uncheck Dec 7 -> completed_days drops to 2, streak drops to 2
    let Ok(_) = service
        .bulk_upsert_logs(
            user_id,
            vec![BulkHabitLogInput {
                habit_id: mwf_habit.id,
                log_date: d(2026, 12, 7),
                is_checked: Some(false),
                numeric_value: None,
            }],
        )
        .await
    else {
        panic!("undo upsert failed");
    };

    let Ok(after_undo) = service.get_month_view(user_id, "2026-12").await else {
        panic!("get_month_view after undo failed");
    };
    let mwf_after = after_undo
        .habits
        .iter()
        .find(|i| i.habit.id == mwf_habit.id)
        .unwrap_or_else(|| panic!("missing mwf habit"));
    assert_eq!(mwf_after.completed_days, 2);
    assert_eq!(mwf_after.longest_streak, 2);
}

#[tokio::test]
async fn numeric_modes_distance_to_target_every_n_days_and_most_consistent_work() {
    let (service, _) = build_service();
    let user_id = Uuid::now_v7();
    let other_user_id = Uuid::now_v7();

    // 1. Numeric MIN: Drink >= 2.0 liters every 2 days starting Dec 1
    // Dec 1, 3, 5, ..., 31 => 16 scheduled days
    let Ok(water) = service
        .create_habit(
            user_id,
            CreateHabitInput {
                name: "Uống nước".to_string(),
                habit_type: HabitType::Numeric,
                schedule_type: HabitScheduleType::EveryNDays,
                schedule_weekdays: None,
                schedule_interval_days: Some(2),
                start_date: d(2026, 12, 1),
                unit: Some("lít".to_string()),
                target_mode: Some(NumericTargetMode::Min),
                target_value: Some(2.0),
            },
        )
        .await
    else {
        panic!("create water habit failed");
    };

    // 2. Numeric MAX: Caffeine <= 200 mg daily starting Dec 29 (3 scheduled days: 29, 30, 31)
    let Ok(caffeine) = service
        .create_habit(
            user_id,
            CreateHabitInput {
                name: "Giới hạn caffeine".to_string(),
                habit_type: HabitType::Numeric,
                schedule_type: HabitScheduleType::Daily,
                schedule_weekdays: None,
                schedule_interval_days: None,
                start_date: d(2026, 12, 29),
                unit: Some("mg".to_string()),
                target_mode: Some(NumericTargetMode::Max),
                target_value: Some(200.0),
            },
        )
        .await
    else {
        panic!("create caffeine habit failed");
    };

    // 3. Numeric EXACT: Weight target 65.0 kg every 10 days starting Dec 1 (1, 11, 21, 31 => 4 scheduled)
    let Ok(weight) = service
        .create_habit(
            user_id,
            CreateHabitInput {
                name: "Cân nặng".to_string(),
                habit_type: HabitType::Numeric,
                schedule_type: HabitScheduleType::EveryNDays,
                schedule_weekdays: None,
                schedule_interval_days: Some(10),
                start_date: d(2026, 12, 1),
                unit: Some("kg".to_string()),
                target_mode: Some(NumericTargetMode::Exact),
                target_value: Some(65.0),
            },
        )
        .await
    else {
        panic!("create weight habit failed");
    };

    let Ok(_) = service
        .bulk_upsert_logs(
            user_id,
            vec![
                // Water: Dec 1 = 2.5 (pass), Dec 3 = 1.5 (fail, distance 0.5)
                BulkHabitLogInput {
                    habit_id: water.id,
                    log_date: d(2026, 12, 1),
                    is_checked: None,
                    numeric_value: Some(2.5),
                },
                BulkHabitLogInput {
                    habit_id: water.id,
                    log_date: d(2026, 12, 3),
                    is_checked: None,
                    numeric_value: Some(1.5),
                },
                // Caffeine: Dec 29 = 150 (pass), Dec 30 = 200 (pass), Dec 31 = 180 (pass) => 100%
                BulkHabitLogInput {
                    habit_id: caffeine.id,
                    log_date: d(2026, 12, 29),
                    is_checked: None,
                    numeric_value: Some(150.0),
                },
                BulkHabitLogInput {
                    habit_id: caffeine.id,
                    log_date: d(2026, 12, 30),
                    is_checked: None,
                    numeric_value: Some(200.0),
                },
                BulkHabitLogInput {
                    habit_id: caffeine.id,
                    log_date: d(2026, 12, 31),
                    is_checked: None,
                    numeric_value: Some(180.0),
                },
                // Weight (Exact): Dec 1 = 68.2 (counts as logged), Dec 11 = 67.4 (counts as logged, distance = 2.4)
                BulkHabitLogInput {
                    habit_id: weight.id,
                    log_date: d(2026, 12, 1),
                    is_checked: None,
                    numeric_value: Some(68.2),
                },
                BulkHabitLogInput {
                    habit_id: weight.id,
                    log_date: d(2026, 12, 11),
                    is_checked: None,
                    numeric_value: Some(67.4),
                },
            ],
        )
        .await
    else {
        panic!("numeric logs upsert failed");
    };

    let Ok(view) = service.get_month_view(user_id, "2026-12").await else {
        panic!("get_month_view failed");
    };

    let water_item = view
        .habits
        .iter()
        .find(|i| i.habit.id == water.id)
        .unwrap_or_else(|| panic!("missing water"));
    assert_eq!(water_item.scheduled_days, 16);
    assert_eq!(water_item.completed_days, 1);
    assert_eq!(water_item.distance_to_target, Some(0.5));
    assert_eq!(water_item.latest_numeric_value, Some(1.5));

    let caffeine_item = view
        .habits
        .iter()
        .find(|i| i.habit.id == caffeine.id)
        .unwrap_or_else(|| panic!("missing caffeine"));
    assert_eq!(caffeine_item.scheduled_days, 3);
    assert_eq!(caffeine_item.completed_days, 3);
    assert_eq!(caffeine_item.fair_completion_pct, Some(100.0));
    assert_eq!(caffeine_item.longest_streak, 3);
    assert_eq!(caffeine_item.distance_to_target, Some(0.0));

    let weight_item = view
        .habits
        .iter()
        .find(|i| i.habit.id == weight.id)
        .unwrap_or_else(|| panic!("missing weight"));
    assert_eq!(weight_item.scheduled_days, 4);
    assert_eq!(weight_item.completed_days, 2);
    assert_eq!(weight_item.fair_completion_pct, Some(50.0));
    assert_eq!(weight_item.longest_streak, 2);
    assert_eq!(weight_item.distance_to_target, Some(2.4));

    // Summary checks
    assert_eq!(view.summary.longest_streak, 3);
    assert_eq!(
        view.summary.most_consistent_habit_name.as_deref(),
        Some("Giới hạn caffeine")
    );
    // Total completed = 1 + 3 + 2 = 6; Total scheduled = 16 + 3 + 4 = 23 => 6/23*100 = 26.1
    assert_eq!(view.summary.overall_completion_pct, Some(26.1));

    // Ownership guard: another user cannot upsert logs on user_id's habit
    let cross_user_attempt = service
        .bulk_upsert_logs(
            other_user_id,
            vec![BulkHabitLogInput {
                habit_id: water.id,
                log_date: d(2026, 12, 1),
                is_checked: None,
                numeric_value: Some(99.0),
            }],
        )
        .await;
    assert!(matches!(cross_user_attempt, Err(DomainError::NotFound(_))));

    // Update habit target and soft-delete check
    let Ok(updated) = service
        .update_habit(
            user_id,
            water.id,
            UpdateHabitInput {
                target_value: Some(2.5),
                ..Default::default()
            },
        )
        .await
    else {
        panic!("update habit failed");
    };
    assert_eq!(updated.target_value, Some(2.5));

    assert!(service.delete_habit(user_id, water.id).await.is_ok());
    assert!(matches!(
        service.delete_habit(user_id, water.id).await,
        Err(DomainError::NotFound(_))
    ));
}

#[tokio::test]
async fn validation_rejects_invalid_habit_definitions_and_months() {
    let (service, _) = build_service();
    let user_id = Uuid::now_v7();

    // Numeric without target_mode / target_value
    let bad_numeric = service
        .create_habit(
            user_id,
            CreateHabitInput {
                name: "Thiếu đích".to_string(),
                habit_type: HabitType::Numeric,
                schedule_type: HabitScheduleType::Daily,
                schedule_weekdays: None,
                schedule_interval_days: None,
                start_date: d(2026, 12, 1),
                unit: Some("km".to_string()),
                target_mode: None,
                target_value: None,
            },
        )
        .await;
    assert!(matches!(bad_numeric, Err(DomainError::Validation { .. })));

    // Weekly days without weekdays
    let bad_weekly = service
        .create_habit(
            user_id,
            CreateHabitInput {
                name: "Không chọn thứ".to_string(),
                habit_type: HabitType::Tick,
                schedule_type: HabitScheduleType::WeeklyDays,
                schedule_weekdays: Some(vec![]),
                schedule_interval_days: None,
                start_date: d(2026, 12, 1),
                unit: None,
                target_mode: None,
                target_value: None,
            },
        )
        .await;
    assert!(matches!(bad_weekly, Err(DomainError::Validation { .. })));

    // Invalid month format
    let bad_month = service.get_month_view(user_id, "2026-13").await;
    assert!(matches!(bad_month, Err(DomainError::Validation { .. })));
}
