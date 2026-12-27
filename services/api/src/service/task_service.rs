use std::sync::Arc;

use chrono::{NaiveDate, NaiveTime};
use uuid::Uuid;

use crate::domain::clock::{Clock, SystemClock};
use crate::domain::error::DomainError;
use crate::domain::pagination::{Page, PaginationParams};
use crate::domain::task::{
    calculate_completion_pct, compute_parent_completion_from_subtasks, recurrence_matches_date,
    select_up_next_task, smart_sort_today_tasks, task_belongs_to_reorder_group,
    validate_daily_note_content, validate_recurrence_rule, validate_reminder_minutes,
    validate_subtask_count, validate_title, DailyNote, MovedBacklogTask, RecurrenceRule,
    RecurrenceRuleType, Subtask, Task, TaskPriority, TodayReorderGroup, TodayView,
};
use crate::service::ports::TaskRepository;

#[derive(Debug, Clone)]
pub struct RecurrenceRuleCommand {
    pub rule_type: RecurrenceRuleType,
    pub weekdays: Option<Vec<i16>>,
    pub day_of_month: Option<i16>,
    pub nth_week: Option<i16>,
    pub nth_weekday: Option<i16>,
    pub interval_days: Option<i32>,
    pub start_date: NaiveDate,
    pub end_date: Option<NaiveDate>,
}

#[derive(Debug, Clone)]
pub struct CreateTaskCommand {
    pub id: Option<Uuid>,
    pub title: String,
    pub scheduled_date: NaiveDate,
    pub due_time: Option<NaiveTime>,
    pub priority: TaskPriority,
    pub reminder_minutes: Option<i16>,
    pub recurrence: Option<RecurrenceRuleCommand>,
    pub subtasks: Vec<String>,
}

/// Optional double-option distinguishes "field omitted" (`None`) from "explicitly cleared to null" (`Some(None)`).
#[derive(Debug, Clone, Default)]
pub struct UpdateTaskCommand {
    pub title: Option<String>,
    pub scheduled_date: Option<NaiveDate>,
    pub due_time: Option<Option<NaiveTime>>,
    pub priority: Option<TaskPriority>,
    pub is_completed: Option<bool>,
    pub reminder_minutes: Option<Option<i16>>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateSubtaskCommand {
    pub title: Option<String>,
    pub is_completed: Option<bool>,
}

#[derive(Debug, Clone, Default)]
pub struct UpdateRecurrenceRuleCommand {
    pub rule_type: Option<RecurrenceRuleType>,
    pub weekdays: Option<Option<Vec<i16>>>,
    pub day_of_month: Option<Option<i16>>,
    pub nth_week: Option<Option<i16>>,
    pub nth_weekday: Option<Option<i16>>,
    pub interval_days: Option<Option<i32>>,
    pub end_date: Option<Option<NaiveDate>>,
    pub template_title: Option<String>,
    pub template_priority: Option<TaskPriority>,
    pub template_due_time: Option<Option<NaiveTime>>,
    pub template_reminder_minutes: Option<Option<i16>>,
}

pub struct TaskService {
    task_repo: Arc<dyn TaskRepository>,
    clock: Arc<dyn Clock>,
}

impl TaskService {
    pub fn new(task_repo: Arc<dyn TaskRepository>) -> Self {
        Self::with_clock(task_repo, Arc::new(SystemClock))
    }

    pub fn with_clock(task_repo: Arc<dyn TaskRepository>, clock: Arc<dyn Clock>) -> Self {
        Self { task_repo, clock }
    }

    /// Assembles the Today view with parallelized DB reads: fetches recurrence rules,
    /// tasks+subtasks, backlog count, and daily note concurrently in a single round-trip,
    /// materializing any missing recurring tasks on demand.
    pub async fn get_today_view(
        &self,
        user_id: Uuid,
        date: NaiveDate,
        now_time: Option<NaiveTime>,
    ) -> Result<TodayView, DomainError> {
        let (rules, mut tasks, overdue_backlog_count, daily_note_opt) = tokio::try_join!(
            self.task_repo.list_recurrence_rules(user_id),
            self.task_repo.list_tasks_for_date(user_id, date),
            self.task_repo.count_overdue_backlog(user_id, date),
            self.task_repo.get_daily_note(user_id, date),
        )?;

        let now = self.clock.now_utc();
        for rule in rules {
            if !recurrence_matches_date(&rule, date) {
                continue;
            }
            let already_loaded = tasks
                .iter()
                .any(|t| t.recurrence_rule_id == Some(rule.id) && t.occurrence_date == Some(date));
            if already_loaded {
                continue;
            }
            if self
                .task_repo
                .has_recurrence_occurrence(user_id, rule.id, date)
                .await?
            {
                continue;
            }

            let generated = Task {
                id: Uuid::new_v4(),
                user_id,
                title: rule.template_title.clone(),
                scheduled_date: date,
                due_time: rule.template_due_time,
                priority: rule.template_priority,
                manual_order: 0.0,
                is_completed: false,
                completed_at: None,
                reminder_minutes: rule.template_reminder_minutes,
                goal_step_id: None,
                recurrence_rule_id: Some(rule.id),
                occurrence_date: Some(date),
                subtasks: Vec::new(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };

            match self.task_repo.create_task(&generated).await {
                Ok(created) => tasks.push(created),
                Err(DomainError::Conflict(_)) => {}
                Err(err) => return Err(err),
            }
        }

        smart_sort_today_tasks(&mut tasks);

        let up_next_task = select_up_next_task(&tasks, now_time);
        let completion_pct = calculate_completion_pct(&tasks);
        let daily_note = daily_note_opt.map(|n| n.content).unwrap_or_default();

        Ok(TodayView {
            date,
            up_next_task,
            tasks,
            daily_note,
            overdue_backlog_count,
            completion_pct,
        })
    }

    pub async fn create_task(
        &self,
        user_id: Uuid,
        cmd: CreateTaskCommand,
    ) -> Result<Task, DomainError> {
        let title = validate_title(&cmd.title, "title")?;
        let reminder_minutes = validate_reminder_minutes(cmd.reminder_minutes)?;
        validate_subtask_count(0, cmd.subtasks.len())?;

        let mut validated_subtask_titles = Vec::with_capacity(cmd.subtasks.len());
        for raw_sub in &cmd.subtasks {
            validated_subtask_titles.push(validate_title(raw_sub, "subtasks")?);
        }

        // Idempotent retry protection: if client supplies an explicit `id` that was already
        // created by this user, return the persisted task instead of creating a duplicate or failing.
        if let Some(requested_id) = cmd.id {
            if let Some(existing) = self
                .task_repo
                .find_task_by_id(user_id, requested_id, false)
                .await?
            {
                return Ok(existing);
            }
        }

        let now = self.clock.now_utc();
        let recurrence_rule_id = if let Some(rec_cmd) = cmd.recurrence {
            let rule = RecurrenceRule {
                id: Uuid::new_v4(),
                user_id,
                rule_type: rec_cmd.rule_type,
                weekdays: rec_cmd.weekdays,
                day_of_month: rec_cmd.day_of_month,
                nth_week: rec_cmd.nth_week,
                nth_weekday: rec_cmd.nth_weekday,
                interval_days: rec_cmd.interval_days,
                start_date: rec_cmd.start_date,
                end_date: rec_cmd.end_date,
                template_title: title.clone(),
                template_priority: cmd.priority,
                template_due_time: cmd.due_time,
                template_reminder_minutes: reminder_minutes,
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };
            validate_recurrence_rule(&rule)?;
            let created_rule = self.task_repo.create_recurrence_rule(&rule).await?;
            Some(created_rule.id)
        } else {
            None
        };

        let existing_today = self
            .task_repo
            .list_tasks_for_date(user_id, cmd.scheduled_date)
            .await?;
        let next_manual_order = existing_today
            .iter()
            .map(|t| t.manual_order)
            .fold(0.0_f64, f64::max)
            + 1.0;

        let task_id = cmd.id.unwrap_or_else(Uuid::new_v4);
        let subtasks: Vec<Subtask> = validated_subtask_titles
            .into_iter()
            .enumerate()
            .map(|(idx, sub_title)| Subtask {
                id: Uuid::new_v4(),
                task_id,
                user_id,
                title: sub_title,
                is_completed: false,
                sort_order: i32::try_from(idx + 1).unwrap_or(i32::MAX),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .collect();

        let task = Task {
            id: task_id,
            user_id,
            title,
            scheduled_date: cmd.scheduled_date,
            due_time: cmd.due_time,
            priority: cmd.priority,
            manual_order: next_manual_order,
            is_completed: false,
            completed_at: None,
            reminder_minutes,
            goal_step_id: None,
            recurrence_rule_id,
            occurrence_date: recurrence_rule_id.map(|_| cmd.scheduled_date),
            subtasks,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        self.task_repo.create_task(&task).await
    }

    pub async fn update_task(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        cmd: UpdateTaskCommand,
    ) -> Result<Task, DomainError> {
        let mut task = self
            .task_repo
            .find_task_by_id(user_id, task_id, false)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy công việc".to_string()))?;

        if let Some(raw_title) = cmd.title {
            task.title = validate_title(&raw_title, "title")?;
        }
        if let Some(scheduled_date) = cmd.scheduled_date {
            task.scheduled_date = scheduled_date;
        }
        if let Some(due_time) = cmd.due_time {
            task.due_time = due_time;
        }
        if let Some(priority) = cmd.priority {
            task.priority = priority;
        }
        if let Some(reminder) = cmd.reminder_minutes {
            task.reminder_minutes = validate_reminder_minutes(reminder)?;
        }

        let now = self.clock.now_utc();
        let mut completion_changed = None;
        if let Some(is_completed) = cmd.is_completed {
            if task.is_completed != is_completed {
                task.is_completed = is_completed;
                task.completed_at = if is_completed { Some(now) } else { None };
                completion_changed = Some(is_completed);
            }
        }
        task.updated_at = now;

        let updated = self.task_repo.update_task(&task).await?;

        if let (Some(is_done), Some(goal_step_id)) = (completion_changed, updated.goal_step_id) {
            self.task_repo
                .sync_goal_step_completion(
                    user_id,
                    goal_step_id,
                    is_done,
                    updated.completed_at,
                    now,
                )
                .await?;
        }

        Ok(updated)
    }

    pub async fn delete_task(&self, user_id: Uuid, task_id: Uuid) -> Result<(), DomainError> {
        let deleted = self
            .task_repo
            .soft_delete_task(user_id, task_id, self.clock.now_utc())
            .await?;
        if !deleted {
            return Err(DomainError::NotFound("Không tìm thấy công việc".to_string()));
        }
        Ok(())
    }

    pub async fn restore_task(&self, user_id: Uuid, task_id: Uuid) -> Result<Task, DomainError> {
        self.task_repo
            .restore_task(user_id, task_id, self.clock.now_utc())
            .await?
            .ok_or_else(|| {
                DomainError::NotFound("Không tìm thấy công việc để khôi phục".to_string())
            })
    }

    pub async fn duplicate_task(&self, user_id: Uuid, task_id: Uuid) -> Result<Task, DomainError> {
        let source = self
            .task_repo
            .find_task_by_id(user_id, task_id, false)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy công việc".to_string()))?;

        let now = self.clock.now_utc();
        let new_task_id = Uuid::new_v4();

        let existing_today = self
            .task_repo
            .list_tasks_for_date(user_id, source.scheduled_date)
            .await?;
        let next_manual_order = existing_today
            .iter()
            .map(|t| t.manual_order)
            .fold(0.0_f64, f64::max)
            + 1.0;

        let cloned_subtasks: Vec<Subtask> = source
            .subtasks
            .iter()
            .filter(|s| s.deleted_at.is_none())
            .enumerate()
            .map(|(idx, s)| Subtask {
                id: Uuid::new_v4(),
                task_id: new_task_id,
                user_id,
                title: s.title.clone(),
                is_completed: false,
                sort_order: i32::try_from(idx + 1).unwrap_or(i32::MAX),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            })
            .collect();

        let duplicated = Task {
            id: new_task_id,
            user_id,
            title: source.title,
            scheduled_date: source.scheduled_date,
            due_time: source.due_time,
            priority: source.priority,
            manual_order: next_manual_order,
            is_completed: false,
            completed_at: None,
            reminder_minutes: source.reminder_minutes,
            goal_step_id: None,
            recurrence_rule_id: None,
            occurrence_date: None,
            subtasks: cloned_subtasks,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        self.task_repo.create_task(&duplicated).await
    }

    /// Reorders tasks strictly within `urgent_important` or `normal_untimed` Today groups.
    pub async fn reorder_tasks(
        &self,
        user_id: Uuid,
        scheduled_date: NaiveDate,
        group: TodayReorderGroup,
        ordered_task_ids: &[Uuid],
    ) -> Result<(), DomainError> {
        if ordered_task_ids.is_empty() {
            return Ok(());
        }

        let day_tasks = self
            .task_repo
            .list_tasks_for_date(user_id, scheduled_date)
            .await?;

        let mut orders = Vec::with_capacity(ordered_task_ids.len());
        for (idx, task_id) in ordered_task_ids.iter().enumerate() {
            let task = day_tasks
                .iter()
                .find(|t| t.id == *task_id)
                .ok_or_else(|| {
                    DomainError::single_field(
                        "ordered_task_ids",
                        "Danh sách sắp xếp chứa công việc không thuộc ngày đang xem",
                    )
                })?;

            if !task_belongs_to_reorder_group(task, group) {
                return Err(DomainError::single_field(
                    "group",
                    "Chỉ cho phép kéo thả sắp xếp trong nhóm Gấp/Quan trọng hoặc Việc thường không gắn giờ",
                ));
            }

            orders.push((*task_id, (idx + 1) as f64));
        }

        self.task_repo
            .update_task_orders(user_id, &orders, self.clock.now_utc())
            .await
    }

    pub async fn rollover_backlog(
        &self,
        user_id: Uuid,
        target_date: NaiveDate,
    ) -> Result<Vec<MovedBacklogTask>, DomainError> {
        self.task_repo
            .rollover_backlog(user_id, target_date, self.clock.now_utc())
            .await
    }

    pub async fn add_subtask(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        raw_title: &str,
    ) -> Result<Subtask, DomainError> {
        let title = validate_title(raw_title, "title")?;
        let mut parent = self
            .task_repo
            .find_task_by_id(user_id, task_id, false)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy công việc".to_string()))?;

        let active_subtasks: Vec<&Subtask> = parent
            .subtasks
            .iter()
            .filter(|s| s.deleted_at.is_none())
            .collect();
        validate_subtask_count(active_subtasks.len(), 1)?;

        let next_sort_order = active_subtasks
            .iter()
            .map(|s| s.sort_order)
            .max()
            .unwrap_or(0)
            + 1;

        let now = self.clock.now_utc();
        let subtask = Subtask {
            id: Uuid::new_v4(),
            task_id,
            user_id,
            title,
            is_completed: false,
            sort_order: next_sort_order,
            created_at: now,
            updated_at: now,
            deleted_at: None,
        };

        let created = self.task_repo.create_subtask(&subtask).await?;

        // Adding an incomplete subtask to a completed parent reverts parent to incomplete.
        if parent.is_completed {
            parent.is_completed = false;
            parent.completed_at = None;
            parent.updated_at = now;
            self.task_repo.update_task(&parent).await?;
            if let Some(goal_step_id) = parent.goal_step_id {
                self.task_repo
                    .sync_goal_step_completion(user_id, goal_step_id, false, None, now)
                    .await?;
            }
        }

        Ok(created)
    }

    pub async fn update_subtask(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        subtask_id: Uuid,
        cmd: UpdateSubtaskCommand,
    ) -> Result<Task, DomainError> {
        let mut parent = self
            .task_repo
            .find_task_by_id(user_id, task_id, false)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy công việc".to_string()))?;

        let now = self.clock.now_utc();
        let target_sub = parent
            .subtasks
            .iter_mut()
            .find(|s| s.id == subtask_id && s.deleted_at.is_none())
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy việc con".to_string()))?;

        if let Some(raw_title) = cmd.title {
            target_sub.title = validate_title(&raw_title, "title")?;
        }
        if let Some(is_completed) = cmd.is_completed {
            target_sub.is_completed = is_completed;
        }
        target_sub.updated_at = now;
        let updated_sub = target_sub.clone();

        self.task_repo.update_subtask(&updated_sub).await?;

        // Recompute parent completion from subtasks (100% auto-complete / uncheck revert).
        if let Some(should_be_completed) = compute_parent_completion_from_subtasks(&parent.subtasks) {
            if parent.is_completed != should_be_completed {
                parent.is_completed = should_be_completed;
                parent.completed_at = if should_be_completed { Some(now) } else { None };
                parent.updated_at = now;
                self.task_repo.update_task(&parent).await?;

                if let Some(goal_step_id) = parent.goal_step_id {
                    self.task_repo
                        .sync_goal_step_completion(
                            user_id,
                            goal_step_id,
                            should_be_completed,
                            parent.completed_at,
                            now,
                        )
                        .await?;
                }
            }
        }

        self.task_repo
            .find_task_by_id(user_id, task_id, false)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy công việc".to_string()))
    }

    pub async fn delete_subtask(
        &self,
        user_id: Uuid,
        task_id: Uuid,
        subtask_id: Uuid,
    ) -> Result<(), DomainError> {
        let now = self.clock.now_utc();
        let deleted = self
            .task_repo
            .soft_delete_subtask(user_id, task_id, subtask_id, now)
            .await?;
        if !deleted {
            return Err(DomainError::NotFound("Không tìm thấy việc con".to_string()));
        }

        // If all remaining active subtasks are completed, auto-complete parent.
        if let Some(mut parent) = self.task_repo.find_task_by_id(user_id, task_id, false).await? {
            if let Some(should_be_completed) =
                compute_parent_completion_from_subtasks(&parent.subtasks)
            {
                if parent.is_completed != should_be_completed {
                    parent.is_completed = should_be_completed;
                    parent.completed_at = if should_be_completed { Some(now) } else { None };
                    parent.updated_at = now;
                    self.task_repo.update_task(&parent).await?;

                    if let Some(goal_step_id) = parent.goal_step_id {
                        self.task_repo
                            .sync_goal_step_completion(
                                user_id,
                                goal_step_id,
                                should_be_completed,
                                parent.completed_at,
                                now,
                            )
                            .await?;
                    }
                }
            }
        }

        Ok(())
    }

    pub async fn list_recurrence_rules(
        &self,
        user_id: Uuid,
    ) -> Result<Vec<RecurrenceRule>, DomainError> {
        self.task_repo.list_recurrence_rules(user_id).await
    }

    pub async fn list_recurrence_rules_paginated(
        &self,
        user_id: Uuid,
        raw_limit: Option<u32>,
        raw_offset: Option<u32>,
    ) -> Result<Page<RecurrenceRule>, DomainError> {
        let pagination = PaginationParams::from_optional(raw_limit, raw_offset)?;
        self.task_repo
            .list_recurrence_rules_paginated(user_id, pagination)
            .await
    }

    pub async fn update_recurrence_rule(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
        cmd: UpdateRecurrenceRuleCommand,
    ) -> Result<RecurrenceRule, DomainError> {
        let mut rule = self
            .task_repo
            .find_recurrence_rule_by_id(user_id, rule_id)
            .await?
            .ok_or_else(|| DomainError::NotFound("Không tìm thấy quy tắc lặp lại".to_string()))?;

        if let Some(rule_type) = cmd.rule_type {
            rule.rule_type = rule_type;
        }
        if let Some(weekdays) = cmd.weekdays {
            rule.weekdays = weekdays;
        }
        if let Some(day_of_month) = cmd.day_of_month {
            rule.day_of_month = day_of_month;
        }
        if let Some(nth_week) = cmd.nth_week {
            rule.nth_week = nth_week;
        }
        if let Some(nth_weekday) = cmd.nth_weekday {
            rule.nth_weekday = nth_weekday;
        }
        if let Some(interval_days) = cmd.interval_days {
            rule.interval_days = interval_days;
        }
        if let Some(end_date) = cmd.end_date {
            rule.end_date = end_date;
        }
        if let Some(title) = cmd.template_title {
            rule.template_title = validate_title(&title, "template_title")?;
        }
        if let Some(priority) = cmd.template_priority {
            rule.template_priority = priority;
        }
        if let Some(due_time) = cmd.template_due_time {
            rule.template_due_time = due_time;
        }
        if let Some(reminder) = cmd.template_reminder_minutes {
            rule.template_reminder_minutes = validate_reminder_minutes(reminder)?;
        }

        validate_recurrence_rule(&rule)?;
        rule.updated_at = self.clock.now_utc();

        self.task_repo.update_recurrence_rule(&rule).await
    }

    pub async fn stop_recurrence_rule(
        &self,
        user_id: Uuid,
        rule_id: Uuid,
    ) -> Result<(), DomainError> {
        let stopped = self
            .task_repo
            .soft_delete_recurrence_rule(user_id, rule_id, self.clock.now_utc())
            .await?;
        if !stopped {
            return Err(DomainError::NotFound(
                "Không tìm thấy quy tắc lặp lại".to_string(),
            ));
        }
        Ok(())
    }

    pub async fn upsert_daily_note(
        &self,
        user_id: Uuid,
        note_date: NaiveDate,
        content: &str,
    ) -> Result<DailyNote, DomainError> {
        validate_daily_note_content(content)?;
        let note = DailyNote {
            id: Uuid::new_v4(),
            user_id,
            note_date,
            content: content.to_string(),
            updated_at: self.clock.now_utc(),
        };
        self.task_repo.upsert_daily_note(&note).await
    }

    /// Generates missing task occurrences for all active recurrence rules matching `date`.
    pub async fn materialize_recurrences_for_date(
        &self,
        user_id: Uuid,
        date: NaiveDate,
    ) -> Result<(), DomainError> {
        let rules = self.task_repo.list_recurrence_rules(user_id).await?;
        let now = self.clock.now_utc();

        for rule in rules {
            if !recurrence_matches_date(&rule, date) {
                continue;
            }
            if self
                .task_repo
                .has_recurrence_occurrence(user_id, rule.id, date)
                .await?
            {
                continue;
            }

            let generated = Task {
                id: Uuid::new_v4(),
                user_id,
                title: rule.template_title.clone(),
                scheduled_date: date,
                due_time: rule.template_due_time,
                priority: rule.template_priority,
                manual_order: 0.0,
                is_completed: false,
                completed_at: None,
                reminder_minutes: rule.template_reminder_minutes,
                goal_step_id: None,
                recurrence_rule_id: Some(rule.id),
                occurrence_date: Some(date),
                subtasks: Vec::new(),
                created_at: now,
                updated_at: now,
                deleted_at: None,
            };

            // Ignore benign conflict if another concurrent request materialized the exact occurrence.
            if let Err(err) = self.task_repo.create_task(&generated).await {
                if !matches!(err, DomainError::Conflict(_)) {
                    return Err(err);
                }
            }
        }

        Ok(())
    }
}
