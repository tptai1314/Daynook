"use client";

import React, { useEffect, useState } from "react";
import { useRouter } from "next/navigation";
import { BookHeart, KeyRound, LogIn, UserPlus } from "lucide-react";

import {
  DEFAULT_TIMEZONE,
  forgotPasswordSchema,
  loginSchema,
  registerSchema,
} from "@/domain/auth";
import { AestheticToggle } from "@/presentation/shared/AestheticToggle";
import { apiClient, ApiClientError } from "@/repository/api-client";
import { useAuth } from "@/service/providers";

type AuthMode = "login" | "register" | "forgot";

export default function LoginPage() {
  const router = useRouter();
  const { user, isLoading, login, register } = useAuth();

  const [mode, setMode] = useState<AuthMode>("login");
  const [email, setEmail] = useState("");
  const [password, setPassword] = useState("");
  const [displayName, setDisplayName] = useState("");
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [formError, setFormError] = useState<string | null>(null);
  const [infoMessage, setInfoMessage] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  useEffect(() => {
    if (!isLoading && user) {
      router.replace("/today");
    }
  }, [isLoading, user, router]);

  function switchMode(nextMode: AuthMode) {
    setMode(nextMode);
    setFieldErrors({});
    setFormError(null);
    setInfoMessage(null);
  }

  async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFieldErrors({});
    setFormError(null);
    setInfoMessage(null);

    if (mode === "login") {
      const parsed = loginSchema.safeParse({ email, password });
      if (!parsed.success) {
        setFieldErrors(extractFirstErrors(parsed.error.flatten().fieldErrors));
        return;
      }

      setIsSubmitting(true);
      try {
        await login(parsed.data);
        router.replace("/today");
      } catch (err) {
        applyApiError(err, setFormError, setFieldErrors);
      } finally {
        setIsSubmitting(false);
      }
      return;
    }

    if (mode === "register") {
      const detectedTz =
        typeof Intl !== "undefined"
          ? Intl.DateTimeFormat().resolvedOptions().timeZone || DEFAULT_TIMEZONE
          : DEFAULT_TIMEZONE;

      const parsed = registerSchema.safeParse({
        email,
        password,
        display_name: displayName,
        timezone: detectedTz,
      });
      if (!parsed.success) {
        setFieldErrors(extractFirstErrors(parsed.error.flatten().fieldErrors));
        return;
      }

      setIsSubmitting(true);
      try {
        await register(parsed.data);
        router.replace("/today");
      } catch (err) {
        applyApiError(err, setFormError, setFieldErrors);
      } finally {
        setIsSubmitting(false);
      }
      return;
    }

    // Forgot password mode
    const parsed = forgotPasswordSchema.safeParse({ email });
    if (!parsed.success) {
      setFieldErrors(extractFirstErrors(parsed.error.flatten().fieldErrors));
      return;
    }

    setIsSubmitting(true);
    try {
      await apiClient.auth.forgotPassword(parsed.data.email);
      setInfoMessage(
        "Nếu email tồn tại trong hệ thống, Daynook đã gửi liên kết đặt lại mật khẩu có hiệu lực trong 30 phút."
      );
    } catch (err) {
      applyApiError(err, setFormError, setFieldErrors);
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <main className="flex min-h-screen flex-col items-center justify-center px-4 py-10">
      <div className="mb-4 flex w-full max-w-md justify-end">
        <AestheticToggle />
      </div>
      <section className="dn-card w-full max-w-md p-7">
        <div className="mb-6 flex items-center gap-3">
          <div className="flex h-11 w-11 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent-primary)]">
            <BookHeart className="h-6 w-6" />
          </div>
          <div>
            <h1 className="text-xl font-bold tracking-tight">Daynook</h1>
            <p className="text-sm text-[var(--text-secondary)]">
              Sổ tay năng suất cá nhân — mở lên là dùng ngay
            </p>
          </div>
        </div>

        <div
          role="tablist"
          aria-label="Chế độ xác thực"
          className="mb-6 grid grid-cols-3 gap-1 rounded-xl bg-[var(--bg-muted)] p-1 text-sm"
        >
          <button
            type="button"
            role="tab"
            aria-selected={mode === "login"}
            onClick={() => switchMode("login")}
            className={`flex items-center justify-center gap-1.5 rounded-lg py-2 font-medium transition ${
              mode === "login"
                ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <LogIn className="h-4 w-4" />
            Đăng nhập
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === "register"}
            onClick={() => switchMode("register")}
            className={`flex items-center justify-center gap-1.5 rounded-lg py-2 font-medium transition ${
              mode === "register"
                ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <UserPlus className="h-4 w-4" />
            Đăng ký
          </button>
          <button
            type="button"
            role="tab"
            aria-selected={mode === "forgot"}
            onClick={() => switchMode("forgot")}
            className={`flex items-center justify-center gap-1.5 rounded-lg py-2 font-medium transition ${
              mode === "forgot"
                ? "bg-[var(--bg-surface)] text-[var(--text-primary)] shadow-xs"
                : "text-[var(--text-secondary)] hover:text-[var(--text-primary)]"
            }`}
          >
            <KeyRound className="h-4 w-4" />
            Quên MK
          </button>
        </div>

        {formError && (
          <div
            role="alert"
            className="mb-4 rounded-xl border border-red-200 bg-red-50 px-3.5 py-2.5 text-sm text-[var(--danger)]"
          >
            {formError}
          </div>
        )}

        {infoMessage && (
          <div
            role="status"
            className="mb-4 rounded-xl border border-emerald-200 bg-emerald-50 px-3.5 py-2.5 text-sm text-[var(--accent-primary)]"
          >
            {infoMessage}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4" noValidate>
          {mode === "register" && (
            <div>
              <label
                htmlFor="display_name"
                className="mb-1 block text-sm font-medium"
              >
                Tên hiển thị (không bắt buộc)
              </label>
              <input
                id="display_name"
                name="display_name"
                type="text"
                autoComplete="name"
                maxLength={100}
                value={displayName}
                onChange={(e) => setDisplayName(e.target.value)}
                placeholder="Ví dụ: Minh Nguyễn"
                className="dn-input w-full px-3.5 py-2.5 text-sm"
              />
              {fieldErrors.display_name && (
                <p className="mt-1 text-xs text-[var(--danger)]">
                  {fieldErrors.display_name}
                </p>
              )}
            </div>
          )}

          <div>
            <label htmlFor="email" className="mb-1 block text-sm font-medium">
              Email
            </label>
            <input
              id="email"
              name="email"
              type="email"
              autoComplete="email"
              required
              value={email}
              onChange={(e) => setEmail(e.target.value)}
              placeholder="ban@example.com"
              className="dn-input w-full px-3.5 py-2.5 text-sm"
            />
            {fieldErrors.email && (
              <p className="mt-1 text-xs text-[var(--danger)]">
                {fieldErrors.email}
              </p>
            )}
          </div>

          {mode !== "forgot" && (
            <div>
              <label
                htmlFor="password"
                className="mb-1 block text-sm font-medium"
              >
                Mật khẩu
              </label>
              <input
                id="password"
                name="password"
                type="password"
                autoComplete={
                  mode === "register" ? "new-password" : "current-password"
                }
                required
                value={password}
                onChange={(e) => setPassword(e.target.value)}
                placeholder={
                  mode === "register" ? "Tối thiểu 8 ký tự" : "Nhập mật khẩu"
                }
                className="dn-input w-full px-3.5 py-2.5 text-sm"
              />
              {fieldErrors.password && (
                <p className="mt-1 text-xs text-[var(--danger)]">
                  {fieldErrors.password}
                </p>
              )}
            </div>
          )}

          <button
            type="submit"
            disabled={isSubmitting}
            className="dn-btn-primary w-full px-4 py-2.5 text-sm font-semibold disabled:cursor-not-allowed disabled:opacity-60"
          >
            {isSubmitting
              ? "Đang xử lý..."
              : mode === "login"
                ? "Đăng nhập vào sổ tay"
                : mode === "register"
                  ? "Tạo tài khoản & Bắt đầu ngay"
                  : "Gửi liên kết đặt lại mật khẩu"}
          </button>
        </form>
      </section>
    </main>
  );
}

function extractFirstErrors(
  errors: Record<string, string[] | undefined>
): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [key, list] of Object.entries(errors)) {
    if (list && list[0]) {
      out[key] = list[0];
    }
  }
  return out;
}

function applyApiError(
  err: unknown,
  setFormError: (msg: string | null) => void,
  setFieldErrors: (errs: Record<string, string>) => void
) {
  if (err instanceof ApiClientError) {
    setFormError(err.message);
    if (err.fieldErrors) {
      setFieldErrors(err.fieldErrors);
    }
    return;
  }
  setFormError("Đã có lỗi kết nối. Vui lòng thử lại sau.");
}
