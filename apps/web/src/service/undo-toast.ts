"use client";

import { useCallback, useEffect, useRef, useState } from "react";

export const MIN_UNDO_DURATION_MS = 8_000;
export const DEFAULT_UNDO_DURATION_MS = 9_000;
export const MAX_UNDO_DURATION_MS = 10_000;

export interface UndoActionItem {
  id: string;
  message: string;
  isBatch?: boolean;
  onUndo: () => Promise<void> | void;
  expiresAt: number;
}

type Listener = (item: UndoActionItem | null) => void;

/**
 * Pure single-step Undo toast coordinator supporting both single-item and batch operations
 * (e.g., task delete/toggle/reschedule, rollover-backlog, habit bulk check) with an 8–10s window.
 */
export class UndoToastManager {
  private current: UndoActionItem | null = null;
  private timer: ReturnType<typeof setTimeout> | null = null;
  private listeners = new Set<Listener>();
  private counter = 0;

  public getCurrent(): UndoActionItem | null {
    return this.current;
  }

  public subscribe(listener: Listener): () => void {
    this.listeners.add(listener);
    listener(this.current);
    return () => {
      this.listeners.delete(listener);
    };
  }

  public push(params: {
    message: string;
    onUndo: () => Promise<void> | void;
    isBatch?: boolean;
    durationMs?: number;
  }): UndoActionItem {
    this.clearTimer();
    const clampedDuration = Math.min(
      MAX_UNDO_DURATION_MS,
      Math.max(
        MIN_UNDO_DURATION_MS,
        params.durationMs ?? DEFAULT_UNDO_DURATION_MS
      )
    );

    this.counter += 1;
    const item: UndoActionItem = {
      id: `undo-${this.counter}`,
      message: params.message,
      isBatch: params.isBatch ?? false,
      onUndo: params.onUndo,
      expiresAt: Date.now() + clampedDuration,
    };

    this.current = item;
    this.emit();

    this.timer = setTimeout(() => {
      if (this.current?.id === item.id) {
        this.current = null;
        this.timer = null;
        this.emit();
      }
    }, clampedDuration);

    return item;
  }

  public dismiss(): void {
    this.clearTimer();
    if (this.current !== null) {
      this.current = null;
      this.emit();
    }
  }

  public async triggerUndo(): Promise<boolean> {
    const active = this.current;
    if (!active) {
      return false;
    }
    this.clearTimer();
    this.current = null;
    this.emit();
    await active.onUndo();
    return true;
  }

  private clearTimer(): void {
    if (this.timer !== null) {
      clearTimeout(this.timer);
      this.timer = null;
    }
  }

  private emit(): void {
    for (const listener of this.listeners) {
      listener(this.current);
    }
  }
}

export function useUndoToast(durationMs = DEFAULT_UNDO_DURATION_MS) {
  const managerRef = useRef<UndoToastManager | null>(null);
  if (managerRef.current === null) {
    managerRef.current = new UndoToastManager();
  }

  const [activeToast, setActiveToast] = useState<UndoActionItem | null>(null);
  const [isUndoing, setIsUndoing] = useState(false);

  useEffect(() => {
    const mgr = managerRef.current;
    if (!mgr) return;
    const unsubscribe = mgr.subscribe(setActiveToast);
    return () => {
      unsubscribe();
      mgr.dismiss();
    };
  }, []);

  const showUndo = useCallback(
    (
      message: string,
      onUndo: () => Promise<void> | void,
      options?: { isBatch?: boolean }
    ) => {
      managerRef.current?.push({
        message,
        onUndo,
        isBatch: options?.isBatch,
        durationMs,
      });
    },
    [durationMs]
  );

  const handleUndo = useCallback(async () => {
    if (!managerRef.current || isUndoing) return;
    setIsUndoing(true);
    try {
      await managerRef.current.triggerUndo();
    } finally {
      setIsUndoing(false);
    }
  }, [isUndoing]);

  const dismiss = useCallback(() => {
    managerRef.current?.dismiss();
  }, []);

  return {
    activeToast,
    isUndoing,
    showUndo,
    handleUndo,
    dismiss,
  };
}
