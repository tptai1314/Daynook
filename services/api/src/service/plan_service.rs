use std::collections::HashMap;
use std::sync::Arc;

use chrono::{Duration, NaiveDate};
use uuid::Uuid;

use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::planning::{
    build_week_comparison_commentary, calculate_annual_progress_pct,
    calculate_month_item_progress_pct, calculate_tasks_completion_pct,
    collect_deadline_flags_for_date, collect_yearly_deadlines_for_month, normalize_to_monday,
    validate_month, validate_month_item_title, validate_weekly_day_note, validate_weekly_note,
    validate_year, validate_yearly_metadata, WeeklyDayCard, WeeklyDayNote, WeeklyPlan,
    WeeklyPlanView, YearlyItemPriority, YearlyMonthBucket, YearlyMonthItem, YearlyMonthItemView,
    YearlyMonthSubtask, YearlyPlan, YearlyPlanView,
};
use crate::domain::task::{recurrence_matches_date, smart_sort_today_tasks, Task};
use crate::service::ports::{GoalRepository, PlanRepository, TaskRepository};

#[derive(Debug, Clone)]
pub struct CreateMonthItemCommand {
    pub title: String,
    pub priority: YearlyItemPriority,
}

#[derive(Debug, Clone)]
pub struct UpsertMonthSubtaskInput {
    pub id: Option<Uuid>,
    pub title: String,
    pub is_completed: bool,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateMonthItemCommand {
    pub title: Option<String>,
    pub priority: Option<YearlyItemPriority>,
    pub is_completed: Option<bool>,
    pub subtasks: Option<Vec<UpsertMonthSubtaskInput>>,
}

pub struct PlanService {
    plan_repo: Arc<dyn PlanRepository>,
    task_repo: Arc<dyn TaskRepository>,
    goal_repo: Arc<dyn GoalRepository>,
    clock: Arc<dyn Clock>,
}

impl PlanService {
    pub fn new(
        plan_repo: Arc<dyn PlanRepository>,
        task_repo: Arc<dyn TaskRepository>,
        goal_repo: Arc<dyn GoalRepository>,
    ) -> Self {
        Self::with_clock(plan_repo, task_repo, goal_repo, Arc::new(SystemClock))
    }

    pub fn with_clock(
        plan_repo: Arc<dyn PlanRepository>,
        task_repo: Arc<dyn TaskRepository>,
        goal_repo: Arc<dyn GoalRepository>,
        clock: Arc<dyn Clock>,
    ) -> Self {
        Self {
            plan_repo,
            task_repo,
            goal_repo,
            clock,
        }
    }

    /// Assembles the 7-day Weekly Plan (Monday..Sunday) with materialized recurring tasks,
    /// goal & goal-step deadline flags, weekly & daily notes, daily completion %, and
    /// week-over-week commentary.
    pub async fn get_weekly_plan(
        &self,
        user_id: Uuid,
        requested_week_start: NaiveDate,
        today: NaiveDate,
    ) -> Result<WeeklyPlanView, DomainError> {
        let week_start = normalize_to_monday(requested_week_start);
        let week_end = week_start + Duration::days(6);
        let prev_week_start = week_start - Duration::days(7);

        let (weekly_plan_opt, day_notes, all_range_tasks, rules, goals) = tokio::try_join!(
            self.plan_repo.get_weekly_plan(user_id, week_start),
            self.plan_repo
                .list_weekly_day_notes_in_range(user_id, week_start, week_end),
            self.task_repo
                .list_tasks_in_date_range(user_id, prev_week_start, week_end),
            self.task_repo.list_recurrence_rules(user_id),
            self.goal_repo.list_goals_with_steps(user_id),
        )?;

        let mut prev_week_tasks = Vec::new();
        let mut curr_week_tasks_by_day: HashMap<NaiveDate, Vec<Task>> = HashMap::new();

        for task in all_range_tasks {
            if task.scheduled_date < week_start {
                prev_week_tasks.push(task);
            } else {
                curr_week_tasks_by_day
                    .entry(task.scheduled_date)
                    .or_default()
                    .push(task);
            }
        }

        // Materialize missing recurring tasks for the 7 days of the requested week.
        let now = self.clock.now_utc();
        for offset in 0..7 {
            let day = week_start + Duration::days(offset);
            let existing_day = curr_week_tasks_by_day.entry(day).or_default();

            for rule in &rules {
                if !recurrence_matches_date(rule, day) {
                    continue;
                }
                let already_present = existing_day
                    .iter()
                    .any(|t| t.recurrence_rule_id == Some(rule.id) && t.occurrence_date == Some(day));
                if already_present {
                    continue;
                }
                if self
                    .task_repo
                    .has_recurrence_occurrence(user_id, rule.id, day)
                    .await?
                {
                    continue;
                }

                let generated = Task {
                    id: Uuid::new_v4(),
                    user_id,
                    title: rule.template_title.clone(),
                    scheduled_date: day,
                    due_time: rule.template_due_time,
                    priority: rule.template_priority,
                    manual_order: 0.0,
                    is_completed: false,
                    completed_at: None,
                    reminder_minutes: rule.template_reminder_minutes,
                    goal_step_id: None,
                    recurrence_rule_id: Some(rule.id),
                    occurrence_date: Some(day),
                    subtasks: Vec::new(),
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                };

                match self.task_repo.create_task(&generated).await {
                    Ok(created) => existing_day.push(created),
                    Err(DomainError::Conflict(_)) => {}
                    Err(err) => return Err(err),
                }
            }
        }

        let day_note_map: HashMap<NaiveDate, String> = day_notes
            .into_iter()
            .map(|n| (n.note_date, n.content))
            .collect();

        let mut days = Vec::with_capacity(7);
        let mut all_curr_week_tasks = Vec::new();

        for offset in 0..7 {
            let date = week_start + Duration::days(offset);
            let mut day_tasks = curr_week_tasks_by_day.remove(&date).unwrap_or_default();
            smart_sort_today_tasks(&mut day_tasks);

            let completion_pct = calculate_tasks_completion_pct(&day_tasks);
            all_curr_week_tasks.extend(day_tasks.iter().cloned());

            let deadline_flags = collect_deadline_flags_for_date(&goals, date, today);
            let day_note = day_note_map.get(&date).cloned().unwrap_or_default();

            days.push(WeeklyDayCard {
                date,
                tasks: day_tasks,
                deadline_flags,
                day_note,
                completion_pct,
            });
        }

        let current_week_completion_pct = calculate_tasks_completion_pct(&all_curr_week_tasks);
        let previous_week_completion_pct = calculate_tasks_completion_pct(&prev_week_tasks);
        let comparison_commentary = build_week_comparison_commentary(
            current_week_completion_pct,
            previous_week_completion_pct,
            all_curr_week_tasks.len(),
        );

        Ok(WeeklyPlanView {
            week_start_date: week_start,
            weekly_note: weekly_plan_opt.map(|p| p.weekly_note).unwrap_or_default(),
            days,
            previous_week_completion_pct,
            current_week_completion_pct,
            comparison_commentary,
        })
    }

    pub async fn upsert_weekly_note(
        &self,
        user_id: Uuid,
        week_start_date: NaiveDate,
        weekly_note: &str,
    ) -> Result<WeeklyPlan, DomainError> {
        validate_weekly_note(weekly_note)?;
        let normalized_monday = normalize_to_monday(week_start_date);
        let plan = WeeklyPlan {
            id: Uuid::new_v4(),
            user_id,
            week_start_date: normalized_monday,
            weekly_note: weekly_note.to_string(),
            updated_at: self.clock.now_utc(),
        };
        self.plan_repo.upsert_weekly_plan(&plan).await
    }

    pub async fn upsert_weekly_day_note(
        &self,
        user_id: Uuid,
        note_date: NaiveDate,
        content: &str,
    ) -> Result<WeeklyDayNote, DomainError> {
        validate_weekly_day_note(content)?;
        let note = WeeklyDayNote {
            id: Uuid::new_v4(),
            user_id,
            note_date,
            content: content.to_string(),
            updated_at: self.clock.now_utc(),
        };
        self.plan_repo.upsert_weekly_day_note(&note).await
    }

    pub async fn get_yearly_plan(
        &self,
        user_id: Uuid,
        year: i16,
        today: NaiveDate,
    ) -> Result<YearlyPlanView, DomainError> {
        let valid_year = validate_year(year)?;
        let (plan_opt, goals) = tokio::try_join!(
            self.plan_repo.get_yearly_plan(user_id, valid_year),
            self.goal_repo.list_goals_with_steps(user_id),
        )?;

        let (keyword_of_year, vision, month_items) = if let Some(plan) = plan_opt {
            let items = self
                .plan_repo
                .list_yearly_month_items(user_id, plan.id)
                .await?;
            (plan.keyword_of_year, plan.vision, items)
        } else {
            (String::new(), String::new(), Vec::new())
        };

        let annual_progress_pct = calculate_annual_progress_pct(valid_year, &month_items, &goals);

        let mut items_by_month: HashMap<i16, Vec<YearlyMonthItemView>> = HashMap::new();
        for mut item in month_items {
            if item.deleted_at.is_some() {
                continue;
            }
            item.subtasks.retain(|s| s.deleted_at.is_none());
            item.subtasks.sort_by(|a, b| {
                a.sort_order
                    .cmp(&b.sort_order)
                    .then_with(|| a.created_at.cmp(&b.created_at))
                    .then_with(|| a.id.cmp(&b.id))
            });
            let progress_pct = calculate_month_item_progress_pct(&item);
            items_by_month
                .entry(item.month)
                .or_default()
                .push(YearlyMonthItemView {
                    id: item.id,
                    title: item.title,
                    priority: item.priority,
                    is_completed: item.is_completed,
                    progress_pct,
                    subtasks: item.subtasks,
                });
        }

        let mut months = Vec::with_capacity(12);
        for month in 1..=12 {
            let items = items_by_month.remove(&month).unwrap_or_default();
            let goal_deadlines =
                collect_yearly_deadlines_for_month(&goals, valid_year, month, today);
            months.push(YearlyMonthBucket {
                month,
                items,
                goal_deadlines,
            });
        }

        Ok(YearlyPlanView {
            year: valid_year,
            keyword_of_year,
            vision,
            annual_progress_pct,
            months,
        })
    }

    pub async fn upsert_yearly_metadata(
        &self,
        user_id: Uuid,
        year: i16,
        keyword_of_year: Option<String>,
        vision: Option<String>,
    ) -> Result<YearlyPlan, DomainError> {
        let valid_year = validate_year(year)?;
        let existing = self.plan_repo.get_yearly_plan(user_id, valid_year).await?;
        let next_keyword = keyword_of_year
            .unwrap_or_else(|| existing.as_ref().map(|p| p.keyword_of_year.clone()).unwrap_or_default());
        let next_vision = vision
            .unwrap_or_else(|| existing.as_ref().map(|p| p.vision.clone()).unwrap_or_default());

        validate_yearly_metadata(&next_keyword, &next_vision)?;

        let plan = YearlyPlan {
            id: existing.as_ref().map(|p| p.id).unwrap_or_else(Uuid::new_v4),
            user_id,
            year: valid_year,
            keyword_of_year: next_keyword,
            vision: next_vision,
            updated_at: self.clock.now_utc(),
        };

        self.plan_repo.upsert_yearly_plan(&plan).await
    }

    pub async fn add_yearly_month_item(
        &self,
        user_id: Uuid,
        year: i16,
        month: i16,
        cmd: CreateMonthItemCommand,
    ) -> Result<YearlyMonthItemView, DomainError> {
        let valid_year = validate_year(year)?;
        let valid_month = validate_month(month)?;
        let title = validate_month_item_title(&cmd.title, "title")?;
        let now = self.clock.now_utc();

        let yearly_plan = match self.plan_repo.get_yearly_plan(user_id, valid_year).await? {
            Some(existing) => existing,
            None => {
                let blank = YearlyPlan {
                    id: Uuid::new_v4(),
                    user_id,
                    year: valid_year,
                    keyword_of_year: String::new(),
                    vision: String::new(),
                    updated_at: now,
                };
                self.plan_repo.upsert_yearly_plan(&blank).await?
            }
        };

        let existing_items = self
            .plan_repo
            .list_yearly_month_items(user_id, yearly_plan.id)
            .await?;
        let next_order = existing_items
            .iter()
            .filter(|i| i.month == valid_month && i.deleted_at.is_none())
            .map(|i| i.sort_order)
            .max()
            .unwrap_or(0)
            + 1;

        let item = YearlyMonthItem {
            id: Uuid::new_v4(),
            yearly_plan_id: yearly_plan.id,
            user_id,
            month: valid_month,
            title,
            priority: cmd.priority,
            is_completed: false,
            sort_order: next_order,
            subtasks: Vec::new(),
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let created = self.plan_repo.create_yearly_month_item(&item).await?;
        let progress_pct = calculate_month_item_progress_pct(&created);
        Ok(YearlyMonthItemView {
            id: created.id,
            title: created.title,
            priority: created.priority,
            is_completed: created.is_completed,
            progress_pct,
            subtasks: created.subtasks,
        })
    }

    pub async fn update_yearly_month_item(
        &self,
        user_id: Uuid,
        item_id: Uuid,
        cmd: UpdateMonthItemCommand,
    ) -> Result<YearlyMonthItemView, DomainError> {
        let mut item = self
            .plan_repo
            .find_yearly_month_item_by_id(user_id, item_id)
            .await?
            .ok_or_else(|| {
                DomainError::NotFound("Không tìm thấy đầu mục Kế hoạch năm".to_string())
            })?;

        let now = self.clock.now_utc();
        if let Some(raw_title) = cmd.title {
            item.title = validate_month_item_title(&raw_title, "title")?;
        }
        if let Some(priority) = cmd.priority {
            item.priority = priority;
        }
        if let Some(is_done) = cmd.is_completed {
            item.is_completed = is_done;
        }

        let replaced_subtasks = if let Some(inputs) = cmd.subtasks {
            let mut built = Vec::with_capacity(inputs.len());
            for (idx, sub) in inputs.into_iter().enumerate() {
                let valid_title = validate_month_item_title(&sub.title, "subtasks")?;
                built.push(YearlyMonthSubtask {
                    id: sub.id.unwrap_or_else(Uuid::new_v4),
                    month_item_id: item.id,
                    user_id,
                    title: valid_title,
                    is_completed: sub.is_completed,
                    sort_order: i32::try_from(idx + 1).unwrap_or(i32::MAX),
                    created_at: now,
                    updated_at: now,
                    deleted_at: None,
                });
            }
            if !built.is_empty() {
                item.is_completed = built.iter().all(|s| s.is_completed);
            }
            item.subtasks = built.clone();
            Some(built)
        } else {
            None
        };

        item.updated_at = now;
        let updated = self
            .plan_repo
            .update_yearly_month_item(&item, replaced_subtasks.as_deref())
            .await?;
        let progress_pct = calculate_month_item_progress_pct(&updated);
        Ok(YearlyMonthItemView {
            id: updated.id,
            title: updated.title,
            priority: updated.priority,
            is_completed: updated.is_completed,
            progress_pct,
            subtasks: updated.subtasks,
        })
    }

    pub async fn delete_yearly_month_item(
        &self,
        user_id: Uuid,
        item_id: Uuid,
    ) -> Result<(), DomainError> {
        let deleted = self
            .plan_repo
            .soft_delete_yearly_month_item(user_id, item_id, self.clock.now_utc())
            .await?;
        if !deleted {
            return Err(DomainError::NotFound(
                "Không tìm thấy đầu mục Kế hoạch năm".to_string(),
            ));
        }
        Ok(())
    }
}
