"use client";

import React, { useEffect, useState } from "react";
import { Flag, Plus, Save, TrendingUp } from "lucide-react";
import {
  Bar,
  BarChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";

import {
  formatShortDayVi,
  MAX_WEEKLY_DAY_NOTE_LEN,
  weeklyDayNoteSchema,
  weeklyNoteSchema,
} from "@/domain/goals-planning";
import { getLocalDateIso, taskTitleSchema } from "@/domain/task";
import { TaskCheckbox } from "@/presentation/shared/TaskCheckbox";
import type { Task, WeeklyPlanResponse } from "@/repository/api-client";

export interface WeeklyBoardProps {
  plan: WeeklyPlanResponse;
  blockOrder?: string[];
  onAddInlineTask: (scheduledDate: string, title: string) => Promise<void>;
  onToggleTask: (task: Task, isCompleted: boolean) => Promise<void>;
  onSaveWeeklyNote: (note: string) => Promise<void>;
  onSaveDayNote: (date: string, content: string) => Promise<void>;
}

export function WeeklyBoard({
  plan,
  blockOrder = ["header", "days", "progress"],
  onAddInlineTask,
  onToggleTask,
  onSaveWeeklyNote,
  onSaveDayNote,
}: WeeklyBoardProps) {
  const [weeklyNote, setWeeklyNote] = useState(plan.weekly_note);
  const [savingWeeklyNote, setSavingWeeklyNote] = useState(false);
  const [weeklyNoteError, setWeeklyNoteError] = useState<string | null>(null);
  const todayIso = getLocalDateIso();

  useEffect(() => {
    setWeeklyNote(plan.weekly_note);
    setWeeklyNoteError(null);
  }, [plan.week_start_date, plan.weekly_note]);

  async function handleSaveWeeklyNote() {
    setWeeklyNoteError(null);
    const parsed = weeklyNoteSchema.safeParse({ weekly_note: weeklyNote });
    if (!parsed.success) {
      setWeeklyNoteError(
        parsed.error.issues[0]?.message ?? "Ghi chú tuần không hợp lệ"
      );
      return;
    }
    setSavingWeeklyNote(true);
    try {
      await onSaveWeeklyNote(weeklyNote);
    } finally {
      setSavingWeeklyNote(false);
    }
  }

  const chartData = plan.days.map((day) => {
    const label = formatShortDayVi(day.date);
    return {
      label: label.weekday,
      completion_pct: day.completion_pct,
    };
  });

  return (
    <div className="space-y-5">
      {blockOrder.map((blockId) => {
        if (blockId === "header") {
          return (
            <section key="header" className="dn-card flex flex-col gap-3 p-5">
              <div className="flex items-center justify-between">
                <h2 className="text-sm font-bold">Ghi chú trọng tâm cả tuần</h2>
                <button
                  type="button"
                  disabled={savingWeeklyNote || weeklyNote === plan.weekly_note}
                  onClick={() => void handleSaveWeeklyNote()}
                  className="dn-btn inline-flex items-center gap-1.5 bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-semibold disabled:opacity-50"
                >
                  <Save className="h-3.5 w-3.5" />
                  {savingWeeklyNote ? "Đang lưu..." : "Lưu ghi chú"}
                </button>
              </div>
              <textarea
                aria-label="Ghi chú tuần"
                rows={4}
                value={weeklyNote}
                onChange={(e) => setWeeklyNote(e.target.value)}
                placeholder="Đặt mục tiêu ưu tiên số 1 cho tuần này..."
                className="dn-input w-full resize-y p-3 text-sm"
              />
              {weeklyNoteError && (
                <p role="alert" className="text-xs text-[var(--danger)]">
                  {weeklyNoteError}
                </p>
              )}
            </section>
          );
        }

        if (blockId === "progress") {
          return (
            <section
              key="progress"
              className="dn-card flex flex-col justify-between gap-3 p-5"
            >
              <div>
                <div className="flex items-center justify-between gap-2">
                  <h2 className="flex items-center gap-1.5 text-sm font-bold">
                    <TrendingUp className="h-4 w-4 text-[var(--accent-primary)]" />
                    Tiến độ 7 ngày & So sánh tuần trước
                  </h2>
                  <span className="text-xs font-bold text-[var(--accent-primary)]">
                    Tuần này: {plan.current_week_completion_pct}% · Tuần trước:{" "}
                    {plan.previous_week_completion_pct}%
                  </span>
                </div>
                <p className="mt-1 text-xs text-[var(--text-secondary)]">
                  {plan.comparison_commentary}
                </p>
              </div>

              <div className="h-32 w-full">
                <ResponsiveContainer width="100%" height="100%">
                  <BarChart
                    data={chartData}
                    margin={{ top: 6, right: 8, left: -24, bottom: 0 }}
                  >
                    <XAxis
                      dataKey="label"
                      tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                    />
                    <YAxis
                      domain={[0, 100]}
                      tick={{ fontSize: 10, fill: "var(--text-secondary)" }}
                    />
                    <Tooltip
                      formatter={(v: number | string) => [`${v}%`, "Hoàn thành"]}
                    />
                    <Bar
                      dataKey="completion_pct"
                      fill="var(--accent-primary)"
                      radius={[5, 5, 0, 0]}
                    />
                  </BarChart>
                </ResponsiveContainer>
              </div>
            </section>
          );
        }

        if (blockId === "days") {
          return (
            <div
              key="days"
              className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-4"
            >
              {plan.days.map((day) => (
                <WeeklyDayCardItem
                  key={day.date}
                  day={day}
                  isToday={day.date === todayIso}
                  onAddInlineTask={onAddInlineTask}
                  onToggleTask={onToggleTask}
                  onSaveDayNote={onSaveDayNote}
                />
              ))}
            </div>
          );
        }

        return null;
      })}
    </div>
  );
}

function WeeklyDayCardItem({
  day,
  isToday,
  onAddInlineTask,
  onToggleTask,
  onSaveDayNote,
}: {
  day: WeeklyPlanResponse["days"][number];
  isToday: boolean;
  onAddInlineTask: (scheduledDate: string, title: string) => Promise<void>;
  onToggleTask: (task: Task, isCompleted: boolean) => Promise<void>;
  onSaveDayNote: (date: string, content: string) => Promise<void>;
}) {
  const { weekday, dayMonth } = formatShortDayVi(day.date);
  const [newTaskTitle, setNewTaskTitle] = useState("");
  const [adding, setAdding] = useState(false);
  const [taskErr, setTaskErr] = useState<string | null>(null);

  const [dayNote, setDayNote] = useState(day.day_note);
  const [savingNote, setSavingNote] = useState(false);
  const [noteErr, setNoteErr] = useState<string | null>(null);

  useEffect(() => {
    setDayNote(day.day_note);
    setNoteErr(null);
  }, [day.date, day.day_note]);

  async function handleAddTask(e: React.FormEvent) {
    e.preventDefault();
    setTaskErr(null);
    const parsed = taskTitleSchema.safeParse(newTaskTitle);
    if (!parsed.success) {
      setTaskErr(parsed.error.issues[0]?.message ?? "Tiêu đề không hợp lệ");
      return;
    }
    setAdding(true);
    try {
      await onAddInlineTask(day.date, parsed.data);
      setNewTaskTitle("");
    } catch (err) {
      setTaskErr(err instanceof Error ? err.message : "Không thể thêm việc");
    } finally {
      setAdding(false);
    }
  }

  async function handleSaveNote() {
    setNoteErr(null);
    const parsed = weeklyDayNoteSchema.safeParse({ content: dayNote });
    if (!parsed.success) {
      setNoteErr(parsed.error.issues[0]?.message ?? "Vượt quá 1.000 ký tự");
      return;
    }
    setSavingNote(true);
    try {
      await onSaveDayNote(day.date, dayNote);
    } catch (err) {
      setNoteErr(err instanceof Error ? err.message : "Không thể lưu ghi chú");
    } finally {
      setSavingNote(false);
    }
  }

  const overLimit = dayNote.length > MAX_WEEKLY_DAY_NOTE_LEN;

  return (
    <article
      className={`dn-card flex flex-col gap-3 p-4 ${
        isToday ? "border-[var(--accent-primary)]" : ""
      }`}
    >
      <div className="flex items-center justify-between border-b border-[var(--border-subtle)] pb-2">
        <div>
          <p className="text-sm font-bold text-[var(--text-primary)]">
            {weekday}{" "}
            <span className="font-normal text-[var(--text-secondary)]">
              ({dayMonth})
            </span>
          </p>
        </div>
        <span
          className={`rounded-full px-2 py-0.5 text-[11px] font-bold ${
            isToday
              ? "bg-[var(--accent-primary)] text-white"
              : "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
          }`}
        >
          {isToday ? "Hôm nay · " : ""}
          {day.completion_pct}%
        </span>
      </div>

      {/* Automatic Goal & Step Deadline Flags */}
      {day.deadline_flags.length > 0 && (
        <div className="space-y-1">
          {day.deadline_flags.map((flag) => (
            <div
              key={`${flag.entity_type}-${flag.entity_id}`}
              className={`flex items-center gap-1.5 rounded-lg px-2 py-1 text-[11px] font-semibold ${
                flag.is_overdue
                  ? "bg-red-50 text-[var(--danger)]"
                  : "bg-amber-50 text-[var(--warning)]"
              }`}
            >
              <Flag className="h-3 w-3 shrink-0" />
              <span className="truncate">{flag.title}</span>
            </div>
          ))}
        </div>
      )}

      {/* Day Tasks */}
      <div className="min-h-[72px] flex-1 space-y-2">
        {day.tasks.length === 0 ? (
          <p className="text-xs text-[var(--text-secondary)]">
            Chưa có việc nào
          </p>
        ) : (
          day.tasks.map((task) => (
            <TaskCheckbox
              key={task.id}
              id={`w-${day.date}-${task.id}`}
              checked={task.is_completed}
              onChange={(next) => void onToggleTask(task, next)}
              label={task.due_time ? `${task.due_time} · ${task.title}` : task.title}
            />
          ))
        )}
      </div>

      {/* Direct Inline Task Input */}
      <form onSubmit={handleAddTask} className="flex gap-1.5">
        <input
          type="text"
          value={newTaskTitle}
          onChange={(e) => setNewTaskTitle(e.target.value)}
          maxLength={200}
          placeholder="Thêm việc nhanh..."
          className="dn-input min-w-0 flex-1 px-2.5 py-1 text-xs"
        />
        <button
          type="submit"
          disabled={adding}
          aria-label={`Thêm việc ngày ${day.date}`}
          className="dn-btn-primary px-2 py-1 text-xs disabled:opacity-60"
        >
          <Plus className="h-3.5 w-3.5" />
        </button>
      </form>
      {taskErr && <p className="text-[11px] text-[var(--danger)]">{taskErr}</p>}

      {/* Per-day Note with Live 1,000-char Counter */}
      <div className="space-y-1 border-t border-[var(--border-subtle)] pt-2">
        <textarea
          aria-label={`Ghi chú ngày ${day.date}`}
          rows={2}
          value={dayNote}
          onChange={(e) => setDayNote(e.target.value)}
          placeholder="Ghi chú ngày (tối đa 1.000 ký tự)..."
          className="dn-input w-full resize-none p-2 text-xs"
        />
        <div className="flex items-center justify-between text-[11px]">
          <span
            className={
              overLimit
                ? "font-bold text-[var(--danger)]"
                : "text-[var(--text-secondary)]"
            }
          >
            {dayNote.length}/{MAX_WEEKLY_DAY_NOTE_LEN}
          </span>
          <button
            type="button"
            disabled={savingNote || overLimit || dayNote === day.day_note}
            onClick={() => void handleSaveNote()}
            className="font-semibold text-[var(--accent-primary)] hover:underline disabled:opacity-40"
          >
            {savingNote ? "Đang lưu..." : "Lưu"}
          </button>
        </div>
        {noteErr && (
          <p role="alert" className="text-[11px] text-[var(--danger)]">
            {noteErr}
          </p>
        )}
      </div>
    </article>
  );
}
