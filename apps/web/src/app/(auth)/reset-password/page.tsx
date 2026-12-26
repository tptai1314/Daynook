"use client";

import React, { Suspense, useState } from "react";
import Link from "next/link";
import { useRouter, useSearchParams } from "next/navigation";
import { KeyRound } from "lucide-react";

import { resetPasswordSchema } from "@/domain/auth";
import { apiClient, ApiClientError } from "@/repository/api-client";

function ResetPasswordForm() {
  const router = useRouter();
  const searchParams = useSearchParams();
  const tokenFromQuery = searchParams.get("token") ?? "";

  const [token, setToken] = useState(tokenFromQuery);
  const [newPassword, setNewPassword] = useState("");
  const [confirmPassword, setConfirmPassword] = useState("");
  const [fieldErrors, setFieldErrors] = useState<Record<string, string>>({});
  const [formError, setFormError] = useState<string | null>(null);
  const [successMessage, setSuccessMessage] = useState<string | null>(null);
  const [isSubmitting, setIsSubmitting] = useState(false);

  async function handleSubmit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    setFieldErrors({});
    setFormError(null);

    const parsed = resetPasswordSchema.safeParse({
      token,
      new_password: newPassword,
      confirm_password: confirmPassword,
    });

    if (!parsed.success) {
      const flattened = parsed.error.flatten().fieldErrors;
      const out: Record<string, string> = {};
      for (const [key, list] of Object.entries(flattened)) {
        if (list && list[0]) {
          out[key] = list[0];
        }
      }
      setFieldErrors(out);
      return;
    }

    setIsSubmitting(true);
    try {
      await apiClient.auth.resetPassword(
        parsed.data.token,
        parsed.data.new_password
      );
      setSuccessMessage(
        "Đặt lại mật khẩu thành công! Đang chuyển về trang đăng nhập..."
      );
      setTimeout(() => {
        router.replace("/login");
      }, 1500);
    } catch (err) {
      if (err instanceof ApiClientError) {
        setFormError(err.message);
        if (err.fieldErrors) {
          setFieldErrors(err.fieldErrors);
        }
      } else {
        setFormError("Không thể đặt lại mật khẩu. Vui lòng thử lại.");
      }
    } finally {
      setIsSubmitting(false);
    }
  }

  return (
    <main className="flex min-h-screen items-center justify-center px-4 py-10">
      <section className="dn-card w-full max-w-md p-7">
        <div className="mb-6 flex items-center gap-3">
          <div className="flex h-11 w-11 items-center justify-center rounded-xl bg-[var(--accent-soft)] text-[var(--accent-primary)]">
            <KeyRound className="h-5 w-5" />
          </div>
          <div>
            <h1 className="text-xl font-bold">Đặt lại mật khẩu</h1>
            <p className="text-sm text-[var(--text-secondary)]">
              Tạo mật khẩu mới an toàn cho tài khoản Daynook
            </p>
          </div>
        </div>

        {formError && (
          <div
            role="alert"
            className="mb-4 rounded-xl border border-red-200 bg-red-50 px-3.5 py-2.5 text-sm text-[var(--danger)]"
          >
            {formError}
          </div>
        )}

        {successMessage && (
          <div
            role="status"
            className="mb-4 rounded-xl border border-emerald-200 bg-emerald-50 px-3.5 py-2.5 text-sm text-[var(--accent-primary)]"
          >
            {successMessage}
          </div>
        )}

        <form onSubmit={handleSubmit} className="space-y-4" noValidate>
          {!tokenFromQuery && (
            <div>
              <label htmlFor="token" className="mb-1 block text-sm font-medium">
                Mã đặt lại mật khẩu
              </label>
              <input
                id="token"
                type="text"
                value={token}
                onChange={(e) => setToken(e.target.value)}
                placeholder="Dán mã từ email của bạn"
                className="w-full rounded-xl border border-[var(--border-subtle)] px-3.5 py-2.5 text-sm outline-none focus:border-[var(--accent-primary)]"
              />
              {fieldErrors.token && (
                <p className="mt-1 text-xs text-[var(--danger)]">
                  {fieldErrors.token}
                </p>
              )}
            </div>
          )}

          <div>
            <label
              htmlFor="new_password"
              className="mb-1 block text-sm font-medium"
            >
              Mật khẩu mới
            </label>
            <input
              id="new_password"
              type="password"
              autoComplete="new-password"
              value={newPassword}
              onChange={(e) => setNewPassword(e.target.value)}
              placeholder="Tối thiểu 8 ký tự"
              className="w-full rounded-xl border border-[var(--border-subtle)] px-3.5 py-2.5 text-sm outline-none focus:border-[var(--accent-primary)]"
            />
            {fieldErrors.new_password && (
              <p className="mt-1 text-xs text-[var(--danger)]">
                {fieldErrors.new_password}
              </p>
            )}
          </div>

          <div>
            <label
              htmlFor="confirm_password"
              className="mb-1 block text-sm font-medium"
            >
              Xác nhận mật khẩu mới
            </label>
            <input
              id="confirm_password"
              type="password"
              autoComplete="new-password"
              value={confirmPassword}
              onChange={(e) => setConfirmPassword(e.target.value)}
              placeholder="Nhập lại mật khẩu mới"
              className="w-full rounded-xl border border-[var(--border-subtle)] px-3.5 py-2.5 text-sm outline-none focus:border-[var(--accent-primary)]"
            />
            {fieldErrors.confirm_password && (
              <p className="mt-1 text-xs text-[var(--danger)]">
                {fieldErrors.confirm_password}
              </p>
            )}
          </div>

          <button
            type="submit"
            disabled={isSubmitting}
            className="w-full rounded-xl bg-[var(--accent-primary)] px-4 py-2.5 text-sm font-semibold text-white transition hover:bg-[var(--accent-primary-hover)] disabled:opacity-60"
          >
            {isSubmitting ? "Đang cập nhật..." : "Cập nhật mật khẩu"}
          </button>
        </form>

        <div className="mt-5 text-center text-sm">
          <Link
            href="/login"
            className="font-medium text-[var(--accent-primary)] hover:underline"
          >
            Quay lại trang đăng nhập
          </Link>
        </div>
      </section>
    </main>
  );
}

export default function ResetPasswordPage() {
  return (
    <Suspense
      fallback={
        <div className="flex min-h-screen items-center justify-center text-sm text-[var(--text-secondary)]">
          Đang tải...
        </div>
      }
    >
      <ResetPasswordForm />
    </Suspense>
  );
}
