"use client";

import React, { useCallback, useEffect, useState } from "react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import {
  Bell,
  Clock,
  Coffee,
  Flame,
  Link2,
  Minus,
  Pause,
  Play,
  Plus,
  RotateCcw,
  Square,
  Timer,
  Volume2,
  X,
} from "lucide-react";

import {
  formatCountdown,
  formatFocusMinutesLabel,
  getForestStageInfo,
  MIN_CREDITED_SECONDS,
  POMODORO_PRESETS,
} from "@/domain/focus";
import {
  getCycleStorageKey,
  getTreeSpecies,
  MAX_WATERING_COUNT,
  type GrowthCycle,
  type TreeRenderMode,
  type TreeSpeciesId,
} from "@/domain/forest";
import { getLocalDateIso } from "@/domain/task";
import { ForestDisplay } from "@/presentation/focus/ForestDisplay";
import { ForestHistoryGarden } from "@/presentation/focus/ForestHistoryGarden";
import {
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import {
  apiClient,
  type FocusChartPoint,
  type FocusStatsRange,
  type FocusStatsResponse,
  type GoalDetail,
  type Task,
} from "@/repository/api-client";
import {
  usePomodoro,
  type LinkedFocusTarget,
} from "@/service/pomodoro-context";

const RANGE_OPTIONS: { value: FocusStatsRange; label: string }[] = [
  { value: "7d", label: "7 ngày" },
  { value: "30d", label: "30 ngày" },
  { value: "12m", label: "12 tháng" },
];

const FOREST_PREFS_KEY = "daynook.forest.prefs.v1";

interface ForestLocalPrefs {
  cycle: GrowthCycle;
  speciesId: TreeSpeciesId;
  renderMode: TreeRenderMode;
  wateringsByCycle: Record<string, number>;
}

const DEFAULT_FOREST_PREFS: ForestLocalPrefs = {
  cycle: "day",
  speciesId: "apple",
  renderMode: "2d",
  wateringsByCycle: {},
};

export default function FocusPage() {
  const pomodoro = usePomodoro();
  const todayIso = getLocalDateIso();

  const [range, setRange] = useState<FocusStatsRange>("7d");
  const [stats, setStats] = useState<FocusStatsResponse | null>(null);
  const [historyDays30, setHistoryDays30] = useState<FocusChartPoint[]>([]);
  const [todayTasks, setTodayTasks] = useState<Task[]>([]);
  const [activeGoals, setActiveGoals] = useState<GoalDetail[]>([]);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  const [forestPrefs, setForestPrefs] = useState<ForestLocalPrefs>(
    DEFAULT_FOREST_PREFS
  );

  // Hydrate persisted forest choices (cycle, species, 2D/3D, waterings)
  useEffect(() => {
    if (typeof window === "undefined") return;
    try {
      const raw = window.localStorage.getItem(FOREST_PREFS_KEY);
      if (!raw) return;
      const parsed = JSON.parse(raw) as Partial<ForestLocalPrefs>;
      setForestPrefs({
        cycle:
          parsed.cycle === "week" || parsed.cycle === "month"
            ? parsed.cycle
            : "day",
        speciesId: parsed.speciesId ?? "apple",
        renderMode: parsed.renderMode === "3d" ? "3d" : "2d",
        wateringsByCycle: parsed.wateringsByCycle ?? {},
      });
    } catch {
      // ignore invalid storage
    }
  }, []);

  function updateForestPrefs(
    updater: (prev: ForestLocalPrefs) => ForestLocalPrefs
  ) {
    setForestPrefs((prev) => {
      const next = updater(prev);
      if (typeof window !== "undefined") {
        try {
          window.localStorage.setItem(FOREST_PREFS_KEY, JSON.stringify(next));
        } catch {
          // ignore storage error
        }
      }
      return next;
    });
  }

  const loadFocusData = useCallback(
    async (selectedRange: FocusStatsRange) => {
      setIsLoading(true);
      setError(null);
      const tz =
        typeof Intl !== "undefined"
          ? Intl.DateTimeFormat().resolvedOptions().timeZone
          : undefined;
      try {
        const [statsRes, stats30Res, todayRes, goalsRes] = await Promise.all([
          apiClient.focus.getStats(selectedRange, todayIso, tz),
          selectedRange === "30d"
            ? Promise.resolve(null)
            : apiClient.focus.getStats("30d", todayIso, tz),
          apiClient.today.getView(todayIso),
          apiClient.goals.listGoals(todayIso),
        ]);
        setStats(statsRes);
        setHistoryDays30(
          (stats30Res ?? statsRes).chart_series.slice(-30)
        );
        setTodayTasks(todayRes.tasks.filter((t) => !t.is_completed));
        setActiveGoals(goalsRes.filter((g) => g.status === "active"));
      } catch (err) {
        setError(
          err instanceof Error
            ? err.message
            : "Không thể tải dữ liệu Tập trung sâu."
        );
      } finally {
        setIsLoading(false);
      }
    },
    [todayIso]
  );

  useEffect(() => {
    void loadFocusData(range);
  }, [range, loadFocusData, pomodoro.lastRecordedVersion]);

  function handleSelectTarget(rawValue: string) {
    if (!rawValue) {
      pomodoro.setLinkedTarget(null);
      return;
    }
    const [kind, id] = rawValue.split("::");
    if (kind === "task") {
      const task = todayTasks.find((t) => t.id === id);
      if (task) {
        const next: LinkedFocusTarget = { kind: "task", id: task.id, title: task.title };
        pomodoro.setLinkedTarget(next);
      }
    } else if (kind === "goal") {
      const goal = activeGoals.find((g) => g.id === id);
      if (goal) {
        const next: LinkedFocusTarget = { kind: "goal", id: goal.id, title: goal.title };
        pomodoro.setLinkedTarget(next);
      }
    }
  }

  const selectedBindingValue = pomodoro.linkedTarget
    ? `${pomodoro.linkedTarget.kind}::${pomodoro.linkedTarget.id}`
    : "";

  const progressRatio =
    pomodoro.plannedSeconds > 0
      ? Math.min(
          100,
          Math.max(
            0,
            Math.round(
              ((pomodoro.plannedSeconds - pomodoro.remainingSeconds) /
                pomodoro.plannedSeconds) *
                100
            )
          )
        )
      : 0;

  const selectedSpecies = getTreeSpecies(forestPrefs.speciesId);
  const todayMinutes =
    stats?.today_total_minutes ??
    pomodoro.lastRecordedResult?.today_total_minutes ??
    0;
  const weekMinutes = historyDays30
    .slice(-7)
    .reduce((sum, pt) => sum + pt.minutes, 0);
  const monthMinutes = historyDays30.reduce((sum, pt) => sum + pt.minutes, 0);
  const activeCycleMinutes =
    forestPrefs.cycle === "day"
      ? todayMinutes
      : forestPrefs.cycle === "week"
        ? Math.max(weekMinutes, todayMinutes)
        : Math.max(monthMinutes, todayMinutes);

  const activeCycleKey = getCycleStorageKey(forestPrefs.cycle, todayIso);
  const activeWateringCount = forestPrefs.wateringsByCycle[activeCycleKey] ?? 0;

  function handleWaterTree() {
    updateForestPrefs((prev) => {
      const current = prev.wateringsByCycle[activeCycleKey] ?? 0;
      if (current >= MAX_WATERING_COUNT) return prev;
      return {
        ...prev,
        wateringsByCycle: {
          ...prev.wateringsByCycle,
          [activeCycleKey]: current + 1,
        },
      };
    });
  }

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-[var(--text-primary)]">
            Tập trung sâu (Pomodoro)
          </h1>
          <p className="text-sm text-[var(--text-secondary)]">
            Gắn đầu việc hoặc mục tiêu, giữ nhịp chạy nền xuyên màn hình và nuôi Khu rừng mỗi ngày.
          </p>
        </div>
      </header>

      {pomodoro.noticeMessage && (
        <div
          role="status"
          className="flex items-center justify-between gap-2 rounded-2xl border border-[var(--accent-primary)]/30 bg-[var(--accent-soft)] px-4 py-3 text-xs font-medium text-[var(--accent-primary)]"
        >
          <span>{pomodoro.noticeMessage}</span>
          <button
            type="button"
            aria-label="Đóng thông báo"
            onClick={pomodoro.clearNotice}
            className="rounded p-0.5 hover:bg-black/5"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      )}

      {/* Top Row: Pomodoro Timer + Daily 5-stage Forest */}
      <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
        {/* Pomodoro Controller Card */}
        <section className="dn-card flex flex-col justify-between p-6 lg:col-span-7">
          {/* Mode tabs & Presets */}
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="inline-flex rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-1 text-xs">
              <button
                type="button"
                disabled={pomodoro.runStatus === "running"}
                onClick={() => pomodoro.switchPhase("focus")}
                className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-semibold transition ${
                  pomodoro.phase === "focus"
                    ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                    : "text-[var(--text-secondary)]"
                }`}
              >
                <Timer className="h-3.5 w-3.5" />
                Tập trung ({pomodoro.focusMinutes}p)
              </button>
              <button
                type="button"
                disabled={pomodoro.runStatus === "running"}
                onClick={() => pomodoro.switchPhase("break")}
                className={`inline-flex items-center gap-1.5 rounded-lg px-3 py-1.5 font-semibold transition ${
                  pomodoro.phase === "break"
                    ? "bg-[var(--bg-surface)] text-[var(--warning)] shadow-xs"
                    : "text-[var(--text-secondary)]"
                }`}
              >
                <Coffee className="h-3.5 w-3.5" />
                Nghỉ ngơi ({pomodoro.breakMinutes}p)
              </button>
            </div>

            {/* 3 Built-in Presets */}
            <div className="flex flex-wrap items-center gap-1.5">
              {POMODORO_PRESETS.map((preset) => {
                const active =
                  pomodoro.focusMinutes === preset.focusMinutes &&
                  pomodoro.breakMinutes === preset.breakMinutes;
                return (
                  <button
                    key={preset.id}
                    type="button"
                    disabled={pomodoro.runStatus === "running"}
                    onClick={() => pomodoro.selectPreset(preset)}
                    title={preset.description}
                    className={`rounded-lg border px-2.5 py-1 text-xs font-semibold transition disabled:opacity-50 ${
                      active
                        ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                        : "border-[var(--border-subtle)] text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    }`}
                  >
                    {preset.label}
                  </button>
                );
              })}
            </div>
          </div>

          {/* Countdown Display & Custom +/- Controls */}
          <div className="my-6 flex flex-col items-center">
            <div className="text-6xl font-bold tracking-tight text-[var(--text-primary)] tabular-nums sm:text-7xl">
              {formatCountdown(pomodoro.remainingSeconds)}
            </div>

            <div className="mt-3 h-2 w-full max-w-sm overflow-hidden rounded-full bg-[var(--bg-muted)]">
              <div
                className="h-full rounded-full bg-[var(--accent-primary)] transition-all duration-500"
                style={{ width: `${progressRatio}%` }}
              />
            </div>

            {/* Custom +/- duration adjusters when idle */}
            {pomodoro.runStatus === "idle" && (
              <div className="mt-4 flex flex-wrap items-center justify-center gap-4 text-xs text-[var(--text-secondary)]">
                <div className="flex items-center gap-1.5">
                  <span>Tập trung:</span>
                  <button
                    type="button"
                    aria-label="Giảm 5 phút tập trung"
                    onClick={() => pomodoro.adjustFocusMinutes(-5)}
                    className="rounded-lg border border-[var(--border-subtle)] p-1 hover:bg-[var(--bg-muted)]"
                  >
                    <Minus className="h-3.5 w-3.5" />
                  </button>
                  <span className="w-12 text-center font-bold text-[var(--text-primary)] tabular-nums">
                    {pomodoro.focusMinutes}p
                  </span>
                  <button
                    type="button"
                    aria-label="Tăng 5 phút tập trung"
                    onClick={() => pomodoro.adjustFocusMinutes(5)}
                    className="rounded-lg border border-[var(--border-subtle)] p-1 hover:bg-[var(--bg-muted)]"
                  >
                    <Plus className="h-3.5 w-3.5" />
                  </button>
                </div>

                <div className="flex items-center gap-1.5">
                  <span>Nghỉ:</span>
                  <button
                    type="button"
                    aria-label="Giảm 1 phút nghỉ"
                    onClick={() => pomodoro.adjustBreakMinutes(-1)}
                    className="rounded-lg border border-[var(--border-subtle)] p-1 hover:bg-[var(--bg-muted)]"
                  >
                    <Minus className="h-3.5 w-3.5" />
                  </button>
                  <span className="w-10 text-center font-bold text-[var(--text-primary)] tabular-nums">
                    {pomodoro.breakMinutes}p
                  </span>
                  <button
                    type="button"
                    aria-label="Tăng 1 phút nghỉ"
                    onClick={() => pomodoro.adjustBreakMinutes(1)}
                    className="rounded-lg border border-[var(--border-subtle)] p-1 hover:bg-[var(--bg-muted)]"
                  >
                    <Plus className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>
            )}

            {/* Early-stop credit indicator while active */}
            {pomodoro.phase === "focus" && pomodoro.runStatus !== "idle" && (
              <p className="mt-3 text-xs text-[var(--text-secondary)]">
                Đã tập trung{" "}
                <span className="font-bold text-[var(--text-primary)] tabular-nums">
                  {Math.floor(pomodoro.elapsedFocusSeconds / 60)}p{" "}
                  {pomodoro.elapsedFocusSeconds % 60}s
                </span>{" "}
                ·{" "}
                {pomodoro.elapsedFocusSeconds >= MIN_CREDITED_SECONDS ? (
                  <span className="font-semibold text-[var(--accent-primary)]">
                    Đủ ≥ 5 phút (dừng sớm vẫn được cộng dồn)
                  </span>
                ) : (
                  <span>Cần tối thiểu 5 phút để ghi nhận nếu dừng sớm</span>
                )}
              </p>
            )}

            {/* Primary Controls */}
            <div className="mt-5 flex flex-wrap items-center justify-center gap-2.5">
              {pomodoro.runStatus === "running" ? (
                <button
                  type="button"
                  onClick={pomodoro.pauseTimer}
                  className="inline-flex items-center gap-2 rounded-xl bg-[var(--accent-primary)] px-6 py-2.5 text-sm font-semibold text-white hover:opacity-90"
                >
                  <Pause className="h-4 w-4" />
                  Tạm dừng
                </button>
              ) : (
                <button
                  type="button"
                  onClick={pomodoro.startTimer}
                  className="inline-flex items-center gap-2 rounded-xl bg-[var(--accent-primary)] px-6 py-2.5 text-sm font-semibold text-white hover:opacity-90"
                >
                  <Play className="h-4 w-4" />
                  {pomodoro.runStatus === "paused" ? "Tiếp tục" : "Bắt đầu phiên"}
                </button>
              )}

              {pomodoro.runStatus !== "idle" && (
                <button
                  type="button"
                  onClick={pomodoro.stopEarly}
                  className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--border-subtle)] px-4 py-2.5 text-sm font-semibold text-[var(--text-primary)] hover:bg-[var(--bg-muted)]"
                >
                  <Square className="h-3.5 w-3.5" />
                  Kết thúc sớm
                </button>
              )}

              <button
                type="button"
                aria-label="Đặt lại đồng hồ"
                onClick={pomodoro.resetTimer}
                className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--border-subtle)] px-3.5 py-2.5 text-sm font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
              >
                <RotateCcw className="h-4 w-4" />
                Đặt lại
              </button>
            </div>
          </div>

          {/* Task/Goal Binding + Alarm Volume */}
          <div className="space-y-3 border-t border-[var(--border-subtle)] pt-4">
            <div className="flex flex-col gap-1.5 sm:flex-row sm:items-center">
              <label
                htmlFor="focus-target-select"
                className="inline-flex shrink-0 items-center gap-1.5 text-xs font-semibold text-[var(--text-secondary)]"
              >
                <Link2 className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
                Gắn công việc / mục tiêu:
              </label>
              <select
                id="focus-target-select"
                value={selectedBindingValue}
                onChange={(e) => handleSelectTarget(e.target.value)}
                className="flex-1 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-1.5 text-xs text-[var(--text-primary)] outline-none focus:border-[var(--accent-primary)]"
              >
                <option value="">— Tập trung tự do (không gắn mục) —</option>
                {todayTasks.length > 0 && (
                  <optgroup label="Đầu việc hôm nay">
                    {todayTasks.map((t) => (
                      <option key={t.id} value={`task::${t.id}`}>
                        [Việc] {t.title}
                      </option>
                    ))}
                  </optgroup>
                )}
                {activeGoals.length > 0 && (
                  <optgroup label="Mục tiêu đang thực hiện">
                    {activeGoals.map((g) => (
                      <option key={g.id} value={`goal::${g.id}`}>
                        [Mục tiêu] {g.title}
                      </option>
                    ))}
                  </optgroup>
                )}
              </select>
            </div>

            <div className="flex flex-wrap items-center justify-between gap-2 text-xs">
              <div className="flex flex-1 items-center gap-2">
                <Volume2 className="h-4 w-4 shrink-0 text-[var(--text-secondary)]" />
                <span className="shrink-0 text-[var(--text-secondary)]">
                  Âm lượng chuông (lặp tối đa 2p):
                </span>
                <input
                  type="range"
                  aria-label="Âm lượng chuông hết giờ"
                  min={0}
                  max={100}
                  value={pomodoro.alarmVolume}
                  onChange={(e) => pomodoro.setAlarmVolume(Number(e.target.value))}
                  className="max-w-[140px] flex-1 accent-[var(--accent-primary)]"
                />
                <span className="w-9 font-semibold tabular-nums">
                  {pomodoro.alarmVolume}%
                </span>
              </div>
              <button
                type="button"
                onClick={pomodoro.testAlarmSound}
                className="inline-flex items-center gap-1 rounded-lg border border-[var(--border-subtle)] px-2.5 py-1 text-[11px] font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
              >
                <Bell className="h-3 w-3" />
                Nghe thử
              </button>
            </div>
          </div>
        </section>

        {/* Interactive 2D/3D Forest Card (Day / Week / Month + Watering + 5 Species) */}
        <div className="lg:col-span-5">
          <ForestDisplay
            cycle={forestPrefs.cycle}
            onChangeCycle={(cycle) =>
              updateForestPrefs((prev) => ({ ...prev, cycle }))
            }
            cycleMinutes={activeCycleMinutes}
            species={selectedSpecies}
            onChangeSpecies={(speciesId) =>
              updateForestPrefs((prev) => ({ ...prev, speciesId }))
            }
            renderMode={forestPrefs.renderMode}
            onChangeRenderMode={(renderMode) =>
              updateForestPrefs((prev) => ({ ...prev, renderMode }))
            }
            wateringCount={activeWateringCount}
            onWaterTree={handleWaterTree}
          />
        </div>
      </div>

      {/* Historical Daily Garden */}
      {!isLoading && !error && historyDays30.length > 0 && (
        <ForestHistoryGarden
          historyDays={historyDays30}
          species={selectedSpecies}
        />
      )}

      {/* Stats Loading / Error / Analytics */}
      {isLoading && <TodaySkeleton />}

      {!isLoading && error && (
        <ErrorStateCard
          message={error}
          onRetry={() => void loadFocusData(range)}
        />
      )}

      {!isLoading && !error && stats && (
        <>
          {/* KPI Strip */}
          <section className="grid grid-cols-1 gap-3 sm:grid-cols-3">
            <div className="dn-card flex items-center gap-3 p-4">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-amber-50 text-[var(--warning)]">
                <Flame className="h-5 w-5" />
              </div>
              <div>
                <p className="text-xs text-[var(--text-secondary)]">
                  Chuỗi ngày tập trung
                </p>
                <p className="text-xl font-bold text-[var(--text-primary)] tabular-nums">
                  {stats.focus_streak_days} ngày
                </p>
              </div>
            </div>

            <div className="dn-card flex items-center gap-3 p-4">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent-primary)]">
                <Timer className="h-5 w-5" />
              </div>
              <div>
                <p className="text-xs text-[var(--text-secondary)]">
                  Tổng tập trung hôm nay
                </p>
                <p className="text-xl font-bold text-[var(--text-primary)] tabular-nums">
                  {formatFocusMinutesLabel(stats.today_total_minutes)}
                </p>
              </div>
            </div>

            <div className="dn-card flex items-center gap-3 p-4">
              <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[var(--bg-muted)] text-[var(--accent-primary)]">
                <Clock className="h-5 w-5" />
              </div>
              <div>
                <p className="text-xs text-[var(--text-secondary)]">
                  Khung giờ hiệu quả nhất
                </p>
                <p className="text-lg font-bold text-[var(--text-primary)] tabular-nums">
                  {stats.peak_hour_label ?? "Chưa có dữ liệu"}
                </p>
              </div>
            </div>
          </section>

          {/* 7d / 30d / 12m Chart */}
          <section className="dn-card p-5">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-base font-bold text-[var(--text-primary)]">
                  Biểu đồ thời lượng tập trung
                </h2>
                <p className="text-xs text-[var(--text-secondary)]">
                  Theo dõi nhịp tập trung sâu qua 7 ngày, 30 ngày hoặc 12 tháng.
                </p>
              </div>
              <div
                role="tablist"
                aria-label="Khung thời gian biểu đồ tập trung"
                className="inline-flex rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-1 text-xs"
              >
                {RANGE_OPTIONS.map((opt) => (
                  <button
                    key={opt.value}
                    type="button"
                    role="tab"
                    aria-selected={range === opt.value}
                    onClick={() => setRange(opt.value)}
                    className={`rounded-lg px-3 py-1.5 font-semibold transition ${
                      range === opt.value
                        ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                        : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                    }`}
                  >
                    {opt.label}
                  </button>
                ))}
              </div>
            </div>

            <div className="h-60 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart
                  data={stats.chart_series}
                  margin={{ top: 8, right: 12, left: -12, bottom: 0 }}
                >
                  <CartesianGrid strokeDasharray="3 3" stroke="var(--border-subtle)" />
                  <XAxis
                    dataKey="label"
                    tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                  />
                  <YAxis
                    tickFormatter={(v: number) => `${v}p`}
                    tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                  />
                  <Tooltip
                    formatter={(value) => [
                      typeof value === "number"
                        ? formatFocusMinutesLabel(value)
                        : "0 phút",
                      "Tập trung",
                    ]}
                    contentStyle={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                      borderRadius: "10px",
                      fontSize: "12px",
                    }}
                  />
                  <Bar
                    dataKey="minutes"
                    fill="var(--accent-primary)"
                    radius={[5, 5, 0, 0]}
                  />
                </BarChart>
              </ResponsiveContainer>
            </div>
          </section>

          {/* Recent Session History Table */}
          <section className="dn-card p-5">
            <h2 className="mb-3 text-base font-bold text-[var(--text-primary)]">
              Lịch sử phiên tập trung gần đây
            </h2>
            {stats.recent_sessions.length === 0 ? (
              <p className="py-6 text-center text-xs text-[var(--text-secondary)]">
                Chưa có phiên tập trung nào được ghi nhận. Bắt đầu phiên đầu tiên để gieo hạt cho Khu rừng hôm nay!
              </p>
            ) : (
              <div className="overflow-x-auto">
                <table className="w-full border-collapse text-left text-xs">
                  <thead>
                    <tr className="border-b border-[var(--border-subtle)] text-[var(--text-secondary)]">
                      <th className="px-3 py-2 font-semibold">Ngày</th>
                      <th className="px-3 py-2 font-semibold">Đầu việc / Mục tiêu</th>
                      <th className="px-3 py-2 text-right font-semibold">Thời lượng</th>
                      <th className="px-3 py-2 text-right font-semibold">Trạng thái</th>
                    </tr>
                  </thead>
                  <tbody>
                    {stats.recent_sessions.map((s) => {
                      const mins = Math.floor(s.actual_seconds / 60);
                      const stageBadge = getForestStageInfo(
                        stats.daily_forest_stage
                      );
                      return (
                        <tr
                          key={s.id}
                          className="border-b border-[var(--border-subtle)]/60 last:border-b-0"
                        >
                          <td className="px-3 py-2.5 tabular-nums text-[var(--text-secondary)]">
                            {s.focus_date}
                          </td>
                          <td className="px-3 py-2.5 font-medium text-[var(--text-primary)]">
                            {s.linked_title ?? "Tập trung tự do"}
                          </td>
                          <td className="px-3 py-2.5 text-right font-semibold text-[var(--accent-primary)] tabular-nums">
                            {formatFocusMinutesLabel(mins)}
                          </td>
                          <td className="px-3 py-2.5 text-right">
                            <span
                              title={stageBadge.name}
                              className={`inline-flex rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                                s.status === "completed"
                                  ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                                  : "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                              }`}
                            >
                              {s.status === "completed"
                                ? "Hoàn tất"
                                : "Dừng sớm (≥ 5p)"}
                            </span>
                          </td>
                        </tr>
                      );
                    })}
                  </tbody>
                </table>
              </div>
            )}
          </section>
        </>
      )}
    </div>
  );
}
