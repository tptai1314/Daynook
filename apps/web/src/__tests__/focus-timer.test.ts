import { describe, expect, it } from "vitest";

import {
  clampAlarmVolume,
  clampBreakMinutes,
  clampFocusMinutes,
  classifyForestStageClient,
  computeElapsedFocusSeconds,
  computeRemainingSeconds,
  formatCountdown,
  getNextStageProgressPct,
  isPartialSessionCredited,
  MAX_ALARM_DURATION_MS,
  POMODORO_PRESETS,
  shouldAutoStopAlarm,
} from "@/domain/focus";

describe("Pomodoro timer & Daily Forest domain helpers", () => {
  it("computes drift-free wall-clock remaining and elapsed seconds", () => {
    const startMs = 1_700_000_000_000;
    const plannedSec = 25 * 60; // 1500s
    const endMs = startMs + plannedSec * 1000;

    // After 6 minutes 15 seconds (375s) — even if tab slept during that time
    const nowMs = startMs + 375_000;
    const remaining = computeRemainingSeconds(endMs, nowMs);
    expect(remaining).toBe(1125);
    expect(formatCountdown(remaining)).toBe("18:45");
    expect(computeElapsedFocusSeconds(plannedSec, remaining)).toBe(375);

    // Past end time clamps cleanly to 0
    expect(computeRemainingSeconds(endMs, endMs + 10_000)).toBe(0);
    expect(computeElapsedFocusSeconds(plannedSec, 0)).toBe(1500);
  });

  it("exposes 3 standard presets and clamps custom +/- duration and volume bounds", () => {
    expect(POMODORO_PRESETS.map((p) => `${p.focusMinutes}/${p.breakMinutes}`)).toEqual([
      "25/5",
      "50/10",
      "90/20",
    ]);

    expect(clampFocusMinutes(2)).toBe(5);
    expect(clampFocusMinutes(250)).toBe(180);
    expect(clampFocusMinutes(45)).toBe(45);

    expect(clampBreakMinutes(0)).toBe(1);
    expect(clampBreakMinutes(90)).toBe(60);

    expect(clampAlarmVolume(-10)).toBe(0);
    expect(clampAlarmVolume(150)).toBe(100);
  });

  it("enforces the 5-minute (300s) partial credit guard and 2-minute alarm auto-stop cap", () => {
    expect(isPartialSessionCredited(0)).toBe(false);
    expect(isPartialSessionCredited(240)).toBe(false); // 4 minutes -> discarded
    expect(isPartialSessionCredited(299)).toBe(false);
    expect(isPartialSessionCredited(300)).toBe(true); // 5 minutes -> credited
    expect(isPartialSessionCredited(360)).toBe(true); // 6 minutes -> credited

    const alarmStart = 1_700_000_000_000;
    expect(shouldAutoStopAlarm(alarmStart, alarmStart + MAX_ALARM_DURATION_MS - 1)).toBe(false);
    expect(shouldAutoStopAlarm(alarmStart, alarmStart + MAX_ALARM_DURATION_MS)).toBe(true);
    expect(shouldAutoStopAlarm(alarmStart, alarmStart + MAX_ALARM_DURATION_MS + 5000)).toBe(true);
  });

  it("classifies all 5 daily Forest stages and computes progress to next stage", () => {
    expect(classifyForestStageClient(0)).toBe("seed");
    expect(classifyForestStageClient(24)).toBe("seed");
    expect(classifyForestStageClient(25)).toBe("sprout");
    expect(classifyForestStageClient(60)).toBe("bloom");
    expect(classifyForestStageClient(120)).toBe("fruit");
    expect(classifyForestStageClient(240)).toBe("forest");

    const seedProg = getNextStageProgressPct(15);
    expect(seedProg.remainingToNext).toBe(10);
    expect(seedProg.nextStageName).toBe("Nảy mầm");
    expect(seedProg.pct).toBe(60);

    const forestProg = getNextStageProgressPct(260);
    expect(forestProg.pct).toBe(100);
    expect(forestProg.remainingToNext).toBeNull();
  });
});
