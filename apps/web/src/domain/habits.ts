import { z } from "zod";

export const MAX_HABIT_NAME_LEN = 120;
export const MAX_HABIT_UNIT_LEN = 30;

export type HabitType = "tick" | "numeric";
export type HabitScheduleType = "daily" | "weekly_days" | "every_n_days";
export type NumericTargetMode = "min" | "max" | "exact";

export const WEEKDAY_OPTIONS: { value: number; short: string; label: string }[] = [
  { value: 1, short: "T2", label: "Thứ 2" },
  { value: 2, short: "T3", label: "Thứ 3" },
  { value: 3, short: "T4", label: "Thứ 4" },
  { value: 4, short: "T5", label: "Thứ 5" },
  { value: 5, short: "T6", label: "Thứ 6" },
  { value: 6, short: "T7", label: "Thứ 7" },
  { value: 7, short: "CN", label: "Chủ nhật" },
];

const isoDateRegex = /^\d{4}-\d{2}-\d{2}$/;

export const createHabitSchema = z
  .object({
    name: z
      .string()
      .trim()
      .min(1, "Tên thói quen không được để trống")
      .max(MAX_HABIT_NAME_LEN, `Tên thói quen tối đa ${MAX_HABIT_NAME_LEN} ký tự`),
    habit_type: z.enum(["tick", "numeric"]),
    schedule_type: z.enum(["daily", "weekly_days", "every_n_days"]),
    schedule_weekdays: z.array(z.number().int().min(1).max(7)).optional(),
    schedule_interval_days: z.number().int().min(1, "Chu kỳ phải từ 1 ngày trở lên").max(365).optional(),
    start_date: z.string().regex(isoDateRegex, "Ngày bắt đầu không hợp lệ"),
    unit: z.string().trim().max(MAX_HABIT_UNIT_LEN, `Đơn vị tối đa ${MAX_HABIT_UNIT_LEN} ký tự`).optional(),
    target_mode: z.enum(["min", "max", "exact"]).optional(),
    target_value: z.number().finite("Giá trị mục tiêu phải là số hợp lệ").optional(),
  })
  .superRefine((data, ctx) => {
    if (data.schedule_type === "weekly_days") {
      if (!data.schedule_weekdays || data.schedule_weekdays.length === 0) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          path: ["schedule_weekdays"],
          message: "Vui lòng chọn ít nhất 1 thứ trong tuần",
        });
      }
    }
    if (data.schedule_type === "every_n_days") {
      if (!data.schedule_interval_days || data.schedule_interval_days < 1) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          path: ["schedule_interval_days"],
          message: "Vui lòng nhập chu kỳ lặp (số ngày ≥ 1)",
        });
      }
    }
    if (data.habit_type === "numeric") {
      if (!data.target_mode) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          path: ["target_mode"],
          message: "Vui lòng chọn kiểu mục tiêu cho thói quen định lượng",
        });
      }
      if (data.target_value === undefined || !Number.isFinite(data.target_value)) {
        ctx.addIssue({
          code: z.ZodIssueCode.custom,
          path: ["target_value"],
          message: "Vui lòng nhập giá trị mục tiêu hợp lệ",
        });
      }
    }
  });

export const numericLogValueSchema = z.object({
  numeric_value: z
    .number({ invalid_type_error: "Vui lòng nhập một số hợp lệ" })
    .finite("Giá trị phải là số hữu hạn"),
});

export interface HabitDateColumn {
  date: string; // YYYY-MM-DD
  dayOfMonth: number;
  weekdayShort: string;
  isoWeekday: number; // 1 = Mon .. 7 = Sun
}

export interface HabitWeekWindow {
  weekIndex: number; // 0-based within month
  totalWeeks: number;
  dates: HabitDateColumn[];
  label: string;
}

const SHORT_WEEKDAYS = ["CN", "T2", "T3", "T4", "T5", "T6", "T7"] as const;

export function getMonthDates(monthStr: string): HabitDateColumn[] {
  const [yStr, mStr] = monthStr.split("-");
  const year = Number(yStr);
  const month = Number(mStr);
  if (!Number.isInteger(year) || !Number.isInteger(month) || month < 1 || month > 12) {
    return [];
  }
  const daysInMonth = new Date(Date.UTC(year, month, 0)).getUTCDate();
  const cols: HabitDateColumn[] = [];

  for (let day = 1; day <= daysInMonth; day += 1) {
    const dt = new Date(Date.UTC(year, month - 1, day));
    const jsDay = dt.getUTCDay(); // 0=Sun..6=Sat
    const isoWeekday = jsDay === 0 ? 7 : jsDay;
    cols.push({
      date: `${String(year).padStart(4, "0")}-${String(month).padStart(2, "0")}-${String(day).padStart(2, "0")}`,
      dayOfMonth: day,
      weekdayShort: SHORT_WEEKDAYS[jsDay] ?? "T2",
      isoWeekday,
    });
  }

  return cols;
}

/**
 * Splits a calendar month into Monday-starting week buckets for Mobile compact mode.
 * Each bucket holds up to 7 consecutive dates belonging to that month.
 */
export function splitMonthIntoMondayWeeks(monthStr: string): HabitDateColumn[][] {
  const all = getMonthDates(monthStr);
  if (all.length === 0) return [];

  const weeks: HabitDateColumn[][] = [];
  let current: HabitDateColumn[] = [];

  for (const col of all) {
    if (col.isoWeekday === 1 && current.length > 0) {
      weeks.push(current);
      current = [];
    }
    current.push(col);
  }
  if (current.length > 0) {
    weeks.push(current);
  }

  return weeks;
}

/**
 * Returns either the full 1-month date column list (Desktop/Tablet) or the 1-week
 * Monday-aligned slice containing `weekIndex` (Mobile compact mode).
 */
export function getVisibleHabitDates(
  monthStr: string,
  isCompactMobile: boolean,
  requestedWeekIndex?: number,
  anchorDateIso?: string
): HabitWeekWindow {
  const allDates = getMonthDates(monthStr);
  if (!isCompactMobile) {
    return {
      weekIndex: 0,
      totalWeeks: 1,
      dates: allDates,
      label: `Tháng ${monthStr.slice(5)}/${monthStr.slice(0, 4)}`,
    };
  }

  const weeks = splitMonthIntoMondayWeeks(monthStr);
  if (weeks.length === 0) {
    return { weekIndex: 0, totalWeeks: 0, dates: [], label: "" };
  }

  let resolvedIndex = requestedWeekIndex;
  if (resolvedIndex === undefined && anchorDateIso) {
    const found = weeks.findIndex((w) => w.some((d) => d.date === anchorDateIso));
    if (found >= 0) {
      resolvedIndex = found;
    }
  }
  const safeIndex = Math.max(0, Math.min(weeks.length - 1, resolvedIndex ?? 0));
  const slice = weeks[safeIndex] ?? [];
  const first = slice[0];
  const last = slice[slice.length - 1];
  const rangeLabel =
    first && last
      ? `Tuần ${safeIndex + 1}/${weeks.length} (${first.dayOfMonth}–${last.dayOfMonth}/${monthStr.slice(5)})`
      : `Tuần ${safeIndex + 1}`;

  return {
    weekIndex: safeIndex,
    totalWeeks: weeks.length,
    dates: slice,
    label: rangeLabel,
  };
}

export interface HabitUndoCellSnapshot {
  habit_id: string;
  log_date: string;
  previous_is_checked: boolean | null;
  previous_numeric_value: number | null;
}

export interface BulkHabitLogPayloadEntry {
  habit_id: string;
  log_date: string;
  is_checked: boolean | null;
  numeric_value: number | null;
}

/**
 * Converts a captured pre-mutation snapshot (from single check, Bulk Check, or numeric edit)
 * into the exact `PUT /habits/logs/bulk` payload needed to undo the change cleanly.
 */
export function buildHabitUndoPayload(
  snapshots: HabitUndoCellSnapshot[]
): BulkHabitLogPayloadEntry[] {
  return snapshots.map((s) => ({
    habit_id: s.habit_id,
    log_date: s.log_date,
    is_checked: s.previous_is_checked,
    numeric_value: s.previous_numeric_value,
  }));
}

export function getCurrentYearMonthIso(now: Date = new Date()): string {
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  return `${y}-${m}`;
}

export function shiftYearMonth(monthStr: string, deltaMonths: number): string {
  const [yStr, mStr] = monthStr.split("-");
  const y = Number(yStr);
  const m = Number(mStr);
  const dt = new Date(Date.UTC(y, m - 1 + deltaMonths, 1));
  return `${dt.getUTCFullYear()}-${String(dt.getUTCMonth() + 1).padStart(2, "0")}`;
}

export function formatFairPct(pct: number | null | undefined): string {
  if (pct === null || pct === undefined || Number.isNaN(pct)) {
    return "—";
  }
  return `${pct % 1 === 0 ? pct.toFixed(0) : pct.toFixed(1)}%`;
}

export function formatTargetRule(
  mode: NumericTargetMode | null,
  value: number | null,
  unit: string | null
): string {
  if (!mode || value === null) return "";
  const u = unit ? ` ${unit}` : "";
  if (mode === "min") return `≥ ${value}${u}`;
  if (mode === "max") return `≤ ${value}${u}`;
  return `Đích ${value}${u}`;
}

export function formatDistanceToTarget(
  distance: number | null,
  unit: string | null
): string {
  if (distance === null || distance === undefined) {
    return "Chưa ghi số";
  }
  if (distance === 0) {
    return "Đã đạt đích!";
  }
  const formatted = distance % 1 === 0 ? distance.toFixed(0) : distance.toFixed(2).replace(/0$/, "");
  return `Còn cách đích ${formatted}${unit ? ` ${unit}` : ""}`;
}

export function formatScheduleLabel(
  scheduleType: HabitScheduleType,
  weekdays: number[] | null,
  intervalDays: number | null
): string {
  if (scheduleType === "daily") return "Hằng ngày";
  if (scheduleType === "weekly_days") {
    if (!weekdays || weekdays.length === 0) return "Theo thứ";
    const labels = weekdays
      .map((d) => WEEKDAY_OPTIONS.find((opt) => opt.value === d)?.short ?? "")
      .filter(Boolean);
    return labels.join(", ");
  }
  return intervalDays ? `Mỗi ${intervalDays} ngày` : "Chu kỳ ngày";
}
