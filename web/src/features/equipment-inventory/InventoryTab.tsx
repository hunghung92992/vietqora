import * as React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  AlertTriangle,
  ArrowDownToLine,
  ArrowUpFromLine,
  BookOpenCheck,
  CheckCircle2,
  FlaskConical,
  History,
  Loader2,
  Lock,
  PackageOpen,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  ShieldCheck,
} from "lucide-react";

import {
  EXPIRY_STATUS_META,
  INVENTORY_CATEGORY_LABELS,
  LOT_QC_STATUS_META,
  STOCK_TX_TYPE_META,
  formatDateTimeVn,
  formatDateVn,
  formatQty,
  formatVnd,
} from "@/features/equipment-inventory/constants";
import {
  InventoryItemDrawer,
  LotAcceptanceDrawer,
  ReceiveLotDrawer,
  StockTransactionDrawer,
} from "@/features/equipment-inventory/InventoryDrawers";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { ApiError, apiClient } from "@/lib/api";
import type {
  InventoryCategory,
  InventoryItemDto,
  InventoryLotDto,
  LotQcStatus,
  StockTxType,
} from "@/lib/types";
import { cn } from "@/lib/utils";
import {
  InventoryWarehouseCardButton, InventoryWarehousePanel, InventoryWarehouseToolbar,
  type WarehousePanel,
} from "./InventoryWarehouseWorkflow";
import { warehouseGroups } from "./inventoryWorkflow";

const ProcurementPanel = React.lazy(() => import("./ProcurementPanel").then((m) => ({ default: m.ProcurementPanel })));
const CatalogDownload = React.lazy(() => import("./ProcurementPanel").then((m) => ({ default: m.CatalogDownload })));

export type InventorySubTab = "overview" | "items" | "lots" | "ledger" | "card" | "acceptance" | "preparation" | "procurement";

interface InventoryTabProps {
  isViewer: boolean;
  isLabStaff?: boolean;
  showFinancial: boolean;
  canApprove: boolean;
  initialSubTab?: InventorySubTab;
  initialExpiryFilter?: string;
  onSubTabChange?: (next: InventorySubTab) => void;
}

const SUB_TABS: { id: InventorySubTab; label: string }[] = [
  { id: "overview", label: "1. Tổng quan & Cảnh báo FEFO" },
  { id: "items", label: "2. Danh mục Vật tư / Hóa chất" },
  { id: "lots", label: "3. Quản lý Kho/ HSD" },
  { id: "ledger", label: "4. Sổ Xuất nhập" },
  { id: "card", label: "5. Thẻ kho và Truy Xuất" },
  { id: "acceptance", label: "Tiếp nhận & nghiệm thu" },
  { id: "preparation", label: "Pha chế hóa chất" },
];

const KTV_SUB_TABS: { id: InventorySubTab; label: string }[] = [
  { id: "lots", label: "Kho & Hạn sử dụng" },
  { id: "ledger", label: "Sổ Xuất nhập" },
  { id: "card", label: "Thẻ kho và Truy Xuất" },
  { id: "acceptance", label: "Tiếp nhận & nghiệm thu" },
  { id: "preparation", label: "Pha chế hóa chất" },
];

const VALID_EXPIRY_FILTERS = ["OK", "EXPIRING_SOON", "EXPIRED"] as const;
const PROCUREMENT_SUB_TAB = { id: "procurement", label: "Mua sắm & Nhà cung cấp" } as const;

const EMPTY_ITEMS: InventoryItemDto[] = [];
const EMPTY_LOTS: InventoryLotDto[] = [];

function resolveSubTab(
  requested: InventorySubTab | undefined,
  isShiftOpsKtv: boolean,
): InventorySubTab {
  if (isShiftOpsKtv) {
    if (requested && KTV_SUB_TABS.some(({ id }) => id === requested)) {
      return requested;
    }
    return "lots";
  }
  return requested ?? "overview";
}

export function InventoryTab({
  isViewer,
  isLabStaff = false,
  showFinancial,
  canApprove,
  initialSubTab,
  initialExpiryFilter,
  onSubTabChange,
}: InventoryTabProps) {
  const queryClient = useQueryClient();
  const [warehousePanel, setWarehousePanel] = React.useState<WarehousePanel | null>(null);
  const isShiftOpsKtv = isLabStaff && !canApprove;
  const canSeeProcurement = canApprove;
  const visibleSubTabs = isShiftOpsKtv ? KTV_SUB_TABS
    : canSeeProcurement ? [...SUB_TABS, PROCUREMENT_SUB_TAB] : SUB_TABS;
  const subTabRefs = React.useRef<Partial<Record<InventorySubTab, HTMLButtonElement | null>>>({});

  const [subTab, setSubTab] = React.useState<InventorySubTab>(() =>
    resolveSubTab(initialSubTab, isShiftOpsKtv),
  );
  const [toastMsg, setToastMsg] = React.useState<string | null>(null);

  // Filters
  const [itemSearch, setItemSearch] = React.useState("");
  const [itemCategory, setItemCategory] = React.useState("");
  const [lotSearch, setLotSearch] = React.useState("");
  const [lotStatusFilter, setLotStatusFilter] = React.useState("");
  const [lotExpiryFilter, setLotExpiryFilter] = React.useState<string>(() =>
    initialExpiryFilter &&
    (VALID_EXPIRY_FILTERS as readonly string[]).includes(initialExpiryFilter)
      ? initialExpiryFilter
      : "",
  );
  const [txTypeFilter, setTxTypeFilter] = React.useState("");
  const [txItemFilter, setTxItemFilter] = React.useState("");
  const [txPage, setTxPage] = React.useState(1);
  const [stockCardLotId, setStockCardLotId] = React.useState("");

  // Tách riêng sync theo URL param (không phụ thuộc subTab để tránh khóa ngược về ?sub=lots)
  React.useEffect(() => {
    if (initialSubTab) {
      setSubTab(resolveSubTab(initialSubTab, isShiftOpsKtv));
    }
  }, [initialSubTab, isShiftOpsKtv]);

  // Reset bộ lọc HSD khi URL query ?expiry= bị xóa hoặc thay đổi
  React.useEffect(() => {
    if (
      initialExpiryFilter &&
      (VALID_EXPIRY_FILTERS as readonly string[]).includes(initialExpiryFilter)
    ) {
      setLotExpiryFilter(initialExpiryFilter);
    } else {
      setLotExpiryFilter("");
    }
  }, [initialExpiryFilter]);

  const effectiveSubTab: InventorySubTab = resolveSubTab(
    subTab === "procurement" && !canSeeProcurement ? undefined : subTab,
    isShiftOpsKtv,
  );
  React.useEffect(() => {
    const active = subTabRefs.current[effectiveSubTab];
    const tabList = active?.parentElement;
    if (!active || !tabList) return;
    const tab = active.getBoundingClientRect();
    const viewport = tabList.getBoundingClientRect();
    if (tab.left < viewport.left) tabList.scrollLeft += tab.left - viewport.left;
    else if (tab.right > viewport.right) tabList.scrollLeft += tab.right - viewport.right;
  }, [effectiveSubTab]);

  const handleSelectSubTab = React.useCallback(
    (next: InventorySubTab) => {
      const resolved = resolveSubTab(next, isShiftOpsKtv);
      setSubTab(resolved);
      onSubTabChange?.(resolved);
    },
    [isShiftOpsKtv, onSubTabChange],
  );

  const handleSubTabKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (e.key !== "ArrowLeft" && e.key !== "ArrowRight") return;
    e.preventDefault();
    const idx = visibleSubTabs.findIndex((t) => t.id === effectiveSubTab);
    const safeIdx = idx === -1 ? 0 : idx;
    const nextIdx =
      e.key === "ArrowRight"
        ? (safeIdx + 1) % visibleSubTabs.length
        : (safeIdx - 1 + visibleSubTabs.length) % visibleSubTabs.length;
    const nextId = visibleSubTabs[nextIdx].id;
    handleSelectSubTab(nextId);
    subTabRefs.current[nextId]?.focus();
  };

  // Drawers
  const [itemDrawerOpen, setItemDrawerOpen] = React.useState(false);
  const [editingItem, setEditingItem] = React.useState<InventoryItemDto | null>(null);
  const [receiveLotOpen, setReceiveLotOpen] = React.useState(false);
  const [receiveDefaultItemId, setReceiveDefaultItemId] = React.useState<string | undefined>();
  const [inspectLot, setInspectLot] = React.useState<InventoryLotDto | null>(null);
  const [txDrawerOpen, setTxDrawerOpen] = React.useState(false);
  const [txDrawerType, setTxDrawerType] = React.useState<StockTxType>("EXPORT");
  const [txDrawerLotId, setTxDrawerLotId] = React.useState<string | undefined>();

  const summaryQuery = useQuery({
    queryKey: ["mod014", "inventory", "summary"],
    queryFn: () => apiClient.getInventorySummary(),
    enabled: !isShiftOpsKtv,
  });

  const itemsQuery = useQuery({
    queryKey: ["mod014", "inventory", "items"],
    queryFn: () => apiClient.listInventoryItems(),
  });

  const lotsQuery = useQuery({
    queryKey: ["mod014", "inventory", "lots"],
    queryFn: () => apiClient.listInventoryLots({ include_empty: true }),
  });

  const ledgerQuery = useQuery({
    queryKey: ["mod014", "inventory", "transactions", txTypeFilter, txItemFilter, txPage],
    queryFn: () =>
      apiClient.listStockTransactions({
        tx_type: txTypeFilter || undefined,
        item_id: txItemFilter || undefined,
        page: txPage,
        per_page: 30,
      }),
    enabled: effectiveSubTab === "ledger",
  });

  const allItems = itemsQuery.data ?? EMPTY_ITEMS;
  const allLots = lotsQuery.data ?? EMPTY_LOTS;

  React.useEffect(() => {
    if (!stockCardLotId && allLots.length > 0) {
      setStockCardLotId(allLots[0].id);
    }
  }, [allLots, stockCardLotId]);

  const stockCardQuery = useQuery({
    queryKey: ["mod014", "inventory", "stock-card", stockCardLotId],
    queryFn: () =>
      apiClient.listStockTransactions({
        lot_id: stockCardLotId,
        sort: "asc",
        page: 1,
        per_page: 200,
      }),
    enabled: effectiveSubTab === "card" && Boolean(stockCardLotId),
  });

  const invalidateAll = () => {
    void queryClient.invalidateQueries({ queryKey: ["mod014", "inventory"] });
  };

  // Filtered views
  const filteredItems = React.useMemo(() => {
    const q = itemSearch.trim().toLowerCase();
    return allItems.filter((it) => {
      if (itemCategory && it.category !== itemCategory) return false;
      if (q && !it.sku_code.toLowerCase().includes(q) && !it.name.toLowerCase().includes(q)) {
        return false;
      }
      return true;
    });
  }, [allItems, itemCategory, itemSearch]);

  const filteredLots = React.useMemo(() => {
    const q = lotSearch.trim().toLowerCase();
    return allLots.filter((l) => {
      if (lotStatusFilter && l.qc_status !== lotStatusFilter) return false;
      if (lotExpiryFilter && l.expiry_status !== lotExpiryFilter) return false;
      if (
        q &&
        !l.lot_number.toLowerCase().includes(q) &&
        !l.sku_code.toLowerCase().includes(q) &&
        !l.item_name.toLowerCase().includes(q)
      ) {
        return false;
      }
      return true;
    });
  }, [allLots, lotStatusFilter, lotExpiryFilter, lotSearch]);

  const pendingLots = React.useMemo(
    () => allLots.filter((l) => l.qc_status === "PENDING_ACCEPTANCE"),
    [allLots],
  );
  const expiryAlertLots = React.useMemo(
    () =>
      allLots.filter(
        (l) => l.qty_on_hand > 0 && (l.expiry_status === "EXPIRING_SOON" || l.expiry_status === "EXPIRED"),
      ),
    [allLots],
  );
  const lowStockItems = React.useMemo(
    () => allItems.filter((i) => i.is_low_stock),
    [allItems],
  );

  const selectedCardLot = React.useMemo(
    () => allLots.find((l) => l.id === stockCardLotId) ?? null,
    [allLots, stockCardLotId],
  );
  const selectedCardItem = allItems.find((item) => item.id === selectedCardLot?.item_id);

  // Sync inspectLot when lotsQuery refreshes (e.g., after COA upload or Push to QC)
  const activeInspectLot = React.useMemo(() => {
    if (!inspectLot) return null;
    return allLots.find((l) => l.id === inspectLot.id) ?? inspectLot;
  }, [inspectLot, allLots]);

  const summary = summaryQuery.data;

  const openTx = (type: StockTxType, lotId?: string) => {
    setToastMsg(null);
    setTxDrawerType(type);
    setTxDrawerLotId(lotId);
    setTxDrawerOpen(true);
  };

  return (
    <div className="space-y-4">
      {toastMsg && (
        <Alert variant="success">
          <CheckCircle2 className="size-4" aria-hidden="true" />
          <AlertDescription>{toastMsg}</AlertDescription>
        </Alert>
      )}

      {(summaryQuery.error ||
        itemsQuery.error ||
        lotsQuery.error ||
        ledgerQuery.error ||
        stockCardQuery.error) && (() => {
          const errors = [
            summaryQuery.error,
            itemsQuery.error,
            lotsQuery.error,
            ledgerQuery.error,
            stockCardQuery.error,
          ].filter(Boolean);
          return (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>
                <ul className="list-disc pl-4 space-y-1">
                  {errors.map((e, i) => (
                    <li key={i}>
                      {e instanceof ApiError ? e.detail : "Không thể tải dữ liệu kho FEFO."}
                    </li>
                  ))}
                </ul>
              </AlertDescription>
            </Alert>
          );
        })()}

      <div
        className="flex w-full min-w-0 items-center gap-1 overflow-x-auto rounded-lg border border-border bg-card p-1"
        role="tablist"
        aria-label={
          isShiftOpsKtv
            ? "Phân mục thao tác kho trong ca"
            : "Phân mục Kho Vật tư Hóa chất"
        }
        onKeyDown={handleSubTabKeyDown}
      >
        {visibleSubTabs.map((t) => {
          const active = effectiveSubTab === t.id;
          return (
            <button
              key={t.id}
              ref={(el) => {
                subTabRefs.current[t.id] = el;
              }}
              id={`tab-inv-${t.id}`}
              type="button"
              role="tab"
              tabIndex={active ? 0 : -1}
              aria-selected={active}
              aria-controls={`panel-inv-${t.id}`}
              onClick={() => handleSelectSubTab(t.id)}
              className={cn(
                "shrink-0 grow whitespace-nowrap rounded-md px-2.5 py-1.5 text-xs font-medium transition-colors",
                canSeeProcurement && "aria-selected:underline aria-selected:underline-offset-4",
                active
                  ? "bg-primary text-primary-foreground shadow-xs"
                  : "text-muted-foreground hover:bg-muted hover:text-foreground",
              )}
            >
              {t.label}
            </button>
          );
        })}
      </div>

      <div className="flex flex-wrap items-center justify-between gap-2">
        <InventoryWarehouseToolbar canApprove={canApprove && !isViewer} onOpen={setWarehousePanel} />
        {!isViewer && (
          <div className="flex min-w-0 flex-wrap items-center gap-2">
            {isShiftOpsKtv ? (
              <>
                <Button
                  type="button"
                  size="default"
                  className="h-9 px-4 text-sm font-semibold"
                  onClick={() => openTx("EXPORT")}
                >
                  <ArrowUpFromLine className="size-4" aria-hidden="true" />
                  Xuất kho
                </Button>
                <Button
                  type="button"
                  size="default"
                  variant="outline"
                  className="h-9 border-primary/40 px-4 text-sm font-semibold text-foreground hover:border-primary hover:bg-accent"
                  onClick={() => openTx("OPEN_VIAL")}
                >
                  <PackageOpen className="size-4 text-super" aria-hidden="true" />
                  Mở nắp lọ
                </Button>
              </>
            ) : (
              <>
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={invalidateAll}
                  disabled={lotsQuery.isFetching}
                >
                  <RefreshCw
                    className={`size-3.5 ${lotsQuery.isFetching ? "animate-spin" : ""}`}
                    aria-hidden="true"
                  />
                  Làm mới
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => openTx("OPEN_VIAL")}
                >
                  <PackageOpen className="size-3.5 text-super" aria-hidden="true" />
                  Mở nắp lọ
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => openTx("EXPORT")}
                >
                  <ArrowUpFromLine className="size-3.5 text-primary" aria-hidden="true" />
                  Xuất kho FEFO
                </Button>
                <Button
                  type="button"
                  size="sm"
                  onClick={() => {
                    setToastMsg(null);
                    setReceiveDefaultItemId(undefined);
                    setReceiveLotOpen(true);
                  }}
                >
                  <ArrowDownToLine className="size-3.5" aria-hidden="true" />
                  Nhập lô mới
                </Button>
              </>
            )}
          </div>
        )}
      </div>

      {effectiveSubTab === "procurement" && canSeeProcurement && (
        <div id="panel-inv-procurement" role="tabpanel" aria-labelledby="tab-inv-procurement" className="min-w-0">
          <React.Suspense fallback={<p role="status" className="text-sm">Đang tải mua sắm…</p>}>
            <ProcurementPanel canApprove={canApprove} showFinancial={showFinancial} />
          </React.Suspense>
        </div>
      )}

      {effectiveSubTab === "acceptance" && (
        <div id="panel-inv-acceptance" role="tabpanel" aria-labelledby="tab-inv-acceptance" className="flex flex-wrap gap-2">
          <Button type="button" variant="outline" onClick={() => setWarehousePanel({ kind: "receipt" })}>Kiểm tra hàng hóa (BM.01)</Button>
          <Button type="button" variant="outline" onClick={() => setWarehousePanel({ kind: "comparison" })}>So sánh lô mới (BM.02)</Button>
        </div>
      )}

      {effectiveSubTab === "preparation" && (
        <div id="panel-inv-preparation" role="tabpanel" aria-labelledby="tab-inv-preparation" className="flex flex-wrap gap-2">
          <Button type="button" variant="outline" onClick={() => setWarehousePanel({ kind: "preparation" })}>Sổ ghi mẻ pha (BM.05)</Button>
          <Button type="button" variant="outline" onClick={() => setWarehousePanel({ kind: "BM.05" })}>Xuất sổ BM.05</Button>
        </div>
      )}

      {/* ===================================================================== */}
      {/* SUB-TAB 1: TỔNG QUAN & CẢNH BÁO FEFO                                   */}
      {/* ===================================================================== */}
      {effectiveSubTab === "overview" && (
        <div
          id="panel-inv-overview"
          role="tabpanel"
          aria-labelledby="tab-inv-overview"
          className="space-y-4"
        >
          <div
            className={cn(
              "grid grid-cols-2 gap-3",
              showFinancial ? "lg:grid-cols-5" : "lg:grid-cols-4",
            )}
          >
            <Card>
              <CardContent className="p-3.5">
                <p className="text-xs font-medium text-muted-foreground">Lô đang có tồn</p>
                <p className="mt-1 text-2xl font-bold text-foreground tabular-nums">
                  {summary?.total_active_lots ?? 0}
                </p>
                <p className="mt-0.5 text-[11px] text-muted-foreground tabular-nums">
                  {summary?.active_items ?? 0} mặt hàng hoạt động
                </p>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="p-3.5">
                <p className="text-xs font-medium text-muted-foreground">Chờ nghiệm thu 2429</p>
                <p className="mt-1 text-2xl font-bold text-amber-700 tabular-nums">
                  {summary?.pending_acceptance_lots ?? 0}
                </p>
                <p className="mt-0.5 text-[11px] text-muted-foreground">
                  Khóa xuất FEFO đến khi ĐẠT
                </p>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="p-3.5">
                <p className="text-xs font-medium text-muted-foreground">Cận HSD / Hết hạn</p>
                <p className="mt-1 text-2xl font-bold text-destructive tabular-nums">
                  {(summary?.expiring_soon_lots ?? 0) + (summary?.expired_lots ?? 0)}
                </p>
                <p className="mt-0.5 text-[11px] text-muted-foreground tabular-nums">
                  {summary?.expiring_soon_lots ?? 0} cận HSD · {summary?.expired_lots ?? 0} hết hạn
                </p>
              </CardContent>
            </Card>
            <Card>
              <CardContent className="p-3.5">
                <p className="text-xs font-medium text-muted-foreground">Dưới ngưỡng tồn min</p>
                <p className="mt-1 text-2xl font-bold text-amber-700 tabular-nums">
                  {summary?.low_stock_items ?? 0}
                </p>
                <p className="mt-0.5 text-[11px] text-muted-foreground tabular-nums">
                  {summary?.quarantined_lots ?? 0} lô Ngừng Sử Dụng
                </p>
              </CardContent>
            </Card>
            {showFinancial && (
              <Card>
                <CardContent className="p-3.5">
                  <p className="text-xs font-medium text-muted-foreground">Tổng giá trị tồn kho</p>
                  <p className="mt-1 text-xl font-bold text-primary tabular-nums">
                    {formatVnd(summary?.total_stock_value)}
                  </p>
                  <p className="mt-0.5 text-[11px] text-muted-foreground">
                    Quyền xem tài chính kho
                  </p>
                </CardContent>
              </Card>
            )}
          </div>

          <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
            {/* Hộp 1: Lô chờ nghiệm thu 2429-BYT */}
            <Card>
              <CardHeader className="pb-2.5">
                <CardTitle className="flex items-center justify-between text-sm">
                  <span className="inline-flex items-center gap-1.5">
                    <ShieldCheck className="size-4 text-amber-700" aria-hidden="true" />
                    Lô CHỜ NGHIỆM THU 2429-BYT ({pendingLots.length})
                  </span>
                  <Button
                    type="button"
                    variant="ghost"
                    size="sm"
                    className="h-7 text-xs"
                    onClick={() => {
                      setLotStatusFilter("PENDING_ACCEPTANCE");
                      handleSelectSubTab("lots");
                    }}
                  >
                    Xem tất cả
                  </Button>
                </CardTitle>
              </CardHeader>
              <CardContent className="pt-0">
                {pendingLots.length === 0 ? (
                  <p className="py-5 text-center text-xs text-muted-foreground">
                    Không có lô nào đang chờ kiểm nhập nghiệm thu.
                  </p>
                ) : (
                  <div className="divide-y divide-border">
                    {pendingLots.slice(0, 6).map((l) => (
                      <div
                        key={l.id}
                        className="flex items-center justify-between gap-2 py-2 text-xs"
                      >
                        <div className="min-w-0">
                          <div className="font-semibold text-foreground truncate">
                            {l.item_name} · Lô {l.lot_number}
                          </div>
                          <div className="text-[11px] text-muted-foreground tabular-nums">
                            Tồn: {formatQty(l.qty_on_hand)} {l.item_unit} · HSD:{" "}
                            {formatDateVn(l.expiry_date)}
                          </div>
                        </div>
                        {!isViewer && (
                          <Button
                            type="button"
                            size="sm"
                            variant="outline"
                            className="h-7 shrink-0 text-xs"
                            onClick={() => setInspectLot(l)}
                          >
                            {canApprove ? "Nghiệm thu" : "Xem / COA"}
                          </Button>
                        )}
                      </div>
                    ))}
                  </div>
                )}
              </CardContent>
            </Card>

            {/* Hộp 2: Lô cận hạn / hết hạn & Mặt hàng dưới ngưỡng tối thiểu */}
            <Card>
              <CardHeader className="pb-2.5">
                <CardTitle className="flex items-center justify-between text-sm">
                  <span className="inline-flex items-center gap-1.5">
                    <AlertTriangle className="size-4 text-destructive" aria-hidden="true" />
                    Cảnh báo Cận HSD & Tồn tối thiểu
                  </span>
                </CardTitle>
              </CardHeader>
              <CardContent className="space-y-3 pt-0">
                {expiryAlertLots.length === 0 && lowStockItems.length === 0 ? (
                  <p className="py-5 text-center text-xs text-muted-foreground">
                    Tồn kho và hạn sử dụng FEFO đều đang ở trạng thái an toàn.
                  </p>
                ) : (
                  <div className="divide-y divide-border">
                    {expiryAlertLots.slice(0, 5).map((l) => (
                      <div
                        key={l.id}
                        className="flex items-center justify-between gap-2 py-2 text-xs"
                      >
                        <div className="min-w-0">
                          <div className="font-medium text-foreground truncate">
                            {l.item_name} · Lô {l.lot_number}
                          </div>
                          <div className="text-[11px] text-muted-foreground tabular-nums">
                            HSD hiệu lực: {formatDateVn(l.effective_expiry_date)} · Còn{" "}
                            {formatQty(l.qty_on_hand)} {l.item_unit}
                          </div>
                        </div>
                        <Badge variant={EXPIRY_STATUS_META[l.expiry_status].variant}>
                          {l.days_until_expiry < 0
                            ? `Quá hạn ${Math.abs(l.days_until_expiry)} ngày`
                            : `Còn ${l.days_until_expiry} ngày`}
                        </Badge>
                      </div>
                    ))}
                    {lowStockItems.slice(0, 4).map((it) => (
                      <div
                        key={it.id}
                        className="flex items-center justify-between gap-2 py-2 text-xs"
                      >
                        <div className="min-w-0">
                          <div className="font-medium text-foreground truncate">
                            [{it.sku_code}] {it.name}
                          </div>
                          <div className="text-[11px] text-muted-foreground tabular-nums">
                            Khả dụng: {formatQty(it.usable_qty_on_hand)} / Ngưỡng tối thiểu:{" "}
                            {formatQty(it.min_stock_qty)} {it.unit}
                          </div>
                        </div>
                        <Badge variant="warning">Dưới ngưỡng min</Badge>
                      </div>
                    ))}
                  </div>
                )}
              </CardContent>
            </Card>
          </div>
        </div>
      )}

      {/* ===================================================================== */}
      {/* SUB-TAB 2: DANH MỤC VẬT TƯ / HÓA CHẤT (PRODUCT MASTER)                 */}
      {/* ===================================================================== */}
      {effectiveSubTab === "items" && (
        <div
          id="panel-inv-items"
          role="tabpanel"
          aria-labelledby="tab-inv-items"
          className="space-y-3"
        >
          {canSeeProcurement && <React.Suspense fallback={null}><CatalogDownload /></React.Suspense>}
          <Card>
            <CardContent className="p-3">
              <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                <div className="flex flex-wrap items-center gap-2">
                  <div className="relative min-w-[200px]">
                    <Search
                      className="pointer-events-none absolute left-2.5 top-2.5 size-4 text-muted-foreground"
                      aria-hidden="true"
                    />
                    <Input
                      value={itemSearch}
                      onChange={(e) => setItemSearch(e.target.value)}
                      placeholder="Tìm mã SKU hoặc tên vật tư…"
                      className="h-9 pl-8 text-xs"
                      aria-label="Tìm kiếm vật tư"
                    />
                  </div>
                  <Select
                    value={itemCategory}
                    onChange={(e) => setItemCategory(e.target.value)}
                    className="h-9 w-auto min-w-[175px] text-xs"
                    aria-label="Lọc nhóm vật tư"
                  >
                    <option value="">Tất cả phân loại</option>
                    {(Object.keys(INVENTORY_CATEGORY_LABELS) as InventoryCategory[]).map((c) => (
                      <option key={c} value={c}>
                        {INVENTORY_CATEGORY_LABELS[c]}
                      </option>
                    ))}
                  </Select>
                </div>
                {!isViewer && (
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => {
                      setToastMsg(null);
                      setEditingItem(null);
                      setItemDrawerOpen(true);
                    }}
                  >
                    <Plus className="size-3.5" aria-hidden="true" />
                    Thêm vật tư / hóa chất
                  </Button>
                )}
              </div>
            </CardContent>
          </Card>

          <Card>
            <div
              className="overflow-x-auto focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-lg"
              tabIndex={0}
              role="region"
              aria-label="Danh mục vật tư và hóa chất phòng xét nghiệm"
            >
              <table className="w-full min-w-[860px] border-collapse text-[13px]">
                <thead>
                  <tr className="border-b border-border bg-muted/50 text-left text-xs font-semibold text-muted-foreground">
                    <th scope="col" className="h-9 px-3">Mã SKU</th>
                    <th scope="col" className="h-9 px-3">Tên vật tư / Hóa chất</th>
                    <th scope="col" className="h-9 px-3">Phân loại</th>
                    <th scope="col" className="h-9 px-3 text-right">Khả dụng / Tồn</th>
                    <th scope="col" className="h-9 px-3 text-right">Ngưỡng min</th>
                    <th scope="col" className="h-9 px-3">Cảnh báo hạn & Mở nắp</th>
                    {!isViewer && <th scope="col" className="h-9 px-3 text-right">Thao tác</th>}
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {itemsQuery.isLoading ? (
                    <tr>
                      <td colSpan={isViewer ? 6 : 7} className="py-10 text-center text-muted-foreground">
                        <Loader2 className="mr-2 inline size-4 animate-spin" aria-hidden="true" />
                        Đang tải danh mục vật tư…
                      </td>
                    </tr>
                  ) : filteredItems.length === 0 ? (
                    <tr>
                      <td colSpan={isViewer ? 6 : 7} className="py-10 text-center text-muted-foreground">
                        Chưa có vật tư / hóa chất nào.
                      </td>
                    </tr>
                  ) : (
                    filteredItems.map((it) => (
                      <tr key={it.id} className="h-10 hover:bg-muted/35">
                        <td className="px-3 py-1.5 font-semibold text-foreground">{it.sku_code}</td>
                        <td className="px-3 py-1.5">
                          <div className="flex items-center gap-1.5">
                            <span className="font-medium text-foreground">{it.name}</span>
                            {it.is_iqc_material && (
                              <Badge variant="super">
                                <FlaskConical className="size-3" aria-hidden="true" />
                                IQC
                              </Badge>
                            )}
                            {!it.is_active && <Badge variant="secondary">Ngừng</Badge>}
                          </div>
                        </td>
                        <td className="px-3 py-1.5 text-xs text-muted-foreground">
                          {it.warehouse_group ? warehouseGroups[it.warehouse_group] : INVENTORY_CATEGORY_LABELS[it.category] ?? it.category}
                        </td>
                        <td className="px-3 py-1.5 text-right tabular-nums">
                          <span
                            className={cn(
                              "font-semibold",
                              it.is_low_stock ? "text-destructive" : "text-foreground",
                            )}
                          >
                            {formatQty(it.usable_qty_on_hand)}
                          </span>
                          <span className="text-xs text-muted-foreground">
                            {" "}
                            / {formatQty(it.total_qty_on_hand)} {it.unit}
                          </span>
                        </td>
                        <td className="px-3 py-1.5 text-right tabular-nums text-foreground">
                          {formatQty(it.min_stock_qty)} {it.unit}
                        </td>
                        <td className="px-3 py-1.5 text-xs text-muted-foreground tabular-nums">
                          {it.expiry_warn_mode === "LIFESPAN_PCT"
                            ? `≤${it.expiry_warn_value}% tuổi thọ`
                            : `≤${it.expiry_warn_value} ngày`}
                          {it.default_open_vial_days
                            ? ` · Mở nắp ${it.default_open_vial_days} ngày`
                            : ""}
                        </td>
                        {!isViewer && (
                          <td className="px-3 py-1.5 text-right">
                            <div className="inline-flex items-center gap-1">
                              <Button
                                type="button"
                                variant="outline"
                                size="sm"
                                className="h-7 px-2 text-xs"
                                onClick={() => {
                                  setToastMsg(null);
                                  setReceiveDefaultItemId(it.id);
                                  setReceiveLotOpen(true);
                                }}
                              >
                                <Plus className="size-3" aria-hidden="true" />
                                Nhập lô
                              </Button>
                              <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                className="h-7 px-2 text-xs"
                                onClick={() => {
                                  setToastMsg(null);
                                  setEditingItem(it);
                                  setItemDrawerOpen(true);
                                }}
                              >
                                <Pencil className="size-3" aria-hidden="true" />
                                Sửa
                              </Button>
                            </div>
                          </td>
                        )}
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </Card>
        </div>
      )}

      {/* ===================================================================== */}
      {/* SUB-TAB 3: QUẢN LÝ LÔ & NGHIỆM THU 2429-BYT                            */}
      {/* ===================================================================== */}
      {effectiveSubTab === "lots" && (
        <div
          id="panel-inv-lots"
          role="tabpanel"
          aria-labelledby="tab-inv-lots"
          className="space-y-3"
        >
          <Card>
            <CardContent className="p-3">
              <div className="flex flex-wrap items-center gap-2">
                <div className="relative min-w-[200px]">
                  <Search
                    className="pointer-events-none absolute left-2.5 top-2.5 size-4 text-muted-foreground"
                    aria-hidden="true"
                  />
                  <Input
                    value={lotSearch}
                    onChange={(e) => setLotSearch(e.target.value)}
                    placeholder="Tìm số lô, SKU, tên hóa chất…"
                    className="h-9 pl-8 text-xs"
                    aria-label="Tìm kiếm lô hàng"
                  />
                </div>
                <Select
                  value={lotStatusFilter}
                  onChange={(e) => setLotStatusFilter(e.target.value)}
                  className="h-9 w-auto min-w-[175px] text-xs"
                  aria-label="Lọc trạng thái nghiệm thu"
                >
                  <option value="">Tất cả Trạng Thái</option>
                  {(Object.keys(LOT_QC_STATUS_META) as LotQcStatus[]).map((st) => (
                    <option key={st} value={st}>
                      {LOT_QC_STATUS_META[st].label}
                    </option>
                  ))}
                </Select>
                <Select
                  value={lotExpiryFilter}
                  onChange={(e) => setLotExpiryFilter(e.target.value)}
                  className="h-9 w-auto min-w-[155px] text-xs"
                  aria-label="Lọc trạng thái hạn dùng"
                >
                  <option value="">Mọi hạn sử dụng</option>
                  <option value="OK">Còn hạn</option>
                  <option value="EXPIRING_SOON">Cận HSD</option>
                  <option value="EXPIRED">Đã hết hạn</option>
                </Select>
              </div>
            </CardContent>
          </Card>

          <Card>
            <div
              className="overflow-x-auto focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-lg"
              tabIndex={0}
              role="region"
              aria-label="Danh sách lô kho FEFO và trạng thái nghiệm thu 2429-BYT"
            >
              <table className="w-full min-w-[960px] border-collapse text-[13px]">
                <thead>
                  <tr className="border-b border-border bg-muted/50 text-left text-xs font-semibold text-muted-foreground">
                    <th scope="col" className="h-9 px-3">Lô & FEFO</th>
                    <th scope="col" className="h-9 px-3">Vật tư / Hóa chất</th>
                    <th scope="col" className="h-9 px-3">HSD đóng / Mở nắp</th>
                    <th scope="col" className="h-9 px-3 text-right">Tồn kho</th>
                    {showFinancial && <th scope="col" className="h-9 px-3 text-right">Đơn giá</th>}
                    {showFinancial && <th scope="col" className="h-9 px-3 text-right">Thành tiền</th>}
                    <th scope="col" className="h-9 px-3">Kiểm nhập 2429</th>
                    {!isViewer && <th scope="col" className="h-9 px-3 text-right">Thao tác</th>}
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {lotsQuery.isLoading ? (
                    <tr>
                      <td
                        colSpan={(showFinancial ? 7 : 5) + (isViewer ? 0 : 1)}
                        className="py-10 text-center text-muted-foreground"
                      >
                        <Loader2 className="mr-2 inline size-4 animate-spin" aria-hidden="true" />
                        Đang tải danh sách lô kho…
                      </td>
                    </tr>
                  ) : filteredLots.length === 0 ? (
                    <tr>
                      <td
                        colSpan={(showFinancial ? 7 : 5) + (isViewer ? 0 : 1)}
                        className="py-10 text-center text-muted-foreground"
                      >
                        Không tìm thấy lô hàng nào phù hợp.
                      </td>
                    </tr>
                  ) : (
                    filteredLots.map((lot) => (
                      <tr key={lot.id} className="h-10 hover:bg-muted/35">
                        <td className="px-3 py-1.5 align-middle">
                          <div className="flex items-center gap-1.5">
                            <span className="font-semibold text-foreground">{lot.lot_number}</span>
                            {lot.fefo_rank === 1 && (
                              <Badge variant="success">#1 FEFO</Badge>
                            )}
                          </div>
                          {lot.pushed_qc_lots.length > 0 && (
                            <div className="mt-0.5 text-[11px] text-super font-medium">
                              LOT QC: {lot.pushed_qc_lots.map((q) => q.level).join(", ")}
                            </div>
                          )}
                        </td>
                        <td className="px-3 py-1.5 align-middle">
                          <div className="font-medium text-foreground">{lot.item_name}</div>
                          <div className="text-[11px] text-muted-foreground">
                            {lot.sku_code}
                            {lot.evidence_files.length > 0
                              ? ` · ${lot.evidence_files.length} tệp COA`
                              : ""}
                          </div>
                        </td>
                        <td className="px-3 py-1.5 align-middle">
                          <div className="flex items-center gap-1.5 tabular-nums text-xs">
                            <span>{formatDateVn(lot.effective_expiry_date)}</span>
                            <Badge variant={EXPIRY_STATUS_META[lot.expiry_status].variant}>
                              {EXPIRY_STATUS_META[lot.expiry_status].label}
                            </Badge>
                          </div>
                          {lot.open_date && (
                            <div className="text-[11px] text-super tabular-nums">
                              Mở nắp: {formatDateVn(lot.open_date)} → HSD{" "}
                              {formatDateVn(lot.open_expiry_date)}
                            </div>
                          )}
                        </td>
                        <td className="px-3 py-1.5 text-right align-middle font-semibold tabular-nums">
                          {formatQty(lot.qty_on_hand)}{" "}
                          <span className="text-xs font-normal text-muted-foreground">
                            {lot.item_unit}
                          </span>
                        </td>
                        {showFinancial && (
                          <td className="px-3 py-1.5 text-right align-middle tabular-nums text-foreground">
                            {formatVnd(lot.unit_price)}
                          </td>
                        )}
                        {showFinancial && (
                          <td className="px-3 py-1.5 text-right align-middle font-medium tabular-nums text-foreground">
                            {formatVnd(lot.line_total_value)}
                          </td>
                        )}
                        <td className="px-3 py-1.5 align-middle">
                          <Badge variant={LOT_QC_STATUS_META[lot.qc_status].variant}>
                            {LOT_QC_STATUS_META[lot.qc_status].label}
                          </Badge>
                        </td>
                        {!isViewer && (
                          <td className="px-3 py-1.5 text-right align-middle">
                            <div className="inline-flex items-center justify-end gap-1">
                              <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                className="h-7 px-2 text-xs"
                                onClick={() => {
                                  setStockCardLotId(lot.id);
                                  handleSelectSubTab("card");
                                }}
                                title="Xem Thẻ kho của lô"
                                aria-label={`Xem Thẻ kho của lô ${lot.lot_number}`}
                              >
                                <History className="size-3.5" aria-hidden="true" />
                              </Button>
                              {!isShiftOpsKtv && (
                                <Button
                                  type="button"
                                  variant="outline"
                                  size="sm"
                                  className="h-7 px-2 text-xs"
                                  onClick={() => setInspectLot(lot)}
                                >
                                  {canApprove ? "Nghiệm thu" : "COA"}
                                </Button>
                              )}
                              {lot.qty_on_hand > 0 && (
                                <Button type="button" variant="outline" size="sm" className="h-7 px-2 text-xs"
                                  onClick={() => setWarehousePanel({ kind: "incident", initialLot: lot })}>
                                  Báo hỏng/hết hạn
                                </Button>
                              )}
                              {lot.can_export && isShiftOpsKtv && (
                                <Button
                                  type="button"
                                  variant="outline"
                                  size="sm"
                                  className="h-7 px-2 text-xs"
                                  onClick={() => openTx("OPEN_VIAL", lot.id)}
                                >
                                  Mở nắp
                                </Button>
                              )}
                              {lot.can_export && (
                                <Button
                                  type="button"
                                  variant="outline"
                                  size="sm"
                                  className="h-7 px-2 text-xs"
                                  onClick={() => openTx("EXPORT", lot.id)}
                                >
                                  {isShiftOpsKtv ? "Xuất kho" : "Xuất FEFO"}
                                </Button>
                              )}
                            </div>
                          </td>
                        )}
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </Card>
        </div>
      )}

      {/* ===================================================================== */}
      {/* SUB-TAB 4: SỔ GIAO DỊCH BẤT BIẾN (INSERT-ONLY)                         */}
      {/* ===================================================================== */}
      {effectiveSubTab === "ledger" && (
        <div
          id="panel-inv-ledger"
          role="tabpanel"
          aria-labelledby="tab-inv-ledger"
          className="space-y-3"
        >
          <Card>
            <CardContent className="p-3">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <div className="flex flex-wrap items-center gap-2">
                  <Select
                    value={txTypeFilter}
                    onChange={(e) => {
                      setTxTypeFilter(e.target.value);
                      setTxPage(1);
                    }}
                    className="h-9 w-auto min-w-[165px] text-xs"
                    aria-label="Lọc loại giao dịch"
                  >
                    <option value="">Tất cả loại phiếu</option>
                    {(Object.keys(STOCK_TX_TYPE_META) as StockTxType[]).map((t) => (
                      <option key={t} value={t}>
                        {STOCK_TX_TYPE_META[t].label}
                      </option>
                    ))}
                  </Select>
                  <Select
                    value={txItemFilter}
                    onChange={(e) => {
                      setTxItemFilter(e.target.value);
                      setTxPage(1);
                    }}
                    className="h-9 w-auto min-w-[200px] text-xs"
                    aria-label="Lọc mặt hàng giao dịch"
                  >
                    <option value="">Tất cả vật tư / hóa chất</option>
                    {allItems.map((it) => (
                      <option key={it.id} value={it.id}>
                        [{it.sku_code}] {it.name}
                      </option>
                    ))}
                  </Select>
                </div>
                {!isViewer && !isShiftOpsKtv && (
                  <Badge variant="super">
                    <Lock className="size-3" aria-hidden="true" />
                    Sổ bất biến 3 lớp (chỉ ghi thêm — cấm sửa/xóa)
                  </Badge>
                )}
              </div>
            </CardContent>
          </Card>

          <Card>
            <div
              className="overflow-x-auto focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-lg"
              tabIndex={0}
              role="region"
              aria-label="Sổ giao dịch xuất nhập tồn bất biến"
            >
              <table className="w-full min-w-[940px] border-collapse text-[13px]">
                <thead>
                  <tr className="border-b border-border bg-muted/50 text-left text-xs font-semibold text-muted-foreground">
                    <th scope="col" className="h-9 px-3">Thời gian</th>
                    <th scope="col" className="h-9 px-3">Loại phiếu</th>
                    <th scope="col" className="h-9 px-3">Vật tư & Số lô</th>
                    <th scope="col" className="h-9 px-3 text-right">Biến động</th>
                    <th scope="col" className="h-9 px-3 text-right">Tồn sau GD</th>
                    {showFinancial && <th scope="col" className="h-9 px-3 text-right">Đơn giá chốt</th>}
                    {showFinancial && <th scope="col" className="h-9 px-3 text-right">Giá trị GD</th>}
                    <th scope="col" className="h-9 px-3">Người thực hiện & Lý do</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {ledgerQuery.isLoading ? (
                    <tr>
                      <td
                        colSpan={showFinancial ? 8 : 6}
                        className="py-10 text-center text-muted-foreground"
                      >
                        <Loader2 className="mr-2 inline size-4 animate-spin" aria-hidden="true" />
                        Đang tải sổ giao dịch kho…
                      </td>
                    </tr>
                  ) : !ledgerQuery.data?.items.length ? (
                    <tr>
                      <td
                        colSpan={showFinancial ? 8 : 6}
                        className="py-10 text-center text-muted-foreground"
                      >
                        Chưa có phát sinh giao dịch kho nào.
                      </td>
                    </tr>
                  ) : (
                    ledgerQuery.data.items.map((tx) => (
                      <tr key={tx.id} className="h-10 hover:bg-muted/35">
                        <td className="px-3 py-1.5 text-xs text-muted-foreground tabular-nums whitespace-nowrap">
                          {formatDateTimeVn(tx.created_at)}
                          {tx.ref_code && (
                            <div className="text-[11px] font-medium text-foreground">
                              {tx.ref_code}
                            </div>
                          )}
                        </td>
                        <td className="px-3 py-1.5">
                          <Badge variant={STOCK_TX_TYPE_META[tx.tx_type].variant}>
                            {STOCK_TX_TYPE_META[tx.tx_type].label}
                          </Badge>
                        </td>
                        <td className="px-3 py-1.5">
                          <div className="font-medium text-foreground">{tx.item_name}</div>
                          <div className="text-[11px] text-muted-foreground">
                            Lô {tx.lot_number} · {tx.sku_code}
                          </div>
                        </td>
                        <td
                          className={cn(
                            "px-3 py-1.5 text-right font-semibold tabular-nums",
                            tx.qty_delta > 0
                              ? "text-success"
                              : tx.qty_delta < 0
                                ? "text-destructive"
                                : "text-muted-foreground",
                          )}
                        >
                          {tx.qty_delta > 0 ? `+${formatQty(tx.qty_delta)}` : formatQty(tx.qty_delta)}{" "}
                          {tx.item_unit}
                        </td>
                        <td className="px-3 py-1.5 text-right font-semibold tabular-nums text-foreground">
                          {formatQty(tx.balance_after)} {tx.item_unit}
                        </td>
                        {showFinancial && (
                          <td className="px-3 py-1.5 text-right tabular-nums text-foreground">
                            {formatVnd(tx.unit_price_snapshot)}
                          </td>
                        )}
                        {showFinancial && (
                          <td className="px-3 py-1.5 text-right tabular-nums text-foreground">
                            {formatVnd(tx.tx_total_value)}
                          </td>
                        )}
                        <td className="px-3 py-1.5 text-xs">
                          <div className="font-medium text-foreground">
                            {tx.actor_name}
                            {tx.actor_employee_code ? ` (${tx.actor_employee_code})` : ""}
                          </div>
                          {tx.reason && (
                            <div className="text-[11px] text-muted-foreground line-clamp-1">
                              {tx.reason}
                            </div>
                          )}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </Card>

          {ledgerQuery.data && ledgerQuery.data.total > ledgerQuery.data.per_page && (
            <div className="flex items-center justify-between text-xs text-muted-foreground">
              <span className="tabular-nums">
                Tổng {ledgerQuery.data.total} giao dịch · Trang {txPage}
              </span>
              <div className="flex items-center gap-1.5">
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={txPage <= 1}
                  onClick={() => setTxPage((p) => Math.max(1, p - 1))}
                >
                  Trang trước
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  disabled={txPage * ledgerQuery.data.per_page >= ledgerQuery.data.total}
                  onClick={() => setTxPage((p) => p + 1)}
                >
                  Trang sau
                </Button>
              </div>
            </div>
          )}
        </div>
      )}

      {/* ===================================================================== */}
      {/* SUB-TAB 5: THẺ KHO & TRUY XUẤT THEO LÔ                                 */}
      {/* ===================================================================== */}
      {effectiveSubTab === "card" && (
        <div
          id="panel-inv-card"
          role="tabpanel"
          aria-labelledby="tab-inv-card"
          className="space-y-3"
        >
          <Card>
            <CardContent className="p-3.5 space-y-3">
              <div className="flex flex-col gap-2 sm:flex-row sm:items-center sm:justify-between">
                <div className="flex min-w-0 items-center gap-2 flex-1 max-w-xl">
                  <BookOpenCheck className="size-4 text-primary shrink-0" aria-hidden="true" />
                  <Select
                    value={stockCardLotId}
                    onChange={(e) => setStockCardLotId(e.target.value)}
                    className="h-9 text-xs"
                    aria-label="Chọn lô xem Thẻ kho"
                  >
                    <option value="">— Chọn lô để truy xuất Thẻ kho —</option>
                    {allLots.map((l) => (
                      <option key={l.id} value={l.id}>
                        [{l.sku_code}] {l.item_name} — Lô {l.lot_number} (Tồn:{" "}
                        {formatQty(l.qty_on_hand)} {l.item_unit})
                      </option>
                    ))}
                  </Select>
                </div>

                {selectedCardItem && <InventoryWarehouseCardButton item={selectedCardItem} canViewFinancial={showFinancial} />}
                {selectedCardLot && !isViewer && selectedCardLot.can_export && (
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => openTx("OPEN_VIAL", selectedCardLot.id)}
                    >
                      <PackageOpen className="size-3.5 text-super" aria-hidden="true" />
                      Mở nắp lô này
                    </Button>
                    <Button
                      type="button"
                      size="sm"
                      onClick={() => openTx("EXPORT", selectedCardLot.id)}
                    >
                      <ArrowUpFromLine className="size-3.5" aria-hidden="true" />
                      Xuất lô này
                    </Button>
                  </div>
                )}
              </div>

              {selectedCardLot && (
                <div className="grid grid-cols-2 gap-2.5 rounded-md border border-border bg-muted/25 p-3 text-xs sm:grid-cols-4">
                  <div>
                    <span className="text-muted-foreground">Số lô / Trạng thái</span>
                    <div className="mt-0.5 flex items-center gap-1.5">
                      <span className="font-semibold text-foreground">
                        {selectedCardLot.lot_number}
                      </span>
                      <Badge variant={LOT_QC_STATUS_META[selectedCardLot.qc_status].variant}>
                        {LOT_QC_STATUS_META[selectedCardLot.qc_status].label}
                      </Badge>
                    </div>
                  </div>
                  <div>
                    <span className="text-muted-foreground">HSD đóng nắp / Mở nắp</span>
                    <p className="mt-0.5 font-semibold text-foreground tabular-nums">
                      {formatDateVn(selectedCardLot.expiry_date)}
                      {selectedCardLot.open_expiry_date
                        ? ` (Mở: ${formatDateVn(selectedCardLot.open_expiry_date)})`
                        : ""}
                    </p>
                  </div>
                  <div>
                    <span className="text-muted-foreground">Tồn cuối kỳ hiện tại</span>
                    <p className="mt-0.5 font-semibold text-primary tabular-nums">
                      {formatQty(selectedCardLot.qty_on_hand)} {selectedCardLot.item_unit}
                    </p>
                  </div>
                  <div>
                    <span className="text-muted-foreground">
                      {showFinancial ? "Giá trị tồn lô" : "COA đính kèm"}
                    </span>
                    <p className="mt-0.5 font-semibold text-foreground tabular-nums">
                      {showFinancial
                        ? formatVnd(selectedCardLot.line_total_value)
                        : `${selectedCardLot.evidence_files.length} tệp COA`}
                    </p>
                  </div>
                </div>
              )}
            </CardContent>
          </Card>

          <Card>
            <div
              className="overflow-x-auto focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-lg"
              tabIndex={0}
              role="region"
              aria-label="Thẻ kho truy xuất theo lô"
            >
              <table className="w-full min-w-[780px] border-collapse text-[13px]">
                <thead>
                  <tr className="border-b border-border bg-muted/50 text-left text-xs font-semibold text-muted-foreground">
                    <th scope="col" className="h-9 px-3">STT</th>
                    <th scope="col" className="h-9 px-3">Thời điểm</th>
                    <th scope="col" className="h-9 px-3">Chứng từ</th>
                    <th scope="col" className="h-9 px-3">Nghiệp vụ</th>
                    <th scope="col" className="h-9 px-3 text-right">Nhập / Xuất</th>
                    <th scope="col" className="h-9 px-3 text-right">Tồn lũy kế</th>
                    <th scope="col" className="h-9 px-3">Người ghi & Diễn giải</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border">
                  {stockCardQuery.isLoading ? (
                    <tr>
                      <td colSpan={7} className="py-10 text-center text-muted-foreground">
                        <Loader2 className="mr-2 inline size-4 animate-spin" aria-hidden="true" />
                        Đang tải Thẻ kho theo lô…
                      </td>
                    </tr>
                  ) : !stockCardQuery.data?.items.length ? (
                    <tr>
                      <td colSpan={7} className="py-10 text-center text-muted-foreground">
                        Chưa có dòng thẻ kho nào cho lô đã chọn.
                      </td>
                    </tr>
                  ) : (
                    stockCardQuery.data.items.map((tx, idx) => (
                      <tr key={tx.id} className="h-10 hover:bg-muted/35">
                        <td className="px-3 py-1.5 text-xs text-muted-foreground tabular-nums">
                          {idx + 1}
                        </td>
                        <td className="px-3 py-1.5 text-xs tabular-nums whitespace-nowrap">
                          {formatDateTimeVn(tx.created_at)}
                        </td>
                        <td className="px-3 py-1.5 text-xs font-medium text-foreground">
                          {tx.ref_code ?? "—"}
                        </td>
                        <td className="px-3 py-1.5">
                          <Badge variant={STOCK_TX_TYPE_META[tx.tx_type].variant}>
                            {STOCK_TX_TYPE_META[tx.tx_type].label}
                          </Badge>
                        </td>
                        <td
                          className={cn(
                            "px-3 py-1.5 text-right font-semibold tabular-nums",
                            tx.qty_delta > 0
                              ? "text-success"
                              : tx.qty_delta < 0
                                ? "text-destructive"
                                : "text-muted-foreground",
                          )}
                        >
                          {tx.qty_delta > 0 ? `+${formatQty(tx.qty_delta)}` : formatQty(tx.qty_delta)}
                        </td>
                        <td className="px-3 py-1.5 text-right font-semibold tabular-nums text-foreground">
                          {formatQty(tx.balance_after)} {tx.item_unit}
                        </td>
                        <td className="px-3 py-1.5 text-xs">
                          <span className="font-medium text-foreground">{tx.actor_name}</span>
                          {tx.reason ? ` — ${tx.reason}` : ""}
                        </td>
                      </tr>
                    ))
                  )}
                </tbody>
              </table>
            </div>
          </Card>
        </div>
      )}

      {/* Drawers */}
      {warehousePanel && <InventoryWarehousePanel
        key={warehousePanel.kind} panel={warehousePanel} onOpen={setWarehousePanel}
        onClose={() => setWarehousePanel(null)} items={allItems} lots={allLots}
        isViewer={isViewer} canApprove={canApprove} canViewFinancial={showFinancial && !isViewer}
      />}
      {!isViewer && !isShiftOpsKtv && (
        <>
          <InventoryItemDrawer
            open={itemDrawerOpen}
            editing={editingItem}
            onClose={() => setItemDrawerOpen(false)}
            onSaved={(msg) => {
              setToastMsg(msg);
              invalidateAll();
            }}
          />

          <ReceiveLotDrawer
            open={receiveLotOpen}
            items={allItems}
            defaultItemId={receiveDefaultItemId}
            showFinancial={showFinancial}
            canApprove={canApprove}
            onClose={() => setReceiveLotOpen(false)}
            onSaved={(msg) => {
              setToastMsg(msg);
              invalidateAll();
            }}
          />

          <LotAcceptanceDrawer
            lot={activeInspectLot}
            isViewer={isViewer}
            canApprove={canApprove}
            showFinancial={showFinancial}
            onClose={() => setInspectLot(null)}
            onUpdated={(msg) => {
              setToastMsg(msg);
              invalidateAll();
            }}
          />
        </>
      )}

      {!isViewer && (
        <StockTransactionDrawer
          open={txDrawerOpen}
          initialTxType={txDrawerType}
          initialLotId={txDrawerLotId}
          lots={allLots}
          showFinancial={showFinancial}
          canApprove={canApprove}
          onClose={() => setTxDrawerOpen(false)}
          onSaved={(msg) => {
            setToastMsg(msg);
            invalidateAll();
          }}
        />
      )}
    </div>
  );
}
