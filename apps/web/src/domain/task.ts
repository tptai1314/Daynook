import { z } from "zod";

import type { RecurrenceRule, Task } from "@/repository/api-client";

export const MAX_SUBTASKS_PER_TASK = 100;
export const MAX_TASK_TITLE_LEN = 200;
export const MAX_DAILY_NOTE_LEN = 10_000;
export const REMINDER_OPTIONS = [5, 10, 15, 30] as const;

export const isoDateSchema = z
  .string()
  .regex(/^\d{4}-\d{2}-\d{2}$/, "Ngày phải có định dạng YYYY-MM-DD");

export const timeHHMMSchema = z
  .string()
  .regex(/^([01]\d|2[0-3]):[0-5]\d$/, "Giờ phải có định dạng HH:MM (ví dụ: 09:30)");

export const reminderMinutesSchema = z
  .union([z.literal(5), z.literal(10), z.literal(15), z.literal(30)])
  .nullable()
  .optional();

export const taskTitleSchema = z
  .string()
  .trim()
  .min(1, "Tiêu đề không được để trống")
  .max(MAX_TASK_TITLE_LEN, "Tiêu đề không được vượt quá 200 ký tự");

export const recurrenceRuleInputSchema = z
  .object({
    rule_type: z.enum([
      "weekly_days",
      "monthly_day",
      "monthly_nth_weekday",
      "every_n_days",
    ]),
    weekdays: z.array(z.number().int().min(1).max(7)).optional(),
    day_of_month: z.number().int().min(1).max(31).optional(),
    nth_week: z.number().int().min(1).max(5).optional(),
    nth_weekday: z.number().int().min(1).max(7).optional(),
    interval_days: z.number().int().min(1).optional(),
    start_date: isoDateSchema,
    end_date: isoDateSchema.nullable().optional(),
  })
  .superRefine((val, ctx) => {
    if (val.end_date && val.end_date < val.start_date) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["end_date"],
        message: "Ngày kết thúc phải lớn hơn hoặc bằng ngày bắt đầu",
      });
    }
    if (
      val.rule_type === "weekly_days" &&
      (!val.weekdays || val.weekdays.length === 0)
    ) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["weekdays"],
        message: "Vui lòng chọn ít nhất một thứ trong tuần",
      });
    }
    if (val.rule_type === "monthly_day" && val.day_of_month === undefined) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["day_of_month"],
        message: "Vui lòng chọn ngày trong tháng (1–31)",
      });
    }
    if (
      val.rule_type === "monthly_nth_weekday" &&
      (val.nth_week === undefined || val.nth_weekday === undefined)
    ) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["nth_week"],
        message: "Vui lòng chọn tuần và thứ trong tháng",
      });
    }
    if (val.rule_type === "every_n_days" && val.interval_days === undefined) {
      ctx.addIssue({
        code: z.ZodIssueCode.custom,
        path: ["interval_days"],
        message: "Vui lòng nhập chu kỳ cách quãng (>= 1 ngày)",
      });
    }
  });

export const createTaskSchema = z.object({
  title: taskTitleSchema,
  scheduled_date: isoDateSchema,
  due_time: timeHHMMSchema.nullable().optional(),
  priority: z.enum(["urgent_important", "normal"]).default("normal"),
  reminder_minutes: reminderMinutesSchema,
  recurrence: recurrenceRuleInputSchema.optional(),
  subtasks: z
    .array(taskTitleSchema)
    .max(MAX_SUBTASKS_PER_TASK, "Mỗi công việc chỉ chứa tối đa 100 việc con")
    .optional(),
});

export const dailyNoteSchema = z.object({
  content: z
    .string()
    .max(
      MAX_DAILY_NOTE_LEN,
      "Ghi chú trong ngày không được vượt quá 10.000 ký tự"
    ),
});

export interface TodayTaskGroups {
  urgentImportant: Task[];
  timed: Task[];
  normalUntimed: Task[];
  completed: Task[];
}

/**
 * Splits and sorts Today tasks into the 4 canonical smart groups:
 * 1. Urgent / Important incomplete (manual_order ASC)
 * 2. Normal timed incomplete (due_time ASC)
 * 3. Normal untimed incomplete (manual_order ASC)
 * 4. Completed (Auto-sink at bottom)
 */
export function groupAndSortTodayTasks(tasks: Task[]): TodayTaskGroups {
  const urgentImportant: Task[] = [];
  const timed: Task[] = [];
  const normalUntimed: Task[] = [];
  const completed: Task[] = [];

  for (const task of tasks) {
    if (task.is_completed) {
      completed.push(task);
    } else if (task.priority === "urgent_important") {
      urgentImportant.push(task);
    } else if (task.due_time) {
      timed.push(task);
    } else {
      normalUntimed.push(task);
    }
  }

  urgentImportant.sort((a, b) => a.manual_order - b.manual_order);
  timed.sort((a, b) => {
    const tA = a.due_time ?? "99:99";
    const tB = b.due_time ?? "99:99";
    if (tA !== tB) return tA.localeCompare(tB);
    return a.manual_order - b.manual_order;
  });
  normalUntimed.sort((a, b) => a.manual_order - b.manual_order);

  return { urgentImportant, timed, normalUntimed, completed };
}

/**
 * Picks the "Up Next" task (earliest incomplete timed task at/after `nowHHMM`,
 * falling back to the earliest incomplete timed task of the day).
 */
export function selectUpNextTask(
  tasks: Task[],
  nowHHMM?: string
): Task | null {
  const timedIncomplete = tasks
    .filter((t) => !t.is_completed && Boolean(t.due_time))
    .sort((a, b) => (a.due_time ?? "").localeCompare(b.due_time ?? ""));

  if (timedIncomplete.length === 0) {
    return null;
  }

  if (nowHHMM) {
    const upcoming = timedIncomplete.find(
      (t) => t.due_time && t.due_time >= nowHHMM
    );
    if (upcoming) {
      return upcoming;
    }
  }

  return timedIncomplete[0] ?? null;
}

const WEEKDAY_LABELS: Record<number, string> = {
  1: "T2",
  2: "T3",
  3: "T4",
  4: "T5",
  5: "T6",
  6: "T7",
  7: "CN",
};

const NTH_WEEK_LABELS: Record<number, string> = {
  1: "tuần 1",
  2: "tuần 2",
  3: "tuần 3",
  4: "tuần 4",
  5: "lần cuối",
};

export function formatRecurrenceSummaryVi(rule: RecurrenceRule): string {
  switch (rule.rule_type) {
    case "weekly_days": {
      const days = (rule.weekdays ?? [])
        .map((d) => WEEKDAY_LABELS[d] ?? `T${d}`)
        .join(", ");
      return `Hằng tuần (${days})`;
    }
    case "monthly_day":
      return `Ngày ${rule.day_of_month ?? 1} hằng tháng`;
    case "monthly_nth_weekday": {
      const wd = WEEKDAY_LABELS[rule.nth_weekday ?? 1] ?? "T2";
      const nth = NTH_WEEK_LABELS[rule.nth_week ?? 1] ?? "tuần 1";
      return `${wd} (${nth}) mỗi tháng`;
    }
    case "every_n_days":
      return `Mỗi ${rule.interval_days ?? 1} ngày`;
  }
}

export function getLocalDateIso(date: Date = new Date()): string {
  const y = date.getFullYear();
  const m = String(date.getMonth() + 1).padStart(2, "0");
  const d = String(date.getDate()).padStart(2, "0");
  return `${y}-${m}-${d}`;
}

export function shiftIsoDate(isoDate: string, deltaDays: number): string {
  const [y, m, d] = isoDate.split("-").map(Number);
  const dt = new Date(y ?? 2026, (m ?? 1) - 1, (d ?? 1) + deltaDays);
  return getLocalDateIso(dt);
}

export function formatVietnameseDateLabel(isoDate: string): string {
  const [y, m, d] = isoDate.split("-").map(Number);
  const dt = new Date(y ?? 2026, (m ?? 1) - 1, d ?? 1);
  const weekdayNames = [
    "Chủ nhật",
    "Thứ 2",
    "Thứ 3",
    "Thứ 4",
    "Thứ 5",
    "Thứ 6",
    "Thứ 7",
  ];
  const wd = weekdayNames[dt.getDay()] ?? "";
  return `${wd}, ${String(d ?? 1).padStart(2, "0")}/${String(m ?? 1).padStart(2, "0")}/${y ?? 2026}`;
}
