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

function parseCatalogTab(raw: string | null, allowLis: boolean): CatalogTab {
  if (raw === "lots-chains") return "lots-chains";
  if (raw === "lis-mapping" && allowLis) return "lis-mapping";
  return "tests";
}

export function CatalogsPage() {
  const { me, isViewer, isSuperAdmin, hasFlag } = useAuth();
  const [searchParams, setSearchParams] = useSearchParams();
  const tabRefs = React.useRef<Record<CatalogTab, HTMLButtonElement | null>>({
    tests: null,
    "lots-chains": null,
    "lis-mapping": null,
  });

  const simplified = isSimplifiedRole(me?.role);
  const canManageLis = !isViewer && hasFlag("MANAGE_LIS_BRIDGE_SANDBOX");
  // Ẩn hoàn toàn Tab 3 (Mapping LIS & Chạy thử) với VIEWER và với LAB_STAFF không có cờ MANAGE_LIS_BRIDGE_SANDBOX
  const showLisMappingTab = !isViewer && (me?.role !== "LAB_STAFF" || canManageLis);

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
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const idx = visibleTabs.indexOf(effectiveTab);
    const safeIdx = idx === -1 ? 0 : idx;
    const nextIdx =
      e.key === "ArrowRight"
        ? (safeIdx + 1) % visibleTabs.length
        : (safeIdx - 1 + visibleTabs.length) % visibleTabs.length;
    const nextTab = visibleTabs[nextIdx];
    handleSelectTab(nextTab);
    tabRefs.current[nextTab]?.focus();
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
    <div className="space-y-4">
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

        {/* Tự co giãn grid-cols-2 (50%/50%) hoặc grid-cols-3 dàn đều 100% chiều ngang */}
        <div
          className={cn(
            "grid w-full gap-1 rounded-lg border border-border bg-card p-1",
            showLisMappingTab ? "grid-cols-3" : "grid-cols-2",
          )}
          role="tablist"
          aria-label={
            showLisMappingTab
              ? "Phân khu Danh mục Xét nghiệm, Lô QC và Mapping LIS"
              : "Phân khu Danh mục Xét nghiệm và Lô QC"
          }
          onKeyDown={handleTabKeyDown}
        >
          <button
            ref={(el) => {
              tabRefs.current.tests = el;
            }}
            id="tab-catalogs-tests"
            type="button"
            role="tab"
            tabIndex={effectiveTab === "tests" ? 0 : -1}
            aria-selected={effectiveTab === "tests"}
            aria-controls="panel-catalogs-tests"
            onClick={() => handleSelectTab("tests")}
            className={cn(
              "inline-flex min-w-0 w-full items-center justify-center gap-1.5 overflow-hidden rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
              effectiveTab === "tests"
                ? "bg-primary text-primary-foreground shadow-xs"
                : "text-muted-foreground hover:bg-muted hover:text-foreground",
            )}
          >
            <FlaskConical className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
            <span className="truncate">Danh mục Xét nghiệm</span>
          </button>

          <button
            ref={(el) => {
              tabRefs.current["lots-chains"] = el;
            }}
            id="tab-catalogs-lots-chains"
            type="button"
            role="tab"
            tabIndex={effectiveTab === "lots-chains" ? 0 : -1}
            aria-selected={effectiveTab === "lots-chains"}
            aria-controls="panel-catalogs-lots-chains"
            onClick={() => handleSelectTab("lots-chains")}
            className={cn(
              "inline-flex min-w-0 w-full items-center justify-center gap-1.5 overflow-hidden rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
              effectiveTab === "lots-chains"
                ? "bg-primary text-primary-foreground shadow-xs"
                : "text-muted-foreground hover:bg-muted hover:text-foreground",
            )}
          >
            <Layers className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
            <span className="truncate">Lô QC & Chuỗi Nội kiểm</span>
          </button>

          {showLisMappingTab && (
            <button
              ref={(el) => {
                tabRefs.current["lis-mapping"] = el;
              }}
              id="tab-catalogs-lis-mapping"
              type="button"
              role="tab"
              tabIndex={effectiveTab === "lis-mapping" ? 0 : -1}
              aria-selected={effectiveTab === "lis-mapping"}
              aria-controls="panel-catalogs-lis-mapping"
              onClick={() => handleSelectTab("lis-mapping")}
              className={cn(
                "inline-flex min-w-0 w-full items-center justify-center gap-1.5 overflow-hidden rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
                effectiveTab === "lis-mapping"
                  ? "bg-primary text-primary-foreground shadow-xs"
                  : "text-muted-foreground hover:bg-muted hover:text-foreground",
              )}
            >
              <Cable className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
              <span className="truncate">Mapping LIS & Chạy thử</span>
            </button>
          )}
        </div>
      </div>

      {effectiveTab === "tests" && (
        <div id="panel-catalogs-tests" role="tabpanel" aria-labelledby="tab-catalogs-tests">
          <TestsCatalogTab isViewer={isViewer} />
        </div>
      )}
      {effectiveTab === "lots-chains" && (
        <div
          id="panel-catalogs-lots-chains"
          role="tabpanel"
          aria-labelledby="tab-catalogs-lots-chains"
        >
          <LotsAndChainsTab isViewer={isViewer} />
        </div>
      )}
      {showLisMappingTab && effectiveTab === "lis-mapping" && (
        <div
          id="panel-catalogs-lis-mapping"
          role="tabpanel"
          aria-labelledby="tab-catalogs-lis-mapping"
        >
          <LisMappingTab isViewer={isViewer} canManageLis={canManageLis} />
        </div>
      )}
    </div>
  );
}
