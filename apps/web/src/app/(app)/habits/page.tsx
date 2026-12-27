"use client";

import React, { useCallback, useEffect, useRef, useState } from "react";
import {
  Award,
  ChevronLeft,
  ChevronRight,
  Flame,
  LayoutGrid,
  Plus,
  RotateCcw,
  TrendingUp,
  X,
} from "lucide-react";

import {
  buildHabitUndoPayload,
  createHabitSchema,
  formatFairPct,
  getCurrentYearMonthIso,
  shiftYearMonth,
  WEEKDAY_OPTIONS,
  type BulkHabitLogPayloadEntry,
  type HabitScheduleType,
  type HabitType,
  type HabitUndoCellSnapshot,
  type NumericTargetMode,
} from "@/domain/habits";
import { getLocalDateIso } from "@/domain/task";
import { HabitCharts } from "@/presentation/habits/HabitCharts";
import { HabitGrid } from "@/presentation/habits/HabitGrid";
import { BlockReorderModal } from "@/presentation/shared/BlockReorderModal";
import {
  EmptyStateCard,
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import {
  apiClient,
  type Habit,
  type HabitMonthResponse,
} from "@/repository/api-client";
import { useTheme } from "@/service/theme-provider";

interface UndoBannerState {
  message: string;
  snapshots: HabitUndoCellSnapshot[];
}

export default function HabitsPage() {
  const { blockOrders } = useTheme();
  const [reorderOpen, setReorderOpen] = useState(false);
  const [month, setMonth] = useState<string>(() => getCurrentYearMonthIso());
  const [data, setData] = useState<HabitMonthResponse | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Create / Edit modal state
  const [modalOpen, setModalOpen] = useState(false);
  const [editingHabit, setEditingHabit] = useState<Habit | null>(null);
  const [name, setName] = useState("");
  const [habitType, setHabitType] = useState<HabitType>("tick");
  const [scheduleType, setScheduleType] = useState<HabitScheduleType>("daily");
  const [weekdays, setWeekdays] = useState<number[]>([1, 3, 5]);
  const [intervalDays, setIntervalDays] = useState("2");
  const [startDate, setStartDate] = useState(() => getLocalDateIso());
  const [unit, setUnit] = useState("");
  const [targetMode, setTargetMode] = useState<NumericTargetMode>("min");
  const [targetValue, setTargetValue] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  // 9-second Undo toast state for single & Bulk Check
  const [undoBanner, setUndoBanner] = useState<UndoBannerState | null>(null);
  const undoTimerRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  const loadMonth = useCallback(async (targetMonth: string) => {
    setIsLoading(true);
    setError(null);
    try {
      const res = await apiClient.habits.getMonth(targetMonth);
      setData(res);
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Không thể tải bảng theo dõi thói quen."
      );
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadMonth(month);
  }, [month, loadMonth]);

  useEffect(() => {
    return () => {
      if (undoTimerRef.current) {
        clearTimeout(undoTimerRef.current);
      }
    };
  }, []);

  function showUndoToast(message: string, snapshots: HabitUndoCellSnapshot[]) {
    if (undoTimerRef.current) {
      clearTimeout(undoTimerRef.current);
    }
    setUndoBanner({ message, snapshots });
    undoTimerRef.current = setTimeout(() => {
      setUndoBanner(null);
    }, 9000);
  }

  function openCreateModal() {
    setEditingHabit(null);
    setName("");
    setHabitType("tick");
    setScheduleType("daily");
    setWeekdays([1, 3, 5]);
    setIntervalDays("2");
    setStartDate(getLocalDateIso());
    setUnit("");
    setTargetMode("min");
    setTargetValue("");
    setFormError(null);
    setModalOpen(true);
  }

  function openEditModal(habit: Habit) {
    setEditingHabit(habit);
    setName(habit.name);
    setHabitType(habit.habit_type);
    setScheduleType(habit.schedule_type);
    setWeekdays(habit.schedule_weekdays ?? [1, 3, 5]);
    setIntervalDays(String(habit.schedule_interval_days ?? 2));
    setStartDate(habit.start_date);
    setUnit(habit.unit ?? "");
    setTargetMode(habit.target_mode ?? "min");
    setTargetValue(habit.target_value !== null ? String(habit.target_value) : "");
    setFormError(null);
    setModalOpen(true);
  }

  function toggleWeekday(day: number) {
    setWeekdays((prev) =>
      prev.includes(day) ? prev.filter((d) => d !== day) : [...prev, day].sort()
    );
  }

  async function handleSubmitForm(e: React.FormEvent) {
    e.preventDefault();
    setFormError(null);

    const parsedInterval =
      scheduleType === "every_n_days" ? Number(intervalDays) : undefined;
    const parsedTargetVal =
      habitType === "numeric" && targetValue.trim() !== ""
        ? Number(targetValue.trim().replace(",", "."))
        : undefined;

    const validated = createHabitSchema.safeParse({
      name,
      habit_type: habitType,
      schedule_type: scheduleType,
      schedule_weekdays: scheduleType === "weekly_days" ? weekdays : undefined,
      schedule_interval_days: parsedInterval,
      start_date: startDate,
      unit: habitType === "numeric" ? unit : undefined,
      target_mode: habitType === "numeric" ? targetMode : undefined,
      target_value: parsedTargetVal,
    });

    if (!validated.success) {
      setFormError(
        validated.error.issues[0]?.message ?? "Thông tin thói quen chưa hợp lệ"
      );
      return;
    }

    setIsSubmitting(true);
    try {
      const payload = validated.data;
      if (editingHabit) {
        await apiClient.habits.update(editingHabit.id, {
          name: payload.name,
          schedule_type: payload.schedule_type,
          schedule_weekdays: payload.schedule_weekdays,
          schedule_interval_days: payload.schedule_interval_days,
          start_date: payload.start_date,
          unit:
            editingHabit.habit_type === "numeric"
              ? payload.unit || null
              : undefined,
          target_mode:
            editingHabit.habit_type === "numeric"
              ? payload.target_mode
              : undefined,
          target_value:
            editingHabit.habit_type === "numeric"
              ? payload.target_value
              : undefined,
        });
      } else {
        await apiClient.habits.create({
          name: payload.name,
          habit_type: payload.habit_type,
          schedule_type: payload.schedule_type,
          schedule_weekdays: payload.schedule_weekdays,
          schedule_interval_days: payload.schedule_interval_days,
          start_date: payload.start_date,
          unit: payload.unit,
          target_mode: payload.target_mode,
          target_value: payload.target_value,
        });
      }
      setModalOpen(false);
      await loadMonth(month);
    } catch (err) {
      setFormError(
        err instanceof Error ? err.message : "Không thể lưu thói quen"
      );
    } finally {
      setIsSubmitting(false);
    }
  }

  async function handleBulkUpdateLogs(
    entries: BulkHabitLogPayloadEntry[],
    undoSnapshots: HabitUndoCellSnapshot[],
    undoMessage: string
  ) {
    await apiClient.habits.bulkUpsertLogs(entries);
    const updated = await apiClient.habits.getMonth(month);
    setData(updated);
    if (undoSnapshots.length > 0) {
      showUndoToast(undoMessage, undoSnapshots);
    }
  }

  async function handleUndo() {
    if (!undoBanner) return;
    const restoreEntries = buildHabitUndoPayload(undoBanner.snapshots);
    setUndoBanner(null);
    if (undoTimerRef.current) {
      clearTimeout(undoTimerRef.current);
    }
    await apiClient.habits.bulkUpsertLogs(restoreEntries);
    const updated = await apiClient.habits.getMonth(month);
    setData(updated);
  }

  async function handleDeleteHabit(habit: Habit) {
    await apiClient.habits.delete(habit.id);
    await loadMonth(month);
  }

  return (
    <div className="space-y-6">
      {/* Header & Month Navigator */}
      <header className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-[var(--text-primary)]">
            Theo dõi thói quen
          </h1>
          <p className="text-sm text-[var(--text-secondary)]">
            Dạng Tick & Ghi số định lượng với tỷ lệ hoàn thành công bằng theo lịch.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <div className="inline-flex items-center gap-1 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-1.5 text-sm">
            <button
              type="button"
              aria-label="Tháng trước"
              onClick={() => setMonth((m) => shiftYearMonth(m, -1))}
              className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
            >
              <ChevronLeft className="h-4 w-4" />
            </button>
            <span className="min-w-[104px] text-center font-semibold tabular-nums">
              Tháng {month.slice(5)}/{month.slice(0, 4)}
            </span>
            <button
              type="button"
              aria-label="Tháng sau"
              onClick={() => setMonth((m) => shiftYearMonth(m, 1))}
              className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
            >
              <ChevronRight className="h-4 w-4" />
            </button>
          </div>

          <button
            type="button"
            onClick={() => setReorderOpen(true)}
            className="inline-flex items-center gap-1.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
          >
            <LayoutGrid className="h-3.5 w-3.5" />
            Sắp xếp khối
          </button>

          <button
            type="button"
            onClick={openCreateModal}
            className="inline-flex items-center gap-1.5 rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-sm font-semibold text-white transition hover:opacity-90"
          >
            <Plus className="h-4 w-4" />
            Thêm thói quen
          </button>
        </div>
      </header>

      {/* Main Content */}
      {isLoading && <TodaySkeleton />}

      {!isLoading && error && (
        <ErrorStateCard
          message={error}
          onRetry={() => void loadMonth(month)}
        />
      )}

      {!isLoading && !error && data && data.habits.length === 0 && (
        <div className="space-y-3">
          <EmptyStateCard
            title="Chưa có thói quen nào"
            description="Tạo thói quen dạng Tick (như Đọc sách, Tập thể dục) hoặc dạng Ghi số định lượng (như Uống 2 lít nước, Cân nặng 65 kg) để bắt đầu nuôi chuỗi đều đặn."
          />
          <div className="flex justify-center">
            <button
              type="button"
              onClick={openCreateModal}
              className="inline-flex items-center gap-1.5 rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-sm font-semibold text-white transition hover:opacity-90"
            >
              <Plus className="h-4 w-4" />
              Tạo thói quen đầu tiên
            </button>
          </div>
        </div>
      )}

      {!isLoading && !error && data && data.habits.length > 0 && (
        <div className="space-y-6">
          {blockOrders.habits.map((blockId) => {
            if (blockId === "summary") {
              return (
                <section
                  key="summary"
                  aria-label="Chỉ số thói quen trong tháng"
                  className="grid grid-cols-1 gap-3 sm:grid-cols-3"
                >
                  <div className="dn-card flex items-center gap-3 p-4">
                    <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent-primary)]">
                      <TrendingUp className="h-5 w-5" />
                    </div>
                    <div>
                      <p className="text-xs text-[var(--text-secondary)]">
                        Tỷ lệ hoàn thành công bằng
                      </p>
                      <p className="text-xl font-bold text-[var(--text-primary)] tabular-nums">
                        {formatFairPct(data.summary.overall_completion_pct)}
                      </p>
                    </div>
                  </div>

                  <div className="dn-card flex items-center gap-3 p-4">
                    <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-amber-50 text-[var(--warning)]">
                      <Flame className="h-5 w-5" />
                    </div>
                    <div>
                      <p className="text-xs text-[var(--text-secondary)]">
                        Chuỗi ngày dài nhất
                      </p>
                      <p className="text-xl font-bold text-[var(--text-primary)] tabular-nums">
                        {data.summary.longest_streak} ngày
                      </p>
                    </div>
                  </div>

                  <div className="dn-card flex items-center gap-3 p-4">
                    <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-xl bg-[var(--bg-muted)] text-[var(--accent-primary)]">
                      <Award className="h-5 w-5" />
                    </div>
                    <div className="min-w-0">
                      <p className="text-xs text-[var(--text-secondary)]">
                        Thói quen duy trì đều nhất
                      </p>
                      <p className="truncate text-base font-bold text-[var(--text-primary)]">
                        {data.summary.most_consistent_habit_name ??
                          "Chưa có dữ liệu"}
                      </p>
                    </div>
                  </div>
                </section>
              );
            }
            if (blockId === "grid") {
              return (
                <HabitGrid
                  key="grid"
                  month={data.month}
                  habits={data.habits}
                  onBulkUpdateLogs={handleBulkUpdateLogs}
                  onEditHabit={openEditModal}
                  onDeleteHabit={handleDeleteHabit}
                />
              );
            }
            if (blockId === "charts") {
              return (
                <HabitCharts
                  key="charts"
                  month={data.month}
                  habits={data.habits}
                />
              );
            }
            return null;
          })}
        </div>
      )}

      <BlockReorderModal
        screen="habits"
        screenTitle="Theo dõi thói quen"
        open={reorderOpen}
        onClose={() => setReorderOpen(false)}
      />

      {/* 9-second Undo Toast Banner */}
      {undoBanner && (
        <div
          role="status"
          aria-live="polite"
          className="fixed right-4 bottom-20 z-40 flex items-center gap-3 rounded-2xl border border-[var(--border-subtle)] bg-[var(--text-primary)] px-4 py-3 text-xs text-[var(--bg-surface)] shadow-lg md:bottom-6"
        >
          <span>{undoBanner.message}</span>
          <button
            type="button"
            onClick={() => void handleUndo()}
            className="inline-flex items-center gap-1 rounded-lg bg-[var(--accent-primary)] px-2.5 py-1 font-semibold text-white hover:opacity-90"
          >
            <RotateCcw className="h-3.5 w-3.5" />
            Hoàn tác
          </button>
          <button
            type="button"
            aria-label="Đóng thông báo"
            onClick={() => setUndoBanner(null)}
            className="rounded p-0.5 opacity-75 hover:opacity-100"
          >
            <X className="h-3.5 w-3.5" />
          </button>
        </div>
      )}

      {/* Create / Edit Habit Modal */}
      {modalOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label={editingHabit ? "Chỉnh sửa thói quen" : "Tạo thói quen mới"}
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
        >
          <div className="dn-card max-h-[90vh] w-full max-w-lg overflow-y-auto p-6">
            <div className="mb-4 flex items-center justify-between">
              <h2 className="text-lg font-bold text-[var(--text-primary)]">
                {editingHabit ? "Chỉnh sửa thói quen" : "Tạo thói quen mới"}
              </h2>
              <button
                type="button"
                aria-label="Đóng"
                onClick={() => setModalOpen(false)}
                className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <form onSubmit={handleSubmitForm} className="space-y-4">
              <div>
                <label
                  htmlFor="habit-name"
                  className="mb-1 block text-xs font-semibold text-[var(--text-secondary)]"
                >
                  Tên thói quen
                </label>
                <input
                  id="habit-name"
                  type="text"
                  maxLength={120}
                  required
                  value={name}
                  onChange={(e) => setName(e.target.value)}
                  placeholder="Ví dụ: Đọc sách 20 phút, Uống nước..."
                  className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
                />
              </div>

              {!editingHabit && (
                <div>
                  <span className="mb-1.5 block text-xs font-semibold text-[var(--text-secondary)]">
                    Định dạng theo dõi
                  </span>
                  <div className="grid grid-cols-2 gap-2">
                    <button
                      type="button"
                      onClick={() => setHabitType("tick")}
                      className={`rounded-xl border px-3 py-2.5 text-left text-xs transition ${
                        habitType === "tick"
                          ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                      }`}
                    >
                      <p className="font-bold">Dạng Tick (Có / Không)</p>
                      <p className="mt-0.5 text-[11px] opacity-80">
                        Đánh dấu hoàn thành nhanh hằng ngày
                      </p>
                    </button>
                    <button
                      type="button"
                      onClick={() => setHabitType("numeric")}
                      className={`rounded-xl border px-3 py-2.5 text-left text-xs transition ${
                        habitType === "numeric"
                          ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                          : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                      }`}
                    >
                      <p className="font-bold">Dạng Ghi số (Định lượng)</p>
                      <p className="mt-0.5 text-[11px] opacity-80">
                        Theo dõi kg, lít, km, phút kèm vạch đích
                      </p>
                    </button>
                  </div>
                </div>
              )}

              {/* Schedule Type */}
              <div>
                <span className="mb-1.5 block text-xs font-semibold text-[var(--text-secondary)]">
                  Lịch thực hiện (tính tỷ lệ công bằng)
                </span>
                <div className="grid grid-cols-3 gap-2 text-xs">
                  {(
                    [
                      ["daily", "Hằng ngày"],
                      ["weekly_days", "Thứ cố định"],
                      ["every_n_days", "Mỗi N ngày"],
                    ] as const
                  ).map(([val, label]) => (
                    <button
                      key={val}
                      type="button"
                      onClick={() => setScheduleType(val)}
                      className={`rounded-xl border px-2.5 py-2 font-semibold transition ${
                        scheduleType === val
                          ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                          : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                      }`}
                    >
                      {label}
                    </button>
                  ))}
                </div>

                {scheduleType === "weekly_days" && (
                  <div className="mt-2.5 flex flex-wrap gap-1.5">
                    {WEEKDAY_OPTIONS.map((opt) => {
                      const active = weekdays.includes(opt.value);
                      return (
                        <button
                          key={opt.value}
                          type="button"
                          onClick={() => toggleWeekday(opt.value)}
                          className={`h-9 w-10 rounded-lg border text-xs font-bold transition ${
                            active
                              ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                              : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)]"
                          }`}
                        >
                          {opt.short}
                        </button>
                      );
                    })}
                  </div>
                )}

                {scheduleType === "every_n_days" && (
                  <div className="mt-2.5 flex items-center gap-2 text-xs">
                    <span>Lặp lại mỗi</span>
                    <input
                      type="number"
                      min={1}
                      max={365}
                      value={intervalDays}
                      onChange={(e) => setIntervalDays(e.target.value)}
                      className="w-20 rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2.5 py-1.5 text-center font-semibold"
                    />
                    <span>ngày</span>
                  </div>
                )}
              </div>

              <div>
                <label
                  htmlFor="habit-start-date"
                  className="mb-1 block text-xs font-semibold text-[var(--text-secondary)]"
                >
                  Ngày bắt đầu
                </label>
                <input
                  id="habit-start-date"
                  type="date"
                  value={startDate}
                  onChange={(e) => setStartDate(e.target.value)}
                  className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
                />
              </div>

              {/* Numeric Options */}
              {habitType === "numeric" && (
                <div className="space-y-3 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)]/50 p-3.5">
                  <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                    <div>
                      <label
                        htmlFor="habit-target-mode"
                        className="mb-1 block text-xs font-semibold text-[var(--text-secondary)]"
                      >
                        Kiểu ngưỡng mục tiêu
                      </label>
                      <select
                        id="habit-target-mode"
                        value={targetMode}
                        onChange={(e) =>
                          setTargetMode(e.target.value as NumericTargetMode)
                        }
                        className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
                      >
                        <option value="min">Tối thiểu (≥ đích)</option>
                        <option value="max">Tối đa (≤ đích)</option>
                        <option value="exact">Con số đích (theo dõi khoảng cách)</option>
                      </select>
                    </div>
                    <div>
                      <label
                        htmlFor="habit-target-value"
                        className="mb-1 block text-xs font-semibold text-[var(--text-secondary)]"
                      >
                        Giá trị đích
                      </label>
                      <input
                        id="habit-target-value"
                        type="number"
                        step="any"
                        required
                        value={targetValue}
                        onChange={(e) => setTargetValue(e.target.value)}
                        placeholder="Ví dụ: 2 hoặc 65"
                        className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
                      />
                    </div>
                  </div>
                  <div>
                    <label
                      htmlFor="habit-unit"
                      className="mb-1 block text-xs font-semibold text-[var(--text-secondary)]"
                    >
                      Đơn vị đo (tùy chọn)
                    </label>
                    <input
                      id="habit-unit"
                      type="text"
                      maxLength={30}
                      value={unit}
                      onChange={(e) => setUnit(e.target.value)}
                      placeholder="Ví dụ: lít, kg, km, phút..."
                      className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
                    />
                  </div>
                </div>
              )}

              {formError && (
                <p className="rounded-lg bg-red-50 px-3 py-2 text-xs text-[var(--danger)]">
                  {formError}
                </p>
              )}

              <div className="flex items-center justify-end gap-2 pt-2">
                <button
                  type="button"
                  onClick={() => setModalOpen(false)}
                  className="rounded-xl border border-[var(--border-subtle)] px-4 py-2 text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                >
                  Hủy
                </button>
                <button
                  type="submit"
                  disabled={isSubmitting}
                  className="rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-xs font-semibold text-white hover:opacity-90 disabled:opacity-50"
                >
                  {isSubmitting
                    ? "Đang lưu..."
                    : editingHabit
                      ? "Cập nhật thói quen"
                      : "Tạo thói quen"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
