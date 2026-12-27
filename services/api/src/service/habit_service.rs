use std::collections::HashMap;
use std::sync::Arc;

use chrono::{Duration, NaiveDate};
use uuid::Uuid;

use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::habit::{
    calculate_fair_completion_pct, calculate_longest_streak, calculate_numeric_progress,
    is_habit_day_completed, is_habit_scheduled_on, parse_year_month, select_most_consistent_habit,
    validate_habit_name, validate_numeric_config, validate_schedule, Habit, HabitLog, HabitLogCell,
    HabitMonthItem, HabitMonthSummary, HabitMonthView, HabitScheduleType, HabitType,
    NumericTargetMode, MAX_BULK_LOG_ENTRIES,
};
use crate::service::ports::HabitRepository;

#[derive(Debug, Clone)]
pub struct CreateHabitInput {
    pub name: String,
    pub habit_type: HabitType,
    pub schedule_type: HabitScheduleType,
    pub schedule_weekdays: Option<Vec<i16>>,
    pub schedule_interval_days: Option<i32>,
    pub start_date: NaiveDate,
    pub unit: Option<String>,
    pub target_mode: Option<NumericTargetMode>,
    pub target_value: Option<f64>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateHabitInput {
    pub name: Option<String>,
    pub schedule_type: Option<HabitScheduleType>,
    pub schedule_weekdays: Option<Vec<i16>>,
    pub schedule_interval_days: Option<i32>,
    pub start_date: Option<NaiveDate>,
    pub unit: Option<Option<String>>,
    pub target_mode: Option<NumericTargetMode>,
    pub target_value: Option<f64>,
    pub sort_order: Option<i32>,
    pub is_archived: Option<bool>,
}

#[derive(Debug, Clone)]
pub struct BulkHabitLogInput {
    pub habit_id: Uuid,
    pub log_date: NaiveDate,
    pub is_checked: Option<bool>,
    pub numeric_value: Option<f64>,
}

pub struct HabitService {
    habit_repo: Arc<dyn HabitRepository>,
    clock: Arc<dyn Clock>,
}

impl HabitService {
    pub fn new(habit_repo: Arc<dyn HabitRepository>) -> Self {
        Self::with_clock(habit_repo, Arc::new(SystemClock))
    }

    pub fn with_clock(habit_repo: Arc<dyn HabitRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { habit_repo, clock }
    }

    /// Assembles the full monthly habit tracker matrix with Fair Calculation,
    /// longest streaks, numeric distance-to-target, and aggregate monthly KPIs.
    pub async fn get_month_view(
        &self,
        user_id: Uuid,
        month_str: &str,
    ) -> Result<HabitMonthView, DomainError> {
        let (year, month, first_day, last_day) = parse_year_month(month_str)?;

        let (habits, logs) = tokio::try_join!(
            self.habit_repo.list_habits(user_id),
            self.habit_repo
                .list_logs_in_range(user_id, first_day, last_day),
        )?;

        let mut logs_by_key: HashMap<(Uuid, NaiveDate), HabitLog> =
            HashMap::with_capacity(logs.len());
        for log in logs {
            logs_by_key.insert((log.habit_id, log.log_date), log);
        }

        let mut total_scheduled = 0_i32;
        let mut total_completed = 0_i32;
        let mut best_streak = 0_i32;
        let mut items = Vec::with_capacity(habits.len());

        for habit in habits {
            let mut cells = Vec::new();
            let mut scheduled_days = 0_i32;
            let mut completed_days = 0_i32;

            let mut cursor = first_day;
            while cursor <= last_day {
                let is_scheduled = is_habit_scheduled_on(&habit, cursor);
                let log_opt = logs_by_key.get(&(habit.id, cursor));
                let is_completed = is_scheduled && is_habit_day_completed(&habit, log_opt);

                if is_scheduled {
                    scheduled_days += 1;
                    if is_completed {
                        completed_days += 1;
                    }
                }

                cells.push(HabitLogCell {
                    log_date: cursor,
                    is_scheduled,
                    is_checked: log_opt.and_then(|l| l.is_checked),
                    numeric_value: log_opt.and_then(|l| l.numeric_value),
                    is_completed,
                });

                cursor += Duration::days(1);
            }

            let fair_completion_pct =
                calculate_fair_completion_pct(scheduled_days, completed_days);
            let longest_streak = calculate_longest_streak(&cells);
            let (latest_numeric_value, distance_to_target) =
                calculate_numeric_progress(&habit, &cells);

            total_scheduled += scheduled_days;
            total_completed += completed_days;
            if longest_streak > best_streak {
                best_streak = longest_streak;
            }

            items.push(HabitMonthItem {
                habit,
                logs: cells,
                fair_completion_pct,
                scheduled_days,
                completed_days,
                longest_streak,
                distance_to_target,
                latest_numeric_value,
            });
        }

        let overall_completion_pct =
            calculate_fair_completion_pct(total_scheduled, total_completed);
        let most_consistent_habit_name = select_most_consistent_habit(&items);

        Ok(HabitMonthView {
            month: format!("{year:04}-{month:02}"),
            habits: items,
            summary: HabitMonthSummary {
                overall_completion_pct,
                longest_streak: best_streak,
                most_consistent_habit_name,
            },
        })
    }

    pub async fn create_habit(
        &self,
        user_id: Uuid,
        input: CreateHabitInput,
    ) -> Result<Habit, DomainError> {
        let name = validate_habit_name(&input.name)?;
        let (schedule_weekdays, schedule_interval_days) = validate_schedule(
            input.schedule_type,
            input.schedule_weekdays,
            input.schedule_interval_days,
        )?;
        let (unit, target_mode, target_value) = validate_numeric_config(
            input.habit_type,
            input.unit,
            input.target_mode,
            input.target_value,
        )?;

        let existing = self.habit_repo.list_habits(user_id).await?;
        let next_sort = existing
            .iter()
            .map(|h| h.sort_order)
            .max()
            .map_or(0, |m| m + 1);

        let now = self.clock.now_utc();
        let habit = Habit {
            id: Uuid::now_v7(),
            user_id,
            name,
            habit_type: input.habit_type,
            schedule_type: input.schedule_type,
            schedule_weekdays,
            schedule_interval_days,
            start_date: input.start_date,
            unit,
            target_mode,
            target_value,
            sort_order: next_sort,
            is_archived: false,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        self.habit_repo.create_habit(&habit).await
    }

    pub async fn update_habit(
        &self,
        user_id: Uuid,
        habit_id: Uuid,
        input: UpdateHabitInput,
    ) -> Result<Habit, DomainError> {
        let mut habit = self
            .habit_repo
            .find_habit_by_id(user_id, habit_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy thói quen.".to_string()))?;

        if let Some(raw_name) = input.name {
            habit.name = validate_habit_name(&raw_name)?;
        }

        let next_schedule_type = input.schedule_type.unwrap_or(habit.schedule_type);
        let next_weekdays = if input.schedule_weekdays.is_some() {
            input.schedule_weekdays
        } else {
            habit.schedule_weekdays.clone()
        };
        let next_interval = if input.schedule_interval_days.is_some() {
            input.schedule_interval_days
        } else {
            habit.schedule_interval_days
        };
        let (validated_weekdays, validated_interval) =
            validate_schedule(next_schedule_type, next_weekdays, next_interval)?;
        habit.schedule_type = next_schedule_type;
        habit.schedule_weekdays = validated_weekdays;
        habit.schedule_interval_days = validated_interval;

        if let Some(start_date) = input.start_date {
            habit.start_date = start_date;
        }

        let next_unit = match input.unit {
            Some(explicit) => explicit,
            None => habit.unit.clone(),
        };
        let next_target_mode = input.target_mode.or(habit.target_mode);
        let next_target_value = input.target_value.or(habit.target_value);
        let (validated_unit, validated_mode, validated_value) = validate_numeric_config(
            habit.habit_type,
            next_unit,
            next_target_mode,
            next_target_value,
        )?;
        habit.unit = validated_unit;
        habit.target_mode = validated_mode;
        habit.target_value = validated_value;

        if let Some(order) = input.sort_order {
            habit.sort_order = order;
        }
        if let Some(archived) = input.is_archived {
            habit.is_archived = archived;
        }

        habit.updated_at = self.clock.now_utc();
        self.habit_repo.update_habit(&habit).await
    }

    pub async fn delete_habit(&self, user_id: Uuid, habit_id: Uuid) -> Result<(), DomainError> {
        let deleted = self
            .habit_repo
            .soft_delete_habit(user_id, habit_id, self.clock.now_utc())
            .await?;
        if !deleted {
            return Err(DomainError::NotFound(
                "Không tìm thấy thói quen để xóa.".to_string(),
            ));
        }
        Ok(())
    }

    /// Atomically upserts one or many habit log cells (single check, Bulk Check, numeric logging,
    /// or Undo batch restore). Strictly enforces habit ownership for every referenced `habit_id`.
    pub async fn bulk_upsert_logs(
        &self,
        user_id: Uuid,
        entries: Vec<BulkHabitLogInput>,
    ) -> Result<Vec<HabitLog>, DomainError> {
        if entries.is_empty() || entries.len() > MAX_BULK_LOG_ENTRIES {
            return Err(DomainError::single_field(
                "entries",
                format!(
                    "Danh sách cập nhật nhật ký thói quen phải có từ 1 đến {MAX_BULK_LOG_ENTRIES} mục."
                ),
            ));
        }

        let owned_habits = self.habit_repo.list_habits(user_id).await?;
        let habit_map: HashMap<Uuid, Habit> =
            owned_habits.into_iter().map(|h| (h.id, h)).collect();

        let now = self.clock.now_utc();
        let mut logs = Vec::with_capacity(entries.len());

        for entry in entries {
            let Some(habit) = habit_map.get(&entry.habit_id) else {
                return Err(DomainError::NotFound(
                    "Không tìm thấy thói quen thuộc tài khoản của bạn.".to_string(),
                ));
            };

            let (is_checked, numeric_value) = match habit.habit_type {
                HabitType::Tick => (entry.is_checked, None),
                HabitType::Numeric => {
                    if let Some(val) = entry.numeric_value {
                        if !val.is_finite() {
                            return Err(DomainError::single_field(
                                "numeric_value",
                                "Giá trị định lượng phải là một số hữu hạn hợp lệ.",
                            ));
                        }
                    }
                    (None, entry.numeric_value)
                }
            };

            logs.push(HabitLog {
                id: Uuid::now_v7(),
                habit_id: habit.id,
                user_id,
                log_date: entry.log_date,
                is_checked,
                numeric_value,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            });
        }

        self.habit_repo.bulk_upsert_logs(user_id, &logs).await
    }
}
