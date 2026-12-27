"use client";

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
} from "react";
import Link from "next/link";
import { usePathname } from "next/navigation";
import {
  BellOff,
  CheckCircle2,
  Coffee,
  Pause,
  Play,
  Timer,
  X,
} from "lucide-react";

import {
  clampAlarmVolume,
  clampBreakMinutes,
  clampFocusMinutes,
  computeElapsedFocusSeconds,
  computeRemainingSeconds,
  formatCountdown,
  isPartialSessionCredited,
  shouldAutoStopAlarm,
  type PomodoroPreset,
} from "@/domain/focus";
import { getLocalDateIso } from "@/domain/task";
import {
  apiClient,
  type FocusSessionResult,
  type FocusSessionStatus,
} from "@/repository/api-client";

export type PomodoroPhase = "focus" | "break";
export type PomodoroRunStatus = "idle" | "running" | "paused";

export interface LinkedFocusTarget {
  kind: "task" | "goal";
  id: string;
  title: string;
}

export interface PendingSessionPrompt {
  focusDate: string;
  startedAtIso: string;
  endedAtIso: string;
  plannedSeconds: number;
  actualSeconds: number;
  status: FocusSessionStatus;
  target: LinkedFocusTarget | null;
}

interface PersistedPomodoroState {
  phase: PomodoroPhase;
  runStatus: PomodoroRunStatus;
  focusMinutes: number;
  breakMinutes: number;
  plannedSeconds: number;
  remainingSeconds: number;
  targetEndMs: number | null;
  sessionStartedIso: string | null;
  sessionFocusDate: string | null;
  linkedTarget: LinkedFocusTarget | null;
  alarmVolume: number;
}

const STORAGE_KEY = "daynook.pomodoro.state.v1";

export interface PomodoroContextValue {
  phase: PomodoroPhase;
  runStatus: PomodoroRunStatus;
  focusMinutes: number;
  breakMinutes: number;
  remainingSeconds: number;
  plannedSeconds: number;
  elapsedFocusSeconds: number;
  linkedTarget: LinkedFocusTarget | null;
  alarmVolume: number;
  isAlarmRinging: boolean;
  lastRecordedResult: FocusSessionResult | null;
  lastRecordedVersion: number;
  noticeMessage: string | null;
  selectPreset: (preset: PomodoroPreset) => void;
  adjustFocusMinutes: (delta: number) => void;
  adjustBreakMinutes: (delta: number) => void;
  setLinkedTarget: (target: LinkedFocusTarget | null) => void;
  setAlarmVolume: (volume: number) => void;
  testAlarmSound: () => void;
  stopAlarm: () => void;
  switchPhase: (nextPhase: PomodoroPhase) => void;
  startTimer: () => void;
  pauseTimer: () => void;
  resetTimer: () => void;
  stopEarly: () => void;
  clearNotice: () => void;
}

const PomodoroContext = createContext<PomodoroContextValue | null>(null);

function playChimeTone(volumePct: number) {
  if (volumePct <= 0 || typeof window === "undefined") return;
  const AudioCtx =
    window.AudioContext ||
    (window as unknown as { webkitAudioContext?: typeof AudioContext })
      .webkitAudioContext;
  if (!AudioCtx) return;

  try {
    const ctx = new AudioCtx();
    const gain = ctx.createGain();
    const peakGain = Math.min(0.4, (volumePct / 100) * 0.35);

    const notes = [523.25, 659.25, 783.99]; // C5 -> E5 -> G5 gentle chord chime
    notes.forEach((freq, idx) => {
      const osc = ctx.createOscillator();
      osc.type = "sine";
      osc.frequency.setValueAtTime(freq, ctx.currentTime + idx * 0.14);

      const noteGain = ctx.createGain();
      noteGain.gain.setValueAtTime(0.0001, ctx.currentTime + idx * 0.14);
      noteGain.gain.exponentialRampToValueAtTime(
        peakGain,
        ctx.currentTime + idx * 0.14 + 0.04
      );
      noteGain.gain.exponentialRampToValueAtTime(
        0.0001,
        ctx.currentTime + idx * 0.14 + 0.65
      );

      osc.connect(noteGain);
      noteGain.connect(gain);
      osc.start(ctx.currentTime + idx * 0.14);
      osc.stop(ctx.currentTime + idx * 0.14 + 0.7);
    });

    gain.connect(ctx.destination);
    setTimeout(() => {
      void ctx.close().catch(() => {});
    }, 1500);
  } catch {
    // Ignore autoplay / AudioContext blocks gracefully
  }
}

function loadPersistedState(): PersistedPomodoroState | null {
  if (typeof window === "undefined") return null;
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) return null;
    const parsed = JSON.parse(raw) as Partial<PersistedPomodoroState>;
    if (
      typeof parsed.focusMinutes !== "number" ||
      typeof parsed.breakMinutes !== "number"
    ) {
      return null;
    }
    return {
      phase: parsed.phase === "break" ? "break" : "focus",
      runStatus:
        parsed.runStatus === "running" || parsed.runStatus === "paused"
          ? parsed.runStatus
          : "idle",
      focusMinutes: clampFocusMinutes(parsed.focusMinutes),
      breakMinutes: clampBreakMinutes(parsed.breakMinutes),
      plannedSeconds:
        typeof parsed.plannedSeconds === "number" && parsed.plannedSeconds >= 60
          ? parsed.plannedSeconds
          : clampFocusMinutes(parsed.focusMinutes) * 60,
      remainingSeconds:
        typeof parsed.remainingSeconds === "number" && parsed.remainingSeconds >= 0
          ? parsed.remainingSeconds
          : clampFocusMinutes(parsed.focusMinutes) * 60,
      targetEndMs: typeof parsed.targetEndMs === "number" ? parsed.targetEndMs : null,
      sessionStartedIso:
        typeof parsed.sessionStartedIso === "string" ? parsed.sessionStartedIso : null,
      sessionFocusDate:
        typeof parsed.sessionFocusDate === "string" ? parsed.sessionFocusDate : null,
      linkedTarget: parsed.linkedTarget ?? null,
      alarmVolume: clampAlarmVolume(parsed.alarmVolume ?? 70),
    };
  } catch {
    return null;
  }
}

export function PomodoroProvider({ children }: { children: React.ReactNode }) {
  const pathname = usePathname();

  const [phase, setPhase] = useState<PomodoroPhase>("focus");
  const [runStatus, setRunStatus] = useState<PomodoroRunStatus>("idle");
  const [focusMinutes, setFocusMinutes] = useState(25);
  const [breakMinutes, setBreakMinutes] = useState(5);
  const [plannedSeconds, setPlannedSeconds] = useState(25 * 60);
  const [remainingSeconds, setRemainingSeconds] = useState(25 * 60);
  const [targetEndMs, setTargetEndMs] = useState<number | null>(null);
  const [sessionStartedIso, setSessionStartedIso] = useState<string | null>(null);
  const [sessionFocusDate, setSessionFocusDate] = useState<string | null>(null);
  const [linkedTarget, setLinkedTargetState] = useState<LinkedFocusTarget | null>(null);
  const [alarmVolume, setAlarmVolumeState] = useState(70);

  const [isAlarmRinging, setIsAlarmRinging] = useState(false);
  const [pendingPrompt, setPendingPrompt] = useState<PendingSessionPrompt | null>(null);
  const [isSubmittingPrompt, setIsSubmittingPrompt] = useState(false);
  const [promptError, setPromptError] = useState<string | null>(null);
  const [lastRecordedResult, setLastRecordedResult] =
    useState<FocusSessionResult | null>(null);
  const [lastRecordedVersion, setLastRecordedVersion] = useState(0);
  const [noticeMessage, setNoticeMessage] = useState<string | null>(null);
  const [hydrated, setHydrated] = useState(false);

  const alarmStartRef = useRef<number | null>(null);
  const alarmIntervalRef = useRef<ReturnType<typeof setInterval> | null>(null);
  const completionHandledRef = useRef(false);

  // Hydrate persisted timer state once on client mount
  useEffect(() => {
    const saved = loadPersistedState();
    if (saved) {
      setPhase(saved.phase);
      setFocusMinutes(saved.focusMinutes);
      setBreakMinutes(saved.breakMinutes);
      setPlannedSeconds(saved.plannedSeconds);
      setLinkedTargetState(saved.linkedTarget);
      setAlarmVolumeState(saved.alarmVolume);
      setSessionStartedIso(saved.sessionStartedIso);
      setSessionFocusDate(saved.sessionFocusDate);

      if (saved.runStatus === "running" && saved.targetEndMs) {
        const rem = computeRemainingSeconds(saved.targetEndMs, Date.now());
        setTargetEndMs(saved.targetEndMs);
        setRemainingSeconds(rem);
        setRunStatus("running");
      } else {
        setRunStatus(saved.runStatus);
        setRemainingSeconds(saved.remainingSeconds);
        setTargetEndMs(null);
      }
    }
    setHydrated(true);
  }, []);

  // Persist timer state changes to localStorage
  useEffect(() => {
    if (!hydrated || typeof window === "undefined") return;
    const payload: PersistedPomodoroState = {
      phase,
      runStatus,
      focusMinutes,
      breakMinutes,
      plannedSeconds,
      remainingSeconds,
      targetEndMs,
      sessionStartedIso,
      sessionFocusDate,
      linkedTarget,
      alarmVolume,
    };
    try {
      window.localStorage.setItem(STORAGE_KEY, JSON.stringify(payload));
    } catch {
      // Ignore storage quota errors
    }
  }, [
    hydrated,
    phase,
    runStatus,
    focusMinutes,
    breakMinutes,
    plannedSeconds,
    remainingSeconds,
    targetEndMs,
    sessionStartedIso,
    sessionFocusDate,
    linkedTarget,
    alarmVolume,
  ]);

  const stopAlarm = useCallback(() => {
    if (alarmIntervalRef.current) {
      clearInterval(alarmIntervalRef.current);
      alarmIntervalRef.current = null;
    }
    alarmStartRef.current = null;
    setIsAlarmRinging(false);
  }, []);

  const startAlarmLoop = useCallback(
    (vol: number) => {
      stopAlarm();
      if (vol <= 0) return;

      const startedAt = Date.now();
      alarmStartRef.current = startedAt;
      setIsAlarmRinging(true);
      playChimeTone(vol);

      alarmIntervalRef.current = setInterval(() => {
        const now = Date.now();
        if (
          alarmStartRef.current === null ||
          shouldAutoStopAlarm(alarmStartRef.current, now)
        ) {
          stopAlarm();
          return;
        }
        playChimeTone(vol);
      }, 4000);
    },
    [stopAlarm]
  );

  useEffect(() => {
    return () => {
      if (alarmIntervalRef.current) {
        clearInterval(alarmIntervalRef.current);
      }
    };
  }, []);

  const handleTimerFinished = useCallback(() => {
    if (completionHandledRef.current) return;
    completionHandledRef.current = true;

    setRunStatus("idle");
    setTargetEndMs(null);
    setRemainingSeconds(0);
    startAlarmLoop(alarmVolume);

    if (phase === "focus") {
      const nowIso = new Date().toISOString();
      const startedIso =
        sessionStartedIso ??
        new Date(Date.now() - plannedSeconds * 1000).toISOString();
      const fDate = sessionFocusDate ?? getLocalDateIso();

      setPromptError(null);
      setPendingPrompt({
        focusDate: fDate,
        startedAtIso: startedIso,
        endedAtIso: nowIso,
        plannedSeconds,
        actualSeconds: Math.max(plannedSeconds, 300),
        status: "completed",
        target: linkedTarget,
      });
    } else {
      setNoticeMessage("Hết giờ nghỉ rồi! Sẵn sàng cho phiên tập trung tiếp theo.");
      setPhase("focus");
      const nextPlanned = focusMinutes * 60;
      setPlannedSeconds(nextPlanned);
      setRemainingSeconds(nextPlanned);
    }
  }, [
    alarmVolume,
    focusMinutes,
    linkedTarget,
    phase,
    plannedSeconds,
    sessionFocusDate,
    sessionStartedIso,
    startAlarmLoop,
  ]);

  // Wall-clock tick loop (accurate across route switches & background throttling)
  useEffect(() => {
    if (runStatus !== "running" || targetEndMs === null) {
      return;
    }

    const syncTick = () => {
      const rem = computeRemainingSeconds(targetEndMs, Date.now());
      setRemainingSeconds(rem);
      if (rem <= 0) {
        handleTimerFinished();
      }
    };

    syncTick();
    const id = setInterval(syncTick, 500);
    const onVisibility = () => {
      if (document.visibilityState === "visible") {
        syncTick();
      }
    };
    document.addEventListener("visibilitychange", onVisibility);

    return () => {
      clearInterval(id);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, [runStatus, targetEndMs, handleTimerFinished]);

  const selectPreset = useCallback(
    (preset: PomodoroPreset) => {
      if (runStatus === "running") return;
      stopAlarm();
      setFocusMinutes(preset.focusMinutes);
      setBreakMinutes(preset.breakMinutes);
      setPhase("focus");
      const secs = preset.focusMinutes * 60;
      setPlannedSeconds(secs);
      setRemainingSeconds(secs);
      setRunStatus("idle");
      setTargetEndMs(null);
      setSessionStartedIso(null);
    },
    [runStatus, stopAlarm]
  );

  const adjustFocusMinutes = useCallback(
    (delta: number) => {
      if (runStatus !== "idle") return;
      setFocusMinutes((prev) => {
        const next = clampFocusMinutes(prev + delta);
        if (phase === "focus") {
          setPlannedSeconds(next * 60);
          setRemainingSeconds(next * 60);
        }
        return next;
      });
    },
    [phase, runStatus]
  );

  const adjustBreakMinutes = useCallback(
    (delta: number) => {
      if (runStatus !== "idle") return;
      setBreakMinutes((prev) => {
        const next = clampBreakMinutes(prev + delta);
        if (phase === "break") {
          setPlannedSeconds(next * 60);
          setRemainingSeconds(next * 60);
        }
        return next;
      });
    },
    [phase, runStatus]
  );

  const switchPhase = useCallback(
    (nextPhase: PomodoroPhase) => {
      if (runStatus === "running") return;
      stopAlarm();
      setPhase(nextPhase);
      const secs = (nextPhase === "focus" ? focusMinutes : breakMinutes) * 60;
      setPlannedSeconds(secs);
      setRemainingSeconds(secs);
      setRunStatus("idle");
      setTargetEndMs(null);
      setSessionStartedIso(null);
    },
    [breakMinutes, focusMinutes, runStatus, stopAlarm]
  );

  const startTimer = useCallback(() => {
    stopAlarm();
    setNoticeMessage(null);
    completionHandledRef.current = false;

    const currentRem =
      remainingSeconds > 0
        ? remainingSeconds
        : (phase === "focus" ? focusMinutes : breakMinutes) * 60;
    const nextPlanned =
      runStatus === "idle"
        ? (phase === "focus" ? focusMinutes : breakMinutes) * 60
        : plannedSeconds;

    if (runStatus === "idle") {
      setPlannedSeconds(nextPlanned);
      setSessionStartedIso(new Date().toISOString());
      setSessionFocusDate(getLocalDateIso());
    }

    setRemainingSeconds(currentRem);
    setTargetEndMs(Date.now() + currentRem * 1000);
    setRunStatus("running");
  }, [
    breakMinutes,
    focusMinutes,
    phase,
    plannedSeconds,
    remainingSeconds,
    runStatus,
    stopAlarm,
  ]);

  const pauseTimer = useCallback(() => {
    if (runStatus !== "running" || targetEndMs === null) return;
    const rem = computeRemainingSeconds(targetEndMs, Date.now());
    setRemainingSeconds(rem);
    setTargetEndMs(null);
    setRunStatus("paused");
  }, [runStatus, targetEndMs]);

  const resetTimer = useCallback(() => {
    stopAlarm();
    completionHandledRef.current = false;
    const secs = (phase === "focus" ? focusMinutes : breakMinutes) * 60;
    setPlannedSeconds(secs);
    setRemainingSeconds(secs);
    setRunStatus("idle");
    setTargetEndMs(null);
    setSessionStartedIso(null);
    setSessionFocusDate(null);
  }, [breakMinutes, focusMinutes, phase, stopAlarm]);

  const stopEarly = useCallback(() => {
    if (runStatus === "idle") return;
    stopAlarm();

    const rem =
      runStatus === "running" && targetEndMs !== null
        ? computeRemainingSeconds(targetEndMs, Date.now())
        : remainingSeconds;
    const elapsed = computeElapsedFocusSeconds(plannedSeconds, rem);

    // Reset active timer state right away
    const nextSecs = (phase === "focus" ? focusMinutes : breakMinutes) * 60;
    setRunStatus("idle");
    setTargetEndMs(null);
    setRemainingSeconds(nextSecs);
    setPlannedSeconds(nextSecs);

    if (phase !== "focus") {
      setNoticeMessage("Đã kết thúc sớm giờ nghỉ.");
      return;
    }

    if (!isPartialSessionCredited(elapsed)) {
      const mins = Math.floor(elapsed / 60);
      const secs = elapsed % 60;
      setNoticeMessage(
        `Phiên dừng sớm (${mins}p ${secs}s) dưới 5 phút nên không được tính vào Khu rừng hôm nay.`
      );
      setSessionStartedIso(null);
      setSessionFocusDate(null);
      return;
    }

    const nowIso = new Date().toISOString();
    const startedIso =
      sessionStartedIso ?? new Date(Date.now() - elapsed * 1000).toISOString();
    const fDate = sessionFocusDate ?? getLocalDateIso();

    setPromptError(null);
    setPendingPrompt({
      focusDate: fDate,
      startedAtIso: startedIso,
      endedAtIso: nowIso,
      plannedSeconds,
      actualSeconds: elapsed,
      status: "stopped_partial",
      target: linkedTarget,
    });
    setSessionStartedIso(null);
    setSessionFocusDate(null);
  }, [
    breakMinutes,
    focusMinutes,
    linkedTarget,
    phase,
    plannedSeconds,
    remainingSeconds,
    runStatus,
    sessionFocusDate,
    sessionStartedIso,
    stopAlarm,
    targetEndMs,
  ]);

  async function finalizePendingSession(markLinkedCompleted: boolean) {
    if (!pendingPrompt || isSubmittingPrompt) return;
    stopAlarm();
    setIsSubmittingPrompt(true);
    setPromptError(null);

    try {
      const result = await apiClient.focus.recordSession({
        task_id:
          pendingPrompt.target?.kind === "task" ? pendingPrompt.target.id : null,
        goal_id:
          pendingPrompt.target?.kind === "goal" ? pendingPrompt.target.id : null,
        focus_date: pendingPrompt.focusDate,
        started_at: pendingPrompt.startedAtIso,
        ended_at: pendingPrompt.endedAtIso,
        planned_seconds: pendingPrompt.plannedSeconds,
        actual_seconds: pendingPrompt.actualSeconds,
        status: pendingPrompt.status,
        mark_linked_completed: markLinkedCompleted,
      });

      setLastRecordedResult(result);
      setLastRecordedVersion((v) => v + 1);
      setPendingPrompt(null);

      // Prepare break timer after a completed focus session, or fresh focus timer after partial
      if (pendingPrompt.status === "completed") {
        setPhase("break");
        setPlannedSeconds(breakMinutes * 60);
        setRemainingSeconds(breakMinutes * 60);
        setNoticeMessage(
          markLinkedCompleted && pendingPrompt.target
            ? `Tuyệt vời! Đã lưu phiên tập trung và đánh dấu hoàn thành "${pendingPrompt.target.title}".`
            : `Đã cộng ${Math.floor(pendingPrompt.actualSeconds / 60)} phút vào Khu rừng hôm nay! Nghỉ ngơi ${breakMinutes} phút nhé.`
        );
      } else {
        setNoticeMessage(
          `Đã ghi nhận ${Math.floor(pendingPrompt.actualSeconds / 60)} phút tập trung (phiên dừng sớm ≥ 5 phút).`
        );
      }

      if (markLinkedCompleted) {
        setLinkedTargetState(null);
      }
    } catch (err) {
      setPromptError(
        err instanceof Error
          ? err.message
          : "Không thể lưu phiên tập trung. Vui lòng thử lại."
      );
    } finally {
      setIsSubmittingPrompt(false);
    }
  }

  const elapsedFocusSeconds =
    phase === "focus" && runStatus !== "idle"
      ? computeElapsedFocusSeconds(plannedSeconds, remainingSeconds)
      : 0;

  const value = useMemo<PomodoroContextValue>(
    () => ({
      phase,
      runStatus,
      focusMinutes,
      breakMinutes,
      remainingSeconds,
      plannedSeconds,
      elapsedFocusSeconds,
      linkedTarget,
      alarmVolume,
      isAlarmRinging,
      lastRecordedResult,
      lastRecordedVersion,
      noticeMessage,
      selectPreset,
      adjustFocusMinutes,
      adjustBreakMinutes,
      setLinkedTarget: setLinkedTargetState,
      setAlarmVolume: (vol) => setAlarmVolumeState(clampAlarmVolume(vol)),
      testAlarmSound: () => playChimeTone(alarmVolume),
      stopAlarm,
      switchPhase,
      startTimer,
      pauseTimer,
      resetTimer,
      stopEarly,
      clearNotice: () => setNoticeMessage(null),
    }),
    [
      phase,
      runStatus,
      focusMinutes,
      breakMinutes,
      remainingSeconds,
      plannedSeconds,
      elapsedFocusSeconds,
      linkedTarget,
      alarmVolume,
      isAlarmRinging,
      lastRecordedResult,
      lastRecordedVersion,
      noticeMessage,
      selectPreset,
      adjustFocusMinutes,
      adjustBreakMinutes,
      stopAlarm,
      switchPhase,
      startTimer,
      pauseTimer,
      resetTimer,
      stopEarly,
    ]
  );

  const showFloatingPill =
    pathname !== "/focus" && (runStatus === "running" || runStatus === "paused");

  return (
    <PomodoroContext.Provider value={value}>
      {children}

      {/* Floating Persistent Timer Pill on Non-Focus Routes */}
      {showFloatingPill && (
        <div
          role="region"
          aria-label="Bộ đếm tập trung đang chạy nền"
          className="fixed right-4 bottom-20 z-30 flex items-center gap-2.5 rounded-2xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3.5 py-2 shadow-lg md:bottom-5"
        >
          <Link
            href="/focus"
            className="flex items-center gap-2 text-xs font-bold text-[var(--text-primary)] hover:text-[var(--accent-primary)]"
          >
            {phase === "focus" ? (
              <Timer className="h-4 w-4 text-[var(--accent-primary)]" />
            ) : (
              <Coffee className="h-4 w-4 text-[var(--warning)]" />
            )}
            <span className="font-mono text-sm tabular-nums">
              {formatCountdown(remainingSeconds)}
            </span>
            {linkedTarget && (
              <span className="hidden max-w-[130px] truncate text-[11px] font-medium text-[var(--text-secondary)] sm:inline">
                · {linkedTarget.title}
              </span>
            )}
          </Link>

          <button
            type="button"
            aria-label={runStatus === "running" ? "Tạm dừng" : "Tiếp tục"}
            onClick={runStatus === "running" ? pauseTimer : startTimer}
            className="rounded-lg bg-[var(--accent-soft)] p-1.5 text-[var(--accent-primary)] hover:opacity-85"
          >
            {runStatus === "running" ? (
              <Pause className="h-3.5 w-3.5" />
            ) : (
              <Play className="h-3.5 w-3.5" />
            )}
          </button>
        </div>
      )}

      {/* Global End-of-Session "Xong việc này chưa?" Modal */}
      {pendingPrompt && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Xác nhận hoàn thành phiên tập trung"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
        >
          <div className="dn-card w-full max-w-md p-6">
            <div className="flex items-start justify-between gap-2">
              <div>
                <h2 className="text-lg font-bold text-[var(--text-primary)]">
                  {pendingPrompt.target
                    ? "Xong việc này chưa?"
                    : "Tuyệt vời! Phiên tập trung đã xong"}
                </h2>
                <p className="mt-1 text-xs text-[var(--text-secondary)]">
                  Bạn vừa tập trung{" "}
                  <span className="font-bold text-[var(--accent-primary)]">
                    {Math.floor(pendingPrompt.actualSeconds / 60)} phút
                  </span>
                  {pendingPrompt.status === "stopped_partial"
                    ? " (dừng sớm nhưng đạt ≥ 5 phút nên vẫn được ghi nhận)."
                    : "."}
                </p>
              </div>
              {isAlarmRinging && (
                <button
                  type="button"
                  onClick={stopAlarm}
                  className="inline-flex items-center gap-1 rounded-lg bg-amber-50 px-2.5 py-1 text-xs font-semibold text-[var(--warning)]"
                >
                  <BellOff className="h-3.5 w-3.5" />
                  Tắt chuông
                </button>
              )}
            </div>

            {pendingPrompt.target && (
              <div className="mt-4 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)]/60 p-3.5">
                <p className="text-[11px] font-semibold text-[var(--text-secondary)] uppercase">
                  {pendingPrompt.target.kind === "task"
                    ? "Đầu việc đang gắn"
                    : "Mục tiêu đang gắn"}
                </p>
                <p className="mt-0.5 text-sm font-bold text-[var(--text-primary)]">
                  {pendingPrompt.target.title}
                </p>
              </div>
            )}

            {promptError && (
              <p className="mt-3 rounded-lg bg-red-50 px-3 py-2 text-xs text-[var(--danger)]">
                {promptError}
              </p>
            )}

            <div className="mt-5 flex flex-col gap-2 sm:flex-row sm:justify-end">
              {pendingPrompt.target ? (
                <>
                  <button
                    type="button"
                    disabled={isSubmittingPrompt}
                    onClick={() => void finalizePendingSession(false)}
                    className="rounded-xl border border-[var(--border-subtle)] px-4 py-2 text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
                  >
                    Chưa xong, chỉ lưu phút
                  </button>
                  <button
                    type="button"
                    disabled={isSubmittingPrompt}
                    onClick={() => void finalizePendingSession(true)}
                    className="inline-flex items-center justify-center gap-1.5 rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-xs font-semibold text-white hover:opacity-90 disabled:opacity-50"
                  >
                    <CheckCircle2 className="h-4 w-4" />
                    {isSubmittingPrompt ? "Đang lưu..." : "Đã xong việc!"}
                  </button>
                </>
              ) : (
                <button
                  type="button"
                  disabled={isSubmittingPrompt}
                  onClick={() => void finalizePendingSession(false)}
                  className="inline-flex items-center justify-center gap-1.5 rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-xs font-semibold text-white hover:opacity-90 disabled:opacity-50"
                >
                  <CheckCircle2 className="h-4 w-4" />
                  {isSubmittingPrompt ? "Đang lưu..." : "Lưu vào Khu rừng hôm nay"}
                </button>
              )}
            </div>

            {isSubmittingPrompt === false && promptError && (
              <button
                type="button"
                onClick={() => {
                  stopAlarm();
                  setPendingPrompt(null);
                }}
                className="mt-2 inline-flex items-center gap-1 text-[11px] text-[var(--text-secondary)] hover:underline"
              >
                <X className="h-3 w-3" />
                Đóng hộp thoại
              </button>
            )}
          </div>
        </div>
      )}
    </PomodoroContext.Provider>
  );
}

export function usePomodoro(): PomodoroContextValue {
  const ctx = useContext(PomodoroContext);
  if (!ctx) {
    throw new Error("usePomodoro must be used inside PomodoroProvider");
  }
  return ctx;
}
