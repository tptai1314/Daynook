"use client";

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useState,
} from "react";

import {
  DEFAULT_THEME_PREFERENCES,
  sanitizeThemePreferences,
  type AestheticMode,
  type ColorPalette,
  type ThemeMode,
  type ThemePreferences,
} from "@/domain/theme";

const STORAGE_KEY = "daynook_theme_preferences_v1";

interface ThemeContextValue extends ThemePreferences {
  setAestheticMode: (mode: AestheticMode) => void;
  toggleAestheticMode: () => void;
  setColorPalette: (palette: ColorPalette) => void;
  setThemeMode: (mode: ThemeMode) => void;
  toggleThemeMode: () => void;
  applyPreferences: (prefs: Partial<ThemePreferences>) => void;
}

const ThemeContext = createContext<ThemeContextValue | null>(null);

function applyDomAttributes(prefs: ThemePreferences) {
  if (typeof document === "undefined") {
    return;
  }
  const root = document.documentElement;
  root.dataset.aesthetic = prefs.aestheticMode;
  root.dataset.palette = prefs.colorPalette;
  root.dataset.theme = prefs.themeMode;
}

function readStoredPreferences(): ThemePreferences {
  if (typeof window === "undefined") {
    return DEFAULT_THEME_PREFERENCES;
  }
  try {
    const raw = window.localStorage.getItem(STORAGE_KEY);
    if (!raw) {
      return DEFAULT_THEME_PREFERENCES;
    }
    return sanitizeThemePreferences(
      JSON.parse(raw) as Partial<Record<keyof ThemePreferences, unknown>>
    );
  } catch {
    return DEFAULT_THEME_PREFERENCES;
  }
}

function persistPreferences(prefs: ThemePreferences) {
  if (typeof window === "undefined") {
    return;
  }
  try {
    window.localStorage.setItem(STORAGE_KEY, JSON.stringify(prefs));
  } catch {
    // Ignore storage quota or private-mode restriction
  }
}

export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const [prefs, setPrefs] = useState<ThemePreferences>(
    DEFAULT_THEME_PREFERENCES
  );

  // Hydrate stored preferences on mount without SSR mismatch
  useEffect(() => {
    const stored = readStoredPreferences();
    setPrefs(stored);
    applyDomAttributes(stored);
  }, []);

  const updatePrefs = useCallback(
    (updater: (prev: ThemePreferences) => ThemePreferences) => {
      setPrefs((prev) => {
        const next = sanitizeThemePreferences(updater(prev));
        applyDomAttributes(next);
        persistPreferences(next);
        return next;
      });
    },
    []
  );

  const setAestheticMode = useCallback(
    (aestheticMode: AestheticMode) => {
      updatePrefs((prev) => ({ ...prev, aestheticMode }));
    },
    [updatePrefs]
  );

  const toggleAestheticMode = useCallback(() => {
    updatePrefs((prev) => ({
      ...prev,
      aestheticMode:
        prev.aestheticMode === "hand-drawn" ? "basic" : "hand-drawn",
    }));
  }, [updatePrefs]);

  const setColorPalette = useCallback(
    (colorPalette: ColorPalette) => {
      updatePrefs((prev) => ({ ...prev, colorPalette }));
    },
    [updatePrefs]
  );

  const setThemeMode = useCallback(
    (themeMode: ThemeMode) => {
      updatePrefs((prev) => ({ ...prev, themeMode }));
    },
    [updatePrefs]
  );

  const toggleThemeMode = useCallback(() => {
    updatePrefs((prev) => ({
      ...prev,
      themeMode: prev.themeMode === "light" ? "pure-dark" : "light",
    }));
  }, [updatePrefs]);

  const applyPreferences = useCallback(
    (partial: Partial<ThemePreferences>) => {
      updatePrefs((prev) => ({ ...prev, ...partial }));
    },
    [updatePrefs]
  );

  return (
    <ThemeContext.Provider
      value={{
        ...prefs,
        setAestheticMode,
        toggleAestheticMode,
        setColorPalette,
        setThemeMode,
        toggleThemeMode,
        applyPreferences,
      }}
    >
      {children}
    </ThemeContext.Provider>
  );
}

export function useTheme(): ThemeContextValue {
  const ctx = useContext(ThemeContext);
  if (!ctx) {
    throw new Error("useTheme phải được sử dụng bên trong ThemeProvider");
  }
  return ctx;
}
