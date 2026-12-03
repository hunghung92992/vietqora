import { Link } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  AlertTriangle,
  ArrowRight,
  Building2,
  CheckCircle2,
  Clock,
  KeyRound,
  Lock,
  Settings2,
  ShieldCheck,
} from "lucide-react";

import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { useAuth } from "@/contexts/auth-context";
import { apiClient } from "@/lib/api";
import {
  canAccessAuditLogs,
  canAccessSuperLabs,
  canAccessSystemAdmin,
} from "@/lib/navigation";
import {
  LAB_STATUS_META,
  PERMISSION_FLAG_METADATA,
  ROLE_METADATA,
} from "@/lib/types";

function daysUntil(isoDate: string | null): number | null {
  if (!isoDate) return null;
  const target = Date.parse(isoDate);
  if (Number.isNaN(target)) return null;
  return Math.ceil((target - Date.now()) / (1000 * 60 * 60 * 24));
}

export function DashboardPage() {
  const { me, isViewer, idleTimeoutSeconds } = useAuth();

  const healthQuery = useQuery({
    queryKey: ["rust-api-health"],
    queryFn: () => apiClient.getHealth(),
    retry: 0,
  });

  if (!me) return null;

  const roleMeta = ROLE_METADATA[me.role];
  const labStatusMeta = LAB_STATUS_META[me.tenant.status];
  const daysLeft = daysUntil(me.tenant.expires_at);
  // Cảnh báo sắp hết hạn <= 30 ngày chỉ hiện với ACC-002 (LAB_ADMIN) theo WEB_SPEC.md §2.2
  const showExpiryWarning =
    me.account_tier === "ACC-002" && daysLeft !== null && daysLeft <= 30;

  const shortcuts: {
    to: string;
    code: string;
    title: string;
    description: string;
    status: string;
    variant: "success" | "super" | "secondary";
    icon: typeof ShieldCheck;
  }[] = [];

  if (canAccessSuperLabs(me)) {
    shortcuts.push({
      to: "/super/labs",
      code: "ACC-001",
      title: "Quản trị Đa Lab & Super Switcher",
      description:
        "Phê duyệt Lab mới (LAB-01..05), cấu hình gói thuê bao, hạn mức S3 và chuyển ngữ cảnh kiểm toán vào Lab.",
      status: "Hoạt động",
      variant: "super",
      icon: Building2,
    });
  }

  if (canAccessSystemAdmin(me)) {
    shortcuts.push({
      to: "/system-admin",
      code: "MOD-017",
      title: "Quản trị Nhân sự, Phân quyền & Cấu hình Lab",
      description:
        "Quản lý 6 vai trò RBAC, 7 cờ quyền nhạy cảm, phạm vi 12 ngăn 2429-BYT, Soft Lock và thiết lập TOTP 2FA.",
      status: "Hoạt động",
      variant: "success",
      icon: Settings2,
    });
  }

  if (canAccessAuditLogs(me)) {
    shortcuts.push({
      to: "/audit-logs",
      code: "MOD-018",
      title: "Nhật ký Kiểm toán Bất biến (Hash Chain)",
      description:
        "Tra cứu vết thao tác, đối chiếu Before / After (JSON Diff) và kiểm tra toàn vẹn chuỗi băm SHA-256.",
      status: "Hoạt động",
      variant: "success",
      icon: ShieldCheck,
    });
  }

  shortcuts.push({
    to: "/iqc",
    code: "MOD-003",
    title: "Nội kiểm IQC Nâng cao",
    description:
      "Lịch trình triển khai Giai đoạn 2: Westgard 12 quy tắc + 7T, Levey-Jennings, Six Sigma và Hard-Lock.",
    status: "Giai đoạn 2",
    variant: "secondary",
    icon: Activity,
  });

  const autoLockMinutes = Math.round(idleTimeoutSeconds / 60);

  return (
    <div className="space-y-5">
      {/* Page header */}
      <div className="flex flex-col gap-2 border-b border-border pb-4 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-lg font-bold tracking-tight text-foreground">
              Tổng quan Vận hành Phòng Xét nghiệm
            </h1>
            <Badge variant="outline" className="font-mono text-[10px]">
              MOD-001
            </Badge>
            <Badge variant={labStatusMeta.variant}>
              {me.tenant.lab_code} · {labStatusMeta.label}
            </Badge>
          </div>
          <p className="mt-1 text-xs text-muted-foreground">
            {me.tenant.name} ({me.tenant.code}) · Vai trò:{" "}
            <strong className="font-semibold text-foreground">
              {roleMeta.label}
            </strong>{" "}
            ({me.account_tier})
          </p>
        </div>

        <div className="flex items-center gap-2 text-xs text-muted-foreground">
          {isViewer ? (
            <Badge variant="warning">Chế độ Chỉ xem (VIEWER)</Badge>
          ) : null}
          <Badge variant={me.user.totp_enabled ? "success" : "secondary"}>
            <KeyRound className="size-3" aria-hidden="true" />
            <span>{me.user.totp_enabled ? "2FA đã bật" : "2FA chưa bật"}</span>
          </Badge>
        </div>
      </div>

      {showExpiryWarning ? (
        <Alert variant="warning">
          <AlertTriangle aria-hidden="true" />
          <AlertTitle>Cảnh báo sắp hết hạn gói thuê bao Lab</AlertTitle>
          <AlertDescription>
            Gói <strong className="font-mono">{me.tenant.plan_code}</strong>{" "}
            {daysLeft !== null && daysLeft <= 0 ? (
              <strong className="font-semibold text-destructive">
                đã hết hạn
              </strong>
            ) : (
              <>
                còn{" "}
                <strong className="font-mono tabular-nums">
                  {daysLeft} ngày
                </strong>{" "}
                hiệu lực
              </>
            )}
            . Vui lòng liên hệ Quản trị Hệ thống để gia hạn trước khi Lab chuyển
            sang trạng thái tạm ngưng (LAB-05).
          </AlertDescription>
        </Alert>
      ) : null}

      {/* 4 Compact KPI cards */}
      <section
        aria-label="Chỉ số nền tảng Giai đoạn 1"
        className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4"
      >
        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Đơn vị hiện tại</CardDescription>
            <CardTitle className="flex items-baseline justify-between gap-2 text-base">
              <span className="truncate font-mono text-primary">
                {me.tenant.code}
              </span>
              <Badge variant="outline" className="font-mono text-[10px]">
                {me.tenant.plan_code}
              </Badge>
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            <span className="tabular-nums font-semibold text-foreground">
              {me.tenant.enabled_modules.length}
            </span>{" "}
            phân hệ được kích hoạt
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Phân quyền 2 lớp</CardDescription>
            <CardTitle className="flex items-baseline justify-between gap-2 text-base">
              <span>{roleMeta.short}</span>
              <span className="font-mono text-xs tabular-nums text-primary">
                {me.role === "SUPER_ADMIN" || me.role === "LAB_ADMIN"
                  ? "7/7 cờ"
                  : `${me.permission_flags.length}/7 cờ`}
              </span>
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {isViewer
              ? "Khóa chỉ đọc tuyệt đối (UI + API 403)"
              : `${me.scoped_permissions.iso2429_chapters.length} ngăn 2429 · ${me.scoped_permissions.knowledge_mods.length} mục Tri thức`}
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>An ninh phiên & Dữ liệu</CardDescription>
            <CardTitle className="flex items-center justify-between gap-2 text-base">
              <span className="flex items-center gap-1.5">
                <Lock className="size-4 text-primary" aria-hidden="true" />
                <span className="tabular-nums">Auto-Lock {autoLockMinutes}p</span>
              </span>
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            Zero-PII · RLS 43 bảng · Audit Hash Chain
          </CardContent>
        </Card>

        <Card>
          <CardHeader className="pb-2">
            <CardDescription>Máy chủ API & Cơ sở dữ liệu</CardDescription>
            <CardTitle className="flex items-center justify-between gap-2 text-base">
              <span className="flex items-center gap-1.5">
                {healthQuery.data?.status === "ok" ? (
                  <CheckCircle2
                    className="size-4 text-success"
                    aria-hidden="true"
                  />
                ) : (
                  <Clock className="size-4 text-warning" aria-hidden="true" />
                )}
                <span>
                  {healthQuery.data?.status === "ok"
                    ? "Trực tuyến"
                    : healthQuery.isError
                      ? "Mất kết nối"
                      : "Đang kiểm tra"}
                </span>
              </span>
              {healthQuery.data?.database ? (
                <span className="font-mono text-xs tabular-nums text-muted-foreground">
                  {healthQuery.data.database.latency_ms} ms
                </span>
              ) : null}
            </CardTitle>
          </CardHeader>
          <CardContent className="text-xs text-muted-foreground">
            {healthQuery.data?.service ?? "vietqora-api"} ·{" "}
            {healthQuery.data?.version ?? "v3.0-RS"}
          </CardContent>
        </Card>
      </section>

      {/* Role-adaptive module shortcuts */}
      <section aria-label="Lối tắt phân hệ theo vai trò" className="space-y-2.5">
        <h2 className="text-sm font-semibold text-foreground">
          Phân hệ khả dụng cho tài khoản
        </h2>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2 xl:grid-cols-3">
          {shortcuts.map((item) => {
            const Icon = item.icon;
            return (
              <Card key={item.to} className="flex flex-col justify-between">
                <CardHeader>
                  <div className="flex items-center justify-between gap-2">
                    <div className="flex h-8 w-8 items-center justify-center rounded-md border border-border bg-background text-primary">
                      <Icon className="size-4" aria-hidden="true" />
                    </div>
                    <div className="flex items-center gap-1.5">
                      <span className="font-mono text-[10px] text-muted-foreground">
                        {item.code}
                      </span>
                      <Badge variant={item.variant}>{item.status}</Badge>
                    </div>
                  </div>
                  <CardTitle className="pt-2">{item.title}</CardTitle>
                  <CardDescription>{item.description}</CardDescription>
                </CardHeader>
                <CardContent>
                  <Button asChild variant="outline" size="sm" className="w-full">
                    <Link to={item.to}>
                      <span>Mở phân hệ</span>
                      <ArrowRight className="size-3.5" aria-hidden="true" />
                    </Link>
                  </Button>
                </CardContent>
              </Card>
            );
          })}
        </div>
      </section>

      {/* Permission summary table (read-only transparency) */}
      <Card>
        <CardHeader className="border-b border-border bg-background/60">
          <CardTitle>Tóm tắt Cờ quyền nhạy cảm (Lớp 2) của phiên hiện tại</CardTitle>
          <CardDescription>
            Đồng bộ trực tiếp từ <code className="font-mono">GET /api/v1/me</code>{" "}
            và được cưỡng chế đồng thời ở Frontend, Axum Middleware và PostgreSQL RLS.
          </CardDescription>
        </CardHeader>
        <CardContent className="p-0">
          <div
            className="clinical-table-wrap rounded-none border-0"
            role="region"
            tabIndex={0}
            aria-label="Bảng tóm tắt 7 cờ quyền nhạy cảm của phiên hiện tại"
          >
            <table className="clinical-table">
              <thead>
                <tr>
                  <th>Mã cờ quyền</th>
                  <th>Mô tả nghiệp vụ</th>
                  <th className="num-col">Trạng thái</th>
                </tr>
              </thead>
              <tbody>
                {PERMISSION_FLAG_METADATA.map((flag) => {
                  const granted =
                    !isViewer &&
                    (me.role === "SUPER_ADMIN" ||
                      me.role === "LAB_ADMIN" ||
                      me.permission_flags.includes(flag.code));
                  return (
                    <tr key={flag.code}>
                      <td className="font-mono text-xs text-foreground">
                        {flag.code}
                      </td>
                      <td className="text-xs text-muted-foreground">
                        <span className="font-medium text-foreground">
                          {flag.label}
                        </span>
                        {" — "}
                        {flag.description}
                      </td>
                      <td className="num-col">
                        <Badge variant={granted ? "success" : "secondary"}>
                          {granted ? "Được cấp" : "Không cấp"}
                        </Badge>
                      </td>
                    </tr>
                  );
                })}
              </tbody>
            </table>
          </div>
        </CardContent>
      </Card>
    </div>
  );
}
