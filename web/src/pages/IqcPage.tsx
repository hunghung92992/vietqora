import * as React from "react";
import { Link, useSearchParams } from "react-router-dom";
import {
  Activity,
  ArrowRight,
  BarChart3,
  Building2,
  ClipboardCheck,
  Clock,
  Eye,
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

// Tách chunk lazy-load cho Tab 2 và toàn bộ thư viện ECharts
const IqcChartTab = React.lazy(() =>
  import("@/components/mod003_iqc/IqcChartTab").then((m) => ({
    default: m.IqcChartTab,
  })),
);

type IqcTabKey = "entry" | "charts" | "analytics" | "hardlock";

const IQC_TAB_ORDER: readonly IqcTabKey[] = [
  "entry",
  "charts",
  "analytics",
  "hardlock",
];

const IQC_TABS: Record<
  IqcTabKey,
  { label: string; Icon: React.ComponentType<{ className?: string }> }
> = {
  entry: { label: "Nhập liệu IQC (1–3 mức)", Icon: ClipboardCheck },
  charts: { label: "Biểu đồ Levey-Jennings & Step Chart", Icon: Activity },
  analytics: { label: "Six Sigma, CUSUM, Youden & Chốt sổ", Icon: TrendingUp },
  hardlock: { label: "Lịch chạy IQC & Hard-Lock", Icon: ShieldAlert },
};

function parseIqcTab(raw: string | null, showUpcomingTabs: boolean): IqcTabKey {
  if (raw === "charts") return "charts";
  if (showUpcomingTabs && (raw === "analytics" || raw === "hardlock")) {
    return raw;
  }
  return "entry";
}

function ChartTabLoadingFallback() {
  return (
    <div
      className="flex min-h-[280px] items-center justify-center gap-2.5 rounded-md border border-border bg-card text-sm text-muted-foreground"
      role="status"
      aria-live="polite"
    >
      <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
      <span>Đang tải phân hệ biểu đồ nội kiểm…</span>
    </div>
  );
}

function UpcomingTabPanel({
  title,
  clinicalDescription,
  adminNote,
  simplified,
  isViewer,
  Icon,
}: {
  title: string;
  clinicalDescription: string;
  adminNote: string;
  simplified: boolean;
  isViewer: boolean;
  Icon: React.ComponentType<{ className?: string }>;
}) {
  return (
    <Card>
      <CardHeader className="border-b border-border pb-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <CardTitle className="flex items-center gap-2 text-base">
            <Icon className="size-4 text-primary" aria-hidden="true" />
            {title}
          </CardTitle>
          <Badge variant="outline" className="gap-1">
            <Clock className="size-3" aria-hidden="true" />
            {simplified ? "Sắp ra mắt" : "Khung chờ Gói 2"}
          </Badge>
        </div>
        <CardDescription>{clinicalDescription}</CardDescription>
      </CardHeader>
      <CardContent className="p-4 text-xs text-muted-foreground">
        {simplified ? (
          <p>
            Phân khu này đang được hoàn thiện cho bản cập nhật kế tiếp. Hiện bạn có thể
            sử dụng đầy đủ{" "}
            <strong className="text-foreground">
              {isViewer ? "Tra cứu mục tiêu & lịch sử IQC" : "Nhập liệu IQC (1–3 mức)"}
            </strong>{" "}
            và{" "}
            <strong className="text-foreground">
              Biểu đồ Levey-Jennings &amp; Step Chart
            </strong>
            .
          </p>
        ) : (
          <p>{adminNote}</p>
        )}
      </CardContent>
    </Card>
  );
}

export function IqcPage() {
  const { me, isViewer, isSuperAdmin, canWrite } = useAuth();
  const [searchParams, setSearchParams] = useSearchParams();
  const [sharedSelection, setSharedSelection] =
    React.useState<IqcSharedSelection | null>(null);

  const tabListRef = React.useRef<HTMLDivElement>(null);
  const tabRefs = React.useRef<Record<IqcTabKey, HTMLButtonElement | null>>({
    entry: null,
    charts: null,
    analytics: null,
    hardlock: null,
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
  const enabledMods = me?.tenant.enabled_modules ?? [];
  const hasCapaModule = enabledMods.some(
    (m) => m.toUpperCase() === "MOD-011" || m.toUpperCase() === "MOD-012",
  );

  const showUpcomingTabs = !simplified;
  const visibleTabs = React.useMemo<readonly IqcTabKey[]>(
    () => (showUpcomingTabs ? IQC_TAB_ORDER : ["entry", "charts"]),
    [showUpcomingTabs],
  );
  const rawTabParam = searchParams.get("tab");
  const activeTab = parseIqcTab(rawTabParam, showUpcomingTabs);

  React.useEffect(() => {
    if (
      !showUpcomingTabs &&
      (rawTabParam === "analytics" || rawTabParam === "hardlock")
    ) {
      setSearchParams({ tab: "entry" }, { replace: true });
    }
  }, [rawTabParam, showUpcomingTabs, setSearchParams]);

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
      {/* Header chuẩn Clinical Compact & thanh 4 sub-tab nằm gọn trên 1 hàng */}
      <div className="min-w-0 space-y-3">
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
          <React.Suspense fallback={<ChartTabLoadingFallback />}>
            <IqcChartTab
              isViewer={isViewer}
              canWrite={canWriteInLab}
              canManageIqc={canManageIqc}
              hasCapaModule={hasCapaModule}
              simplified={simplified}
              initialSelection={sharedSelection}
            />
          </React.Suspense>
        </div>
      ) : null}

      {/* Tab 3: Khung chờ Gói 2 */}
      {showUpcomingTabs && activeTab === "analytics" ? (
        <div
          id="panel-iqc-analytics"
          role="tabpanel"
          aria-labelledby="tab-iqc-analytics"
          className="min-w-0"
        >
          <UpcomingTabPanel
            title="Six Sigma, CUSUM, Youden & Chốt sổ Tháng"
            clinicalDescription="Phân tích năng lực quá trình (Six Sigma, OPSpecs, Tabular CUSUM, Youden Plot) và quy trình ký duyệt chốt sổ nội kiểm 3 bước cuối tháng."
            adminNote="Gói 2 sẽ kết nối bảng tổng hợp Six Sigma tháng (kiểm tra an toàn mốc lịch sử có TEa = null trước khi gọi OPSpecs), biểu đồ CUSUM/Youden/OPSpecs, luồng ký duyệt 3 bước (Đang mở → QA kiểm tra → Trưởng khoa khóa tháng) và xuất Sổ IQC."
            simplified={simplified}
            isViewer={isViewer}
            Icon={BarChart3}
          />
        </div>
      ) : null}

      {/* Tab 4: Khung chờ Gói 2 */}
      {showUpcomingTabs && activeTab === "hardlock" ? (
        <div
          id="panel-iqc-hardlock"
          role="tabpanel"
          aria-labelledby="tab-iqc-hardlock"
          className="min-w-0"
        >
          <UpcomingTabPanel
            title="Lịch chạy IQC & Cơ chế Khóa cứng (Hard-Lock)"
            clinicalDescription="Thiết lập lịch chạy nội kiểm theo ca trực, tự động khóa cứng thiết bị khi quá hạn hoặc vi phạm nghiêm trọng và mở khóa khi chạy lại đạt."
            adminNote="Gói 2 sẽ triển khai cấu hình lịch chạy theo ca (iqc_schedules), trạng thái khóa cứng thiết bị theo thời gian thực và quy trình mở khóa khẩn cấp có điều kiện (cờ EMERGENCY_UNLOCK_HARDLOCK kèm lý do bắt buộc và vết kiểm toán đỏ)."
            simplified={simplified}
            isViewer={isViewer}
            Icon={ShieldAlert}
          />
        </div>
      ) : null}
    </div>
  );
}
