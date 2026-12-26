import { describe, expect, it, vi } from "vitest";

import {
  changePasswordSchema,
  DEFAULT_TIMEZONE,
  forgotPasswordSchema,
  loginSchema,
  registerSchema,
  resetPasswordSchema,
} from "@/domain/auth";
import {
  ApiClientError,
  createApiClient,
  CSRF_HEADER_NAME,
  CSRF_HEADER_VALUE,
} from "@/repository/api-client";

describe("Auth Zod validation schemas", () => {
  it("normalizes email and accepts valid registration input", () => {
    const parsed = registerSchema.safeParse({
      email: "  Lan.Tran@Example.COM ",
      password: "MatKhauAnToan123",
      display_name: "  Lan Trần ",
    });

    expect(parsed.success).toBe(true);
    if (parsed.success) {
      expect(parsed.data.email).toBe("lan.tran@example.com");
      expect(parsed.data.display_name).toBe("Lan Trần");
      expect(parsed.data.timezone).toBe(DEFAULT_TIMEZONE);
    }
  });

  it("rejects invalid registration email, short password, and overly long display name", () => {
    const parsed = registerSchema.safeParse({
      email: "khong-phai-email",
      password: "123",
      display_name: "a".repeat(101),
    });

    expect(parsed.success).toBe(false);
    if (!parsed.success) {
      const flattened = parsed.error.flatten().fieldErrors;
      expect(flattened.email).toBeDefined();
      expect(flattened.password).toBeDefined();
      expect(flattened.display_name).toBeDefined();
    }
  });

  it("rejects email exceeding 255 characters and password exceeding 128 characters", () => {
    const longEmail = `${"a".repeat(250)}@b.com`;
    const parsed = registerSchema.safeParse({
      email: longEmail,
      password: "p".repeat(129),
    });

    expect(parsed.success).toBe(false);
    if (!parsed.success) {
      const flattened = parsed.error.flatten().fieldErrors;
      expect(flattened.email).toBeDefined();
      expect(flattened.password).toBeDefined();
    }
  });

  it("validates login and forgot-password schemas", () => {
    expect(
      loginSchema.safeParse({ email: "user@daynook.app", password: "" }).success
    ).toBe(false);
    expect(
      loginSchema.safeParse({ email: "user@daynook.app", password: "secret" })
        .success
    ).toBe(true);
    expect(
      forgotPasswordSchema.safeParse({ email: "invalid" }).success
    ).toBe(false);
  });

  it("validates reset-password token length and password confirmation match", () => {
    const mismatch = resetPasswordSchema.safeParse({
      token: "1234567890abcdef",
      new_password: "NewPassword123",
      confirm_password: "DifferentPassword",
    });
    expect(mismatch.success).toBe(false);

    const shortToken = resetPasswordSchema.safeParse({
      token: "short",
      new_password: "NewPassword123",
      confirm_password: "NewPassword123",
    });
    expect(shortToken.success).toBe(false);

    const ok = resetPasswordSchema.safeParse({
      token: "abcdef1234567890abcdef",
      new_password: "NewPassword123",
      confirm_password: "NewPassword123",
    });
    expect(ok.success).toBe(true);
  });

  it("validates change-password schema", () => {
    const ok = changePasswordSchema.safeParse({
      current_password: "OldPassword123",
      new_password: "NewPassword123",
      confirm_password: "NewPassword123",
    });
    expect(ok.success).toBe(true);
  });
});

describe("Credentialed API client", () => {
  it("sends credentials: include and X-Requested-With header, and transparently retries on 401 after refresh", async () => {
    const fetchMock = vi
      .fn<typeof fetch>()
      // 1st call: /auth/me -> 401
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({ code: "UNAUTHORIZED", message: "Hết hạn" }),
          { status: 401 }
        )
      )
      // 2nd call: /auth/refresh -> 204
      .mockResolvedValueOnce(new Response(null, { status: 204 }))
      // 3rd call: retried /auth/me -> 200
      .mockResolvedValueOnce(
        new Response(
          JSON.stringify({
            id: "11111111-1111-4111-8111-111111111111",
            email: "minh@daynook.app",
            display_name: "Minh",
            timezone: "Asia/Ho_Chi_Minh",
          }),
          { status: 200 }
        )
      );

    const client = createApiClient({
      baseUrl: "http://api.test/api/v1",
      fetchImpl: fetchMock,
    });

    const profile = await client.auth.me();
    expect(profile.email).toBe("minh@daynook.app");
    expect(fetchMock).toHaveBeenCalledTimes(3);

    const firstCallInit = fetchMock.mock.calls[0]?.[1];
    expect(firstCallInit?.credentials).toBe("include");
    const firstHeaders = new Headers(firstCallInit?.headers);
    expect(firstHeaders.get(CSRF_HEADER_NAME)).toBe(CSRF_HEADER_VALUE);
  });

  it("surfaces structured ApiClientError without retrying /auth/login", async () => {
    const fetchMock = vi.fn<typeof fetch>().mockResolvedValueOnce(
      new Response(
        JSON.stringify({
          code: "UNAUTHORIZED",
          message: "Email hoặc mật khẩu không chính xác",
        }),
        { status: 401 }
      )
    );

    const client = createApiClient({
      baseUrl: "http://api.test/api/v1",
      fetchImpl: fetchMock,
    });

    await expect(
      client.auth.login({ email: "a@b.com", password: "wrong" })
    ).rejects.toThrow(ApiClientError);
    expect(fetchMock).toHaveBeenCalledTimes(1);
  });
});
