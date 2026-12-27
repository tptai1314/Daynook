"use client";

import React, { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { CalendarDays, ChevronLeft, ChevronRight, LayoutGrid } from "lucide-react";

import { getMondayOfWeek } from "@/domain/goals-planning";
import { getLocalDateIso, shiftIsoDate } from "@/domain/task";
import { WeeklyBoard } from "@/presentation/planning/WeeklyBoard";
import { BlockReorderModal } from "@/presentation/shared/BlockReorderModal";
import {
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import { apiClient, type Task } from "@/repository/api-client";
import { useTheme } from "@/service/theme-provider";

export default function WeeklyPlanPage() {
  const { blockOrders } = useTheme();
  const [reorderOpen, setReorderOpen] = useState(false);
  const queryClient = useQueryClient();
  const currentMonday = getMondayOfWeek(getLocalDateIso());
  const [weekStart, setWeekStart] = useState<string>(currentMonday);

  const queryKey = ["weekly-plan", weekStart] as const;

  const { data: plan, isLoading, isFetching, error, refetch } = useQuery({
    queryKey,
    queryFn: () => apiClient.plans.getWeekly(weekStart),
    staleTime: 15_000,
  });

  const weekEnd = shiftIsoDate(weekStart, 6);

  async function invalidateRelated() {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey }),
      queryClient.invalidateQueries({ queryKey: ["today"] }),
    ]);
  }

  async function handleAddInlineTask(scheduledDate: string, title: string) {
    await apiClient.today.createTask({
      title,
      scheduled_date: scheduledDate,
      priority: "normal",
    });
    await invalidateRelated();
  }

  async function handleToggleTask(task: Task, isCompleted: boolean) {
    await apiClient.today.updateTask(task.id, { is_completed: isCompleted });
    await invalidateRelated();
  }

  async function handleSaveWeeklyNote(weeklyNote: string) {
    await apiClient.plans.upsertWeeklyNote(weekStart, weeklyNote);
    await queryClient.invalidateQueries({ queryKey });
  }

  async function handleSaveDayNote(date: string, content: string) {
    await apiClient.plans.upsertWeeklyDayNote(date, content);
    await queryClient.invalidateQueries({ queryKey });
  }

  return (
    <div className="space-y-5">
      <header className="dn-card flex flex-wrap items-center justify-between gap-4 p-5">
        <div>
          <div className="flex items-center gap-2 text-[var(--accent-primary)]">
            <CalendarDays className="h-5 w-5" />
            <h1 className="text-xl font-bold text-[var(--text-primary)]">
              Kế hoạch tuần
            </h1>
          </div>
          <p className="mt-0.5 text-sm text-[var(--text-secondary)]">
            Tuần từ Thứ 2 ({weekStart}) đến Chủ nhật ({weekEnd})
          </p>
        </div>

        <div className="flex items-center gap-1.5">
          <button
            type="button"
            onClick={() => setReorderOpen(true)}
            className="dn-btn mr-1 inline-flex items-center gap-1.5 bg-[var(--bg-surface)] px-2.5 py-1.5 text-xs font-medium text-[var(--text-secondary)]"
          >
            <LayoutGrid className="h-3.5 w-3.5" />
            Sắp xếp khối
          </button>
          <button
            type="button"
            aria-label="Tuần trước"
            onClick={() => setWeekStart((w) => shiftIsoDate(w, -7))}
            className="dn-btn bg-[var(--bg-surface)] p-1.5"
          >
            <ChevronLeft className="h-4 w-4" />
          </button>
          {weekStart !== currentMonday && (
            <button
              type="button"
              onClick={() => setWeekStart(currentMonday)}
              className="dn-btn bg-[var(--accent-soft)] px-3 py-1.5 text-xs font-semibold text-[var(--accent-primary)]"
            >
              Tuần hiện tại
            </button>
          )}
          <button
            type="button"
            aria-label="Tuần sau"
            onClick={() => setWeekStart((w) => shiftIsoDate(w, 7))}
            className="dn-btn bg-[var(--bg-surface)] p-1.5"
          >
            <ChevronRight className="h-4 w-4" />
          </button>
        </div>
      </header>

      {error && (
        <ErrorStateCard
          message={
            error instanceof Error
              ? error.message
              : "Không thể tải Kế hoạch tuần."
          }
          isRetrying={isFetching}
          onRetry={() => void refetch()}
        />
      )}

      {isLoading || !plan ? (
        <TodaySkeleton />
      ) : (
        <WeeklyBoard
          plan={plan}
          blockOrder={blockOrders.weekly}
          onAddInlineTask={handleAddInlineTask}
          onToggleTask={handleToggleTask}
          onSaveWeeklyNote={handleSaveWeeklyNote}
          onSaveDayNote={handleSaveDayNote}
        />
      )}

      <BlockReorderModal
        screen="weekly"
        screenTitle="Kế hoạch tuần"
        open={reorderOpen}
        onClose={() => setReorderOpen(false)}
      />
    </div>
  );
}
