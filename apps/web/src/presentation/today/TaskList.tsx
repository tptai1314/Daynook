"use client";

import React, { useState } from "react";
import {
  closestCenter,
  DndContext,
  KeyboardSensor,
  PointerSensor,
  TouchSensor,
  useSensor,
  useSensors,
  type DragEndEvent,
} from "@dnd-kit/core";
import {
  arrayMove,
  SortableContext,
  sortableKeyboardCoordinates,
  useSortable,
  verticalListSortingStrategy,
} from "@dnd-kit/sortable";
import { CSS } from "@dnd-kit/utilities";
import {
  Bell,
  CalendarClock,
  Check,
  ChevronDown,
  ChevronRight,
  Clock,
  Copy,
  Files,
  Flame,
  GripVertical,
  ListChecks,
  Plus,
  Repeat,
  Trash2,
  X,
} from "lucide-react";

import {
  createTaskSchema,
  formatRecurrenceSummaryVi,
  groupAndSortTodayTasks,
  MAX_SUBTASKS_PER_TASK,
  REMINDER_OPTIONS,
  shiftIsoDate,
  taskTitleSchema,
} from "@/domain/task";
import { ConfirmDialog } from "@/presentation/shared/ConfirmDialog";
import { EmptyStateCard } from "@/presentation/shared/FeedbackStates";
import { TaskCheckbox } from "@/presentation/shared/TaskCheckbox";
import type {
  CreateTaskRequest,
  RecurrenceRule,
  RecurrenceRuleInput,
  Task,
  UpdateTaskRequest,
} from "@/repository/api-client";

export interface TaskListProps {
  date: string;
  tasks: Task[];
  upNextTask: Task | null;
  recurrenceRules: RecurrenceRule[];
  isMutating?: boolean;
  onCreateTask: (payload: CreateTaskRequest) => Promise<void>;
  onUpdateTask: (task: Task, patch: UpdateTaskRequest) => Promise<void>;
  onDeleteTask: (task: Task) => Promise<void>;
  onDuplicateTask: (task: Task) => Promise<void>;
  onReorderGroup: (
    group: "urgent_important" | "normal_untimed",
    orderedIds: string[]
  ) => Promise<void>;
  onAddSubtask: (taskId: string, title: string) => Promise<void>;
  onToggleSubtask: (
    taskId: string,
    subtaskId: string,
    isCompleted: boolean
  ) => Promise<void>;
  onDeleteSubtask: (taskId: string, subtaskId: string) => Promise<void>;
  onUpdateRecurrenceRule: (
    ruleId: string,
    title: string,
    endDate: string | null
  ) => Promise<void>;
  onStopRecurrenceRule: (ruleId: string) => Promise<void>;
}

const WEEKDAY_BUTTONS = [
  { value: 1, label: "T2" },
  { value: 2, label: "T3" },
  { value: 3, label: "T4" },
  { value: 4, label: "T5" },
  { value: 5, label: "T6" },
  { value: 6, label: "T7" },
  { value: 7, label: "CN" },
];

export function TaskList({
  date,
  tasks,
  upNextTask,
  recurrenceRules,
  onCreateTask,
  onUpdateTask,
  onDeleteTask,
  onDuplicateTask,
  onReorderGroup,
  onAddSubtask,
  onToggleSubtask,
  onDeleteSubtask,
  onUpdateRecurrenceRule,
  onStopRecurrenceRule,
}: TaskListProps) {
  const groups = groupAndSortTodayTasks(tasks);

  // Quick-add state
  const [title, setTitle] = useState("");
  const [dueTime, setDueTime] = useState("");
  const [priority, setPriority] = useState<"normal" | "urgent_important">(
    "normal"
  );
  const [reminderMinutes, setReminderMinutes] = useState<string>("");
  const [showRecurrenceForm, setShowRecurrenceForm] = useState(false);
  const [recType, setRecType] = useState<RecurrenceRuleInput["rule_type"]>(
    "weekly_days"
  );
  const [recWeekdays, setRecWeekdays] = useState<number[]>([1, 3, 5]);
  const [recDayOfMonth, setRecDayOfMonth] = useState<number>(1);
  const [recNthWeek, setRecNthWeek] = useState<number>(1);
  const [recNthWeekday, setRecNthWeekday] = useState<number>(1);
  const [recIntervalDays, setRecIntervalDays] = useState<number>(2);
  const [recEndDate, setRecEndDate] = useState<string>("");
  const [formError, setFormError] = useState<string | null>(null);
  const [isCreating, setIsCreating] = useState(false);

  // UI toggles
  const [showCompleted, setShowCompleted] = useState(true);
  const [showRecurrenceModal, setShowRecurrenceModal] = useState(false);
  const [copiedTaskId, setCopiedTaskId] = useState<string | null>(null);

  const sensors = useSensors(
    useSensor(PointerSensor, { activationConstraint: { distance: 6 } }),
    useSensor(TouchSensor, {
      activationConstraint: { delay: 150, tolerance: 5 },
    }),
    useSensor(KeyboardSensor, {
      coordinateGetter: sortableKeyboardCoordinates,
    })
  );

  async function handleCreateSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFormError(null);

    let recurrence: RecurrenceRuleInput | undefined;
    if (showRecurrenceForm) {
      recurrence = {
        rule_type: recType,
        start_date: date,
        end_date: recEndDate ? recEndDate : null,
        ...(recType === "weekly_days" ? { weekdays: recWeekdays } : {}),
        ...(recType === "monthly_day" ? { day_of_month: recDayOfMonth } : {}),
        ...(recType === "monthly_nth_weekday"
          ? { nth_week: recNthWeek, nth_weekday: recNthWeekday }
          : {}),
        ...(recType === "every_n_days"
          ? { interval_days: recIntervalDays }
          : {}),
      };
    }

    const parsedReminder = reminderMinutes
      ? (Number(reminderMinutes) as 5 | 10 | 15 | 30)
      : null;

    const payload: CreateTaskRequest = {
      title,
      scheduled_date: date,
      due_time: dueTime ? dueTime : null,
      priority,
      reminder_minutes: parsedReminder,
      ...(recurrence ? { recurrence } : {}),
    };

    const validation = createTaskSchema.safeParse(payload);
    if (!validation.success) {
      setFormError(
        validation.error.issues[0]?.message ?? "Dữ liệu công việc chưa hợp lệ"
      );
      return;
    }

    setIsCreating(true);
    try {
      await onCreateTask(validation.data);
      setTitle("");
      setDueTime("");
      setPriority("normal");
      setReminderMinutes("");
      setShowRecurrenceForm(false);
      setRecEndDate("");
    } catch (err) {
      setFormError(
        err instanceof Error ? err.message : "Không thể tạo công việc"
      );
    } finally {
      setIsCreating(false);
    }
  }

  function handleGroupDragEnd(
    group: "urgent_important" | "normal_untimed",
    groupItems: Task[]
  ) {
    return (event: DragEndEvent) => {
      const { active, over } = event;
      if (!over || active.id === over.id) return;
      const oldIndex = groupItems.findIndex((t) => t.id === active.id);
      const newIndex = groupItems.findIndex((t) => t.id === over.id);
      if (oldIndex < 0 || newIndex < 0) return;

      const reordered = arrayMove(groupItems, oldIndex, newIndex);
      void onReorderGroup(
        group,
        reordered.map((t) => t.id)
      );
    };
  }

  async function handleQuickCopy(task: Task) {
    const lines = [task.title];
    for (const sub of task.subtasks) {
      lines.push(`  - [${sub.is_completed ? "x" : " "}] ${sub.title}`);
    }
    try {
      await navigator.clipboard.writeText(lines.join("\n"));
      setCopiedTaskId(task.id);
      setTimeout(() => {
        setCopiedTaskId((curr) => (curr === task.id ? null : curr));
      }, 1500);
    } catch {
      // Clipboard API unavailable
    }
  }

  function toggleWeekday(day: number) {
    setRecWeekdays((prev) =>
      prev.includes(day) ? prev.filter((d) => d !== day) : [...prev, day].sort()
    );
  }

  return (
    <div className="space-y-4">
      {/* Up Next Banner */}
      {upNextTask && (
        <div className="dn-card flex flex-wrap items-center justify-between gap-3 border-[var(--accent-primary)] bg-[var(--accent-soft)] px-4 py-3">
          <div className="flex items-center gap-3">
            <span className="inline-flex items-center gap-1 rounded-full bg-[var(--accent-primary)] px-2.5 py-0.5 text-xs font-semibold text-white">
              <Clock className="h-3.5 w-3.5" />
              Việc kế tiếp · {upNextTask.due_time}
            </span>
            <span className="text-sm font-semibold text-[var(--text-primary)]">
              {upNextTask.title}
            </span>
          </div>
          <button
            type="button"
            onClick={() =>
              void onUpdateTask(upNextTask, { is_completed: true })
            }
            className="dn-btn bg-[var(--bg-surface)] px-3 py-1 text-xs font-semibold text-[var(--accent-primary)]"
          >
            Đánh dấu xong
          </button>
        </div>
      )}

      {/* Quick-add Task Card */}
      <form onSubmit={handleCreateSubmit} className="dn-card space-y-3 p-4">
        <div className="flex flex-col gap-2 sm:flex-row">
          <input
            type="text"
            value={title}
            onChange={(e) => setTitle(e.target.value)}
            maxLength={200}
            placeholder="Thêm việc cần làm cho hôm nay..."
            className="dn-input flex-1 px-3.5 py-2 text-sm"
          />
          <button
            type="submit"
            disabled={isCreating}
            className="dn-btn-primary inline-flex items-center justify-center gap-1.5 px-4 py-2 text-sm font-semibold disabled:opacity-60"
          >
            <Plus className="h-4 w-4" />
            {isCreating ? "Đang thêm..." : "Thêm việc"}
          </button>
        </div>

        <div className="flex flex-wrap items-center gap-2 text-xs">
          <button
            type="button"
            aria-pressed={priority === "urgent_important"}
            onClick={() =>
              setPriority((p) =>
                p === "urgent_important" ? "normal" : "urgent_important"
              )
            }
            className={`dn-btn inline-flex items-center gap-1 px-2.5 py-1 font-medium ${
              priority === "urgent_important"
                ? "border-[var(--danger)] bg-red-50 text-[var(--danger)]"
                : "bg-[var(--bg-surface)] text-[var(--text-secondary)]"
            }`}
          >
            <Flame className="h-3.5 w-3.5" />
            Gấp / Quan trọng
          </button>

          <label className="dn-input inline-flex items-center gap-1.5 px-2.5 py-1 text-[var(--text-secondary)]">
            <Clock className="h-3.5 w-3.5" />
            <input
              type="time"
              aria-label="Mốc giờ"
              value={dueTime}
              onChange={(e) => setDueTime(e.target.value)}
              className="bg-transparent text-xs text-[var(--text-primary)] outline-none"
            />
          </label>

          <label className="dn-input inline-flex items-center gap-1.5 px-2.5 py-1 text-[var(--text-secondary)]">
            <Bell className="h-3.5 w-3.5" />
            <select
              aria-label="Nhắc trước"
              value={reminderMinutes}
              onChange={(e) => setReminderMinutes(e.target.value)}
              className="bg-transparent text-xs text-[var(--text-primary)] outline-none"
            >
              <option value="">Không nhắc</option>
              {REMINDER_OPTIONS.map((m) => (
                <option key={m} value={m}>
                  Nhắc trước {m} phút
                </option>
              ))}
            </select>
          </label>

          <button
            type="button"
            aria-pressed={showRecurrenceForm}
            onClick={() => setShowRecurrenceForm((s) => !s)}
            className={`dn-btn inline-flex items-center gap-1 px-2.5 py-1 font-medium ${
              showRecurrenceForm
                ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                : "bg-[var(--bg-surface)] text-[var(--text-secondary)]"
            }`}
          >
            <Repeat className="h-3.5 w-3.5" />
            Lặp lại
          </button>

          {recurrenceRules.length > 0 && (
            <button
              type="button"
              onClick={() => setShowRecurrenceModal(true)}
              className="ml-auto inline-flex items-center gap-1 text-xs font-medium text-[var(--accent-primary)] hover:underline"
            >
              <Repeat className="h-3.5 w-3.5" />
              Quản lý việc lặp ({recurrenceRules.length})
            </button>
          )}
        </div>

        {showRecurrenceForm && (
          <div className="space-y-2.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-3 text-xs">
            <div className="flex flex-wrap items-center gap-2">
              <span className="font-semibold">Kiểu lặp:</span>
              <select
                value={recType}
                onChange={(e) =>
                  setRecType(
                    e.target.value as RecurrenceRuleInput["rule_type"]
                  )
                }
                className="dn-input px-2 py-1 text-xs"
              >
                <option value="weekly_days">Theo thứ trong tuần</option>
                <option value="monthly_day">Theo ngày trong tháng</option>
                <option value="monthly_nth_weekday">
                  Theo thứ cụ thể trong tháng
                </option>
                <option value="every_n_days">Cách quãng mỗi N ngày</option>
              </select>

              <label className="ml-auto flex items-center gap-1.5">
                <span>Đến ngày (tùy chọn):</span>
                <input
                  type="date"
                  value={recEndDate}
                  onChange={(e) => setRecEndDate(e.target.value)}
                  className="dn-input px-2 py-1 text-xs"
                />
              </label>
            </div>

            {recType === "weekly_days" && (
              <div className="flex flex-wrap gap-1.5">
                {WEEKDAY_BUTTONS.map((btn) => (
                  <button
                    key={btn.value}
                    type="button"
                    onClick={() => toggleWeekday(btn.value)}
                    className={`rounded-lg border px-2.5 py-1 font-medium ${
                      recWeekdays.includes(btn.value)
                        ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                        : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                    }`}
                  >
                    {btn.label}
                  </button>
                ))}
              </div>
            )}

            {recType === "monthly_day" && (
              <div className="flex items-center gap-2">
                <span>Lặp vào ngày:</span>
                <input
                  type="number"
                  min={1}
                  max={31}
                  value={recDayOfMonth}
                  onChange={(e) =>
                    setRecDayOfMonth(Math.min(31, Math.max(1, Number(e.target.value))))
                  }
                  className="dn-input w-20 px-2 py-1 text-xs"
                />
                <span className="text-[var(--text-secondary)]">
                  (Tháng ngắn tự động ghép vào ngày cuối tháng)
                </span>
              </div>
            )}

            {recType === "monthly_nth_weekday" && (
              <div className="flex flex-wrap items-center gap-2">
                <select
                  value={recNthWeek}
                  onChange={(e) => setRecNthWeek(Number(e.target.value))}
                  className="dn-input px-2 py-1 text-xs"
                >
                  <option value={1}>Tuần thứ 1</option>
                  <option value={2}>Tuần thứ 2</option>
                  <option value={3}>Tuần thứ 3</option>
                  <option value={4}>Tuần thứ 4</option>
                  <option value={5}>Lần cuối trong tháng</option>
                </select>
                <select
                  value={recNthWeekday}
                  onChange={(e) => setRecNthWeekday(Number(e.target.value))}
                  className="dn-input px-2 py-1 text-xs"
                >
                  {WEEKDAY_BUTTONS.map((b) => (
                    <option key={b.value} value={b.value}>
                      {b.label}
                    </option>
                  ))}
                </select>
              </div>
            )}

            {recType === "every_n_days" && (
              <div className="flex items-center gap-2">
                <span>Lặp lại mỗi</span>
                <input
                  type="number"
                  min={1}
                  max={365}
                  value={recIntervalDays}
                  onChange={(e) =>
                    setRecIntervalDays(Math.max(1, Number(e.target.value)))
                  }
                  className="dn-input w-20 px-2 py-1 text-xs"
                />
                <span>ngày kể từ {date}</span>
              </div>
            )}
          </div>
        )}

        {formError && (
          <p role="alert" className="text-xs text-[var(--danger)]">
            {formError}
          </p>
        )}
      </form>

      {/* Empty state */}
      {tasks.length === 0 && (
        <EmptyStateCard
          title="Chưa có công việc nào trong ngày"
          description="Gõ tiêu đề công việc vào ô phía trên và nhấn Thêm việc (hoặc phím Enter) để bắt đầu ngày mới thật gọn gàng."
        />
      )}

      {/* Group 1: Urgent / Important (6-dot DnD allowed) */}
      {groups.urgentImportant.length > 0 && (
        <section className="dn-card p-4">
          <h2 className="mb-3 flex items-center gap-2 text-sm font-bold text-[var(--danger)]">
            <Flame className="h-4 w-4" />
            Gấp / Quan trọng ({groups.urgentImportant.length})
          </h2>
          <DndContext
            sensors={sensors}
            collisionDetection={closestCenter}
            onDragEnd={handleGroupDragEnd(
              "urgent_important",
              groups.urgentImportant
            )}
          >
            <SortableContext
              items={groups.urgentImportant.map((t) => t.id)}
              strategy={verticalListSortingStrategy}
            >
              <div className="space-y-2">
                {groups.urgentImportant.map((task) => (
                  <TaskRow
                    key={task.id}
                    task={task}
                    draggable
                    copied={copiedTaskId === task.id}
                    onUpdate={onUpdateTask}
                    onDelete={onDeleteTask}
                    onDuplicate={onDuplicateTask}
                    onQuickCopy={handleQuickCopy}
                    onAddSubtask={onAddSubtask}
                    onToggleSubtask={onToggleSubtask}
                    onDeleteSubtask={onDeleteSubtask}
                  />
                ))}
              </div>
            </SortableContext>
          </DndContext>
        </section>
      )}

      {/* Group 2: Timed Tasks (sorted strictly chronologically, NO DnD) */}
      {groups.timed.length > 0 && (
        <section className="dn-card p-4">
          <h2 className="mb-3 flex items-center gap-2 text-sm font-bold text-[var(--accent-primary)]">
            <Clock className="h-4 w-4" />
            Có mốc giờ ({groups.timed.length})
          </h2>
          <div className="space-y-2">
            {groups.timed.map((task) => (
              <TaskRow
                key={task.id}
                task={task}
                draggable={false}
                copied={copiedTaskId === task.id}
                onUpdate={onUpdateTask}
                onDelete={onDeleteTask}
                onDuplicate={onDuplicateTask}
                onQuickCopy={handleQuickCopy}
                onAddSubtask={onAddSubtask}
                onToggleSubtask={onToggleSubtask}
                onDeleteSubtask={onDeleteSubtask}
              />
            ))}
          </div>
        </section>
      )}

      {/* Group 3: Normal Untimed Tasks (6-dot DnD allowed) */}
      {groups.normalUntimed.length > 0 && (
        <section className="dn-card p-4">
          <h2 className="mb-3 flex items-center gap-2 text-sm font-bold text-[var(--text-primary)]">
            <ListChecks className="h-4 w-4 text-[var(--accent-primary)]" />
            Việc thường ({groups.normalUntimed.length})
          </h2>
          <DndContext
            sensors={sensors}
            collisionDetection={closestCenter}
            onDragEnd={handleGroupDragEnd(
              "normal_untimed",
              groups.normalUntimed
            )}
          >
            <SortableContext
              items={groups.normalUntimed.map((t) => t.id)}
              strategy={verticalListSortingStrategy}
            >
              <div className="space-y-2">
                {groups.normalUntimed.map((task) => (
                  <TaskRow
                    key={task.id}
                    task={task}
                    draggable
                    copied={copiedTaskId === task.id}
                    onUpdate={onUpdateTask}
                    onDelete={onDeleteTask}
                    onDuplicate={onDuplicateTask}
                    onQuickCopy={handleQuickCopy}
                    onAddSubtask={onAddSubtask}
                    onToggleSubtask={onToggleSubtask}
                    onDeleteSubtask={onDeleteSubtask}
                  />
                ))}
              </div>
            </SortableContext>
          </DndContext>
        </section>
      )}

      {/* Group 4: Completed (Auto-sink at bottom) */}
      {groups.completed.length > 0 && (
        <section className="dn-card p-4 opacity-90">
          <button
            type="button"
            onClick={() => setShowCompleted((v) => !v)}
            className="mb-2 flex w-full items-center justify-between text-left text-sm font-bold text-[var(--text-secondary)]"
          >
            <span className="flex items-center gap-1.5">
              {showCompleted ? (
                <ChevronDown className="h-4 w-4" />
              ) : (
                <ChevronRight className="h-4 w-4" />
              )}
              Đã hoàn thành ({groups.completed.length})
            </span>
          </button>
          {showCompleted && (
            <div className="space-y-2">
              {groups.completed.map((task) => (
                <TaskRow
                  key={task.id}
                  task={task}
                  draggable={false}
                  copied={copiedTaskId === task.id}
                  onUpdate={onUpdateTask}
                  onDelete={onDeleteTask}
                  onDuplicate={onDuplicateTask}
                  onQuickCopy={handleQuickCopy}
                  onAddSubtask={onAddSubtask}
                  onToggleSubtask={onToggleSubtask}
                  onDeleteSubtask={onDeleteSubtask}
                />
              ))}
            </div>
          )}
        </section>
      )}

      {/* Recurrence Rules Modal */}
      {showRecurrenceModal && (
        <RecurrenceManagerModal
          rules={recurrenceRules}
          onClose={() => setShowRecurrenceModal(false)}
          onUpdate={onUpdateRecurrenceRule}
          onStop={onStopRecurrenceRule}
        />
      )}
    </div>
  );
}

interface TaskRowProps {
  task: Task;
  draggable: boolean;
  copied: boolean;
  onUpdate: (task: Task, patch: UpdateTaskRequest) => Promise<void>;
  onDelete: (task: Task) => Promise<void>;
  onDuplicate: (task: Task) => Promise<void>;
  onQuickCopy: (task: Task) => Promise<void>;
  onAddSubtask: (taskId: string, title: string) => Promise<void>;
  onToggleSubtask: (
    taskId: string,
    subtaskId: string,
    isCompleted: boolean
  ) => Promise<void>;
  onDeleteSubtask: (taskId: string, subtaskId: string) => Promise<void>;
}

function TaskRow({
  task,
  draggable,
  copied,
  onUpdate,
  onDelete,
  onDuplicate,
  onQuickCopy,
  onAddSubtask,
  onToggleSubtask,
  onDeleteSubtask,
}: TaskRowProps) {
  const {
    attributes,
    listeners,
    setNodeRef,
    transform,
    transition,
    isDragging,
  } = useSortable({ id: task.id, disabled: !draggable });

  const [expanded, setExpanded] = useState(false);
  const [newSubtask, setNewSubtask] = useState("");
  const [subError, setSubError] = useState<string | null>(null);
  const [showReschedule, setShowReschedule] = useState(false);
  const [rescheduleDate, setRescheduleDate] = useState(
    shiftIsoDate(task.scheduled_date, 1)
  );

  const style: React.CSSProperties = {
    transform: CSS.Transform.toString(transform),
    transition,
    opacity: isDragging ? 0.6 : 1,
  };

  const completedSubCount = task.subtasks.filter((s) => s.is_completed).length;

  async function handleAddSub(e: React.FormEvent) {
    e.preventDefault();
    setSubError(null);
    if (task.subtasks.length >= MAX_SUBTASKS_PER_TASK) {
      setSubError("Mỗi công việc chỉ được chứa tối đa 100 việc con");
      return;
    }
    const parsed = taskTitleSchema.safeParse(newSubtask);
    if (!parsed.success) {
      setSubError(parsed.error.issues[0]?.message ?? "Tiêu đề việc con chưa hợp lệ");
      return;
    }
    try {
      await onAddSubtask(task.id, parsed.data);
      setNewSubtask("");
    } catch (err) {
      setSubError(err instanceof Error ? err.message : "Không thể thêm việc con");
    }
  }

  return (
    <div
      ref={setNodeRef}
      style={style}
      className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2.5 transition"
    >
      <div className="flex items-start gap-2">
        {draggable && (
          <button
            type="button"
            aria-label="Kéo thả sắp xếp"
            title="Kéo thả 6 chấm để sắp xếp"
            className="mt-0.5 cursor-grab touch-none rounded p-0.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] active:cursor-grabbing"
            {...attributes}
            {...listeners}
          >
            <GripVertical className="h-4 w-4" />
          </button>
        )}

        <div className="min-w-0 flex-1">
          <TaskCheckbox
            id={`task-${task.id}`}
            checked={task.is_completed}
            onChange={(next) => void onUpdate(task, { is_completed: next })}
            label={task.title}
          />

          <div className="mt-1.5 flex flex-wrap items-center gap-2 pl-8 text-[11px] text-[var(--text-secondary)]">
            {task.due_time && (
              <span className="inline-flex items-center gap-1 rounded-md bg-[var(--bg-muted)] px-1.5 py-0.5 font-medium text-[var(--text-primary)]">
                <Clock className="h-3 w-3" />
                {task.due_time}
              </span>
            )}
            {task.reminder_minutes && (
              <span className="inline-flex items-center gap-1 rounded-md bg-[var(--bg-muted)] px-1.5 py-0.5">
                <Bell className="h-3 w-3" />-{task.reminder_minutes}p
              </span>
            )}
            {task.recurrence_rule_id && (
              <span className="inline-flex items-center gap-1 rounded-md bg-[var(--accent-soft)] px-1.5 py-0.5 text-[var(--accent-primary)]">
                <Repeat className="h-3 w-3" />
                Lặp lại
              </span>
            )}
            <button
              type="button"
              onClick={() => setExpanded((v) => !v)}
              className="inline-flex items-center gap-1 rounded-md px-1.5 py-0.5 font-medium hover:bg-[var(--bg-muted)]"
            >
              <ListChecks className="h-3 w-3" />
              {task.subtasks.length > 0
                ? `Việc con ${completedSubCount}/${task.subtasks.length}`
                : "Thêm việc con"}
            </button>
          </div>
        </div>

        {/* Quick actions */}
        <div className="flex shrink-0 items-center gap-1">
          <button
            type="button"
            title="Dời sang ngày khác"
            aria-label="Dời ngày"
            onClick={() => setShowReschedule((v) => !v)}
            className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
          >
            <CalendarClock className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Nhân đôi công việc kèm việc con"
            aria-label="Nhân đôi"
            onClick={() => void onDuplicate(task)}
            className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
          >
            <Files className="h-3.5 w-3.5" />
          </button>
          <button
            type="button"
            title="Sao chép nhanh"
            aria-label="Sao chép nhanh"
            onClick={() => void onQuickCopy(task)}
            className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
          >
            {copied ? (
              <Check className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
            ) : (
              <Copy className="h-3.5 w-3.5" />
            )}
          </button>
          <button
            type="button"
            title="Xóa công việc"
            aria-label="Xóa công việc"
            onClick={() => void onDelete(task)}
            className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--danger)]"
          >
            <Trash2 className="h-3.5 w-3.5" />
          </button>
        </div>
      </div>

      {/* Inline Reschedule Bar */}
      {showReschedule && (
        <div className="mt-2.5 flex flex-wrap items-center gap-2 border-t border-[var(--border-subtle)] pt-2.5 pl-8 text-xs">
          <span>Dời sang ngày:</span>
          <input
            type="date"
            value={rescheduleDate}
            onChange={(e) => setRescheduleDate(e.target.value)}
            className="dn-input px-2 py-1 text-xs"
          />
          <button
            type="button"
            onClick={() => {
              setShowReschedule(false);
              void onUpdate(task, { scheduled_date: rescheduleDate });
            }}
            className="dn-btn-primary px-2.5 py-1 text-xs font-medium"
          >
            Xác nhận
          </button>
          <button
            type="button"
            onClick={() => setShowReschedule(false)}
            className="px-2 py-1 text-xs text-[var(--text-secondary)] hover:underline"
          >
            Hủy
          </button>
        </div>
      )}

      {/* Inline Subtasks Drawer (up to 100 subtasks) */}
      {expanded && (
        <div className="mt-3 space-y-2 border-t border-[var(--border-subtle)] pt-3 pl-8">
          {task.subtasks.map((sub) => (
            <div
              key={sub.id}
              className="flex items-center justify-between gap-2"
            >
              <TaskCheckbox
                id={`sub-${sub.id}`}
                checked={sub.is_completed}
                onChange={(next) =>
                  void onToggleSubtask(task.id, sub.id, next)
                }
                label={sub.title}
                className="flex-1"
              />
              <button
                type="button"
                aria-label="Xóa việc con"
                onClick={() => void onDeleteSubtask(task.id, sub.id)}
                className="rounded p-1 text-[var(--text-secondary)] hover:text-[var(--danger)]"
              >
                <X className="h-3.5 w-3.5" />
              </button>
            </div>
          ))}

          <form onSubmit={handleAddSub} className="flex items-center gap-2 pt-1">
            <input
              type="text"
              value={newSubtask}
              onChange={(e) => setNewSubtask(e.target.value)}
              maxLength={200}
              placeholder={`Thêm việc con (${task.subtasks.length}/${MAX_SUBTASKS_PER_TASK})...`}
              className="dn-input flex-1 px-2.5 py-1.5 text-xs"
            />
            <button
              type="submit"
              disabled={task.subtasks.length >= MAX_SUBTASKS_PER_TASK}
              className="dn-btn bg-[var(--bg-muted)] px-2.5 py-1.5 text-xs font-medium disabled:opacity-50"
            >
              Thêm
            </button>
          </form>

          {subError && (
            <p className="text-xs text-[var(--danger)]">{subError}</p>
          )}
        </div>
      )}
    </div>
  );
}

function RecurrenceManagerModal({
  rules,
  onClose,
  onUpdate,
  onStop,
}: {
  rules: RecurrenceRule[];
  onClose: () => void;
  onUpdate: (
    ruleId: string,
    title: string,
    endDate: string | null
  ) => Promise<void>;
  onStop: (ruleId: string) => Promise<void>;
}) {
  const [editingId, setEditingId] = useState<string | null>(null);
  const [editTitle, setEditTitle] = useState("");
  const [editEndDate, setEditEndDate] = useState("");
  const [confirmStopRule, setConfirmStopRule] =
    useState<RecurrenceRule | null>(null);

  function beginEdit(rule: RecurrenceRule) {
    setEditingId(rule.id);
    setEditTitle(rule.template_title);
    setEditEndDate(rule.end_date ?? "");
  }

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Quản lý việc lặp lại"
      className="fixed inset-0 z-40 flex items-center justify-center bg-black/40 p-4"
    >
      <div className="dn-card max-h-[80vh] w-full max-w-lg overflow-y-auto p-5">
        <div className="mb-4 flex items-center justify-between">
          <h3 className="text-base font-bold">Quy tắc lặp lại đang hoạt động</h3>
          <button
            type="button"
            onClick={onClose}
            className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        {rules.length === 0 ? (
          <p className="text-sm text-[var(--text-secondary)]">
            Chưa có công việc lặp lại nào.
          </p>
        ) : (
          <div className="space-y-3">
            {rules.map((rule) => (
              <div
                key={rule.id}
                className="rounded-xl border border-[var(--border-subtle)] p-3 text-sm"
              >
                {editingId === rule.id ? (
                  <div className="space-y-2">
                    <input
                      type="text"
                      value={editTitle}
                      onChange={(e) => setEditTitle(e.target.value)}
                      className="dn-input w-full px-2.5 py-1.5 text-sm"
                    />
                    <div className="flex items-center gap-2 text-xs">
                      <span>Ngày kết thúc:</span>
                      <input
                        type="date"
                        value={editEndDate}
                        onChange={(e) => setEditEndDate(e.target.value)}
                        className="dn-input px-2 py-1 text-xs"
                      />
                    </div>
                    <div className="flex gap-2">
                      <button
                        type="button"
                        onClick={async () => {
                          await onUpdate(
                            rule.id,
                            editTitle,
                            editEndDate ? editEndDate : null
                          );
                          setEditingId(null);
                        }}
                        className="dn-btn-primary px-3 py-1 text-xs font-medium"
                      >
                        Lưu
                      </button>
                      <button
                        type="button"
                        onClick={() => setEditingId(null)}
                        className="px-2 py-1 text-xs text-[var(--text-secondary)]"
                      >
                        Hủy
                      </button>
                    </div>
                  </div>
                ) : (
                  <div className="flex items-start justify-between gap-2">
                    <div>
                      <p className="font-semibold">{rule.template_title}</p>
                      <p className="text-xs text-[var(--text-secondary)]">
                        {formatRecurrenceSummaryVi(rule)}
                        {rule.end_date ? ` · đến ${rule.end_date}` : ""}
                      </p>
                    </div>
                    <div className="flex shrink-0 gap-2 text-xs">
                      <button
                        type="button"
                        onClick={() => beginEdit(rule)}
                        className="font-medium text-[var(--accent-primary)] hover:underline"
                      >
                        Sửa
                      </button>
                      <button
                        type="button"
                        onClick={() => setConfirmStopRule(rule)}
                        className="font-medium text-[var(--danger)] hover:underline"
                      >
                        Dừng lặp
                      </button>
                    </div>
                  </div>
                )}
              </div>
            ))}
          </div>
        )}
      </div>

      <ConfirmDialog
        open={confirmStopRule !== null}
        title="Dừng quy tắc lặp lại này?"
        description={
          confirmStopRule
            ? `Quy tắc "${confirmStopRule.template_title}" sẽ ngừng tự động sinh công việc mới từ nay về sau (các công việc đã hoàn thành trước đây vẫn được giữ nguyên). Thao tác này không thể hoàn tác.`
            : ""
        }
        confirmLabel="Dừng lặp vĩnh viễn"
        cancelLabel="Giữ lại"
        tone="danger"
        onCancel={() => setConfirmStopRule(null)}
        onConfirm={async () => {
          if (!confirmStopRule) return;
          await onStop(confirmStopRule.id);
          setConfirmStopRule(null);
        }}
      />
    </div>
  );
}
