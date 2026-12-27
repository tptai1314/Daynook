import React from "react";
import { render, screen, waitFor } from "@testing-library/react";
import userEvent from "@testing-library/user-event";
import { describe, expect, it, vi } from "vitest";

import { ConfirmDialog } from "@/presentation/shared/ConfirmDialog";
import {
  EmptyStateCard,
  ErrorStateCard,
  TodaySkeleton,
} from "@/presentation/shared/FeedbackStates";
import { FireworksEffect } from "@/presentation/shared/FireworksEffect";

describe("UX & Accessibility feedback components", () => {
  it("renders TodaySkeleton and EmptyStateCard with accessible roles and Vietnamese guidance", () => {
    render(
      <div>
        <TodaySkeleton />
        <EmptyStateCard
          title="Chưa có công việc"
          description="Thêm việc đầu tiên ở phía trên."
        />
      </div>
    );

    expect(
      screen.getByRole("status", { name: /Đang tải danh sách công việc/i })
    ).toBeInTheDocument();
    expect(screen.getByText("Chưa có công việc")).toBeInTheDocument();
  });

  it("renders ErrorStateCard with mandatory 'Thử lại' button and prevents double clicks while retrying", async () => {
    const user = userEvent.setup();
    const onRetry = vi.fn();

    const { rerender } = render(
      <ErrorStateCard
        message="Mất kết nối tới máy chủ."
        onRetry={onRetry}
        isRetrying={false}
      />
    );

    expect(screen.getByRole("alert")).toHaveTextContent(
      "Mất kết nối tới máy chủ."
    );
    const retryBtn = screen.getByRole("button", { name: /Thử lại/i });
    await user.click(retryBtn);
    expect(onRetry).toHaveBeenCalledTimes(1);

    rerender(
      <ErrorStateCard
        message="Mất kết nối tới máy chủ."
        onRetry={onRetry}
        isRetrying={true}
      />
    );
    expect(
      screen.getByRole("button", { name: /Đang thử lại/i })
    ).toBeDisabled();
  });

  it("ConfirmDialog supports Escape dismissal and guards against double-submit during async confirm", async () => {
    const user = userEvent.setup();
    const onCancel = vi.fn();
    let resolveConfirm: (() => void) | undefined;
    const onConfirm = vi.fn(
      () =>
        new Promise<void>((resolve) => {
          resolveConfirm = resolve;
        })
    );

    render(
      <ConfirmDialog
        open={true}
        title="Dừng quy tắc lặp lại?"
        description="Thao tác này không thể khôi phục."
        confirmLabel="Dừng vĩnh viễn"
        cancelLabel="Giữ lại"
        onConfirm={onConfirm}
        onCancel={onCancel}
      />
    );

    expect(screen.getByRole("alertdialog")).toBeInTheDocument();

    await user.keyboard("{Escape}");
    expect(onCancel).toHaveBeenCalledTimes(1);

    const confirmBtn = screen.getByRole("button", { name: "Dừng vĩnh viễn" });
    await user.click(confirmBtn);
    expect(onConfirm).toHaveBeenCalledTimes(1);

    // While async confirm is pending, buttons are locked against duplicate submission
    expect(
      screen.getByRole("button", { name: "Đang xử lý..." })
    ).toBeDisabled();

    resolveConfirm?.();
    await waitFor(() => {
      expect(
        screen.getByRole("button", { name: "Dừng vĩnh viễn" })
      ).not.toBeDisabled();
    });
  });

  it("FireworksEffect respects prefers-reduced-motion while still announcing 100% completion", () => {
    const matchMediaSpy = vi
      .spyOn(window, "matchMedia")
      .mockImplementation((query: string) => ({
        matches: query.includes("prefers-reduced-motion"),
        media: query,
        onchange: null,
        addListener: vi.fn(),
        removeListener: vi.fn(),
        addEventListener: vi.fn(),
        removeEventListener: vi.fn(),
        dispatchEvent: vi.fn(),
      }));

    const { rerender } = render(
      <FireworksEffect
        completionPct={50}
        totalTasks={2}
        dateKey="2026-12-27"
      />
    );

    rerender(
      <FireworksEffect
        completionPct={100}
        totalTasks={2}
        dateKey="2026-12-27"
      />
    );

    expect(screen.getByRole("status")).toHaveTextContent("100%");
    matchMediaSpy.mockRestore();
  });
});
