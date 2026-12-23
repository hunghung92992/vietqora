import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  CheckCircle2,
  FileDown,
  Loader2,
  Save,
  Zap,
} from "lucide-react";

import { BM03_DAILY_ROWS } from "@/features/equipment-inventory/constants";
import type { EquipmentDocxTemplateConfig } from "@/features/equipment-inventory/equipmentDocxConfig";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { Select } from "@/components/ui/select";
import { ApiError, apiClient } from "@/lib/api";
import type {
  EquipmentDto,
  MeResponse,
  UsageDailyEntry,
  UsageLogData,
  UsageMonthlyEntry,
  UsageWeeklyEntry,
} from "@/lib/types";
import { cn } from "@/lib/utils";

interface EquipmentUsageSubTabProps {
  equipmentList: EquipmentDto[];
  initialEquipmentId?: string | null;
  isViewer: boolean;
  me: MeResponse | null;
  docxConfig: EquipmentDocxTemplateConfig;
}

function getCurrentVietnamMonth(): string {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone: "Asia/Ho_Chi_Minh",
    year: "numeric",
    month: "2-digit",
  }).format(new Date());
  return parts.slice(0, 7);
}

function getCurrentVietnamDay(): number {
  const parts = new Intl.DateTimeFormat("en-CA", {
    timeZone: "Asia/Ho_Chi_Minh",
    day: "2-digit",
  }).format(new Date());
  return Number.parseInt(parts, 10) || 1;
}

function daysInMonthStr(ym: string): number {
  const [yStr, mStr] = ym.split("-");
  const y = Number.parseInt(yStr, 10);
  const m = Number.parseInt(mStr, 10);
  if (!y || !m) return 31;
  return new Date(y, m, 0).getDate();
}

export function EquipmentUsageSubTab({
  equipmentList,
  initialEquipmentId,
  isViewer,
  me,
  docxConfig,
}: EquipmentUsageSubTabProps) {
  const queryClient = useQueryClient();
  const activeEquipment = React.useMemo(
    () => equipmentList.filter((e) => e.status !== "RETIRED"),
    [equipmentList],
  );
  const selectableList = activeEquipment.length > 0 ? activeEquipment : equipmentList;

  const [selectedId, setSelectedId] = React.useState<string>(() => {
    if (initialEquipmentId && selectableList.some((e) => e.id === initialEquipmentId)) {
      return initialEquipmentId;
    }
    return selectableList[0]?.id ?? "";
  });
  const [month, setMonth] = React.useState<string>(() => getCurrentVietnamMonth());
  const [daily, setDaily] = React.useState<Record<string, UsageDailyEntry>>({});
  const [weekly, setWeekly] = React.useState<Record<string, UsageWeeklyEntry>>({});
  const [monthly, setMonthly] = React.useState<UsageMonthlyEntry>({});
  const [dirty, setDirty] = React.useState(false);
  const [draftSource, setDraftSource] = React.useState<{
    equipmentId: string;
    month: string;
    updatedAt: string | null;
    data: UsageLogData;
  } | null>(null);
  const [bannerSuccess, setBannerSuccess] = React.useState<string | null>(null);
  const [bannerError, setBannerError] = React.useState<string | null>(null);
  const [exporting, setExporting] = React.useState(false);

  React.useEffect(() => {
    if (!selectableList.some((e) => e.id === selectedId)) {
      setSelectedId(selectableList.find((e) => e.id === initialEquipmentId)?.id ?? selectableList[0]?.id ?? "");
    }
  }, [initialEquipmentId, selectableList, selectedId]);

  const selectedEquipment = React.useMemo(
    () => selectableList.find((e) => e.id === selectedId) ?? null,
    [selectableList, selectedId],
  );

  const usageQuery = useQuery({
    queryKey: ["mod014", "usage-log", selectedId, month],
    queryFn: () => apiClient.getEquipmentUsageLog(selectedId, month),
    enabled: Boolean(selectedId) && /^\d{4}-\d{2}$/.test(month),
  });

  React.useEffect(() => {
    if (!usageQuery.data || dirty) return;
    const { equipment_id, month: loadedMonth, updated_at, data: d } = usageQuery.data;
    setDraftSource({ equipmentId: equipment_id, month: loadedMonth, updatedAt: updated_at, data: d });
    setDaily(d?.daily ?? {});
    setWeekly(d?.weekly ?? {});
    setMonthly(d?.monthly ?? {});
  }, [usageQuery.data, dirty]);

  const maxDays = React.useMemo(() => daysInMonthStr(month), [month]);
  const days = React.useMemo(
    () => Array.from({ length: maxDays }, (_, idx) => idx + 1),
    [maxDays],
  );
  const currentVnMonth = getCurrentVietnamMonth();
  const currentVnDay = getCurrentVietnamDay();
  const staffTag = me?.user.employee_code?.trim() || me?.user.full_name?.trim() || "KTV";

  const toggleDailyCheck = (dayNum: number, field: (typeof BM03_DAILY_ROWS)[number]["key"]) => {
    if (isViewer) return;
    const key = String(dayNum);
    setDaily((prev) => {
      const cur = prev[key] ?? {};
      const nextVal = !cur[field];
      return {
        ...prev,
        [key]: {
          ...cur,
          [field]: nextVal,
          staff: cur.staff || (nextVal ? staffTag : cur.staff),
        },
      };
    });
    setDirty(true);
    setBannerSuccess(null);
  };

  const setDailyStaff = (dayNum: number, value: string) => {
    if (isViewer) return;
    const key = String(dayNum);
    setDaily((prev) => ({
      ...prev,
      [key]: {
        ...(prev[key] ?? {}),
        staff: value,
      },
    }));
    setDirty(true);
  };

  const handleQuickTickToday = () => {
    if (isViewer) return;
    const targetDay = month === currentVnMonth ? Math.min(currentVnDay, maxDays) : 1;
    const key = String(targetDay);
    setDaily((prev) => ({
      ...prev,
      [key]: {
        check_reagent: true,
        clean_alcohol70: true,
        run_blank: true,
        run_qc: true,
        empty_waste: true,
        staff: staffTag,
      },
    }));
    setDirty(true);
    setBannerSuccess(`Đã tích đủ 5 hạng mục kiểm tra cho ngày ${targetDay}/${month.slice(5, 7)} (nhấn "Lưu phiếu BM.03" để ghi nhận).`);
  };

  const usageReady = usageQuery.isSuccess && !usageQuery.isFetching
    && draftSource?.equipmentId === selectedId && draftSource.month === month;

  const saveMutation = useMutation({
    mutationFn: async () => {
      if (!selectedEquipment || !usageReady) throw new Error("Phiếu chưa tải xong.");
      return apiClient.upsertEquipmentUsageLog(selectedEquipment.id, month, {
        custom_labels: draftSource?.data.custom_labels,
        expected_updated_at: draftSource?.updatedAt ?? null,
        daily,
        weekly,
        monthly,
      });
    },
    onSuccess: (saved) => {
      queryClient.setQueryData(["mod014", "usage-log", saved.equipment_id, saved.month], saved);
      setDirty(false);
      setBannerError(null);
      setBannerSuccess(`Đã lưu Phiếu theo dõi sử dụng máy (BM.03) tháng ${month}.`);
    },
    onError: (err) => {
      setBannerSuccess(null);
      setBannerError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể lưu phiếu theo dõi sử dụng máy.",
      );
    },
  });

  const handleExportBm03 = async () => {
    if (!selectedEquipment || !usageReady || exporting) return;
    setBannerError(null);
    setExporting(true);
    try {
      const usageData: UsageLogData = { ...draftSource?.data, month, daily, weekly, monthly };
      const fileName = await (await import("./equipmentDocxExport")).exportEquipmentBm03Docx({
        equipment: selectedEquipment,
        month,
        usageData,
        tenant: me?.tenant,
        config: docxConfig,
      });
      setBannerSuccess(`Đã xuất ${fileName}.`);
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : "Không thể xuất BM.03.");
    } finally {
      setExporting(false);
    }
  };

  return (
    <div className="space-y-3.5">
      {bannerError && (
        <Alert variant="destructive">
          <AlertCircle className="size-4" aria-hidden="true" />
          <AlertDescription>{bannerError}</AlertDescription>
        </Alert>
      )}
      {bannerSuccess && (
        <Alert variant="success">
          <CheckCircle2 className="size-4" aria-hidden="true" />
          <AlertDescription>{bannerSuccess}</AlertDescription>
        </Alert>
      )}

      {/* Thanh chọn máy + tháng + hành động */}
      <Card>
        <CardContent className="p-3">
          <div className="flex flex-col gap-2.5 lg:flex-row lg:items-end lg:justify-between">
            <div className="flex flex-wrap items-end gap-2.5">
              <div className="min-w-[240px] space-y-1">
                <Label htmlFor="bm03-equipment" className="text-xs">
                  Thiết bị theo dõi (BM.03)
                </Label>
                <Select
                  id="bm03-equipment"
                  value={selectedId}
                  disabled={saveMutation.isPending}
                  onChange={(e) => {
                    setDirty(false);
                    setSelectedId(e.target.value);
                    setBannerSuccess(null);
                    setBannerError(null);
                  }}
                  className="h-9 text-xs"
                >
                  {selectableList.length === 0 ? (
                    <option value="">Chưa có thiết bị</option>
                  ) : (
                    selectableList.map((eq) => (
                      <option key={eq.id} value={eq.id}>
                        {eq.code} — {eq.name}
                      </option>
                    ))
                  )}
                </Select>
              </div>
              <div className="w-[155px] space-y-1">
                <Label htmlFor="bm03-month" className="text-xs">
                  Tháng / Năm
                </Label>
                <Input
                  id="bm03-month"
                  type="month"
                  value={month}
                  disabled={saveMutation.isPending}
                  onChange={(e) => {
                    setDirty(false);
                    setMonth(e.target.value);
                    setBannerSuccess(null);
                  }}
                  className="h-9 text-xs tabular-nums"
                />
              </div>
              {dirty && !isViewer && (
                <Badge variant="warning" className="h-7">
                  Có thay đổi chưa lưu
                </Badge>
              )}
            </div>

            <div className="flex flex-wrap items-center gap-2">
              {!isViewer && (
                <>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-9 text-xs"
                    disabled={!selectedEquipment || !usageReady}
                    onClick={handleQuickTickToday}
                    data-testid="bm03-quick-tick-btn"
                  >
                    <Zap className="size-3.5 text-amber-600" aria-hidden="true" />
                    Tích nhanh hôm nay
                  </Button>
                  <Button
                    type="button"
                    size="sm"
                    className="h-9 text-xs"
                    disabled={!selectedEquipment || saveMutation.isPending || !usageReady}
                    onClick={() => saveMutation.mutate()}
                    data-testid="bm03-save-btn"
                  >
                    {saveMutation.isPending ? (
                      <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                    ) : (
                      <Save className="size-3.5" aria-hidden="true" />
                    )}
                    Lưu phiếu BM.03
                  </Button>
                </>
              )}
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-9 text-xs"
                disabled={!selectedEquipment || !usageReady || exporting}
                onClick={() => void handleExportBm03()}
                data-testid="bm03-export-docx-btn"
              >
                {exporting ? (
                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                ) : (
                  <FileDown className="size-3.5 text-primary" aria-hidden="true" />
                )}
                Xuất BM.03 (.docx)
              </Button>
            </div>
          </div>
        </CardContent>
      </Card>

      {usageQuery.isLoading ? (
        <Card>
          <CardContent className="flex items-center justify-center py-12 text-xs text-muted-foreground">
            <Loader2 className="mr-2 size-4 animate-spin" aria-hidden="true" />
            Đang tải phiếu theo dõi sử dụng máy…
          </CardContent>
        </Card>
      ) : !selectedEquipment ? (
        <Card>
          <CardContent className="py-10 text-center text-xs text-muted-foreground">
            Chưa có thiết bị nào để theo dõi sử dụng.
          </CardContent>
        </Card>
      ) : (
        <>
          {/* Bảng 1: Theo dõi hằng ngày (1..maxDays) — sticky cột nhãn bên trái */}
          <Card>
            <div
              className="overflow-x-auto rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
              tabIndex={0}
              role="region"
              aria-label="Bảng theo dõi vận hành máy hằng ngày BM.03"
            >
              <table className="w-full min-w-[1060px] border-separate border-spacing-0 text-xs">
                <thead>
                  <tr className="bg-muted/60 text-muted-foreground">
                    <th
                      scope="col"
                      className="sticky left-0 z-10 h-9 min-w-[148px] border-b border-r border-border bg-muted px-2.5 text-left font-semibold"
                    >
                      Hạng mục / Ngày
                    </th>
                    {days.map((d) => {
                      const isToday = month === currentVnMonth && d === currentVnDay;
                      return (
                        <th
                          key={d}
                          scope="col"
                          className={cn(
                            "h-9 min-w-[30px] border-b border-r border-border/70 px-1 text-center font-semibold tabular-nums",
                            isToday && "bg-primary/15 text-primary",
                          )}
                        >
                          {d}
                        </th>
                      );
                    })}
                  </tr>
                </thead>
                <tbody>
                  {BM03_DAILY_ROWS.map((row) => (
                    <tr key={row.key} className="h-9 hover:bg-muted/20">
                      <th
                        scope="row"
                        className="sticky left-0 z-10 border-b border-r border-border bg-card px-2.5 text-left font-medium text-foreground"
                      >
                        {row.label}
                      </th>
                      {days.map((d) => {
                        const checked = Boolean(daily[String(d)]?.[row.key]);
                        const isToday = month === currentVnMonth && d === currentVnDay;
                        return (
                          <td
                            key={d}
                            className={cn(
                              "border-b border-r border-border/60 p-0 text-center align-middle",
                              isToday && "bg-primary/5",
                            )}
                          >
                            <button
                              type="button"
                              disabled={isViewer}
                              aria-label={`${row.label} ngày ${d}`}
                              aria-pressed={checked}
                              onClick={() => toggleDailyCheck(d, row.key)}
                              className={cn(
                                "flex h-9 w-full items-center justify-center text-xs font-bold transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-inset focus-visible:ring-ring",
                                checked
                                  ? "bg-success/15 text-success"
                                  : "text-muted-foreground/40 hover:bg-muted/50",
                                isViewer && "cursor-default hover:bg-transparent",
                              )}
                            >
                              {checked ? "✓" : "·"}
                            </button>
                          </td>
                        );
                      })}
                    </tr>
                  ))}
                  {/* Dòng Nhân viên thực hiện */}
                  <tr className="h-9 bg-muted/20">
                    <th
                      scope="row"
                      className="sticky left-0 z-10 border-r border-border bg-card px-2.5 text-left font-medium text-foreground"
                    >
                      NV thực hiện
                    </th>
                    {days.map((d) => (
                      <td key={d} className="border-r border-border/60 px-0.5 py-1 text-center">
                        <input
                          type="text"
                          value={daily[String(d)]?.staff ?? ""}
                          disabled={isViewer}
                          onChange={(e) => setDailyStaff(d, e.target.value)}
                          maxLength={16}
                          aria-label={`Nhân viên thực hiện ngày ${d}`}
                          className="h-6 w-full min-w-[26px] rounded bg-transparent px-0.5 text-center text-[10px] text-foreground focus:bg-background focus:outline-none focus:ring-1 focus:ring-ring disabled:opacity-75"
                        />
                      </td>
                    ))}
                  </tr>
                </tbody>
              </table>
            </div>
          </Card>

          {/* Bảng 2 & Bảng 3: Hàng tuần (Tuần 1..5) + Hàng tháng */}
          <div className="grid grid-cols-1 gap-3.5 xl:grid-cols-3">
            <Card className="xl:col-span-2">
              <CardContent className="p-3">
                <h3 className="mb-2 text-xs font-semibold text-foreground">
                  Theo dõi hàng tuần (Tuần 1 – Tuần 5)
                </h3>
                <div className="overflow-x-auto" tabIndex={0} role="region" aria-label="Bảng theo dõi hàng tuần BM.03">
                  <table className="w-full min-w-[560px] border-collapse text-xs">
                    <thead>
                      <tr className="border-b border-border bg-muted/50 text-muted-foreground">
                        <th className="h-8 px-2 text-left font-semibold">Hạng mục</th>
                        {[1, 2, 3, 4, 5].map((w) => (
                          <th key={w} className="h-8 px-2 text-center font-semibold">
                            Tuần {w}
                          </th>
                        ))}
                      </tr>
                    </thead>
                    <tbody className="divide-y divide-border">
                      <tr className="h-9">
                        <td className="px-2 font-medium">Rửa buồng đếm</td>
                        {[1, 2, 3, 4, 5].map((w) => {
                          const wk = weekly[String(w)] ?? {};
                          return (
                            <td key={w} className="px-2 text-center">
                              <input
                                type="checkbox"
                                checked={Boolean(wk.wash_chamber)}
                                disabled={isViewer}
                                aria-label={`Rửa buồng đếm tuần ${w}`}
                                onChange={(e) => {
                                  const checked = e.target.checked;
                                  setWeekly((prev) => ({
                                    ...prev,
                                    [String(w)]: {
                                      ...(prev[String(w)] ?? {}),
                                      wash_chamber: checked,
                                      staff: prev[String(w)]?.staff || (checked ? staffTag : ""),
                                    },
                                  }));
                                  setDirty(true);
                                }}
                                className="size-4 accent-primary"
                              />
                            </td>
                          );
                        })}
                      </tr>
                      <tr className="h-9">
                        <td className="px-2 font-medium">NV thực hiện</td>
                        {[1, 2, 3, 4, 5].map((w) => (
                          <td key={w} className="px-1.5 py-1">
                            <Input
                              value={weekly[String(w)]?.staff ?? ""}
                              disabled={isViewer}
                              onChange={(e) => {
                                setWeekly((prev) => ({
                                  ...prev,
                                  [String(w)]: { ...(prev[String(w)] ?? {}), staff: e.target.value },
                                }));
                                setDirty(true);
                              }}
                              placeholder="Mã NV"
                              className="h-7 px-1.5 text-center text-xs"
                              maxLength={40}
                            />
                          </td>
                        ))}
                      </tr>
                      <tr className="h-9">
                        <td className="px-2 font-medium">Ghi chú tình trạng</td>
                        {[1, 2, 3, 4, 5].map((w) => (
                          <td key={w} className="px-1.5 py-1">
                            <Input
                              value={weekly[String(w)]?.note ?? ""}
                              disabled={isViewer}
                              onChange={(e) => {
                                setWeekly((prev) => ({
                                  ...prev,
                                  [String(w)]: { ...(prev[String(w)] ?? {}), note: e.target.value },
                                }));
                                setDirty(true);
                              }}
                              placeholder="Ổn định…"
                              className="h-7 px-1.5 text-xs"
                              maxLength={120}
                            />
                          </td>
                        ))}
                      </tr>
                    </tbody>
                  </table>
                </div>
              </CardContent>
            </Card>

            <Card>
              <CardContent className="space-y-3 p-3">
                <h3 className="text-xs font-semibold text-foreground">
                  Bảo dưỡng hàng tháng
                </h3>
                <div className="space-y-1">
                  <Label htmlFor="bm03-monthly-date" className="text-xs">
                    Ngày thực hiện
                  </Label>
                  <Input
                    id="bm03-monthly-date"
                    type="date"
                    value={monthly.wash_aperture_date ?? ""}
                    disabled={isViewer}
                    onChange={(e) => {
                      setMonthly((prev) => ({ ...prev, wash_aperture_date: e.target.value }));
                      setDirty(true);
                    }}
                    className="h-8 text-xs tabular-nums"
                  />
                </div>
                <div className="space-y-1">
                  <Label htmlFor="bm03-monthly-staff" className="text-xs">
                    Nhân viên thực hiện
                  </Label>
                  <Input
                    id="bm03-monthly-staff"
                    value={monthly.staff ?? ""}
                    disabled={isViewer}
                    onChange={(e) => {
                      setMonthly((prev) => ({ ...prev, staff: e.target.value }));
                      setDirty(true);
                    }}
                    placeholder="Họ tên / Mã NV"
                    maxLength={80}
                    className="h-8 text-xs"
                  />
                </div>
              </CardContent>
            </Card>
          </div>
        </>
      )}
    </div>
  );
}
