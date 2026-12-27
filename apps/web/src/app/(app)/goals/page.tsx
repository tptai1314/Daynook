"use client";

import React, { useMemo, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Layers, Plus, Sparkles, Target } from "lucide-react";
import {
  Bar,
  BarChart,
  ResponsiveContainer,
  Tooltip,
  XAxis,
  YAxis,
} from "recharts";

import {
  createGoalSchema,
  createLifeAreaSchema,
  LIFE_AREA_COLORS,
} from "@/domain/goals-planning";
import { getLocalDateIso, shiftIsoDate } from "@/domain/task";
import { GoalCard } from "@/presentation/goals/GoalCard";
import {
  EmptyStateCard,
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import {
  apiClient,
  type GoalDetail,
  type GoalStep,
} from "@/repository/api-client";

export default function GoalsPage() {
  const queryClient = useQueryClient();
  const todayIso = getLocalDateIso();

  const [groupByArea, setGroupByArea] = useState(true);
  const [selectedAreaFilter, setSelectedAreaFilter] = useState<string>("all");

  // Create Goal form state
  const [showGoalForm, setShowGoalForm] = useState(false);
  const [goalAreaId, setGoalAreaId] = useState("");
  const [goalTitle, setGoalTitle] = useState("");
  const [goalDesc, setGoalDesc] = useState("");
  const [goalStart, setGoalStart] = useState(todayIso);
  const [goalDue, setGoalDue] = useState(() => shiftIsoDate(todayIso, 30));
  const [goalError, setGoalError] = useState<string | null>(null);
  const [isCreatingGoal, setIsCreatingGoal] = useState(false);

  // Create Custom Life Area form state
  const [showAreaForm, setShowAreaForm] = useState(false);
  const [areaName, setAreaName] = useState("");
  const [areaColor, setAreaColor] = useState<string>("emerald");
  const [areaError, setAreaError] = useState<string | null>(null);
  const [isCreatingArea, setIsCreatingArea] = useState(false);

  const areasQuery = useQuery({
    queryKey: ["life-areas"],
    queryFn: () => apiClient.goals.listLifeAreas(),
    staleTime: 30_000,
  });

  const goalsQuery = useQuery({
    queryKey: ["goals", todayIso],
    queryFn: () => apiClient.goals.listGoals(todayIso),
    staleTime: 15_000,
  });

  const areas = useMemo(() => areasQuery.data?.areas ?? [], [areasQuery.data]);
  const balance = useMemo(
    () => areasQuery.data?.balance ?? [],
    [areasQuery.data]
  );
  const goals = useMemo(() => goalsQuery.data ?? [], [goalsQuery.data]);

  const areaMap = useMemo(() => {
    const map = new Map(areas.map((a) => [a.id, a]));
    return map;
  }, [areas]);

  const filteredGoals = useMemo(() => {
    if (selectedAreaFilter === "all") return goals;
    return goals.filter((g) => g.life_area_id === selectedAreaFilter);
  }, [goals, selectedAreaFilter]);

  async function invalidateGoalsAndPlans() {
    await Promise.all([
      queryClient.invalidateQueries({ queryKey: ["goals"] }),
      queryClient.invalidateQueries({ queryKey: ["life-areas"] }),
      queryClient.invalidateQueries({ queryKey: ["today"] }),
      queryClient.invalidateQueries({ queryKey: ["weekly-plan"] }),
      queryClient.invalidateQueries({ queryKey: ["yearly-plan"] }),
    ]);
  }

  async function handleCreateArea(e: React.FormEvent) {
    e.preventDefault();
    setAreaError(null);
    const parsed = createLifeAreaSchema.safeParse({
      name: areaName,
      color_token: areaColor,
      icon: "sparkles",
    });
    if (!parsed.success) {
      setAreaError(parsed.error.issues[0]?.message ?? "Tên lĩnh vực không hợp lệ");
      return;
    }

    setIsCreatingArea(true);
    try {
      await apiClient.goals.createLifeArea(parsed.data);
      setAreaName("");
      setShowAreaForm(false);
      await queryClient.invalidateQueries({ queryKey: ["life-areas"] });
    } catch (err) {
      setAreaError(
        err instanceof Error ? err.message : "Không thể tạo lĩnh vực mới"
      );
    } finally {
      setIsCreatingArea(false);
    }
  }

  async function handleCreateGoal(e: React.FormEvent) {
    e.preventDefault();
    setGoalError(null);
    const effectiveAreaId = goalAreaId || areas[0]?.id || "";
    const parsed = createGoalSchema.safeParse({
      life_area_id: effectiveAreaId,
      title: goalTitle,
      description: goalDesc,
      start_date: goalStart,
      due_date: goalDue,
    });
    if (!parsed.success) {
      setGoalError(
        parsed.error.issues[0]?.message ?? "Thông tin mục tiêu chưa hợp lệ"
      );
      return;
    }

    setIsCreatingGoal(true);
    try {
      await apiClient.goals.createGoal(parsed.data);
      setGoalTitle("");
      setGoalDesc("");
      setShowGoalForm(false);
      await invalidateGoalsAndPlans();
    } catch (err) {
      setGoalError(
        err instanceof Error ? err.message : "Không thể tạo mục tiêu"
      );
    } finally {
      setIsCreatingGoal(false);
    }
  }

  async function handleToggleGoalStatus(
    goal: GoalDetail,
    nextStatus: "active" | "completed"
  ) {
    await apiClient.goals.updateGoal(goal.id, { status: nextStatus });
    await invalidateGoalsAndPlans();
  }

  async function handleDeleteGoal(goal: GoalDetail) {
    await apiClient.goals.deleteGoal(goal.id);
    await invalidateGoalsAndPlans();
  }

  async function handleAddStep(
    goalId: string,
    title: string,
    dueDate: string | null
  ) {
    await apiClient.goals.addStep(goalId, { title, due_date: dueDate });
    await invalidateGoalsAndPlans();
  }

  async function handleToggleStep(
    goalId: string,
    step: GoalStep,
    isCompleted: boolean
  ) {
    await apiClient.goals.updateStep(goalId, step.id, {
      is_completed: isCompleted,
    });
    await invalidateGoalsAndPlans();
  }

  async function handleDeleteStep(goalId: string, stepId: string) {
    await apiClient.goals.deleteStep(goalId, stepId);
    await invalidateGoalsAndPlans();
  }

  async function handlePushStepToDay(
    goalId: string,
    stepId: string,
    scheduledDate: string
  ) {
    await apiClient.goals.pushStepToDay(goalId, stepId, scheduledDate);
    await invalidateGoalsAndPlans();
  }

  const isLoading = areasQuery.isLoading || goalsQuery.isLoading;
  const error = areasQuery.error || goalsQuery.error;

  return (
    <div className="space-y-5">
      {/* Header */}
      <header className="dn-card flex flex-wrap items-center justify-between gap-4 p-5">
        <div>
          <div className="flex items-center gap-2 text-[var(--accent-primary)]">
            <Target className="h-5 w-5" />
            <h1 className="text-xl font-bold text-[var(--text-primary)]">
              Mục tiêu & Tầm nhìn
            </h1>
          </div>
          <p className="mt-0.5 text-sm text-[var(--text-secondary)]">
            Quản lý 6 lĩnh vực mặc định & tùy chỉnh, theo dõi tiến độ song song
            thời gian và đồng bộ 2 chiều sang Hôm nay.
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2">
          <button
            type="button"
            aria-pressed={groupByArea}
            onClick={() => setGroupByArea((v) => !v)}
            className="dn-btn inline-flex items-center gap-1.5 bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-semibold text-[var(--text-primary)]"
          >
            <Layers className="h-3.5 w-3.5" />
            {groupByArea ? "Đang gom theo lĩnh vực" : "Hiển thị danh sách phẳng"}
          </button>

          <button
            type="button"
            onClick={() => setShowAreaForm((v) => !v)}
            className="dn-btn inline-flex items-center gap-1.5 bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-semibold text-[var(--text-primary)]"
          >
            <Sparkles className="h-3.5 w-3.5" />
            Thêm lĩnh vực
          </button>

          <button
            type="button"
            onClick={() => {
              if (!goalAreaId && areas[0]) {
                setGoalAreaId(areas[0].id);
              }
              setShowGoalForm((v) => !v);
            }}
            className="dn-btn-primary inline-flex items-center gap-1.5 px-3.5 py-1.5 text-xs font-semibold"
          >
            <Plus className="h-4 w-4" />
            Tạo mục tiêu
          </button>
        </div>
      </header>

      {/* Create Custom Life Area Form */}
      {showAreaForm && (
        <form onSubmit={handleCreateArea} className="dn-card space-y-3 p-5">
          <h2 className="text-sm font-bold">Tạo lĩnh vực cuộc sống mới</h2>
          <div className="flex flex-col gap-3 sm:flex-row">
            <input
              type="text"
              value={areaName}
              onChange={(e) => setAreaName(e.target.value)}
              maxLength={60}
              placeholder="Ví dụ: Sáng tạo, Du lịch, Đọc sách..."
              className="dn-input flex-1 px-3 py-2 text-sm"
            />
            <select
              aria-label="Màu lĩnh vực"
              value={areaColor}
              onChange={(e) => setAreaColor(e.target.value)}
              className="dn-input px-3 py-2 text-sm"
            >
              {LIFE_AREA_COLORS.map((c) => (
                <option key={c.token} value={c.token}>
                  {c.label}
                </option>
              ))}
            </select>
            <button
              type="submit"
              disabled={isCreatingArea}
              className="dn-btn-primary px-4 py-2 text-sm font-semibold disabled:opacity-60"
            >
              {isCreatingArea ? "Đang lưu..." : "Lưu lĩnh vực"}
            </button>
          </div>
          {areaError && (
            <p role="alert" className="text-xs text-[var(--danger)]">
              {areaError}
            </p>
          )}
        </form>
      )}

      {/* Create Goal Form */}
      {showGoalForm && (
        <form onSubmit={handleCreateGoal} className="dn-card space-y-3 p-5">
          <h2 className="text-sm font-bold">Thêm mục tiêu mới</h2>
          <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
            <div>
              <label
                htmlFor="goal-title"
                className="mb-1 block text-xs font-medium"
              >
                Tên mục tiêu
              </label>
              <input
                id="goal-title"
                type="text"
                value={goalTitle}
                onChange={(e) => setGoalTitle(e.target.value)}
                maxLength={200}
                placeholder="Ví dụ: Chạy bộ 100km trong tháng này"
                className="dn-input w-full px-3 py-2 text-sm"
              />
            </div>

            <div>
              <label
                htmlFor="goal-area"
                className="mb-1 block text-xs font-medium"
              >
                Lĩnh vực
              </label>
              <select
                id="goal-area"
                value={goalAreaId || areas[0]?.id || ""}
                onChange={(e) => setGoalAreaId(e.target.value)}
                className="dn-input w-full px-3 py-2 text-sm"
              >
                {areas.map((a) => (
                  <option key={a.id} value={a.id}>
                    {a.name}
                  </option>
                ))}
              </select>
            </div>

            <div>
              <label
                htmlFor="goal-start"
                className="mb-1 block text-xs font-medium"
              >
                Ngày bắt đầu
              </label>
              <input
                id="goal-start"
                type="date"
                value={goalStart}
                onChange={(e) => setGoalStart(e.target.value)}
                className="dn-input w-full px-3 py-2 text-sm"
              />
            </div>

            <div>
              <label
                htmlFor="goal-due"
                className="mb-1 block text-xs font-medium"
              >
                Hạn hoàn thành
              </label>
              <input
                id="goal-due"
                type="date"
                value={goalDue}
                onChange={(e) => setGoalDue(e.target.value)}
                className="dn-input w-full px-3 py-2 text-sm"
              />
            </div>
          </div>

          <div>
            <label
              htmlFor="goal-desc"
              className="mb-1 block text-xs font-medium"
            >
              Mô tả & Lý do quan trọng (không bắt buộc)
            </label>
            <textarea
              id="goal-desc"
              rows={2}
              value={goalDesc}
              onChange={(e) => setGoalDesc(e.target.value)}
              maxLength={2000}
              placeholder="Ghi ngắn gọn ý nghĩa của mục tiêu này..."
              className="dn-input w-full px-3 py-2 text-sm"
            />
          </div>

          {goalError && (
            <p role="alert" className="text-xs text-[var(--danger)]">
              {goalError}
            </p>
          )}

          <div className="flex justify-end gap-2">
            <button
              type="button"
              onClick={() => setShowGoalForm(false)}
              className="dn-btn bg-[var(--bg-surface)] px-3.5 py-2 text-xs font-semibold"
            >
              Hủy
            </button>
            <button
              type="submit"
              disabled={isCreatingGoal}
              className="dn-btn-primary px-4 py-2 text-xs font-semibold disabled:opacity-60"
            >
              {isCreatingGoal ? "Đang tạo..." : "Tạo mục tiêu"}
            </button>
          </div>
        </form>
      )}

      {error && (
        <ErrorStateCard
          message={
            error instanceof Error
              ? error.message
              : "Không thể tải danh sách mục tiêu."
          }
          isRetrying={goalsQuery.isFetching || areasQuery.isFetching}
          onRetry={() => {
            void areasQuery.refetch();
            void goalsQuery.refetch();
          }}
        />
      )}

      {isLoading ? (
        <TodaySkeleton />
      ) : (
        <>
          {/* Life Area Balance Chart + Filter Pills */}
          <section className="dn-card space-y-4 p-5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h2 className="text-sm font-bold">
                Cân bằng lĩnh vực cuộc sống (Life Area Balance)
              </h2>
              <div className="flex flex-wrap gap-1.5 text-xs">
                <button
                  type="button"
                  onClick={() => setSelectedAreaFilter("all")}
                  className={`rounded-full px-2.5 py-1 font-medium transition ${
                    selectedAreaFilter === "all"
                      ? "bg-[var(--accent-primary)] text-white"
                      : "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                  }`}
                >
                  Tất cả ({goals.length})
                </button>
                {areas.map((a) => {
                  const count = goals.filter(
                    (g) => g.life_area_id === a.id
                  ).length;
                  return (
                    <button
                      key={a.id}
                      type="button"
                      onClick={() => setSelectedAreaFilter(a.id)}
                      className={`rounded-full px-2.5 py-1 font-medium transition ${
                        selectedAreaFilter === a.id
                          ? "bg-[var(--accent-primary)] text-white"
                          : "bg-[var(--bg-muted)] text-[var(--text-secondary)]"
                      }`}
                    >
                      {a.name} ({count})
                    </button>
                  );
                })}
              </div>
            </div>

            {balance.length > 0 && (
              <div className="h-52 w-full">
                <ResponsiveContainer width="100%" height="100%">
                  <BarChart
                    data={balance}
                    margin={{ top: 8, right: 12, left: -16, bottom: 4 }}
                  >
                    <XAxis
                      dataKey="name"
                      tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                    />
                    <YAxis
                      domain={[0, 100]}
                      tick={{ fontSize: 11, fill: "var(--text-secondary)" }}
                      unit="%"
                    />
                    <Tooltip
                      formatter={(val: number | string) => [
                        `${val}%`,
                        "Tiến độ trung bình",
                      ]}
                    />
                    <Bar
                      dataKey="avg_progress_pct"
                      fill="var(--accent-primary)"
                      radius={[6, 6, 0, 0]}
                    />
                  </BarChart>
                </ResponsiveContainer>
              </div>
            )}
          </section>

          {/* Goals List */}
          {filteredGoals.length === 0 ? (
            <EmptyStateCard
              title="Chưa có mục tiêu nào"
              description="Nhấn 'Tạo mục tiêu' để đặt cột mốc rõ ràng, chia thành các bước nhỏ và đẩy thẳng sang Hôm nay chỉ bằng 1 chạm."
            />
          ) : groupByArea && selectedAreaFilter === "all" ? (
            <div className="space-y-6">
              {areas.map((area) => {
                const areaGoals = filteredGoals.filter(
                  (g) => g.life_area_id === area.id
                );
                if (areaGoals.length === 0) return null;
                return (
                  <section key={area.id} className="space-y-3">
                    <h2 className="text-sm font-bold text-[var(--text-primary)]">
                      {area.name} ({areaGoals.length})
                    </h2>
                    <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
                      {areaGoals.map((goal) => (
                        <GoalCard
                          key={goal.id}
                          goal={goal}
                          lifeArea={area}
                          onToggleStatus={handleToggleGoalStatus}
                          onDeleteGoal={handleDeleteGoal}
                          onAddStep={handleAddStep}
                          onToggleStep={handleToggleStep}
                          onDeleteStep={handleDeleteStep}
                          onPushStepToDay={handlePushStepToDay}
                        />
                      ))}
                    </div>
                  </section>
                );
              })}
            </div>
          ) : (
            <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
              {filteredGoals.map((goal) => (
                <GoalCard
                  key={goal.id}
                  goal={goal}
                  lifeArea={areaMap.get(goal.life_area_id)}
                  onToggleStatus={handleToggleGoalStatus}
                  onDeleteGoal={handleDeleteGoal}
                  onAddStep={handleAddStep}
                  onToggleStep={handleToggleStep}
                  onDeleteStep={handleDeleteStep}
                  onPushStepToDay={handlePushStepToDay}
                />
              ))}
            </div>
          )}
        </>
      )}
    </div>
  );
}
