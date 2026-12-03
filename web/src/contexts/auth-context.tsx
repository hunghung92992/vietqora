import * as React from "react";
import { useQueryClient } from "@tanstack/react-query";

import {
  ApiError,
  apiClient,
  getSuperSessionId,
  saveLabStatusHint,
  setInMemoryAccessToken,
  setSuperSessionId,
  subscribeAuthEvents,
} from "@/lib/api";
import type {
  AuthenticatedLoginData,
  LoginResponseData,
  MeResponse,
  PermissionFlag,
  SwitchLabResponse,
} from "@/lib/types";

const AUTH_SYNC_CHANNEL = "vietqora-auth-sync";
const SESSION_HINT_KEY = "vietqora_has_session";
const PUBLIC_AUTH_PATHS = ["/login", "/register-lab", "/lab-status"];
const DEFAULT_AUTO_LOCK_MINUTES = 30;
const WARNING_THRESHOLD_SECS = 10;

type BroadcastEvent =
  | { type: "ACTIVITY"; at: number }
  | { type: "LOCKED" }
  | { type: "UNLOCKED" }
  | { type: "LOGGED_OUT" }
  | { type: "SESSION_CHANGED"; userId: string }
  | { type: "SUPER_SESSION_CHANGED" };

function hasSessionHint(): boolean {
  try {
    return window.sessionStorage.getItem(SESSION_HINT_KEY) === "1";
  } catch {
    return false;
  }
}

function setSessionHint(active: boolean): void {
  try {
    if (active) {
      window.sessionStorage.setItem(SESSION_HINT_KEY, "1");
    } else {
      window.sessionStorage.removeItem(SESSION_HINT_KEY);
    }
  } catch {
    // Ignore storage restriction
  }
}

function resolveAutoLockOverrideSeconds(): number | null {
  // Chỉ cho phép rút ngắn Auto-Lock qua URL/env trong môi trường DEV/TEST (chống bypass ở Production)
  if (!import.meta.env.DEV && import.meta.env.MODE !== "test") {
    return null;
  }
  try {
    const params = new URLSearchParams(window.location.search);
    const queryVal = params.get("autolock_sec");
    if (queryVal) {
      const parsed = Number.parseInt(queryVal, 10);
      if (Number.isFinite(parsed) && parsed >= 3 && parsed <= 7200) {
        return parsed;
      }
    }
  } catch {
    // Ignore URL parse issues
  }

  const envVal = import.meta.env.VITE_AUTO_LOCK_SECONDS;
  if (typeof envVal === "string" && envVal.trim().length > 0) {
    const parsed = Number.parseInt(envVal.trim(), 10);
    if (Number.isFinite(parsed) && parsed >= 3 && parsed <= 7200) {
      return parsed;
    }
  }
  return null;
}

export interface AuthContextValue {
  me: MeResponse | null;
  isLoading: boolean;
  isAuthenticated: boolean;
  isLocked: boolean;
  /** Đếm ngược 10 giây cuối trước khi tự động khóa (null khi chưa vào ngưỡng cảnh báo). */
  lockWarningSeconds: number | null;
  idleTimeoutSeconds: number;
  /** Tăng mỗi khi đổi ca / đăng xuất để đảm bảo React hủy sạch toàn bộ state form cũ. */
  sessionEpoch: number;
  lastAuthError: string | null;
  clearLastAuthError: () => void;

  // Derived permission helpers
  isViewer: boolean;
  canWrite: boolean;
  isSuperAdmin: boolean;
  isLabAdmin: boolean;
  hasFlag: (flag: PermissionFlag) => boolean;
  canViewAuditLogs: boolean;

  // Auth operations
  refreshMe: () => Promise<MeResponse | null>;
  login: (
    identifier: string,
    password: string,
    tenantCode?: string,
  ) => Promise<LoginResponseData>;
  verifyMfaLogin: (
    mfaChallengeToken: string,
    totpCode: string,
  ) => Promise<AuthenticatedLoginData>;
  lockNow: () => Promise<void>;
  unlock: (password: string) => Promise<void>;
  logout: () => Promise<void>;
  switchAccount: () => Promise<void>;
  switchLab: (targetTenantId: string, reason: string) => Promise<SwitchLabResponse>;
  exitLab: () => Promise<void>;
}

const AuthContext = React.createContext<AuthContextValue | null>(null);

export function AuthProvider({ children }: { children: React.ReactNode }) {
  const queryClient = useQueryClient();

  const [me, setMe] = React.useState<MeResponse | null>(null);
  const [isLoading, setIsLoading] = React.useState(true);
  const [isLocked, setIsLocked] = React.useState(false);
  const [lockWarningSeconds, setLockWarningSeconds] = React.useState<number | null>(
    null,
  );
  const [sessionEpoch, setSessionEpoch] = React.useState(0);
  const [lastAuthError, setLastAuthError] = React.useState<string | null>(null);

  const lastActivityRef = React.useRef<number>(Date.now());
  const lockingInFlightRef = React.useRef<boolean>(false);
  const channelRef = React.useRef<BroadcastChannel | null>(null);
  const overrideSecsRef = React.useRef<number | null>(
    resolveAutoLockOverrideSeconds(),
  );

  const idleTimeoutSeconds = React.useMemo(() => {
    if (overrideSecsRef.current !== null) {
      return overrideSecsRef.current;
    }
    const rawMins = me?.tenant?.settings_json?.auto_lock_minutes;
    const mins =
      typeof rawMins === "number" && Number.isFinite(rawMins) && rawMins >= 1
        ? rawMins
        : DEFAULT_AUTO_LOCK_MINUTES;
    return Math.round(mins * 60);
  }, [me?.tenant?.settings_json?.auto_lock_minutes]);

  const broadcast = React.useCallback((msg: BroadcastEvent) => {
    try {
      channelRef.current?.postMessage(msg);
    } catch {
      // BroadcastChannel optional
    }
  }, []);

  const clearClientSession = React.useCallback(
    (bumpEpoch: boolean, clearLabHint = false) => {
      setInMemoryAccessToken(null);
      setSuperSessionId(null);
      setSessionHint(false);
      if (clearLabHint) {
        saveLabStatusHint(null);
      }
      setMe(null);
      setIsLocked(false);
      setLockWarningSeconds(null);
      queryClient.clear();
      if (bumpEpoch) {
        setSessionEpoch((e) => e + 1);
      }
    },
    [queryClient],
  );

  const refreshMe = React.useCallback(async (): Promise<MeResponse | null> => {
    const applyLoaded = (data: MeResponse): MeResponse => {
      setMe(data);
      setSessionHint(true);
      setIsLocked(Boolean(data.session_locked));
      setSuperSessionId(data.super_context?.session_id ?? null);
      if (data.tenant.status !== "ACTIVE" && data.role !== "SUPER_ADMIN") {
        saveLabStatusHint({
          code: data.tenant.code,
          name: data.tenant.name,
          status: data.tenant.status,
          lab_code: data.tenant.lab_code,
        });
      }
      return data;
    };

    try {
      const data = await apiClient.getMe(true);
      return applyLoaded(data);
    } catch (err) {
      if (err instanceof ApiError) {
        // Phục hồi nếu tab này giữ X-Super-Session-Id đã đóng từ tab khác
        if (err.status === 403 && err.code === "FORBIDDEN" && getSuperSessionId()) {
          setSuperSessionId(null);
          try {
            const retried = await apiClient.getMe(true, true);
            return applyLoaded(retried);
          } catch {
            // Rơi xuống xử lý bên dưới nếu vẫn thất bại
          }
        }
        if (err.status === 401 || err.code === "ACCOUNT_DISABLED") {
          setInMemoryAccessToken(null);
          setSuperSessionId(null);
          setSessionHint(false);
          setMe(null);
          setIsLocked(false);
          return null;
        }
        if (err.status === 403 && err.code === "LAB_NOT_ACTIVE") {
          const payload = err.labStatusPayload;
          if (payload) {
            saveLabStatusHint({
              code: payload.tenant_code,
              name: payload.tenant_name,
              status: payload.lab_status,
              lab_code: payload.lab_code,
              rejection_reason: payload.rejection_reason,
            });
          }
          clearClientSession(true, false);
          return null;
        }
      }
      return null;
    }
  }, [clearClientSession]);

  // Bootstrap session on initial load via HttpOnly cookie.
  // Trên các trang công khai Trang 00 (/login, /register-lab, /lab-status), bỏ qua gọi /me khi chưa có hint phiên để giữ 0 lỗi Console 401.
  React.useEffect(() => {
    let active = true;
    const isPublicAuthRoute = PUBLIC_AUTH_PATHS.some((p) =>
      window.location.pathname.startsWith(p),
    );
    if (isPublicAuthRoute && !hasSessionHint()) {
      setIsLoading(false);
      return;
    }
    refreshMe().finally(() => {
      if (active) {
        setIsLoading(false);
      }
    });
    return () => {
      active = false;
    };
  }, [refreshMe]);

  // Global RFC 9457 error interceptor (401 -> login, 423 -> lock overlay, 403 LAB_NOT_ACTIVE -> lab-status)
  React.useEffect(() => {
    return subscribeAuthEvents((event) => {
      if (event.type === "SESSION_LOCKED") {
        setIsLocked(true);
        setLockWarningSeconds(null);
      } else if (event.type === "UNAUTHORIZED") {
        setLastAuthError(event.detail);
        clearClientSession(true, false);
      } else if (event.type === "LAB_NOT_ACTIVE") {
        clearClientSession(true, false);
      }
    });
  }, [clearClientSession]);

  // Cross-tab BroadcastChannel sync for activity & Auto-Lock
  React.useEffect(() => {
    if (typeof BroadcastChannel === "undefined") return;
    const ch = new BroadcastChannel(AUTH_SYNC_CHANNEL);
    channelRef.current = ch;

    ch.onmessage = (ev: MessageEvent<BroadcastEvent>) => {
      const data = ev.data;
      if (!data || typeof data !== "object") return;
      if (data.type === "ACTIVITY" && typeof data.at === "number") {
        if (data.at > lastActivityRef.current) {
          lastActivityRef.current = data.at;
          setLockWarningSeconds(null);
        }
      } else if (data.type === "LOCKED") {
        setIsLocked(true);
        setLockWarningSeconds(null);
      } else if (data.type === "UNLOCKED") {
        lastActivityRef.current = Date.now();
        setIsLocked(false);
        setLockWarningSeconds(null);
      } else if (data.type === "LOGGED_OUT") {
        clearClientSession(true, true);
      } else if (data.type === "SESSION_CHANGED") {
        clearClientSession(true, true);
        void refreshMe();
      } else if (data.type === "SUPER_SESSION_CHANGED") {
        setSuperSessionId(null);
        queryClient.clear();
        void refreshMe();
      }
    };

    return () => {
      ch.close();
      channelRef.current = null;
    };
  }, [clearClientSession, queryClient, refreshMe]);

  const lockNow = React.useCallback(async () => {
    if (!me || isLocked || lockingInFlightRef.current) return;
    lockingInFlightRef.current = true;
    // Bật lớp phủ ngay lập tức mà KHÔNG unmount DOM/form phía sau
    setIsLocked(true);
    setLockWarningSeconds(null);
    broadcast({ type: "LOCKED" });
    try {
      await apiClient.lockSession();
    } catch {
      // Giữ khóa trên client ngay cả khi mạng tạm gián đoạn
    } finally {
      lockingInFlightRef.current = false;
    }
  }, [me, isLocked, broadcast]);

  const activeUserId = me?.user.id ?? null;

  // Idle timer tracking (pointerdown, keydown, scroll, visibilitychange)
  React.useEffect(() => {
    if (!activeUserId || isLocked) {
      setLockWarningSeconds(null);
      return;
    }

    lastActivityRef.current = Date.now();
    let lastBroadcastAt = 0;

    const recordActivity = () => {
      const now = Date.now();
      lastActivityRef.current = now;
      setLockWarningSeconds(null);
      if (now - lastBroadcastAt > 3_000) {
        lastBroadcastAt = now;
        broadcast({ type: "ACTIVITY", at: now });
      }
    };

    const handleVisibility = () => {
      if (document.visibilityState === "visible") {
        const elapsedSecs = Math.floor(
          (Date.now() - lastActivityRef.current) / 1000,
        );
        if (elapsedSecs >= idleTimeoutSeconds) {
          void lockNow();
        }
      }
    };

    window.addEventListener("pointerdown", recordActivity, { passive: true });
    window.addEventListener("keydown", recordActivity, { passive: true });
    window.addEventListener("scroll", recordActivity, {
      passive: true,
      capture: true,
    });
    document.addEventListener("visibilitychange", handleVisibility);

    const intervalId = window.setInterval(() => {
      const elapsedSecs = Math.floor((Date.now() - lastActivityRef.current) / 1000);
      const remaining = idleTimeoutSeconds - elapsedSecs;

      if (remaining <= 0) {
        setLockWarningSeconds(null);
        void lockNow();
      } else if (remaining <= WARNING_THRESHOLD_SECS) {
        setLockWarningSeconds(remaining);
      } else {
        setLockWarningSeconds((prev) => (prev !== null ? null : prev));
      }
    }, 500);

    return () => {
      window.removeEventListener("pointerdown", recordActivity);
      window.removeEventListener("keydown", recordActivity);
      window.removeEventListener("scroll", recordActivity, { capture: true });
      document.removeEventListener("visibilitychange", handleVisibility);
      window.clearInterval(intervalId);
    };
  }, [activeUserId, isLocked, idleTimeoutSeconds, broadcast, lockNow]);

  const finalizeAuthenticatedLogin = React.useCallback(
    async (data: AuthenticatedLoginData) => {
      setInMemoryAccessToken(data.access_token);
      setSuperSessionId(null);
      setSessionHint(true);
      saveLabStatusHint(null);
      setLastAuthError(null);
      queryClient.clear();
      setSessionEpoch((e) => e + 1);
      lastActivityRef.current = Date.now();
      setIsLocked(false);
      setLockWarningSeconds(null);
      broadcast({ type: "SESSION_CHANGED", userId: data.user.id });

      try {
        const fresh = await apiClient.getMe(true, true);
        setMe(fresh);
        setIsLocked(Boolean(fresh.session_locked));
        setSuperSessionId(fresh.super_context?.session_id ?? null);
      } catch (err) {
        if (
          err instanceof ApiError &&
          (err.status === 401 || err.status === 403)
        ) {
          clearClientSession(true, false);
          throw err;
        }
        // Fallback tối thiểu chỉ khi gặp lỗi mạng tạm thời sau khi login thành công
        setMe({
          user: data.user,
          tenant: {
            ...data.tenant,
            organization_name: null,
            logo_s3_key: null,
            logo_url: null,
            enabled_modules: [],
            settings_json: { auto_lock_minutes: DEFAULT_AUTO_LOCK_MINUTES },
          },
          role: data.user.role,
          account_tier: data.user.account_tier,
          permission_flags: data.permission_flags,
          scoped_permissions: data.scoped_permissions,
          session_locked: false,
          super_context: null,
        });
      }
    },
    [broadcast, clearClientSession, queryClient],
  );

  const login = React.useCallback(
    async (
      identifier: string,
      password: string,
      tenantCode?: string,
    ): Promise<LoginResponseData> => {
      const res = await apiClient.login({
        identifier: identifier.trim(),
        password,
        tenant_code: tenantCode?.trim() ? tenantCode.trim().toUpperCase() : undefined,
      });
      if (res.status === "OK") {
        await finalizeAuthenticatedLogin(res);
      }
      return res;
    },
    [finalizeAuthenticatedLogin],
  );

  const verifyMfaLogin = React.useCallback(
    async (
      mfaChallengeToken: string,
      totpCode: string,
    ): Promise<AuthenticatedLoginData> => {
      const res = await apiClient.verify2faLogin({
        mfa_challenge_token: mfaChallengeToken,
        totp_code: totpCode.trim(),
      });
      await finalizeAuthenticatedLogin(res);
      return res;
    },
    [finalizeAuthenticatedLogin],
  );

  const unlock = React.useCallback(
    async (password: string) => {
      try {
        await apiClient.unlockSession(password);
      } catch (err) {
        // Nếu JWT đã hết hạn hoặc bị Soft Lock khi đang treo màn hình khóa → buộc đăng nhập lại
        if (
          err instanceof ApiError &&
          (err.code === "UNAUTHORIZED" || err.code === "ACCOUNT_DISABLED")
        ) {
          setLastAuthError(err.detail);
          clearClientSession(true, false);
          return;
        }
        throw err;
      }
      lastActivityRef.current = Date.now();
      setIsLocked(false);
      setLockWarningSeconds(null);
      broadcast({ type: "UNLOCKED" });
      await refreshMe();
    },
    [broadcast, clearClientSession, refreshMe],
  );

  const logout = React.useCallback(async () => {
    let serverLogoutFailed = false;
    try {
      await apiClient.logout();
    } catch {
      serverLogoutFailed = true;
    } finally {
      clearClientSession(true, true);
      if (serverLogoutFailed) {
        setLastAuthError(
          "Không thể xác nhận thu hồi phiên phía máy chủ do lỗi kết nối. Vui lòng đăng nhập lại hoặc đóng trình duyệt.",
        );
      }
      broadcast({ type: "LOGGED_OUT" });
    }
  }, [clearClientSession, broadcast]);

  // Đổi tài khoản / KTV ca sau: hủy sạch phiên, bộ nhớ cache và tăng sessionEpoch để không rò rỉ dữ liệu form cũ
  const switchAccount = React.useCallback(async () => {
    await logout();
  }, [logout]);

  const switchLab = React.useCallback(
    async (targetTenantId: string, reason: string): Promise<SwitchLabResponse> => {
      const res = await apiClient.switchLab({
        target_tenant_id: targetTenantId,
        reason: reason.trim(),
      });
      setSuperSessionId(res.session_id);
      queryClient.clear();
      await refreshMe();
      broadcast({ type: "SUPER_SESSION_CHANGED" });
      return res;
    },
    [broadcast, queryClient, refreshMe],
  );

  const exitLab = React.useCallback(async () => {
    const currentSid = me?.super_context?.session_id;
    try {
      await apiClient.exitLab(currentSid);
    } finally {
      setSuperSessionId(null);
      queryClient.clear();
      await refreshMe();
      broadcast({ type: "SUPER_SESSION_CHANGED" });
    }
  }, [broadcast, me?.super_context?.session_id, queryClient, refreshMe]);

  const isViewer = me?.role === "VIEWER";
  const isSuperAdmin = me?.role === "SUPER_ADMIN";
  const isLabAdmin =
    me?.role === "LAB_ADMIN" ||
    (me?.role === "SUPER_ADMIN" && Boolean(me.super_context));
  const canWrite = Boolean(me && !isViewer && me.user.is_active);

  const hasFlag = React.useCallback(
    (flag: PermissionFlag): boolean => {
      if (!me || me.role === "VIEWER") return false;
      if (me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN") return true;
      return me.permission_flags.includes(flag);
    },
    [me],
  );

  const canViewAuditLogs = Boolean(
    me &&
      !isViewer &&
      (me.role === "SUPER_ADMIN" ||
        me.role === "LAB_ADMIN" ||
        me.permission_flags.includes("VIEW_EXPORT_AUDIT_LOGS")),
  );

  const clearLastAuthError = React.useCallback(() => setLastAuthError(null), []);

  const value = React.useMemo<AuthContextValue>(
    () => ({
      me,
      isLoading,
      isAuthenticated: Boolean(me),
      isLocked,
      lockWarningSeconds,
      idleTimeoutSeconds,
      sessionEpoch,
      lastAuthError,
      clearLastAuthError,
      isViewer,
      canWrite,
      isSuperAdmin,
      isLabAdmin,
      hasFlag,
      canViewAuditLogs,
      refreshMe,
      login,
      verifyMfaLogin,
      lockNow,
      unlock,
      logout,
      switchAccount,
      switchLab,
      exitLab,
    }),
    [
      me,
      isLoading,
      isLocked,
      lockWarningSeconds,
      idleTimeoutSeconds,
      sessionEpoch,
      lastAuthError,
      clearLastAuthError,
      isViewer,
      canWrite,
      isSuperAdmin,
      isLabAdmin,
      hasFlag,
      canViewAuditLogs,
      refreshMe,
      login,
      verifyMfaLogin,
      lockNow,
      unlock,
      logout,
      switchAccount,
      switchLab,
      exitLab,
    ],
  );

  return <AuthContext.Provider value={value}>{children}</AuthContext.Provider>;
}

export function useAuth(): AuthContextValue {
  const ctx = React.useContext(AuthContext);
  if (!ctx) {
    throw new Error("useAuth phải được sử dụng bên trong AuthProvider.");
  }
  return ctx;
}
