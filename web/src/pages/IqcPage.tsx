import * as React from "react";
import { Link, useSearchParams } from "react-router-dom";
import {
  Activity,
  ArrowRight,
  Building2,
  ClipboardCheck,
  Download,
  Eye,
  FlaskConical,
  Loader2,
  ShieldAlert,
  TrendingUp,
} from "lucide-react";

import {
  IqcEntryTab,
  type IqcSharedSelection,
} from "@/components/mod003_iqc/IqcEntryTab";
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
import { isSimplifiedRole } from "@/lib/navigation";
import { cn } from "@/lib/utils";
import { ErrorBoundary } from "@/components/ui/error-boundary";

// Tách chunk lazy-load cho Tab 2, Tab 3, Tab 4, Tab 5 và toàn bộ thư viện ECharts
const IqcChartTab = React.lazy(() =>
  import("@/components/mod003_iqc/IqcChartTab").then((m) => ({
    default: m.IqcChartTab,
  })),
);
const IqcAnalyticsTab = React.lazy(() =>
  import("@/components/mod003_iqc/IqcAnalyticsTab").then((m) => ({
    default: m.IqcAnalyticsTab,
  })),
);
const IqcScheduleLockTab = React.lazy(() =>
  import("@/components/mod003_iqc/IqcScheduleLockTab").then((m) => ({
    default: m.IqcScheduleLockTab,
  })),
);
const IqcQualitativeTab = React.lazy(() =>
  import("@/components/mod003_iqc/IqcQualitativeTab").then((m) => ({
    default: m.IqcQualitativeTab,
  })),
);
const IqcExportDialog = React.lazy(() =>
  import("@/components/mod003_iqc/IqcExportDialog").then((m) => ({
    default: m.IqcExportDialog,
  })),
);

type IqcTabKey = "entry" | "charts" | "analytics" | "hardlock" | "qualitative";

const IQC_TAB_ORDER: readonly IqcTabKey[] = [
  "entry",
  "charts",
  "analytics",
  "hardlock",
  "qualitative",
];

const IQC_TABS: Record<
  IqcTabKey,
  { label: string; Icon: React.ComponentType<{ className?: string }> }
> = {
  entry: { label: "Nhập liệu IQC (1–3 mức)", Icon: ClipboardCheck },
  charts: { label: "Biểu đồ Levey-Jennings & Step Chart", Icon: Activity },
  analytics: { label: "Six Sigma, CUSUM, Youden & Chốt sổ", Icon: TrendingUp },
  hardlock: { label: "Lịch chạy IQC & Hard-Lock", Icon: ShieldAlert },
  qualitative: { label: "Định tính & Tách chiết", Icon: FlaskConical },
};

function parseIqcTab(raw: string | null): IqcTabKey {
  if (
    raw === "charts" ||
    raw === "analytics" ||
    raw === "hardlock" ||
    raw === "qualitative"
  ) {
    return raw;
  }
  return "entry";
}

function LazyTabLoadingFallback({ label }: { label: string }) {
  return (
    <div
      className="flex min-h-[280px] items-center justify-center gap-2.5 rounded-md border border-border bg-card text-sm text-muted-foreground"
      role="status"
      aria-live="polite"
    >
      <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
      <span>{label}</span>
    </div>
  );
}

function LazyTabErrorFallback({ label }: { label: string }) {
  return (
    <div
      className="flex min-h-[280px] items-center justify-center rounded-md border border-destructive/40 bg-destructive/5 px-4 text-center text-sm text-destructive"
      role="alert"
    >
      <span>{label}. Vui lòng tải lại trang hoặc chọn phân khu khác.</span>
    </div>
  );
}

export function IqcPage() {
  const { me, isViewer, isSuperAdmin, canWrite, hasFlag } = useAuth();
  const [searchParams, setSearchParams] = useSearchParams();
  const [sharedSelection, setSharedSelection] =
    React.useState<IqcSharedSelection | null>(null);
  const [exportDialogOpen, setExportDialogOpen] = React.useState<boolean>(false);
  const [exportDialogMounted, setExportDialogMounted] = React.useState<boolean>(false);

  const tabListRef = React.useRef<HTMLDivElement>(null);
  const tabRefs = React.useRef<Record<IqcTabKey, HTMLButtonElement | null>>({
    entry: null,
    charts: null,
    analytics: null,
    hardlock: null,
    qualitative: null,
  });

  const simplified = isSimplifiedRole(me?.role);
  const isLabActive = me?.tenant.status === "ACTIVE";
  const canWriteInLab = canWrite && isLabActive && !isViewer;
  const canManageIqc =
    canWriteInLab &&
    (isSuperAdmin ||
      me?.role === "LAB_ADMIN" ||
      me?.role === "QA" ||
      me?.role === "TRUONG_KHOA");
  const canReopenLockedPeriod =
    canManageIqc && hasFlag("REOPEN_LOCKED_PERIOD");
  const canEmergencyUnlockHardlock =
    canManageIqc && hasFlag("EMERGENCY_UNLOCK_HARDLOCK");
  const enabledMods = me?.tenant.enabled_modules ?? [];
  const hasCapaModule = enabledMods.some(
    (m) => m.toUpperCase() === "MOD-011" || m.toUpperCase() === "MOD-012",
  );
  const hasEquipmentModule = enabledMods.some(
    (m) => m.toUpperCase() === "MOD-014",
  );

  const visibleTabs = IQC_TAB_ORDER;
  const rawTabParam = searchParams.get("tab");
  const activeTab = parseIqcTab(rawTabParam);

  // Tự cuộn riêng thanh tab khi tab chọn nằm ngoài vùng nhìn (không cuộn cả trang)
  React.useEffect(() => {
    const tab = tabRefs.current[activeTab];
    const list = tabListRef.current;
    if (!tab || !list || list.scrollWidth <= list.clientWidth) return;
    const listRect = list.getBoundingClientRect();
    const tabRect = tab.getBoundingClientRect();
    const left = tabRect.left - listRect.left - list.clientLeft;
    const right = tabRect.right - listRect.left - list.clientLeft - list.clientWidth;
    list.scrollBy({ left: Math.min(0, left) + Math.max(0, right) });
  }, [activeTab]);

  const handleSelectTab = (next: IqcTabKey) => {
    const nextParams = new URLSearchParams();
    nextParams.set("tab", next);
    setSearchParams(nextParams, { replace: true });
  };

  // Selection by activation: phím mũi tên / Home / End di chuyển focus, Enter / Space kích hoạt
  const handleTabKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (
      e.key !== "ArrowLeft" &&
      e.key !== "ArrowRight" &&
      e.key !== "Home" &&
      e.key !== "End"
    ) {
      return;
    }
    e.preventDefault();
    const idx = visibleTabs.findIndex((t) => tabRefs.current[t] === e.target);
    const currentIdx = idx === -1 ? visibleTabs.indexOf(activeTab) : idx;
    const nextIdx =
      e.key === "Home"
        ? 0
        : e.key === "End"
          ? visibleTabs.length - 1
          : e.key === "ArrowRight"
            ? (currentIdx + 1) % visibleTabs.length
            : (currentIdx - 1 + visibleTabs.length) % visibleTabs.length;
    tabRefs.current[visibleTabs[nextIdx]]?.focus();
  };

  const handleOpenChartsFromEntry = (selection: IqcSharedSelection) => {
    setSharedSelection(selection);
    handleSelectTab("charts");
  };

  // Super Admin cần chọn 1 Lab qua Super Lab Switcher trước khi xem/nhập IQC
  if (isSuperAdmin && !me?.super_context) {
    return (
      <div className="mx-auto max-w-xl py-8">
        <Card>
          <CardHeader>
            <CardTitle className="flex items-center gap-2 text-base">
              <Building2 className="size-4 text-super" aria-hidden="true" />
              Cần chọn Phòng Xét nghiệm (Super Lab Switcher)
            </CardTitle>
            <CardDescription>
              Tài khoản Quản trị Toàn hệ thống phải chuyển vào ngữ cảnh một Lab cụ thể
              để vận hành Nội kiểm IQC theo cơ chế cô lập RLS.
            </CardDescription>
          </CardHeader>
          <CardContent>
            <Button asChild size="sm">
              <Link to="/super/labs">
                Mở danh sách Phòng Xét nghiệm
                <ArrowRight className="size-4" aria-hidden="true" />
              </Link>
            </Button>
          </CardContent>
        </Card>
      </div>
    );
  }

  return (
    <div className="min-w-0 space-y-4">
      {/* Header chuẩn Clinical Compact & thanh 5 sub-tab nằm gọn trên 1 hàng */}
      <div className="min-w-0 space-y-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="flex flex-wrap items-center gap-2">
            <h1 className="text-lg font-bold tracking-tight text-foreground">
              Nội kiểm IQC
            </h1>
            {!simplified ? <Badge variant="outline">MOD-003</Badge> : null}
            {isViewer ? (
              <Badge variant="secondary">
                <Eye className="size-3" aria-hidden="true" />
                Chỉ xem
              </Badge>
            ) : null}
          </div>
          {!isViewer && (
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => {
                setExportDialogMounted(true);
                setExportDialogOpen(true);
              }}
            >
              <Download className="size-3.5" aria-hidden="true" />
              <span>Xuất biểu mẫu</span>
            </Button>
          )}
        </div>

        <div
          ref={tabListRef}
          className="tablist-scroll-fade flex w-full min-w-0 gap-1 overflow-x-auto rounded-lg border border-border bg-card p-1"
          role="tablist"
          aria-label="Các phân khu vận hành Nội kiểm IQC"
          onKeyDown={handleTabKeyDown}
        >
          {visibleTabs.map((tab) => {
            const { label, Icon } = IQC_TABS[tab];
            const displayLabel =
              tab === "entry" && isViewer
                ? "Tra cứu mục tiêu & lịch sử IQC"
                : label;
            const isSelected = activeTab === tab;
            return (
              <button
                key={tab}
                ref={(el) => {
                  tabRefs.current[tab] = el;
                }}
                id={`tab-iqc-${tab}`}
                type="button"
                role="tab"
                tabIndex={isSelected ? 0 : -1}
                aria-selected={isSelected}
                onClick={() => handleSelectTab(tab)}
                className={cn(
                  "relative inline-flex flex-1 shrink-0 basis-[max-content] items-center justify-center gap-1.5 rounded-md px-2.5 py-2 text-xs font-semibold whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring sm:px-3 sm:text-[13px]",
                  "text-muted-foreground hover:bg-muted hover:text-foreground",
                  "aria-selected:bg-primary aria-selected:text-primary-foreground aria-selected:after:absolute aria-selected:after:inset-x-2 aria-selected:after:bottom-1 aria-selected:after:border-b-2 aria-selected:after:border-primary-foreground",
                )}
              >
                <Icon className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
                <span>{displayLabel}</span>
              </button>
            );
          })}
        </div>
      </div>

      {/* Tab 1: Nhập liệu IQC (1–3 mức) */}
      {activeTab === "entry" ? (
        <div
          id="panel-iqc-entry"
          role="tabpanel"
          aria-labelledby="tab-iqc-entry"
          className="min-w-0"
        >
          <IqcEntryTab
            isViewer={isViewer}
            canWrite={canWriteInLab}
            canManageIqc={canManageIqc}
            hasCapaModule={hasCapaModule}
            onOpenCharts={handleOpenChartsFromEntry}
          />
        </div>
      ) : null}

      {/* Tab 2: Biểu đồ Levey-Jennings & Step Chart (lazy-loaded chunk) */}
      {activeTab === "charts" ? (
        <div
          id="panel-iqc-charts"
          role="tabpanel"
          aria-labelledby="tab-iqc-charts"
          className="min-w-0"
        >
          <ErrorBoundary
            fallback={
              <LazyTabErrorFallback label="Không thể tải biểu đồ nội kiểm" />
            }
          >
            <React.Suspense
              fallback={
                <LazyTabLoadingFallback label="Đang tải phân hệ biểu đồ nội kiểm…" />
              }
            >
              <IqcChartTab
                isViewer={isViewer}
                canWrite={canWriteInLab}
                canManageIqc={canManageIqc}
                hasCapaModule={hasCapaModule}
                simplified={simplified}
                initialSelection={sharedSelection}
              />
            </React.Suspense>
          </ErrorBoundary>
        </div>
      ) : null}

      {/* Tab 3: Six Sigma, CUSUM, Youden, OPSpecs & Chốt sổ tháng (lazy-loaded chunk) */}
      {activeTab === "analytics" ? (
        <div
          id="panel-iqc-analytics"
          role="tabpanel"
          aria-labelledby="tab-iqc-analytics"
          className="min-w-0"
        >
          <ErrorBoundary
            fallback={
              <LazyTabErrorFallback label="Không thể tải thống kê Six Sigma" />
            }
          >
            <React.Suspense
              fallback={
                <LazyTabLoadingFallback label="Đang tải thống kê Six Sigma & Chốt sổ tháng…" />
              }
            >
              <IqcAnalyticsTab
                isViewer={isViewer}
                canManageIqc={canManageIqc}
                canReopenLockedPeriod={canReopenLockedPeriod}
                simplified={simplified}
                initialSelection={sharedSelection}
              />
            </React.Suspense>
          </ErrorBoundary>
        </div>
      ) : null}

      {/* Tab 4: Lịch chạy IQC & Hard-Lock (lazy-loaded chunk) */}
      {activeTab === "hardlock" ? (
        <div
          id="panel-iqc-hardlock"
          role="tabpanel"
          aria-labelledby="tab-iqc-hardlock"
          className="min-w-0"
        >
          <ErrorBoundary
            fallback={
              <LazyTabErrorFallback label="Không thể tải lịch IQC & Hard-Lock" />
            }
          >
            <React.Suspense
              fallback={
                <LazyTabLoadingFallback label="Đang tải lịch chạy IQC & Hard-Lock…" />
              }
            >
              <IqcScheduleLockTab
                isViewer={isViewer}
                canManageIqc={canManageIqc}
                canEmergencyUnlockHardlock={canEmergencyUnlockHardlock}
                hasCapaModule={hasCapaModule}
              />
            </React.Suspense>
          </ErrorBoundary>
        </div>
      ) : null}

      {/* Tab 5: IQC Định tính (Vạch C/T) & Tách chiết mẫu nội kiểm (lazy-loaded chunk) */}
      {activeTab === "qualitative" ? (
        <div
          id="panel-iqc-qualitative"
          role="tabpanel"
          aria-labelledby="tab-iqc-qualitative"
          className="min-w-0"
        >
          <ErrorBoundary
            fallback={
              <LazyTabErrorFallback label="Không thể tải IQC Định tính & Tách chiết" />
            }
          >
            <React.Suspense
              fallback={
                <LazyTabLoadingFallback label="Đang tải IQC Định tính & Tách chiết mẫu…" />
              }
            >
              <IqcQualitativeTab
                isViewer={isViewer}
                canWrite={canWriteInLab}
                canManageIqc={canManageIqc}
                hasCapaModule={hasCapaModule}
                hasEquipmentModule={hasEquipmentModule}
              />
            </React.Suspense>
          </ErrorBoundary>
        </div>
      ) : null}
      {exportDialogMounted ? (
        <ErrorBoundary fallback={<div className="p-4 text-center text-muted-foreground">Không thể tải hộp thoại xuất</div>}>
          <React.Suspense fallback={null}>
            <IqcExportDialog
              open={exportDialogOpen}
              onClose={() => setExportDialogOpen(false)}
              initialEquipmentId={sharedSelection?.equipmentId}
              hasEquipmentModule={hasEquipmentModule}
            />
          </React.Suspense>
        </ErrorBoundary>
      ) : null}
    </div>
  );
}
