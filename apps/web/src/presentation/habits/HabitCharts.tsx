"use client";

import React, { useMemo, useState } from "react";
import {
  Bar,
  BarChart,
  CartesianGrid,
  Line,
  LineChart,
  ReferenceLine,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";
import { BarChart3, LineChart as LineChartIcon, Table as TableIcon, Target } from "lucide-react";

import {
  formatDistanceToTarget,
  formatFairPct,
  formatTargetRule,
} from "@/domain/habits";
import type { HabitMonthItem } from "@/repository/api-client";

type ChartViewMode = "line" | "bar" | "table";

export interface HabitChartsProps {
  month: string;
  habits: HabitMonthItem[];
}

interface DailyFairPoint {
  date: string;
  dayLabel: string;
  scheduled: number;
  completed: number;
  pct: number | null;
}

export function HabitCharts({ month, habits }: HabitChartsProps) {
  const [viewMode, setViewMode] = useState<ChartViewMode>("line");

  const dailySeries: DailyFairPoint[] = useMemo(() => {
    const firstHabit = habits[0];
    if (!firstHabit) return [];

    return firstHabit.logs.map((cell, idx) => {
      let scheduled = 0;
      let completed = 0;
      for (const item of habits) {
        const c = item.logs[idx];
        if (!c) continue;
        if (c.is_scheduled) {
          scheduled += 1;
          if (c.is_completed) {
            completed += 1;
          }
        }
      }
      const pct =
        scheduled > 0 ? Math.round((completed / scheduled) * 1000) / 10 : null;
      return {
        date: cell.log_date,
        dayLabel: cell.log_date.slice(8),
        scheduled,
        completed,
        pct,
      };
    });
  }, [habits]);

  const numericHabits = useMemo(
    () => habits.filter((h) => h.habit.habit_type === "numeric"),
    [habits]
  );

  if (habits.length === 0) {
    return null;
  }

  return (
    <section className="space-y-4">
      {/* Monthly Statistics with 3 view modes: Line / Bar / Table */}
      <div className="dn-card p-5">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-3">
          <div>
            <h2 className="text-base font-bold text-[var(--text-primary)]">
              Thống kê theo tháng ({month.slice(5)}/{month.slice(0, 4)})
            </h2>
            <p className="text-xs text-[var(--text-secondary)]">
              Tỷ lệ hoàn thành hằng ngày tính công bằng (chỉ tính các thói quen tới lịch).
            </p>
          </div>

          <div
            role="tablist"
            aria-label="Chế độ xem thống kê thói quen"
            className="inline-flex rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-1 text-xs"
          >
            <button
              type="button"
              role="tab"
              aria-selected={viewMode === "line"}
              onClick={() => setViewMode("line")}
              className={`inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 font-medium transition ${
                viewMode === "line"
                  ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              <LineChartIcon className="h-3.5 w-3.5" />
              Đường
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={viewMode === "bar"}
              onClick={() => setViewMode("bar")}
              className={`inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 font-medium transition ${
                viewMode === "bar"
                  ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              <BarChart3 className="h-3.5 w-3.5" />
              Cột
            </button>
            <button
              type="button"
              role="tab"
              aria-selected={viewMode === "table"}
              onClick={() => setViewMode("table")}
              className={`inline-flex items-center gap-1.5 rounded-lg px-2.5 py-1.5 font-medium transition ${
                viewMode === "table"
                  ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
                  : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
              }`}
            >
              <TableIcon className="h-3.5 w-3.5" />
              Bảng số liệu
            </button>
          </div>
        </div>

        {viewMode === "line" && (
          <div className="h-60 w-full">
            <ResponsiveContainer width="100%" height="100%">
              <LineChart data={dailySeries} margin={{ top: 8, right: 12, left: -16, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="var(--border-subtle)" />
                <XAxis
                  dataKey="dayLabel"
                  tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                />
                <YAxis
                  domain={[0, 100]}
                  tickFormatter={(v: number) => `${v}%`}
                  tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                />
                <Tooltip
                  formatter={(value) => [
                    typeof value === "number" ? `${value}%` : "—",
                    "Hoàn thành",
                  ]}
                  labelFormatter={(label) => `Ngày ${label}/${month.slice(5)}`}
                  contentStyle={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                    borderRadius: "10px",
                    fontSize: "12px",
                  }}
                />
                <Line
                  type="monotone"
                  dataKey="pct"
                  stroke="var(--accent-primary)"
                  strokeWidth={2.5}
                  dot={{ r: 3, fill: "var(--accent-primary)" }}
                  activeDot={{ r: 5 }}
                  connectNulls
                />
              </LineChart>
            </ResponsiveContainer>
          </div>
        )}

        {viewMode === "bar" && (
          <div className="h-60 w-full">
            <ResponsiveContainer width="100%" height="100%">
              <BarChart data={dailySeries} margin={{ top: 8, right: 12, left: -16, bottom: 0 }}>
                <CartesianGrid strokeDasharray="3 3" stroke="var(--border-subtle)" />
                <XAxis
                  dataKey="dayLabel"
                  tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                />
                <YAxis
                  domain={[0, 100]}
                  tickFormatter={(v: number) => `${v}%`}
                  tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                />
                <Tooltip
                  formatter={(value) => [
                    typeof value === "number" ? `${value}%` : "—",
                    "Hoàn thành",
                  ]}
                  labelFormatter={(label) => `Ngày ${label}/${month.slice(5)}`}
                  contentStyle={{
                    backgroundColor: "var(--bg-surface)",
                    borderColor: "var(--border-subtle)",
                    borderRadius: "10px",
                    fontSize: "12px",
                  }}
                />
                <Bar
                  dataKey="pct"
                  fill="var(--accent-primary)"
                  radius={[4, 4, 0, 0]}
                />
              </BarChart>
            </ResponsiveContainer>
          </div>
        )}

        {viewMode === "table" && (
          <div className="overflow-x-auto">
            <table className="w-full border-collapse text-left text-xs">
              <thead>
                <tr className="border-b border-[var(--border-subtle)] text-[var(--text-secondary)]">
                  <th className="px-3 py-2 font-semibold">Thói quen</th>
                  <th className="px-3 py-2 font-semibold">Loại</th>
                  <th className="px-3 py-2 text-right font-semibold">Hoàn thành</th>
                  <th className="px-3 py-2 text-right font-semibold">Tỷ lệ công bằng</th>
                  <th className="px-3 py-2 text-right font-semibold">Chuỗi dài nhất</th>
                  <th className="px-3 py-2 text-right font-semibold">Cách đích</th>
                </tr>
              </thead>
              <tbody>
                {habits.map((item) => (
                  <tr
                    key={item.habit.id}
                    className="border-b border-[var(--border-subtle)]/60 last:border-b-0"
                  >
                    <td className="px-3 py-2.5 font-medium text-[var(--text-primary)]">
                      {item.habit.name}
                    </td>
                    <td className="px-3 py-2.5 text-[var(--text-secondary)]">
                      {item.habit.habit_type === "tick"
                        ? "Tick"
                        : formatTargetRule(
                            item.habit.target_mode,
                            item.habit.target_value,
                            item.habit.unit
                          )}
                    </td>
                    <td className="px-3 py-2.5 text-right tabular-nums">
                      {item.completed_days}/{item.scheduled_days} ngày
                    </td>
                    <td className="px-3 py-2.5 text-right font-semibold text-[var(--accent-primary)] tabular-nums">
                      {formatFairPct(item.fair_completion_pct)}
                    </td>
                    <td className="px-3 py-2.5 text-right tabular-nums">
                      {item.longest_streak} ngày
                    </td>
                    <td className="px-3 py-2.5 text-right text-[var(--text-secondary)]">
                      {item.habit.habit_type === "numeric"
                        ? formatDistanceToTarget(
                            item.distance_to_target,
                            item.habit.unit
                          )
                        : "—"}
                    </td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        )}
      </div>

      {/* Dedicated Numeric Habits Target-Line Charts */}
      {numericHabits.length > 0 && (
        <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
          {numericHabits.map((item) => {
            const targetVal = item.habit.target_value;
            const unitLabel = item.habit.unit ? ` ${item.habit.unit}` : "";
            const chartData = item.logs
              .filter((c) => c.numeric_value !== null)
              .map((c) => ({
                day: c.log_date.slice(8),
                value: c.numeric_value,
              }));

            return (
              <div key={item.habit.id} className="dn-card p-5">
                <div className="mb-3 flex flex-wrap items-start justify-between gap-2">
                  <div>
                    <h3 className="flex items-center gap-1.5 text-sm font-bold text-[var(--text-primary)]">
                      <Target className="h-4 w-4 text-[var(--accent-primary)]" />
                      {item.habit.name}
                    </h3>
                    <p className="text-xs text-[var(--text-secondary)]">
                      Mục tiêu:{" "}
                      {formatTargetRule(
                        item.habit.target_mode,
                        item.habit.target_value,
                        item.habit.unit
                      )}
                      {item.latest_numeric_value !== null && (
                        <>
                          {" "}
                          · Gần nhất:{" "}
                          <span className="font-semibold text-[var(--text-primary)]">
                            {item.latest_numeric_value}
                            {unitLabel}
                          </span>
                        </>
                      )}
                    </p>
                  </div>

                  <span
                    className={`rounded-full px-2.5 py-1 text-xs font-semibold ${
                      item.distance_to_target === 0
                        ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                        : "bg-[var(--bg-muted)] text-[var(--text-primary)]"
                    }`}
                  >
                    {formatDistanceToTarget(item.distance_to_target, item.habit.unit)}
                  </span>
                </div>

                {chartData.length === 0 ? (
                  <p className="py-8 text-center text-xs text-[var(--text-secondary)]">
                    Chưa có giá trị ghi nhận trong tháng này. Bấm vào ô ngày ở bảng trên để nhập số.
                  </p>
                ) : (
                  <div className="h-44 w-full">
                    <ResponsiveContainer width="100%" height="100%">
                      <LineChart
                        data={chartData}
                        margin={{ top: 10, right: 16, left: -12, bottom: 0 }}
                      >
                        <CartesianGrid strokeDasharray="3 3" stroke="var(--border-subtle)" />
                        <XAxis
                          dataKey="day"
                          tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                        />
                        <YAxis
                          tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                          domain={["auto", "auto"]}
                        />
                        <Tooltip
                          formatter={(v) => [
                            typeof v === "number" ? `${v}${unitLabel}` : "—",
                            item.habit.name,
                          ]}
                          labelFormatter={(d) => `Ngày ${d}/${month.slice(5)}`}
                          contentStyle={{
                            backgroundColor: "var(--bg-surface)",
                            borderColor: "var(--border-subtle)",
                            borderRadius: "10px",
                            fontSize: "12px",
                          }}
                        />
                        {targetVal !== null && (
                          <ReferenceLine
                            y={targetVal}
                            stroke="var(--warning)"
                            strokeDasharray="5 4"
                            strokeWidth={2}
                            label={{
                              value: `Đích ${targetVal}${unitLabel}`,
                              position: "insideTopRight",
                              fill: "var(--warning)",
                              fontSize: 11,
                            }}
                          />
                        )}
                        <Line
                          type="monotone"
                          dataKey="value"
                          stroke="var(--accent-primary)"
                          strokeWidth={2.5}
                          dot={{ r: 3.5, fill: "var(--accent-primary)" }}
                        />
                      </LineChart>
                    </ResponsiveContainer>
                  </div>
                )}
              </div>
            );
          })}
        </div>
      )}
    </section>
  );
}
