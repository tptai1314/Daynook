import type { components } from "./generated-api";

export type ErrorResponse = components["schemas"]["ErrorResponse"];
export type UserProfile = components["schemas"]["UserProfile"];
export type RegisterRequest = components["schemas"]["RegisterRequest"];
export type LoginRequest = components["schemas"]["LoginRequest"];
export type ChangePasswordRequest = components["schemas"]["ChangePasswordRequest"];
export type Task = components["schemas"]["Task"];
export type Subtask = components["schemas"]["Subtask"];
export type TodayViewResponse = components["schemas"]["TodayViewResponse"];
export type CreateTaskRequest = components["schemas"]["CreateTaskRequest"];
export type UpdateTaskRequest = components["schemas"]["UpdateTaskRequest"];
export type RecurrenceRule = components["schemas"]["RecurrenceRule"];
export type RecurrenceRuleInput = components["schemas"]["RecurrenceRuleInput"];
export type UpdateRecurrenceRuleRequest =
  components["schemas"]["UpdateRecurrenceRuleRequest"];
export type LifeArea = components["schemas"]["LifeArea"];
export type GoalStep = components["schemas"]["GoalStep"];
export type GoalDetail = components["schemas"]["GoalDetail"];
export type CreateGoalRequest = components["schemas"]["CreateGoalRequest"];
export type UpdateGoalRequest = components["schemas"]["UpdateGoalRequest"];
export type WeeklyPlanResponse = components["schemas"]["WeeklyPlanResponse"];
export type YearlyPlanResponse = components["schemas"]["YearlyPlanResponse"];

export interface LifeAreaBalance {
  life_area_id: string;
  name: string;
  goal_count: number;
  avg_progress_pct: number;
}

export interface LifeAreasOverviewResponse {
  areas: LifeArea[];
  balance: LifeAreaBalance[];
}

export interface YearlyMonthSubtaskInput {
  id?: string;
  title: string;
  is_completed: boolean;
}

export type YearlyMonthItem =
  YearlyPlanResponse["months"][number]["items"][number];

export interface MovedBacklogTask {
  task_id: string;
  previous_date: string;
}

export interface RolloverBacklogResponse {
  moved_tasks: MovedBacklogTask[];
}

export interface Habit {
  id: string;
  name: string;
  habit_type: "tick" | "numeric";
  schedule_type: "daily" | "weekly_days" | "every_n_days";
  schedule_weekdays: number[] | null;
  schedule_interval_days: number | null;
  start_date: string;
  unit: string | null;
  target_mode: "min" | "max" | "exact" | null;
  target_value: number | null;
  sort_order: number;
}

export interface HabitLogCell {
  log_date: string;
  is_scheduled: boolean;
  is_checked: boolean | null;
  numeric_value: number | null;
  is_completed: boolean;
}

export interface HabitMonthItem {
  habit: Habit;
  logs: HabitLogCell[];
  fair_completion_pct: number | null;
  scheduled_days: number;
  completed_days: number;
  longest_streak: number;
  distance_to_target: number | null;
  latest_numeric_value: number | null;
}

export interface HabitMonthSummary {
  overall_completion_pct: number | null;
  longest_streak: number;
  most_consistent_habit_name: string | null;
}

export interface HabitMonthResponse {
  month: string;
  habits: HabitMonthItem[];
  summary: HabitMonthSummary;
}

export interface CreateHabitPayload {
  name: string;
  habit_type: "tick" | "numeric";
  schedule_type: "daily" | "weekly_days" | "every_n_days";
  schedule_weekdays?: number[];
  schedule_interval_days?: number;
  start_date: string;
  unit?: string;
  target_mode?: "min" | "max" | "exact";
  target_value?: number;
}

export interface UpdateHabitPayload {
  name?: string;
  schedule_type?: "daily" | "weekly_days" | "every_n_days";
  schedule_weekdays?: number[];
  schedule_interval_days?: number;
  start_date?: string;
  unit?: string | null;
  target_mode?: "min" | "max" | "exact";
  target_value?: number;
  sort_order?: number;
  is_archived?: boolean;
}

export interface BulkHabitLogEntry {
  habit_id: string;
  log_date: string;
  is_checked: boolean | null;
  numeric_value: number | null;
}

export type ForestStage = "seed" | "sprout" | "bloom" | "fruit" | "forest";
export type FocusStatsRange = "7d" | "30d" | "12m";
export type FocusSessionStatus = "completed" | "stopped_partial";

export interface CreateFocusSessionPayload {
  id?: string;
  task_id?: string | null;
  goal_id?: string | null;
  focus_date: string;
  started_at: string;
  ended_at: string;
  planned_seconds: number;
  actual_seconds: number;
  status: FocusSessionStatus;
  mark_linked_completed?: boolean;
}

export interface FocusSessionResult {
  session_id: string;
  today_total_minutes: number;
  daily_forest_stage: ForestStage;
}

export interface FocusChartPoint {
  label: string;
  minutes: number;
  stage: ForestStage;
}

export interface RecentFocusSession {
  id: string;
  focus_date: string;
  started_at: string;
  actual_seconds: number;
  status: FocusSessionStatus;
  linked_title: string | null;
}

export interface FocusStatsResponse {
  today_total_minutes: number;
  daily_forest_stage: ForestStage;
  focus_streak_days: number;
  peak_hour_label: string | null;
  chart_series: FocusChartPoint[];
  recent_sessions: RecentFocusSession[];
}

export type AnalyticsRange = "4w" | "8w" | "12w" | "6m" | "1y";

export interface PeriodMetrics {
  task_completion_pct: number;
  tasks_completed: number;
  habit_completion_pct: number;
  total_focus_minutes: number;
  composite_score: number;
}

export interface PeriodDelta {
  tasks_pct_delta: number;
  habits_pct_delta: number;
  focus_minutes_delta_pct: number;
  composite_score_delta: number;
}

export interface WeekdayPerformance {
  weekday: number;
  label: string;
  composite_score: number;
  task_completion_pct: number | null;
  habit_completion_pct: number | null;
  avg_focus_minutes: number;
}

export interface AnalyticsOverviewResponse {
  range: AnalyticsRange;
  current_period: PeriodMetrics;
  previous_period: PeriodMetrics;
  delta_pct: PeriodDelta;
  weekday_performance: WeekdayPerformance[];
  best_weekday: string | null;
}

export interface SyncOperationPayload {
  op_id: string;
  entity_type: string;
  entity_id: string;
  action: "upsert" | "delete";
  changed_fields: Record<string, unknown>;
  client_updated_at: string;
}

export interface SyncEntityChange {
  entity_type: string;
  entity_id: string;
  sync_seq: number;
  deleted: boolean;
  payload: Record<string, unknown>;
}

export interface SyncPushResponse {
  latest_seq: number;
  applied_op_ids: string[];
  merged_entities: SyncEntityChange[];
}

export interface SyncPullResponse {
  latest_seq: number;
  changes: SyncEntityChange[];
}

export interface TutorialModuleChapter {
  module_code: "MOD-01" | "MOD-02" | "MOD-03" | "MOD-04" | "MOD-05" | "MOD-06";
  title: string;
  summary: string;
  video_url: string;
  start_seconds: number;
  duration_seconds: number;
}

export interface SubmitFeedbackPayload {
  category: "feedback" | "bug";
  subject: string;
  message: string;
  client_context?: Record<string, unknown>;
}

export interface FeedbackSubmissionResponse {
  id: string;
  category: "feedback" | "bug";
  subject: string;
  notification_status: "sent" | "failed" | "skipped";
  created_at: string;
}

export interface UserPreferencesResponse {
  aesthetic_mode: "hand-drawn" | "basic";
  color_palette:
    | "bamboo-green"
    | "pastel-blossom"
    | "minimal-mono"
    | "warm-latte"
    | "ocean-mist"
    | "sunset-clay"
    | "lavender-dusk"
    | "forest-moss"
    | "nordic-slate"
    | "honey-ochre";
  theme_mode: "light" | "pure-dark";
  block_orders: {
    today: string[];
    habits: string[];
    weekly: string[];
    yearly: string[];
  };
  pomodoro_alarm_volume: number;
  goal_group_by_area: boolean;
}

export interface UpdatePreferencesPayload {
  aesthetic_mode?: UserPreferencesResponse["aesthetic_mode"];
  color_palette?: UserPreferencesResponse["color_palette"];
  theme_mode?: UserPreferencesResponse["theme_mode"];
  block_orders?: UserPreferencesResponse["block_orders"];
  pomodoro_alarm_volume?: number;
  goal_group_by_area?: boolean;
}

export interface AudioTrack {
  id: string;
  title: string;
  artist: string;
  category: "vocals" | "instrumental" | "mix";
  stream_url: string;
  duration_seconds: number;
}

export interface FavoriteAudio {
  id: string;
  source_type: "builtin" | "youtube";
  audio_track_id: string | null;
  youtube_url: string | null;
  custom_title: string;
}

export interface AudioCatalogResponse {
  tracks: AudioTrack[];
  favorites: FavoriteAudio[];
}

export interface CreateFavoriteAudioPayload {
  source_type: "builtin" | "youtube";
  audio_track_id?: string | null;
  youtube_url?: string | null;
  custom_title: string;
}

export const CSRF_HEADER_NAME = "X-Requested-With";
export const CSRF_HEADER_VALUE = "Daynook";

const DEFAULT_API_BASE_URL = "http://localhost:8080/api/v1";

export class ApiClientError extends Error {
  public readonly status: number;
  public readonly code: string;
  public readonly fieldErrors?: Record<string, string>;
  public readonly requestId?: string;
  public readonly retryAfterSeconds?: number;

  constructor(
    status: number,
    code: string,
    message: string,
    fieldErrors?: Record<string, string>,
    meta?: { requestId?: string; retryAfterSeconds?: number }
  ) {
    super(message);
    this.name = "ApiClientError";
    this.status = status;
    this.code = code;
    this.fieldErrors = fieldErrors;
    this.requestId = meta?.requestId;
    this.retryAfterSeconds = meta?.retryAfterSeconds;
  }
}

export interface ApiClientOptions {
  baseUrl?: string;
  fetchImpl?: typeof fetch;
}

const SKIP_REFRESH_PATHS = new Set([
  "/auth/login",
  "/auth/register",
  "/auth/refresh",
  "/auth/forgot-password",
  "/auth/reset-password",
]);

export function createApiClient(options: ApiClientOptions = {}) {
  const baseUrl = (
    options.baseUrl ??
    process.env.NEXT_PUBLIC_API_BASE_URL ??
    DEFAULT_API_BASE_URL
  ).replace(/\/+$/, "");

  const fetchFn: typeof fetch =
    options.fetchImpl ?? ((input, init) => globalThis.fetch(input, init));

  let activeRefreshPromise: Promise<boolean> | null = null;

  async function tryRefreshSession(): Promise<boolean> {
    if (activeRefreshPromise) {
      return activeRefreshPromise;
    }

    activeRefreshPromise = (async () => {
      try {
        const res = await fetchFn(`${baseUrl}/auth/refresh`, {
          method: "POST",
          credentials: "include",
          headers: {
            Accept: "application/json",
            [CSRF_HEADER_NAME]: CSRF_HEADER_VALUE,
          },
        });
        return res.ok;
      } catch {
        return false;
      } finally {
        activeRefreshPromise = null;
      }
    })();

    return activeRefreshPromise;
  }

  async function request<T>(
    path: string,
    init: RequestInit = {},
    allowRefreshRetry = true
  ): Promise<T> {
    const normalizedPath = path.startsWith("/") ? path : `/${path}`;
    const headers = new Headers(init.headers);
    headers.set("Accept", "application/json");
    headers.set(CSRF_HEADER_NAME, CSRF_HEADER_VALUE);

    if (init.body !== undefined && !headers.has("Content-Type")) {
      headers.set("Content-Type", "application/json");
    }

    const response = await fetchFn(`${baseUrl}${normalizedPath}`, {
      ...init,
      credentials: "include",
      headers,
    });

    if (
      response.status === 401 &&
      allowRefreshRetry &&
      !SKIP_REFRESH_PATHS.has(normalizedPath)
    ) {
      const refreshed = await tryRefreshSession();
      if (refreshed) {
        return request<T>(normalizedPath, init, false);
      }
    }

    if (!response.ok) {
      const errorPayload = await safeParseJson<ErrorResponse>(response);
      const requestId = response.headers.get("x-request-id") ?? undefined;
      const retryRaw = response.headers.get("retry-after");
      const retryAfterSeconds = retryRaw ? Number(retryRaw) : undefined;
      throw new ApiClientError(
        response.status,
        errorPayload?.code ?? "HTTP_ERROR",
        errorPayload?.message ?? "Không thể kết nối tới máy chủ Daynook.",
        errorPayload?.field_errors,
        {
          requestId,
          retryAfterSeconds:
            retryAfterSeconds !== undefined && !Number.isNaN(retryAfterSeconds)
              ? retryAfterSeconds
              : undefined,
        }
      );
    }

    if (response.status === 204 || response.status === 202) {
      return undefined as T;
    }

    const data = await safeParseJson<T>(response);
    return data as T;
  }

  return {
    request,
    auth: {
      register: (body: RegisterRequest) =>
        request<UserProfile>("/auth/register", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      login: (body: LoginRequest) =>
        request<UserProfile>("/auth/login", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      logout: () =>
        request<void>("/auth/logout", {
          method: "POST",
        }),
      me: () =>
        request<UserProfile>("/auth/me", {
          method: "GET",
        }),
      changePassword: (body: ChangePasswordRequest) =>
        request<void>("/auth/change-password", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      forgotPassword: (email: string) =>
        request<void>("/auth/forgot-password", {
          method: "POST",
          body: JSON.stringify({ email }),
        }),
      resetPassword: (token: string, newPassword: string) =>
        request<void>("/auth/reset-password", {
          method: "POST",
          body: JSON.stringify({ token, new_password: newPassword }),
        }),
    },
    today: {
      getView: (date: string) =>
        request<TodayViewResponse>(
          `/today?date=${encodeURIComponent(date)}`,
          { method: "GET" }
        ),
      createTask: (body: CreateTaskRequest) =>
        request<Task>("/tasks", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      updateTask: (taskId: string, body: UpdateTaskRequest) =>
        request<Task>(`/tasks/${encodeURIComponent(taskId)}`, {
          method: "PATCH",
          body: JSON.stringify(body),
        }),
      deleteTask: (taskId: string) =>
        request<void>(`/tasks/${encodeURIComponent(taskId)}`, {
          method: "DELETE",
        }),
      restoreTask: (taskId: string) =>
        request<Task>(`/tasks/${encodeURIComponent(taskId)}/restore`, {
          method: "POST",
        }),
      duplicateTask: (taskId: string) =>
        request<Task>(`/tasks/${encodeURIComponent(taskId)}/duplicate`, {
          method: "POST",
        }),
      reorderTasks: (body: {
        scheduled_date: string;
        group: "urgent_important" | "normal_untimed";
        ordered_task_ids: string[];
      }) =>
        request<void>("/tasks/reorder", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      rolloverBacklog: (targetDate: string) =>
        request<RolloverBacklogResponse>("/tasks/rollover-backlog", {
          method: "POST",
          body: JSON.stringify({ target_date: targetDate }),
        }),
      addSubtask: (taskId: string, title: string) =>
        request<Subtask>(`/tasks/${encodeURIComponent(taskId)}/subtasks`, {
          method: "POST",
          body: JSON.stringify({ title }),
        }),
      updateSubtask: (
        taskId: string,
        subtaskId: string,
        body: { title?: string; is_completed?: boolean }
      ) =>
        request<Task>(
          `/tasks/${encodeURIComponent(taskId)}/subtasks/${encodeURIComponent(subtaskId)}`,
          {
            method: "PATCH",
            body: JSON.stringify(body),
          }
        ),
      deleteSubtask: (taskId: string, subtaskId: string) =>
        request<void>(
          `/tasks/${encodeURIComponent(taskId)}/subtasks/${encodeURIComponent(subtaskId)}`,
          { method: "DELETE" }
        ),
      listRecurrenceRules: (params?: { limit?: number; offset?: number }) => {
        const search = new URLSearchParams();
        if (params?.limit !== undefined) {
          search.set("limit", String(params.limit));
        }
        if (params?.offset !== undefined) {
          search.set("offset", String(params.offset));
        }
        const qs = search.toString();
        return request<RecurrenceRule[]>(
          `/recurrence-rules${qs ? `?${qs}` : ""}`,
          { method: "GET" }
        );
      },
      updateRecurrenceRule: (
        ruleId: string,
        body: UpdateRecurrenceRuleRequest
      ) =>
        request<RecurrenceRule>(
          `/recurrence-rules/${encodeURIComponent(ruleId)}`,
          {
            method: "PATCH",
            body: JSON.stringify(body),
          }
        ),
      stopRecurrenceRule: (ruleId: string) =>
        request<void>(`/recurrence-rules/${encodeURIComponent(ruleId)}`, {
          method: "DELETE",
        }),
      upsertDailyNote: (date: string, content: string) =>
        request<{ note_date: string; content: string }>(
          `/daily-notes/${encodeURIComponent(date)}`,
          {
            method: "PUT",
            body: JSON.stringify({ content }),
          }
        ),
    },
    goals: {
      listLifeAreas: () =>
        request<LifeAreasOverviewResponse>("/life-areas", { method: "GET" }),
      createLifeArea: (body: {
        name: string;
        color_token: string;
        icon: string;
      }) =>
        request<LifeArea>("/life-areas", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      listGoals: (today: string) =>
        request<GoalDetail[]>(`/goals?today=${encodeURIComponent(today)}`, {
          method: "GET",
        }),
      createGoal: (body: CreateGoalRequest) =>
        request<GoalDetail>("/goals", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      updateGoal: (goalId: string, body: UpdateGoalRequest) =>
        request<GoalDetail>(`/goals/${encodeURIComponent(goalId)}`, {
          method: "PATCH",
          body: JSON.stringify(body),
        }),
      deleteGoal: (goalId: string) =>
        request<void>(`/goals/${encodeURIComponent(goalId)}`, {
          method: "DELETE",
        }),
      addStep: (
        goalId: string,
        body: { title: string; due_date?: string | null }
      ) =>
        request<GoalStep>(`/goals/${encodeURIComponent(goalId)}/steps`, {
          method: "POST",
          body: JSON.stringify(body),
        }),
      updateStep: (
        goalId: string,
        stepId: string,
        body: {
          title?: string;
          due_date?: string | null;
          is_completed?: boolean;
        }
      ) =>
        request<GoalStep>(
          `/goals/${encodeURIComponent(goalId)}/steps/${encodeURIComponent(stepId)}`,
          {
            method: "PATCH",
            body: JSON.stringify(body),
          }
        ),
      deleteStep: (goalId: string, stepId: string) =>
        request<void>(
          `/goals/${encodeURIComponent(goalId)}/steps/${encodeURIComponent(stepId)}`,
          { method: "DELETE" }
        ),
      pushStepToDay: (
        goalId: string,
        stepId: string,
        scheduledDate: string
      ) =>
        request<Task>(
          `/goals/${encodeURIComponent(goalId)}/steps/${encodeURIComponent(stepId)}/push-to-day`,
          {
            method: "POST",
            body: JSON.stringify({ scheduled_date: scheduledDate }),
          }
        ),
    },
    plans: {
      getWeekly: (weekStart: string) =>
        request<WeeklyPlanResponse>(
          `/plans/weekly?week_start=${encodeURIComponent(weekStart)}`,
          { method: "GET" }
        ),
      upsertWeeklyNote: (weekStartDate: string, weeklyNote: string) =>
        request<{ week_start_date: string; weekly_note: string }>(
          "/plans/weekly/note",
          {
            method: "PUT",
            body: JSON.stringify({
              week_start_date: weekStartDate,
              weekly_note: weeklyNote,
            }),
          }
        ),
      upsertWeeklyDayNote: (date: string, content: string) =>
        request<{ note_date: string; content: string }>(
          `/plans/weekly/day-notes/${encodeURIComponent(date)}`,
          {
            method: "PUT",
            body: JSON.stringify({ content }),
          }
        ),
      getYearly: (year: number) =>
        request<YearlyPlanResponse>(`/plans/yearly/${year}`, { method: "GET" }),
      upsertYearlyMetadata: (
        year: number,
        body: { keyword_of_year?: string; vision?: string }
      ) =>
        request<{ year: number; keyword_of_year: string; vision: string }>(
          `/plans/yearly/${year}`,
          {
            method: "PUT",
            body: JSON.stringify(body),
          }
        ),
      addYearlyMonthItem: (
        year: number,
        month: number,
        body: { title: string; priority?: "high" | "medium" | "normal" }
      ) =>
        request<YearlyMonthItem>(
          `/plans/yearly/${year}/months/${month}/items`,
          {
            method: "POST",
            body: JSON.stringify(body),
          }
        ),
      updateYearlyMonthItem: (
        itemId: string,
        body: {
          title?: string;
          priority?: "high" | "medium" | "normal";
          is_completed?: boolean;
          subtasks?: YearlyMonthSubtaskInput[];
        }
      ) =>
        request<YearlyMonthItem>(
          `/plans/yearly/items/${encodeURIComponent(itemId)}`,
          {
            method: "PATCH",
            body: JSON.stringify(body),
          }
        ),
      deleteYearlyMonthItem: (itemId: string) =>
        request<void>(`/plans/yearly/items/${encodeURIComponent(itemId)}`, {
          method: "DELETE",
        }),
    },
    habits: {
      getMonth: (month: string) =>
        request<HabitMonthResponse>(
          `/habits?month=${encodeURIComponent(month)}`,
          { method: "GET" }
        ),
      create: (body: CreateHabitPayload) =>
        request<Habit>("/habits", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      update: (habitId: string, body: UpdateHabitPayload) =>
        request<Habit>(`/habits/${encodeURIComponent(habitId)}`, {
          method: "PATCH",
          body: JSON.stringify(body),
        }),
      delete: (habitId: string) =>
        request<void>(`/habits/${encodeURIComponent(habitId)}`, {
          method: "DELETE",
        }),
      bulkUpsertLogs: (entries: BulkHabitLogEntry[]) =>
        request<{ updated_count: number }>("/habits/logs/bulk", {
          method: "PUT",
          body: JSON.stringify({ entries }),
        }),
    },
    focus: {
      recordSession: (body: CreateFocusSessionPayload) =>
        request<FocusSessionResult>("/focus/sessions", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      getStats: (range: FocusStatsRange, today: string, tz?: string) => {
        const search = new URLSearchParams({ range, today });
        if (tz) {
          search.set("tz", tz);
        }
        return request<FocusStatsResponse>(`/focus/stats?${search.toString()}`, {
          method: "GET",
        });
      },
    },
    analytics: {
      getOverview: (range: AnalyticsRange, today: string) =>
        request<AnalyticsOverviewResponse>(
          `/analytics/overview?range=${encodeURIComponent(range)}&today=${encodeURIComponent(today)}`,
          { method: "GET" }
        ),
      downloadExcelBlob: async (): Promise<Blob> => {
        const res = await fetchFn(`${baseUrl}/export/excel`, {
          method: "GET",
          credentials: "include",
          headers: {
            [CSRF_HEADER_NAME]: CSRF_HEADER_VALUE,
          },
        });
        if (!res.ok) {
          throw new ApiClientError(
            res.status,
            "EXPORT_FAILED",
            "Không thể xuất tệp Excel lúc này. Vui lòng thử lại."
          );
        }
        return res.blob();
      },
    },
    sync: {
      push: (operations: SyncOperationPayload[]) =>
        request<SyncPushResponse>("/sync/push", {
          method: "POST",
          body: JSON.stringify({ operations }),
        }),
      pull: (sinceSeq: number) =>
        request<SyncPullResponse>(`/sync/pull?since_seq=${sinceSeq}`, {
          method: "GET",
        }),
    },
    support: {
      listTutorials: () =>
        request<TutorialModuleChapter[]>("/support/tutorials", {
          method: "GET",
        }),
      submitFeedback: (body: SubmitFeedbackPayload) =>
        request<FeedbackSubmissionResponse>("/support/feedback", {
          method: "POST",
          body: JSON.stringify(body),
        }),
    },
    preferences: {
      get: () =>
        request<UserPreferencesResponse>("/preferences", { method: "GET" }),
      update: (body: UpdatePreferencesPayload) =>
        request<UserPreferencesResponse>("/preferences", {
          method: "PATCH",
          body: JSON.stringify(body),
        }),
    },
    audio: {
      getCatalog: () =>
        request<AudioCatalogResponse>("/audio/tracks", { method: "GET" }),
      addFavorite: (body: CreateFavoriteAudioPayload) =>
        request<FavoriteAudio>("/audio/favorites", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      deleteFavorite: (favoriteId: string) =>
        request<void>(`/audio/favorites/${encodeURIComponent(favoriteId)}`, {
          method: "DELETE",
        }),
    },
  };
}

async function safeParseJson<T>(response: Response): Promise<T | null> {
  const text = await response.text();
  if (!text) {
    return null;
  }
  try {
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}

export const apiClient = createApiClient();
