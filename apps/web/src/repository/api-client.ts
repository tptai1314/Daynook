import type { components } from "./generated-api";

export type ErrorResponse = components["schemas"]["ErrorResponse"];
export type UserProfile = components["schemas"]["UserProfile"];
export type RegisterRequest = components["schemas"]["RegisterRequest"];
export type LoginRequest = components["schemas"]["LoginRequest"];
export type ChangePasswordRequest = components["schemas"]["ChangePasswordRequest"];

export const CSRF_HEADER_NAME = "X-Requested-With";
export const CSRF_HEADER_VALUE = "Daynook";

const DEFAULT_API_BASE_URL = "http://localhost:8080/api/v1";

export class ApiClientError extends Error {
  public readonly status: number;
  public readonly code: string;
  public readonly fieldErrors?: Record<string, string>;

  constructor(
    status: number,
    code: string,
    message: string,
    fieldErrors?: Record<string, string>
  ) {
    super(message);
    this.name = "ApiClientError";
    this.status = status;
    this.code = code;
    this.fieldErrors = fieldErrors;
  }
}

export interface ApiClientOptions {
  baseUrl?: string;
  fetchImpl?: typeof fetch;
}

const SKIP_REFRESH_PATHS = new Set([
  "/auth/login",
  "/auth/register",
  "/auth/refresh",
  "/auth/forgot-password",
  "/auth/reset-password",
]);

export function createApiClient(options: ApiClientOptions = {}) {
  const baseUrl = (
    options.baseUrl ??
    process.env.NEXT_PUBLIC_API_BASE_URL ??
    DEFAULT_API_BASE_URL
  ).replace(/\/+$/, "");

  const fetchFn: typeof fetch =
    options.fetchImpl ?? ((input, init) => globalThis.fetch(input, init));

  let activeRefreshPromise: Promise<boolean> | null = null;

  async function tryRefreshSession(): Promise<boolean> {
    if (activeRefreshPromise) {
      return activeRefreshPromise;
    }

    activeRefreshPromise = (async () => {
      try {
        const res = await fetchFn(`${baseUrl}/auth/refresh`, {
          method: "POST",
          credentials: "include",
          headers: {
            Accept: "application/json",
            [CSRF_HEADER_NAME]: CSRF_HEADER_VALUE,
          },
        });
        return res.ok;
      } catch {
        return false;
      } finally {
        activeRefreshPromise = null;
      }
    })();

    return activeRefreshPromise;
  }

  async function request<T>(
    path: string,
    init: RequestInit = {},
    allowRefreshRetry = true
  ): Promise<T> {
    const normalizedPath = path.startsWith("/") ? path : `/${path}`;
    const headers = new Headers(init.headers);
    headers.set("Accept", "application/json");
    headers.set(CSRF_HEADER_NAME, CSRF_HEADER_VALUE);

    if (init.body !== undefined && !headers.has("Content-Type")) {
      headers.set("Content-Type", "application/json");
    }

    const response = await fetchFn(`${baseUrl}${normalizedPath}`, {
      ...init,
      credentials: "include",
      headers,
    });

    if (
      response.status === 401 &&
      allowRefreshRetry &&
      !SKIP_REFRESH_PATHS.has(normalizedPath)
    ) {
      const refreshed = await tryRefreshSession();
      if (refreshed) {
        return request<T>(normalizedPath, init, false);
      }
    }

    if (!response.ok) {
      const errorPayload = await safeParseJson<ErrorResponse>(response);
      throw new ApiClientError(
        response.status,
        errorPayload?.code ?? "HTTP_ERROR",
        errorPayload?.message ?? "Không thể kết nối tới máy chủ Daynook.",
        errorPayload?.field_errors
      );
    }

    if (response.status === 204 || response.status === 202) {
      return undefined as T;
    }

    const data = await safeParseJson<T>(response);
    return data as T;
  }

  return {
    request,
    auth: {
      register: (body: RegisterRequest) =>
        request<UserProfile>("/auth/register", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      login: (body: LoginRequest) =>
        request<UserProfile>("/auth/login", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      logout: () =>
        request<void>("/auth/logout", {
          method: "POST",
        }),
      me: () =>
        request<UserProfile>("/auth/me", {
          method: "GET",
        }),
      changePassword: (body: ChangePasswordRequest) =>
        request<void>("/auth/change-password", {
          method: "POST",
          body: JSON.stringify(body),
        }),
      forgotPassword: (email: string) =>
        request<void>("/auth/forgot-password", {
          method: "POST",
          body: JSON.stringify({ email }),
        }),
      resetPassword: (token: string, newPassword: string) =>
        request<void>("/auth/reset-password", {
          method: "POST",
          body: JSON.stringify({ token, new_password: newPassword }),
        }),
    },
  };
}

async function safeParseJson<T>(response: Response): Promise<T | null> {
  const text = await response.text();
  if (!text) {
    return null;
  }
  try {
    return JSON.parse(text) as T;
  } catch {
    return null;
  }
}

export const apiClient = createApiClient();
