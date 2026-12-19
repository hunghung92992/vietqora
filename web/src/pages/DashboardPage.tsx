import { Link } from "react-router-dom";
import { useQuery } from "@tanstack/react-query";
import {
  Activity,
  AlertTriangle,
  ArrowRight,
  Building2,
  CalendarClock,
  CheckCircle2,
  Clock,
  Cpu,
  Eye,
  FlaskConical,
  KeyRound,
  Layers,
  Loader2,
  Lock,
  Package,
  PackageOpen,
  Settings2,
  ShieldAlert,
  ShieldCheck,
  Wrench,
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
import { ApiError, apiClient } from "@/lib/api";
import {
  canAccessAuditLogs,
  canAccessSuperLabs,
  canAccessSystemAdmin,
  isSimplifiedRole,
} from "@/lib/navigation";
import {
  LAB_STATUS_META,
  type MeResponse,
  PERMISSION_FLAG_METADATA,
  ROLE_METADATA,
} from "@/lib/types";
import { cn } from "@/lib/utils";

function daysUntil(isoDate: string | null): number | null {
  if (!isoDate) return null;
  const target = Date.parse(isoDate);
  if (Number.isNaN(target)) return null;
  return Math.ceil((target - Date.now()) / (1000 * 60 * 60 * 24));
}

function resolveOrgHeaderSubtitle(me: MeResponse): string {
  const orgName = (
    me.tenant.organization_name ??
    me.tenant.settings_json?.hospital_name ??
    ""
  ).trim();
  if (orgName && me.tenant.name && orgName !== me.tenant.name) {
    return `${orgName} · ${me.tenant.name}`;
  }
  return orgName || me.tenant.name;
}

function getQueryErrorDetail(err: unknown, fallback: string): string {
  if (err instanceof ApiError) return err.detail;
  if (err instanceof Error && err.message) return err.message;
  return fallback;
}

interface LabReadSummaryData {
  invSummary: ReturnType<typeof useLabOperationalQueries>["invSummary"];
  equipmentSummary: ReturnType<typeof useLabOperationalQueries>["equipmentSummary"];
  capaSummary: ReturnType<typeof useLabOperationalQueries>["capaSummary"];
  hasMod011: boolean;
  activeTestsCount: number;
  qcLotsCount: number;
  qcLotsAlertCount: number;
  isLoading: boolean;
  errorMessage: string | null;
}

function useLabOperationalQueries(me: MeResponse | null, enabled: boolean) {
  const mods = me?.tenant.enabled_modules ?? [];
  const hasMod014 = enabled && (mods.length === 0 || mods.includes("MOD-014"));
  const hasMod003 =
    enabled &&
    (mods.length === 0 ||
      mods.includes("MOD-003") ||
      mods.includes("MOD-003-CAT"));
  const hasMod011 =
    enabled &&
    (mods.length === 0 || mods.includes("MOD-011") || mods.includes("MOD-012"));

  const invSummaryQuery = useQuery({
    queryKey: ["dashboard", "inventory-summary"],
    queryFn: () => apiClient.getInventorySummary(),
    enabled: hasMod014,
  });

  const equipmentQuery = useQuery({
    queryKey: ["dashboard", "equipment-summary"],
    queryFn: () => apiClient.listEquipment({}),
    enabled: hasMod014,
  });

  const testsQuery = useQuery({
    queryKey: ["dashboard", "tests-active"],
    queryFn: () => apiClient.listTestCatalogs({ is_active: true }),
    enabled: hasMod003,
  });

  const qcLotsQuery = useQuery({
    queryKey: ["dashboard", "qc-lots"],
    queryFn: () => apiClient.listQcLots({ is_active: true }),
    enabled: hasMod003,
  });

  const capaSummaryQuery = useQuery({
    queryKey: ["dashboard", "capa-summary"],
    queryFn: () => apiClient.getCapaSummary(),
    enabled: hasMod011,
  });

  const firstError =
    invSummaryQuery.error ||
    equipmentQuery.error ||
    testsQuery.error ||
    qcLotsQuery.error ||
    capaSummaryQuery.error;

  const qcLots = qcLotsQuery.data ?? [];
  const qcLotsAlertCount = qcLots.filter(
    (l) => l.expiry_status === "EXPIRING_SOON" || l.expiry_status === "EXPIRED",
  ).length;

  return {
    invSummary: invSummaryQuery.data,
    equipmentSummary: equipmentQuery.data?.summary,
    capaSummary: capaSummaryQuery.data,
    hasMod011,
    activeTestsCount: testsQuery.data?.length ?? 0,
    qcLotsCount: qcLots.length,
    qcLotsAlertCount,
    isLoading:
      invSummaryQuery.isLoading ||
      equipmentQuery.isLoading ||
      testsQuery.isLoading ||
      qcLotsQuery.isLoading ||
      capaSummaryQuery.isLoading,
    errorMessage: firstError
      ? getQueryErrorDetail(firstError, "Không thể tải đầy đủ dữ liệu tổng quan.")
      : null,
  };
}

function LabStaffDashboard({
  me,
  data,
}: {
  me: MeResponse;
  data: LabReadSummaryData;
}) {
  const expiryCount =
    (data.invSummary?.expiring_soon_lots ?? 0) +
    (data.invSummary?.expired_lots ?? 0);
  const lowStockCount = data.invSummary?.low_stock_items ?? 0;
  const equipIssueCount =
    (data.equipmentSummary?.maintenance ?? 0) +
    (data.equipmentSummary?.broken ?? 0);
  const calibCount =
    (data.equipmentSummary?.calibration_due_soon ?? 0) +
    (data.equipmentSummary?.calibration_overdue ?? 0);
  const capaOpenCount = data.capaSummary?.total_open ?? 0;
  const capaOverdueCount = data.capaSummary?.overdue_count ?? 0;

  const totalAlerts =
    expiryCount + lowStockCount + equipIssueCount + calibCount + capaOpenCount;

  const expiryTarget =
    (data.invSummary?.expired_lots ?? 0) > 0
      ? "/equipment-inventory?tab=inventory&sub=lots&expiry=EXPIRED"
      : (data.invSummary?.expiring_soon_lots ?? 0) > 0
        ? "/equipment-inventory?tab=inventory&sub=lots&expiry=EXPIRING_SOON"
        : "/equipment-inventory?tab=inventory&sub=lots";

  const equipIssueTarget =
    (data.equipmentSummary?.broken ?? 0) > 0
      ? "/equipment-inventory?tab=equipment&status=BROKEN"
      : (data.equipmentSummary?.maintenance ?? 0) > 0
        ? "/equipment-inventory?tab=equipment&status=MAINTENANCE"
        : "/equipment-inventory?tab=equipment";

  const quickActions = [
    ...(data.hasMod011
      ? [
          {
            to: "/capa?action=new",
            title: "Báo sự cố / SKPH",
            description:
              "Ghi nhận nhanh sự cố trong ca trực để QA điều tra nguyên nhân và khắc phục kịp thời.",
            cta: "Mở phiếu báo sự cố",
            icon: ShieldAlert,
            accentClass: "bg-destructive/10 text-destructive border-destructive/20",
          },
        ]
      : []),
    {
      to: "/equipment-inventory?tab=inventory&sub=lots",
      title: "Xuất kho / Mở nắp hóa chất",
      description:
        "Theo dõi hạn sử dụng, xuất hóa chất theo FEFO và ghi nhận mở nắp lọ trong ca.",
      cta: "Mở kho hóa chất",
      icon: PackageOpen,
      accentClass: "bg-primary/10 text-primary border-primary/20",
    },
    {
      to: "/equipment-inventory?tab=equipment",
      title: "Thiết bị & Nhật ký vận hành",
      description:
        "Kiểm tra tình trạng máy xét nghiệm, lịch hiệu chuẩn và ghi nhật ký bảo trì / sự cố.",
      cta: "Mở danh sách thiết bị",
      icon: Wrench,
      accentClass: "bg-primary/10 text-primary border-primary/20",
    },
    {
      to: "/catalogs",
      title: "Tra cứu Xét nghiệm & Lô QC",
      description:
        "Xem nhanh danh mục xét nghiệm, lô vật liệu QC và mốc Mean / SD đang áp dụng.",
      cta: "Mở danh mục XN & QC",
      icon: FlaskConical,
      accentClass: "bg-primary/10 text-primary border-primary/20",
    },
  ];

  const shiftAlerts = [
    ...(data.hasMod011
      ? [
          {
            id: "capa-open",
            to: capaOverdueCount > 0 ? "/capa?overdue=true" : "/capa",
            label: "Phiếu Sự cố / SKPH (CAPA) đang mở",
            detail: `${capaOpenCount} đang mở · ${capaOverdueCount} quá hạn · ${data.capaSummary?.waiting_verification ?? 0} chờ đánh giá`,
            count: capaOpenCount,
            variant:
              capaOverdueCount > 0
                ? ("destructive" as const)
                : capaOpenCount > 0
                  ? ("warning" as const)
                  : ("success" as const),
            icon: ShieldAlert,
          },
        ]
      : []),
    {
      id: "expiry",
      to: expiryTarget,
      label: "Lô hóa chất cận HSD / hết hạn",
      detail: `${data.invSummary?.expiring_soon_lots ?? 0} cận HSD · ${data.invSummary?.expired_lots ?? 0} hết hạn`,
      count: expiryCount,
      variant:
        (data.invSummary?.expired_lots ?? 0) > 0
          ? ("destructive" as const)
          : expiryCount > 0
            ? ("warning" as const)
            : ("success" as const),
      icon: AlertTriangle,
    },
    {
      id: "low-stock",
      to: "/equipment-inventory?tab=inventory&sub=lots",
      label: "Mặt hàng dưới ngưỡng tồn tối thiểu",
      detail: `${data.invSummary?.total_active_lots ?? 0} lô đang còn tồn trong kho`,
      count: lowStockCount,
      variant: lowStockCount > 0 ? ("warning" as const) : ("success" as const),
      icon: Package,
    },
    {
      id: "equip-issue",
      to: equipIssueTarget,
      label: "Thiết bị đang bảo trì / sự cố",
      detail: `${data.equipmentSummary?.maintenance ?? 0} bảo trì · ${data.equipmentSummary?.broken ?? 0} sự cố`,
      count: equipIssueCount,
      variant:
        (data.equipmentSummary?.broken ?? 0) > 0
          ? ("destructive" as const)
          : equipIssueCount > 0
            ? ("warning" as const)
            : ("success" as const),
      icon: Cpu,
    },
    {
      id: "calib",
      to: "/equipment-inventory?tab=equipment",
      label: "Thiết bị đến hạn hiệu chuẩn (≤ 30 ngày) / quá hạn",
      detail: `${data.equipmentSummary?.calibration_due_soon ?? 0} sắp đến hạn · ${data.equipmentSummary?.calibration_overdue ?? 0} quá hạn`,
      count: calibCount,
      variant:
        (data.equipmentSummary?.calibration_overdue ?? 0) > 0
          ? ("destructive" as const)
          : calibCount > 0
            ? ("warning" as const)
            : ("success" as const),
      icon: CalendarClock,
    },
  ];

  return (
    <div className="space-y-5">
      {/* Đầu trang gọn cho KTV — không mã kỹ thuật IT */}
      <div className="flex flex-col gap-1 border-b border-border pb-3.5 sm:flex-row sm:items-end sm:justify-between">
        <div>
          <h1 className="text-lg font-bold tracking-tight text-foreground">
            Bảng việc trong ca trực
          </h1>
          <p className="mt-0.5 text-xs text-muted-foreground">
            {resolveOrgHeaderSubtitle(me)} · Kỹ thuật viên
          </p>
        </div>
        <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground tabular-nums">
          <span>
            <strong className="font-semibold text-foreground">
              {data.equipmentSummary?.active ?? 0}
            </strong>{" "}
            thiết bị sẵn sàng
          </span>
          <span aria-hidden="true">·</span>
          <span>
            <strong className="font-semibold text-foreground">
              {data.activeTestsCount}
            </strong>{" "}
            xét nghiệm
          </span>
          <span aria-hidden="true">·</span>
          <span>
            <strong className="font-semibold text-foreground">
              {data.qcLotsCount}
            </strong>{" "}
            lô QC
          </span>
        </div>
      </div>

      {data.errorMessage ? (
        <Alert variant="destructive">
          <AlertTriangle aria-hidden="true" />
          <AlertDescription>{data.errorMessage}</AlertDescription>
        </Alert>
      ) : null}
      <div className="sr-only" role="status" aria-live="polite">
        {data.isLoading ? "Đang cập nhật dữ liệu trong ca trực…" : ""}
      </div>

      {/* 4 Nút tác vụ lớn hằng ngày của KTV */}
      <section aria-label="Thao tác nhanh trong ca trực" className="space-y-2.5">
        <h2 className="text-sm font-semibold text-foreground">
          Thao tác nhanh hằng ngày
        </h2>
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
          {quickActions.map((action) => {
            const Icon = action.icon;
            return (
              <Link
                key={action.to}
                to={action.to}
                className="group flex flex-col justify-between rounded-lg border border-border bg-card p-4 transition-colors hover:border-primary/50 hover:bg-accent/30 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              >
                <div className="space-y-2.5">
                  <div
                    className={cn(
                      "flex h-10 w-10 items-center justify-center rounded-md border",
                      action.accentClass,
                    )}
                  >
                    <Icon className="size-5" aria-hidden="true" />
                  </div>
                  <div>
                    <h3 className="text-sm font-semibold text-foreground group-hover:text-primary">
                      {action.title}
                    </h3>
                    <p className="mt-1 text-xs leading-relaxed text-muted-foreground">
                      {action.description}
                    </p>
                  </div>
                </div>
                <div className="mt-4 inline-flex items-center gap-1.5 text-xs font-semibold text-primary">
                  <span>{action.cta}</span>
                  <ArrowRight
                    className="size-3.5 transition-transform group-hover:translate-x-0.5"
                    aria-hidden="true"
                  />
                </div>
              </Link>
            );
          })}
        </div>
      </section>

      {/* Cảnh báo cần lưu ý trong ca từ dữ liệu thật */}
      <section aria-label="Cảnh báo cần lưu ý trong ca">
        <Card>
          <CardHeader className="border-b border-border pb-3">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <div className="space-y-0.5">
                <CardTitle className="text-sm">Cảnh báo cần lưu ý trong ca</CardTitle>
                <CardDescription className="text-xs">
                  Tổng hợp trực tiếp từ tình trạng sự cố / SKPH, kho hóa chất và thiết bị của phòng xét nghiệm.
                </CardDescription>
              </div>
              {data.isLoading ? (
                <Badge variant="secondary">
                  <Loader2 className="size-3 animate-spin" aria-hidden="true" />
                  Đang cập nhật
                </Badge>
              ) : totalAlerts === 0 ? (
                <Badge variant="success">
                  <CheckCircle2 className="size-3" aria-hidden="true" />
                  Ca trực ổn định
                </Badge>
              ) : (
                <Badge variant="warning" className="tabular-nums">
                  {totalAlerts} mục cần chú ý
                </Badge>
              )}
            </div>
          </CardHeader>
          <CardContent className="p-0">
            <div className="divide-y divide-border">
              {shiftAlerts.map((item) => {
                const Icon = item.icon;
                return (
                  <Link
                    key={item.id}
                    to={item.to}
                    className="flex items-center justify-between gap-3 px-4 py-3 text-xs transition-colors hover:bg-muted/40 focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring"
                  >
                    <div className="flex min-w-0 items-center gap-3">
                      <Icon
                        className={cn(
                          "size-4 shrink-0",
                          item.variant === "destructive"
                            ? "text-destructive"
                            : item.variant === "warning"
                              ? "text-amber-700"
                              : "text-success",
                        )}
                        aria-hidden="true"
                      />
                      <div className="min-w-0">
                        <div className="font-medium text-foreground">
                          {item.label}
                        </div>
                        <div className="mt-0.5 text-[11px] text-muted-foreground tabular-nums">
                          {item.detail}
                        </div>
                      </div>
                    </div>
                    <div className="flex shrink-0 items-center gap-2">
                      <Badge variant={item.variant} className="tabular-nums">
                        {item.count}
                      </Badge>
                      <ArrowRight
                        className="size-3.5 text-muted-foreground"
                        aria-hidden="true"
                      />
                    </div>
                  </Link>
                );
              })}
            </div>
          </CardContent>
        </Card>
      </section>
    </div>
  );
}

function ViewerDashboard({
  me,
  data,
}: {
  me: MeResponse;
  data: LabReadSummaryData;
}) {
  const equipTotal = data.equipmentSummary?.total ?? 0;
  const equipActive = data.equipmentSummary?.active ?? 0;
  const equipMaintOrBroken =
    (data.equipmentSummary?.maintenance ?? 0) +
    (data.equipmentSummary?.broken ?? 0);
  const invActiveLots = data.invSummary?.total_active_lots ?? 0;
  const invExpiryAlerts =
    (data.invSummary?.expiring_soon_lots ?? 0) +
    (data.invSummary?.expired_lots ?? 0);
  const invLowStock = data.invSummary?.low_stock_items ?? 0;

  const cards = [
    {
      to: "/equipment-inventory?tab=equipment",
      label: "Thiết bị xét nghiệm",
      value: `${equipActive} / ${equipTotal}`,
      unit: "đang hoạt động",
      sub: `${equipMaintOrBroken} bảo trì / sự cố · ${(data.equipmentSummary?.calibration_due_soon ?? 0) + (data.equipmentSummary?.calibration_overdue ?? 0)} cần hiệu chuẩn`,
      cta: "Xem danh sách thiết bị",
      icon: Cpu,
    },
    {
      to: "/equipment-inventory?tab=inventory",
      label: "Tồn kho & Hạn sử dụng",
      value: String(invActiveLots),
      unit: "lô có tồn",
      sub: `${invExpiryAlerts} lô cận / hết HSD · ${invLowStock} dưới ngưỡng tồn`,
      cta: "Xem kho vật tư",
      icon: Package,
    },
    {
      to: "/catalogs?tab=tests",
      label: "Danh mục Xét nghiệm",
      value: String(data.activeTestsCount),
      unit: "xét nghiệm",
      sub: "Thông số đơn vị, kiểu kết quả và giới hạn TEa đang áp dụng",
      cta: "Tra cứu xét nghiệm",
      icon: FlaskConical,
    },
    {
      to: "/catalogs?tab=lots-chains",
      label: "Lô vật liệu QC",
      value: String(data.qcLotsCount),
      unit: "lô QC",
      sub:
        data.qcLotsAlertCount > 0
          ? `${data.qcLotsAlertCount} lô cận / hết hạn sử dụng`
          : "Tất cả lô QC còn hạn sử dụng",
      cta: "Tra cứu Lô QC",
      icon: Layers,
    },
    ...(data.hasMod011
      ? [
          {
            to: "/capa",
            label: "Sự cố & SKPH (CAPA)",
            value: String(data.capaSummary?.total_open ?? 0),
            unit: "đang mở",
            sub: `${data.capaSummary?.overdue_count ?? 0} quá hạn · ${data.capaSummary?.waiting_verification ?? 0} chờ đánh giá · ${data.capaSummary?.closed_this_month ?? 0} đóng trong tháng`,
            cta: "Tra cứu hồ sơ SKPH",
            icon: ShieldAlert,
          },
        ]
      : []),
  ];

  return (
    <div className="space-y-5">
      {/* Đầu trang gọn cho VIEWER — chỉ xem, không nhiễu IT */}
      <div className="flex flex-col gap-1 border-b border-border pb-3.5 sm:flex-row sm:items-center sm:justify-between">
        <div>
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-lg font-bold tracking-tight text-foreground">
              Bảng theo dõi tổng quan
            </h1>
            <Badge variant="secondary">
              <Eye className="size-3" aria-hidden="true" />
              Chỉ xem
            </Badge>
          </div>
          <p className="mt-0.5 text-xs text-muted-foreground">
            {resolveOrgHeaderSubtitle(me)}
          </p>
        </div>
        {data.isLoading ? (
          <span className="inline-flex items-center gap-1.5 text-xs text-muted-foreground">
            <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
            Đang tải chỉ số…
          </span>
        ) : null}
      </div>

      {data.errorMessage ? (
        <Alert variant="destructive">
          <AlertTriangle aria-hidden="true" />
          <AlertDescription>{data.errorMessage}</AlertDescription>
        </Alert>
      ) : null}
      <div className="sr-only" role="status" aria-live="polite">
        {data.isLoading ? "Đang tải các chỉ số tổng quan…" : ""}
      </div>

      {/* 5 Thẻ chỉ số đọc nhanh kèm lối tắt tra cứu */}
      <section
        aria-label="Chỉ số tổng quan phòng xét nghiệm"
        className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-3 xl:grid-cols-5"
      >
        {cards.map((card) => {
          const Icon = card.icon;
          return (
            <Card key={card.to} className="flex flex-col justify-between">
              <CardHeader className="pb-2">
                <div className="flex items-center justify-between gap-2">
                  <CardDescription className="text-xs font-medium">
                    {card.label}
                  </CardDescription>
                  <Icon
                    className="size-4 shrink-0 text-primary"
                    aria-hidden="true"
                  />
                </div>
                <CardTitle className="flex items-baseline gap-1.5 pt-1 text-2xl font-bold tabular-nums">
                  <span>{card.value}</span>
                  <span className="text-xs font-normal text-muted-foreground">
                    {card.unit}
                  </span>
                </CardTitle>
              </CardHeader>
              <CardContent className="space-y-3 pt-0">
                <p className="text-xs leading-relaxed text-muted-foreground tabular-nums">
                  {card.sub}
                </p>
                <Button
                  asChild
                  variant="outline"
                  size="sm"
                  className="w-full max-w-full justify-between whitespace-normal text-left text-xs"
                >
                  <Link to={card.to}>
                    <span>{card.cta}</span>
                    <ArrowRight className="size-3.5" aria-hidden="true" />
                  </Link>
                </Button>
              </CardContent>
            </Card>
          );
        })}
      </section>
    </div>
  );
}

export function DashboardPage() {
  const { me, isViewer, idleTimeoutSeconds } = useAuth();
  const simplified = isSimplifiedRole(me?.role);

  const healthQuery = useQuery({
    queryKey: ["rust-api-health"],
    queryFn: () => apiClient.getHealth(),
    retry: 0,
    enabled: Boolean(me) && !simplified,
  });

  const operationalData = useLabOperationalQueries(me, Boolean(me) && simplified);

  if (!me) return null;

  if (me.role === "LAB_STAFF") {
    return <LabStaffDashboard me={me} data={operationalData} />;
  }

  if (me.role === "VIEWER") {
    return <ViewerDashboard me={me} data={operationalData} />;
  }

  // Góc nhìn Quản trị đầy đủ: LAB_ADMIN / TRUONG_KHOA / QA / SUPER_ADMIN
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
            {`${me.scoped_permissions.iso2429_chapters.length} ngăn 2429 · ${me.scoped_permissions.knowledge_mods.length} mục Tri thức`}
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
            Zero-PII · RLS 71 bảng · Audit Hash Chain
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
              <caption className="sr-only">Bảy cờ quyền nhạy cảm và trạng thái cấp quyền của phiên hiện tại</caption>
              <thead>
                <tr>
                  <th scope="col">Mã cờ quyền</th>
                  <th scope="col">Mô tả nghiệp vụ</th>
                  <th scope="col" className="num-col">Trạng thái</th>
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
