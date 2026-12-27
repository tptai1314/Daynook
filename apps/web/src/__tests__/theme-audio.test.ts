import { describe, expect, it } from "vitest";

import { parseYouTubeUrl } from "@/domain/audio";
import {
  COLOR_PALETTES,
  reconcileBlockOrders,
  reconcileScreenBlockOrder,
  sanitizeThemePreferences,
} from "@/domain/theme";

describe("Theme, 4-screen Block Orders & YouTube URL parser", () => {
  it("supports 2 aesthetic modes, all 10 palettes, Light/Pure Dark and sanitizes invalid values", () => {
    expect(COLOR_PALETTES).toHaveLength(10);

    const valid = sanitizeThemePreferences({
      aestheticMode: "basic",
      colorPalette: "lavender-dusk",
      themeMode: "pure-dark",
    });
    expect(valid).toEqual({
      aestheticMode: "basic",
      colorPalette: "lavender-dusk",
      themeMode: "pure-dark",
    });

    const sanitized = sanitizeThemePreferences({
      aestheticMode: "invalid-mode",
      colorPalette: "non-existent",
      themeMode: "sepia",
    });
    expect(sanitized).toEqual({
      aestheticMode: "hand-drawn",
      colorPalette: "bamboo-green",
      themeMode: "light",
    });
  });

  it("reconciles 4-screen block orders by stripping unknown/duplicate keys and restoring missing canonical blocks", () => {
    expect(
      reconcileScreenBlockOrder("today", ["daily_note", "unknown", "daily_note", "up_next"])
    ).toEqual(["daily_note", "up_next", "tasks"]);

    const reconciled = reconcileBlockOrders({
      today: ["tasks", "daily_note", "up_next"],
      habits: ["charts"],
      weekly: null,
      yearly: ["months", "ring", "vision"],
    });
    expect(reconciled).toEqual({
      today: ["tasks", "daily_note", "up_next"],
      habits: ["charts", "summary", "grid"],
      weekly: ["header", "days", "progress"],
      yearly: ["months", "ring", "vision"],
    });
  });

  it("parses valid YouTube URLs and rejects non-YouTube or malformed URLs with clear Vietnamese errors", () => {
    const watch = parseYouTubeUrl("https://www.youtube.com/watch?v=jfKfPfyJRdk&t=42");
    expect(watch.ok).toBe(true);
    if (watch.ok) {
      expect(watch.videoId).toBe("jfKfPfyJRdk");
      expect(watch.embedUrl).toContain("https://www.youtube.com/embed/jfKfPfyJRdk");
    }

    const short = parseYouTubeUrl("https://youtu.be/5qap5aO4i9A");
    expect(short.ok).toBe(true);
    if (short.ok) {
      expect(short.videoId).toBe("5qap5aO4i9A");
    }

    const music = parseYouTubeUrl("https://music.youtube.com/watch?v=jfKfPfyJRdk");
    expect(music.ok).toBe(true);

    const badHost = parseYouTubeUrl("https://vimeo.com/123456789");
    expect(badHost.ok).toBe(false);
    if (!badHost.ok) {
      expect(badHost.error).toContain("youtube.com");
    }

    const badProtocol = parseYouTubeUrl("http://www.youtube.com/watch?v=jfKfPfyJRdk");
    expect(badProtocol.ok).toBe(false);

    const badId = parseYouTubeUrl("https://www.youtube.com/watch?v=too_short");
    expect(badId.ok).toBe(false);
  });
});
