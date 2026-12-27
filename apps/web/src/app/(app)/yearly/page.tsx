"use client";

import React, { useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { CalendarRange, ChevronLeft, ChevronRight, LayoutGrid } from "lucide-react";

import { YearlyBoard } from "@/presentation/planning/YearlyBoard";
import { BlockReorderModal } from "@/presentation/shared/BlockReorderModal";
import {
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import {
  apiClient,
  type YearlyMonthSubtaskInput,
} from "@/repository/api-client";
import { useTheme } from "@/service/theme-provider";

export default function YearlyPlanPage() {
  const { blockOrders } = useTheme();
  const [reorderOpen, setReorderOpen] = useState(false);
  const queryClient = useQueryClient();
  const currentYear = new Date().getFullYear();
  const [year, setYear] = useState<number>(currentYear);

  const queryKey = ["yearly-plan", year] as const;

  const { data: plan, isLoading, isFetching, error, refetch } = useQuery({
    queryKey,
    queryFn: () => apiClient.plans.getYearly(year),
    staleTime: 15_000,
  });

  async function invalidateYearly() {
    await queryClient.invalidateQueries({ queryKey });
  }

  async function handleSaveMetadata(keywordOfYear: string, vision: string) {
    await apiClient.plans.upsertYearlyMetadata(year, {
      keyword_of_year: keywordOfYear,
      vision,
    });
    await invalidateYearly();
  }

  async function handleAddMonthItem(
    month: number,
    title: string,
    priority: "high" | "medium" | "normal"
  ) {
    await apiClient.plans.addYearlyMonthItem(year, month, { title, priority });
    await invalidateYearly();
  }

  async function handleUpdateMonthItem(
    itemId: string,
    patch: {
      is_completed?: boolean;
      subtasks?: YearlyMonthSubtaskInput[];
    }
  ) {
    await apiClient.plans.updateYearlyMonthItem(itemId, patch);
    await invalidateYearly();
  }

  async function handleDeleteMonthItem(itemId: string) {
    await apiClient.plans.deleteYearlyMonthItem(itemId);
    await invalidateYearly();
  }

  return (
    <div className="space-y-5">
      <header className="dn-card flex flex-wrap items-center justify-between gap-4 p-5">
        <div>
          <div className="flex items-center gap-2 text-[var(--accent-primary)]">
            <CalendarRange className="h-5 w-5" />
            <h1 className="text-xl font-bold text-[var(--text-primary)]">
              Kế hoạch năm {year}
            </h1>
          </div>
          <p className="mt-0.5 text-sm text-[var(--text-secondary)]">
            Từ khóa của năm, tầm nhìn, danh sách 12 tháng và hạn hoàn thành Mục
            tiêu tự động đồng bộ.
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
            aria-label="Năm trước"
            onClick={() => setYear((y) => Math.max(2000, y - 1))}
            className="dn-btn bg-[var(--bg-surface)] p-1.5"
          >
            <ChevronLeft className="h-4 w-4" />
          </button>
          <span className="min-w-[64px] text-center text-sm font-bold">
            {year}
          </span>
          <button
            type="button"
            aria-label="Năm sau"
            onClick={() => setYear((y) => Math.min(2100, y + 1))}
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
              : "Không thể tải Kế hoạch năm."
          }
          isRetrying={isFetching}
          onRetry={() => void refetch()}
        />
      )}

      {isLoading || !plan ? (
        <TodaySkeleton />
      ) : (
        <YearlyBoard
          plan={plan}
          blockOrder={blockOrders.yearly}
          onSaveMetadata={handleSaveMetadata}
          onAddMonthItem={handleAddMonthItem}
          onUpdateMonthItem={handleUpdateMonthItem}
          onDeleteMonthItem={handleDeleteMonthItem}
        />
      )}

      <BlockReorderModal
        screen="yearly"
        screenTitle="Kế hoạch năm"
        open={reorderOpen}
        onClose={() => setReorderOpen(false)}
      />
    </div>
  );
}
