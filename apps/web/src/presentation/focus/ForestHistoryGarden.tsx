"use client";

import React, { useState } from "react";
import { CalendarDays, Trees } from "lucide-react";

import { formatFocusMinutesLabel } from "@/domain/focus";
import { STAGE_NAMES, type TreeSpecies } from "@/domain/forest";
import { MiniTreeBadge } from "@/presentation/focus/TreeArtwork";
import type { FocusChartPoint } from "@/repository/api-client";

export interface ForestHistoryGardenProps {
  historyDays: FocusChartPoint[];
  species: TreeSpecies;
}

export function ForestHistoryGarden({
  historyDays,
  species,
}: ForestHistoryGardenProps) {
  const [windowSize, setWindowSize] = useState<7 | 30>(7);

  const visibleDays =
    windowSize === 7 ? historyDays.slice(-7) : historyDays.slice(-30);
  const activeDaysCount = visibleDays.filter((d) => d.minutes > 0).length;
  const fullGrownCount = visibleDays.filter(
    (d) => d.stage === "bloom" || d.stage === "fruit" || d.stage === "forest"
  ).length;

  return (
    <section className="dn-card p-5">
      <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
        <div>
          <h2 className="flex items-center gap-2 text-base font-bold text-[var(--text-primary)]">
            <Trees className="h-4 w-4 text-[var(--accent-primary)]" />
            Vườn lịch sử các ngày trước
          </h2>
          <p className="text-xs text-[var(--text-secondary)]">
            {activeDaysCount}/{visibleDays.length} ngày có tập trung ·{" "}
            {fullGrownCount} ngày cây nở hoa / kết trái ({species.name})
          </p>
        </div>

        <div
          role="tablist"
          aria-label="Khung vườn lịch sử"
          className="inline-flex rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-1 text-xs"
        >
          <button
            type="button"
            role="tab"
            aria-selected={windowSize === 7}
            onClick={() => setWindowSize(7)}
            className={`rounded-lg px-3 py-1 font-semibold transition ${
              windowSize === 7
                ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            7 ngày
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={windowSize === 30}
            onClick={() => setWindowSize(30)}
            className={`rounded-lg px-3 py-1 font-semibold transition ${
              windowSize === 30
                ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            30 ngày
          </button>
        </div>
      </div>

      {visibleDays.length === 0 ? (
        <div className="flex flex-col items-center justify-center py-8 text-center text-xs text-[var(--text-secondary)]">
          <CalendarDays className="mb-2 h-6 w-6 opacity-50" />
          Chưa có lịch sử khu vườn. Hãy hoàn thành phiên tập trung đầu tiên!
        </div>
      ) : (
        <div
          className={
            windowSize === 7
              ? "grid grid-cols-2 gap-2.5 sm:grid-cols-4 lg:grid-cols-7"
              : "grid grid-cols-3 gap-2 sm:grid-cols-5 md:grid-cols-6 lg:grid-cols-10"
          }
        >
          {visibleDays.map((day) => {
            const hasActivity = day.minutes > 0;
            const stageName = hasActivity
              ? STAGE_NAMES[day.stage]
              : "Chưa gieo";
            return (
              <div
                key={day.label}
                title={`${day.label}: ${formatFocusMinutesLabel(day.minutes)} (${stageName})`}
                className={`flex flex-col items-center rounded-xl border p-2 text-center transition ${
                  hasActivity
                    ? "border-[var(--accent-primary)]/30 bg-[var(--accent-soft)]/35"
                    : "border-[var(--border-subtle)]/70 bg-[var(--bg-muted)]/35 opacity-75"
                }`}
              >
                <span className="text-[10px] font-semibold text-[var(--text-secondary)] tabular-nums">
                  {day.label}
                </span>
                <MiniTreeBadge
                  stage={day.stage}
                  species={species}
                  hasActivity={hasActivity}
                />
                <span className="text-[10px] font-bold text-[var(--text-primary)] tabular-nums">
                  {hasActivity ? `${day.minutes}p` : "—"}
                </span>
                {windowSize === 7 && (
                  <span className="truncate text-[10px] text-[var(--text-secondary)]">
                    {stageName}
                  </span>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
