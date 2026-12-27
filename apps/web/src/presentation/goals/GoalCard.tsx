"use client";

import React, { useState } from "react";
import {
  AlertTriangle,
  Calendar,
  CalendarPlus,
  CheckCircle2,
  Flag,
  Plus,
  Trash2,
} from "lucide-react";

import {
  createGoalStepSchema,
  getGoalHealthLabel,
  getGoalHealthTone,
  getLifeAreaColorHex,
  MAX_STEPS_PER_GOAL,
} from "@/domain/goals-planning";
import { getLocalDateIso } from "@/domain/task";
import { ConfirmDialog } from "@/presentation/shared/ConfirmDialog";
import { TaskCheckbox } from "@/presentation/shared/TaskCheckbox";
import type { GoalDetail, GoalStep, LifeArea } from "@/repository/api-client";

export interface GoalCardProps {
  goal: GoalDetail;
  lifeArea?: LifeArea;
  onToggleStatus: (goal: GoalDetail, nextStatus: "active" | "completed") => Promise<void>;
  onDeleteGoal: (goal: GoalDetail) => Promise<void>;
  onAddStep: (
    goalId: string,
    title: string,
    dueDate: string | null
  ) => Promise<void>;
  onToggleStep: (
    goalId: string,
    step: GoalStep,
    isCompleted: boolean
  ) => Promise<void>;
  onDeleteStep: (goalId: string, stepId: string) => Promise<void>;
  onPushStepToDay: (
    goalId: string,
    stepId: string,
    scheduledDate: string
  ) => Promise<void>;
}

export function GoalCard({
  goal,
  lifeArea,
  onToggleStatus,
  onDeleteGoal,
  onAddStep,
  onToggleStep,
  onDeleteStep,
  onPushStepToDay,
}: GoalCardProps) {
  const [stepTitle, setStepTitle] = useState("");
  const [stepDueDate, setStepDueDate] = useState("");
  const [stepError, setStepError] = useState<string | null>(null);
  const [isAddingStep, setIsAddingStep] = useState(false);

  const [pushingStepId, setPushingStepId] = useState<string | null>(null);
  const [customPushDate, setCustomPushDate] = useState<string>(() =>
    getLocalDateIso()
  );
  const [pushedToast, setPushedToast] = useState<string | null>(null);

  const [confirmDeleteGoal, setConfirmDeleteGoal] = useState(false);
  const [confirmDeleteStep, setConfirmDeleteStep] = useState<GoalStep | null>(
    null
  );

  const healthTone = getGoalHealthTone(goal);
  const healthLabel = getGoalHealthLabel(healthTone);
  const areaHex = getLifeAreaColorHex(lifeArea?.color_token ?? "");
  const todayIso = getLocalDateIso();

  async function handleAddStepSubmit(e: React.FormEvent) {
    e.preventDefault();
    setStepError(null);

    if (goal.steps.length >= MAX_STEPS_PER_GOAL) {
      setStepError("Mỗi mục tiêu chỉ được chứa tối đa 30 bước thực hiện");
      return;
    }

    const parsed = createGoalStepSchema.safeParse({
      title: stepTitle,
      due_date: stepDueDate ? stepDueDate : null,
    });
    if (!parsed.success) {
      setStepError(
        parsed.error.issues[0]?.message ?? "Thông tin bước chưa hợp lệ"
      );
      return;
    }

    setIsAddingStep(true);
    try {
      await onAddStep(
        goal.id,
        parsed.data.title,
        parsed.data.due_date ?? null
      );
      setStepTitle("");
      setStepDueDate("");
    } catch (err) {
      setStepError(err instanceof Error ? err.message : "Không thể thêm bước");
    } finally {
      setIsAddingStep(false);
    }
  }

  async function handleQuickPush(step: GoalStep, targetDate: string) {
    setPushingStepId(null);
    await onPushStepToDay(goal.id, step.id, targetDate);
    setPushedToast(`Đã đẩy "${step.title}" sang ngày ${targetDate} (đồng bộ 2 chiều)`);
    setTimeout(() => setPushedToast(null), 3500);
  }

  const progressBarColor =
    healthTone === "overdue"
      ? "bg-[var(--danger)]"
      : healthTone === "behind"
        ? "bg-[var(--warning)]"
        : "bg-[var(--accent-primary)]";

  return (
    <article className="dn-card flex flex-col gap-4 p-5">
      {/* Header */}
      <div className="flex flex-wrap items-start justify-between gap-3">
        <div className="min-w-0 flex-1 space-y-1">
          <div className="flex flex-wrap items-center gap-2 text-xs">
            {lifeArea && (
              <span
                className="inline-flex items-center gap-1.5 rounded-full px-2.5 py-0.5 font-semibold"
                style={{
                  backgroundColor: `${areaHex}20`,
                  color: areaHex,
                }}
              >
                <span
                  className="h-2 w-2 rounded-full"
                  style={{ backgroundColor: areaHex }}
                />
                {lifeArea.name}
              </span>
            )}

            <span
              className={`inline-flex items-center gap-1 rounded-full px-2.5 py-0.5 font-semibold ${
                healthTone === "overdue"
                  ? "bg-red-50 text-[var(--danger)]"
                  : healthTone === "behind"
                    ? "bg-amber-50 text-[var(--warning)]"
                    : healthTone === "completed"
                      ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                      : "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
              }`}
            >
              {(healthTone === "overdue" || healthTone === "behind") && (
                <AlertTriangle className="h-3 w-3" />
              )}
              {healthLabel}
            </span>
          </div>

          <h3 className="text-base font-bold text-[var(--text-primary)]">
            {goal.title}
          </h3>
          {goal.description && (
            <p className="text-xs leading-relaxed text-[var(--text-secondary)]">
              {goal.description}
            </p>
          )}
          <p className="flex items-center gap-1.5 text-xs text-[var(--text-secondary)]">
            <Calendar className="h-3.5 w-3.5" />
            <span>
              {goal.start_date} →{" "}
              <strong
                className={
                  goal.is_overdue
                    ? "text-[var(--danger)]"
                    : "text-[var(--text-primary)]"
                }
              >
                {goal.due_date}
              </strong>
            </span>
          </p>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() =>
              void onToggleStatus(
                goal,
                goal.status === "completed" ? "active" : "completed"
              )
            }
            title={
              goal.status === "completed"
                ? "Mở lại mục tiêu"
                : "Đánh dấu hoàn thành mục tiêu"
            }
            className="dn-btn inline-flex items-center gap-1 bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-medium text-[var(--accent-primary)]"
          >
            <CheckCircle2 className="h-3.5 w-3.5" />
            {goal.status === "completed" ? "Mở lại" : "Hoàn thành"}
          </button>
          <button
            type="button"
            aria-label={`Xóa mục tiêu ${goal.title}`}
            onClick={() => setConfirmDeleteGoal(true)}
            className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--danger)]"
          >
            <Trash2 className="h-4 w-4" />
          </button>
        </div>
      </div>

      {/* Parallel Progress vs Elapsed Time Bars */}
      <div className="space-y-2 rounded-xl bg-[var(--bg-muted)]/60 p-3 text-xs">
        <div>
          <div className="mb-1 flex items-center justify-between">
            <span className="font-medium text-[var(--text-primary)]">
              Tiến độ hoàn thành
            </span>
            <span
              className={`font-bold ${
                healthTone === "overdue"
                  ? "text-[var(--danger)]"
                  : healthTone === "behind"
                    ? "text-[var(--warning)]"
                    : "text-[var(--accent-primary)]"
              }`}
            >
              {goal.progress_pct}%
            </span>
          </div>
          <div className="h-2 w-full overflow-hidden rounded-full bg-[var(--bg-surface)]">
            <div
              className={`h-full rounded-full transition-all duration-300 ${progressBarColor}`}
              style={{
                width: `${Math.min(100, Math.max(0, goal.progress_pct))}%`,
              }}
            />
          </div>
        </div>

        <div>
          <div className="mb-1 flex items-center justify-between text-[var(--text-secondary)]">
            <span>Thời gian đã trôi qua</span>
            <span className="font-semibold">{goal.elapsed_time_pct}%</span>
          </div>
          <div className="h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-surface)]">
            <div
              className="h-full rounded-full bg-[var(--text-secondary)]/55 transition-all duration-300"
              style={{
                width: `${Math.min(100, Math.max(0, goal.elapsed_time_pct))}%`,
              }}
            />
          </div>
        </div>
      </div>

      {/* 28-Day Daily Effort Grid */}
      <div>
        <div className="mb-1.5 flex items-center justify-between text-[11px] text-[var(--text-secondary)]">
          <span className="font-medium">Nỗ lực hằng ngày (28 ngày gần nhất)</span>
          <span>
            {goal.daily_effort_28d.filter((d) => d.count > 0).length}/28 ngày có
            hành động
          </span>
        </div>
        <div
          className="grid grid-cols-14 gap-1 sm:grid-cols-28"
          aria-label="Lưới nỗ lực 28 ngày"
        >
          {goal.daily_effort_28d.map((pt) => {
            const intensity =
              pt.count === 0
                ? "bg-[var(--bg-muted)]"
                : pt.count === 1
                  ? "bg-[var(--accent-primary)]/45"
                  : pt.count === 2
                    ? "bg-[var(--accent-primary)]/75"
                    : "bg-[var(--accent-primary)]";
            return (
              <div
                key={pt.date}
                title={`${pt.date}: ${pt.count} hành động`}
                className={`h-3.5 w-full rounded-xs ${intensity}`}
              />
            );
          })}
        </div>
      </div>

      {pushedToast && (
        <div
          role="status"
          className="rounded-lg bg-[var(--accent-soft)] px-3 py-1.5 text-xs font-medium text-[var(--accent-primary)]"
        >
          {pushedToast}
        </div>
      )}

      {/* Steps Manager (up to 30 steps + 1-tap Push to Today / Date) */}
      <div className="space-y-2 border-t border-[var(--border-subtle)] pt-3">
        <div className="flex items-center justify-between text-xs">
          <span className="font-bold text-[var(--text-primary)]">
            Các bước thực hiện ({goal.steps.length}/{MAX_STEPS_PER_GOAL})
          </span>
        </div>

        {goal.steps.length === 0 ? (
          <p className="text-xs text-[var(--text-secondary)]">
            Chưa có bước nào. Chia nhỏ mục tiêu thành các bước cụ thể để đẩy sang
            Hôm nay chỉ bằng 1 chạm.
          </p>
        ) : (
          <div className="space-y-2">
            {goal.steps.map((step) => (
              <div
                key={step.id}
                className="rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2"
              >
                <div className="flex items-start justify-between gap-2">
                  <div className="min-w-0 flex-1">
                    <TaskCheckbox
                      id={`step-${step.id}`}
                      checked={step.is_completed}
                      onChange={(next) => void onToggleStep(goal.id, step, next)}
                      label={step.title}
                    />
                    <div className="mt-1 flex flex-wrap items-center gap-2 pl-8 text-[11px] text-[var(--text-secondary)]">
                      {step.due_date && (
                        <span className="inline-flex items-center gap-1 rounded bg-[var(--bg-muted)] px-1.5 py-0.5">
                          <Flag className="h-3 w-3 text-[var(--warning)]" />
                          Hạn {step.due_date}
                        </span>
                      )}
                      {step.pushed_task_date && (
                        <span className="inline-flex items-center gap-1 rounded bg-[var(--accent-soft)] px-1.5 py-0.5 text-[var(--accent-primary)]">
                          Đã đẩy sang {step.pushed_task_date}
                        </span>
                      )}
                    </div>
                  </div>

                  <div className="flex shrink-0 items-center gap-1">
                    <button
                      type="button"
                      title="Đẩy bước này sang Hôm nay (1 chạm)"
                      onClick={() => void handleQuickPush(step, todayIso)}
                      className="dn-btn inline-flex items-center gap-1 bg-[var(--accent-soft)] px-2 py-1 text-[11px] font-semibold text-[var(--accent-primary)]"
                    >
                      <CalendarPlus className="h-3 w-3" />
                      Hôm nay
                    </button>
                    <button
                      type="button"
                      title="Chọn ngày đẩy sang"
                      onClick={() =>
                        setPushingStepId((curr) =>
                          curr === step.id ? null : step.id
                        )
                      }
                      className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                    >
                      <Calendar className="h-3.5 w-3.5" />
                    </button>
                    <button
                      type="button"
                      aria-label={`Xóa bước ${step.title}`}
                      onClick={() => setConfirmDeleteStep(step)}
                      className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--danger)]"
                    >
                      <Trash2 className="h-3.5 w-3.5" />
                    </button>
                  </div>
                </div>

                {pushingStepId === step.id && (
                  <div className="mt-2 flex flex-wrap items-center gap-2 border-t border-[var(--border-subtle)] pt-2 pl-8 text-xs">
                    <span>Đẩy sang ngày:</span>
                    <input
                      type="date"
                      value={customPushDate}
                      onChange={(e) => setCustomPushDate(e.target.value)}
                      className="dn-input px-2 py-1 text-xs"
                    />
                    <button
                      type="button"
                      onClick={() => void handleQuickPush(step, customPushDate)}
                      className="dn-btn-primary px-2.5 py-1 text-xs font-medium"
                    >
                      Đẩy ngay
                    </button>
                  </div>
                )}
              </div>
            ))}
          </div>
        )}

        {/* Add Step Form */}
        <form
          onSubmit={handleAddStepSubmit}
          className="flex flex-col gap-2 pt-1 sm:flex-row"
        >
          <input
            type="text"
            value={stepTitle}
            onChange={(e) => setStepTitle(e.target.value)}
            maxLength={200}
            disabled={goal.steps.length >= MAX_STEPS_PER_GOAL}
            placeholder="Thêm bước thực hiện mới..."
            className="dn-input flex-1 px-3 py-1.5 text-xs"
          />
          <input
            type="date"
            aria-label="Hạn bước thực hiện"
            value={stepDueDate}
            onChange={(e) => setStepDueDate(e.target.value)}
            className="dn-input px-2.5 py-1.5 text-xs"
          />
          <button
            type="submit"
            disabled={isAddingStep || goal.steps.length >= MAX_STEPS_PER_GOAL}
            className="dn-btn inline-flex items-center justify-center gap-1 bg-[var(--bg-muted)] px-3 py-1.5 text-xs font-semibold text-[var(--text-primary)] disabled:opacity-50"
          >
            <Plus className="h-3.5 w-3.5" />
            {isAddingStep ? "Đang thêm..." : "Thêm bước"}
          </button>
        </form>

        {stepError && (
          <p role="alert" className="text-xs text-[var(--danger)]">
            {stepError}
          </p>
        )}
      </div>

      {/* Irreversible Delete Confirm Dialogs */}
      <ConfirmDialog
        open={confirmDeleteGoal}
        title="Xóa mục tiêu này?"
        description={`Xóa mục tiêu "${goal.title}" sẽ đồng thời xóa toàn bộ các bước con và các đầu việc đang đồng bộ trên Hôm nay. Thao tác này không thể hoàn tác.`}
        confirmLabel="Xóa mục tiêu"
        cancelLabel="Giữ lại"
        onCancel={() => setConfirmDeleteGoal(false)}
        onConfirm={async () => {
          await onDeleteGoal(goal);
          setConfirmDeleteGoal(false);
        }}
      />

      <ConfirmDialog
        open={confirmDeleteStep !== null}
        title="Xóa bước thực hiện?"
        description={
          confirmDeleteStep
            ? `Xóa bước "${confirmDeleteStep.title}" sẽ đồng thời dọn sạch đầu việc liên kết trên Hôm nay (nếu đã đẩy).`
            : ""
        }
        confirmLabel="Xóa bước"
        cancelLabel="Hủy"
        onCancel={() => setConfirmDeleteStep(null)}
        onConfirm={async () => {
          if (!confirmDeleteStep) return;
          await onDeleteStep(goal.id, confirmDeleteStep.id);
          setConfirmDeleteStep(null);
        }}
      />
    </article>
  );
}
