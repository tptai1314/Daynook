"use client";

import React from "react";
import { Cloud, CloudOff, RefreshCw, AlertTriangle } from "lucide-react";

import { useSyncEngine } from "@/service/sync-engine";

export interface SyncStatusBadgeProps {
  compact?: boolean;
}

export function SyncStatusBadge({ compact = false }: SyncStatusBadgeProps) {
  const { status, pendingCount, syncNow } = useSyncEngine();

  const label =
    status === "offline"
      ? pendingCount > 0
        ? `Ngoại tuyến (${pendingCount} chờ)`
        : "Đang ngoại tuyến"
      : status === "syncing"
        ? "Đang đồng bộ..."
        : status === "error"
          ? "Chờ đồng bộ lại"
          : pendingCount > 0
            ? `Chờ đồng bộ (${pendingCount})`
            : "Đã đồng bộ";

  const toneClasses =
    status === "offline"
      ? "border-[var(--warning)]/40 bg-amber-50 text-[var(--warning)]"
      : status === "error"
        ? "border-[var(--danger)]/40 bg-red-50 text-[var(--danger)]"
        : "border-[var(--border-subtle)] bg-[var(--bg-muted)]/70 text-[var(--text-secondary)]";

  return (
    <button
      type="button"
      onClick={() => void syncNow()}
      disabled={status === "syncing" || status === "offline"}
      title="Nhấn để đồng bộ dữ liệu đa thiết bị ngay"
      aria-label={`Trạng thái đồng bộ: ${label}`}
      className={`inline-flex items-center gap-1.5 rounded-xl border px-2.5 py-1.5 text-xs font-medium transition hover:text-[var(--text-primary)] disabled:cursor-default ${toneClasses}`}
    >
      {status === "offline" ? (
        <CloudOff className="h-3.5 w-3.5 shrink-0" />
      ) : status === "syncing" ? (
        <RefreshCw className="h-3.5 w-3.5 shrink-0 animate-spin text-[var(--accent-primary)]" />
      ) : status === "error" ? (
        <AlertTriangle className="h-3.5 w-3.5 shrink-0" />
      ) : (
        <Cloud className="h-3.5 w-3.5 shrink-0 text-[var(--accent-primary)]" />
      )}
      {!compact && <span className="truncate">{label}</span>}
    </button>
  );
}
