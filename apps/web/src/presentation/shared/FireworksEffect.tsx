"use client";

import React, { useEffect, useRef } from "react";
import confetti from "canvas-confetti";
import { Sparkles } from "lucide-react";

interface FireworksEffectProps {
  completionPct: number;
  totalTasks: number;
  dateKey: string;
}

/**
 * Triggers a celebratory confetti burst when daily task completion transitions
 * to 100% (with at least 1 task), without re-firing on unchanged reloads.
 * Respects `prefers-reduced-motion: reduce` by suppressing particle motion.
 */
export function FireworksEffect({
  completionPct,
  totalTasks,
  dateKey,
}: FireworksEffectProps) {
  const isPerfect = totalTasks > 0 && completionPct >= 100;
  const prevStateRef = useRef<{ dateKey: string; wasPerfect: boolean }>({
    dateKey,
    wasPerfect: isPerfect,
  });

  useEffect(() => {
    const prev = prevStateRef.current;
    const transitionedToPerfect =
      prev.dateKey === dateKey && !prev.wasPerfect && isPerfect;

    prevStateRef.current = { dateKey, wasPerfect: isPerfect };

    if (!transitionedToPerfect) {
      return;
    }

    const prefersReducedMotion =
      typeof window !== "undefined" &&
      typeof window.matchMedia === "function" &&
      window.matchMedia("(prefers-reduced-motion: reduce)").matches;

    if (prefersReducedMotion) {
      return;
    }

    try {
      confetti({
        particleCount: 70,
        spread: 68,
        origin: { x: 0.25, y: 0.65 },
      });
      setTimeout(() => {
        confetti({
          particleCount: 70,
          spread: 68,
          origin: { x: 0.75, y: 0.65 },
        });
      }, 180);
    } catch {
      // Gracefully ignore in environments without HTMLCanvasElement support
    }
  }, [isPerfect, dateKey]);

  if (!isPerfect) {
    return null;
  }

  return (
    <div
      role="status"
      className="dn-card flex items-center gap-2.5 border-[var(--accent-primary)] bg-[var(--accent-soft)] px-4 py-3 text-sm font-medium text-[var(--accent-primary)]"
    >
      <Sparkles className="h-4 w-4 shrink-0" />
      <span>
        Tuyệt vời! Bạn đã hoàn thành 100% công việc trong ngày hôm nay!
      </span>
    </div>
  );
}
