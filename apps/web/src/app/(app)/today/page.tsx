"use client";

import React, { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  Bell,
  BellRing,
  CheckCircle2,
  ChevronLeft,
  ChevronRight,
  History,
  LayoutGrid,
  RotateCcw,
  X,
} from "lucide-react";

import {
  formatVietnameseDateLabel,
  getLocalDateIso,
  selectUpNextTask,
  shiftIsoDate,
} from "@/domain/task";
import { BlockReorderModal } from "@/presentation/shared/BlockReorderModal";
import {
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import { FireworksEffect } from "@/presentation/shared/FireworksEffect";
import { DailyNoteCard } from "@/presentation/today/DailyNoteCard";
import { TaskList } from "@/presentation/today/TaskList";
import {
  apiClient,
  type CreateTaskRequest,
  type Task,
  type TodayViewResponse,
  type UpdateTaskRequest,
} from "@/repository/api-client";
import {
  requestBrowserNotificationPermission,
  useTaskReminders,
} from "@/service/reminder-scheduler";
import { useTheme } from "@/service/theme-provider";
import { useUndoToast } from "@/service/undo-toast";

function recomputeTodaySummary(
  view: TodayViewResponse,
  nextTasks: Task[]
): TodayViewResponse {
  const completedCount = nextTasks.filter((t) => t.is_completed).length;
  const pct =
    nextTasks.length === 0
      ? 0
      : Math.round((completedCount / nextTasks.length) * 1000) / 10;
  const now = new Date();
  const nowHHMM =
    view.date === getLocalDateIso(now)
      ? `${String(now.getHours()).padStart(2, "0")}:${String(now.getMinutes()).padStart(2, "0")}`
      : undefined;
  return {
    ...view,
    tasks: nextTasks,
    completion_pct: pct,
    up_next_task: selectUpNextTask(nextTasks, nowHHMM),
  };
}

export default function TodayPage() {
  const queryClient = useQueryClient();
  const [selectedDate, setSelectedDate] = useState<string>(() =>
    getLocalDateIso()
  );
  const [notifStatus, setNotifStatus] = useState<string | null>(null);
  const [isRollingOver, setIsRollingOver] = useState(false);

  const { activeToast, isUndoing, showUndo, handleUndo, dismiss } =
    useUndoToast();

  const todayQueryKey = ["today", selectedDate] as const;
  const rulesQueryKey = ["recurrence-rules"] as const;

  const {
    data: todayView,
    isLoading,
    isFetching,
    error,
    refetch: refetchToday,
  } = useQuery({
    queryKey: todayQueryKey,
    queryFn: () => apiClient.today.getView(selectedDate),
    staleTime: 15_000,
  });

  const { data: recurrenceRules = [] } = useQuery({
    queryKey: rulesQueryKey,
    queryFn: () => apiClient.today.listRecurrenceRules(),
    staleTime: 60_000,
  });

  const tasks = todayView?.tasks ?? [];
  const { activeAlerts, dismissAlert } = useTaskReminders(tasks);

  function updateCachedTasks(updater: (prevTasks: Task[]) => Task[]) {
    queryClient.setQueryData<TodayViewResponse>(todayQueryKey, (prev) => {
      if (!prev) return prev;
      return recomputeTodaySummary(prev, updater(prev.tasks));
    });
  }

  async function invalidateToday() {
    await queryClient.invalidateQueries({ queryKey: todayQueryKey });
  }

  async function handleCreateTask(payload: CreateTaskRequest) {
    const created = await apiClient.today.createTask(payload);
    if (created.scheduled_date === selectedDate) {
      updateCachedTasks((prev) => [...prev, created]);
    }
    if (payload.recurrence) {
      void queryClient.invalidateQueries({ queryKey: rulesQueryKey });
    }
  }

  async function handleUpdateTask(task: Task, patch: UpdateTaskRequest) {
    const previousCompleted = task.is_completed;
    const previousDate = task.scheduled_date;
    const snapshot = queryClient.getQueryData<TodayViewResponse>(todayQueryKey);

    // Instant optimistic UI update (< 16ms)
    updateCachedTasks((prev) => {
      if (
        patch.scheduled_date !== undefined &&
        patch.scheduled_date !== selectedDate
      ) {
        return prev.filter((t) => t.id !== task.id);
      }
      return prev.map((t) =>
        t.id === task.id
          ? {
              ...t,
              ...(patch.title !== undefined ? { title: patch.title } : {}),
              ...(patch.due_time !== undefined
                ? { due_time: patch.due_time }
                : {}),
              ...(patch.priority !== undefined
                ? { priority: patch.priority }
                : {}),
              ...(patch.is_completed !== undefined
                ? { is_completed: patch.is_completed }
                : {}),
              ...(patch.reminder_minutes !== undefined
                ? { reminder_minutes: patch.reminder_minutes }
                : {}),
            }
          : t
      );
    });

    try {
      const updated = await apiClient.today.updateTask(task.id, patch);
      if (updated.scheduled_date === selectedDate) {
        updateCachedTasks((prev) =>
          prev.map((t) => (t.id === updated.id ? updated : t))
        );
      }
    } catch (err) {
      if (snapshot) {
        queryClient.setQueryData(todayQueryKey, snapshot);
      }
      throw err;
    }

    if (
      patch.scheduled_date !== undefined &&
      patch.scheduled_date !== previousDate
    ) {
      showUndo(
        `Đã dời "${task.title}" sang ${patch.scheduled_date}`,
        async () => {
          const restored = await apiClient.today.updateTask(task.id, {
            scheduled_date: previousDate,
          });
          if (restored.scheduled_date === selectedDate) {
            updateCachedTasks((prev) => [
              ...prev.filter((t) => t.id !== restored.id),
              restored,
            ]);
          } else {
            await invalidateToday();
          }
        }
      );
    } else if (
      patch.is_completed !== undefined &&
      patch.is_completed !== previousCompleted
    ) {
      showUndo(
        patch.is_completed
          ? `Đã hoàn thành "${task.title}"`
          : `Đã bỏ tích "${task.title}"`,
        async () => {
          updateCachedTasks((prev) =>
            prev.map((t) =>
              t.id === task.id ? { ...t, is_completed: previousCompleted } : t
            )
          );
          await apiClient.today.updateTask(task.id, {
            is_completed: previousCompleted,
          });
        }
      );
    }
  }

  async function handleDeleteTask(task: Task) {
    const snapshot = queryClient.getQueryData<TodayViewResponse>(todayQueryKey);
    updateCachedTasks((prev) => prev.filter((t) => t.id !== task.id));

    try {
      await apiClient.today.deleteTask(task.id);
    } catch (err) {
      if (snapshot) {
        queryClient.setQueryData(todayQueryKey, snapshot);
      }
      throw err;
    }

    showUndo(`Đã xóa "${task.title}"`, async () => {
      const restored = await apiClient.today.restoreTask(task.id);
      updateCachedTasks((prev) => [
        ...prev.filter((t) => t.id !== restored.id),
        restored,
      ]);
    });
  }

  async function handleDuplicateTask(task: Task) {
    const duplicated = await apiClient.today.duplicateTask(task.id);
    updateCachedTasks((prev) => [...prev, duplicated]);
  }

  async function handleReorderGroup(
    group: "urgent_important" | "normal_untimed",
    orderedIds: string[]
  ) {
    const snapshot = queryClient.getQueryData<TodayViewResponse>(todayQueryKey);
    const orderLookup = new Map<string, number>();
    orderedIds.forEach((id, idx) => orderLookup.set(id, idx + 1));

    // Optimistic reorder immediately
    updateCachedTasks((prev) =>
      prev.map((t) => {
        const nextOrder = orderLookup.get(t.id);
        return nextOrder !== undefined ? { ...t, manual_order: nextOrder } : t;
      })
    );

    try {
      await apiClient.today.reorderTasks({
        scheduled_date: selectedDate,
        group,
        ordered_task_ids: orderedIds,
      });
    } catch (err) {
      if (snapshot) {
        queryClient.setQueryData(todayQueryKey, snapshot);
      }
      throw err;
    }
  }

  async function handleRolloverBacklog() {
    setIsRollingOver(true);
    try {
      const res = await apiClient.today.rolloverBacklog(selectedDate);
      await invalidateToday();
      if (res.moved_tasks.length > 0) {
        const snapshot = res.moved_tasks;
        showUndo(
          `Đã gom ${snapshot.length} việc còn tồn sang ${selectedDate}`,
          async () => {
            await Promise.all(
              snapshot.map((m) =>
                apiClient.today.updateTask(m.task_id, {
                  scheduled_date: m.previous_date,
                })
              )
            );
            await invalidateToday();
          },
          { isBatch: true }
        );
      }
    } finally {
      setIsRollingOver(false);
    }
  }

  async function handleAddSubtask(taskId: string, title: string) {
    const createdSub = await apiClient.today.addSubtask(taskId, title);
    updateCachedTasks((prev) =>
      prev.map((t) =>
        t.id === taskId
          ? {
              ...t,
              is_completed: false,
              subtasks: [...t.subtasks, createdSub],
            }
          : t
      )
    );
  }

  async function handleToggleSubtask(
    taskId: string,
    subtaskId: string,
    isCompleted: boolean
  ) {
    const snapshot = queryClient.getQueryData<TodayViewResponse>(todayQueryKey);

    // Optimistic subtask toggle + 100% parent auto-complete / revert
    updateCachedTasks((prev) =>
      prev.map((t) => {
        if (t.id !== taskId) return t;
        const nextSubs = t.subtasks.map((s) =>
          s.id === subtaskId ? { ...s, is_completed: isCompleted } : s
        );
        const allDone =
          nextSubs.length > 0 && nextSubs.every((s) => s.is_completed);
        return {
          ...t,
          is_completed: allDone,
          subtasks: nextSubs,
        };
      })
    );

    try {
      const updatedParent = await apiClient.today.updateSubtask(
        taskId,
        subtaskId,
        { is_completed: isCompleted }
      );
      updateCachedTasks((prev) =>
        prev.map((t) => (t.id === updatedParent.id ? updatedParent : t))
      );
    } catch (err) {
      if (snapshot) {
        queryClient.setQueryData(todayQueryKey, snapshot);
      }
      throw err;
    }
  }

  async function handleDeleteSubtask(taskId: string, subtaskId: string) {
    const snapshot = queryClient.getQueryData<TodayViewResponse>(todayQueryKey);
    updateCachedTasks((prev) =>
      prev.map((t) => {
        if (t.id !== taskId) return t;
        const nextSubs = t.subtasks.filter((s) => s.id !== subtaskId);
        const autoComplete =
          nextSubs.length > 0
            ? nextSubs.every((s) => s.is_completed)
            : t.is_completed;
        return { ...t, is_completed: autoComplete, subtasks: nextSubs };
      })
    );

    try {
      await apiClient.today.deleteSubtask(taskId, subtaskId);
    } catch (err) {
      if (snapshot) {
        queryClient.setQueryData(todayQueryKey, snapshot);
      }
      throw err;
    }
  }

  async function handleUpdateRecurrenceRule(
    ruleId: string,
    templateTitle: string,
    endDate: string | null
  ) {
    await apiClient.today.updateRecurrenceRule(ruleId, {
      template_title: templateTitle,
      end_date: endDate,
    });
    await Promise.all([
      invalidateToday(),
      queryClient.invalidateQueries({ queryKey: rulesQueryKey }),
    ]);
  }

  async function handleStopRecurrenceRule(ruleId: string) {
    await apiClient.today.stopRecurrenceRule(ruleId);
    await Promise.all([
      invalidateToday(),
      queryClient.invalidateQueries({ queryKey: rulesQueryKey }),
    ]);
  }

  async function handleSaveDailyNote(content: string) {
    await apiClient.today.upsertDailyNote(selectedDate, content);
    queryClient.setQueryData<TodayViewResponse>(todayQueryKey, (prev) =>
      prev ? { ...prev, daily_note: content } : prev
    );
  }

  async function handleEnableNotifications() {
    const result = await requestBrowserNotificationPermission();
    if (result === "granted") {
      setNotifStatus("Đã bật thông báo nhắc việc trình duyệt.");
    } else if (result === "denied") {
      setNotifStatus(
        "Trình duyệt đang chặn thông báo — Daynook sẽ hiển thị nhắc việc ngay trong ứng dụng."
      );
    } else {
      setNotifStatus("Nhắc việc sẽ hiển thị trực tiếp trong ứng dụng.");
    }
  }

  const isActualToday = selectedDate === getLocalDateIso();
  const completionPct = todayView?.completion_pct ?? 0;
  const overdueCount = todayView?.overdue_backlog_count ?? 0;
  const { blockOrders } = useTheme();
  const [reorderOpen, setReorderOpen] = useState(false);

  return (
    <div className="space-y-5">
      {/* Header & Date Controls */}
      <header className="dn-card flex flex-wrap items-center justify-between gap-4 p-5">
        <div>
          <div className="flex items-center gap-2 text-[var(--accent-primary)]">
            <CheckCircle2 className="h-5 w-5" />
            <h1 className="text-xl font-bold text-[var(--text-primary)]">
              {isActualToday ? "Hôm nay" : "Công việc theo ngày"}
            </h1>
          </div>
          <p className="mt-0.5 text-sm text-[var(--text-secondary)]">
            {formatVietnameseDateLabel(selectedDate)}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <div className="inline-flex items-center gap-1">
            <button
              type="button"
              aria-label="Ngày hôm trước"
              onClick={() => setSelectedDate((d) => shiftIsoDate(d, -1))}
              className="dn-btn bg-[var(--bg-surface)] p-1.5"
            >
              <ChevronLeft className="h-4 w-4" />
            </button>
            <input
              type="date"
              aria-label="Chọn ngày xem"
              value={selectedDate}
              onChange={(e) => {
                if (e.target.value) setSelectedDate(e.target.value);
              }}
              className="dn-input px-2.5 py-1 text-xs font-medium"
            />
            <button
              type="button"
              aria-label="Ngày hôm sau"
              onClick={() => setSelectedDate((d) => shiftIsoDate(d, 1))}
              className="dn-btn bg-[var(--bg-surface)] p-1.5"
            >
              <ChevronRight className="h-4 w-4" />
            </button>
            {!isActualToday && (
              <button
                type="button"
                onClick={() => setSelectedDate(getLocalDateIso())}
                className="dn-btn bg-[var(--accent-soft)] px-2.5 py-1 text-xs font-semibold text-[var(--accent-primary)]"
              >
                Về hôm nay
              </button>
            )}
          </div>

          {overdueCount > 0 && (
            <button
              type="button"
              disabled={isRollingOver}
              onClick={() => void handleRolloverBacklog()}
              className="dn-btn inline-flex items-center gap-1.5 border-[var(--warning)] bg-amber-50 px-3 py-1.5 text-xs font-semibold text-[var(--warning)] disabled:opacity-60"
            >
              <History className="h-3.5 w-3.5" />
              Việc còn tồn ({overdueCount})
            </button>
          )}

          <button
            type="button"
            onClick={() => setReorderOpen(true)}
            className="dn-btn inline-flex items-center gap-1.5 bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-secondary)]"
          >
            <LayoutGrid className="h-3.5 w-3.5" />
            Sắp xếp khối
          </button>

          <button
            type="button"
            onClick={() => void handleEnableNotifications()}
            title="Bật thông báo nhắc trước 5/10/15/30 phút"
            className="dn-btn inline-flex items-center gap-1.5 bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-secondary)]"
          >
            <Bell className="h-3.5 w-3.5" />
            Nhắc việc
          </button>
        </div>

        {/* Daily Progress Bar */}
        <div className="w-full">
          <div className="mb-1 flex items-center justify-between text-xs text-[var(--text-secondary)]">
            <span>Tiến độ trong ngày</span>
            <span className="font-bold text-[var(--accent-primary)]">
              {completionPct}%
            </span>
          </div>
          <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-muted)]">
            <div
              className="h-full rounded-full bg-[var(--accent-primary)] transition-all duration-300"
              style={{ width: `${Math.min(100, Math.max(0, completionPct))}%` }}
            />
          </div>
        </div>
      </header>

      {notifStatus && (
        <div className="flex items-center justify-between rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2 text-xs text-[var(--text-secondary)]">
          <span>{notifStatus}</span>
          <button
            type="button"
            onClick={() => setNotifStatus(null)}
            className="p-0.5 hover:text-[var(--text-primary)]"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Pre-task Reminder Alerts */}
      {activeAlerts.length > 0 && (
        <div className="space-y-2">
          {activeAlerts.map((alert) => (
            <div
              key={alert.key}
              role="alert"
              className="dn-card flex items-center justify-between gap-3 border-[var(--warning)] bg-amber-50 px-4 py-2.5 text-sm"
            >
              <div className="flex items-center gap-2 text-[var(--warning)]">
                <BellRing className="h-4 w-4 shrink-0" />
                <span className="font-medium text-[var(--text-primary)]">
                  Sắp tới giờ ({alert.dueTime}, nhắc trước{" "}
                  {alert.reminderMinutes} phút):{" "}
                  <strong>{alert.title}</strong>
                </span>
              </div>
              <button
                type="button"
                onClick={() => dismissAlert(alert.key)}
                className="rounded p-1 text-[var(--text-secondary)] hover:bg-black/5"
              >
                <X className="h-4 w-4" />
              </button>
            </div>
          ))}
        </div>
      )}

      {/* 100% Daily Fireworks */}
      <FireworksEffect
        completionPct={completionPct}
        totalTasks={tasks.length}
        dateKey={selectedDate}
      />

      {error && (
        <ErrorStateCard
          message={
            error instanceof Error
              ? error.message
              : "Không thể tải dữ liệu hôm nay. Vui lòng kiểm tra kết nối máy chủ API."
          }
          onRetry={() => void refetchToday()}
          isRetrying={isFetching}
        />
      )}

      {isLoading ? (
        <TodaySkeleton />
      ) : (
        <div className="space-y-5">
          {blockOrders.today.map((blockId) => {
            if (blockId === "up_next") {
              if (!todayView?.up_next_task) return null;
              return (
                <section
                  key="up_next"
                  className="dn-card flex items-center justify-between gap-3 border-[var(--accent-primary)]/40 bg-[var(--accent-soft)]/60 px-4 py-3 text-xs"
                >
                  <div>
                    <span className="font-bold text-[var(--accent-primary)] uppercase">
                      Việc kế tiếp
                    </span>
                    <p className="mt-0.5 text-sm font-bold text-[var(--text-primary)]">
                      {todayView.up_next_task.title}
                    </p>
                  </div>
                  {todayView.up_next_task.due_time && (
                    <span className="rounded-lg bg-[var(--bg-surface)] px-2.5 py-1 font-mono font-bold text-[var(--accent-primary)]">
                      {todayView.up_next_task.due_time.slice(0, 5)}
                    </span>
                  )}
                </section>
              );
            }
            if (blockId === "tasks") {
              return (
                <div key="tasks">
                  <TaskList
                    date={selectedDate}
                    tasks={tasks}
                    upNextTask={todayView?.up_next_task ?? null}
                    recurrenceRules={recurrenceRules}
                    onCreateTask={handleCreateTask}
                    onUpdateTask={handleUpdateTask}
                    onDeleteTask={handleDeleteTask}
                    onDuplicateTask={handleDuplicateTask}
                    onReorderGroup={handleReorderGroup}
                    onAddSubtask={handleAddSubtask}
                    onToggleSubtask={handleToggleSubtask}
                    onDeleteSubtask={handleDeleteSubtask}
                    onUpdateRecurrenceRule={handleUpdateRecurrenceRule}
                    onStopRecurrenceRule={handleStopRecurrenceRule}
                  />
                </div>
              );
            }
            if (blockId === "daily_note") {
              return (
                <div key="daily_note">
                  <DailyNoteCard
                    date={selectedDate}
                    initialContent={todayView?.daily_note ?? ""}
                    onSave={handleSaveDailyNote}
                  />
                </div>
              );
            }
            return null;
          })}
        </div>
      )}

      <BlockReorderModal
        screen="today"
        screenTitle="Hôm nay"
        open={reorderOpen}
        onClose={() => setReorderOpen(false)}
      />

      {/* 8–10s Undo Toast */}
      {activeToast && (
        <div
          role="status"
          className="fixed right-4 bottom-20 left-4 z-30 mx-auto flex max-w-md items-center justify-between gap-3 rounded-xl border border-[var(--border-ink)] bg-[var(--text-primary)] px-4 py-3 text-sm text-[var(--bg-surface)] shadow-lg md:bottom-6"
        >
          <span className="truncate">{activeToast.message}</span>
          <div className="flex shrink-0 items-center gap-2">
            <button
              type="button"
              disabled={isUndoing}
              onClick={() => void handleUndo()}
              className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent-primary)] px-3 py-1 text-xs font-semibold text-white hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
            >
              <RotateCcw className="h-3.5 w-3.5" />
              Hoàn tác
            </button>
            <button
              type="button"
              aria-label="Đóng thông báo"
              onClick={dismiss}
              className="rounded p-1 opacity-75 hover:opacity-100"
            >
              <X className="h-4 w-4" />
            </button>
          </div>
        </div>
      )}
    </div>
  );
}
