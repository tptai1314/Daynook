"use client";

import React, { createContext, useCallback, useContext, useState } from "react";
import {
  QueryClient,
  QueryClientProvider,
  useQuery,
  useQueryClient,
} from "@tanstack/react-query";

import {
  apiClient,
  type LoginRequest,
  type RegisterRequest,
  type UserProfile,
} from "@/repository/api-client";
import { ThemeProvider } from "@/service/theme-provider";

interface AuthContextValue {
  user: UserProfile | null;
  isLoading: boolean;
  login: (payload: LoginRequest) => Promise<UserProfile>;
  register: (payload: RegisterRequest) => Promise<UserProfile>;
  logout: () => Promise<void>;
  refreshProfile: () => Promise<void>;
}

const AuthContext = createContext<AuthContextValue | null>(null);

const AUTH_ME_QUERY_KEY = ["auth", "me"] as const;

function AuthProviderInner({ children }: { children: React.ReactNode }) {
  const queryClient = useQueryClient();

  const { data: user, isLoading } = useQuery<UserProfile | null>({
    queryKey: AUTH_ME_QUERY_KEY,
    queryFn: async () => {
      try {
        return await apiClient.auth.me();
      } catch {
        return null;
      }
    },
    retry: false,
    staleTime: 60_000,
  });

  const login = useCallback(
    async (payload: LoginRequest) => {
      const profile = await apiClient.auth.login(payload);
      queryClient.setQueryData(AUTH_ME_QUERY_KEY, profile);
      return profile;
    },
    [queryClient]
  );

  const register = useCallback(
    async (payload: RegisterRequest) => {
      const profile = await apiClient.auth.register(payload);
      queryClient.setQueryData(AUTH_ME_QUERY_KEY, profile);
      return profile;
    },
    [queryClient]
  );

  const logout = useCallback(async () => {
    await apiClient.auth.logout();
    queryClient.setQueryData(AUTH_ME_QUERY_KEY, null);
    queryClient.clear();
  }, [queryClient]);

  const refreshProfile = useCallback(async () => {
    await queryClient.invalidateQueries({ queryKey: AUTH_ME_QUERY_KEY });
  }, [queryClient]);

  return (
    <AuthContext.Provider
      value={{
        user: user ?? null,
        isLoading,
        login,
        register,
        logout,
        refreshProfile,
      }}
    >
      {children}
    </AuthContext.Provider>
  );
}

export function Providers({ children }: { children: React.ReactNode }) {
  const [queryClient] = useState(
    () =>
      new QueryClient({
        defaultOptions: {
          queries: {
            refetchOnWindowFocus: false,
          },
        },
      })
  );

  return (
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <AuthProviderInner>{children}</AuthProviderInner>
      </ThemeProvider>
    </QueryClientProvider>
  );
}

export function useAuth(): AuthContextValue {
  const ctx = useContext(AuthContext);
  if (!ctx) {
    throw new Error("useAuth phải được sử dụng bên trong Providers");
  }
  return ctx;
}
