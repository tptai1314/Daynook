import type { ForestStage } from "@/repository/api-client";

export interface PomodoroPreset {
  id: "25_5" | "50_10" | "90_20";
  label: string;
  description: string;
  focusMinutes: number;
  breakMinutes: number;
}

export const POMODORO_PRESETS: readonly PomodoroPreset[] = [
  {
    id: "25_5",
    label: "25 / 5",
    description: "Nhịp tiêu chuẩn dễ bắt đầu",
    focusMinutes: 25,
    breakMinutes: 5,
  },
  {
    id: "50_10",
    label: "50 / 10",
    description: "Tập trung sâu cho đầu việc lớn",
    focusMinutes: 50,
    breakMinutes: 10,
  },
  {
    id: "90_20",
    label: "90 / 20",
    description: "Chu kỳ siêu tập trung 1,5 giờ",
    focusMinutes: 90,
    breakMinutes: 20,
  },
] as const;

export const MIN_FOCUS_MINUTES = 5;
export const MAX_FOCUS_MINUTES = 180;
export const MIN_BREAK_MINUTES = 1;
export const MAX_BREAK_MINUTES = 60;
export const MIN_CREDITED_SECONDS = 300; // >= 5 minutes credit rule
export const MAX_ALARM_DURATION_MS = 120_000; // 2-minute auto-repeat cap

export function clampFocusMinutes(minutes: number): number {
  if (!Number.isFinite(minutes)) return 25;
  return Math.max(MIN_FOCUS_MINUTES, Math.min(MAX_FOCUS_MINUTES, Math.round(minutes)));
}

export function clampBreakMinutes(minutes: number): number {
  if (!Number.isFinite(minutes)) return 5;
  return Math.max(MIN_BREAK_MINUTES, Math.min(MAX_BREAK_MINUTES, Math.round(minutes)));
}

export function clampAlarmVolume(volume: number): number {
  if (!Number.isFinite(volume)) return 70;
  return Math.max(0, Math.min(100, Math.round(volume)));
}

/**
 * Wall-clock remaining seconds calculation so the timer stays completely drift-free
 * across route transitions and background browser tab throttling.
 */
export function computeRemainingSeconds(endEpochMs: number, nowEpochMs: number): number {
  return Math.max(0, Math.ceil((endEpochMs - nowEpochMs) / 1000));
}

/**
 * Wall-clock elapsed focused seconds based on planned duration minus remaining time.
 */
export function computeElapsedFocusSeconds(
  plannedSeconds: number,
  remainingSeconds: number
): number {
  return Math.max(0, Math.min(plannedSeconds, plannedSeconds - remainingSeconds));
}

/**
 * Checks whether a stopped-early session meets the >= 5-minute (300s) credit threshold.
 */
export function isPartialSessionCredited(actualSeconds: number): boolean {
  return actualSeconds >= MIN_CREDITED_SECONDS;
}

/**
 * Enforces the 2-minute maximum auto-repeat cap on the end-of-session alarm.
 */
export function shouldAutoStopAlarm(alarmStartedMs: number, nowEpochMs: number): boolean {
  return nowEpochMs - alarmStartedMs >= MAX_ALARM_DURATION_MS;
}

export function formatCountdown(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const mins = Math.floor(safe / 60);
  const secs = safe % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}

export function formatFocusMinutesLabel(totalMinutes: number): string {
  const safe = Math.max(0, Math.floor(totalMinutes));
  if (safe < 60) {
    return `${safe} phút`;
  }
  const h = Math.floor(safe / 60);
  const m = safe % 60;
  return m === 0 ? `${h} giờ` : `${h}g ${m}p`;
}

export interface ForestStageInfo {
  stage: ForestStage;
  name: string;
  rangeLabel: string;
  minMinutes: number;
  nextThresholdMinutes: number | null;
  caption: string;
}

const SEED_STAGE_INFO: ForestStageInfo = {
  stage: "seed",
  name: "Hạt giống",
  rangeLabel: "< 25 phút",
  minMinutes: 0,
  nextThresholdMinutes: 25,
  caption: "Hoàn thành ít nhất 25 phút hôm nay để hạt giống nảy mầm.",
};

export const FOREST_STAGES: readonly ForestStageInfo[] = [
  SEED_STAGE_INFO,
  {
    stage: "sprout",
    name: "Nảy mầm",
    rangeLabel: "25 – 59 phút",
    minMinutes: 25,
    nextThresholdMinutes: 60,
    caption: "Chồi non đã nhú! Đạt 60 phút để cây ra hoa rực rỡ.",
  },
  {
    stage: "bloom",
    name: "Ra hoa",
    rangeLabel: "1 – 2 giờ",
    minMinutes: 60,
    nextThresholdMinutes: 120,
    caption: "Cây đang bung nở! Chạm mốc 2 giờ để bắt đầu kết trái.",
  },
  {
    stage: "fruit",
    name: "Kết trái",
    rangeLabel: "2 – 4 giờ",
    minMinutes: 120,
    nextThresholdMinutes: 240,
    caption: "Thành quả trĩu cành! Đạt 4 giờ để tạo nên cả khu rừng xanh.",
  },
  {
    stage: "forest",
    name: "Khu rừng",
    rangeLabel: "≥ 4 giờ",
    minMinutes: 240,
    nextThresholdMinutes: null,
    caption: "Tuyệt đỉnh tập trung! Hôm nay bạn đã trồng được cả một khu rừng.",
  },
] as const;

export function classifyForestStageClient(totalMinutes: number): ForestStage {
  if (totalMinutes < 25) return "seed";
  if (totalMinutes < 60) return "sprout";
  if (totalMinutes < 120) return "bloom";
  if (totalMinutes < 240) return "fruit";
  return "forest";
}

export function getForestStageInfo(stage: ForestStage): ForestStageInfo {
  return FOREST_STAGES.find((s) => s.stage === stage) ?? SEED_STAGE_INFO;
}

export function getNextStageProgressPct(totalMinutes: number): {
  pct: number;
  remainingToNext: number | null;
  nextStageName: string | null;
} {
  const stage = classifyForestStageClient(totalMinutes);
  const idx = FOREST_STAGES.findIndex((s) => s.stage === stage);
  const current = FOREST_STAGES[idx] ?? SEED_STAGE_INFO;
  const next = idx >= 0 && idx + 1 < FOREST_STAGES.length ? FOREST_STAGES[idx + 1] : null;

  if (!next || current.nextThresholdMinutes === null) {
    return { pct: 100, remainingToNext: null, nextStageName: null };
  }

  const span = current.nextThresholdMinutes - current.minMinutes;
  const progressed = Math.max(0, totalMinutes - current.minMinutes);
  const pct = Math.min(100, Math.round((progressed / span) * 100));
  const remainingToNext = Math.max(0, current.nextThresholdMinutes - totalMinutes);

  return {
    pct,
    remainingToNext,
    nextStageName: next.name,
  };
}
