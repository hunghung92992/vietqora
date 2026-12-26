import * as React from "react";
import { Link, useLocation, useNavigate } from "react-router-dom";
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  Building2,
  Eye,
  EyeOff,
  KeyRound,
  Loader2,
  Lock,
  ShieldCheck,
} from "lucide-react";

import { VietqoraLogo } from "@/components/brand/VietqoraLogo";
import { SiteComplianceFooter } from "@/components/layout/SiteComplianceFooter";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardFooter,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, saveLabStatusHint } from "@/lib/api";
import { ROLE_METADATA } from "@/lib/types";

function formatMmSs(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const mm = String(Math.floor(s / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${mm}:${ss}`;
}

export function LoginPage() {
  const {
    me,
    isAuthenticated,
    login,
    verifyMfaLogin,
    lastAuthError,
    clearLastAuthError,
  } = useAuth();
  const navigate = useNavigate();
  const location = useLocation();
  const fromPath =
    (location.state as { from?: string } | null)?.from ?? null;

  const [identifier, setIdentifier] = React.useState("");
  const [password, setPassword] = React.useState("");
  const [tenantCode, setTenantCode] = React.useState("");
  const [showTenantCode, setShowTenantCode] = React.useState(false);
  const [showPassword, setShowPassword] = React.useState(false);

  // Step 2: TOTP 2FA
  const [mfaChallengeToken, setMfaChallengeToken] = React.useState<string | null>(
    null,
  );
  const [totpCode, setTotpCode] = React.useState("");

  // Error & 2-tier lockout countdown (00:59 / 29:59) theo wall-clock
  const [errorMessage, setErrorMessage] = React.useState<string | null>(null);
  const [lockoutUntilMs, setLockoutUntilMs] = React.useState<number | null>(null);
  const [lockoutSeconds, setLockoutSeconds] = React.useState<number>(0);
  const [submitting, setSubmitting] = React.useState(false);

  const tenantInputRef = React.useRef<HTMLInputElement | null>(null);
  const totpInputRef = React.useRef<HTMLInputElement | null>(null);

  React.useEffect(() => {
    if (!lockoutUntilMs) {
      setLockoutSeconds(0);
      return;
    }
    const sync = () => {
      const rem = Math.max(0, Math.ceil((lockoutUntilMs - Date.now()) / 1000));
      setLockoutSeconds(rem);
      if (rem <= 0) {
        setLockoutUntilMs(null);
      }
    };
    sync();
    const id = window.setInterval(sync, 500);
    document.addEventListener("visibilitychange", sync);
    return () => {
      window.clearInterval(id);
      document.removeEventListener("visibilitychange", sync);
    };
  }, [lockoutUntilMs]);

  React.useEffect(() => {
    if (mfaChallengeToken) {
      window.requestAnimationFrame(() => totpInputRef.current?.focus());
    }
  }, [mfaChallengeToken]);

  const navigateAfterLogin = (role: string) => {
    const isSafeRelativePath =
      typeof fromPath === "string" &&
      fromPath.startsWith("/") &&
      !fromPath.startsWith("//") &&
      !["/login", "/register-lab", "/lab-status"].some((p) =>
        fromPath.startsWith(p),
      );
    const roleEligible =
      isSafeRelativePath &&
      !(role === "SUPER_ADMIN" && !fromPath.startsWith("/super/")) &&
      !(fromPath.startsWith("/super/") && role !== "SUPER_ADMIN") &&
      !(
        (fromPath.startsWith("/system-admin") || fromPath.startsWith("/audit-logs")) &&
        role === "VIEWER"
      );

    if (roleEligible && fromPath) {
      navigate(fromPath, { replace: true });
      return;
    }
    navigate(role === "SUPER_ADMIN" ? "/super/labs" : "/dashboard", {
      replace: true,
    });
  };

  const handleLoginSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (lockoutSeconds > 0) return;

    clearLastAuthError();
    setErrorMessage(null);
    setSubmitting(true);

    try {
      const res = await login(
        identifier,
        password,
        showTenantCode ? tenantCode : undefined,
      );
      if (res.status === "MFA_REQUIRED") {
        setPassword("");
        setMfaChallengeToken(res.mfa_challenge_token);
        setTotpCode("");
      } else {
        setPassword("");
        navigateAfterLogin(res.user.role);
      }
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.code === "TENANT_CODE_REQUIRED") {
          setShowTenantCode(true);
          setErrorMessage(err.detail);
          window.requestAnimationFrame(() => tenantInputRef.current?.focus());
        } else if (err.code === "ACCOUNT_LOCKED" || err.status === 429) {
          const secs = err.retryAfterSeconds ?? 60;
          setLockoutUntilMs(Date.now() + secs * 1000);
          setErrorMessage(err.detail);
        } else if (err.code === "LAB_NOT_ACTIVE") {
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
          const codeParam = payload?.tenant_code
            ? `?code=${encodeURIComponent(payload.tenant_code)}`
            : "";
          navigate(`/lab-status${codeParam}`, { replace: true });
        } else {
          setErrorMessage(err.detail);
        }
      } else {
        setErrorMessage("Đăng nhập thất bại. Vui lòng thử lại.");
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handleMfaSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!mfaChallengeToken || lockoutSeconds > 0) return;
    setErrorMessage(null);
    setSubmitting(true);

    try {
      const res = await verifyMfaLogin(mfaChallengeToken, totpCode);
      navigateAfterLogin(res.user.role);
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.code === "ACCOUNT_LOCKED" || err.status === 429) {
          const secs = err.retryAfterSeconds ?? 60;
          setLockoutUntilMs(Date.now() + secs * 1000);
        }
        setErrorMessage(err.detail);
      } else {
        setErrorMessage("Xác thực mã 2FA thất bại.");
      }
    } finally {
      setSubmitting(false);
    }
  };

  const activeError = errorMessage ?? lastAuthError;

  return (
    <div className="flex min-h-dvh flex-col bg-background text-foreground lg:flex-row">
      <div className="sr-only" role="status" aria-live="polite">
        {submitting
          ? mfaChallengeToken
            ? "Đang xác minh mã 2FA…"
            : "Đang xác thực đăng nhập…"
          : ""}
      </div>
      {/* Left clinical identity panel */}
      <section className="flex flex-col justify-center border-b border-border bg-primary px-6 py-8 text-primary-foreground lg:w-[420px] lg:shrink-0 lg:border-b-0 lg:border-r lg:px-9 lg:py-12">
        <div className="space-y-6">
          <div>
            <VietqoraLogo size="lg" framed />
          </div>

          <div className="h-0.5 w-12 rounded-full bg-white/30" aria-hidden="true" />

          <h1 className="max-w-[18ch] text-xl font-semibold leading-snug tracking-tight text-white lg:text-2xl">
            Nền tảng Quản lý Chất lượng Phòng Xét nghiệm
          </h1>
        </div>
      </section>

      {/* Right login form container */}
      <div className="flex min-w-0 flex-1 flex-col">
        <main className="flex flex-1 items-center justify-center p-5 lg:p-10">
        <div className="w-full max-w-[440px] space-y-4">
          {isAuthenticated && me ? (
            <Alert variant="success">
              <ShieldCheck aria-hidden="true" />
              <AlertTitle>Phiên làm việc đang hoạt động</AlertTitle>
              <AlertDescription className="mt-1.5 flex items-center justify-between gap-2">
                <span className="truncate">
                  {me.user.full_name} ({ROLE_METADATA[me.role]?.short ?? "Người dùng"})
                </span>
                <Button asChild size="sm" variant="outline">
                  <Link
                    to={me.role === "SUPER_ADMIN" ? "/super/labs" : "/dashboard"}
                  >
                    <span>Tiếp tục làm việc</span>
                    <ArrowRight className="size-3.5" aria-hidden="true" />
                  </Link>
                </Button>
              </AlertDescription>
            </Alert>
          ) : null}

          <Card>
            <CardHeader className="border-b border-border bg-background/60">
              <div className="flex items-center justify-between gap-2">
                <CardTitle className="text-base">
                  {mfaChallengeToken
                    ? "Xác thực 2 lớp (TOTP 2FA)"
                    : "Đăng nhập hệ thống"}
                </CardTitle>
                {mfaChallengeToken ? (
                  <Badge variant="outline" className="font-mono text-[10px]">
                    BƯỚC 2/2
                  </Badge>
                ) : null}
              </div>
              {mfaChallengeToken ? (
                <CardDescription>
                  Nhập mã 6 chữ số từ ứng dụng xác thực (Google Authenticator / Authy).
                </CardDescription>
              ) : null}
            </CardHeader>

            {mfaChallengeToken ? (
              <form onSubmit={handleMfaSubmit}>
                <CardContent className="space-y-4 pt-4">
                  {activeError ? (
                    <Alert variant="destructive" aria-live="assertive">
                      <AlertCircle aria-hidden="true" />
                      <AlertTitle>Xác thực không thành công</AlertTitle>
                      <AlertDescription>{activeError}</AlertDescription>
                    </Alert>
                  ) : null}

                  {lockoutSeconds > 0 ? (
                    <Alert variant="warning" aria-live="polite">
                      <Lock aria-hidden="true" />
                      <AlertTitle>Tài khoản đang tạm khóa</AlertTitle>
                      <AlertDescription>
                        Vui lòng chờ hết thời gian khóa:{" "}
                        <span
                          data-testid="lockout-countdown"
                          className="font-mono font-bold tabular-nums text-destructive"
                        >
                          {formatMmSs(lockoutSeconds)}
                        </span>
                      </AlertDescription>
                    </Alert>
                  ) : null}

                  <div className="space-y-1.5">
                    <Label htmlFor="totp-code">Mã xác thực 6 chữ số</Label>
                    <Input
                      ref={totpInputRef}
                      id="totp-code"
                      name="totp_code"
                      type="text"
                      inputMode="numeric"
                      autoComplete="one-time-code"
                      pattern="[0-9]{6}"
                      maxLength={6}
                      required
                      placeholder="000000"
                      value={totpCode}
                      onChange={(e) =>
                        setTotpCode(e.target.value.replace(/\D/g, "").slice(0, 6))
                      }
                      disabled={submitting || lockoutSeconds > 0}
                      className="font-mono text-center text-lg tracking-[0.35em] tabular-nums"
                    />
                  </div>
                </CardContent>

                <CardFooter className="flex flex-col gap-2.5">
                  <Button
                    type="submit"
                    className="w-full"
                    disabled={
                      submitting ||
                      lockoutSeconds > 0 ||
                      totpCode.length !== 6
                    }
                  >
                    {submitting ? (
                      <>
                        <Loader2
                          className="size-4 animate-spin"
                          aria-hidden="true"
                        />
                        <span>Đang xác minh mã 2FA…</span>
                      </>
                    ) : (
                      <>
                        <KeyRound className="size-4" aria-hidden="true" />
                        <span>Xác nhận đăng nhập</span>
                      </>
                    )}
                  </Button>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="w-full"
                    onClick={() => {
                      setMfaChallengeToken(null);
                      setTotpCode("");
                      setErrorMessage(null);
                    }}
                  >
                    <ArrowLeft className="size-3.5" aria-hidden="true" />
                    <span>Quay lại nhập tài khoản</span>
                  </Button>
                </CardFooter>
              </form>
            ) : (
              <form onSubmit={handleLoginSubmit}>
                <CardContent className="space-y-4 pt-4">
                  {activeError ? (
                    <Alert
                      variant="destructive"
                      aria-live="assertive"
                      data-testid="login-error"
                    >
                      <AlertCircle aria-hidden="true" />
                      <AlertTitle>Không thể đăng nhập</AlertTitle>
                      <AlertDescription>{activeError}</AlertDescription>
                    </Alert>
                  ) : null}

                  {lockoutSeconds > 0 ? (
                    <Alert
                      variant="warning"
                      aria-live="polite"
                      data-testid="login-lockout-banner"
                    >
                      <Lock aria-hidden="true" />
                      <AlertTitle>Tài khoản đang bị tạm khóa chống dò mật khẩu</AlertTitle>
                      <AlertDescription>
                        Thử lại sau:{" "}
                        <span
                          data-testid="lockout-countdown"
                          className="font-mono font-bold tabular-nums text-destructive"
                        >
                          {formatMmSs(lockoutSeconds)}
                        </span>
                      </AlertDescription>
                    </Alert>
                  ) : null}

                  <div className="space-y-1.5">
                    <Label htmlFor="login-identifier">
                      Email hoặc Mã nhân viên
                    </Label>
                    <Input
                      id="login-identifier"
                      name="identifier"
                      type="text"
                      autoComplete="username"
                      spellCheck={false}
                      enterKeyHint="next"
                      required
                      placeholder="admin.a@vietqora.local hoặc LABA-ADM"
                      value={identifier}
                      onChange={(e) => {
                        setIdentifier(e.target.value);
                        if (lockoutUntilMs) {
                          setLockoutUntilMs(null);
                        }
                      }}
                      disabled={submitting}
                    />
                  </div>

                  {showTenantCode ? (
                    <div className="space-y-1.5">
                      <Label htmlFor="login-tenant-code">
                        Mã phòng xét nghiệm (tenant_code)
                      </Label>
                      <Input
                        ref={tenantInputRef}
                        id="login-tenant-code"
                        name="tenant_code"
                        type="text"
                        spellCheck={false}
                        placeholder="Ví dụ: LAB-A"
                        value={tenantCode}
                        onChange={(e) =>
                          setTenantCode(e.target.value.toUpperCase())
                        }
                        disabled={submitting || lockoutSeconds > 0}
                        className="font-mono uppercase"
                      />
                      <p className="text-[11px] text-muted-foreground">
                        Bắt buộc khi mã nhân viên trùng giữa nhiều phòng xét nghiệm.
                      </p>
                    </div>
                  ) : null}

                  <div className="space-y-1.5">
                    <div className="flex items-center justify-between">
                      <Label htmlFor="login-password">Mật khẩu</Label>
                      {!showTenantCode ? (
                        <button
                          type="button"
                          onClick={() => setShowTenantCode(true)}
                          className="text-[11px] font-medium text-primary hover:underline"
                        >
                          + Nhập mã Lab
                        </button>
                      ) : null}
                    </div>
                    <div className="relative">
                      <Input
                        id="login-password"
                        name="password"
                        type={showPassword ? "text" : "password"}
                        autoComplete="current-password"
                        enterKeyHint="done"
                        required
                        placeholder="Nhập mật khẩu"
                        value={password}
                        onChange={(e) => setPassword(e.target.value)}
                        disabled={submitting || lockoutSeconds > 0}
                        className="pr-10"
                      />
                      <button
                        type="button"
                        onClick={() => setShowPassword((prev) => !prev)}
                        className="absolute inset-y-0 right-0 flex items-center px-3 text-muted-foreground hover:text-foreground"
                        aria-label={showPassword ? "Ẩn mật khẩu" : "Hiện mật khẩu"}
                        aria-pressed={showPassword}
                      >
                        {showPassword ? (
                          <EyeOff className="size-4" aria-hidden="true" />
                        ) : (
                          <Eye className="size-4" aria-hidden="true" />
                        )}
                      </button>
                    </div>
                  </div>
                </CardContent>

                <CardFooter className="flex flex-col gap-3">
                  <Button
                    type="submit"
                    className="w-full"
                    size="lg"
                    disabled={submitting || lockoutSeconds > 0}
                    data-testid="login-submit"
                  >
                    {submitting ? (
                      <>
                        <Loader2
                          className="size-4 animate-spin"
                          aria-hidden="true"
                        />
                        <span>Đang xác thực…</span>
                      </>
                    ) : lockoutSeconds > 0 ? (
                      <span className="font-mono tabular-nums">
                        Đang tạm khóa ({formatMmSs(lockoutSeconds)})
                      </span>
                    ) : (
                      <span>Đăng nhập VIETQORA</span>
                    )}
                  </Button>

                  <div className="flex w-full flex-wrap items-center justify-between gap-2 border-t border-border pt-3 text-xs">
                    <Link
                      to="/register-lab"
                      className="inline-flex items-center gap-1 font-medium text-primary hover:underline"
                    >
                      <Building2 className="size-3.5" aria-hidden="true" />
                      <span>Đăng ký Phòng Xét nghiệm mới</span>
                    </Link>
                    <Link
                      to="/lab-status"
                      className="font-medium text-muted-foreground hover:text-foreground hover:underline"
                    >
                      Tra cứu trạng thái Lab
                    </Link>
                  </div>
                </CardFooter>
              </form>
            )}
          </Card>
        </div>
        </main>
        <SiteComplianceFooter />
      </div>
    </div>
  );
}
