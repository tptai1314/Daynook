"use client";

import React, { useCallback, useEffect, useState } from "react";
import {
  Bug,
  CheckCircle2,
  MessageSquarePlus,
  PlayCircle,
  Send,
  WifiOff,
  X,
} from "lucide-react";

import {
  buildChapterEmbedUrl,
  formatTimestampMmSs,
  MAX_FEEDBACK_MESSAGE_LEN,
  MAX_FEEDBACK_SUBJECT_LEN,
  submitFeedbackSchema,
} from "@/domain/support";
import {
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import {
  apiClient,
  type TutorialModuleChapter,
} from "@/repository/api-client";
import { useSyncEngine } from "@/service/sync-engine";

export default function SupportPage() {
  const { isOnline } = useSyncEngine();

  const [chapters, setChapters] = useState<TutorialModuleChapter[]>([]);
  const [activeChapter, setActiveChapter] =
    useState<TutorialModuleChapter | null>(null);
  const [autoplay, setAutoplay] = useState(false);
  const [isLoading, setIsLoading] = useState(true);
  const [error, setError] = useState<string | null>(null);

  // Feedback / Bug Report modal state
  const [feedbackOpen, setFeedbackOpen] = useState(false);
  const [category, setCategory] = useState<"feedback" | "bug">("feedback");
  const [subject, setSubject] = useState("");
  const [message, setMessage] = useState("");
  const [formError, setFormError] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);
  const [successNotice, setSuccessNotice] = useState<string | null>(null);

  const loadTutorials = useCallback(async () => {
    setIsLoading(true);
    setError(null);
    try {
      const list = await apiClient.support.listTutorials();
      setChapters(list);
      if (list.length > 0) {
        setActiveChapter((prev) => prev ?? list[0] ?? null);
      }
    } catch (err) {
      setError(
        err instanceof Error
          ? err.message
          : "Không thể tải thư viện video hướng dẫn."
      );
    } finally {
      setIsLoading(false);
    }
  }, []);

  useEffect(() => {
    void loadTutorials();
  }, [loadTutorials]);

  function handleSelectChapter(chapter: TutorialModuleChapter) {
    setActiveChapter(chapter);
    setAutoplay(true);
  }

  async function handleSubmitFeedback(e: React.FormEvent) {
    e.preventDefault();
    setFormError(null);

    const parsed = submitFeedbackSchema.safeParse({
      category,
      subject,
      message,
    });
    if (!parsed.success) {
      setFormError(
        parsed.error.issues[0]?.message ?? "Vui lòng kiểm tra lại thông tin."
      );
      return;
    }

    setIsSubmitting(true);
    try {
      await apiClient.support.submitFeedback({
        category: parsed.data.category,
        subject: parsed.data.subject,
        message: parsed.data.message,
        client_context: {
          viewport:
            typeof window !== "undefined"
              ? `${window.innerWidth}x${window.innerHeight}`
              : "unknown",
        },
      });
      setFeedbackOpen(false);
      setSubject("");
      setMessage("");
      setSuccessNotice(
        category === "bug"
          ? "Đã ghi nhận báo lỗi của bạn! Đội ngũ Daynook cảm ơn bạn rất nhiều."
          : "Đã gửi góp ý thành công! Cảm ơn bạn đã đồng hành cùng Daynook."
      );
    } catch (err) {
      setFormError(
        err instanceof Error ? err.message : "Không thể gửi phản hồi lúc này."
      );
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <div className="space-y-6">
      <header className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-2xl font-bold tracking-tight text-[var(--text-primary)]">
            Hỗ trợ & Hướng dẫn
          </h1>
          <p className="text-sm text-[var(--text-secondary)]">
            Video hướng dẫn chia đoạn theo từng phân hệ và kênh góp ý / báo lỗi trực tiếp.
          </p>
        </div>

        <button
          type="button"
          onClick={() => {
            setFormError(null);
            setFeedbackOpen(true);
          }}
          className="inline-flex items-center gap-2 rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-sm font-semibold text-white transition hover:opacity-90"
        >
          <MessageSquarePlus className="h-4 w-4" />
          Gửi góp ý / Báo lỗi
        </button>
      </header>

      {successNotice && (
        <div
          role="status"
          className="flex items-center justify-between gap-2 rounded-2xl border border-[var(--accent-primary)]/30 bg-[var(--accent-soft)] px-4 py-3 text-xs font-medium text-[var(--accent-primary)]"
        >
          <span className="inline-flex items-center gap-2">
            <CheckCircle2 className="h-4 w-4" />
            {successNotice}
          </span>
          <button
            type="button"
            aria-label="Đóng thông báo"
            onClick={() => setSuccessNotice(null)}
            className="rounded p-0.5 hover:bg-black/5"
          >
            <X className="h-4 w-4" />
          </button>
        </div>
      )}

      {isLoading && <TodaySkeleton />}

      {!isLoading && error && (
        <ErrorStateCard message={error} onRetry={() => void loadTutorials()} />
      )}

      {!isLoading && !error && chapters.length > 0 && (
        <div className="grid grid-cols-1 gap-5 lg:grid-cols-12">
          {/* Embedded Tutorial Player */}
          <section className="dn-card p-5 lg:col-span-7">
            <div className="mb-3 flex flex-wrap items-center justify-between gap-2">
              <div>
                <span className="rounded-full bg-[var(--accent-soft)] px-2.5 py-0.5 text-[11px] font-bold text-[var(--accent-primary)]">
                  {activeChapter?.module_code}
                </span>
                <h2 className="mt-1 text-base font-bold text-[var(--text-primary)]">
                  {activeChapter?.title}
                </h2>
              </div>
              {activeChapter && (
                <span className="rounded-lg bg-[var(--bg-muted)] px-2.5 py-1 font-mono text-xs text-[var(--text-secondary)]">
                  Mốc {formatTimestampMmSs(activeChapter.start_seconds)}
                </span>
              )}
            </div>

            {!isOnline ? (
              <div className="flex aspect-video flex-col items-center justify-center rounded-2xl border border-dashed border-[var(--border-subtle)] bg-[var(--bg-muted)]/60 p-6 text-center">
                <WifiOff className="mb-2 h-8 w-8 text-[var(--warning)]" />
                <p className="text-sm font-bold text-[var(--text-primary)]">
                  Video hướng dẫn cần kết nối Internet
                </p>
                <p className="mt-1 max-w-sm text-xs text-[var(--text-secondary)]">
                  Bạn vẫn có thể ghi chép công việc, thói quen và chạy Pomodoro bình thường khi ngoại tuyến; dữ liệu sẽ tự đồng bộ khi có mạng lại.
                </p>
              </div>
            ) : (
              activeChapter && (
                <div className="aspect-video w-full overflow-hidden rounded-2xl border border-[var(--border-subtle)] bg-black">
                  <iframe
                    key={`${activeChapter.module_code}-${activeChapter.start_seconds}-${autoplay}`}
                    src={buildChapterEmbedUrl(
                      activeChapter.video_url,
                      activeChapter.start_seconds,
                      autoplay
                    )}
                    title={activeChapter.title}
                    allow="accelerometer; autoplay; clipboard-write; encrypted-media; gyroscope; picture-in-picture"
                    allowFullScreen
                    className="h-full w-full"
                  />
                </div>
              )
            )}

            {activeChapter && (
              <p className="mt-3 text-xs leading-relaxed text-[var(--text-secondary)]">
                {activeChapter.summary}
              </p>
            )}
          </section>

          {/* Module Chapter List (click jumps directly to timestamp) */}
          <aside className="dn-card p-5 lg:col-span-5">
            <h2 className="mb-3 text-sm font-bold text-[var(--text-primary)]">
              Mục lục theo phân hệ (bấm để nhảy đúng mốc)
            </h2>
            <div className="space-y-2">
              {chapters.map((chapter) => {
                const isSelected =
                  activeChapter?.module_code === chapter.module_code;
                return (
                  <button
                    key={chapter.module_code}
                    type="button"
                    onClick={() => handleSelectChapter(chapter)}
                    className={`flex w-full items-start gap-3 rounded-xl border p-3 text-left transition ${
                      isSelected
                        ? "border-[var(--accent-primary)] bg-[var(--accent-soft)]/70"
                        : "border-[var(--border-subtle)] bg-[var(--bg-surface)] hover:bg-[var(--bg-muted)]/60"
                    }`}
                  >
                    <PlayCircle
                      className={`mt-0.5 h-4 w-4 shrink-0 ${
                        isSelected
                          ? "text-[var(--accent-primary)]"
                          : "text-[var(--text-secondary)]"
                      }`}
                    />
                    <div className="min-w-0 flex-1">
                      <div className="flex items-center justify-between gap-2">
                        <span className="text-[11px] font-bold text-[var(--accent-primary)]">
                          {chapter.module_code}
                        </span>
                        <span className="font-mono text-[11px] text-[var(--text-secondary)]">
                          {formatTimestampMmSs(chapter.start_seconds)}
                        </span>
                      </div>
                      <p className="mt-0.5 text-xs font-semibold text-[var(--text-primary)]">
                        {chapter.title}
                      </p>
                    </div>
                  </button>
                );
              })}
            </div>
          </aside>
        </div>
      )}

      {/* Feedback / Bug Report Modal */}
      {feedbackOpen && (
        <div
          role="dialog"
          aria-modal="true"
          aria-label="Gửi góp ý hoặc báo lỗi"
          className="fixed inset-0 z-50 flex items-center justify-center bg-black/55 p-4"
        >
          <div className="dn-card w-full max-w-lg p-6">
            <div className="mb-4 flex items-center justify-between">
              <h2 className="text-lg font-bold text-[var(--text-primary)]">
                Gửi góp ý / Báo lỗi
              </h2>
              <button
                type="button"
                aria-label="Đóng"
                onClick={() => setFeedbackOpen(false)}
                className="rounded-lg p-1 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
              >
                <X className="h-4 w-4" />
              </button>
            </div>

            <form onSubmit={handleSubmitFeedback} className="space-y-4">
              <div className="grid grid-cols-2 gap-2 text-xs">
                <button
                  type="button"
                  onClick={() => setCategory("feedback")}
                  className={`inline-flex items-center justify-center gap-1.5 rounded-xl border py-2.5 font-semibold transition ${
                    category === "feedback"
                      ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                      : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                  }`}
                >
                  <MessageSquarePlus className="h-4 w-4" />
                  Góp ý tính năng
                </button>
                <button
                  type="button"
                  onClick={() => setCategory("bug")}
                  className={`inline-flex items-center justify-center gap-1.5 rounded-xl border py-2.5 font-semibold transition ${
                    category === "bug"
                      ? "border-[var(--danger)] bg-red-50 text-[var(--danger)]"
                      : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                  }`}
                >
                  <Bug className="h-4 w-4" />
                  Báo lỗi hệ thống
                </button>
              </div>

              <div>
                <div className="mb-1 flex items-center justify-between text-xs">
                  <label
                    htmlFor="feedback-subject"
                    className="font-semibold text-[var(--text-secondary)]"
                  >
                    Tiêu đề
                  </label>
                  <span className="text-[11px] text-[var(--text-secondary)] tabular-nums">
                    {subject.length}/{MAX_FEEDBACK_SUBJECT_LEN}
                  </span>
                </div>
                <input
                  id="feedback-subject"
                  type="text"
                  maxLength={MAX_FEEDBACK_SUBJECT_LEN}
                  required
                  value={subject}
                  onChange={(e) => setSubject(e.target.value)}
                  placeholder="Tóm tắt ngắn gọn góp ý hoặc lỗi gặp phải..."
                  className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
                />
              </div>

              <div>
                <div className="mb-1 flex items-center justify-between text-xs">
                  <label
                    htmlFor="feedback-message"
                    className="font-semibold text-[var(--text-secondary)]"
                  >
                    Mô tả chi tiết
                  </label>
                  <span className="text-[11px] text-[var(--text-secondary)] tabular-nums">
                    {message.length}/{MAX_FEEDBACK_MESSAGE_LEN}
                  </span>
                </div>
                <textarea
                  id="feedback-message"
                  rows={5}
                  maxLength={MAX_FEEDBACK_MESSAGE_LEN}
                  required
                  value={message}
                  onChange={(e) => setMessage(e.target.value)}
                  placeholder="Mô tả chi tiết mong muốn hoặc các bước tái hiện lỗi..."
                  className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-sm outline-none focus:border-[var(--accent-primary)]"
                />
              </div>

              {formError && (
                <p className="rounded-lg bg-red-50 px-3 py-2 text-xs text-[var(--danger)]">
                  {formError}
                </p>
              )}

              <div className="flex items-center justify-end gap-2 pt-1">
                <button
                  type="button"
                  onClick={() => setFeedbackOpen(false)}
                  className="rounded-xl border border-[var(--border-subtle)] px-4 py-2 text-xs font-semibold text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                >
                  Hủy
                </button>
                <button
                  type="submit"
                  disabled={isSubmitting}
                  className="inline-flex items-center gap-1.5 rounded-xl bg-[var(--accent-primary)] px-4 py-2 text-xs font-semibold text-white hover:opacity-90 disabled:opacity-50"
                >
                  <Send className="h-3.5 w-3.5" />
                  {isSubmitting ? "Đang gửi..." : "Gửi phản hồi"}
                </button>
              </div>
            </form>
          </div>
        </div>
      )}
    </div>
  );
}
