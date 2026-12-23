import * as React from "react";
import { Link, useSearchParams } from "react-router-dom";
import { ArrowRight, Building2, Cpu, Eye, Lock, Package } from "lucide-react";

import { EquipmentTab } from "@/features/equipment-inventory/EquipmentTab";
import { InventoryTab, type InventorySubTab } from "@/features/equipment-inventory/InventoryTab";
import { canApproveLotAcceptance } from "@/features/equipment-inventory/constants";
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

type MainTab = "equipment" | "inventory";
const MAIN_TABS: readonly MainTab[] = ["equipment", "inventory"];

const VALID_SUB_TABS: readonly InventorySubTab[] = [
  "acceptance",
  "preparation",
  "procurement",
  "overview",
  "items",
  "lots",
  "ledger",
  "card",
];

function parseMainTab(raw: string | null): MainTab {
  return raw === "inventory" ? "inventory" : "equipment";
}

function parseSubTab(raw: string | null): InventorySubTab | undefined {
  if (raw && (VALID_SUB_TABS as readonly string[]).includes(raw)) {
    return raw as InventorySubTab;
  }
  return undefined;
}

export function EquipmentInventoryPage() {
  const { me, isViewer, isSuperAdmin, hasFlag } = useAuth();
  const [searchParams, setSearchParams] = useSearchParams();
  const tabRefs = React.useRef<Record<MainTab, HTMLButtonElement | null>>({
    equipment: null,
    inventory: null,
  });

  // Single source of truth từ URL searchParams (tránh transition race & kẹt trạng thái cũ)
  const activeTab = parseMainTab(searchParams.get("tab"));
  const subParam = parseSubTab(searchParams.get("sub"));
  const expiryParam = searchParams.get("expiry") ?? undefined;
  const statusParam = searchParams.get("status") ?? undefined;

  const handleSelectTab = (next: MainTab) => {
    const nextParams = new URLSearchParams();
    nextParams.set("tab", next);
    setSearchParams(nextParams, { replace: true });
  };

  const handleSubTabChange = React.useCallback(
    (nextSub: InventorySubTab) => {
      const nextParams = new URLSearchParams();
      nextParams.set("tab", "inventory");
      nextParams.set("sub", nextSub);
      setSearchParams(nextParams, { replace: true });
    },
    [setSearchParams],
  );

  const handleMainTabKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const idx = MAIN_TABS.indexOf(activeTab);
    const nextIdx =
      e.key === "ArrowRight"
        ? (idx + 1) % MAIN_TABS.length
        : (idx - 1 + MAIN_TABS.length) % MAIN_TABS.length;
    const nextTab = MAIN_TABS[nextIdx];
    handleSelectTab(nextTab);
    tabRefs.current[nextTab]?.focus();
  };

  const showFinancial = !isViewer && hasFlag("VIEW_INVENTORY_FINANCIAL");
  const canApprove = canApproveLotAcceptance(me);
  const simplified = isSimplifiedRole(me?.role);
  const isLabStaff = me?.role === "LAB_STAFF";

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
              Thiết bị LIS và Kho FEFO theo cơ chế cô lập RLS.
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
      {/* Header gọn kiểu Clinical Compact */}
      <div className="space-y-3">
        <div className="flex flex-wrap items-center gap-2">
          <h1 className="text-lg font-bold tracking-tight text-foreground">
            Thiết Bị & Kho Vật Tư
          </h1>
          {!simplified && <Badge variant="outline">MOD-014</Badge>}
          {isViewer && (
            <Badge variant="secondary">
              <Eye className="size-3" aria-hidden="true" />
              Chỉ xem
            </Badge>
          )}
          {!showFinancial && !simplified && (
            <Badge variant="outline">
              <Lock className="size-3" aria-hidden="true" />
              Ẩn thông tin tài chính
            </Badge>
          )}
        </div>

        {/* 2 Tab chính dàn đều 100% chiều ngang (mỗi nút 50%, không tràn ở Mobile 375px) */}
        <div
          className="grid w-full grid-cols-2 gap-1 rounded-lg border border-border bg-card p-1"
          role="tablist"
          aria-label="Phân khu Trang Thiết Bị và Kho Vật Tư"
          onKeyDown={handleMainTabKeyDown}
        >
          <button
            ref={(el) => {
              tabRefs.current.equipment = el;
            }}
            id="tab-mod014-equipment"
            type="button"
            role="tab"
            tabIndex={activeTab === "equipment" ? 0 : -1}
            aria-selected={activeTab === "equipment"}
            aria-controls="panel-mod014-equipment"
            onClick={() => handleSelectTab("equipment")}
            className={cn(
              "inline-flex min-w-0 w-full items-center justify-center gap-1.5 overflow-hidden rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
              activeTab === "equipment"
                ? "bg-primary text-primary-foreground shadow-xs"
                : "text-muted-foreground hover:bg-muted hover:text-foreground",
            )}
          >
            <Cpu className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
            <span className="truncate">Trang Thiết Bị</span>
          </button>
          <button
            ref={(el) => {
              tabRefs.current.inventory = el;
            }}
            id="tab-mod014-inventory"
            type="button"
            role="tab"
            tabIndex={activeTab === "inventory" ? 0 : -1}
            aria-selected={activeTab === "inventory"}
            aria-controls="panel-mod014-inventory"
            onClick={() => handleSelectTab("inventory")}
            className={cn(
              "inline-flex min-w-0 w-full items-center justify-center gap-1.5 overflow-hidden rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors sm:px-3 sm:text-sm",
              activeTab === "inventory"
                ? "bg-primary text-primary-foreground shadow-xs"
                : "text-muted-foreground hover:bg-muted hover:text-foreground",
            )}
          >
            <Package className="size-3.5 shrink-0 sm:size-4" aria-hidden="true" />
            <span className="truncate">Kho Vật Tư và Hóa Chất</span>
          </button>
        </div>
      </div>

      {activeTab === "equipment" ? (
        <div
          id="panel-mod014-equipment"
          role="tabpanel"
          aria-labelledby="tab-mod014-equipment"
        >
          <EquipmentTab
            isViewer={isViewer}
            isLabStaff={isLabStaff}
            canApprove={canApprove}
            showFinancial={showFinancial}
            initialStatusFilter={statusParam}
          />
        </div>
      ) : (
        <div
          id="panel-mod014-inventory"
          role="tabpanel"
          aria-labelledby="tab-mod014-inventory"
        >
          <InventoryTab
            isViewer={isViewer}
            isLabStaff={isLabStaff}
            showFinancial={showFinancial}
            canApprove={canApprove}
            initialSubTab={subParam}
            initialExpiryFilter={expiryParam}
            onSubTabChange={handleSubTabChange}
          />
        </div>
      )}
    </div>
  );
}
