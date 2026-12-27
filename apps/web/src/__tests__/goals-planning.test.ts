import { describe, expect, it } from "vitest";

import {
  createGoalSchema,
  createGoalStepSchema,
  createLifeAreaSchema,
  createYearlyMonthItemSchema,
  getGoalHealthLabel,
  getGoalHealthTone,
  getMondayOfWeek,
  MAX_WEEKLY_DAY_NOTE_LEN,
  weeklyDayNoteSchema,
  yearlyMetadataSchema,
} from "@/domain/goals-planning";
import type { GoalDetail } from "@/repository/api-client";

function makeGoal(overrides: Partial<GoalDetail> = {}): GoalDetail {
  return {
    id: "11111111-1111-4111-8111-111111111111",
    life_area_id: "22222222-2222-4222-8222-222222222222",
    title: "Mục tiêu mẫu",
    description: "",
    start_date: "2026-12-01",
    due_date: "2026-12-31",
    status: "active",
    progress_pct: 50,
    elapsed_time_pct: 40,
    is_behind_schedule: false,
    is_overdue: false,
    steps: [],
    daily_effort_28d: [],
    ...overrides,
  };
}

describe("Goals & Planning Zod schemas", () => {
  it("validates goal date range (due_date >= start_date) and rejects invalid ranges", () => {
    const valid = createGoalSchema.safeParse({
      life_area_id: "22222222-2222-4222-8222-222222222222",
      title: "Hoàn thành chứng chỉ",
      description: "Lộ trình 2 tháng",
      start_date: "2026-12-01",
      due_date: "2027-01-31",
    });
    expect(valid.success).toBe(true);

    const invalidDateRange = createGoalSchema.safeParse({
      life_area_id: "22222222-2222-4222-8222-222222222222",
      title: "Hạn ngược",
      start_date: "2026-12-20",
      due_date: "2026-12-10",
    });
    expect(invalidDateRange.success).toBe(false);
    if (!invalidDateRange.success) {
      expect(invalidDateRange.error.flatten().fieldErrors.due_date).toBeDefined();
    }
  });

  it("enforces strictly <= 1,000 characters on Weekly Plan daily notes", () => {
    expect(
      weeklyDayNoteSchema.safeParse({
        content: "x".repeat(MAX_WEEKLY_DAY_NOTE_LEN),
      }).success
    ).toBe(true);

    expect(
      weeklyDayNoteSchema.safeParse({
        content: "x".repeat(MAX_WEEKLY_DAY_NOTE_LEN + 1),
      }).success
    ).toBe(false);
  });

  it("validates custom life area, goal step, yearly metadata, and monthly item schemas", () => {
    expect(
      createLifeAreaSchema.safeParse({
        name: "Sáng tạo",
        color_token: "violet",
        icon: "sparkles",
      }).success
    ).toBe(true);

    expect(
      createGoalStepSchema.safeParse({
        title: "   ",
      }).success
    ).toBe(false);

    expect(
      yearlyMetadataSchema.safeParse({
        keyword_of_year: "a".repeat(121),
        vision: "Tầm nhìn tốt",
      }).success
    ).toBe(false);

    expect(
      createYearlyMonthItemSchema.safeParse({
        title: "Tổng kết quý 1",
        priority: "high",
      }).success
    ).toBe(true);
  });
});

describe("ISO Monday calculation & Goal health status helpers", () => {
  it("normalizes Sunday and mid-week dates to the ISO Monday starting the week", () => {
    // 2026-12-27 is Sunday -> Monday is 2026-12-21
    expect(getMondayOfWeek("2026-12-27")).toBe("2026-12-21");
    // 2026-12-23 is Wednesday -> Monday is 2026-12-21
    expect(getMondayOfWeek("2026-12-23")).toBe("2026-12-21");
    // 2026-12-21 is Monday -> stays 2026-12-21
    expect(getMondayOfWeek("2026-12-21")).toBe("2026-12-21");
  });

  it("maps overdue, behind-schedule (orange), completed, and on-track states accurately", () => {
    expect(getGoalHealthTone(makeGoal({ is_overdue: true, is_behind_schedule: true }))).toBe("overdue");
    expect(getGoalHealthLabel("overdue")).toBe("Quá hạn");

    expect(getGoalHealthTone(makeGoal({ is_behind_schedule: true }))).toBe("behind");
    expect(getGoalHealthLabel("behind")).toBe("Chậm tiến độ");

    expect(getGoalHealthTone(makeGoal({ status: "completed", is_overdue: false }))).toBe("completed");
    expect(getGoalHealthTone(makeGoal())).toBe("on-track");
  });
});
