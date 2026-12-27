"use client";

import React, {
  createContext,
  useCallback,
  useContext,
  useEffect,
  useRef,
  useState,
} from "react";

import {
  DEFAULT_BLOCK_ORDERS,
  DEFAULT_THEME_PREFERENCES,
  reconcileBlockOrders,
  reconcileScreenBlockOrder,
  sanitizeThemePreferences,
  type AestheticMode,
  type BlockOrders,
  type ColorPalette,
  type ScreenBlockKey,
  type ThemeMode,
  type ThemePreferences,
} from "@/domain/theme";
import { apiClient, type UpdatePreferencesPayload } from "@/repository/api-client";

const STORAGE_KEY = "daynook_theme_preferences_v1";
const BLOCK_ORDERS_STORAGE_KEY = "daynook_block_orders_v1";

interface ThemeContextValue extends ThemePreferences {
  blockOrders: BlockOrders;
  setAestheticMode: (mode: AestheticMode) => void;
  toggleAestheticMode: () => void;
  setColorPalette: (palette: ColorPalette) => void;
  setThemeMode: (mode: ThemeMode) => void;
  toggleThemeMode: () => void;
  setScreenBlockOrder: (screen: ScreenBlockKey, order: string[]) => void;
  resetScreenBlockOrder: (screen: ScreenBlockKey) => void;
  applyPreferences: (prefs: Partial<ThemePreferences>) => void;
  syncFromServer: () => Promise<void>;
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

function readStoredBlockOrders(): BlockOrders {
  if (typeof window === "undefined") {
    return reconcileBlockOrders(null);
  }
  try {
    const raw = window.localStorage.getItem(BLOCK_ORDERS_STORAGE_KEY);
    if (!raw) {
      return reconcileBlockOrders(null);
    }
    return reconcileBlockOrders(
      JSON.parse(raw) as Partial<Record<ScreenBlockKey, unknown>>
    );
  } catch {
    return reconcileBlockOrders(null);
  }
}

function persistBlockOrders(orders: BlockOrders) {
  if (typeof window === "undefined") {
    return;
  }
  try {
    window.localStorage.setItem(BLOCK_ORDERS_STORAGE_KEY, JSON.stringify(orders));
  } catch {
    // Ignore storage restriction
  }
}

export function ThemeProvider({ children }: { children: React.ReactNode }) {
  const [prefs, setPrefs] = useState<ThemePreferences>(
    DEFAULT_THEME_PREFERENCES
  );
  const [blockOrders, setBlockOrders] = useState<BlockOrders>(() =>
    reconcileBlockOrders(null)
  );
  const serverSyncedRef = useRef(false);

  // Hydrate stored preferences immediately on mount without SSR mismatch
  useEffect(() => {
    const stored = readStoredPreferences();
    const storedBlocks = readStoredBlockOrders();
    setPrefs(stored);
    setBlockOrders(storedBlocks);
    applyDomAttributes(stored);
  }, []);

  const pushPatchToServer = useCallback((patch: UpdatePreferencesPayload) => {
    if (!serverSyncedRef.current) return;
    void apiClient.preferences.update(patch).catch(() => {
      // Offline or transient error: local preference remains active immediately
    });
  }, []);

  const syncFromServer = useCallback(async () => {
    try {
      const remote = await apiClient.preferences.get();
      serverSyncedRef.current = true;
      const nextPrefs = sanitizeThemePreferences({
        aestheticMode: remote.aesthetic_mode,
        colorPalette: remote.color_palette,
        themeMode: remote.theme_mode,
      });
      const nextBlocks = reconcileBlockOrders(remote.block_orders);
      setPrefs(nextPrefs);
      setBlockOrders(nextBlocks);
      applyDomAttributes(nextPrefs);
      persistPreferences(nextPrefs);
      persistBlockOrders(nextBlocks);
    } catch {
      // Unauthenticated or offline — keep local preferences
    }
  }, []);

  const updatePrefs = useCallback(
    (
      updater: (prev: ThemePreferences) => ThemePreferences,
      serverPatchBuilder?: (next: ThemePreferences) => UpdatePreferencesPayload
    ) => {
      setPrefs((prev) => {
        const next = sanitizeThemePreferences(updater(prev));
        applyDomAttributes(next);
        persistPreferences(next);
        if (serverPatchBuilder) {
          pushPatchToServer(serverPatchBuilder(next));
        }
        return next;
      });
    },
    [pushPatchToServer]
  );

  const setAestheticMode = useCallback(
    (aestheticMode: AestheticMode) => {
      updatePrefs(
        (prev) => ({ ...prev, aestheticMode }),
        (next) => ({ aesthetic_mode: next.aestheticMode })
      );
    },
    [updatePrefs]
  );

  const toggleAestheticMode = useCallback(() => {
    updatePrefs(
      (prev) => ({
        ...prev,
        aestheticMode:
          prev.aestheticMode === "hand-drawn" ? "basic" : "hand-drawn",
      }),
      (next) => ({ aesthetic_mode: next.aestheticMode })
    );
  }, [updatePrefs]);

  const setColorPalette = useCallback(
    (colorPalette: ColorPalette) => {
      updatePrefs(
        (prev) => ({ ...prev, colorPalette }),
        (next) => ({ color_palette: next.colorPalette })
      );
    },
    [updatePrefs]
  );

  const setThemeMode = useCallback(
    (themeMode: ThemeMode) => {
      updatePrefs(
        (prev) => ({ ...prev, themeMode }),
        (next) => ({ theme_mode: next.themeMode })
      );
    },
    [updatePrefs]
  );

  const toggleThemeMode = useCallback(() => {
    updatePrefs(
      (prev) => ({
        ...prev,
        themeMode: prev.themeMode === "light" ? "pure-dark" : "light",
      }),
      (next) => ({ theme_mode: next.themeMode })
    );
  }, [updatePrefs]);

  const setScreenBlockOrder = useCallback(
    (screen: ScreenBlockKey, order: string[]) => {
      setBlockOrders((prev) => {
        const next: BlockOrders = {
          ...prev,
          [screen]: reconcileScreenBlockOrder(screen, order),
        };
        persistBlockOrders(next);
        pushPatchToServer({ block_orders: next });
        return next;
      });
    },
    [pushPatchToServer]
  );

  const resetScreenBlockOrder = useCallback(
    (screen: ScreenBlockKey) => {
      setScreenBlockOrder(screen, [...DEFAULT_BLOCK_ORDERS[screen]]);
    },
    [setScreenBlockOrder]
  );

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
        blockOrders,
        setAestheticMode,
        toggleAestheticMode,
        setColorPalette,
        setThemeMode,
        toggleThemeMode,
        setScreenBlockOrder,
        resetScreenBlockOrder,
        applyPreferences,
        syncFromServer,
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
