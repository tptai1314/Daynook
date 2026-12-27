"use client";

import React, { useState } from "react";
import {
  Check,
  KeyRound,
  LogOut,
  Moon,
  Palette,
  PenTool,
  SlidersHorizontal,
  Sparkles,
  Sun,
  Volume2,
  X,
} from "lucide-react";

import { COLOR_PALETTES } from "@/domain/theme";
import { apiClient } from "@/repository/api-client";
import { usePomodoro } from "@/service/pomodoro-context";
import { useAuth } from "@/service/providers";
import { useTheme } from "@/service/theme-provider";

export interface ThemeAndAccountDrawerProps {
  open: boolean;
  onClose: () => void;
  onLogout: () => Promise<void>;
}

export function ThemeAndAccountDrawer({
  open,
  onClose,
  onLogout,
}: ThemeAndAccountDrawerProps) {
  const { user } = useAuth();
  const {
    aestheticMode,
    colorPalette,
    themeMode,
    setAestheticMode,
    setColorPalette,
    setThemeMode,
  } = useTheme();
  const pomodoro = usePomodoro();

  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [pwError, setPwError] = useState<string | null>(null);
  const [pwSuccess, setPwSuccess] = useState<string | null>(null);
  const [isChangingPw, setIsChangingPw] = useState(false);

  if (!open) return null;

  async function handleAlarmVolumeChange(vol: number) {
    pomodoro.setAlarmVolume(vol);
    void apiClient.preferences
      .update({ pomodoro_alarm_volume: vol })
      .catch(() => {});
  }

  async function handleChangePassword(e: React.FormEvent) {
    e.preventDefault();
    setPwError(null);
    setPwSuccess(null);

    if (newPassword.length < 8) {
      setPwError("Mật khẩu mới phải có ít nhất 8 ký tự.");
      return;
    }

    setIsChangingPw(true);
    try {
      await apiClient.auth.changePassword({
        current_password: currentPassword,
        new_password: newPassword,
      });
      setCurrentPassword("");
      setNewPassword("");
      setPwSuccess("Đổi mật khẩu thành công! Các phiên cũ trên thiết bị khác đã được đăng xuất.");
    } catch (err) {
      setPwError(
        err instanceof Error ? err.message : "Không thể đổi mật khẩu lúc này."
      );
    } finally {
      setIsChangingPw(false);
    }
  }

  return (
    <div
      role="dialog"
      aria-modal="true"
      aria-label="Cài đặt giao diện và tài khoản"
      className="fixed inset-0 z-50 flex justify-end bg-black/45"
    >
      <div className="flex h-full w-full max-w-md flex-col border-l border-[var(--border-subtle)] bg-[var(--bg-surface)] shadow-2xl">
        <div className="flex items-center justify-between border-b border-[var(--border-subtle)] px-5 py-4">
          <div className="flex items-center gap-2">
            <SlidersHorizontal className="h-4 w-4 text-[var(--accent-primary)]" />
            <h2 className="text-base font-bold text-[var(--text-primary)]">
              Cài đặt giao diện & Tài khoản
            </h2>
          </div>
          <button
            type="button"
            aria-label="Đóng cài đặt"
            onClick={onClose}
            className="rounded-lg p-1.5 text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
          >
            <X className="h-4 w-4" />
          </button>
        </div>

        <div className="flex-1 space-y-6 overflow-y-auto p-5">
          {/* 1. 2 Aesthetic Modes */}
          <section className="space-y-2.5">
            <h3 className="flex items-center gap-1.5 text-xs font-bold text-[var(--text-secondary)] uppercase">
              <PenTool className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              Phong cách thẩm mỹ
            </h3>
            <div className="grid grid-cols-2 gap-2.5 text-xs">
              <button
                type="button"
                onClick={() => setAestheticMode("hand-drawn")}
                className={`rounded-xl border p-3 text-left transition ${
                  aestheticMode === "hand-drawn"
                    ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                    : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                }`}
              >
                <p className="font-bold">Vẽ tay (Sketch)</p>
                <p className="mt-0.5 text-[11px] opacity-80">
                  Sổ tay giấy chấm bi, nét mực ấm cúng
                </p>
              </button>
              <button
                type="button"
                onClick={() => setAestheticMode("basic")}
                className={`rounded-xl border p-3 text-left transition ${
                  aestheticMode === "basic"
                    ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                    : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                }`}
              >
                <p className="font-bold">Basic tối giản</p>
                <p className="mt-0.5 text-[11px] opacity-80">
                  Phẳng, sắc nét, quét dữ liệu nhanh
                </p>
              </button>
            </div>
          </section>

          {/* 2. Light / Pure Dark */}
          <section className="space-y-2.5">
            <h3 className="flex items-center gap-1.5 text-xs font-bold text-[var(--text-secondary)] uppercase">
              <Sparkles className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              Chế độ nền
            </h3>
            <div className="grid grid-cols-2 gap-2.5 text-xs">
              <button
                type="button"
                onClick={() => setThemeMode("light")}
                className={`inline-flex items-center justify-center gap-2 rounded-xl border py-2.5 font-semibold transition ${
                  themeMode === "light"
                    ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                    : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                }`}
              >
                <Sun className="h-4 w-4" />
                Nền sáng (Light)
              </button>
              <button
                type="button"
                onClick={() => setThemeMode("pure-dark")}
                className={`inline-flex items-center justify-center gap-2 rounded-xl border py-2.5 font-semibold transition ${
                  themeMode === "pure-dark"
                    ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                    : "border-[var(--border-subtle)] text-[var(--text-secondary)]"
                }`}
              >
                <Moon className="h-4 w-4" />
                Đen tuyền (Pure Dark)
              </button>
            </div>
          </section>

          {/* 3. 10 Built-in Color Palettes */}
          <section className="space-y-2.5">
            <h3 className="flex items-center gap-1.5 text-xs font-bold text-[var(--text-secondary)] uppercase">
              <Palette className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              10 Bảng màu có sẵn
            </h3>
            <div className="grid grid-cols-2 gap-2">
              {COLOR_PALETTES.map((p) => {
                const selected = colorPalette === p.id;
                return (
                  <button
                    key={p.id}
                    type="button"
                    onClick={() => setColorPalette(p.id)}
                    className={`flex items-center gap-2.5 rounded-xl border px-3 py-2 text-left text-xs transition ${
                      selected
                        ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] font-bold text-[var(--accent-primary)]"
                        : "border-[var(--border-subtle)] text-[var(--text-primary)] hover:bg-[var(--bg-muted)]/70"
                    }`}
                  >
                    <span
                      className="flex h-5 w-5 shrink-0 items-center justify-center rounded-full text-white"
                      style={{ backgroundColor: p.swatch }}
                    >
                      {selected && <Check className="h-3 w-3" />}
                    </span>
                    <span className="truncate">{p.label}</span>
                  </button>
                );
              })}
            </div>
          </section>

          {/* 4. Pomodoro Alarm Volume */}
          <section className="space-y-2 rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-muted)]/40 p-3.5">
            <div className="flex items-center justify-between text-xs">
              <span className="inline-flex items-center gap-1.5 font-semibold text-[var(--text-primary)]">
                <Volume2 className="h-4 w-4 text-[var(--accent-primary)]" />
                Âm lượng chuông Pomodoro
              </span>
              <span className="font-bold tabular-nums">
                {pomodoro.alarmVolume}%
              </span>
            </div>
            <input
              type="range"
              aria-label="Âm lượng chuông Pomodoro"
              min={0}
              max={100}
              value={pomodoro.alarmVolume}
              onChange={(e) => void handleAlarmVolumeChange(Number(e.target.value))}
              className="w-full accent-[var(--accent-primary)]"
            />
          </section>

          {/* 5. Account & Change Password */}
          <section className="space-y-3 border-t border-[var(--border-subtle)] pt-4">
            <h3 className="flex items-center gap-1.5 text-xs font-bold text-[var(--text-secondary)] uppercase">
              <KeyRound className="h-3.5 w-3.5 text-[var(--accent-primary)]" />
              Tài khoản ({user?.email})
            </h3>

            <form onSubmit={handleChangePassword} className="space-y-2.5">
              <input
                type="password"
                required
                value={currentPassword}
                onChange={(e) => setCurrentPassword(e.target.value)}
                placeholder="Mật khẩu hiện tại"
                className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs outline-none focus:border-[var(--accent-primary)]"
              />
              <input
                type="password"
                required
                minLength={8}
                value={newPassword}
                onChange={(e) => setNewPassword(e.target.value)}
                placeholder="Mật khẩu mới (tối thiểu 8 ký tự)"
                className="w-full rounded-xl border border-[var(--border-subtle)] bg-[var(--bg-surface)] px-3 py-2 text-xs outline-none focus:border-[var(--accent-primary)]"
              />
              {pwError && (
                <p className="text-xs text-[var(--danger)]">{pwError}</p>
              )}
              {pwSuccess && (
                <p className="text-xs text-[var(--accent-primary)]">{pwSuccess}</p>
              )}
              <button
                type="submit"
                disabled={isChangingPw}
                className="w-full rounded-xl border border-[var(--border-subtle)] py-2 text-xs font-semibold text-[var(--text-primary)] hover:bg-[var(--bg-muted)] disabled:opacity-50"
              >
                {isChangingPw ? "Đang cập nhật..." : "Đổi mật khẩu"}
              </button>
            </form>

            <button
              type="button"
              onClick={() => void onLogout()}
              className="flex w-full items-center justify-center gap-2 rounded-xl bg-red-50 py-2.5 text-xs font-semibold text-[var(--danger)] hover:bg-red-100"
            >
              <LogOut className="h-4 w-4" />
              Đăng xuất khỏi thiết bị này
            </button>
          </section>
        </div>
      </div>
    </div>
  );
}
