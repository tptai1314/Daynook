"use client";

import React from "react";
import { AlertCircle, Inbox, RefreshCw } from "lucide-react";

/**
 * Dual-aesthetic skeleton placeholder displayed while Today view data loads.
 */
export function TodaySkeleton() {
  return (
    <div
      role="status"
      aria-live="polite"
      aria-label="Đang tải danh sách công việc..."
      className="grid grid-cols-1 gap-5 lg:grid-cols-3"
    >
      <div className="space-y-4 lg:col-span-2">
        <div className="dn-card space-y-3 p-4">
          <div className="h-9 w-full animate-pulse rounded-lg bg-[var(--bg-muted)]" />
          <div className="flex gap-2">
            <div className="h-7 w-28 animate-pulse rounded-lg bg-[var(--bg-muted)]" />
            <div className="h-7 w-24 animate-pulse rounded-lg bg-[var(--bg-muted)]" />
            <div className="h-7 w-24 animate-pulse rounded-lg bg-[var(--bg-muted)]" />
          </div>
        </div>

        <div className="dn-card space-y-3 p-4">
          <div className="h-4 w-36 animate-pulse rounded bg-[var(--bg-muted)]" />
          <div className="h-12 w-full animate-pulse rounded-xl bg-[var(--bg-muted)]" />
          <div className="h-12 w-full animate-pulse rounded-xl bg-[var(--bg-muted)]" />
          <div className="h-12 w-full animate-pulse rounded-xl bg-[var(--bg-muted)]" />
        </div>
      </div>

      <div className="dn-card space-y-3 p-5 lg:col-span-1">
        <div className="h-5 w-40 animate-pulse rounded bg-[var(--bg-muted)]" />
        <div className="h-52 w-full animate-pulse rounded-xl bg-[var(--bg-muted)]" />
      </div>
    </div>
  );
}

export interface ErrorStateCardProps {
  message: string;
  onRetry: () => void;
  isRetrying?: boolean;
}

/**
 * Accessible Vietnamese error banner with mandatory "Thử lại" action and double-submit guard.
 */
export function ErrorStateCard({
  message,
  onRetry,
  isRetrying = false,
}: ErrorStateCardProps) {
  return (
    <div
      role="alert"
      className="dn-card flex flex-wrap items-center justify-between gap-3 border-[var(--danger)] p-4 text-sm"
    >
      <div className="flex items-center gap-2.5 text-[var(--danger)]">
        <AlertCircle className="h-4 w-4 shrink-0" />
        <span>{message}</span>
      </div>
      <button
        type="button"
        disabled={isRetrying}
        onClick={onRetry}
        className="dn-btn inline-flex items-center gap-1.5 bg-[var(--bg-surface)] px-3 py-1.5 text-xs font-semibold text-[var(--text-primary)] disabled:cursor-not-allowed disabled:opacity-60"
      >
        <RefreshCw className={`h-3.5 w-3.5 ${isRetrying ? "animate-spin" : ""}`} />
        {isRetrying ? "Đang thử lại..." : "Thử lại"}
      </button>
    </div>
  );
}

export interface EmptyStateCardProps {
  title: string;
  description: string;
}

/**
 * Friendly Vietnamese empty state guiding the user toward their next action.
 */
export function EmptyStateCard({ title, description }: EmptyStateCardProps) {
  return (
    <div className="dn-card flex flex-col items-center justify-center p-8 text-center">
      <div className="mb-3 flex h-11 w-11 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent-primary)]">
        <Inbox className="h-5 w-5" />
      </div>
      <p className="text-sm font-bold text-[var(--text-primary)]">{title}</p>
      <p className="mt-1 max-w-md text-xs leading-relaxed text-[var(--text-secondary)]">
        {description}
      </p>
    </div>
  );
}
