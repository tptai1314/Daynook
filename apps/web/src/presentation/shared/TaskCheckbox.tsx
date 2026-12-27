"use client";

import React from "react";
import { Check } from "lucide-react";

import { useTheme } from "@/service/theme-provider";

export interface TaskCheckboxProps {
  checked: boolean;
  onChange: (nextChecked: boolean) => void;
  label: string;
  id?: string;
  disabled?: boolean;
  className?: string;
}

/**
 * Dual-aesthetic interactive task checkbox:
 * - `hand-drawn` (Sketch / Bullet Journal): hand-drawn SVG ink box + organic checkmark
 *   + natural hand-sketched strikethrough stroke across completed text.
 * - `basic` (Minimalist Flat): clean uniform rounded checkbox + Lucide Check icon
 *   + crisp straight strikethrough.
 */
export function TaskCheckbox({
  checked,
  onChange,
  label,
  id,
  disabled = false,
  className = "",
}: TaskCheckboxProps) {
  const { aestheticMode } = useTheme();
  const isSketch = aestheticMode === "hand-drawn";

  return (
    <label
      htmlFor={id}
      data-variant={aestheticMode}
      className={`group inline-flex cursor-pointer items-center gap-3 select-none ${
        disabled ? "cursor-not-allowed opacity-60" : ""
      } ${className}`}
    >
      <input
        id={id}
        type="checkbox"
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange(e.target.checked)}
        className="sr-only"
      />

      {isSketch ? (
        <span
          aria-hidden="true"
          className="relative flex h-6 w-6 shrink-0 items-center justify-center rounded-md transition-transform duration-150 group-focus-within:ring-2 group-focus-within:ring-[var(--accent-primary)] group-focus-within:ring-offset-1 group-active:scale-90"
        >
          <svg
            viewBox="0 0 28 28"
            className="h-6 w-6 overflow-visible"
            fill="none"
          >
            {/* Hand-drawn slightly asymmetric ink box */}
            <path
              d="M4.5 6.2 C9.5 4.4, 19.2 4.8, 23.2 5.8 C24.3 10.6, 23.8 18.8, 22.8 23.1 C17.5 24.1, 9.6 23.6, 4.9 22.7 C3.8 17.8, 4.1 10.5, 4.5 6.2 Z"
              stroke={
                checked ? "var(--accent-primary)" : "var(--border-ink)"
              }
              strokeWidth="2.1"
              strokeLinecap="round"
              strokeLinejoin="round"
              fill={checked ? "var(--accent-soft)" : "var(--bg-surface)"}
            />
            {checked && (
              /* Organic ink-pen checkmark */
              <path
                d="M7.5 14.4 C10.1 16.9, 11.6 19.1, 12.6 20.1 C15.2 15.6, 18.9 10.8, 23.6 6.8"
                stroke="var(--accent-primary)"
                strokeWidth="2.6"
                strokeLinecap="round"
                strokeLinejoin="round"
              />
            )}
          </svg>
        </span>
      ) : (
        <span
          aria-hidden="true"
          className={`flex h-5 w-5 shrink-0 items-center justify-center rounded-md border transition-colors duration-150 group-focus-within:ring-2 group-focus-within:ring-[var(--accent-primary)] group-focus-within:ring-offset-1 ${
            checked
              ? "border-[var(--accent-primary)] bg-[var(--accent-primary)] text-white"
              : "border-[var(--border-subtle)] bg-[var(--bg-surface)] group-hover:border-[var(--accent-primary)]"
          }`}
        >
          {checked && <Check className="h-3.5 w-3.5 stroke-[2.5]" />}
        </span>
      )}

      <span
        className={`relative text-sm leading-snug transition-colors duration-150 ${
          checked
            ? "text-[var(--text-secondary)]"
            : "text-[var(--text-primary)]"
        } ${!isSketch && checked ? "line-through" : ""}`}
      >
        {label}
        {isSketch && checked && (
          /* Natural hand-drawn wavy strikethrough */
          <svg
            aria-hidden="true"
            viewBox="0 0 120 10"
            preserveAspectRatio="none"
            className="pointer-events-none absolute top-1/2 left-0 h-2.5 w-full -translate-y-1/2"
          >
            <path
              d="M1 5.6 Q 28 3.2, 58 5.4 T 119 4.8"
              stroke="var(--accent-primary)"
              strokeWidth="1.9"
              strokeLinecap="round"
              fill="none"
              opacity="0.75"
            />
          </svg>
        )}
      </span>
    </label>
  );
}
