import * as React from "react";
import { useNavigate } from "react-router-dom";
import {
  AlertCircle,
  Eye,
  EyeOff,
  Loader2,
  Lock,
  LogOut,
  ShieldCheck,
} from "lucide-react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { useAuth } from "@/contexts/auth-context";
import { ApiError } from "@/lib/api";
import { ROLE_METADATA } from "@/lib/types";

function formatMmSs(totalSeconds: number): string {
  const s = Math.max(0, Math.floor(totalSeconds));
  const mm = String(Math.floor(s / 60)).padStart(2, "0");
  const ss = String(s % 60).padStart(2, "0");
  return `${mm}:${ss}`;
}

/**
 * Lớp phủ Auto-Lock 30 phút (`WEB_SPEC.md §2.2`) sử dụng native `<dialog>` mở bằng `showModal()`:
 * - Nằm trên top-layer phía trên cả `RightDrawer` đang mở (không làm mất hay unmount dữ liệu form đang nhập dở).
 * - Chặn `cancel` (`Esc`), đặt `closedby="none"` và gắn guard `close` chống đóng cưỡng bức khi đang khóa.
 * - Khi bấm `[Đổi tài khoản / KTV ca sau]`, giữ lớp phủ đóng kín trong suốt lúc `await switchAccount()`
 *   để tuyệt đối không để lộ biểu mẫu đang nhập dở sang KTV ca sau.
 */
export function AutoLockOverlay() {
  const { me, isLocked, unlock, switchAccount } = useAuth();
  const navigate = useNavigate();

  const dialogRef = React.useRef<HTMLDialogElement | null>(null);
  const inputRef = React.useRef<HTMLInputElement | null>(null);
  const isLockedRef = React.useRef(isLocked);
  const switchingRef = React.useRef(false);
  isLockedRef.current = isLocked;

  const [password, setPassword] = React.useState("");
  const [showPassword, setShowPassword] = React.useState(false);
  const [errorMessage, setErrorMessage] = React.useState<string | null>(null);
  const [lockoutUntilMs, setLockoutUntilMs] = React.useState<number | null>(null);
  const [lockoutSeconds, setLockoutSeconds] = React.useState<number>(0);
  const [submitting, setSubmitting] = React.useState(false);
  const [switching, setSwitching] = React.useState(false);

  React.useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    if (isLocked && !dialog.open) {
      setPassword("");
      setShowPassword(false);
      setErrorMessage(null);
      if (dialog.isConnected) {
        dialog.showModal();
        window.requestAnimationFrame(() => inputRef.current?.focus());
      }
    } else if (!isLocked && dialog.open) {
      setPassword("");
      setErrorMessage(null);
      setLockoutUntilMs(null);
      setLockoutSeconds(0);
      dialog.close();
    }
  }, [isLocked]);

  // Chặn Esc + tái khóa ngay nếu trình duyệt cố đóng dialog ngoài luồng khi phiên vẫn đang khóa
  React.useEffect(() => {
    const dialog = dialogRef.current;
    if (!dialog) return;

    const preventCancel = (e: Event) => {
      if (isLockedRef.current) {
        e.preventDefault();
      }
    };
    const enforceLockOnUnexpectedClose = () => {
      if (
        isLockedRef.current &&
        !switchingRef.current &&
        dialog.isConnected &&
        !dialog.open
      ) {
        dialog.showModal();
      }
    };

    dialog.addEventListener("cancel", preventCancel);
    dialog.addEventListener("close", enforceLockOnUnexpectedClose);
    return () => {
      dialog.removeEventListener("cancel", preventCancel);
      dialog.removeEventListener("close", enforceLockOnUnexpectedClose);
      if (dialog.open) {
        dialog.close();
      }
    };
  }, []);

  // Đồng hồ đếm ngược theo wall-clock (không bị đóng băng khi tab ẩn)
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

  const handleUnlock = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!password || lockoutSeconds > 0) return;
    setErrorMessage(null);
    setSubmitting(true);

    try {
      await unlock(password);
      setPassword("");
    } catch (err) {
      if (err instanceof ApiError) {
        if (err.code === "ACCOUNT_LOCKED" || err.status === 429) {
          const secs = err.retryAfterSeconds ?? 60;
          setLockoutUntilMs(Date.now() + secs * 1000);
        }
        setErrorMessage(err.detail);
      } else {
        setErrorMessage("Không thể mở khóa phiên. Vui lòng thử lại.");
      }
    } finally {
      setSubmitting(false);
    }
  };

  const handleSwitchAccount = async () => {
    switchingRef.current = true;
    setSwitching(true);
    try {
      // Giữ lớp phủ khóa hiển thị trong suốt quá trình thu hồi phiên để không lộ màn hình phía sau
      await switchAccount();
      if (dialogRef.current?.open) {
        dialogRef.current.close();
      }
      navigate("/login", { replace: true });
    } finally {
      switchingRef.current = false;
      setSwitching(false);
    }
  };

  const roleMeta = me ? ROLE_METADATA[me.role] : null;

  return (
    <dialog
      ref={dialogRef}
      aria-labelledby="autolock-heading"
      aria-describedby="autolock-desc"
      data-testid="auto-lock-overlay"
      {...({ closedby: "none" } as Record<string, string>)}
      className="auto-lock-dialog m-auto w-[min(92vw,26rem)] rounded-lg border border-border bg-card p-0 text-card-foreground"
    >
      <div className="border-b border-border bg-background px-5 py-4">
        <div className="flex items-center gap-3">
          <div className="flex h-10 w-10 shrink-0 items-center justify-center rounded-md border border-primary/20 bg-primary/10 text-primary">
            <Lock className="size-5" aria-hidden="true" />
          </div>
          <div className="min-w-0">
            <h2
              id="autolock-heading"
              className="text-base font-semibold leading-tight text-foreground"
            >
              Màn hình đã khóa tự động
            </h2>
            <p id="autolock-desc" className="mt-0.5 text-xs text-muted-foreground">
              Dữ liệu đang nhập dở trên biểu mẫu phía sau vẫn được giữ nguyên.
            </p>
          </div>
        </div>
      </div>

      <form onSubmit={handleUnlock} className="space-y-4 px-5 py-4">
        {me ? (
          <div className="flex items-center justify-between gap-2 rounded-md border border-border bg-background px-3 py-2.5">
            <div className="min-w-0">
              <div className="truncate text-sm font-semibold text-foreground">
                {me.user.full_name}
              </div>
              <div className="truncate text-xs text-muted-foreground">
                {me.user.email}
                {me.user.employee_code ? ` · ${me.user.employee_code}` : ""}
              </div>
            </div>
            {roleMeta ? (
              <Badge variant={me.role === "SUPER_ADMIN" ? "super" : "outline"}>
                {roleMeta.short}
              </Badge>
            ) : null}
          </div>
        ) : null}

        {errorMessage ? (
          <Alert variant="destructive">
            <AlertCircle aria-hidden="true" />
            <AlertDescription>
              {errorMessage}
              {lockoutSeconds > 0 ? (
                <span className="ml-1.5 font-mono font-semibold tabular-nums">
                  ({formatMmSs(lockoutSeconds)})
                </span>
              ) : null}
            </AlertDescription>
          </Alert>
        ) : null}

        <div className="space-y-1.5">
          <Label htmlFor="autolock-password">Mật khẩu xác nhận</Label>
          <div className="relative">
            <Input
              ref={inputRef}
              id="autolock-password"
              name="password"
              type={showPassword ? "text" : "password"}
              autoComplete="current-password"
              required
              placeholder="Nhập lại mật khẩu để tiếp tục làm việc"
              value={password}
              onChange={(e) => setPassword(e.target.value)}
              disabled={submitting || switching || lockoutSeconds > 0}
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

        <div className="flex flex-col gap-2 pt-1">
          <Button
            type="submit"
            className="w-full"
            disabled={submitting || switching || lockoutSeconds > 0}
          >
            {submitting ? (
              <>
                <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                <span>Đang mở khóa…</span>
              </>
            ) : lockoutSeconds > 0 ? (
              <span className="tabular-nums">
                Tạm khóa ({formatMmSs(lockoutSeconds)})
              </span>
            ) : (
              <>
                <ShieldCheck className="size-4" aria-hidden="true" />
                <span>Mở khóa phiên làm việc</span>
              </>
            )}
          </Button>

          <Button
            type="button"
            variant="outline"
            className="w-full"
            onClick={() => void handleSwitchAccount()}
            disabled={submitting || switching}
            data-testid="autolock-switch-account"
          >
            {switching ? (
              <>
                <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                <span>Đang thu hồi phiên…</span>
              </>
            ) : (
              <>
                <LogOut className="size-4" aria-hidden="true" />
                <span>Đổi tài khoản / KTV ca sau</span>
              </>
            )}
          </Button>
        </div>
      </form>
    </dialog>
  );
}
