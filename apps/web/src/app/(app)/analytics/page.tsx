"use client";

import React, { useCallback, useEffect, useState } from "react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  Cell,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import {
  ArrowDownRight,
  ArrowUpRight,
  Award,
  CheckCircle2,
  Download,
  Flame,
  Gauge,
  Timer,
} from "lucide-react";

import { formatFocusMinutesLabel } from "@/domain/focus";
import { getLocalDateIso } from "@/domain/task";
import {
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import {
  apiClient,
  type AnalyticsOverviewResponse,
  type AnalyticsRange,
} from "@/repository/api-client";

const TIMEFRAMES: { value: AnalyticsRange; label: string }[] = [
  { value: "4w", label: "4 tuần" },
  { value: "8w", label: "8 tuần" },
  { value: "12w", label: "12 tuần" },
  { value: "6m", label: "6 tháng" },
  { value: "1y", label: "1 năm" },
];

function DeltaBadge({
  value,
  suffix = "%",
}: {
  value: number;
  suffix?: string;
}) {
  if (value === 0) {
    return (
      <span className="inline-flex items-center rounded-full bg-[var(--bg-muted)] px-2 py-0.5 text-[11px] font-semibold text-[var(--text-secondary)]">
        0{suffix} so với kỳ trước
      </span>
    );
  }
  const positive = value > 0;
  return (
    <span
      className={`inline-flex items-center gap-0.5 rounded-full px-2 py-0.5 text-[11px] font-semibold tabular-nums ${
        positive
          ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
          : "bg-red-50 text-[var(--danger)]"
      }`}
    >
      {positive ? (
        <ArrowUpRight className="h-3 w-3" />
      ) : (
        <ArrowDownRight className="h-3 w-3" />
      )}
      {positive ? "+" : ""}
      {value}
      {suffix} kỳ trước
    </span>
  );
}

export default function AnalyticsPage() {
  const todayIso = getLocalDateIso();
  const [range, setRange] = useState<AnalyticsRange>("4w");
  const [overview, setOverview] = useState<AnalyticsOverviewResponse | null>(null);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);
  const [isExporting, setIsExporting] = useState(false);
  const [exportMessage, setExportMessage] = useState<string | null>(null);

  const loadAnalytics = useCallback(
    async (selectedRange: AnalyticsRange) => {
      setIsLoading(true);
      setError(null);
      try {
        const res = await apiClient.analytics.getOverview(selectedRange, todayIso);
        setOverview(res);
      } catch (err) {
        setError(
          err instanceof Error
            ? err.message
            : "Không thể tải báo cáo thống kê năng suất."
        );
      } finally {
        setIsLoading(false);
      }
    },
    [todayIso]
  );

  useEffect(() => {
    void loadAnalytics(range);
  }, [range, loadAnalytics]);

  async function handleExportExcel() {
    if (isExporting) return;
    setIsExporting(true);
    setExportMessage(null);
    try {
      const blob = await apiClient.analytics.downloadExcelBlob();
      const url = URL.createObjectURL(blob);
      const a = document.createElement("a");
      a.href = url;
      a.download = `daynook-export-${todayIso}.xlsx`;
      document.body.appendChild(a);
      a.click();
      a.remove();
      URL.revokeObjectURL(url);
      setExportMessage("Đã xuất tệp Excel (.xlsx) đầy đủ 6 phân hệ thành công!");
    } catch (err) {
      setExportMessage(
        err instanceof Error ? err.message : "Xuất Excel thất bại."
      );
    } finally {
      setIsExporting(false);
    }
  }

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-[var(--text-primary)]">
            Thống kê năng suất
          </h1>
          <p className="text-sm text-[var(--text-secondary)]">
            Tổng hợp đa chu kỳ so với kỳ liền trước, phân tích hiệu suất Thứ 2 – Chủ nhật và sao lưu Excel.
          </p>
        </div>

        <button
          type="button"
          disabled={isExporting}
          onClick={() => void handleExportExcel()}
          className="inline-flex items-center gap-2 rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-sm font-semibold text-white transition hover:opacity-90 disabled:opacity-55"
        >
          <Download className="h-4 w-4" />
          {isExporting ? "Đang tạo tệp Excel..." : "Xuất dữ liệu Excel (.xlsx)"}
        </button>
      </header>

      {exportMessage && (
        <div
          role="status"
          className="rounded-xl border border-[var(--accent-primary)]/30 bg-[var(--accent-soft)] px-4 py-2.5 text-xs font-medium text-[var(--accent-primary)]"
        >
          {exportMessage}
        </div>
      )}

      {/* 5 Timeframe Filter Bar */}
      <div
        role="tablist"
        aria-label="Khung thời gian thống kê năng suất"
        className="inline-flex flex-wrap gap-1 rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-1 text-xs"
      >
        {TIMEFRAMES.map((tf) => (
          <button
            key={tf.value}
            type="button"
            role="tab"
            aria-selected={range === tf.value}
            onClick={() => setRange(tf.value)}
            className={`rounded-xl px-3.5 py-2 font-semibold transition ${
              range === tf.value
                ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            {tf.label}
          </button>
        ))}
      </div>

      {isLoading && <TodaySkeleton />}

      {!isLoading && error && (
        <ErrorStateCard
          message={error}
          onRetry={() => void loadAnalytics(range)}
        />
      )}

      {!isLoading && !error && overview && (
        <>
          {/* Period Comparison KPI Cards */}
          <section className="grid grid-cols-1 gap-4 sm:grid-cols-2 lg:grid-cols-4">
            <div className="dn-card space-y-2 p-4">
              <div className="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                <span>Điểm tổng hợp (0–100)</span>
                <Gauge className="h-4 w-4 text-[var(--accent-primary)]" />
              </div>
              <p className="text-2xl font-bold text-[var(--text-primary)] tabular-nums">
                {overview.current_period.composite_score}
                <span className="text-sm font-normal text-[var(--text-secondary)]">
                  /100
                </span>
              </p>
              <DeltaBadge value={overview.delta_pct.composite_score_delta} suffix=" điểm" />
            </div>

            <div className="dn-card space-y-2 p-4">
              <div className="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                <span>Hoàn thành công việc</span>
                <CheckCircle2 className="h-4 w-4 text-[var(--accent-primary)]" />
              </div>
              <p className="text-2xl font-bold text-[var(--text-primary)] tabular-nums">
                {overview.current_period.task_completion_pct}%
              </p>
              <div className="flex flex-wrap items-center justify-between gap-1 text-[11px] text-[var(--text-secondary)]">
                <span>{overview.current_period.tasks_completed} việc xong</span>
                <DeltaBadge value={overview.delta_pct.tasks_pct_delta} />
              </div>
            </div>

            <div className="dn-card space-y-2 p-4">
              <div className="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                <span>Thói quen công bằng</span>
                <Flame className="h-4 w-4 text-[var(--warning)]" />
              </div>
              <p className="text-2xl font-bold text-[var(--text-primary)] tabular-nums">
                {overview.current_period.habit_completion_pct}%
              </p>
              <DeltaBadge value={overview.delta_pct.habits_pct_delta} />
            </div>

            <div className="dn-card space-y-2 p-4">
              <div className="flex items-center justify-between text-xs text-[var(--text-secondary)]">
                <span>Tổng Tập trung sâu</span>
                <Timer className="h-4 w-4 text-[var(--accent-primary)]" />
              </div>
              <p className="text-2xl font-bold text-[var(--text-primary)] tabular-nums">
                {formatFocusMinutesLabel(overview.current_period.total_focus_minutes)}
              </p>
              <DeltaBadge value={overview.delta_pct.focus_minutes_delta_pct} />
            </div>
          </section>

          {/* Mon-Sun Composite Performance Bar Chart + Best Weekday Highlight */}
          <section className="dn-card p-5">
            <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
              <div>
                <h2 className="text-base font-bold text-[var(--text-primary)]">
                  Hiệu suất theo từng thứ trong tuần (Thứ 2 – Chủ nhật)
                </h2>
                <p className="text-xs text-[var(--text-secondary)]">
                  Điểm tổng hợp chuẩn hóa 0–100 cân bằng đều 3 nguồn có dữ liệu (Công việc, Thói quen công bằng, Tập trung sâu).
                </p>
              </div>
              {overview.best_weekday && (
                <div className="inline-flex items-center gap-1.5 rounded-full bg-[var(--accent-soft)] px-3.5 py-1.5 text-xs font-bold text-[var(--accent-primary)]">
                  <Award className="h-4 w-4" />
                  Ngày hiệu quả nhất: {overview.best_weekday}
                </div>
              )}
            </div>

            <div className="h-64 w-full">
              <ResponsiveContainer width="100%" height="100%">
                <BarChart
                  data={overview.weekday_performance}
                  margin={{ top: 10, right: 12, left: -16, bottom: 0 }}
                >
                  <CartesianGrid strokeDasharray="3 3" stroke="var(--border-subtle)" />
                  <XAxis
                    dataKey="label"
                    tick={{ fontSize: 12, fill: "var(--text-secondary)" }}
                  />
                  <YAxis
                    domain={[0, 100]}
                    tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                  />
                  <Tooltip
                    formatter={(value) => [
                      typeof value === "number" ? `${value}/100` : "0/100",
                      "Điểm tổng hợp",
                    ]}
                    contentStyle={{
                      backgroundColor: "var(--bg-surface)",
                      borderColor: "var(--border-subtle)",
                      borderRadius: "10px",
                      fontSize: "12px",
                    }}
                  />
                  <Bar dataKey="composite_score" radius={[6, 6, 0, 0]}>
                    {overview.weekday_performance.map((row) => {
                      const maxScore = Math.max(
                        ...overview.weekday_performance.map((r) => r.composite_score)
                      );
                      const isBest =
                        maxScore > 0 && row.composite_score === maxScore;
                      return (
                        <Cell
                          key={row.weekday}
                          fill={
                            isBest
                              ? "var(--accent-primary)"
                              : "var(--border-subtle)"
                          }
                        />
                      );
                    })}
                  </Bar>
                </BarChart>
              </ResponsiveContainer>
            </div>

            {/* 3 Component Breakdown Table */}
            <div className="mt-5 overflow-x-auto">
              <table className="w-full border-collapse text-left text-xs">
                <thead>
                  <tr className="border-b border-[var(--border-subtle)] text-[var(--text-secondary)]">
                    <th className="px-3 py-2 font-semibold">Thứ</th>
                    <th className="px-3 py-2 text-right font-semibold">Điểm tổng hợp</th>
                    <th className="px-3 py-2 text-right font-semibold">Công việc (%)</th>
                    <th className="px-3 py-2 text-right font-semibold">Thói quen công bằng (%)</th>
                    <th className="px-3 py-2 text-right font-semibold">Tập trung TB / ngày</th>
                  </tr>
                </thead>
                <tbody>
                  {overview.weekday_performance.map((row) => (
                    <tr
                      key={row.weekday}
                      className="border-b border-[var(--border-subtle)]/60 last:border-b-0"
                    >
                      <td className="px-3 py-2.5 font-semibold text-[var(--text-primary)]">
                        {row.label}
                      </td>
                      <td className="px-3 py-2.5 text-right font-bold text-[var(--accent-primary)] tabular-nums">
                        {row.composite_score}
                      </td>
                      <td className="px-3 py-2.5 text-right tabular-nums">
                        {row.task_completion_pct !== null
                          ? `${row.task_completion_pct}%`
                          : "—"}
                      </td>
                      <td className="px-3 py-2.5 text-right tabular-nums">
                        {row.habit_completion_pct !== null
                          ? `${row.habit_completion_pct}%`
                          : "—"}
                      </td>
                      <td className="px-3 py-2.5 text-right tabular-nums text-[var(--text-secondary)]">
                        {row.avg_focus_minutes} phút
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          </section>
        </>
      )}
    </div>
  );
}
