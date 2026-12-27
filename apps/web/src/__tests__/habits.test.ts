import { describe, expect, it } from "vitest";

import {
  buildHabitUndoPayload,
  createHabitSchema,
  formatDistanceToTarget,
  formatFairPct,
  getVisibleHabitDates,
  splitMonthIntoMondayWeeks,
} from "@/domain/habits";

describe("Habit Tracker domain validation & helpers", () => {
  it("validates Tick and Numeric habit creation schemas", () => {
    const validTick = createHabitSchema.safeParse({
      name: "Đọc sách 20 phút",
      habit_type: "tick",
      schedule_type: "weekly_days",
      schedule_weekdays: [1, 3, 5],
      start_date: "2026-12-01",
    });
    expect(validTick.success).toBe(true);

    const invalidEmptyWeekdays = createHabitSchema.safeParse({
      name: "Tập gym",
      habit_type: "tick",
      schedule_type: "weekly_days",
      schedule_weekdays: [],
      start_date: "2026-12-01",
    });
    expect(invalidEmptyWeekdays.success).toBe(false);

    const invalidNumericMissingTarget = createHabitSchema.safeParse({
      name: "Cân nặng",
      habit_type: "numeric",
      schedule_type: "daily",
      start_date: "2026-12-01",
      unit: "kg",
    });
    expect(invalidNumericMissingTarget.success).toBe(false);

    const validNumericExact = createHabitSchema.safeParse({
      name: "Cân nặng",
      habit_type: "numeric",
      schedule_type: "every_n_days",
      schedule_interval_days: 3,
      start_date: "2026-12-01",
      unit: "kg",
      target_mode: "exact",
      target_value: 65,
    });
    expect(validNumericExact.success).toBe(true);
  });

  it("slices 1-month Desktop/Tablet vs Monday-aligned 1-week Mobile windows", () => {
    const desktopWindow = getVisibleHabitDates("2026-12", false);
    expect(desktopWindow.dates).toHaveLength(31);
    expect(desktopWindow.dates[0]?.date).toBe("2026-12-01");
    expect(desktopWindow.dates[30]?.date).toBe("2026-12-31");
    expect(desktopWindow.totalWeeks).toBe(1);

    const weeks = splitMonthIntoMondayWeeks("2026-12");
    // Dec 2026 starts on Tue Dec 1 (Week 1: Dec 1–6 = 6 days), then 4 weeks starting Mondays (7, 14, 21, 28)
    expect(weeks).toHaveLength(5);
    expect(weeks[0]?.[0]?.date).toBe("2026-12-01");
    expect(weeks[0]?.[weeks[0].length - 1]?.date).toBe("2026-12-06");
    expect(weeks[1]?.[0]?.date).toBe("2026-12-07");
    expect(weeks[1]?.[0]?.isoWeekday).toBe(1);

    // Anchor date Dec 16 should automatically select Week 3 (Dec 14..20)
    const mobileAnchored = getVisibleHabitDates("2026-12", true, undefined, "2026-12-16");
    expect(mobileAnchored.weekIndex).toBe(2);
    expect(mobileAnchored.dates).toHaveLength(7);
    expect(mobileAnchored.dates[0]?.date).toBe("2026-12-14");
    expect(mobileAnchored.dates[6]?.date).toBe("2026-12-20");
  });

  it("builds exact Bulk Check Undo restoration payload from cell snapshots", () => {
    const snapshots = [
      {
        habit_id: "habit-1",
        log_date: "2026-12-15",
        previous_is_checked: null,
        previous_numeric_value: null,
      },
      {
        habit_id: "habit-2",
        log_date: "2026-12-15",
        previous_is_checked: false,
        previous_numeric_value: null,
      },
    ];

    const undoEntries = buildHabitUndoPayload(snapshots);
    expect(undoEntries).toEqual([
      {
        habit_id: "habit-1",
        log_date: "2026-12-15",
        is_checked: null,
        numeric_value: null,
      },
      {
        habit_id: "habit-2",
        log_date: "2026-12-15",
        is_checked: false,
        numeric_value: null,
      },
    ]);
  });

  it("formats Fair % null safety and distance-to-target text cleanly", () => {
    expect(formatFairPct(null)).toBe("—");
    expect(formatFairPct(100)).toBe("100%");
    expect(formatFairPct(66.7)).toBe("66.7%");

    expect(formatDistanceToTarget(null, "kg")).toBe("Chưa ghi số");
    expect(formatDistanceToTarget(0, "kg")).toBe("Đã đạt đích!");
    expect(formatDistanceToTarget(2.4, "kg")).toBe("Còn cách đích 2.4 kg");
  });
});
