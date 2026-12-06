import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  CheckCircle2,
  Inbox,
  Lock,
  Pencil,
  Play,
  Plus,
  Search,
  Trash2,
  Zap,
} from "lucide-react";

import {
  TEST_DATA_TYPE_META,
  formatDateTimeVn,
  formatNum,
} from "@/components/mod003_cat/constants";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { ApiError, apiClient } from "@/lib/api";
import type {
  CreateLisMapRequest,
  DryRunLisMapResponse,
  EquipmentDto,
  LisDeviceTestMapDto,
  LisUnmappedMessageDto,
  TestCatalogDto,
  UpdateLisMapRequest,
} from "@/lib/types";
import { cn } from "@/lib/utils";

const EMPTY_MAPS: LisDeviceTestMapDto[] = [];
const EMPTY_UNMAPPED: LisUnmappedMessageDto[] = [];
const EMPTY_EQUIPMENT: EquipmentDto[] = [];
const EMPTY_TESTS: TestCatalogDto[] = [];

interface LisMappingTabProps {
  canManageLis: boolean;
  canListEquipment: boolean;
}

export function LisMappingTab({ canManageLis, canListEquipment }: LisMappingTabProps) {
  const queryClient = useQueryClient();
  const canEditMaps = canManageLis && canListEquipment;
  const showMapActions = canListEquipment || canManageLis;
  const columnCount = showMapActions ? 7 : 6;

  const [equipmentFilter, setEquipmentFilter] = React.useState("");
  const [search, setSearch] = React.useState("");
  const [onlyUnresolved, setOnlyUnresolved] = React.useState(true);

  // Drawer Mapping
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [editingMap, setEditingMap] = React.useState<LisDeviceTestMapDto | null>(null);
  const [prefillEquipmentId, setPrefillEquipmentId] = React.useState<string | null>(null);
  const [prefillLisCode, setPrefillLisCode] = React.useState<string | null>(null);
  const [deletingMap, setDeletingMap] = React.useState<LisDeviceTestMapDto | null>(null);
  const [deleteError, setDeleteError] = React.useState<string | null>(null);

  // Dry-Run state
  const [dryEqId, setDryEqId] = React.useState("");
  const [dryLisCode, setDryLisCode] = React.useState("");
  const [dryRawValue, setDryRawValue] = React.useState("100");
  const [drySampleId, setDrySampleId] = React.useState("QC-L1-01");
  const [dryResult, setDryResult] = React.useState<DryRunLisMapResponse | null>(null);
  const [dryError, setDryError] = React.useState<string | null>(null);

  const equipmentQuery = useQuery({
    queryKey: ["mod014", "equipment", "catalogs-lis-select"],
    queryFn: () => apiClient.listEquipment({}),
    enabled: canListEquipment,
  });
  const testsQuery = useQuery({
    queryKey: ["mod003-cat", "tests", "catalogs-lis-select"],
    queryFn: () => apiClient.listTestCatalogs({ is_active: true }),
    enabled: canEditMaps,
  });
  const mapsQuery = useQuery({
    queryKey: ["mod003-cat", "lis-maps", { equipmentFilter, search }],
    queryFn: () =>
      apiClient.listLisMaps({
        equipment_id: equipmentFilter || undefined,
        q: search.trim() || undefined,
      }),
  });
  const unmappedQuery = useQuery({
    queryKey: ["mod003-cat", "lis-unmapped", { equipmentFilter, onlyUnresolved }],
    queryFn: () =>
      apiClient.listLisUnmapped({
        equipment_id: equipmentFilter || undefined,
        only_unresolved: onlyUnresolved,
      }),
  });

  const equipmentList = equipmentQuery.data?.items ?? EMPTY_EQUIPMENT;
  const testList = testsQuery.data ?? EMPTY_TESTS;
  const maps = mapsQuery.data ?? EMPTY_MAPS;
  const unmapped = unmappedQuery.data ?? EMPTY_UNMAPPED;

  React.useEffect(() => {
    if (!dryEqId && equipmentList.length > 0) {
      setDryEqId(equipmentList[0].id);
    }
  }, [dryEqId, equipmentList]);

  const deleteMutation = useMutation({
    mutationFn: (id: string) => apiClient.deleteLisMap(id),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "lis-maps"] });
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "lis-unmapped"] });
      setDeleteError(null);
      setDeletingMap(null);
    },
    onError: (err) => {
      if (err instanceof ApiError) setDeleteError(err.detail);
      else if (err instanceof Error) setDeleteError(err.message);
      else setDeleteError("Không thể xóa cấu hình ánh xạ LIS.");
      setDeletingMap(null);
    },
  });

  const dryRunMutation = useMutation({
    mutationFn: async () => {
      if (!dryEqId) throw new Error("Vui lòng chọn thiết bị chạy thử.");
      if (!dryLisCode.trim()) throw new Error("Vui lòng nhập mã xét nghiệm từ máy (LIS).");
      if (!dryRawValue.trim()) throw new Error("Vui lòng nhập giá trị thô cần kiểm thử.");
      return apiClient.dryRunLisMap({
        equipment_id: dryEqId,
        lis_test_code: dryLisCode.trim(),
        raw_value: dryRawValue.trim(),
        sample_id: drySampleId.trim() || undefined,
      });
    },
    onSuccess: (res) => {
      setDryError(null);
      setDryResult(res);
    },
    onError: (err) => {
      setDryResult(null);
      if (err instanceof ApiError) setDryError(err.detail);
      else if (err instanceof Error) setDryError(err.message);
      else setDryError("Không thể thực hiện chạy thử Dry-Run.");
    },
  });

  function openQuickMap(msg: LisUnmappedMessageDto) {
    setEditingMap(null);
    setPrefillEquipmentId(msg.equipment_id);
    setPrefillLisCode(msg.unmapped_code ?? "");
    setDrawerOpen(true);
  }

  return (
    <div className="space-y-4">
      {/* Thanh công cụ & Cảnh báo quyền MANAGE_LIS_BRIDGE_SANDBOX */}
      {deleteError && (
        <div
          role="alert"
          className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive"
        >
          {deleteError}
        </div>
      )}
      <div className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-border bg-card p-3">
        <div className="flex min-w-0 flex-[1_1_28rem] flex-wrap items-center gap-2">
          <div className="relative w-full sm:w-auto sm:min-w-[200px] sm:flex-1">
            <Search
              className="pointer-events-none absolute top-1/2 left-2.5 size-3.5 -translate-y-1/2 text-muted-foreground"
              aria-hidden="true"
            />
            <Input
              value={search}
              onChange={(e) => setSearch(e.target.value)}
              placeholder="Tìm mã LIS, tên xét nghiệm, thiết bị…"
              className="h-8 pl-8 text-xs"
              aria-label="Tìm ánh xạ LIS"
            />
          </div>

          {canListEquipment && <select
            value={equipmentFilter}
            onChange={(e) => setEquipmentFilter(e.target.value)}
            aria-label="Lọc theo thiết bị"
            className="h-8 w-full max-w-full rounded-md border border-input bg-card px-2.5 text-xs sm:w-auto"
          >
            <option value="">Tất cả Thiết bị</option>
            {equipmentList.map((eq) => (
              <option key={eq.id} value={eq.id}>
                {eq.code} — {eq.name}
              </option>
            ))}
          </select>}
        </div>

        <div className="flex items-center gap-2">
          {!canManageLis && (
            <Badge variant="outline" className="gap-1 text-[11px]">
              <Lock className="size-3" aria-hidden="true" />
              Cần quyền Cấu hình LIS để sửa ánh xạ
            </Badge>
          )}
          {canEditMaps && (
            <Button
              type="button"
              size="sm"
              className="h-8 gap-1.5 text-xs"
              onClick={() => {
                setEditingMap(null);
                setPrefillEquipmentId(equipmentFilter || null);
                setPrefillLisCode(null);
                setDrawerOpen(true);
              }}
            >
              <Plus className="size-3.5" aria-hidden="true" />
              Thêm Ánh xạ LIS
            </Button>
          )}
        </div>
      </div>

      {/* Bảng Mapping Thiết bị <-> Danh mục Xét nghiệm */}
      <div className="overflow-hidden rounded-lg border border-border bg-card">
        <div
          className="overflow-x-auto focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          tabIndex={0}
          role="region"
          aria-label="Bảng ánh xạ mã LIS từ thiết bị sang danh mục xét nghiệm"
        >
          <table className="w-full border-collapse text-left text-xs">
            <thead>
              <tr className="h-9 border-b border-border bg-muted/40 text-[11px] font-semibold text-muted-foreground">
                <th scope="col" className="px-3">Thiết bị</th>
                <th scope="col" className="px-3">Mã LIS từ máy</th>
                <th scope="col" className="px-3">Tên Xét Nghiệm</th>
                <th scope="col" className="px-3 text-right">Hệ số quy đổi</th>
                <th scope="col" className="px-3">Mẫu nhận diện QC</th>
                <th scope="col" className="px-3">Trạng thái</th>
                {showMapActions && <th scope="col" className="px-3 text-right">Thao tác</th>}
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {mapsQuery.isLoading ? (
                <tr>
                  <td colSpan={columnCount} className="px-3 py-8 text-center text-muted-foreground">
                    Đang tải bảng ánh xạ LIS…
                  </td>
                </tr>
              ) : mapsQuery.isError ? (
                <tr>
                  <td colSpan={columnCount} role="alert" className="px-3 py-8 text-center text-destructive">
                    {(mapsQuery.error as Error)?.message || "Không tải được bảng ánh xạ LIS."}
                  </td>
                </tr>
              ) : maps.length === 0 ? (
                <tr>
                  <td colSpan={columnCount} className="px-3 py-8 text-center text-muted-foreground">
                    {canEditMaps
                      ? "Chưa có cấu hình ánh xạ LIS nào. Nhấn \"Thêm Ánh xạ LIS\" để thiết lập mã xét nghiệm từ máy phân tích."
                      : "Chưa có cấu hình ánh xạ LIS nào."}
                  </td>
                </tr>
              ) : (
                maps.map((m) => (
                  <tr key={m.id} className="h-10 hover:bg-muted/30">
                    <td className="px-3 whitespace-nowrap">
                      <span className="font-mono font-semibold text-foreground">
                        {m.equipment_code}
                      </span>{" "}
                      <span className="text-muted-foreground">{m.equipment_name}</span>
                    </td>
                    <td className="px-3 font-mono font-bold text-primary whitespace-nowrap">
                      {m.lis_test_code}
                    </td>
                    <td className="px-3">
                      <div className="flex items-center gap-1.5">
                        <span className="font-mono font-semibold">{m.test_code}</span>
                        <span>{m.test_name}</span>
                        <Badge variant={TEST_DATA_TYPE_META[m.test_data_type].variant} className="text-[10px]">
                          {TEST_DATA_TYPE_META[m.test_data_type].shortLabel}
                        </Badge>
                      </div>
                    </td>
                    <td className="px-3 text-right font-mono tabular-nums whitespace-nowrap">
                      ×{m.conversion_factor}
                    </td>
                    <td className="px-3 font-mono text-muted-foreground whitespace-nowrap">
                      {m.qc_sample_pattern || "Mọi mẫu QC"}
                    </td>
                    <td className="px-3 whitespace-nowrap">
                      <Badge variant={m.is_active ? "success" : "secondary"}>
                        {m.is_active ? "Đang bật" : "Tạm tắt"}
                      </Badge>
                    </td>
                    {showMapActions && (
                      <td className="px-3 text-right whitespace-nowrap">
                        <div className="inline-flex items-center gap-1">
                          {canListEquipment && <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            className="h-7 gap-1 px-2 text-[11px]"
                            onClick={() => {
                              setDryEqId(m.equipment_id);
                              setDryLisCode(m.lis_test_code);
                              setDryResult(null);
                              setDryError(null);
                            }}
                          >
                            <Play className="size-3" aria-hidden="true" />
                            Thử
                          </Button>}
                          {canEditMaps && (
                              <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                className="h-7 px-1.5"
                                onClick={() => {
                                  setEditingMap(m);
                                  setPrefillEquipmentId(null);
                                  setPrefillLisCode(null);
                                  setDrawerOpen(true);
                                }}
                                aria-label={`Sửa ánh xạ ${m.lis_test_code}`}
                              >
                                <Pencil className="size-3" aria-hidden="true" />
                              </Button>
                          )}
                          {canManageLis && (
                              <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                className="h-7 px-1.5 text-destructive hover:text-destructive"
                                onClick={() => setDeletingMap(m)}
                                aria-label={`Xóa ánh xạ ${m.lis_test_code}`}
                              >
                                <Trash2 className="size-3" aria-hidden="true" />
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
      </div>

      {/* Khối dưới 2 cột: Hộp thư Unmapped Inbox & Bộ chạy thử Dry-Run */}
      <div className={cn("grid grid-cols-1 gap-4", canListEquipment && "lg:grid-cols-2")}>
        {/* Cột 1: Unmapped Inbox */}
        <div className="flex min-w-0 flex-col rounded-lg border border-border bg-card">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-muted/20 px-3.5 py-2.5">
            <div className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
              <Inbox className="size-4 text-warning" aria-hidden="true" />
              <span>Hộp thư Mã chưa ánh xạ ({unmapped.length})</span>
            </div>
            <label className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
              <input
                type="checkbox"
                checked={onlyUnresolved}
                onChange={(e) => setOnlyUnresolved(e.target.checked)}
                className="size-3.5 accent-primary"
              />
              Chỉ hiện mã chưa xử lý
            </label>
          </div>

          <div className="max-h-[340px] divide-y divide-border overflow-y-auto">
            {unmappedQuery.isLoading ? (
              <div className="px-3.5 py-8 text-center text-xs text-muted-foreground">
                Đang tải hộp thư Unmapped Inbox…
              </div>
            ) : unmappedQuery.isError ? (
              <div role="alert" className="px-3.5 py-8 text-center text-xs text-destructive">
                {(unmappedQuery.error as Error)?.message || "Không tải được hộp thư Unmapped Inbox."}
              </div>
            ) : unmapped.length === 0 ? (
              <div className="px-3.5 py-8 text-center text-xs text-muted-foreground">
                Không có bản tin chưa ánh xạ nào từ máy xét nghiệm.
              </div>
            ) : (
              unmapped.map((msg) => (
                <div key={msg.id} className="space-y-1.5 px-3.5 py-2.5 text-xs">
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex flex-wrap items-center gap-1.5">
                      <span className="font-mono font-semibold text-foreground">
                        {msg.equipment_code}
                      </span>
                      <Badge variant="warning" className="font-mono text-[10px]">
                        {msg.unmapped_code || "KHÔNG RÕ MÃ"}
                      </Badge>
                      {msg.already_mapped && (
                        <Badge variant="success" className="text-[10px]">
                          Đã có ánh xạ
                        </Badge>
                      )}
                    </div>
                    <div className="flex items-center gap-2">
                      <span className="text-[10px] text-muted-foreground tabular-nums">
                        {formatDateTimeVn(msg.ingested_at)}
                      </span>
                      {canEditMaps && !msg.already_mapped && msg.unmapped_code && (
                        <Button
                          type="button"
                          variant="outline"
                          size="sm"
                          className="h-6 gap-1 px-2 text-[11px]"
                          onClick={() => openQuickMap(msg)}
                        >
                          <Zap className="size-3" aria-hidden="true" />
                          Ánh xạ nhanh
                        </Button>
                      )}
                    </div>
                  </div>
                  <div className="truncate rounded bg-muted/40 px-2 py-1 font-mono text-[11px] text-muted-foreground">
                    {msg.raw_payload}
                  </div>
                </div>
              ))
            )}
          </div>
        </div>

        {/* Cột 2: Chạy thử Dry-Run (Chỉ đọc — không ghi DB) */}
        {canListEquipment && <div className="min-w-0 rounded-lg border border-border bg-card">
          <div className="flex flex-wrap items-center justify-between gap-2 border-b border-border bg-muted/20 px-3.5 py-2.5">
            <div className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
              <Play className="size-4 text-primary" aria-hidden="true" />
              <span>Chạy thử ánh xạ & chuyển đổi đơn vị (Dry-Run)</span>
            </div>
            <Badge variant="outline" className="text-[10px]">
              Chỉ đọc · Không ghi CSDL
            </Badge>
          </div>

          <form
            className="space-y-3 p-3.5"
            onSubmit={(e) => {
              e.preventDefault();
              if (dryRunMutation.isPending) return;
              dryRunMutation.mutate();
            }}
          >
            <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
              <div className="space-y-1">
                <Label htmlFor="dry-eq" className="text-xs">
                  Thiết bị *
                </Label>
                <select
                  id="dry-eq"
                  value={dryEqId}
                  onChange={(e) => setDryEqId(e.target.value)}
                  className="h-8 w-full rounded-md border border-input bg-card px-2 text-xs"
                  required
                >
                  <option value="">— Chọn thiết bị —</option>
                  {equipmentList.map((eq) => (
                    <option key={eq.id} value={eq.id}>
                      {eq.code} — {eq.name}
                    </option>
                  ))}
                </select>
              </div>
              <div className="space-y-1">
                <Label htmlFor="dry-code" className="text-xs">
                  Mã LIS từ máy *
                </Label>
                <Input
                  id="dry-code"
                  value={dryLisCode}
                  onChange={(e) => setDryLisCode(e.target.value)}
                  placeholder="VD: GLU_HOST"
                  className="h-8 font-mono text-xs"
                  required
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor="dry-raw" className="text-xs">
                  Giá trị thô từ máy *
                </Label>
                <Input
                  id="dry-raw"
                  value={dryRawValue}
                  onChange={(e) => setDryRawValue(e.target.value)}
                  placeholder="VD: 100 hoặc POS 2+"
                  className="h-8 font-mono text-xs tabular-nums"
                  required
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor="dry-sample" className="text-xs">
                  Mã mẫu QC kiểm khớp (tùy chọn)
                </Label>
                <Input
                  id="dry-sample"
                  value={drySampleId}
                  onChange={(e) => setDrySampleId(e.target.value)}
                  placeholder="VD: QC-L1-01"
                  className="h-8 font-mono text-xs"
                />
              </div>
            </div>

            <div className="flex justify-end">
              <Button
                type="submit"
                size="sm"
                className="h-8 gap-1.5 text-xs"
                disabled={dryRunMutation.isPending}
              >
                <Play className="size-3.5" aria-hidden="true" />
                {dryRunMutation.isPending ? "Đang chạy thử…" : "Chạy thử Dry-Run"}
              </Button>
            </div>

            {dryError && (
              <div
                role="alert"
                className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive"
              >
                {dryError}
              </div>
            )}

            {dryResult && (() => {
              const dryHasWarning =
                !dryResult.matched ||
                (dryResult.test_data_type === "QUANT" &&
                  dryResult.converted_numeric === null) ||
                dryResult.scale_matched === false ||
                dryResult.sample_pattern_matched === false;
              return (
              <div
                className={`space-y-2.5 rounded-md border p-3 text-xs ${
                  !dryHasWarning
                    ? "border-success/40 bg-success/5"
                    : "border-warning/40 bg-warning/10"
                }`}
              >
                <div className="flex items-start gap-2">
                  {!dryHasWarning ? (
                    <CheckCircle2 className="mt-0.5 size-4 shrink-0 text-success" aria-hidden="true" />
                  ) : (
                    <AlertTriangle className="mt-0.5 size-4 shrink-0 text-warning" aria-hidden="true" />
                  )}
                  <div className="space-y-1">
                    <div className="font-semibold text-foreground">{dryResult.message}</div>
                    {dryResult.matched && (
                      <div className="flex flex-wrap items-center gap-2 text-[11px]">
                        <span>
                          Giá trị thô:{" "}
                          <strong className="font-mono tabular-nums">{dryResult.raw_value}</strong>
                        </span>
                        <span>→</span>
                        <span>
                          Sau quy đổi:{" "}
                          <strong className="font-mono text-primary tabular-nums">
                            {dryResult.converted_display ?? "—"}
                          </strong>
                        </span>
                        {dryResult.scale_matched !== null && (
                          <Badge
                            variant={dryResult.scale_matched ? "success" : "destructive"}
                            className="text-[10px]"
                          >
                            {dryResult.scale_matched
                              ? "Hợp lệ theo thang bậc"
                              : "Ngoài thang bậc"}
                          </Badge>
                        )}
                        {dryResult.sample_pattern_matched !== null && (
                          <Badge
                            variant={dryResult.sample_pattern_matched ? "success" : "destructive"}
                            className="text-[10px]"
                          >
                            {dryResult.sample_pattern_matched
                              ? "Khớp mẫu QC"
                              : "Không khớp mẫu QC"}
                          </Badge>
                        )}
                      </div>
                    )}
                  </div>
                </div>

                {dryResult.matched && (
                  <div className="space-y-1">
                    <div className="text-[11px] font-semibold text-muted-foreground">
                      Chuỗi IQC đang hoạt động khớp thiết bị & xét nghiệm ({dryResult.matched_chains.length}):
                    </div>
                    {dryResult.matched_chains.length === 0 ? (
                      <div className="text-[11px] text-muted-foreground">
                        Chưa có chuỗi IQC nào đang mở cho thiết bị & xét nghiệm này.
                      </div>
                    ) : (
                      <div className="space-y-1">
                        {dryResult.matched_chains.map((ch) => (
                          <div
                            key={ch.chain_id}
                            className="flex flex-wrap items-center justify-between gap-2 rounded border border-border bg-card px-2.5 py-1.5 text-[11px]"
                          >
                            <div>
                              <span className="font-mono font-semibold">{ch.qc_lot_number}</span>{" "}
                              <span className="text-muted-foreground">
                                (Mức {ch.level_no})
                              </span>
                              {ch.is_lot_expired && (
                                <Badge variant="destructive" className="ml-1.5 text-[10px]">
                                  Lô hết hạn
                                </Badge>
                              )}
                            </div>
                            <div className="tabular-nums text-muted-foreground">
                              {ch.target_mean !== null && ch.target_sd !== null
                                ? `Mean ${formatNum(ch.target_mean, 2)} ± ${formatNum(ch.target_sd, 3)}`
                                : "Chưa có mốc"}
                              {ch.preview_z_score !== null && (
                                <span className="ml-2 font-mono font-bold text-foreground">
                                  Z = {ch.preview_z_score >= 0 ? "+" : ""}
                                  {formatNum(ch.preview_z_score, 2)}
                                </span>
                              )}
                            </div>
                          </div>
                        ))}
                      </div>
                    )}
                  </div>
                )}
              </div>
              );
            })()}
          </form>
        </div>}
      </div>

      {/* Drawer tạo/sửa Mapping LIS */}
      {canEditMaps && (
        <LisMapFormDrawer
          open={drawerOpen}
          onClose={() => setDrawerOpen(false)}
          editingMap={editingMap}
          prefillEquipmentId={prefillEquipmentId}
          prefillLisCode={prefillLisCode}
          equipmentList={equipmentList}
          testList={testList}
        />
      )}

      {canManageLis && (
        <ConfirmDialog
          open={Boolean(deletingMap)}
          onClose={() => setDeletingMap(null)}
          onConfirm={() => {
            if (deletingMap) deleteMutation.mutate(deletingMap.id);
          }}
          title="Xóa cấu hình ánh xạ LIS"
          description={
            deletingMap
              ? `Bạn chắc chắn muốn xóa ánh xạ mã '${deletingMap.lis_test_code}' (${deletingMap.equipment_code} → ${deletingMap.test_code})?`
              : ""
          }
          confirmLabel="Xóa ánh xạ"
          destructive
          busy={deleteMutation.isPending}
        />
      )}
    </div>
  );
}

// =============================================================================
// Drawer Tạo / Sửa Mapping LIS
// =============================================================================

interface LisMapFormDrawerProps {
  open: boolean;
  onClose: () => void;
  editingMap: LisDeviceTestMapDto | null;
  prefillEquipmentId: string | null;
  prefillLisCode: string | null;
  equipmentList: EquipmentDto[];
  testList: TestCatalogDto[];
}

function LisMapFormDrawer({
  open,
  onClose,
  editingMap,
  prefillEquipmentId,
  prefillLisCode,
  equipmentList,
  testList,
}: LisMapFormDrawerProps) {
  const queryClient = useQueryClient();
  const isEdit = Boolean(editingMap);

  const [equipmentId, setEquipmentId] = React.useState("");
  const [lisTestCode, setLisTestCode] = React.useState("");
  const [testId, setTestId] = React.useState("");
  const [conversionFactor, setConversionFactor] = React.useState("1");
  const [qcSamplePattern, setQcSamplePattern] = React.useState("");
  const [isActive, setIsActive] = React.useState(true);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const prevOpenRef = React.useRef(false);
  const lastKeyRef = React.useRef<string>("");

  React.useEffect(() => {
    const key = `${editingMap?.id ?? "new"}:${prefillEquipmentId ?? ""}:${prefillLisCode ?? ""}`;
    const justOpened = open && !prevOpenRef.current;
    const keyChanged = open && key !== lastKeyRef.current;
    prevOpenRef.current = open;
    if (!justOpened && !keyChanged) return;
    lastKeyRef.current = key;

    setErrorMsg(null);
    if (editingMap) {
      setEquipmentId(editingMap.equipment_id);
      setLisTestCode(editingMap.lis_test_code);
      setTestId(editingMap.test_id);
      setConversionFactor(String(editingMap.conversion_factor));
      setQcSamplePattern(editingMap.qc_sample_pattern ?? "");
      setIsActive(editingMap.is_active);
    } else {
      setEquipmentId(prefillEquipmentId || equipmentList[0]?.id || "");
      setLisTestCode(prefillLisCode ?? "");
      setTestId(testList[0]?.id ?? "");
      setConversionFactor("1");
      setQcSamplePattern("QC*");
      setIsActive(true);
    }
  }, [open, editingMap, prefillEquipmentId, prefillLisCode, equipmentList, testList]);

  const saveMutation = useMutation({
    mutationFn: async () => {
      const code = lisTestCode.trim();
      if (!code) throw new Error("Vui lòng nhập mã xét nghiệm từ máy (LIS).");
      const factor = Number(conversionFactor.replace(",", "."));
      if (!Number.isFinite(factor) || factor <= 0) {
        throw new Error("Hệ số chuyển đổi đơn vị phải lớn hơn 0.");
      }

      if (!testId) throw new Error("Vui lòng chọn Tên Xét Nghiệm.");

      if (editingMap) {
        const payload: UpdateLisMapRequest = {
          lis_test_code: code,
          test_id: testId,
          conversion_factor: factor,
          qc_sample_pattern: qcSamplePattern.trim() || null,
          is_active: isActive,
        };
        return apiClient.updateLisMap(editingMap.id, payload);
      }

      if (!equipmentId) throw new Error("Vui lòng chọn thiết bị.");
      const payload: CreateLisMapRequest = {
        equipment_id: equipmentId,
        lis_test_code: code,
        test_id: testId,
        conversion_factor: factor,
        qc_sample_pattern: qcSamplePattern.trim() || null,
        is_active: isActive,
      };
      return apiClient.createLisMap(payload);
    },
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "lis-maps"] });
      queryClient.invalidateQueries({ queryKey: ["mod003-cat", "lis-unmapped"] });
      onClose();
    },
    onError: (err) => {
      if (err instanceof ApiError) setErrorMsg(err.detail);
      else if (err instanceof Error) setErrorMsg(err.message);
      else setErrorMsg("Không thể lưu cấu hình ánh xạ LIS.");
    },
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="sm"
      title={isEdit ? `Cập nhật Ánh xạ LIS · ${editingMap?.lis_test_code}` : "Thêm Ánh xạ LIS mới"}
      description="Ánh xạ mã xét nghiệm thiết bị sang danh mục chuẩn VIETQORA và hệ số chuyển đổi đơn vị."
      footer={
        <div className="flex items-center justify-end gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Hủy
          </Button>
          <Button
            type="submit"
            form="lis-map-form"
            size="sm"
            disabled={saveMutation.isPending}
          >
            {saveMutation.isPending ? "Đang lưu…" : isEdit ? "Lưu thay đổi" : "Tạo Ánh xạ"}
          </Button>
        </div>
      }
    >
      <form
        id="lis-map-form"
        className="space-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          setErrorMsg(null);
          saveMutation.mutate();
        }}
      >
        {errorMsg && (
          <div
            role="alert"
            className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive"
          >
            {errorMsg}
          </div>
        )}

        <div className="space-y-1.5">
          <Label htmlFor="lismap-eq">Thiết bị *</Label>
          <select
            id="lismap-eq"
            value={equipmentId}
            disabled={isEdit}
            onChange={(e) => setEquipmentId(e.target.value)}
            className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm disabled:opacity-60"
            required
          >
            <option value="">— Chọn thiết bị —</option>
            {equipmentList.map((eq) => (
              <option key={eq.id} value={eq.id}>
                {eq.code} — {eq.name}
              </option>
            ))}
          </select>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="lismap-code">Mã xét nghiệm từ máy (Host / LIS Code) *</Label>
          <Input
            id="lismap-code"
            value={lisTestCode}
            onChange={(e) => setLisTestCode(e.target.value)}
            placeholder="VD: GLU_HOST, 101, CHOL2"
            className="font-mono"
            required
          />
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="lismap-test">Tên Xét Nghiệm *</Label>
          <select
            id="lismap-test"
            value={testId}
            onChange={(e) => setTestId(e.target.value)}
            className="h-9 w-full rounded-md border border-input bg-card px-2.5 text-sm"
            required
          >
            <option value="">— Chọn xét nghiệm —</option>
            {testList.map((t) => (
              <option key={t.id} value={t.id}>
                {t.code} — {t.name} {t.unit ? `(${t.unit})` : ""}
              </option>
            ))}
          </select>
        </div>

        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label htmlFor="lismap-factor">Hệ số chuyển đổi đơn vị *</Label>
            <Input
              id="lismap-factor"
              type="number"
              step="any"
              min="0.000001"
              value={conversionFactor}
              onChange={(e) => setConversionFactor(e.target.value)}
              placeholder="VD: 1 hoặc 0.0555"
              className="tabular-nums"
              required
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="lismap-pattern">Mẫu nhận diện QC (tùy chọn)</Label>
            <Input
              id="lismap-pattern"
              value={qcSamplePattern}
              onChange={(e) => setQcSamplePattern(e.target.value)}
              placeholder="VD: QC*, CTRL-*"
              className="font-mono"
            />
          </div>
        </div>

        {isEdit && (
          <label className="flex items-center gap-2 text-xs font-medium text-foreground">
            <input
              type="checkbox"
              checked={isActive}
              onChange={(e) => setIsActive(e.target.checked)}
              className="size-4 accent-primary"
            />
            Đang kích hoạt ánh xạ này
          </label>
        )}
      </form>
    </RightDrawer>
  );
}
