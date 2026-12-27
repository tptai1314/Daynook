"use client";

import React, { useEffect } from "react";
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
  Target,
  Timer,
} from "lucide-react";

import { AestheticToggle } from "@/presentation/shared/AestheticToggle";
import { SyncStatusBadge } from "@/presentation/shared/SyncStatusBadge";
import { PomodoroProvider } from "@/service/pomodoro-context";
import { useAuth } from "@/service/providers";
import { SyncProvider } from "@/service/sync-engine";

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

  useEffect(() => {
    if (!isLoading && !user) {
      router.replace("/login");
    }
  }, [isLoading, user, router]);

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
      {/* Desktop / Tablet Sidebar */}
      <aside className="hidden w-64 shrink-0 border-r border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-6 md:flex md:flex-col">
        <div className="mb-6 flex items-center gap-2.5 px-2">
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

        <nav aria-label="Điều hướng chính" className="flex-1 space-y-1">
          {NAV_ITEMS.map((item) => {
            const Icon = item.icon;
            const active = pathname === item.href;
            return (
              <Link
                key={item.href}
                href={item.href}
                className={`flex items-center gap-2.5 rounded-xl px-3 py-2.5 text-sm font-medium transition ${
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

        <div className="mt-4 space-y-3 border-t border-[var(--border-subtle)] pt-4">
          <div className="px-1">
            <SyncStatusBadge />
          </div>
          <div className="px-1">
            <AestheticToggle />
          </div>
          <div className="px-2">
            <p className="truncate text-sm font-medium">
              {user.display_name || "Người dùng Daynook"}
            </p>
            <p className="truncate text-xs text-[var(--text-secondary)]">
              {user.email}
            </p>
          </div>
          <button
            type="button"
            onClick={handleLogout}
            className="flex w-full items-center gap-2 rounded-xl px-3 py-2 text-sm font-medium text-[var(--text-secondary)] transition hover:bg-[var(--bg-muted)] hover:text-[var(--danger)]"
          >
            <LogOut className="h-4 w-4" />
            Đăng xuất
          </button>
        </div>
      </aside>

      {/* Main Content */}
      <div className="flex flex-1 flex-col">
        <header className="flex items-center justify-between border-b border-[var(--border-subtle)] bg-[var(--bg-surface)] px-4 py-3 md:hidden">
          <div className="flex items-center gap-2">
            <BookHeart className="h-5 w-5 text-[var(--accent-primary)]" />
            <span className="font-bold">Daynook</span>
          </div>
          <div className="flex items-center gap-2">
            <SyncStatusBadge compact />
            <AestheticToggle compact />
            <button
              type="button"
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
    </PomodoroProvider>
    </SyncProvider>
  );
}
