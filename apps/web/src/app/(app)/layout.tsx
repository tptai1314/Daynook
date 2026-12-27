"use client";

import React, { useEffect, useState } from "react";
import Link from "next/link";
import { usePathname, useRouter } from "next/navigation";
import {
  BarChart3,
  BookHeart,
  CalendarDays,
  CalendarRange,
  CheckCircle2,
  Flame,
  HelpCircle,
  LogOut,
  Music2,
  SlidersHorizontal,
  Target,
  Timer,
} from "lucide-react";

import {
  EmbeddedAudioPlayer,
  type AudioPlaybackSummary,
} from "@/presentation/audio/EmbeddedAudioPlayer";
import { ThemeAndAccountDrawer } from "@/presentation/settings/ThemeAndAccountDrawer";
import { AestheticToggle } from "@/presentation/shared/AestheticToggle";
import { SyncStatusBadge } from "@/presentation/shared/SyncStatusBadge";
import { PomodoroProvider } from "@/service/pomodoro-context";
import { useAuth } from "@/service/providers";
import { usePwaRegister } from "@/service/pwa-register";
import { SyncProvider } from "@/service/sync-engine";
import { useTheme } from "@/service/theme-provider";

const NAV_ITEMS = [
  { href: "/today", label: "Hôm nay", icon: CheckCircle2 },
  { href: "/goals", label: "Mục tiêu", icon: Target },
  { href: "/habits", label: "Thói quen", icon: Flame },
  { href: "/weekly", label: "Kế hoạch tuần", icon: CalendarDays },
  { href: "/yearly", label: "Kế hoạch năm", icon: CalendarRange },
  { href: "/focus", label: "Tập trung sâu", icon: Timer },
  { href: "/analytics", label: "Thống kê", icon: BarChart3 },
  { href: "/support", label: "Hỗ trợ", icon: HelpCircle },
] as const;

export default function AuthenticatedAppLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  const router = useRouter();
  const pathname = usePathname();
  const { user, isLoading, logout } = useAuth();
  const { syncFromServer } = useTheme();
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [musicOpen, setMusicOpen] = useState(false);
  const [audioSummary, setAudioSummary] = useState<AudioPlaybackSummary>({
    isPlaying: false,
    title: null,
  });

  usePwaRegister();

  useEffect(() => {
    if (!isLoading && !user) {
      router.replace("/login");
    } else if (!isLoading && user) {
      void syncFromServer();
    }
  }, [isLoading, user, router, syncFromServer]);

  async function handleLogout() {
    await logout();
    router.replace("/login");
  }

  if (isLoading || !user) {
    return (
      <div className="flex min-h-screen items-center justify-center text-sm text-[var(--text-secondary)]">
        Đang mở sổ tay Daynook...
      </div>
    );
  }

  return (
    <SyncProvider>
      <PomodoroProvider>
        <div className="flex min-h-screen flex-col md:flex-row">
          {/* Desktop / Tablet Sticky Full-Viewport Sidebar */}
          <aside className="hidden w-64 shrink-0 border-r border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-4 md:sticky md:top-0 md:flex md:h-screen md:flex-col">
            <div className="mb-4 flex shrink-0 items-center gap-2.5 px-2">
              <div className="flex h-9 w-9 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent-primary)]">
                <BookHeart className="h-5 w-5" />
              </div>
              <div>
                <p className="text-base font-bold leading-tight">Daynook</p>
                <p className="text-xs text-[var(--text-secondary)]">
                  Sổ tay năng suất
                </p>
              </div>
            </div>

            {/* Scrollable Nav List (keeps footer always pinned inside viewport) */}
            <nav
              aria-label="Điều hướng chính"
              className="min-h-0 flex-1 space-y-1 overflow-y-auto pr-1"
            >
              {NAV_ITEMS.map((item) => {
                const Icon = item.icon;
                const active = pathname === item.href;
                return (
                  <Link
                    key={item.href}
                    href={item.href}
                    className={`flex items-center gap-2.5 rounded-xl px-3 py-2 text-sm font-medium transition ${
                      active
                        ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                        : "text-[var(--text-secondary)] hover:bg-[var(--bg-muted)] hover:text-[var(--text-primary)]"
                    }`}
                  >
                    <Icon className="h-4 w-4 shrink-0" />
                    <span>{item.label}</span>
                  </Link>
                );
              })}
            </nav>

            {/* Pinned Compact Footer (always visible without scrolling!) */}
            <div className="mt-3 shrink-0 space-y-2.5 border-t border-[var(--border-subtle)] pt-3">
              {/* Sync + Non-intrusive Music Drawer Trigger */}
              <div className="flex items-center gap-1.5">
                <div className="min-w-0 flex-1">
                  <SyncStatusBadge />
                </div>
                <button
                  type="button"
                  onClick={() => setMusicOpen(true)}
                  title={
                    audioSummary.isPlaying && audioSummary.title
                      ? `Đang phát: ${audioSummary.title}`
                      : "Mở trình phát nhạc nền"
                  }
                  className={`inline-flex shrink-0 items-center gap-1.5 rounded-xl border px-2.5 py-1.5 text-xs font-medium transition ${
                    audioSummary.isPlaying
                      ? "border-[var(--accent-primary)] bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                      : "border-[var(--border-subtle)] bg-[var(--bg-muted)]/70 text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
                  }`}
                >
                  <Music2 className="h-3.5 w-3.5" />
                  <span>{audioSummary.isPlaying ? "Đang phát" : "Nhạc"}</span>
                </button>
              </div>

              <div>
                <AestheticToggle />
              </div>

              {/* Compact Account Row: Name/Email + Settings + Logout */}
              <div className="flex items-center justify-between gap-2 rounded-xl bg-[var(--bg-muted)]/55 px-2.5 py-2">
                <div className="min-w-0 flex-1">
                  <p className="truncate text-xs font-bold text-[var(--text-primary)]">
                    {user.display_name || "Người dùng Daynook"}
                  </p>
                  <p className="truncate text-[11px] text-[var(--text-secondary)]">
                    {user.email}
                  </p>
                </div>
                <div className="flex shrink-0 items-center gap-0.5">
                  <button
                    type="button"
                    aria-label="Cài đặt & Giao diện"
                    title="Cài đặt & Giao diện"
                    onClick={() => setSettingsOpen(true)}
                    className="rounded-lg p-1.5 text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--text-primary)]"
                  >
                    <SlidersHorizontal className="h-4 w-4" />
                  </button>
                  <button
                    type="button"
                    aria-label="Đăng xuất"
                    title="Đăng xuất"
                    onClick={handleLogout}
                    className="rounded-lg p-1.5 text-[var(--text-secondary)] transition hover:bg-[var(--bg-surface)] hover:text-[var(--danger)]"
                  >
                    <LogOut className="h-4 w-4" />
                  </button>
                </div>
              </div>
            </div>
          </aside>

          {/* Main Content */}
          <div className="flex min-w-0 flex-1 flex-col">
            {/* Sticky Mobile Top Header */}
            <header className="sticky top-0 z-20 flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3 md:hidden">
              <div className="flex items-center gap-2">
                <BookHeart className="h-5 w-5 text-[var(--accent-primary)]" />
                <span className="font-bold">Daynook</span>
              </div>
              <div className="flex items-center gap-1.5">
                <SyncStatusBadge compact />
                <button
                  type="button"
                  aria-label="Mở trình phát nhạc nền"
                  onClick={() => setMusicOpen(true)}
                  className={`inline-flex items-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium ${
                    audioSummary.isPlaying
                      ? "bg-[var(--accent-soft)] text-[var(--accent-primary)]"
                      : "text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                  }`}
                >
                  <Music2 className="h-3.5 w-3.5" />
                </button>
                <AestheticToggle compact />
                <button
                  type="button"
                  aria-label="Mở cài đặt giao diện"
                  onClick={() => setSettingsOpen(true)}
                  className="inline-flex items-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                >
                  <SlidersHorizontal className="h-3.5 w-3.5" />
                </button>
                <button
                  type="button"
                  aria-label="Đăng xuất"
                  onClick={handleLogout}
                  className="inline-flex items-center gap-1 rounded-lg px-2 py-1.5 text-xs font-medium text-[var(--text-secondary)] hover:bg-[var(--bg-muted)]"
                >
                  <LogOut className="h-3.5 w-3.5" />
                </button>
              </div>
            </header>

            <main className="mx-auto w-full max-w-6xl flex-1 px-4 py-6 pb-24 md:px-8 md:pb-8">
              {children}
            </main>

            {/* Mobile Bottom Navigation */}
            <nav
              aria-label="Điều hướng di động"
              className="fixed right-0 bottom-0 left-0 z-20 flex overflow-x-auto border-t border-[var(--border-subtle)] bg-[var(--bg-surface)] px-2 py-2 md:hidden"
            >
              {NAV_ITEMS.slice(0, 6).map((item) => {
                const Icon = item.icon;
                const active = pathname === item.href;
                return (
                  <Link
                    key={item.href}
                    href={item.href}
                    className={`flex min-w-[64px] flex-1 flex-col items-center gap-1 rounded-lg py-1 text-[11px] font-medium ${
                      active
                        ? "text-[var(--accent-primary)]"
                        : "text-[var(--text-secondary)]"
                    }`}
                  >
                    <Icon className="h-4 w-4" />
                    <span className="truncate">{item.label}</span>
                  </Link>
                );
              })}
            </nav>
          </div>
        </div>

        <EmbeddedAudioPlayer
          open={musicOpen}
          onClose={() => setMusicOpen(false)}
          onSummaryChange={setAudioSummary}
        />
        <ThemeAndAccountDrawer
          open={settingsOpen}
          onClose={() => setSettingsOpen(false)}
          onLogout={handleLogout}
        />
      </PomodoroProvider>
    </SyncProvider>
  );
}
