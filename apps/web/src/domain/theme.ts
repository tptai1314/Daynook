export type AestheticMode = "hand-drawn" | "basic";
export type ThemeMode = "light" | "pure-dark";

export const COLOR_PALETTES = [
  { id: "bamboo-green", label: "Rừng tre xanh", swatch: "#2f6f4e" },
  { id: "pastel-blossom", label: "Hoa anh đào", swatch: "#c45e7d" },
  { id: "minimal-mono", label: "Đen trắng tối giản", swatch: "#1f1f1f" },
  { id: "warm-latte", label: "Latte ấm áp", swatch: "#9a663e" },
  { id: "ocean-mist", label: "Sương biển", swatch: "#1f6f8b" },
  { id: "sunset-clay", label: "Hoàng hôn đất nung", swatch: "#c65d3b" },
  { id: "lavender-dusk", label: "Oải hương chiều", swatch: "#6b52a8" },
  { id: "forest-moss", label: "Rêu rừng", swatch: "#426b38" },
  { id: "nordic-slate", label: "Xanh đá Bắc Âu", swatch: "#415a80" },
  { id: "honey-ochre", label: "Mật ong vàng", swatch: "#b58018" },
] as const;

export type ColorPalette = (typeof COLOR_PALETTES)[number]["id"];

export interface ThemePreferences {
  aestheticMode: AestheticMode;
  colorPalette: ColorPalette;
  themeMode: ThemeMode;
}

export const DEFAULT_THEME_PREFERENCES: ThemePreferences = {
  aestheticMode: "hand-drawn",
  colorPalette: "bamboo-green",
  themeMode: "light",
};

const VALID_PALETTE_SET = new Set<string>(COLOR_PALETTES.map((p) => p.id));

export function isValidAestheticMode(val: unknown): val is AestheticMode {
  return val === "hand-drawn" || val === "basic";
}

export function isValidThemeMode(val: unknown): val is ThemeMode {
  return val === "light" || val === "pure-dark";
}

export function isValidColorPalette(val: unknown): val is ColorPalette {
  return typeof val === "string" && VALID_PALETTE_SET.has(val);
}

export function sanitizeThemePreferences(
  raw: Partial<Record<keyof ThemePreferences, unknown>> | null | undefined
): ThemePreferences {
  if (!raw) {
    return DEFAULT_THEME_PREFERENCES;
  }
  return {
    aestheticMode: isValidAestheticMode(raw.aestheticMode)
      ? raw.aestheticMode
      : DEFAULT_THEME_PREFERENCES.aestheticMode,
    colorPalette: isValidColorPalette(raw.colorPalette)
      ? raw.colorPalette
      : DEFAULT_THEME_PREFERENCES.colorPalette,
    themeMode: isValidThemeMode(raw.themeMode)
      ? raw.themeMode
      : DEFAULT_THEME_PREFERENCES.themeMode,
  };
}
