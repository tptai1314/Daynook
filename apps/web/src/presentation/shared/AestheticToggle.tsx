"use client";

import React from "react";
import { LayoutGrid, Moon, PenTool, Sun } from "lucide-react";

import { useTheme } from "@/service/theme-provider";

interface AestheticToggleProps {
  compact?: boolean;
}

/**
 * Instant (< 50ms) switcher between:
 * - Hand-drawn (Sketch / Bullet Journal) vs Basic (Minimalist Flat)
 * - Light vs Pure Dark surface mode
 */
export function AestheticToggle({ compact = false }: AestheticToggleProps) {
  const { aestheticMode, setAestheticMode, themeMode, toggleThemeMode } =
    useTheme();

  return (
    <div className="flex items-center gap-1.5">
      <div
        role="group"
        aria-label="Chế độ thẩm mỹ"
        className="inline-flex items-center rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)] p-0.5 text-xs"
      >
        <button
          type="button"
          aria-pressed={aestheticMode === "hand-drawn"}
          onClick={() => setAestheticMode("hand-drawn")}
          title="Chế độ Vẽ tay (Bullet Journal)"
          className={`inline-flex items-center gap-1 rounded-lg px-2 py-1 font-medium transition ${
            aestheticMode === "hand-drawn"
              ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
              : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          }`}
        >
          <PenTool className="h-3.5 w-3.5" />
          {!compact && <span>Vẽ tay</span>}
        </button>
        <button
          type="button"
          aria-pressed={aestheticMode === "basic"}
          onClick={() => setAestheticMode("basic")}
          title="Chế độ Basic (Phẳng tối giản)"
          className={`inline-flex items-center gap-1 rounded-lg px-2 py-1 font-medium transition ${
            aestheticMode === "basic"
              ? "bg-[var(--bg-surface)] text-[var(--accent-primary)] shadow-xs"
              : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
          }`}
        >
          <LayoutGrid className="h-3.5 w-3.5" />
          {!compact && <span>Basic</span>}
        </button>
      </div>

      <button
        type="button"
        onClick={toggleThemeMode}
        aria-label={
          themeMode === "light"
            ? "Chuyển sang nền tối Pure Dark"
            : "Chuyển sang nền sáng Light"
        }
        title={
          themeMode === "light"
            ? "Chuyển sang nền tối đen tuyền (Pure Dark)"
            : "Chuyển sang nền sáng (Light)"
        }
        className="flex h-7 w-7 items-center justify-center rounded-lg border border-[var(--border-subtle)] bg-[var(--bg-surface)] text-[var(--text-secondary)] transition hover:text-[var(--text-primary)]"
      >
        {themeMode === "light" ? (
          <Moon className="h-3.5 w-3.5" />
        ) : (
          <Sun className="h-3.5 w-3.5" />
        )}
      </button>
    </div>
  );
}
