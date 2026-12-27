"use client";

import React, { useEffect, useMemo, useState } from "react";
import {
  Check,
  CheckCheck,
  ChevronLeft,
  ChevronRight,
  Edit3,
  Hash,
  Trash2,
} from "lucide-react";

import {
  formatDistanceToTarget,
  formatFairPct,
  formatScheduleLabel,
  formatTargetRule,
  getVisibleHabitDates,
  numericLogValueSchema,
  type BulkHabitLogPayloadEntry,
  type HabitUndoCellSnapshot,
} from "@/domain/habits";
import { getLocalDateIso } from "@/domain/task";
import { ConfirmDialog } from "@/presentation/shared/ConfirmDialog";
import type { Habit, HabitLogCell, HabitMonthItem } from "@/repository/api-client";

export interface HabitGridProps {
  month: string;
  habits: HabitMonthItem[];
  onBulkUpdateLogs: (
    entries: BulkHabitLogPayloadEntry[],
    undoSnapshots: HabitUndoCellSnapshot[],
    undoMessage: string
  ) => Promise<void>;
  onEditHabit: (habit: Habit) => void;
  onDeleteHabit: (habit: Habit) => Promise<void>;
}

interface NumericModalTarget {
  habit: Habit;
  cell: HabitLogCell;
}

export function HabitGrid({
  month,
  habits,
  onBulkUpdateLogs,
  onEditHabit,
  onDeleteHabit,
}: HabitGridProps) {
  const todayIso = getLocalDateIso();
  const [isCompactMobile, setIsCompactMobile] = useState(false);
  const [weekIndex, setWeekIndex] = useState<number | undefined>(undefined);
  const [numericTarget, setNumericTarget] = useState<NumericModalTarget | null>(null);
  const [numericInput, setNumericInput] = useState("");
  const [numericError, setNumericError] = useState<string | null>(null);
  const [isSavingCell, setIsSavingCell] = useState(false);
  const [confirmDelete, setConfirmDelete] = useState<Habit | null>(null);

  useEffect(() => {
    if (typeof window === "undefined" || typeof window.matchMedia !== "function") {
      return;
    }
    const mq = window.matchMedia("(max-width: 767px)");
    const sync = () => setIsCompactMobile(mq.matches);
    sync();
    mq.addEventListener("change", sync);
    return () => mq.removeEventListener("change", sync);
  }, []);

  // Reset mobile week index whenever user changes the month
  useEffect(() => {
    setWeekIndex(undefined);
  }, [month]);

  const dateWindow = useMemo(
    () =>
      getVisibleHabitDates(
        month,
        isCompactMobile,
        weekIndex,
        todayIso.startsWith(month) ? todayIso : undefined
      ),
    [month, isCompactMobile, weekIndex, todayIso]
  );

  async function handleToggleTickCell(item: HabitMonthItem, cell: HabitLogCell) {
    if (!cell.is_scheduled || isSavingCell) return;
    const nextChecked = cell.is_checked !== true;

    const entry: BulkHabitLogPayloadEntry = {
      habit_id: item.habit.id,
      log_date: cell.log_date,
      is_checked: nextChecked,
      numeric_value: null,
    };
    const snapshot: HabitUndoCellSnapshot = {
      habit_id: item.habit.id,
      log_date: cell.log_date,
      previous_is_checked: cell.is_checked,
      previous_numeric_value: cell.numeric_value,
    };

    setIsSavingCell(true);
    try {
      await onBulkUpdateLogs(
        [entry],
        [snapshot],
        nextChecked
          ? `Đã tích "${item.habit.name}" (${cell.log_date.slice(8)}/${cell.log_date.slice(5)})`
          : `Đã bỏ tích "${item.habit.name}"`
      );
    } finally {
      setIsSavingCell(false);
    }
  }

  /**
   * Bulk Check all scheduled Tick habits for a specific date (e.g. Today or column header tap).
   */
  async function handleBulkCheckDate(targetDate: string) {
    if (isSavingCell) return;

    const entries: BulkHabitLogPayloadEntry[] = [];
    const snapshots: HabitUndoCellSnapshot[] = [];

    for (const item of habits) {
      if (item.habit.habit_type !== "tick") continue;
      const cell = item.logs.find((c) => c.log_date === targetDate);
      if (!cell || !cell.is_scheduled || cell.is_checked === true) continue;

      entries.push({
        habit_id: item.habit.id,
        log_date: targetDate,
        is_checked: true,
        numeric_value: null,
      });
      snapshots.push({
        habit_id: item.habit.id,
        log_date: targetDate,
        previous_is_checked: cell.is_checked,
        previous_numeric_value: cell.numeric_value,
      });
    }

    if (entries.length === 0) return;

    setIsSavingCell(true);
    try {
      await onBulkUpdateLogs(
        entries,
        snapshots,
        `Đã tích hàng loạt ${entries.length} thói quen cho ngày ${targetDate.slice(8)}/${targetDate.slice(5)}`
      );
    } finally {
      setIsSavingCell(false);
    }
  }

  /**
   * Bulk Check all scheduled days in the visible window (up to today if current month) for a Tick habit.
   */
  async function handleBulkCheckHabitRow(item: HabitMonthItem) {
    if (item.habit.habit_type !== "tick" || isSavingCell) return;

    const visibleDateSet = new Set(dateWindow.dates.map((d) => d.date));
    const cutoff = todayIso.startsWith(month) ? todayIso : "9999-12-31";
    const entries: BulkHabitLogPayloadEntry[] = [];
    const snapshots: HabitUndoCellSnapshot[] = [];

    for (const cell of item.logs) {
      if (!visibleDateSet.has(cell.log_date)) continue;
      if (cell.log_date > cutoff) continue;
      if (!cell.is_scheduled || cell.is_checked === true) continue;

      entries.push({
        habit_id: item.habit.id,
        log_date: cell.log_date,
        is_checked: true,
        numeric_value: null,
      });
      snapshots.push({
        habit_id: item.habit.id,
        log_date: cell.log_date,
        previous_is_checked: cell.is_checked,
        previous_numeric_value: cell.numeric_value,
      });
    }

    if (entries.length === 0) return;

    setIsSavingCell(true);
    try {
      await onBulkUpdateLogs(
        entries,
        snapshots,
        `Đã tích hàng loạt ${entries.length} ngày cho "${item.habit.name}"`
      );
    } finally {
      setIsSavingCell(false);
    }
  }

  function openNumericModal(habit: Habit, cell: HabitLogCell) {
    if (!cell.is_scheduled) return;
    setNumericTarget({ habit, cell });
    setNumericInput(cell.numeric_value !== null ? String(cell.numeric_value) : "");
    setNumericError(null);
  }

  async function handleSaveNumericModal(clearValue: boolean) {
    if (!numericTarget || isSavingCell) return;
    setNumericError(null);

    let nextValue: number | null = null;
    if (!clearValue) {
      const normalized = numericInput.trim().replace(",", ".");
      const parsedNumber = Number(normalized);
      const checked = numericLogValueSchema.safeParse({
        numeric_value: parsedNumber,
      });
      if (!normalized || !checked.success) {
        setNumericError(
          checked.success
            ? "Vui lòng nhập giá trị số"
            : (checked.error.issues[0]?.message ?? "Giá trị số không hợp lệ")
        );
        return;
      }
      nextValue = checked.data.numeric_value;
    }

    const { habit, cell } = numericTarget;
    const entry: BulkHabitLogPayloadEntry = {
      habit_id: habit.id,
      log_date: cell.log_date,
      is_checked: null,
      numeric_value: nextValue,
    };
    const snapshot: HabitUndoCellSnapshot = {
      habit_id: habit.id,
      log_date: cell.log_date,
      previous_is_checked: cell.is_checked,
      previous_numeric_value: cell.numeric_value,
    };

    setIsSavingCell(true);
    try {
      await onBulkUpdateLogs(
        [entry],
        [snapshot],
        clearValue
          ? `Đã xóa số ghi nhận của "${habit.name}"`
          : `Đã ghi ${nextValue}${habit.unit ? ` ${habit.unit}` : ""} cho "${habit.name}"`
      );
      setNumericTarget(null);
    } finally {
      setIsSavingCell(false);
    }
  }

  const todayInMonth = todayIso.startsWith(month);
  const uncheckedTodayCount = useMemo(() => {
    if (!todayInMonth) return 0;
    let count = 0;
    for (const item of habits) {
      if (item.habit.habit_type !== "tick") continue;
      const cell = item.logs.find((c) => c.log_date === todayIso);
      if (cell && cell.is_scheduled && cell.is_checked !== true) {
        count += 1;
      }
    }
    return count;
  }, [habits, todayInMonth, todayIso]);

  return (
    <div className="dn-card overflow-hidden p-4 sm:p-5">
      {/* Toolbar: Bulk Check Today + Mobile 1-week Switcher */}
      <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap items-center gap-2">
          {todayInMonth && (
            <button
              type="button"
              disabled={uncheckedTodayCount === 0 || isSavingCell}
              onClick={() => void handleBulkCheckDate(todayIso)}
              className="inline-flex items-center gap-1.5 rounded-xl bg-[var(--accent-primary)] px-3 py-1.5 text-xs font-semibold text-white transition hover:opacity-90 disabled:opacity-45"
            >
              <CheckCheck className="h-3.5 w-3.5" />
              {uncheckedTodayCount > 0
                ? `Tích nhanh hôm nay (${uncheckedTodayCount})`
                : "Hôm nay đã tích đủ"}
            </button>
          )}
          <span className="text-xs text-[var(--text-secondary)]">
            Ô chấm mờ là ngày không nằm trong lịch (không tính vào mẫu số).
          </span>
        </div>

        {/* Mobile auto-compacted 1-week navigation */}
        {isCompactMobile && dateWindow.totalWeeks > 1 && (
          <div className="flex items-center gap-1.5 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] px-2 py-1 text-xs">
            <button
              type="button"
              aria-label="Tuần trước"
              disabled={dateWindow.weekIndex <= 0}
              onClick={() => setWeekIndex(Math.max(0, dateWindow.weekIndex - 1))}
              className="rounded p-1 hover:bg-[var(--bg-surface)] disabled:opacity-40"
            >
              <ChevronLeft className="h-3.5 w-3.5" />
            </button>
            <span className="font-semibold text-[var(--text-primary)]">
              {dateWindow.label}
            </span>
            <button
              type="button"
              aria-label="Tuần sau"
              disabled={dateWindow.weekIndex >= dateWindow.totalWeeks - 1}
              onClick={() =>
                setWeekIndex(
                  Math.min(dateWindow.totalWeeks - 1, dateWindow.weekIndex + 1)
                )
              }
              className="rounded p-1 hover:bg-[var(--bg-surface)] disabled:opacity-40"
            >
              <ChevronRight className="h-3.5 w-3.5" />
            </button>
          </div>
        )}
      </div>

      {/* Responsive Matrix Grid */}
      <div className="overflow-x-auto pb-1">
        <table className="w-full border-collapse text-xs">
          <thead>
            <tr className="border-b border-[var(--border-subtle)]">
              <th className="sticky left-0 z-10 min-w-[180px] bg-[var(--bg-surface)] py-2 pr-3 text-left font-semibold text-[var(--text-secondary)]">
                Thói quen
              </th>
              {dateWindow.dates.map((col) => {
                const isToday = col.date === todayIso;
                return (
                  <th
                    key={col.date}
                    className={`min-w-[30px] px-0.5 py-1.5 text-center font-medium ${
                      isToday
                        ? "rounded-t-lg bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                        : "text-[var(--text-secondary)]"
                    }`}
                  >
                    <button
                      type="button"
                      title={`Tích nhanh toàn bộ thói quen Tick ngày ${col.dayOfMonth}`}
                      onClick={() => void handleBulkCheckDate(col.date)}
                      className="flex w-full flex-col items-center leading-tight hover:text-[var(--accent-primary)]"
                    >
                      <span className="text-[10px] opacity-75">
                        {col.weekdayShort}
                      </span>
                      <span className="font-bold tabular-nums">
                        {col.dayOfMonth}
                      </span>
                    </button>
                  </th>
                );
              })}
              <th className="min-w-[84px] py-2 pl-3 text-right font-semibold text-[var(--text-secondary)]">
                Tỷ lệ
              </th>
            </tr>
          </thead>
          <tbody>
            {habits.map((item) => {
              const cellByDate = new Map(item.logs.map((c) => [c.log_date, c]));
              const isNumeric = item.habit.habit_type === "numeric";

              return (
                <tr
                  key={item.habit.id}
                  className="group border-b border-[var(--border-subtle)]/60 last:border-b-0"
                >
                  {/* Sticky Habit Name & Actions */}
                  <td className="sticky left-0 z-10 bg-[var(--bg-surface)] py-2.5 pr-3 align-middle">
                    <div className="flex items-start justify-between gap-2">
                      <div className="min-w-0">
                        <div className="flex items-center gap-1.5">
                          {isNumeric && (
                            <Hash className="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]" />
                          )}
                          <span className="truncate font-semibold text-[var(--text-primary)]">
                            {item.habit.name}
                          </span>
                        </div>
                        <div className="mt-0.5 flex flex-wrap items-center gap-1.5 text-[11px] text-[var(--text-secondary)]">
                          <span>
                            {formatScheduleLabel(
                              item.habit.schedule_type,
                              item.habit.schedule_weekdays,
                              item.habit.schedule_interval_days
                            )}
                          </span>
                          {isNumeric && (
                            <>
                              <span>·</span>
                              <span className="font-medium text-[var(--accent-primary)]">
                                {formatTargetRule(
                                  item.habit.target_mode,
                                  item.habit.target_value,
                                  item.habit.unit
                                )}
                              </span>
                            </>
                          )}
                        </div>
                        {isNumeric && (
                          <div className="mt-0.5 text-[10px] text-[var(--text-secondary)]">
                            {formatDistanceToTarget(
                              item.distance_to_target,
                              item.habit.unit
                            )}
                          </div>
                        )}
                      </div>

                      <div className="flex shrink-0 items-center gap-0.5 opacity-80 sm:opacity-0 sm:group-hover:opacity-100 sm:focus-within:opacity-100">
                        {!isNumeric && (
                          <button
                            type="button"
                            title="Tích hàng loạt các ngày đã tới hạn"
                            aria-label={`Tích hàng loạt ${item.habit.name}`}
                            onClick={() => void handleBulkCheckHabitRow(item)}
                            className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--accent-primary)]"
                          >
                            <CheckCheck className="h-3.5 w-3.5" />
                          </button>
                        )}
                        <button
                          type="button"
                          title="Chỉnh sửa thói quen"
                          aria-label={`Chỉnh sửa ${item.habit.name}`}
                          onClick={() => onEditHabit(item.habit)}
                          className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
                        >
                          <Edit3 className="h-3.5 w-3.5" />
                        </button>
                        <button
                          type="button"
                          title="Xóa thói quen"
                          aria-label={`Xóa ${item.habit.name}`}
                          onClick={() => setConfirmDelete(item.habit)}
                          className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-red-50 hover:text-[var(--danger)]"
                        >
                          <Trash2 className="h-3.5 w-3.5" />
                        </button>
                      </div>
                    </div>
                  </td>

                  {/* Daily Cells */}
                  {dateWindow.dates.map((col) => {
                    const cell = cellByDate.get(col.date);
                    const isToday = col.date === todayIso;
                    if (!cell || !cell.is_scheduled) {
                      return (
                        <td
                          key={col.date}
                          className={`px-0.5 py-2 text-center ${
                            isToday ? "bg-[var(--accent-soft)]/40" : ""
                          }`}
                        >
                          <span
                            title="Ngày không nằm trong lịch"
                            className="inline-block h-1.5 w-1.5 rounded-full bg-[var(--border-subtle)]"
                          />
                        </td>
                      );
                    }

                    if (isNumeric) {
                      const hasVal = cell.numeric_value !== null;
                      return (
                        <td
                          key={col.date}
                          className={`px-0.5 py-1.5 text-center ${
                            isToday ? "bg-[var(--accent-soft)]/40" : ""
                          }`}
                        >
                          <button
                            type="button"
                            onClick={() => openNumericModal(item.habit, cell)}
                            title={
                              hasVal
                                ? `${cell.numeric_value}${item.habit.unit ? ` ${item.habit.unit}` : ""} (${col.date})`
                                : `Nhập số ngày ${col.dayOfMonth}`
                            }
                            className={`inline-flex h-7 min-w-[28px] items-center justify-center rounded-lg border px-1 text-[10px] font-semibold tabular-nums transition ${
                              cell.is_completed
                                ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                                : hasVal
                                  ? "border-[var(--warning)] bg-amber-50 text-[var(--warning)]"
                                  : "border-[var(--border-subtle)] bg-[var(--bg-muted)]/60 text-[var(--text-secondary)] hover:border-[var(--accent-primary)]"
                            }`}
                          >
                            {hasVal ? cell.numeric_value : "·"}
                          </button>
                        </td>
                      );
                    }

                    // Tick habit cell
                    const checked = cell.is_checked === true;
                    return (
                      <td
                        key={col.date}
                        className={`px-0.5 py-1.5 text-center ${
                          isToday ? "bg-[var(--accent-soft)]/40" : ""
                        }`}
                      >
                        <button
                          type="button"
                          role="checkbox"
                          aria-checked={checked}
                          aria-label={`${item.habit.name} ngày ${col.date}`}
                          onClick={() => void handleToggleTickCell(item, cell)}
                          className={`inline-flex h-7 w-7 items-center justify-center rounded-lg border transition ${
                            checked
                              ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
                              : "border-[var(--border-subtle)] bg-[var(--bg-surface)] text-transparent hover:border-[var(--accent-primary)]"
                          }`}
                        >
                          <Check className="h-3.5 w-3.5 stroke-[2.5]" />
                        </button>
                      </td>
                    );
                  })}

                  {/* Fair % & Streak */}
                  <td className="py-2 pl-3 text-right align-middle tabular-nums">
                    <div className="font-bold text-[var(--accent-primary)]">
                      {formatFairPct(item.fair_completion_pct)}
                    </div>
                    <div className="text-[10px] text-[var(--text-secondary)]">
                      {item.completed_days}/{item.scheduled_days} · 🔥{item.longest_streak}
                    </div>
                  </td>
                </tr>
              );
            })}
          </tbody>
        </table>
      </div>

      {/* Numeric Input Modal */}
      {numericTarget && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Nhập giá trị thói quen định lượng"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/50 p-4"
        >
          <div className="dn-card w-full max-w-sm p-5">
            <h3 className="text-base font-bold text-[var(--text-primary)]">
              {numericTarget.habit.name}
            </h3>
            <p className="mt-1 text-xs text-[var(--text-secondary)]">
              Ngày {numericTarget.cell.log_date} · Mục tiêu{" "}
              {formatTargetRule(
                numericTarget.habit.target_mode,
                numericTarget.habit.target_value,
                numericTarget.habit.unit
              )}
            </p>

            <div className="mt-4">
              <label
                htmlFor="habit-numeric-input"
                className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
              >
                Giá trị ghi nhận{" "}
                {numericTarget.habit.unit ? `(${numericTarget.habit.unit})` : ""}
              </label>
              <input
                id="habit-numeric-input"
                type="number"
                step="any"
                autoFocus
                value={numericInput}
                onChange={(e) => setNumericInput(e.target.value)}
                onKeyDown={(e) => {
                  if (e.key === "Enter") {
                    e.preventDefault();
                    void handleSaveNumericModal(false);
                  }
                }}
                placeholder="Ví dụ: 2.5"
                className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm text-[var(--text-primary)] outline-none focus:border-[var(--accent-primary)]"
              />
              {numericError && (
                <p className="mt-1 text-xs text-[var(--danger)]">{numericError}</p>
              )}
            </div>

            <div className="mt-5 flex flex-wrap items-center justify-between gap-2">
              {numericTarget.cell.numeric_value !== null ? (
                <button
                  type="button"
                  disabled={isSavingCell}
                  onClick={() => void handleSaveNumericModal(true)}
                  className="rounded-xl px-3 py-2 text-xs font-medium text-[var(--danger)] hover:bg-red-50"
                >
                  Xóa giá trị
                </button>
              ) : (
                <span />
              )}

              <div className="flex items-center gap-2">
                <button
                  type="button"
                  onClick={() => setNumericTarget(null)}
                  className="rounded-xl border border-[var(--border-subtle)] px-3 py-2 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                >
                  Hủy
                </button>
                <button
                  type="button"
                  disabled={isSavingCell}
                  onClick={() => void handleSaveNumericModal(false)}
                  className="rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-xs font-semibold text-white hover:opacity-90 disabled:opacity-50"
                >
                  Lưu số
                </button>
              </div>
            </div>
          </div>
        </div>
      )}

      <ConfirmDialog
        open={confirmDelete !== null}
        title="Xóa thói quen này?"
        description={
          confirmDelete
            ? `Thói quen "${confirmDelete.name}" sẽ bị xóa khỏi bảng theo dõi tháng. Hành động này không thể khôi phục.`
            : ""
        }
        confirmLabel="Xóa thói quen"
        onCancel={() => setConfirmDelete(null)}
        onConfirm={async () => {
          if (!confirmDelete) return;
          const target = confirmDelete;
          setConfirmDelete(null);
          await onDeleteHabit(target);
        }}
      />
    </div>
  );
}
