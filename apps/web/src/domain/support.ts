import { z } from "zod";

export const MAX_FEEDBACK_SUBJECT_LEN = 150;
export const MAX_FEEDBACK_MESSAGE_LEN = 4000;

export const submitFeedbackSchema = z.object({
  category: z.enum(["feedback", "bug"]),
  subject: z
    .string()
    .trim()
    .min(1, "Vui lòng nhập tiêu đề góp ý hoặc báo lỗi")
    .max(
      MAX_FEEDBACK_SUBJECT_LEN,
      `Tiêu đề không được vượt quá ${MAX_FEEDBACK_SUBJECT_LEN} ký tự`
    ),
  message: z
    .string()
    .trim()
    .min(1, "Vui lòng nhập nội dung chi tiết")
    .max(
      MAX_FEEDBACK_MESSAGE_LEN,
      `Nội dung không được vượt quá ${MAX_FEEDBACK_MESSAGE_LEN} ký tự`
    ),
});

export function buildChapterEmbedUrl(
  baseEmbedUrl: string,
  startSeconds: number,
  autoplay: boolean
): string {
  const safeStart = Math.max(0, Math.floor(startSeconds));
  const sep = baseEmbedUrl.includes("?") ? "&" : "?";
  return `${baseEmbedUrl}${sep}start=${safeStart}&autoplay=${autoplay ? 1 : 0}&rel=0`;
}

export function formatTimestampMmSs(totalSeconds: number): string {
  const safe = Math.max(0, Math.floor(totalSeconds));
  const mins = Math.floor(safe / 60);
  const secs = safe % 60;
  return `${String(mins).padStart(2, "0")}:${String(secs).padStart(2, "0")}`;
}
