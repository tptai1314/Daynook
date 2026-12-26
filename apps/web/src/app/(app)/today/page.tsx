"use client";

import React, { useState } from "react";
import { CheckCircle2 } from "lucide-react";

import { AestheticToggle } from "@/presentation/shared/AestheticToggle";
import { TaskCheckbox } from "@/presentation/shared/TaskCheckbox";
import { useAuth } from "@/service/providers";
import { useTheme } from "@/service/theme-provider";

export default function TodayPlaceholderPage() {
  const { user } = useAuth();
  const { aestheticMode } = useTheme();
  const [sampleDone, setSampleDone] = useState(true);
  const [sampleOpen, setSampleOpen] = useState(false);

  return (
    <section className="space-y-5">
      <div className="dn-card p-6">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex items-center gap-2.5 text-[var(--accent-primary)]">
            <CheckCircle2 className="h-5 w-5" />
            <h1 className="text-xl font-bold text-[var(--text-primary)]">
              Hôm nay
            </h1>
          </div>
          <AestheticToggle />
        </div>

        <p className="mt-2 text-sm text-[var(--text-secondary)]">
          Chào mừng {user?.display_name || user?.email}! Hiện bạn đang xem ở{" "}
          <strong className="text-[var(--text-primary)]">
            {aestheticMode === "hand-drawn"
              ? "Chế độ Vẽ tay (Bullet Journal — Playpen Sans)"
              : "Chế độ Basic (Minimalist Flat — Be Vietnam Pro)"}
          </strong>
          . Không gian sổ tay Daynook với 6 lĩnh vực mặc định đã sẵn sàng.
        </p>

        <div className="mt-5 space-y-3 border-t border-[var(--border-subtle)] pt-4">
          <p className="text-xs font-semibold tracking-wide text-[var(--text-secondary)] uppercase">
            Thử tương tác Checkbox theo chế độ thẩm mỹ
          </p>
          <div className="flex flex-col gap-2.5">
            <TaskCheckbox
              id="preview-task-1"
              checked={sampleDone}
              onChange={setSampleDone}
              label="Hoàn thành thiết lập không gian sổ tay Daynook"
            />
            <TaskCheckbox
              id="preview-task-2"
              checked={sampleOpen}
              onChange={setSampleOpen}
              label="Thử chuyển nút Vẽ tay ↔ Basic ở góc trên để cảm nhận font, viền và nét gạch"
            />
          </div>
        </div>
      </div>
    </section>
  );
}
