import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";

import {
  createTaskSchema,
  dailyNoteSchema,
  groupAndSortTodayTasks,
  selectUpNextTask,
} from "@/domain/task";
import type { Task } from "@/repository/api-client";
import { computeDueReminders } from "@/service/reminder-scheduler";
import {
  DEFAULT_UNDO_DURATION_MS,
  UndoToastManager,
} from "@/service/undo-toast";

function makeTask(overrides: Partial<Task> & { id: string; title: string }): Task {
  return {
    scheduled_date: "2026-12-26",
    due_time: null,
    priority: "normal",
    manual_order: 1,
    is_completed: false,
    reminder_minutes: null,
    goal_step_id: null,
    recurrence_rule_id: null,
    subtasks: [],
    ...overrides,
  };
}

describe("Today domain Zod schemas", () => {
  it("validates task creation including reminder options and 100-subtask cap", () => {
    const valid = createTaskSchema.safeParse({
      title: "  Hoàn thiện bản kế hoạch ",
      scheduled_date: "2026-12-26",
      due_time: "09:30",
      priority: "urgent_important",
      reminder_minutes: 15,
      subtasks: ["Bước 1", "Bước 2"],
    });
    expect(valid.success).toBe(true);

    const invalidReminder = createTaskSchema.safeParse({
      title: "Test",
      scheduled_date: "2026-12-26",
      reminder_minutes: 7,
    });
    expect(invalidReminder.success).toBe(false);

    const tooManySubtasks = createTaskSchema.safeParse({
      title: "Over 100 subtasks",
      scheduled_date: "2026-12-26",
      subtasks: Array.from({ length: 101 }, (_, i) => `Sub ${i}`),
    });
    expect(tooManySubtasks.success).toBe(false);
  });

  it("enforces 10,000-character limit on daily notes", () => {
    expect(dailyNoteSchema.safeParse({ content: "Ghi chú ngắn" }).success).toBe(
      true
    );
    expect(
      dailyNoteSchema.safeParse({ content: "a".repeat(10_001) }).success
    ).toBe(false);
  });
});

describe("Today 4-group smart sort and Up Next selection", () => {
  it("partitions tasks into Urgent, Timed ASC, Normal untimed, and Auto-sink completed", () => {
    const tasks: Task[] = [
      makeTask({ id: "normal-2", title: "Thường 2", manual_order: 2 }),
      makeTask({ id: "timed-15", title: "Họp 15:00", due_time: "15:00" }),
      makeTask({ id: "done-1", title: "Xong rồi", is_completed: true, priority: "urgent_important" }),
      makeTask({ id: "urgent-2", title: "Gấp 2", priority: "urgent_important", manual_order: 2 }),
      makeTask({ id: "timed-09", title: "Báo cáo 09:00", due_time: "09:00" }),
      makeTask({ id: "urgent-1", title: "Gấp 1", priority: "urgent_important", manual_order: 1 }),
      makeTask({ id: "normal-1", title: "Thường 1", manual_order: 1 }),
    ];

    const grouped = groupAndSortTodayTasks(tasks);
    expect(grouped.urgentImportant.map((t) => t.id)).toEqual([
      "urgent-1",
      "urgent-2",
    ]);
    expect(grouped.timed.map((t) => t.id)).toEqual(["timed-09", "timed-15"]);
    expect(grouped.normalUntimed.map((t) => t.id)).toEqual([
      "normal-1",
      "normal-2",
    ]);
    expect(grouped.completed.map((t) => t.id)).toEqual(["done-1"]);

    expect(selectUpNextTask(tasks, "08:30")?.id).toBe("timed-09");
    expect(selectUpNextTask(tasks, "10:00")?.id).toBe("timed-15");
    expect(selectUpNextTask(tasks, "18:00")?.id).toBe("timed-09");
  });
});

describe("8–10s Undo toast manager", () => {
  beforeEach(() => {
    vi.useFakeTimers();
  });

  afterEach(() => {
    vi.useRealTimers();
  });

  it("executes single and batch rollbacks and auto-dismisses after 9 seconds", async () => {
    const manager = new UndoToastManager();
    const rollbackBatch = vi.fn();

    manager.push({
      message: "Đã gom 3 việc tồn sang hôm nay",
      isBatch: true,
      onUndo: rollbackBatch,
    });

    expect(manager.getCurrent()?.isBatch).toBe(true);
    const undone = await manager.triggerUndo();
    expect(undone).toBe(true);
    expect(rollbackBatch).toHaveBeenCalledTimes(1);
    expect(manager.getCurrent()).toBeNull();

    // Verify auto-dismiss after default 9s window
    const singleRollback = vi.fn();
    manager.push({
      message: "Đã xóa công việc",
      onUndo: singleRollback,
    });
    expect(manager.getCurrent()).not.toBeNull();

    vi.advanceTimersByTime(DEFAULT_UNDO_DURATION_MS);
    expect(manager.getCurrent()).toBeNull();
    expect(singleRollback).not.toHaveBeenCalled();
  });
});

describe("Pre-task reminder calculation (5/10/15/30 min)", () => {
  it("triggers reminders within lead window and deduplicates notified tasks", () => {
    const tasks: Task[] = [
      makeTask({
        id: "t-15",
        title: "Họp nhóm",
        scheduled_date: "2026-12-26",
        due_time: "10:00",
        reminder_minutes: 15,
      }),
      makeTask({
        id: "t-5",
        title: "Uống thuốc",
        scheduled_date: "2026-12-26",
        due_time: "10:30",
        reminder_minutes: 5,
      }),
      makeTask({
        id: "t-done",
        title: "Đã xong",
        scheduled_date: "2026-12-26",
        due_time: "10:00",
        reminder_minutes: 15,
        is_completed: true,
      }),
    ];

    const notified = new Set<string>();
    const at0947 = new Date(2026, 11, 26, 9, 47, 0);
    const alerts1 = computeDueReminders(tasks, "2026-12-26", at0947, notified);
    expect(alerts1.map((a) => a.taskId)).toEqual(["t-15"]);

    // Marking notified prevents duplicate firing
    notified.add(alerts1[0]!.key);
    const alerts2 = computeDueReminders(tasks, "2026-12-26", at0947, notified);
    expect(alerts2).toHaveLength(0);

    // At 10:26, the 5-min reminder for 10:30 fires
    const at1026 = new Date(2026, 11, 26, 10, 26, 0);
    const alerts3 = computeDueReminders(tasks, "2026-12-26", at1026, notified);
    expect(alerts3.map((a) => a.taskId)).toEqual(["t-5"]);
  });
});
