"use client";

import React, { useEffect, useState } from "react";
import { Flag, Plus, Save, Sparkles, Trash2, X } from "lucide-react";

import {
  createYearlyMonthItemSchema,
  yearlyMetadataSchema,
} from "@/domain/goals-planning";
import { taskTitleSchema } from "@/domain/task";
import { ConfirmDialog } from "@/presentation/shared/ConfirmDialog";
import { TaskCheckbox } from "@/presentation/shared/TaskCheckbox";
import type {
  YearlyMonthItem,
  YearlyMonthSubtaskInput,
  YearlyPlanResponse,
} from "@/repository/api-client";

export interface YearlyBoardProps {
  plan: YearlyPlanResponse;
  blockOrder?: string[];
  onSaveMetadata: (keyword: string, vision: string) => Promise<void>;
  onAddMonthItem: (
    month: number,
    title: string,
    priority: "high" | "medium" | "normal"
  ) => Promise<void>;
  onUpdateMonthItem: (
    itemId: string,
    patch: {
      is_completed?: boolean;
      subtasks?: YearlyMonthSubtaskInput[];
    }
  ) => Promise<void>;
  onDeleteMonthItem: (itemId: string) => Promise<void>;
}

const PRIORITY_BADGE: Record<"high" | "medium" | "normal", string> = {
  high: "bg-red-50 text-[var(--danger)]",
  medium: "bg-amber-50 text-[var(--warning)]",
  normal: "bg-[var(--bg-muted)] text-[var(--text-secondary)]",
};

const PRIORITY_LABEL: Record<"high" | "medium" | "normal", string> = {
  high: "Cao",
  medium: "Trung bình",
  normal: "Thường",
};

export function YearlyBoard({
  plan,
  blockOrder = ["vision", "ring", "months"],
  onSaveMetadata,
  onAddMonthItem,
  onUpdateMonthItem,
  onDeleteMonthItem,
}: YearlyBoardProps) {
  const [keyword, setKeyword] = useState(plan.keyword_of_year);
  const [vision, setVision] = useState(plan.vision);
  const [savingMeta, setSavingMeta] = useState(false);
  const [metaError, setMetaError] = useState<string | null>(null);
  const [confirmDeleteItem, setConfirmDeleteItem] =
    useState<YearlyMonthItem | null>(null);

  useEffect(() => {
    setKeyword(plan.keyword_of_year);
    setVision(plan.vision);
    setMetaError(null);
  }, [plan.year, plan.keyword_of_year, plan.vision]);

  async function handleSaveMeta(e: React.FormEvent) {
    e.preventDefault();
    setMetaError(null);
    const parsed = yearlyMetadataSchema.safeParse({
      keyword_of_year: keyword,
      vision,
    });
    if (!parsed.success) {
      setMetaError(
        parsed.error.issues[0]?.message ?? "Dữ liệu Kế hoạch năm chưa hợp lệ"
      );
      return;
    }
    setSavingMeta(true);
    try {
      await onSaveMetadata(keyword, vision);
    } finally {
      setSavingMeta(false);
    }
  }

  // Annual Progress Ring geometry
  const radius = 44;
  const circumference = 2 * Math.PI * radius;
  const clampedPct = Math.min(100, Math.max(0, plan.annual_progress_pct));
  const strokeDashoffset = circumference * (1 - clampedPct / 100);

  return (
    <div className="space-y-5">
      {blockOrder.map((blockId) => {
        if (blockId === "vision") {
          return (
            <form
              key="vision"
              onSubmit={handleSaveMeta}
              className="dn-card space-y-3 p-5"
            >
              <div className="flex items-center justify-between gap-2">
                <h2 className="flex items-center gap-1.5 text-sm font-bold">
                  <Sparkles className="h-4 w-4 text-[var(--accent-primary)]" />
                  Từ khóa của năm & Tầm nhìn {plan.year}
                </h2>
                <button
                  type="submit"
                  disabled={
                    savingMeta ||
                    (keyword === plan.keyword_of_year && vision === plan.vision)
                  }
                  className="dn-btn-primary inline-flex items-center gap-1.5 px-3 py-1 text-xs font-semibold disabled:opacity-50"
                >
                  <Save className="h-3.5 w-3.5" />
                  {savingMeta ? "Đang lưu..." : "Lưu tầm nhìn"}
                </button>
              </div>

              <div>
                <label
                  htmlFor="yearly-keyword"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  Từ khóa chủ đạo của năm (Keyword of the Year)
                </label>
                <input
                  id="yearly-keyword"
                  type="text"
                  maxLength={120}
                  value={keyword}
                  onChange={(e) => setKeyword(e.target.value)}
                  placeholder="Ví dụ: Bền bỉ · Tối giản · Bứt phá"
                  className="dn-input w-full px-3 py-2 text-sm font-semibold"
                />
              </div>

              <div>
                <label
                  htmlFor="yearly-vision"
                  className="mb-1 block text-xs font-medium text-[var(--text-secondary)]"
                >
                  Tầm nhìn & Định hướng năm {plan.year}
                </label>
                <textarea
                  id="yearly-vision"
                  rows={3}
                  maxLength={5000}
                  value={vision}
                  onChange={(e) => setVision(e.target.value)}
                  placeholder="Cuối năm nay, bạn muốn nhìn lại và tự hào về những điều gì?"
                  className="dn-input w-full resize-y p-3 text-sm"
                />
              </div>

              {metaError && (
                <p role="alert" className="text-xs text-[var(--danger)]">
                  {metaError}
                </p>
              )}
            </form>
          );
        }

        if (blockId === "ring") {
          return (
            <section
              key="ring"
              className="dn-card flex flex-col items-center justify-center gap-2 p-5 text-center sm:flex-row sm:justify-start sm:gap-6 sm:text-left"
            >
              <div className="relative flex h-28 w-28 shrink-0 items-center justify-center">
                <svg className="h-28 w-28 -rotate-90" viewBox="0 0 100 100">
                  <circle
                    cx="50"
                    cy="50"
                    r={radius}
                    stroke="var(--bg-muted)"
                    strokeWidth="9"
                    fill="none"
                  />
                  <circle
                    cx="50"
                    cy="50"
                    r={radius}
                    stroke="var(--accent-primary)"
                    strokeWidth="9"
                    strokeLinecap="round"
                    fill="none"
                    strokeDasharray={circumference}
                    strokeDashoffset={strokeDashoffset}
                    className="transition-all duration-300"
                  />
                </svg>
                <span className="absolute text-xl font-bold text-[var(--accent-primary)]">
                  {plan.annual_progress_pct}%
                </span>
              </div>
              <div>
                <h3 className="text-sm font-bold">
                  Tiến độ tổng thể năm {plan.year}
                </h3>
                <p className="mt-1 text-xs text-[var(--text-secondary)]">
                  Tổng hợp tự động từ danh sách 12 tháng và toàn bộ Mục tiêu có
                  hạn trong năm.
                </p>
              </div>
            </section>
          );
        }

        if (blockId === "months") {
          return (
            <div
              key="months"
              className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3"
            >
              {plan.months.map((bucket) => (
                <MonthBucketCard
                  key={bucket.month}
                  bucket={bucket}
                  onAddMonthItem={onAddMonthItem}
                  onUpdateMonthItem={onUpdateMonthItem}
                  onRequestDelete={(item) => setConfirmDeleteItem(item)}
                />
              ))}
            </div>
          );
        }

        return null;
      })}

      <ConfirmDialog
        open={confirmDeleteItem !== null}
        title="Xóa đầu mục Kế hoạch năm?"
        description={
          confirmDeleteItem
            ? `Đầu mục "${confirmDeleteItem.title}" cùng toàn bộ việc con của nó sẽ bị xóa khỏi Kế hoạch năm.`
            : ""
        }
        confirmLabel="Xóa đầu mục"
        cancelLabel="Giữ lại"
        onCancel={() => setConfirmDeleteItem(null)}
        onConfirm={async () => {
          if (!confirmDeleteItem) return;
          await onDeleteMonthItem(confirmDeleteItem.id);
          setConfirmDeleteItem(null);
        }}
      />
    </div>
  );
}

function MonthBucketCard({
  bucket,
  onAddMonthItem,
  onUpdateMonthItem,
  onRequestDelete,
}: {
  bucket: YearlyPlanResponse["months"][number];
  onAddMonthItem: (
    month: number,
    title: string,
    priority: "high" | "medium" | "normal"
  ) => Promise<void>;
  onUpdateMonthItem: (
    itemId: string,
    patch: {
      is_completed?: boolean;
      subtasks?: YearlyMonthSubtaskInput[];
    }
  ) => Promise<void>;
  onRequestDelete: (item: YearlyMonthItem) => void;
}) {
  const [title, setTitle] = useState("");
  const [priority, setPriority] = useState<"high" | "medium" | "normal">(
    "normal"
  );
  const [adding, setAdding] = useState(false);
  const [err, setErr] = useState<string | null>(null);

  const [expandedItemId, setExpandedItemId] = useState<string | null>(null);
  const [subTitle, setSubTitle] = useState("");

  async function handleAdd(e: React.FormEvent) {
    e.preventDefault();
    setErr(null);
    const parsed = createYearlyMonthItemSchema.safeParse({ title, priority });
    if (!parsed.success) {
      setErr(parsed.error.issues[0]?.message ?? "Tiêu đề không hợp lệ");
      return;
    }
    setAdding(true);
    try {
      await onAddMonthItem(bucket.month, parsed.data.title, parsed.data.priority);
      setTitle("");
      setPriority("normal");
    } catch (e2) {
      setErr(e2 instanceof Error ? e2.message : "Không thể thêm đầu mục");
    } finally {
      setAdding(false);
    }
  }

  async function handleAddSubtask(item: YearlyMonthItem) {
    const parsed = taskTitleSchema.safeParse(subTitle);
    if (!parsed.success) return;
    const nextSubs: YearlyMonthSubtaskInput[] = [
      ...item.subtasks.map((s) => ({
        id: s.id,
        title: s.title,
        is_completed: s.is_completed,
      })),
      { title: parsed.data, is_completed: false },
    ];
    await onUpdateMonthItem(item.id, { subtasks: nextSubs });
    setSubTitle("");
  }

  async function handleToggleSubtask(
    item: YearlyMonthItem,
    subtaskId: string,
    isCompleted: boolean
  ) {
    const nextSubs: YearlyMonthSubtaskInput[] = item.subtasks.map((s) => ({
      id: s.id,
      title: s.title,
      is_completed: s.id === subtaskId ? isCompleted : s.is_completed,
    }));
    await onUpdateMonthItem(item.id, { subtasks: nextSubs });
  }

  async function handleRemoveSubtask(item: YearlyMonthItem, subtaskId: string) {
    const nextSubs: YearlyMonthSubtaskInput[] = item.subtasks
      .filter((s) => s.id !== subtaskId)
      .map((s) => ({
        id: s.id,
        title: s.title,
        is_completed: s.is_completed,
      }));
    await onUpdateMonthItem(item.id, { subtasks: nextSubs });
  }

  return (
    <article className="dn-card flex flex-col gap-3 p-4">
      <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-2">
        <h3 className="text-sm font-bold text-[var(--text-primary)]">
          Tháng {bucket.month}
        </h3>
        <span className="text-[11px] text-[var(--text-secondary)]">
          {bucket.items.length} mục · {bucket.goal_deadlines.length} hạn
        </span>
      </div>

      {/* Auto-attached Goal & Step Deadlines with Flag Icons & Red Overdue Alert */}
      {bucket.goal_deadlines.length > 0 && (
        <div className="space-y-1.5">
          {bucket.goal_deadlines.map((dl) => (
            <div
              key={`${dl.entity_type}-${dl.goal_id}-${dl.step_id ?? "g"}`}
              className={`flex items-center justify-between gap-2 rounded-lg px-2.5 py-1.5 text-[11px] font-semibold ${
                dl.is_overdue
                  ? "border border-[var(--danger)]/40 bg-red-50 text-[var(--danger)]"
                  : "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
              }`}
            >
              <span className="flex min-w-0 items-center gap-1.5">
                <Flag className="h-3 w-3 shrink-0" />
                <span className="truncate">{dl.title}</span>
              </span>
              <span className="shrink-0">
                {dl.due_date.slice(5)} · {dl.progress_pct}%
              </span>
            </div>
          ))}
        </div>
      )}

      {/* Monthly Items */}
      <div className="min-h-[60px] flex-1 space-y-2">
        {bucket.items.length === 0 ? (
          <p className="text-xs text-[var(--text-secondary)]">
            Chưa có đầu mục tháng {bucket.month}.
          </p>
        ) : (
          bucket.items.map((item) => (
            <div
              key={item.id}
              className="rounded-xl border border-[var(--border-subtle)] p-2.5"
            >
              <div className="flex items-start justify-between gap-2">
                <TaskCheckbox
                  id={`ym-${item.id}`}
                  checked={item.is_completed}
                  onChange={(next) =>
                    void onUpdateMonthItem(item.id, { is_completed: next })
                  }
                  label={item.title}
                  className="flex-1"
                />
                <div className="flex shrink-0 items-center gap-1">
                  <span
                    className={`rounded px-1.5 py-0.5 text-[10px] font-semibold ${PRIORITY_BADGE[item.priority]}`}
                  >
                    {PRIORITY_LABEL[item.priority]}
                  </span>
                  <button
                    type="button"
                    aria-label={`Xóa đầu mục ${item.title}`}
                    onClick={() => onRequestDelete(item)}
                    className="rounded p-1 text-[var(--text-secondary)] hover:text-[var(--danger)]"
                  >
                    <Trash2 className="h-3.5 w-3.5" />
                  </button>
                </div>
              </div>

              {/* Item Progress Bar & Subtasks toggle */}
              <div className="mt-1.5 pl-8">
                <div className="flex items-center justify-between text-[11px] text-[var(--text-secondary)]">
                  <button
                    type="button"
                    onClick={() =>
                      setExpandedItemId((curr) =>
                        curr === item.id ? null : item.id
                      )
                    }
                    className="font-medium hover:underline"
                  >
                    {item.subtasks.length > 0
                      ? `Việc con (${item.subtasks.filter((s) => s.is_completed).length}/${item.subtasks.length})`
                      : "+ Việc con"}
                  </button>
                  <span className="font-semibold text-[var(--accent-primary)]">
                    {item.progress_pct}%
                  </span>
                </div>
                <div className="mt-1 h-1.5 w-full overflow-hidden rounded-full bg-[var(--bg-muted)]">
                  <div
                    className="h-full rounded-full bg-[var(--accent-primary)] transition-all"
                    style={{ width: `${item.progress_pct}%` }}
                  />
                </div>
              </div>

              {expandedItemId === item.id && (
                <div className="mt-2 space-y-1.5 border-t border-[var(--border-subtle)] pt-2 pl-8">
                  {item.subtasks.map((sub) => (
                    <div
                      key={sub.id}
                      className="flex items-center justify-between gap-1.5"
                    >
                      <TaskCheckbox
                        id={`yms-${sub.id}`}
                        checked={sub.is_completed}
                        onChange={(next) =>
                          void handleToggleSubtask(item, sub.id, next)
                        }
                        label={sub.title}
                        className="flex-1"
                      />
                      <button
                        type="button"
                        aria-label="Xóa việc con"
                        onClick={() => void handleRemoveSubtask(item, sub.id)}
                        className="p-0.5 text-[var(--text-secondary)] hover:text-[var(--danger)]"
                      >
                        <X className="h-3 w-3" />
                      </button>
                    </div>
                  ))}
                  <div className="flex gap-1.5 pt-1">
                    <input
                      type="text"
                      value={subTitle}
                      onChange={(e) => setSubTitle(e.target.value)}
                      placeholder="Thêm việc con..."
                      className="dn-input flex-1 px-2 py-1 text-xs"
                    />
                    <button
                      type="button"
                      onClick={() => void handleAddSubtask(item)}
                      className="dn-btn bg-[var(--bg-muted)] px-2 py-1 text-xs font-semibold"
                    >
                      Thêm
                    </button>
                  </div>
                </div>
              )}
            </div>
          ))
        )}
      </div>

      {/* Add Monthly Item Form */}
      <form onSubmit={handleAdd} className="flex gap-1.5 border-t border-[var(--border-subtle)] pt-2">
        <input
          type="text"
          value={title}
          onChange={(e) => setTitle(e.target.value)}
          maxLength={200}
          placeholder={`Thêm đầu mục tháng ${bucket.month}...`}
          className="dn-input min-w-0 flex-1 px-2.5 py-1 text-xs"
        />
        <select
          aria-label={`Ưu tiên tháng ${bucket.month}`}
          value={priority}
          onChange={(e) =>
            setPriority(e.target.value as "high" | "medium" | "normal")
          }
          className="dn-input px-1.5 py-1 text-xs"
        >
          <option value="normal">Thường</option>
          <option value="medium">TB</option>
          <option value="high">Cao</option>
        </select>
        <button
          type="submit"
          disabled={adding}
          aria-label={`Thêm đầu mục tháng ${bucket.month}`}
          className="dn-btn-primary px-2 py-1 text-xs disabled:opacity-60"
        >
          <Plus className="h-3.5 w-3.5" />
        </button>
      </form>
      {err && <p className="text-[11px] text-[var(--danger)]">{err}</p>}
    </article>
  );
}
