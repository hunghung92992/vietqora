import * as React from "react";
import { Link } from "react-router-dom";
import {
  AlertCircle,
  ArrowLeft,
  ArrowRight,
  Building2,
  CheckCircle2,
  Loader2,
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
import { ApiError, apiClient, saveLabStatusHint } from "@/lib/api";
import type { RegisterLabResponse } from "@/lib/types";

export function RegisterLabPage() {
  const [code, setCode] = React.useState("");
  const [name, setName] = React.useState("");
  const [adminFullName, setAdminFullName] = React.useState("");
  const [adminEmail, setAdminEmail] = React.useState("");
  const [adminEmployeeCode, setAdminEmployeeCode] = React.useState("");
  const [adminPassword, setAdminPassword] = React.useState("");
  const [confirmPassword, setConfirmPassword] = React.useState("");

  const [submitting, setSubmitting] = React.useState(false);
  const [errorMessage, setErrorMessage] = React.useState<string | null>(null);
  const [created, setCreated] = React.useState<RegisterLabResponse | null>(null);

  const handleSubmit = async (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    setErrorMessage(null);

    if (adminPassword.length < 8) {
      setErrorMessage("Mật khẩu quản trị Lab phải có tối thiểu 8 ký tự.");
      return;
    }
    if (adminPassword !== confirmPassword) {
      setErrorMessage("Mật khẩu xác nhận không khớp.");
      return;
    }

    setSubmitting(true);
    try {
      const res = await apiClient.registerLab({
        code: code.trim().toUpperCase(),
        name: name.trim(),
        admin_email: adminEmail.trim().toLowerCase(),
        admin_full_name: adminFullName.trim(),
        admin_password: adminPassword,
        admin_employee_code: adminEmployeeCode.trim()
          ? adminEmployeeCode.trim().toUpperCase()
          : undefined,
      });
      saveLabStatusHint({
        code: res.tenant.code,
        name: res.tenant.name,
        status: res.tenant.status,
        lab_code: res.tenant.lab_code,
      });
      setCreated(res);
    } catch (err) {
      setErrorMessage(
        err instanceof ApiError
          ? err.detail
          : "Không thể đăng ký phòng xét nghiệm. Vui lòng thử lại.",
      );
    } finally {
      setSubmitting(false);
    }
  };

  return (
    <div className="flex min-h-dvh flex-col bg-background">
      <main className="flex flex-1 flex-col items-center justify-center p-4 lg:p-8">
        <div className="sr-only" role="status" aria-live="polite">
          {submitting ? "Đang gửi hồ sơ đăng ký phòng xét nghiệm…" : ""}
        </div>
        <div className="w-full max-w-xl space-y-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="space-y-1">
            <Link to="/login" className="inline-block focus-visible:rounded">
              <VietqoraLogo size="sm" />
            </Link>
            <h1 className="text-xs font-medium text-muted-foreground">
              Đăng ký Phòng Xét nghiệm mới
            </h1>
          </div>
          <Button asChild variant="outline" size="sm">
            <Link to="/login">
              <ArrowLeft className="size-3.5" aria-hidden="true" />
              <span>Đăng nhập</span>
            </Link>
          </Button>
        </div>

        {created ? (
          <Card>
            <CardHeader className="border-b border-border bg-background/60">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2 text-success" role="status" aria-live="polite">
                  <CheckCircle2 className="size-5" aria-hidden="true" />
                  <CardTitle className="text-base text-foreground">
                    Đã tiếp nhận hồ sơ đăng ký Lab
                  </CardTitle>
                </div>
                <Badge variant="warning">
                  {created.tenant.lab_code} · PENDING
                </Badge>
              </div>
              <CardDescription>
                Hồ sơ đang ở trạng thái chờ Quản trị Hệ thống (Super Admin) phê
                duyệt và kích hoạt gói thuê bao.
              </CardDescription>
            </CardHeader>
            <CardContent className="space-y-3 pt-4 text-sm">
              <dl className="grid grid-cols-1 gap-2 rounded-md border border-border bg-background p-3.5 sm:grid-cols-2">
                <div>
                  <dt className="text-xs text-muted-foreground">Mã Lab</dt>
                  <dd className="font-mono font-semibold text-foreground">
                    {created.tenant.code}
                  </dd>
                </div>
                <div>
                  <dt className="text-xs text-muted-foreground">
                    Tên Phòng Xét nghiệm
                  </dt>
                  <dd className="font-medium text-foreground">
                    {created.tenant.name}
                  </dd>
                </div>
                <div>
                  <dt className="text-xs text-muted-foreground">
                    Tài khoản Quản trị Lab (ACC-002)
                  </dt>
                  <dd className="font-medium text-foreground">
                    {created.owner.full_name} ({created.owner.email})
                  </dd>
                </div>
                <div>
                  <dt className="text-xs text-muted-foreground">Mã nhân viên</dt>
                  <dd className="font-mono text-foreground">
                    {created.owner.employee_code ?? "—"}
                  </dd>
                </div>
              </dl>
            </CardContent>
            <CardFooter className="flex flex-wrap justify-between gap-2">
              <Button asChild variant="outline" size="sm">
                <Link to="/login">Quay về Đăng nhập</Link>
              </Button>
              <Button asChild size="sm">
                <Link
                  to={`/lab-status?code=${encodeURIComponent(created.tenant.code)}`}
                >
                  <span>Theo dõi trạng thái phê duyệt</span>
                  <ArrowRight className="size-3.5" aria-hidden="true" />
                </Link>
              </Button>
            </CardFooter>
          </Card>
        ) : (
          <Card>
            <CardHeader className="border-b border-border bg-background/60">
              <div className="flex items-center justify-between gap-2">
                <CardTitle className="text-base">
                  Thông tin Phòng Xét nghiệm & Tài khoản Quản trị Lab
                </CardTitle>
                <Badge variant="outline" className="font-mono text-[10px]">
                  ACC-002 · 1-TO-1
                </Badge>
              </div>
              <CardDescription>
                Mỗi tài khoản Quản trị Lab quản lý duy nhất 01 Lab độc lập. Hồ sơ
                sau khi đăng ký sẽ ở trạng thái LAB-01 chờ phê duyệt.
              </CardDescription>
            </CardHeader>

            <form onSubmit={handleSubmit}>
              <CardContent className="space-y-4 pt-4">
                {errorMessage ? (
                  <Alert variant="destructive" aria-live="assertive">
                    <AlertCircle aria-hidden="true" />
                    <AlertTitle>Không thể đăng ký</AlertTitle>
                    <AlertDescription>{errorMessage}</AlertDescription>
                  </Alert>
                ) : null}

                <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-3">
                  <div className="space-y-1.5">
                    <Label htmlFor="reg-lab-code">Mã Lab *</Label>
                    <Input
                      id="reg-lab-code"
                      required
                      placeholder="LAB-BVDK01"
                      value={code}
                      onChange={(e) => setCode(e.target.value.toUpperCase())}
                      disabled={submitting}
                      className="font-mono uppercase"
                    />
                  </div>
                  <div className="space-y-1.5 sm:col-span-2">
                    <Label htmlFor="reg-lab-name">Tên Phòng Xét nghiệm *</Label>
                    <Input
                      id="reg-lab-name"
                      required
                      placeholder="Khoa Xét nghiệm — BV Đa khoa Tỉnh"
                      value={name}
                      onChange={(e) => setName(e.target.value)}
                      disabled={submitting}
                    />
                  </div>
                </div>

                <div className="border-t border-border pt-3.5">
                  <p className="mb-3 text-xs font-semibold text-foreground">
                    Tài khoản Quản trị Lab (LAB_ADMIN)
                  </p>
                  <div className="grid grid-cols-1 gap-3.5 sm:grid-cols-2">
                    <div className="space-y-1.5">
                      <Label htmlFor="reg-admin-name">Họ và tên *</Label>
                      <Input
                        id="reg-admin-name"
                        required
                        placeholder="Nguyễn Văn A"
                        value={adminFullName}
                        onChange={(e) => setAdminFullName(e.target.value)}
                        disabled={submitting}
                      />
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="reg-admin-emp">
                        Mã nhân viên (tùy chọn)
                      </Label>
                      <Input
                        id="reg-admin-emp"
                        placeholder="Tự sinh <MÃ LAB>-ADM nếu trống"
                        value={adminEmployeeCode}
                        onChange={(e) =>
                          setAdminEmployeeCode(e.target.value.toUpperCase())
                        }
                        disabled={submitting}
                        className="font-mono uppercase"
                      />
                    </div>
                    <div className="space-y-1.5 sm:col-span-2">
                      <Label htmlFor="reg-admin-email">Email đăng nhập *</Label>
                      <Input
                        id="reg-admin-email"
                        type="email"
                        required
                        placeholder="admin@khoaxn.vn"
                        value={adminEmail}
                        onChange={(e) => setAdminEmail(e.target.value)}
                        disabled={submitting}
                      />
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="reg-admin-pwd">Mật khẩu *</Label>
                      <Input
                        id="reg-admin-pwd"
                        type="password"
                        required
                        minLength={8}
                        placeholder="Tối thiểu 8 ký tự"
                        value={adminPassword}
                        onChange={(e) => setAdminPassword(e.target.value)}
                        disabled={submitting}
                      />
                    </div>
                    <div className="space-y-1.5">
                      <Label htmlFor="reg-admin-pwd2">Xác nhận mật khẩu *</Label>
                      <Input
                        id="reg-admin-pwd2"
                        type="password"
                        required
                        minLength={8}
                        placeholder="Nhập lại mật khẩu"
                        value={confirmPassword}
                        onChange={(e) => setConfirmPassword(e.target.value)}
                        disabled={submitting}
                      />
                    </div>
                  </div>
                </div>
              </CardContent>

              <CardFooter className="flex flex-wrap items-center justify-between gap-2">
                <Link
                  to="/lab-status"
                  className="text-xs font-medium text-muted-foreground hover:text-foreground hover:underline"
                >
                  Đã đăng ký? Tra cứu trạng thái
                </Link>
                <Button type="submit" disabled={submitting}>
                  {submitting ? (
                    <>
                      <Loader2
                        className="size-4 animate-spin"
                        aria-hidden="true"
                      />
                      <span>Đang gửi hồ sơ…</span>
                    </>
                  ) : (
                    <>
                      <Building2 className="size-4" aria-hidden="true" />
                      <span>Gửi hồ sơ đăng ký Lab</span>
                    </>
                  )}
                </Button>
              </CardFooter>
            </form>
          </Card>
        )}
        </div>
      </main>
      <SiteComplianceFooter />
    </div>
  );
}
