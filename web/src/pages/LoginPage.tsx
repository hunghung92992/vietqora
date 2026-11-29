import * as React from "react";
import { Link, useNavigate } from "react-router-dom";
import {
  AlertCircle,
  ArrowRight,
  Eye,
  EyeOff,
  FlaskConical,
  Loader2,
  ShieldCheck,
} from "lucide-react";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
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
import { isSupabaseConfigured } from "@/lib/supabase";

export function LoginPage() {
  const { signInWithPassword, user } = useAuth();
  const navigate = useNavigate();

  const [email, setEmail] = React.useState("");
  const [password, setPassword] = React.useState("");
  const [showPassword, setShowPassword] = React.useState(false);
  const [errorMessage, setErrorMessage] = React.useState<string | null>(null);
  const [submitting, setSubmitting] = React.useState(false);

  const handleSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setErrorMessage(null);
    setSubmitting(true);

    try {
      const { error } = await signInWithPassword(email, password);
      if (error) {
        setErrorMessage(error);
      } else {
        navigate("/iqc", { replace: true });
      }
    } catch (err) {
      setErrorMessage(
        err instanceof Error ? err.message : "Đăng nhập thất bại. Vui lòng thử lại.",
      );
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="min-h-dvh bg-gradient-to-br from-slate-50 via-sky-50/40 to-slate-100 flex items-center justify-center p-4">
      <div className="w-full max-w-md space-y-4">
        <div className="flex flex-col items-center text-center space-y-2">
          <div className="flex h-12 w-12 items-center justify-center rounded-xl bg-primary text-primary-foreground shadow-md">
            <FlaskConical className="size-6" aria-hidden="true" />
          </div>
          <div>
            <h1 className="text-2xl font-bold tracking-tight text-foreground">
              VIETQORA
            </h1>
            <p className="text-sm text-muted-foreground">
              Cổng đăng nhập thống nhất • Quản lý chất lượng ISO 15189
            </p>
          </div>
        </div>

        {!isSupabaseConfigured ? (
          <Alert variant="warning">
            <AlertCircle aria-hidden="true" />
            <AlertTitle>Chưa cấu hình biến môi trường Supabase</AlertTitle>
            <AlertDescription>
              Sao chép <code className="font-mono text-xs">web/.env.example</code> thành{" "}
              <code className="font-mono text-xs">web/.env</code> và điền{" "}
              <code className="font-mono text-xs">VITE_SUPABASE_ANON_KEY</code> để xác
              thực phiên thật.
            </AlertDescription>
          </Alert>
        ) : null}

        {user ? (
          <Alert variant="success">
            <ShieldCheck aria-hidden="true" />
            <AlertTitle>Bạn đã đăng nhập</AlertTitle>
            <AlertDescription className="flex items-center justify-between gap-2 pt-1">
              <span className="truncate">{user.email}</span>
              <Button asChild size="sm" variant="outline">
                <Link to="/iqc">
                  Vào Nội kiểm IQC
                  <ArrowRight className="size-3.5" aria-hidden="true" />
                </Link>
              </Button>
            </AlertDescription>
          </Alert>
        ) : null}

        <Card className="shadow-md">
          <CardHeader>
            <CardTitle className="text-lg">Đăng nhập hệ thống</CardTitle>
            <CardDescription>
              Dùng chung cho tài khoản Super, Quản trị Lab và Thành viên Lab qua
              Supabase Auth.
            </CardDescription>
          </CardHeader>

          <form onSubmit={handleSubmit}>
            <CardContent className="space-y-4">
              {errorMessage ? (
                <Alert variant="destructive">
                  <AlertCircle aria-hidden="true" />
                  <AlertTitle>Không thể đăng nhập</AlertTitle>
                  <AlertDescription>{errorMessage}</AlertDescription>
                </Alert>
              ) : null}

              <div className="space-y-1.5">
                <Label htmlFor="email">Email tài khoản</Label>
                <Input
                  id="email"
                  name="email"
                  type="email"
                  autoComplete="username"
                  spellCheck={false}
                  enterKeyHint="next"
                  required
                  placeholder="qa@phongxetnghiem.vn"
                  value={email}
                  onChange={(e) => setEmail(e.target.value)}
                  disabled={submitting}
                />
              </div>

              <div className="space-y-1.5">
                <Label htmlFor="current-password">Mật khẩu</Label>
                <div className="relative">
                  <Input
                    id="current-password"
                    name="password"
                    type={showPassword ? "text" : "password"}
                    autoComplete="current-password"
                    enterKeyHint="done"
                    required
                    placeholder="Nhập mật khẩu"
                    value={password}
                    onChange={(e) => setPassword(e.target.value)}
                    disabled={submitting}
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
                disabled={submitting}
              >
                {submitting ? (
                  <>
                    <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                    <span>Đang xác thực…</span>
                  </>
                ) : (
                  <span>Đăng nhập vào VIETQORA</span>
                )}
              </Button>

              <div className="flex w-full items-center justify-between text-xs text-muted-foreground">
                <span>Chỉ sử dụng mã QC ẩn danh, không lưu PII</span>
                <Link
                  to="/iqc"
                  className="font-medium text-primary hover:underline"
                >
                  Xem thử IQC →
                </Link>
              </div>
            </CardFooter>
          </form>
        </Card>
      </div>
    </div>
  );
}
