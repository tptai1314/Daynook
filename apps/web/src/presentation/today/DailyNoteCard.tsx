"use client";

import React, { useEffect, useRef, useState } from "react";
import { Check, NotebookPen, Save } from "lucide-react";

import { dailyNoteSchema, MAX_DAILY_NOTE_LEN } from "@/domain/task";

interface DailyNoteCardProps {
  date: string;
  initialContent: string;
  onSave: (content: string) => Promise<void>;
}

export function DailyNoteCard({
  date,
  initialContent,
  onSave,
}: DailyNoteCardProps) {
  const [content, setContent] = useState(initialContent);
  const [status, setStatus] = useState<"idle" | "saving" | "saved" | "error">(
    "idle"
  );
  const [errorMsg, setErrorMsg] = useState<string | null>(null);
  const lastSavedRef = useRef(initialContent);
  const debounceRef = useRef<ReturnType<typeof setTimeout> | null>(null);

  useEffect(() => {
    setContent(initialContent);
    lastSavedRef.current = initialContent;
    setStatus("idle");
    setErrorMsg(null);
  }, [date, initialContent]);

  useEffect(() => {
    return () => {
      if (debounceRef.current) {
        clearTimeout(debounceRef.current);
      }
    };
  }, []);

  async function persist(nextContent: string) {
    const parsed = dailyNoteSchema.safeParse({ content: nextContent });
    if (!parsed.success) {
      setErrorMsg(
        parsed.error.issues[0]?.message ?? "Nội dung ghi chú không hợp lệ"
      );
      setStatus("error");
      return;
    }

    setErrorMsg(null);
    setStatus("saving");
    try {
      await onSave(nextContent);
      lastSavedRef.current = nextContent;
      setStatus("saved");
    } catch {
      setErrorMsg("Không thể lưu ghi chú lúc này. Vui lòng thử lại.");
      setStatus("error");
    }
  }

  function handleChange(nextVal: string) {
    setContent(nextVal);
    setErrorMsg(null);
    setStatus("idle");

    if (debounceRef.current) {
      clearTimeout(debounceRef.current);
    }
    if (nextVal.length <= MAX_DAILY_NOTE_LEN && nextVal !== lastSavedRef.current) {
      debounceRef.current = setTimeout(() => {
        void persist(nextVal);
      }, 900);
    }
  }

  const remaining = MAX_DAILY_NOTE_LEN - content.length;

  return (
    <aside className="dn-card flex flex-col p-5">
      <div className="mb-3 flex items-center justify-between gap-2">
        <div className="flex items-center gap-2 text-[var(--accent-primary)]">
          <NotebookPen className="h-4 w-4" />
          <h2 className="text-base font-bold text-[var(--text-primary)]">
            Ghi chú trong ngày
          </h2>
        </div>

        <button
          type="button"
          onClick={() => void persist(content)}
          disabled={status === "saving" || content === lastSavedRef.current}
          className="dn-btn inline-flex items-center gap-1.5 bg-[var(--bg-surface)] px-2.5 py-1 text-xs font-medium text-[var(--text-primary)] disabled:opacity-50"
        >
          {status === "saved" ? (
            <>
              <Check className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              Đã lưu
            </>
          ) : (
            <>
              <Save className="h-3.5 w-3.5" />
              {status === "saving" ? "Đang lưu..." : "Lưu"}
            </>
          )}
        </button>
      </div>

      <textarea
        aria-label="Ghi chú trong ngày"
        value={content}
        onChange={(e) => handleChange(e.target.value)}
        rows={10}
        placeholder="Ghi lại ý tưởng, điều biết ơn hoặc tổng kết nhanh trong ngày..."
        className="dn-input min-h-[220px] w-full resize-y p-3 text-sm leading-relaxed"
      />

      <div className="mt-2 flex items-center justify-between text-xs">
        <span className="text-[var(--danger)]">{errorMsg ?? ""}</span>
        <span
          className={
            remaining < 0
              ? "font-semibold text-[var(--danger)]"
              : "text-[var(--text-secondary)]"
          }
        >
          {content.length.toLocaleString("vi-VN")} /{" "}
          {MAX_DAILY_NOTE_LEN.toLocaleString("vi-VN")} ký tự
        </span>
      </div>
    </aside>
  );
}
