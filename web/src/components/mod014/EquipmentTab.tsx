import * as React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  Cable,
  CheckCircle2,
  Loader2,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Wrench,
} from "lucide-react";

import {
  CALIBRATION_STATUS_META,
  DEVICE_STATUS_META,
  EQUIPMENT_GROUP_META,
  LIS_PROTOCOL_LABELS,
  formatConnectionSummary,
  formatDateVn,
  getDepartmentLabel,
} from "@/components/mod014/constants";
import { EquipmentFormDrawer } from "@/components/mod014/EquipmentFormDrawer";
import { EquipmentMaintenanceDrawer } from "@/components/mod014/EquipmentMaintenanceDrawer";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { ApiError, apiClient } from "@/lib/api";
import type { DeviceStatus, EquipmentDto, EquipmentGroupType } from "@/lib/types";

interface EquipmentTabProps {
  isViewer: boolean;
  isLabStaff?: boolean;
  canApprove?: boolean;
  showFinancial: boolean;
  initialStatusFilter?: string;
}

const VALID_DEVICE_STATUSES: readonly DeviceStatus[] = [
  "ACTIVE",
  "MAINTENANCE",
  "BROKEN",
  "RETIRED",
];

export function EquipmentTab({
  isViewer,
  isLabStaff = false,
  canApprove = false,
  showFinancial,
  initialStatusFilter,
}: EquipmentTabProps) {
  const queryClient = useQueryClient();
  const canManageEquipment = !isViewer && !(isLabStaff && !canApprove);
  const [groupFilter, setGroupFilter] = React.useState<string>("");
  const [statusFilter, setStatusFilter] = React.useState<string>(() =>
    initialStatusFilter &&
    (VALID_DEVICE_STATUSES as readonly string[]).includes(initialStatusFilter)
      ? initialStatusFilter
      : "",
  );

  React.useEffect(() => {
    if (
      initialStatusFilter &&
      (VALID_DEVICE_STATUSES as readonly string[]).includes(initialStatusFilter)
    ) {
      setStatusFilter(initialStatusFilter);
    } else {
      setStatusFilter("");
    }
  }, [initialStatusFilter]);
  const [searchText, setSearchText] = React.useState("");
  const deferredSearch = React.useDeferredValue(searchText);
  const [formOpen, setFormOpen] = React.useState(false);
  const [editingEquipment, setEditingEquipment] = React.useState<EquipmentDto | null>(null);
  const [maintenanceEquipment, setMaintenanceEquipment] = React.useState<EquipmentDto | null>(null);
  const [toastMsg, setToastMsg] = React.useState<string | null>(null);

  const equipmentQuery = useQuery({
    queryKey: ["mod014", "equipment", groupFilter, statusFilter, deferredSearch],
    queryFn: () =>
      apiClient.listEquipment({
        group_type: groupFilter || undefined,
        status: statusFilter || undefined,
        q: deferredSearch.trim() || undefined,
      }),
  });

  const summary = equipmentQuery.data?.summary;
  const items = equipmentQuery.data?.items ?? [];

  const activeMaintenanceEquipment = React.useMemo(() => {
    if (!maintenanceEquipment) return null;
    return items.find((e) => e.id === maintenanceEquipment.id) ?? maintenanceEquipment;
  }, [maintenanceEquipment, items]);

  const handleRefresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["mod014", "equipment"] });
  };

  return (
    <div className="space-y-4">
      {toastMsg && (
        <Alert variant="success">
          <CheckCircle2 className="size-4" aria-hidden="true" />
          <AlertDescription>{toastMsg}</AlertDescription>
        </Alert>
      )}

      {equipmentQuery.error && (
        <Alert variant="destructive">
          <AlertCircle className="size-4" aria-hidden="true" />
          <AlertDescription>
            {equipmentQuery.error instanceof ApiError
              ? equipmentQuery.error.detail
              : "Không thể tải danh sách thiết bị."}
          </AlertDescription>
        </Alert>
      )}

      {/* 4 KPI Cards mật độ gọn */}
      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Card>
          <CardContent className="p-3.5">
            <p className="text-xs font-medium text-muted-foreground">Tổng thiết bị / dụng cụ</p>
            <p className="mt-1 text-2xl font-bold text-foreground tabular-nums">
              {summary?.total ?? 0}
            </p>
            <p className="mt-0.5 text-[11px] text-muted-foreground">
              4 nhóm · 1 dụng cụ đo = 1 mã
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <p className="text-xs font-medium text-muted-foreground">Đang hoạt động</p>
            <p className="mt-1 text-2xl font-bold text-success tabular-nums">
              {summary?.active ?? 0}
            </p>
            <p className="mt-0.5 text-[11px] text-muted-foreground">Sẵn sàng chạy mẫu & IQC</p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <p className="text-xs font-medium text-muted-foreground">Bảo trì / Sự cố</p>
            <p className="mt-1 text-2xl font-bold text-amber-700 tabular-nums">
              {(summary?.maintenance ?? 0) + (summary?.broken ?? 0)}
            </p>
            <p className="mt-0.5 text-[11px] text-muted-foreground tabular-nums">
              {summary?.maintenance ?? 0} bảo trì · {summary?.broken ?? 0} sự cố
            </p>
          </CardContent>
        </Card>
        <Card>
          <CardContent className="p-3.5">
            <p className="text-xs font-medium text-muted-foreground">Hiệu chuẩn ≤30 ngày / Quá hạn</p>
            <p className="mt-1 text-2xl font-bold text-destructive tabular-nums">
              {(summary?.calibration_due_soon ?? 0) + (summary?.calibration_overdue ?? 0)}
            </p>
            <p className="mt-0.5 text-[11px] text-muted-foreground tabular-nums">
              {summary?.calibration_due_soon ?? 0} sắp đến hạn · {summary?.calibration_overdue ?? 0} quá hạn
            </p>
          </CardContent>
        </Card>
      </div>

      {/* Thanh bộ lọc + hành động */}
      <Card>
        <CardContent className="p-3">
          <div className="flex flex-col gap-2.5 lg:flex-row lg:items-center lg:justify-between">
            <div className="flex flex-wrap items-center gap-2">
              <div className="relative min-w-[210px] flex-1 sm:flex-initial">
                <Search
                  className="pointer-events-none absolute left-2.5 top-2.5 size-4 text-muted-foreground"
                  aria-hidden="true"
                />
                <Input
                  value={searchText}
                  onChange={(e) => setSearchText(e.target.value)}
                  placeholder="Tìm mã, tên, model, serial…"
                  className="h-9 pl-8 text-xs"
                  aria-label="Tìm kiếm thiết bị"
                />
              </div>

              <Select
                value={groupFilter}
                onChange={(e) => setGroupFilter(e.target.value)}
                className="h-9 w-auto min-w-[175px] text-xs"
                aria-label="Lọc theo 4 nhóm thiết bị"
              >
                <option value="">Tất cả 4 nhóm thiết bị</option>
                {(Object.keys(EQUIPMENT_GROUP_META) as EquipmentGroupType[]).map((g) => (
                  <option key={g} value={g}>
                    {EQUIPMENT_GROUP_META[g].shortLabel}
                  </option>
                ))}
              </Select>

              <Select
                value={statusFilter}
                onChange={(e) => setStatusFilter(e.target.value)}
                className="h-9 w-auto min-w-[155px] text-xs"
                aria-label="Lọc theo trạng thái thiết bị"
              >
                <option value="">Mọi trạng thái</option>
                {(Object.keys(DEVICE_STATUS_META) as DeviceStatus[]).map((st) => (
                  <option key={st} value={st}>
                    {DEVICE_STATUS_META[st].label}
                  </option>
                ))}
              </Select>
            </div>

            {!isViewer && (
              <div className="flex items-center gap-2">
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  onClick={handleRefresh}
                  disabled={equipmentQuery.isFetching}
                >
                  <RefreshCw
                    className={`size-3.5 ${equipmentQuery.isFetching ? "animate-spin" : ""}`}
                    aria-hidden="true"
                  />
                  Làm mới
                </Button>
                {canManageEquipment && (
                  <Button
                    type="button"
                    size="sm"
                    onClick={() => {
                      setToastMsg(null);
                      setEditingEquipment(null);
                      setFormOpen(true);
                    }}
                  >
                    <Plus className="size-3.5" aria-hidden="true" />
                    Thêm thiết bị
                  </Button>
                )}
              </div>
            )}
          </div>
        </CardContent>
      </Card>

      {/* Bảng Thiết bị Clinical Compact (36–40px, tabular-nums, tabIndex={0}) */}
      <Card>
        <div
          className="overflow-x-auto focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring rounded-lg"
          tabIndex={0}
          role="region"
          aria-label="Danh sách thiết bị và dụng cụ đo phòng xét nghiệm"
        >
          <table className="w-full min-w-[920px] border-collapse text-[13px]">
            <thead>
              <tr className="border-b border-border bg-muted/50 text-left text-xs font-semibold text-muted-foreground">
                <th scope="col" className="h-9 px-3">Mã / Serial</th>
                <th scope="col" className="h-9 px-3">Tên thiết bị & Model</th>
                <th scope="col" className="h-9 px-3">Phân nhóm</th>
                <th scope="col" className="h-9 px-3">Kết nối LIS</th>
                <th scope="col" className="h-9 px-3">Hạn hiệu chuẩn</th>
                <th scope="col" className="h-9 px-3 text-right">Chu kỳ BT</th>
                <th scope="col" className="h-9 px-3">Trạng thái</th>
                {!isViewer && (
                  <th scope="col" className="h-9 px-3 text-right">Thao tác</th>
                )}
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {equipmentQuery.isLoading ? (
                <tr>
                  <td colSpan={isViewer ? 7 : 8} className="py-10 text-center text-muted-foreground">
                    <Loader2 className="mr-2 inline size-4 animate-spin" aria-hidden="true" />
                    Đang tải danh sách thiết bị…
                  </td>
                </tr>
              ) : items.length === 0 ? (
                <tr>
                  <td colSpan={isViewer ? 7 : 8} className="py-10 text-center text-muted-foreground">
                    Không tìm thấy thiết bị nào phù hợp bộ lọc hiện tại.
                  </td>
                </tr>
              ) : (
                items.map((eq) => (
                  <tr
                    key={eq.id}
                    className="h-10 transition-colors hover:bg-muted/35"
                  >
                    <td className="px-3 py-1.5 align-middle">
                      <div className="font-semibold text-foreground">{eq.code}</div>
                      {eq.serial_number && (
                        <div className="text-[11px] text-muted-foreground tabular-nums">
                          SN: {eq.serial_number}
                        </div>
                      )}
                    </td>
                    <td className="px-3 py-1.5 align-middle">
                      <div className="font-medium text-foreground">{eq.name}</div>
                      <div className="text-[11px] text-muted-foreground">
                        {[eq.model, getDepartmentLabel(eq.department)].filter(Boolean).join(" · ")}
                      </div>
                    </td>
                    <td className="px-3 py-1.5 align-middle">
                      <Badge variant="outline">
                        {EQUIPMENT_GROUP_META[eq.group_type]?.shortLabel ?? eq.group_type}
                      </Badge>
                    </td>
                    <td className="px-3 py-1.5 align-middle">
                      <div className="inline-flex items-center gap-1 text-xs font-medium text-foreground">
                        <Cable className="size-3 text-primary shrink-0" aria-hidden="true" />
                        <span>{LIS_PROTOCOL_LABELS[eq.protocol] ?? eq.protocol}</span>
                      </div>
                      <div className="text-[11px] text-muted-foreground tabular-nums">
                        {formatConnectionSummary(eq.connection_config)}
                      </div>
                    </td>
                    <td className="px-3 py-1.5 align-middle">
                      <div className="flex items-center gap-1.5">
                        <span className="tabular-nums text-xs text-foreground">
                          {formatDateVn(eq.next_calibration_date)}
                        </span>
                        <Badge variant={CALIBRATION_STATUS_META[eq.calibration_status].variant}>
                          {CALIBRATION_STATUS_META[eq.calibration_status].label}
                        </Badge>
                      </div>
                    </td>
                    <td className="px-3 py-1.5 text-right align-middle tabular-nums text-foreground">
                      {eq.maintenance_interval_days} ngày
                    </td>
                    <td className="px-3 py-1.5 align-middle">
                      <Badge variant={DEVICE_STATUS_META[eq.status].variant}>
                        {DEVICE_STATUS_META[eq.status].label}
                      </Badge>
                    </td>
                    {!isViewer && (
                      <td className="px-3 py-1.5 text-right align-middle">
                        <div className="inline-flex items-center justify-end gap-1">
                          <Button
                            type="button"
                            variant="outline"
                            size="sm"
                            className="h-7 px-2 text-xs"
                            onClick={() => setMaintenanceEquipment(eq)}
                          >
                            <Wrench className="size-3.5" aria-hidden="true" />
                            Nhật ký
                          </Button>
                          {canManageEquipment && (
                            <Button
                              type="button"
                              variant="ghost"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              onClick={() => {
                                setToastMsg(null);
                                setEditingEquipment(eq);
                                setFormOpen(true);
                              }}
                            >
                              <Pencil className="size-3.5" aria-hidden="true" />
                              Sửa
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

      {canManageEquipment && (
        <EquipmentFormDrawer
          open={formOpen}
          editing={editingEquipment}
          onClose={() => setFormOpen(false)}
          onSaved={(msg) => {
            setToastMsg(msg);
            handleRefresh();
          }}
        />
      )}

      {!isViewer && (
        <EquipmentMaintenanceDrawer
          equipment={activeMaintenanceEquipment}
          onClose={() => setMaintenanceEquipment(null)}
          isViewer={isViewer}
          showFinancial={showFinancial}
          onEquipmentMutated={handleRefresh}
        />
      )}
    </div>
  );
}
