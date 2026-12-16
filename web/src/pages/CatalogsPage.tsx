import * as React from "react";
import { Link, useSearchParams } from "react-router-dom";
import {
  ArrowRight,
  Building2,
  Cable,
  Eye,
  FlaskConical,
  Layers,
} from "lucide-react";

import { LisMappingTab } from "@/components/mod003_cat/LisMappingTab";
import { LotsAndChainsTab } from "@/components/mod003_cat/LotsAndChainsTab";
import { TestsCatalogTab } from "@/components/mod003_cat/TestsCatalogTab";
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

type CatalogTab = "tests" | "lots-chains" | "lis-mapping";

const catalogTabs = {
  tests: { label: "Danh mục Xét nghiệm", Icon: FlaskConical },
  "lots-chains": { label: "Lô QC & Chuỗi Nội kiểm", Icon: Layers },
  "lis-mapping": { label: "Mapping LIS & Chạy thử", Icon: Cable },
};

function parseCatalogTab(raw: string | null, allowLis: boolean): CatalogTab {
  if (raw === "lots-chains") return "lots-chains";
  if (raw === "lis-mapping" && allowLis) return "lis-mapping";
  return "tests";
}

export function CatalogsPage() {
  const { me, isViewer, isSuperAdmin, canWrite, hasFlag } = useAuth();
  const [searchParams, setSearchParams] = useSearchParams();
  const tabListRef = React.useRef<HTMLDivElement>(null);
  const tabRefs = React.useRef<Record<CatalogTab, HTMLButtonElement | null>>({
    tests: null,
    "lots-chains": null,
    "lis-mapping": null,
  });

  const simplified = isSimplifiedRole(me?.role);
  const isCatalogAdmin = isSuperAdmin || me?.role === "LAB_ADMIN" ||
    me?.role === "QA" || me?.role === "TRUONG_KHOA";
  const canWriteInLab = canWrite && me?.tenant.status === "ACTIVE";
  const canManageCatalogs = canWriteInLab && isCatalogAdmin;
  const canManageLis = canWriteInLab && hasFlag("MANAGE_LIS_BRIDGE_SANDBOX");
  const showLisMappingTab = isCatalogAdmin || canManageLis;
  const canListEquipment = me?.tenant.enabled_modules.some(
    (module) => module.toUpperCase() === "MOD-014",
  ) ?? false;

  const visibleTabs: CatalogTab[] = React.useMemo(
    () =>
      showLisMappingTab
        ? ["tests", "lots-chains", "lis-mapping"]
        : ["tests", "lots-chains"],
    [showLisMappingTab],
  );

  // Single source of truth từ URL searchParams (tránh transition race của React 19 + Router v7)
  const rawTabParam = searchParams.get("tab");
  const effectiveTab = parseCatalogTab(rawTabParam, showLisMappingTab);

  React.useEffect(() => {
    const tab = tabRefs.current[effectiveTab];
    const list = tabListRef.current;
    if (!tab || !list || list.scrollWidth <= list.clientWidth) return;
    const listRect = list.getBoundingClientRect();
    const tabRect = tab.getBoundingClientRect();
    const left = tabRect.left - listRect.left - list.clientLeft;
    const right = tabRect.right - listRect.left - list.clientLeft - list.clientWidth;
    list.scrollBy({ left: Math.min(0, left) + Math.max(0, right) });
  }, [effectiveTab, showLisMappingTab]);

  // Chuẩn hóa địa chỉ URL nếu người dùng không có quyền mở ?tab=lis-mapping
  React.useEffect(() => {
    if (rawTabParam === "lis-mapping" && !showLisMappingTab) {
      setSearchParams({ tab: "tests" }, { replace: true });
    }
  }, [rawTabParam, showLisMappingTab, setSearchParams]);

  const handleSelectTab = (next: CatalogTab) => {
    const nextParams = new URLSearchParams();
    nextParams.set("tab", next);
    setSearchParams(nextParams, { replace: true });
  };

  function handleTabKeyDown(e: React.KeyboardEvent<HTMLDivElement>) {
    if (!["ArrowLeft", "ArrowRight", "Home", "End"].includes(e.key)) return;
    e.preventDefault();
    const idx = visibleTabs.findIndex((tab) => tabRefs.current[tab] === e.target);
    if (idx === -1) return;
    const nextIdx =
      e.key === "Home"
        ? 0
        : e.key === "End"
          ? visibleTabs.length - 1
          : e.key === "ArrowRight"
            ? (idx + 1) % visibleTabs.length
            : (idx - 1 + visibleTabs.length) % visibleTabs.length;
    tabRefs.current[visibleTabs[nextIdx]]?.focus();
  }

  // Super Admin cần chọn 1 phòng xét nghiệm qua Super Lab Switcher trước khi xem dữ liệu nghiệp vụ Lab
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
              Tài khoản Quản trị Toàn hệ thống phải chuyển vào ngữ cảnh một Lab cụ thể để quản lý
              Danh mục Xét nghiệm, Lô QC và Mapping LIS theo cơ chế cô lập RLS.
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
      {/* Header gọn chuẩn Clinical Compact (không dòng mô tả dài) */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <h1 className="text-lg font-bold tracking-tight text-foreground">
            Danh mục XN & Lô QC
          </h1>
          {!simplified && <Badge variant="outline">MOD-003-CAT</Badge>}
          {isViewer && (
            <Badge variant="secondary">
              <Eye className="size-3" aria-hidden="true" />
              Chỉ xem
            </Badge>
          )}
        </div>

        <div
          ref={tabListRef}
          className="flex w-full min-w-0 gap-1 overflow-x-auto rounded-lg border border-border bg-card p-1"
          role="tablist"
          aria-label={
            showLisMappingTab
              ? "Phân khu Danh mục Xét nghiệm, Lô QC và Mapping LIS"
              : "Phân khu Danh mục Xét nghiệm và Lô QC"
          }
          onKeyDown={handleTabKeyDown}
        >
          {visibleTabs.map((tab) => {
            const { label, Icon } = catalogTabs[tab];
            return (
              <button
                key={tab}
                ref={(el) => {
                  tabRefs.current[tab] = el;
                }}
                id={`tab-catalogs-${tab}`}
                type="button"
                role="tab"
                tabIndex={effectiveTab === tab ? 0 : -1}
                aria-selected={effectiveTab === tab}
                aria-controls={`panel-catalogs-${tab}`}
                onClick={() => handleSelectTab(tab)}
                className={cn(
                  "relative inline-flex flex-1 shrink-0 basis-[max-content] items-center justify-center gap-1.5 rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring sm:px-3 sm:text-sm",
                  "text-muted-foreground hover:bg-muted hover:text-foreground",
                  "aria-selected:bg-primary aria-selected:text-primary-foreground aria-selected:after:absolute aria-selected:after:inset-x-2 aria-selected:after:bottom-1 aria-selected:after:border-b",
                )}
              >
                <Icon className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
                {label}
              </button>
            );
          })}
        </div>
      </div>

      {effectiveTab === "tests" && (
        <div id="panel-catalogs-tests" role="tabpanel" aria-labelledby="tab-catalogs-tests">
          <TestsCatalogTab canManageCatalogs={canManageCatalogs} />
        </div>
      )}
      {effectiveTab === "lots-chains" && (
        <div
          id="panel-catalogs-lots-chains"
          role="tabpanel"
          aria-labelledby="tab-catalogs-lots-chains"
        >
          <LotsAndChainsTab canManageCatalogs={canManageCatalogs} canListEquipment={canListEquipment} />
        </div>
      )}
      {showLisMappingTab && effectiveTab === "lis-mapping" && (
        <div
          id="panel-catalogs-lis-mapping"
          role="tabpanel"
          aria-labelledby="tab-catalogs-lis-mapping"
        >
          <LisMappingTab canManageLis={canManageLis} canListEquipment={canListEquipment} />
        </div>
      )}
    </div>
  );
}
