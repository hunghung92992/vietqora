import * as React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  Archive,
  Cable,
  CalendarCheck2,
  CheckCircle2,
  ClipboardList,
  ChevronDown,
  FileDown,
  Loader2,
  Pencil,
  Plus,
  RefreshCw,
  Search,
  Settings,
  ShieldCheck,
  Tag,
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
} from "@/features/equipment-inventory/constants";
import { EquipmentDecommissionSubTab } from "@/features/equipment-inventory/EquipmentDecommissionSubTab";
import {
  EquipmentDecontaminationSubTab,
  listEquipmentDecontaminationRegister,
} from "@/features/equipment-inventory/EquipmentDecontaminationSubTab";
import { EquipmentDocxConfigDialog } from "@/features/equipment-inventory/EquipmentDocxConfigDialog";
import { EquipmentFormDrawer } from "@/features/equipment-inventory/EquipmentFormDrawer";
import { EquipmentLabelsDrawer } from "@/features/equipment-inventory/EquipmentLabelsDrawer";
import { EquipmentMaintenanceDrawer } from "@/features/equipment-inventory/EquipmentMaintenanceDrawer";
import { EquipmentUsageSubTab } from "@/features/equipment-inventory/EquipmentUsageSubTab";
import {
  type EquipmentDocxTemplateConfig,
  loadEquipmentDocxConfig,
  saveEquipmentDocxConfig,
} from "@/features/equipment-inventory/equipmentDocxConfig";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import type { DeviceStatus, EquipmentDto, EquipmentGroupType } from "@/lib/types";
import { cn } from "@/lib/utils";

interface EquipmentTabProps {
  isViewer: boolean;
  isLabStaff?: boolean;
  canApprove?: boolean;
  showFinancial: boolean;
  initialStatusFilter?: string;
}

type EquipmentSubTab = "catalog" | "usage" | "decontamination" | "decommission";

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
  const { me } = useAuth();
  const queryClient = useQueryClient();
  const canManageEquipment = !isViewer && !(isLabStaff && !canApprove);
  // Theo CLAUDE.md Mục 2.5: ẩn tab quản trị Thanh lý với LAB_STAFF không có quyền duyệt,
  // để các tab còn lại tự co giãn dàn đều 100% chiều ngang.
  const canDecommission = !isViewer && ["LAB_ADMIN", "QA", "SUPER_ADMIN"].includes(me?.user.role ?? "");
  const showDecommissionTab = canDecommission;

  const visibleSubTabs = React.useMemo<
    { id: EquipmentSubTab; label: string; icon: React.ComponentType<{ className?: string }> }[]
  >(() => {
    const base: {
      id: EquipmentSubTab;
      label: string;
      icon: React.ComponentType<{ className?: string }>;
    }[] = [
      { id: "catalog", label: "Danh mục & Vận hành", icon: ClipboardList },
      { id: "usage", label: "Theo dõi sử dụng (BM.03)", icon: CalendarCheck2 },
      { id: "decontamination", label: "Khử nhiễm (BM.11)", icon: ShieldCheck },
    ];
    if (showDecommissionTab) {
      base.push({ id: "decommission", label: "Chờ thanh lý (BM.09/10)", icon: Archive });
    }
    return base;
  }, [showDecommissionTab]);

  const [subTab, setSubTab] = React.useState<EquipmentSubTab>("catalog");
  const subTabRefs = React.useRef<Partial<Record<EquipmentSubTab, HTMLButtonElement | null>>>({});

  React.useEffect(() => {
    if (!showDecommissionTab && subTab === "decommission") {
      setSubTab("catalog");
    }
  }, [showDecommissionTab, subTab]);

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
  const [usageFocusEqId, setUsageFocusEqId] = React.useState<string | null>(null);
  const [labelsOpen, setLabelsOpen] = React.useState(false);
  const [labelsInitialEqId, setLabelsInitialEqId] = React.useState<string | null>(null);
  const [docxConfigOpen, setDocxConfigOpen] = React.useState(false);
  const [docxConfig, setDocxConfig] = React.useState<EquipmentDocxTemplateConfig>(() =>
    loadEquipmentDocxConfig(me?.tenant.id),
  );
  const exportPanelId = React.useId();
  const exportPanelRef = React.useRef<HTMLDivElement>(null);
  const [exportingDoc, setExportingDoc] = React.useState<string | null>(null);
  const [toastMsg, setToastMsg] = React.useState<string | null>(null);
  const [exportError, setExportError] = React.useState<string | null>(null);

  React.useEffect(() => {
    setDocxConfig(loadEquipmentDocxConfig(me?.tenant.id));
  }, [me?.tenant.id]);

  // Danh sách đã lọc cho bảng Danh mục
  const equipmentQuery = useQuery({
    queryKey: ["mod014", "equipment", groupFilter, statusFilter, deferredSearch],
    queryFn: () =>
      apiClient.listEquipment({
        group_type: groupFilter || undefined,
        status: statusFilter || undefined,
        q: deferredSearch.trim() || undefined,
      }),
  });

  // Danh sách toàn Lab (không lọc) phục vụ BM.03, BM.07, BM.09, BM.10, BM.11 & 3 Nhãn
  const allEquipmentQuery = useQuery({
    queryKey: ["mod014", "equipment", "all"],
    queryFn: () => apiClient.listEquipment({}),
  });

  const summary = equipmentQuery.data?.summary;
  const items = equipmentQuery.data?.items ?? [];
  const allItems = allEquipmentQuery.data?.items ?? items;

  const activeMaintenanceEquipment = React.useMemo(() => {
    if (!maintenanceEquipment) return null;
    return allItems.find((e) => e.id === maintenanceEquipment.id) ?? maintenanceEquipment;
  }, [maintenanceEquipment, allItems]);

  const handleRefresh = () => {
    void queryClient.invalidateQueries({ queryKey: ["mod014", "equipment"] });
  };

  const handleSubTabKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (
      e.key !== "ArrowLeft" &&
      e.key !== "ArrowRight" &&
      e.key !== "Home" &&
      e.key !== "End"
    ) {
      return;
    }
    e.preventDefault();
    const ids = visibleSubTabs.map((t) => t.id);
    const idx = ids.indexOf(subTab);
    const nextIdx =
      e.key === "Home"
        ? 0
        : e.key === "End"
          ? ids.length - 1
          : e.key === "ArrowRight"
            ? (idx + 1) % ids.length
            : (idx - 1 + ids.length) % ids.length;
    const nextId = ids[nextIdx];
    setSubTab(nextId);
    subTabRefs.current[nextId]?.focus();
  };

  const handleExportBm06 = async () => {
    if (exportingDoc) return;
    setExportError(null);
    setExportingDoc("BM06");
    try {
      const fileName = await (await import("./equipmentDocxExport")).exportEquipmentBm06Docx({
        items: allItems.filter((e) => e.status !== "RETIRED"),
        tenant: me?.tenant,
        config: docxConfig,
      });
      setToastMsg(`Đã xuất Danh mục trang thiết bị (${fileName}).`);
    } catch (err) {
      setExportError(err instanceof Error ? err.message : "Không thể xuất BM.06.");
    } finally {
      setExportingDoc(null);
    }
  };

  const handleExportBm07 = async () => {
    if (exportingDoc) return;
    setExportError(null);
    setExportingDoc("BM07");
    try {
      const fileName = await (await import("./equipmentDocxExport")).exportEquipmentBm07Docx({
        items: allItems,
        tenant: me?.tenant,
        config: docxConfig,
      });
      setToastMsg(`Đã xuất Kế hoạch bảo dưỡng & hiệu chuẩn (${fileName}).`);
    } catch (err) {
      setExportError(err instanceof Error ? err.message : "Không thể xuất BM.07.");
    } finally {
      setExportingDoc(null);
    }
  };

  const handleExportBm04 = async () => {
    if (exportingDoc) return;
    setExportError(null);
    setExportingDoc("BM04");
    try {
      const troubled = allItems.filter(
        (e) => e.status === "BROKEN" || e.status === "MAINTENANCE",
      );
      const source = troubled;
      const fileName = await (await import("./equipmentDocxExport")).exportEquipmentBm04Docx({
        items: source.map((eq) => ({
          equipment: eq,
          quantity: 1,
          conditionText:
            eq.qtql014_meta?.decommission_reason ||
            DEVICE_STATUS_META[eq.status]?.label ||
            eq.status,
          note: eq.next_calibration_date
            ? `Hạn HC: ${formatDateVn(eq.next_calibration_date)}`
            : undefined,
        })),
        tenant: me?.tenant,
        config: docxConfig,
      });
      setToastMsg(`Đã xuất Phiếu đề nghị bảo trì sửa chữa (${fileName}).`);
    } catch (err) {
      setExportError(err instanceof Error ? err.message : "Không thể xuất BM.04.");
    } finally {
      setExportingDoc(null);
    }
  };

  const handleExportRegister = async (form: "BM09" | "BM11") => {
    setExportError(null);
    setExportingDoc(form);
    try {
      const options = { tenant: me?.tenant, config: docxConfig };
      const fileName = form === "BM09"
        ? await (await import("./equipmentDocxExport")).exportEquipmentBm09Docx({
            ...options,
            items: allItems.filter(
              (eq) => eq.status === "RETIRED" || Boolean(eq.qtql014_meta?.decommission_reason),
            ),
          })
        : await (await import("./equipmentDocxExport")).exportEquipmentBm11Docx({
            ...options,
            logs: await listEquipmentDecontaminationRegister(),
          });
      setToastMsg(`Đã xuất ${fileName}.`);
    } catch (err) {
      setExportError(err instanceof Error ? err.message : "Không thể xuất biểu mẫu.");
    } finally {
      setExportingDoc(null);
    }
  };
  return (
    <div className="space-y-4">
      {toastMsg && (
        <Alert variant="success">
          <CheckCircle2 className="size-4" aria-hidden="true" />
          <AlertDescription>{toastMsg}</AlertDescription>
        </Alert>
      )}

      {(equipmentQuery.error || exportError) && (
        <Alert variant="destructive">
          <AlertCircle className="size-4" aria-hidden="true" />
          <AlertDescription>
            {exportError ??
              (equipmentQuery.error instanceof ApiError
                ? equipmentQuery.error.detail
                : "Không thể tải danh sách thiết bị.")}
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

      {/* Thanh Sub-tab Quy trình XN.QTQL.014 v2.0 — tự co giãn dàn đều 100% theo vai trò */}
      <div
        className={cn(
          "grid w-full gap-1 rounded-lg border border-border bg-card p-1",
          visibleSubTabs.length === 3 ? "grid-cols-3" : "grid-cols-2 sm:grid-cols-4",
        )}
        role="tablist"
        aria-label="Nghiệp vụ Quy trình Quản lý Trang Thiết Bị XN.QTQL.014"
        onKeyDown={handleSubTabKeyDown}
      >
        {visibleSubTabs.map((tab) => {
          const Icon = tab.icon;
          const active = subTab === tab.id;
          return (
            <button
              key={tab.id}
              ref={(el) => {
                subTabRefs.current[tab.id] = el;
              }}
              id={`subtab-eq-${tab.id}`}
              type="button"
              role="tab"
              tabIndex={active ? 0 : -1}
              aria-selected={active}
              onClick={() => {
                setSubTab(tab.id);
                setToastMsg(null);
                setExportError(null);
              }}
              data-testid={`eq-subtab-${tab.id}`}
              className={cn(
                "relative inline-flex min-w-0 w-full items-center justify-center gap-1.5 overflow-hidden rounded-md px-2 py-2 text-xs font-semibold whitespace-nowrap transition-colors",
                active
                  ? "bg-primary text-primary-foreground shadow-xs"
                  : "text-muted-foreground hover:bg-muted hover:text-foreground",
              )}
            >
              <Icon className="size-3.5 shrink-0" aria-hidden="true" />
              <span className="truncate">{tab.label}</span>
            </button>
          );
        })}
      </div>

      {/* Sub-tab 1: Danh mục & Vận hành */}
      {subTab === "catalog" && (
        <div role="tabpanel" aria-labelledby="subtab-eq-catalog" className="space-y-4">
          {/* Thanh bộ lọc + xuất biểu mẫu Word + hành động */}
          <Card>
            <CardContent className="space-y-2.5 p-3">
              <div className="flex flex-col gap-2.5 lg:flex-row lg:items-center lg:justify-between">
                <div className="flex flex-wrap items-center gap-2">
                  <div className="relative min-w-[200px] flex-1 sm:flex-initial">
                    <Search
                      className="pointer-events-none absolute left-2.5 top-2.5 size-4 text-muted-foreground"
                      aria-hidden="true"
                    />
                    <Input
                      value={searchText}
                      onChange={(e) => setSearchText(e.target.value)}
                      placeholder="Tìm mã, tên, model, serial, hãng…"
                      className="h-9 pl-8 text-xs"
                      aria-label="Tìm kiếm thiết bị"
                    />
                  </div>

                  <Select
                    value={groupFilter}
                    onChange={(e) => setGroupFilter(e.target.value)}
                    className="h-9 w-auto min-w-[165px] text-xs"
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
                    className="h-9 w-auto min-w-[145px] text-xs"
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

                {!isViewer && <div className="flex flex-wrap items-center gap-1.5">
                  <div className="relative [anchor-scope:--equipment-export]">
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-8 px-2.5 text-xs [anchor-name:--equipment-export]"
                      popoverTarget={exportPanelId}
                      disabled={Boolean(exportingDoc) || !allEquipmentQuery.data}
                    >
                      {exportingDoc ? (
                        <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                      ) : (
                        <FileDown className="size-3.5" aria-hidden="true" />
                      )}
                      Xuất biểu mẫu
                      <ChevronDown className="size-3.5" aria-hidden="true" />
                    </Button>
                    <div
                      id={exportPanelId}
                      ref={exportPanelRef}
                      popover="auto"
                      className="w-64 max-w-[calc(100vw-2rem)] rounded-md border border-border bg-card p-1 text-card-foreground shadow-md supports-[position-area:bottom]:m-0 supports-[position-area:bottom]:[position-anchor:--equipment-export] supports-[position-area:bottom]:[position-area:bottom_span-right] supports-[position-area:bottom]:[position-try-fallbacks:flip-inline,flip-block,flip-block_flip-inline]"
                    >
                      {([
                        ["BM.06", "Danh mục trang thiết bị", handleExportBm06],
                        ["BM.07", "Kế hoạch bảo trì và hiệu chuẩn", handleExportBm07],
                        ["BM.04", "Đề nghị bảo trì, sửa chữa", handleExportBm04],
                        ["BM.11", "Theo dõi khử nhiễm", () => handleExportRegister("BM11")],
                        ["BM.09", "Thiết bị không sử dụng, chờ thanh lý", () => handleExportRegister("BM09")],
                      ] as const).map(([code, label, run]) => (
                        <button
                          key={code}
                          type="button"
                          className="block w-full rounded px-2 py-2 text-left text-xs hover:bg-muted focus-visible:bg-muted"
                          onClick={() => {
                            exportPanelRef.current?.hidePopover();
                            void run();
                          }}
                        >
                          <span className="font-semibold">{code}</span> {label}
                        </button>
                      ))}
                    </div>
                  </div>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-8 px-2.5 text-xs"
                    disabled={allItems.length === 0}
                    onClick={() => {
                      setLabelsInitialEqId(null);
                      setLabelsOpen(true);
                    }}
                    data-testid="eq-open-labels-btn"
                  >
                    <Tag className="size-3.5 text-primary" aria-hidden="true" />
                    3 Nhãn TTB
                  </Button>

                  {canApprove && !isViewer && (
                    <Button
                      type="button"
                      variant="outline"
                      size="icon"
                      className="h-8 w-8 shrink-0"
                      onClick={() => setDocxConfigOpen(true)}
                      aria-label="Cấu hình 8 biểu mẫu Word XN.QTQL.014"
                      title="Cấu hình Mã biểu mẫu, Phiên bản & Ngày hiệu lực"
                      data-testid="eq-docx-config-btn"
                    >
                      <Settings className="size-3.5 text-muted-foreground" aria-hidden="true" />
                    </Button>
                  )}

                  {!isViewer && (
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-8 px-2.5 text-xs"
                      onClick={handleRefresh}
                      disabled={equipmentQuery.isFetching}
                    >
                      <RefreshCw
                        className={`size-3.5 ${equipmentQuery.isFetching ? "animate-spin" : ""}`}
                        aria-hidden="true"
                      />
                      Làm mới
                    </Button>
                  )}

                  {canManageEquipment && (
                    <Button
                      type="button"
                      size="sm"
                      className="h-8 px-3 text-xs"
                      onClick={() => {
                        setToastMsg(null);
                        setEditingEquipment(null);
                        setFormOpen(true);
                      }}
                      data-testid="eq-create-btn"
                    >
                      <Plus className="size-3.5" aria-hidden="true" />
                      Thêm thiết bị
                    </Button>
                  )}
                </div>}

              </div>
            </CardContent>
          </Card>

          {/* Bảng Thiết bị Clinical Compact (36–40px, tabular-nums, tabIndex={0}) */}
          <Card>
            <div
              className="overflow-x-auto rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              tabIndex={0}
              role="region"
              aria-label="Danh sách thiết bị và dụng cụ đo phòng xét nghiệm"
            >
              <table className="w-full min-w-[960px] border-collapse text-[13px]">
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
                      <td
                        colSpan={isViewer ? 7 : 8}
                        className="py-10 text-center text-muted-foreground"
                      >
                        <Loader2 className="mr-2 inline size-4 animate-spin" aria-hidden="true" />
                        Đang tải danh sách thiết bị…
                      </td>
                    </tr>
                  ) : items.length === 0 ? (
                    <tr>
                      <td
                        colSpan={isViewer ? 7 : 8}
                        className="py-10 text-center text-muted-foreground"
                      >
                        Không tìm thấy thiết bị nào phù hợp bộ lọc hiện tại.
                      </td>
                    </tr>
                  ) : (
                    items.map((eq) => (
                      <tr key={eq.id} className="h-10 transition-colors hover:bg-muted/35">
                        <td className="px-3 py-1.5 align-middle">
                          <div className="font-semibold text-foreground">{eq.code}</div>
                          {eq.serial_number && (
                            <div className="text-[11px] text-muted-foreground tabular-nums">
                              SN: {eq.serial_number}
                            </div>
                          )}
                        </td>
                        <td className="px-3 py-1.5 align-middle">
                          <button type="button" className="text-left font-medium text-primary hover:underline" onClick={() => setMaintenanceEquipment(eq)}>
                            {eq.name}
                          </button>
                          <div className="text-[11px] text-muted-foreground">
                            {[eq.model, eq.manufacturer, getDepartmentLabel(eq.department)]
                              .filter(Boolean)
                              .join(" · ")}
                          </div>
                        </td>
                        <td className="px-3 py-1.5 align-middle">
                          <Badge variant="outline">
                            {EQUIPMENT_GROUP_META[eq.group_type]?.shortLabel ?? eq.group_type}
                          </Badge>
                        </td>
                        <td className="px-3 py-1.5 align-middle">
                          <div className="inline-flex items-center gap-1 text-xs font-medium text-foreground">
                            <Cable className="size-3 shrink-0 text-primary" aria-hidden="true" />
                            <span>{LIS_PROTOCOL_LABELS[eq.protocol] ?? eq.protocol}</span>
                          </div>
                          <div className="text-[11px] text-muted-foreground tabular-nums">
                            {formatConnectionSummary(eq.connection_config)}
                          </div>
                        </td>
                        <td className="px-3 py-1.5 align-middle">
                          <div className="flex items-center gap-1.5">
                            <span className="text-xs text-foreground tabular-nums">
                              {formatDateVn(eq.next_calibration_date)}
                            </span>
                            <Badge variant={CALIBRATION_STATUS_META[eq.calibration_status].variant}>
                              {CALIBRATION_STATUS_META[eq.calibration_status].label}
                            </Badge>
                          </div>
                        </td>
                        <td className="px-3 py-1.5 text-right align-middle text-foreground tabular-nums">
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
                                title="Mở Phiếu theo dõi sử dụng máy (BM.03)"
                                onClick={() => {
                                  setUsageFocusEqId(eq.id);
                                  setSubTab("usage");
                                }}
                              >
                                <CalendarCheck2 className="size-3.5" aria-hidden="true" />
                                BM.03
                              </Button>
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
                              <Button
                                type="button"
                                variant="ghost"
                                size="sm"
                                className="h-7 px-2 text-xs"
                                title="In / Xuất nhãn cho thiết bị này"
                                onClick={() => {
                                  setLabelsInitialEqId(eq.id);
                                  setLabelsOpen(true);
                                }}
                              >
                                <Tag className="size-3.5" aria-hidden="true" />
                                Nhãn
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
        </div>
      )}

      {/* Sub-tab 2: Theo dõi sử dụng máy BM.03 */}
      {subTab === "usage" && (
        <div role="tabpanel" aria-labelledby="subtab-eq-usage">
          <EquipmentUsageSubTab
            equipmentList={allItems}
            initialEquipmentId={usageFocusEqId}
            isViewer={isViewer}
            me={me}
            docxConfig={docxConfig}
          />
        </div>
      )}

      {/* Sub-tab 3: Khử nhiễm TTB BM.11 */}
      {subTab === "decontamination" && (
        <div role="tabpanel" aria-labelledby="subtab-eq-decontamination">
          <EquipmentDecontaminationSubTab
            equipmentList={allItems}
            isViewer={isViewer}
            me={me}
            docxConfig={docxConfig}
            onEquipmentMutated={handleRefresh}
          />
        </div>
      )}

      {/* Sub-tab 4: Không sử dụng / Chờ thanh lý BM.09 & BM.10 (ẩn với LAB_STAFF) */}
      {subTab === "decommission" && showDecommissionTab && (
        <div role="tabpanel" aria-labelledby="subtab-eq-decommission">
          <EquipmentDecommissionSubTab
            equipmentList={allItems}
            isViewer={isViewer}
            canManageEquipment={canDecommission}
            me={me}
            docxConfig={docxConfig}
            onEquipmentMutated={handleRefresh}
            onOpenDecontamination={() => setSubTab("decontamination")}
          />
        </div>
      )}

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

      {activeMaintenanceEquipment && (
        <EquipmentMaintenanceDrawer
          equipment={activeMaintenanceEquipment}
          canApprove={canDecommission}
          onOpenLabels={(id) => {
            setMaintenanceEquipment(null);
            setLabelsInitialEqId(id);
            setLabelsOpen(true);
          }}
          onClose={() => setMaintenanceEquipment(null)}
          isViewer={isViewer}
          showFinancial={showFinancial}
          docxConfig={docxConfig}
          onEquipmentMutated={handleRefresh}
        />
      )}

      <EquipmentLabelsDrawer
        open={labelsOpen}
        onClose={() => setLabelsOpen(false)}
        equipmentList={allItems}
        initialEquipmentId={labelsInitialEqId}
        tenant={me?.tenant}
      />

      {canApprove && !isViewer && (
        <EquipmentDocxConfigDialog
          open={docxConfigOpen}
          onClose={() => setDocxConfigOpen(false)}
          config={docxConfig}
          onSave={(next) => {
            const saved = saveEquipmentDocxConfig(me?.tenant.id, next);
            setDocxConfig(saved);
            setToastMsg("Đã lưu cấu hình mã biểu mẫu XN.QTQL.014 cho phòng xét nghiệm.");
          }}
        />
      )}
    </div>
  );
}
