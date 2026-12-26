import React, { useState } from "react";
import { render, screen } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { beforeEach, describe, expect, it } from "vitest";

import {
  COLOR_PALETTES,
  DEFAULT_THEME_PREFERENCES,
  sanitizeThemePreferences,
} from "@/domain/theme";
import { AestheticToggle } from "@/presentation/shared/AestheticToggle";
import { TaskCheckbox } from "@/presentation/shared/TaskCheckbox";
import { ThemeProvider } from "@/service/theme-provider";

function ThemeHarness() {
  const [checked, setChecked] = useState(true);
  const [draft, setDraft] = useState("Ghi chú đang nhập dở");

  return (
    <ThemeProvider>
      <AestheticToggle />
      <input
        aria-label="Draft note"
        value={draft}
        onChange={(e) => setDraft(e.target.value)}
      />
      <TaskCheckbox
        id="sample-cb"
        checked={checked}
        onChange={setChecked}
        label="Đọc sách 20 phút"
      />
    </ThemeProvider>
  );
}

describe("Dual-aesthetic theming (Sketch vs Basic)", () => {
  beforeEach(() => {
    window.localStorage.clear();
    document.documentElement.dataset.aesthetic = "hand-drawn";
    document.documentElement.dataset.palette = "bamboo-green";
    document.documentElement.dataset.theme = "light";
  });

  it("sanitizes invalid theme preferences back to safe defaults", () => {
    expect(COLOR_PALETTES).toHaveLength(10);
    expect(
      sanitizeThemePreferences({
        aestheticMode: "unknown",
        colorPalette: "invalid",
        themeMode: "neon",
      })
    ).toEqual(DEFAULT_THEME_PREFERENCES);
  });

  it("switches instantly between hand-drawn and basic modes without losing form input state", async () => {
    const user = userEvent.setup();
    render(<ThemeHarness />);

    const draftInput = screen.getByLabelText("Draft note") as HTMLInputElement;
    expect(draftInput.value).toBe("Ghi chú đang nhập dở");

    // Defaults to hand-drawn mode
    expect(document.documentElement.dataset.aesthetic).toBe("hand-drawn");
    const labelEl = screen.getByText("Đọc sách 20 phút").closest("label");
    expect(labelEl?.dataset.variant).toBe("hand-drawn");

    // Switch to Basic mode
    await user.click(screen.getByRole("button", { name: /Basic/i }));
    expect(document.documentElement.dataset.aesthetic).toBe("basic");
    expect(labelEl?.dataset.variant).toBe("basic");

    // Form draft remains completely intact
    expect(draftInput.value).toBe("Ghi chú đang nhập dở");

    // Toggle Pure Dark mode
    await user.click(
      screen.getByRole("button", { name: /Chuyển sang nền tối Pure Dark/i })
    );
    expect(document.documentElement.dataset.theme).toBe("pure-dark");
  });

  it("toggles TaskCheckbox state in both hand-drawn and basic variants", async () => {
    const user = userEvent.setup();
    render(<ThemeHarness />);

    const checkbox = screen.getByRole("checkbox", {
      name: "Đọc sách 20 phút",
    }) as HTMLInputElement;
    expect(checkbox.checked).toBe(true);

    await user.click(checkbox);
    expect(checkbox.checked).toBe(false);

    await user.click(screen.getByRole("button", { name: /Basic/i }));
    await user.click(checkbox);
    expect(checkbox.checked).toBe(true);
  });
});
