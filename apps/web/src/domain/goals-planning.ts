import { z } from "zod";

import { getLocalDateIso, isoDateSchema } from "@/domain/task";
import type { GoalDetail } from "@/repository/api-client";

export const MAX_LIFE_AREA_NAME_LEN = 60;
export const MAX_GOAL_TITLE_LEN = 200;
export const MAX_GOAL_DESCRIPTION_LEN = 2_000;
export const MAX_STEPS_PER_GOAL = 30;
export const MAX_WEEKLY_NOTE_LEN = 5_000;
export const MAX_WEEKLY_DAY_NOTE_LEN = 1_000;
export const MAX_YEARLY_KEYWORD_LEN = 120;
export const MAX_YEARLY_VISION_LEN = 5_000;
export const MAX_MONTH_ITEM_TITLE_LEN = 200;

export const createLifeAreaSchema = z.object({
  name: z
    .string()
    .trim()
    .min(1, "Tên lĩnh vực không được để trống")
    .max(MAX_LIFE_AREA_NAME_LEN, "Tên lĩnh vực không được vượt quá 60 ký tự"),
  color_token: z.string().trim().min(1, "Vui lòng chọn màu sắc"),
  icon: z.string().trim().min(1, "Vui lòng chọn biểu tượng"),
});

export const createGoalSchema = z
  .object({
    life_area_id: z.string().uuid("Vui lòng chọn lĩnh vực hợp lệ"),
    title: z
      .string()
      .trim()
      .min(1, "Tiêu đề mục tiêu không được để trống")
      .max(MAX_GOAL_TITLE_LEN, "Tiêu đề mục tiêu không được vượt quá 200 ký tự"),
    description: z
      .string()
      .max(
        MAX_GOAL_DESCRIPTION_LEN,
        "Mô tả mục tiêu không được vượt quá 2.000 ký tự"
      )
      .optional()
      .default(""),
    start_date: isoDateSchema,
    due_date: isoDateSchema,
  })
  .refine((val) => val.due_date >= val.start_date, {
    path: ["due_date"],
    message: "Ngày hạn hoàn thành phải lớn hơn hoặc bằng ngày bắt đầu",
  });

export const createGoalStepSchema = z.object({
  title: z
    .string()
    .trim()
    .min(1, "Tiêu đề bước thực hiện không được để trống")
    .max(MAX_GOAL_TITLE_LEN, "Tiêu đề bước không được vượt quá 200 ký tự"),
  due_date: isoDateSchema.nullable().optional(),
});

export const weeklyNoteSchema = z.object({
  weekly_note: z
    .string()
    .max(MAX_WEEKLY_NOTE_LEN, "Ghi chú tuần không được vượt quá 5.000 ký tự"),
});

export const weeklyDayNoteSchema = z.object({
  content: z
    .string()
    .max(
      MAX_WEEKLY_DAY_NOTE_LEN,
      "Ghi chú ngày trong Kế hoạch tuần không được vượt quá 1.000 ký tự"
    ),
});

export const yearlyMetadataSchema = z.object({
  keyword_of_year: z
    .string()
    .max(
      MAX_YEARLY_KEYWORD_LEN,
      "Từ khóa của năm không được vượt quá 120 ký tự"
    ),
  vision: z
    .string()
    .max(MAX_YEARLY_VISION_LEN, "Tầm nhìn năm không được vượt quá 5.000 ký tự"),
});

export const createYearlyMonthItemSchema = z.object({
  title: z
    .string()
    .trim()
    .min(1, "Tiêu đề đầu mục không được để trống")
    .max(
      MAX_MONTH_ITEM_TITLE_LEN,
      "Tiêu đề đầu mục không được vượt quá 200 ký tự"
    ),
  priority: z.enum(["high", "medium", "normal"]).default("normal"),
});

/**
 * Returns the ISO Monday (`YYYY-MM-DD`) of the week containing `isoDate` (week starts Monday).
 */
export function getMondayOfWeek(isoDate: string): string {
  const [y, m, d] = isoDate.split("-").map(Number);
  const dt = new Date(y ?? 2026, (m ?? 1) - 1, d ?? 1);
  const jsDay = dt.getDay(); // 0 = Sun, 1 = Mon .. 6 = Sat
  const diffToMonday = jsDay === 0 ? -6 : 1 - jsDay;
  dt.setDate(dt.getDate() + diffToMonday);
  return getLocalDateIso(dt);
}

export function formatShortDayVi(isoDate: string): {
  weekday: string;
  dayMonth: string;
} {
  const [y, m, d] = isoDate.split("-").map(Number);
  const dt = new Date(y ?? 2026, (m ?? 1) - 1, d ?? 1);
  const names = ["CN", "Thứ 2", "Thứ 3", "Thứ 4", "Thứ 5", "Thứ 6", "Thứ 7"];
  return {
    weekday: names[dt.getDay()] ?? "",
    dayMonth: `${String(d ?? 1).padStart(2, "0")}/${String(m ?? 1).padStart(2, "0")}`,
  };
}

export type GoalHealthTone = "completed" | "overdue" | "behind" | "on-track";

export function getGoalHealthTone(goal: GoalDetail): GoalHealthTone {
  if (goal.status === "completed") return "completed";
  if (goal.is_overdue) return "overdue";
  if (goal.is_behind_schedule) return "behind";
  return "on-track";
}

export function getGoalHealthLabel(tone: GoalHealthTone): string {
  switch (tone) {
    case "completed":
      return "Đã hoàn thành";
    case "overdue":
      return "Quá hạn";
    case "behind":
      return "Chậm tiến độ";
    case "on-track":
      return "Đúng nhịp";
  }
}

export const LIFE_AREA_COLORS = [
  { token: "emerald", label: "Xanh ngọc", hex: "#10b981" },
  { token: "amber", label: "Hổ phách", hex: "#f59e0b" },
  { token: "blue", label: "Xanh dương", hex: "#3b82f6" },
  { token: "violet", label: "Tím oải hương", hex: "#8b5cf6" },
  { token: "rose", label: "Hồng đào", hex: "#f43f5e" },
  { token: "teal", label: "Xanh cổ vịt", hex: "#14b8a6" },
] as const;

export function getLifeAreaColorHex(token: string): string {
  return (
    LIFE_AREA_COLORS.find((c) => c.token === token)?.hex ??
    "var(--accent-primary)"
  );
}
