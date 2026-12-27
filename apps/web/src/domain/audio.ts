export type AudioCategory = "vocals" | "instrumental" | "mix";

export const AUDIO_CATEGORY_LABELS: Record<AudioCategory, string> = {
  instrumental: "Không lời",
  vocals: "Có lời",
  mix: "Mix",
};

const ALLOWED_YOUTUBE_HOSTS = new Set([
  "youtube.com",
  "www.youtube.com",
  "m.youtube.com",
  "music.youtube.com",
  "youtu.be",
]);

const YOUTUBE_ID_REGEX = /^[A-Za-z0-9_-]{11}$/;

export type YouTubeParseResult =
  | {
      ok: true;
      videoId: string;
      canonicalUrl: string;
      embedUrl: string;
    }
  | {
      ok: false;
      error: string;
    };

/**
 * Strictly parses and validates a YouTube URL against the allowed HTTPS host allowlist.
 * Returns canonical watch & embed URLs or a friendly Vietnamese validation error.
 */
export function parseYouTubeUrl(rawUrl: string): YouTubeParseResult {
  const trimmed = rawUrl.trim();
  if (!trimmed) {
    return { ok: false, error: "Vui lòng dán liên kết YouTube." };
  }

  let parsed: URL;
  try {
    parsed = new URL(trimmed);
  } catch {
    return {
      ok: false,
      error: "Liên kết không đúng định dạng URL (ví dụ: https://youtu.be/...).",
    };
  }

  if (parsed.protocol !== "https:") {
    return {
      ok: false,
      error: "Liên kết YouTube phải sử dụng giao thức bảo mật https://.",
    };
  }

  const host = parsed.hostname.toLowerCase();
  if (!ALLOWED_YOUTUBE_HOSTS.has(host)) {
    return {
      ok: false,
      error: "Chỉ hỗ trợ liên kết từ tên miền youtube.com hoặc youtu.be.",
    };
  }

  let videoId: string | null = null;
  if (host === "youtu.be") {
    videoId = parsed.pathname.replace(/^\/+/, "").split("/")[0] ?? null;
  } else if (parsed.pathname === "/watch") {
    videoId = parsed.searchParams.get("v");
  } else if (parsed.pathname.startsWith("/embed/")) {
    videoId = parsed.pathname.slice("/embed/".length).split("/")[0] ?? null;
  } else if (parsed.pathname.startsWith("/shorts/")) {
    videoId = parsed.pathname.slice("/shorts/".length).split("/")[0] ?? null;
  }

  if (!videoId || !YOUTUBE_ID_REGEX.test(videoId)) {
    return {
      ok: false,
      error: "Không tìm thấy mã video YouTube hợp lệ (11 ký tự) trong liên kết này.",
    };
  }

  return {
    ok: true,
    videoId,
    canonicalUrl: `https://www.youtube.com/watch?v=${videoId}`,
    embedUrl: `https://www.youtube.com/embed/${videoId}?autoplay=1&rel=0`,
  };
}

export function formatAudioDuration(seconds: number): string {
  const safe = Math.max(0, Math.floor(seconds));
  const mins = Math.floor(safe / 60);
  const secs = safe % 60;
  return `${mins}:${String(secs).padStart(2, "0")}`;
}
