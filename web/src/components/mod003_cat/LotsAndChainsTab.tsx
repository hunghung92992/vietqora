import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import {
  Copy,
  Link2,
  Lock,
  PackageCheck,
  Pencil,
  Plus,
  Search,
  ShieldCheck,
  SlidersHorizontal,
} from "lucide-react";

import {
  ChainFormDrawer,
  ControlLimitsDrawer,
  WestgardConfigDrawer,
} from "@/components/mod003_cat/ChainConfigDrawers";
import {
  CloneQcLotDrawer,
  QcLotFormDrawer,
} from "@/components/mod003_cat/QcLotDrawers";
import {
  DEPARTMENT_LABELS,
  EXPIRY_STATUS_META,
  QC_LEVEL_LABELS,
  TEST_DATA_TYPE_META,
  formatDateVn,
  formatNum,
} from "@/components/mod003_cat/constants";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { apiClient } from "@/lib/api";
import type { EquipmentDto, IqcChainDto, QcLotDto, TestCatalogDto } from "@/lib/types";
import { cn } from "@/lib/utils";

const EMPTY_LOTS: QcLotDto[] = [];
const EMPTY_CHAINS: IqcChainDto[] = [];
const EMPTY_EQUIPMENT: EquipmentDto[] = [];
const EMPTY_TESTS: TestCatalogDto[] = [];

interface LotsAndChainsTabProps {
  canManageCatalogs: boolean;
  canListEquipment: boolean;
}

export function LotsAndChainsTab({ canManageCatalogs, canListEquipment }: LotsAndChainsTabProps) {
  const canAddChain = canManageCatalogs && canListEquipment;
  // Bộ lọc cột Master (Lô QC)
  const [lotSearch, setLotSearch] = React.useState("");
  const [levelFilter, setLevelFilter] = React.useState("");
  const [sourceFilter, setSourceFilter] = React.useState<"ALL" | "INVENTORY" | "MANUAL">("ALL");
  const [expiryFilter, setExpiryFilter] = React.useState("");
  const [selectedLotId, setSelectedLotId] = React.useState<string | null>(null);

  // Drawers
  const [lotDrawerOpen, setLotDrawerOpen] = React.useState(false);
  const [editingLot, setEditingLot] = React.useState<QcLotDto | null>(null);
  const [cloneDrawerOpen, setCloneDrawerOpen] = React.useState(false);

  const [chainDrawerOpen, setChainDrawerOpen] = React.useState(false);
  const [editingChain, setEditingChain] = React.useState<IqcChainDto | null>(null);

  const [limitsDrawerChain, setLimitsDrawerChain] = React.useState<IqcChainDto | null>(null);
  const [westgardDrawerChain, setWestgardDrawerChain] = React.useState<IqcChainDto | null>(null);

  const lotsQuery = useQuery({
    queryKey: [
      "mod003-cat",
      "qc-lots",
      { lotSearch, levelFilter, sourceFilter, expiryFilter },
    ],
    queryFn: () =>
      apiClient.listQcLots({
        q: lotSearch.trim() || undefined,
        level: levelFilter || undefined,
        from_inventory:
          sourceFilter === "INVENTORY"
            ? true
            : sourceFilter === "MANUAL"
              ? false
              : undefined,
        expiry_state: expiryFilter || undefined,
      }),
  });

  const lots = lotsQuery.data ?? EMPTY_LOTS;
  const pendingLotIdRef = React.useRef<string | null>(null);

  // Tự chọn lô đầu tiên khi chưa có lựa chọn, bảo toàn lô mới tạo/clone khi refetch đang chạy
  React.useEffect(() => {
    if (lotsQuery.isFetching) return;
    if (pendingLotIdRef.current) {
      if (lots.some((l) => l.id === pendingLotIdRef.current)) {
        setSelectedLotId(pendingLotIdRef.current);
        pendingLotIdRef.current = null;
        return;
      }
      pendingLotIdRef.current = null;
    }
    if (lots.length === 0) {
      setSelectedLotId(null);
      return;
    }
    if (!selectedLotId || !lots.some((l) => l.id === selectedLotId)) {
      setSelectedLotId(lots[0].id);
    }
  }, [lots, lotsQuery.isFetching, selectedLotId]);

  function handleSelectNewLot(lot: QcLotDto) {
    pendingLotIdRef.current = lot.id;
    setLotSearch("");
    setLevelFilter("");
    setSourceFilter("ALL");
    setExpiryFilter("");
    setSelectedLotId(lot.id);
  }

  const selectedLot = React.useMemo(
    () => lots.find((l) => l.id === selectedLotId) ?? null,
    [lots, selectedLotId],
  );

  const chainsQuery = useQuery({
    queryKey: ["mod003-cat", "chains", { qc_lot_id: selectedLotId }],
    queryFn: () => apiClient.listIqcChains({ qc_lot_id: selectedLotId! }),
    enabled: Boolean(selectedLotId),
  });

  const equipmentQuery = useQuery({
    queryKey: ["mod014", "equipment", "catalogs-select"],
    queryFn: () => apiClient.listEquipment({}),
    enabled: canAddChain,
  });

  const testsQuery = useQuery({
    queryKey: ["mod003-cat", "tests", "catalogs-select"],
    queryFn: () => apiClient.listTestCatalogs({ is_active: true }),
    enabled: canAddChain,
  });

  const chains = chainsQuery.data ?? EMPTY_CHAINS;
  const chainColumnCount = canManageCatalogs ? 7 : 4;
  const equipmentList = equipmentQuery.data?.items ?? EMPTY_EQUIPMENT;
  const testList = testsQuery.data ?? EMPTY_TESTS;

  return (
    <div className="grid grid-cols-1 gap-4 lg:grid-cols-[32%_minmax(0,1fr)]">
      {/* ================================================================= */}
      {/* CỘT MASTER (32%) — DANH SÁCH LÔ QC ([Từ Kho], HSD, Clone Lô)      */}
      {/* ================================================================= */}
      <div className="flex min-w-0 flex-col rounded-lg border border-border bg-card">
        <div className="space-y-2 border-b border-border p-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h2 className="text-xs font-bold tracking-wide text-foreground uppercase">
              Lô vật liệu QC ({lots.length})
            </h2>
            {canManageCatalogs && (
              <Button
                type="button"
                size="sm"
                className="h-7 gap-1 px-2 text-xs"
                onClick={() => {
                  setEditingLot(null);
                  setLotDrawerOpen(true);
                }}
              >
                <Plus className="size-3.5" aria-hidden="true" />
                Thêm Lô QC
              </Button>
            )}
          </div>

          <div className="relative">
            <Search
              className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground"
              aria-hidden="true"
            />
            <Input
              value={lotSearch}
              onChange={(e) => setLotSearch(e.target.value)}
              placeholder="Tìm số lô, tên vật liệu…"
              className="h-8 pl-8 text-xs"
              aria-label="Tìm lô QC"
            />
          </div>

          <div className="grid grid-cols-3 gap-1.5">
            <select
              value={levelFilter}
              onChange={(e) => setLevelFilter(e.target.value)}
              aria-label="Lọc theo mức QC"
              className="h-7 min-w-0 rounded-md border border-input bg-card px-1.5 text-[11px]"
            >
              <option value="">Tất cả Mức</option>
              <option value="L1">L1</option>
              <option value="L2">L2</option>
              <option value="L3">L3</option>
            </select>
            <select
              value={sourceFilter}
              onChange={(e) =>
                setSourceFilter(e.target.value as "ALL" | "INVENTORY" | "MANUAL")
              }
              aria-label="Lọc theo nguồn lô QC"
              className="h-7 min-w-0 rounded-md border border-input bg-card px-1.5 text-[11px]"
            >
              <option value="ALL">Mọi nguồn</option>
              <option value="INVENTORY">Từ Kho</option>
              <option value="MANUAL">Tạo trực tiếp</option>
            </select>
            <select
              value={expiryFilter}
              onChange={(e) => setExpiryFilter(e.target.value)}
              aria-label="Lọc theo hạn sử dụng"
              className="h-7 min-w-0 rounded-md border border-input bg-card px-1.5 text-[11px]"
            >
              <option value="">Tất cả HSD</option>
              <option value="EXPIRING_SOON">Cận HSD</option>
              <option value="EXPIRED">Hết hạn</option>
            </select>
          </div>
        </div>

        <div className="max-h-[620px] divide-y divide-border overflow-y-auto">
          {lotsQuery.isLoading ? (
            <div className="px-3 py-8 text-center text-xs text-muted-foreground">
              Đang tải danh sách lô QC…
            </div>
          ) : lotsQuery.isError ? (
            <div className="px-3 py-8 text-center text-xs text-destructive">
              {(lotsQuery.error as Error)?.message || "Không tải được danh sách lô QC."}
            </div>
          ) : lots.length === 0 ? (
            <div className="px-3 py-8 text-center text-xs text-muted-foreground">
              Chưa có lô QC nào phù hợp bộ lọc.
            </div>
          ) : (
            lots.map((lot) => {
              const isSelected = lot.id === selectedLotId;
              const expMeta = EXPIRY_STATUS_META[lot.expiry_status];
              return (
                <button
                  key={lot.id}
                  type="button"
                  aria-pressed={isSelected}
                  onClick={() => setSelectedLotId(lot.id)}
                  className={cn(
                    "block w-full px-3 py-2.5 text-left transition-colors",
                    isSelected
                      ? "border-l-2 border-l-primary bg-primary/5"
                      : "hover:bg-muted/35",
                  )}
                >
                  <div className="flex flex-wrap items-center justify-between gap-1.5">
                    <span className="font-mono text-xs font-bold text-foreground">
                      {lot.lot_number}
                    </span>
                    <div className="flex flex-wrap items-center gap-1">
                      <Badge variant="outline" className="text-[10px]">
                        {lot.level}
                      </Badge>
                      {lot.from_inventory && (
                        <Badge variant="success" className="gap-0.5 text-[10px]">
                          <PackageCheck className="size-2.5" aria-hidden="true" />
                          Từ Kho
                        </Badge>
                      )}
                      <Badge variant={expMeta.variant} className="text-[10px]">
                        {expMeta.label}
                      </Badge>
                    </div>
                  </div>
                  <div className="mt-1 truncate text-xs font-medium text-foreground">
                    {lot.name}
                  </div>
                  <div className="mt-1 flex flex-wrap items-center justify-between gap-2 text-[11px] text-muted-foreground">
                    <span>
                      {DEPARTMENT_LABELS[lot.department] ?? lot.department} ·{" "}
                      <span className="tabular-nums">{lot.chains_count}</span> chuỗi
                    </span>
                    <span className="tabular-nums">
                      HSD: {formatDateVn(lot.effective_expiry_date)}
                    </span>
                  </div>
                </button>
              );
            })
          )}
        </div>
      </div>

      {/* ================================================================= */}
      {/* CỘT DETAIL (68%) — CHI TIẾT LÔ QC & CÁC CHUỖI NỘI KIỂM IQC        */}
      {/* ================================================================= */}
      <div className="min-w-0 space-y-3">
        {!selectedLot ? (
          <div className="flex min-h-[260px] items-center justify-center rounded-lg border border-dashed border-border bg-card p-6 text-xs text-muted-foreground">
            Chọn một Lô QC ở cột bên trái để xem chuỗi nội kiểm, mốc CLSI C24 và cấu hình luật Westgard.
          </div>
        ) : (
          <>
            {/* Thẻ thông tin Lô đang chọn */}
            <div className="rounded-lg border border-border bg-card p-3.5">
              <div className="flex flex-wrap items-start justify-between gap-3">
                <div className="space-y-1">
                  <div className="flex flex-wrap items-center gap-2">
                    <span className="font-mono text-sm font-bold text-foreground">
                      {selectedLot.lot_number}
                    </span>
                    <Badge variant="outline">{QC_LEVEL_LABELS[selectedLot.level]}</Badge>
                    {selectedLot.from_inventory && (
                      <Badge variant="success" className="gap-1">
                        <PackageCheck className="size-3" aria-hidden="true" />
                        Từ Kho
                        {selectedLot.inventory_qty_on_hand !== null
                          ? ` · Tồn ${formatNum(selectedLot.inventory_qty_on_hand, 1)}`
                          : ""}
                      </Badge>
                    )}
                    <Badge variant={EXPIRY_STATUS_META[selectedLot.expiry_status].variant}>
                      {EXPIRY_STATUS_META[selectedLot.expiry_status].label}
                    </Badge>
                  </div>
                  <div className="text-xs font-medium text-foreground">
                    {selectedLot.name}
                  </div>
                  <div className="flex flex-wrap gap-x-4 gap-y-1 text-[11px] text-muted-foreground tabular-nums">
                    <span>
                      Khoa: {DEPARTMENT_LABELS[selectedLot.department] ?? selectedLot.department}
                    </span>
                    {selectedLot.manufacturer && (
                      <span>Hãng: {selectedLot.manufacturer}</span>
                    )}
                    <span>HSD đóng nắp: {formatDateVn(selectedLot.closed_expiry_date)}</span>
                    {selectedLot.open_date && (
                      <span>Mở nắp: {formatDateVn(selectedLot.open_date)}</span>
                    )}
                    {selectedLot.open_expiry_date && (
                      <span>HSD mở nắp: {formatDateVn(selectedLot.open_expiry_date)}</span>
                    )}
                  </div>
                </div>

                {canManageCatalogs && (
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-8 gap-1 text-xs"
                      onClick={() => {
                        setEditingLot(selectedLot);
                        setLotDrawerOpen(true);
                      }}
                    >
                      <Pencil className="size-3.5" aria-hidden="true" />
                      Sửa Lô
                    </Button>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-8 gap-1 text-xs"
                      onClick={() => setCloneDrawerOpen(true)}
                    >
                      <Copy className="size-3.5" aria-hidden="true" />
                      Clone Lô
                    </Button>
                    {canAddChain && (
                      <Button
                        type="button"
                        size="sm"
                        className="h-8 gap-1 text-xs"
                        onClick={() => {
                          setEditingChain(null);
                          setChainDrawerOpen(true);
                        }}
                      >
                        <Plus className="size-3.5" aria-hidden="true" />
                        Thêm Chuỗi IQC
                      </Button>
                    )}
                  </div>
                )}
              </div>
            </div>

            {/* Bảng Chuỗi Nội kiểm gắn với Lô QC đang chọn */}
            <div className="overflow-hidden rounded-lg border border-border bg-card">
              <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-muted/20 px-3 py-2">
                <div className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
                  <Link2 className="size-3.5 text-primary" aria-hidden="true" />
                  <span>Chuỗi Nội kiểm ({chains.length})</span>
                </div>
              </div>

              <div
                className="overflow-x-auto focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                tabIndex={0}
                role="region"
                aria-label="Danh sách chuỗi nội kiểm theo lô QC"
              >
                <table className="w-full border-collapse text-left text-xs">
                  <thead>
                    <tr className="h-9 border-b border-border bg-muted/40 text-[11px] font-semibold text-muted-foreground">
                      <th scope="col" className="px-3">Thiết bị</th>
                      <th scope="col" className="px-3">Xét nghiệm</th>
                      <th scope="col" className="px-3 text-right">Mean / SD</th>
                      <th scope="col" className="px-3 text-right">±2SD</th>
                      {canManageCatalogs && (
                        <>
                          <th scope="col" className="px-3 text-right">CV%</th>
                          <th scope="col" className="px-3">Westgard</th>
                          <th scope="col" className="px-3 text-right">Cấu hình</th>
                        </>
                      )}
                    </tr>
                  </thead>
                  <tbody className="divide-y divide-border">
                    {chainsQuery.isLoading ? (
                      <tr>
                        <td colSpan={chainColumnCount} className="px-3 py-8 text-center text-muted-foreground">
                          Đang tải danh sách chuỗi nội kiểm…
                        </td>
                      </tr>
                    ) : chainsQuery.isError ? (
                      <tr>
                        <td colSpan={chainColumnCount} role="alert" className="px-3 py-8 text-center text-destructive">
                          {(chainsQuery.error as Error)?.message || "Không tải được danh sách chuỗi nội kiểm."}
                        </td>
                      </tr>
                    ) : chains.length === 0 ? (
                      <tr>
                        <td colSpan={chainColumnCount} className="px-3 py-8 text-center text-muted-foreground">
                          Lô QC này chưa có chuỗi nội kiểm nào.
                        </td>
                      </tr>
                    ) : (
                      chains.map((ch) => {
                        const lim = ch.active_limit;
                        const dec = ch.decimal_places ?? 2;
                        const typeMeta = TEST_DATA_TYPE_META[ch.data_type];
                        return (
                          <tr key={ch.id} className="h-10 hover:bg-muted/30">
                            <td className="px-3 whitespace-nowrap">
                              <div className="font-mono font-semibold text-foreground">
                                {ch.equipment_code}
                              </div>
                              <div className="max-w-[140px] truncate text-[10px] text-muted-foreground">
                                {ch.equipment_name}
                              </div>
                            </td>
                            <td className="px-3">
                              <div className="flex items-center gap-1.5">
                                <span className="font-mono font-semibold text-foreground">
                                  {ch.test_code}
                                </span>
                                <Badge variant={typeMeta.variant} className="text-[10px]">
                                  {typeMeta.shortLabel}
                                </Badge>
                              </div>
                              <div className="max-w-[180px] truncate text-[11px] text-muted-foreground">
                                {ch.test_name} {ch.unit ? `(${ch.unit})` : ""}
                              </div>
                            </td>
                            <td className="px-3 text-right tabular-nums whitespace-nowrap">
                              {lim ? (
                                <div className="flex items-center justify-end gap-1">
                                  {lim.is_locked_by_runs && (
                                    <span title={`Mốc khóa bất biến (${lim.in_use_runs_count} điểm IQC)`}>
                                      <Lock className="size-3 text-super" aria-hidden="true" />
                                    </span>
                                  )}
                                  <span className="font-semibold text-foreground">
                                    {formatNum(lim.target_mean, dec)}
                                  </span>
                                  <span className="text-muted-foreground">
                                    ± {formatNum(lim.target_sd, dec + 1)}
                                  </span>
                                </div>
                              ) : (
                                <span className="text-muted-foreground">Chưa thiết lập</span>
                              )}
                              {!canManageCatalogs && ch.data_type === "QUANT" && (
                                <button
                                  type="button"
                                  className="min-h-6 text-primary underline underline-offset-2"
                                  onClick={() => setLimitsDrawerChain(ch)}
                                  aria-label={`Xem lịch sử mốc QC của ${ch.test_code}`}
                                >
                                  Xem lịch sử
                                </button>
                              )}
                            </td>
                            <td className="px-3 text-right text-muted-foreground tabular-nums whitespace-nowrap">
                              {lim
                                ? `${formatNum(lim.lower_2sd, dec)} – ${formatNum(lim.upper_2sd, dec)}`
                                : "—"}
                            </td>
                            {canManageCatalogs && (
                              <>
                                <td className="px-3 text-right tabular-nums whitespace-nowrap">
                                  {lim?.cv_pct != null ? `${formatNum(lim.cv_pct, 2)}%` : "—"}
                                </td>
                                <td className="px-3 whitespace-nowrap">
                              <div className="flex flex-wrap items-center gap-1">
                                <Badge variant="outline" className="tabular-nums text-[10px]">
                                  {ch.westgard_rules_count} luật
                                </Badge>
                                {ch.across_level_enabled && (
                                  <Badge variant="outline" className="text-[10px]">
                                    Đa mức
                                  </Badge>
                                )}
                                {ch.auto_sigma_mode && (
                                  <Badge variant="super" className="text-[10px]">
                                    Auto-σ
                                  </Badge>
                                )}
                              </div>
                                </td>
                              <td className="px-3 text-right whitespace-nowrap">
                                <div className="inline-flex items-center gap-1">
                                  {ch.data_type === "QUANT" && (
                                    <Button
                                      type="button"
                                      variant="outline"
                                      size="sm"
                                      className="h-7 gap-1 px-2 text-[11px]"
                                      onClick={() => setLimitsDrawerChain(ch)}
                                    >
                                      <SlidersHorizontal className="size-3" aria-hidden="true" />
                                      Mốc C24
                                    </Button>
                                  )}
                                  <Button
                                    type="button"
                                    variant="outline"
                                    size="sm"
                                    className="h-7 gap-1 px-2 text-[11px]"
                                    onClick={() => setWestgardDrawerChain(ch)}
                                  >
                                    <ShieldCheck className="size-3" aria-hidden="true" />
                                    Westgard
                                  </Button>
                                  <Button
                                    type="button"
                                    variant="ghost"
                                    size="sm"
                                    className="h-7 px-1.5"
                                    onClick={() => {
                                      setEditingChain(ch);
                                      setChainDrawerOpen(true);
                                    }}
                                    aria-label={`Sửa chuỗi ${ch.test_code}`}
                                  >
                                    <Pencil className="size-3" aria-hidden="true" />
                                  </Button>
                                </div>
                              </td>
                              </>
                            )}
                          </tr>
                        );
                      })
                    )}
                  </tbody>
                </table>
              </div>
            </div>
          </>
        )}
      </div>

      {/* Drawers */}
      {canManageCatalogs && (
        <>
          <QcLotFormDrawer
            open={lotDrawerOpen}
            onClose={() => setLotDrawerOpen(false)}
            editingLot={editingLot}
            onSaved={handleSelectNewLot}
          />
          <CloneQcLotDrawer
            open={cloneDrawerOpen}
            onClose={() => setCloneDrawerOpen(false)}
            sourceLot={selectedLot}
            sourceChains={chains}
            onCloned={handleSelectNewLot}
          />
          <ChainFormDrawer
            open={chainDrawerOpen}
            onClose={() => setChainDrawerOpen(false)}
            qcLot={selectedLot}
            editingChain={editingChain}
            equipmentList={equipmentList}
            testList={testList}
          />
          <WestgardConfigDrawer
            open={Boolean(westgardDrawerChain)}
            onClose={() => setWestgardDrawerChain(null)}
            chain={westgardDrawerChain}
            isViewer={false}
          />
        </>
      )}
      <ControlLimitsDrawer
        open={Boolean(limitsDrawerChain)}
        onClose={() => setLimitsDrawerChain(null)}
        chain={limitsDrawerChain}
        isViewer={!canManageCatalogs}
      />
    </div>
  );
}
