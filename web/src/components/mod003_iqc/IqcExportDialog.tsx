import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import {
  AlertCircle,
  CalendarRange,
  CheckCircle2,
  Download,
  FileSpreadsheet,
  FileText,
  FlaskConical,
  Loader2,
  TestTube2,
} from "lucide-react";

import {
  formatDateVn,
  shiftIsoDate,
} from "@/components/mod003_iqc/constants";
import {
  IQC_DEPARTMENT_OPTIONS,
  extractApiErrorMessage,
  formatDepartmentLabel,
  useVietnamToday,
} from "@/components/mod003_iqc/pkg2-constants";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ModalDialog } from "@/components/ui/modal-dialog";
import { Select } from "@/components/ui/select";
import { apiClient } from "@/lib/api";
import { cn } from "@/lib/utils";

export interface IqcExportDialogProps {
  open: boolean;
  onClose: () => void;
  initialEquipmentId?: string;
  hasEquipmentModule?: boolean;
}

type ExportTemplateKey = "daily" | "nonconforming" | "annual" | "qualitative";
type QualExportMode = "qual_range" | "qual_single" | "aliquot_batch";

const TEMPLATE_ITEMS: {
  key: ExportTemplateKey;
  title: string;
  formatLabel: string;
  subtitle: string;
  Icon: React.ComponentType<{ className?: string }>;
}[] = [
  {
    key: "daily",
    title: "Sổ theo dõi IQC hàng ngày",
    formatLabel: ".docx · A4 ngang",
    subtitle: "Tự tách tờ khi vượt 14 xét nghiệm",
    Icon: FileText,
  },
  {
    key: "nonconforming",
    title: "Bảng nội kiểm không đạt",
    formatLabel: ".xlsx · Excel",
    subtitle: "WARNING, REJECT & định tính FAIL",
    Icon: FileSpreadsheet,
  },
  {
    key: "annual",
    title: "Kế hoạch nội kiểm năm",
    formatLabel: ".docx · A4 dọc",
    subtitle: "Gom Bộ phận → Máy → Xét nghiệm",
    Icon: CalendarRange,
  },
  {
    key: "qualitative",
    title: "Phiếu Định tính & Tách chiết",
    formatLabel: ".docx · A4 dọc",
    subtitle: "Vạch C/T & mã ống D1..Dn / A1..An",
    Icon: FlaskConical,
  },
];

function validateDateRange(
  from: string,
  to: string,
  maxDays = 366,
): string | null {
  if (!from || !to) return null;
  if (from > to) {
    return "Ngày bắt đầu không được lớn hơn ngày kết thúc.";
  }
  const diffDays = Math.round(
    (Date.parse(`${to}T00:00:00Z`) - Date.parse(`${from}T00:00:00Z`)) /
      86_400_000,
  );
  if (!Number.isFinite(diffDays) || diffDays >= maxDays) {
    return `Khoảng thời gian xuất biểu mẫu không được vượt quá ${maxDays} ngày.`;
  }
  return null;
}

function formatKb(bytes: number): number {
  return Math.max(1, Math.round(bytes / 1024));
}

export function IqcExportDialog({
  open,
  onClose,
  initialEquipmentId,
  hasEquipmentModule = true,
}: IqcExportDialogProps) {
  const baseId = React.useId();
  const todayVn = useVietnamToday();
  const currentMonth = todayVn.slice(0, 7);
  const currentYear = todayVn.slice(0, 4);

  const [selectedTemplate, setSelectedTemplate] =
    React.useState<ExportTemplateKey>("daily");
  const radioRefs = React.useRef<
    Record<ExportTemplateKey, HTMLButtonElement | null>
  >({
    daily: null,
    nonconforming: null,
    annual: null,
    qualitative: null,
  });

  // Phôi 1: Sổ theo dõi IQC hàng ngày
  const [period, setPeriod] = React.useState<string>(currentMonth);
  const [dailyEquipmentId, setDailyEquipmentId] = React.useState<string>(
    initialEquipmentId ?? "",
  );
  const [dailyDepartment, setDailyDepartment] = React.useState<string>("");
  const [dailyLevel, setDailyLevel] = React.useState<string>("");

  // Phôi 2: Bảng nội kiểm không đạt (.xlsx)
  const [ncFrom, setNcFrom] = React.useState<string>(() =>
    shiftIsoDate(todayVn, -30),
  );
  const [ncTo, setNcTo] = React.useState<string>(todayVn);
  const [ncEquipmentId, setNcEquipmentId] = React.useState<string>(
    initialEquipmentId ?? "",
  );

  // Phôi 3: Kế hoạch nội kiểm năm (.docx)
  const [planYear, setPlanYear] = React.useState<string>(currentYear);
  const [planDepartment, setPlanDepartment] = React.useState<string>("");

  // Phôi 4: Định tính C/T & Tách chiết (.docx)
  const [qualMode, setQualMode] = React.useState<QualExportMode>("qual_range");
  const [qualFrom, setQualFrom] = React.useState<string>(() =>
    shiftIsoDate(todayVn, -30),
  );
  const [qualTo, setQualTo] = React.useState<string>(todayVn);
  const [selectedQualRecordId, setSelectedQualRecordId] =
    React.useState<string>("");
  const [selectedBatchId, setSelectedBatchId] = React.useState<string>("");

  // Trạng thái tải tệp (kèm ref đồng bộ chống double-click trong cùng render tick)
  const [isDownloading, setIsDownloading] = React.useState<boolean>(false);
  const inFlightRef = React.useRef(false);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);
  const [successMsg, setSuccessMsg] = React.useState<string | null>(null);

  // Đồng bộ bộ lọc thiết bị khi mở hộp thoại
  React.useEffect(() => {
    if (!open) return;
    setErrorMsg(null);
    setSuccessMsg(null);
    if (initialEquipmentId) {
      setDailyEquipmentId(initialEquipmentId);
      setNcEquipmentId(initialEquipmentId);
    }
  }, [open, initialEquipmentId]);

  const equipmentQuery = useQuery({
    queryKey: ["iqc", "export-dialog", "equipment"],
    queryFn: () => apiClient.listEquipment(),
    enabled: open && hasEquipmentModule,
    staleTime: 60_000,
  });

  const qualRecordsQuery = useQuery({
    queryKey: ["iqc", "export-dialog", "qualitative-records"],
    queryFn: () => apiClient.listIqcQualitative({ limit: 100 }),
    enabled:
      open && selectedTemplate === "qualitative" && qualMode === "qual_single",
    staleTime: 30_000,
  });

  const aliquotBatchesQuery = useQuery({
    queryKey: ["iqc", "export-dialog", "aliquot-batches"],
    queryFn: () => apiClient.listIqcAliquotBatches({ limit: 100 }),
    enabled:
      open &&
      selectedTemplate === "qualitative" &&
      qualMode === "aliquot_batch",
    staleTime: 30_000,
  });

  const equipmentOptions = React.useMemo(
    () => equipmentQuery.data?.items ?? [],
    [equipmentQuery.data],
  );

  const departmentOptions = React.useMemo(() => {
    const map = new Map<string, string>();
    for (const opt of IQC_DEPARTMENT_OPTIONS) {
      map.set(opt.value, opt.label);
    }
    for (const eq of equipmentOptions) {
      const dept = eq.department?.trim();
      if (dept && !map.has(dept)) {
        map.set(dept, formatDepartmentLabel(dept));
      }
    }
    return Array.from(map.entries()).map(([value, label]) => ({
      value,
      label,
    }));
  }, [equipmentOptions]);

  const qualRecords = qualRecordsQuery.data?.items ?? [];
  const aliquotBatches = aliquotBatchesQuery.data?.items ?? [];
  const effectiveQualRecordId =
    selectedQualRecordId || qualRecords[0]?.id || "";
  const effectiveBatchId = selectedBatchId || aliquotBatches[0]?.id || "";

  const handleRadioKeyDown = (e: React.KeyboardEvent<HTMLDivElement>) => {
    if (
      e.key !== "ArrowRight" &&
      e.key !== "ArrowDown" &&
      e.key !== "ArrowLeft" &&
      e.key !== "ArrowUp"
    ) {
      return;
    }
    e.preventDefault();
    if (isDownloading) return;
    const idx = TEMPLATE_ITEMS.findIndex((i) => i.key === selectedTemplate);
    const delta = e.key === "ArrowRight" || e.key === "ArrowDown" ? 1 : -1;
    const nextIdx = (idx + delta + TEMPLATE_ITEMS.length) % TEMPLATE_ITEMS.length;
    const nextKey = TEMPLATE_ITEMS[nextIdx].key;
    setSelectedTemplate(nextKey);
    setErrorMsg(null);
    setSuccessMsg(null);
    radioRefs.current[nextKey]?.focus();
  };

  const switchQualMode = (mode: QualExportMode) => {
    setQualMode(mode);
    setErrorMsg(null);
    setSuccessMsg(null);
  };

  const handleExport = async () => {
    if (inFlightRef.current) return;
    setErrorMsg(null);
    setSuccessMsg(null);

    const run = async (
      label: string,
      task: () => Promise<{ filename: string; size: number }>,
    ) => {
      inFlightRef.current = true;
      setIsDownloading(true);
      try {
        const res = await task();
        setSuccessMsg(
          `Đã tải ${label} ${res.filename} (${formatKb(res.size)} KB).`,
        );
      } catch (err) {
        setErrorMsg(
          extractApiErrorMessage(
            err,
            "Không thể tạo biểu mẫu. Vui lòng kiểm tra kết nối hoặc phạm vi dữ liệu.",
          ),
        );
      } finally {
        inFlightRef.current = false;
        setIsDownloading(false);
      }
    };

    if (selectedTemplate === "daily") {
      if (!/^\d{4}-(0[1-9]|1[0-2])$/.test(period.trim())) {
        setErrorMsg("Vui lòng chọn tháng nội kiểm hợp lệ (định dạng YYYY-MM).");
        return;
      }
      await run("biểu mẫu", () =>
        apiClient.exportIqcDailyLedgerDocx({
          period: period.trim(),
          equipment_id: dailyEquipmentId || undefined,
          department: dailyDepartment || undefined,
          level_no: dailyLevel ? Number(dailyLevel) : undefined,
        }),
      );
      return;
    }

    if (selectedTemplate === "nonconforming") {
      const rangeErr = validateDateRange(ncFrom, ncTo);
      if (rangeErr) {
        setErrorMsg(rangeErr);
        return;
      }
      await run("bảng Excel", () =>
        apiClient.exportIqcNonconformingXlsx({
          from: ncFrom || undefined,
          to: ncTo || undefined,
          equipment_id: ncEquipmentId || undefined,
        }),
      );
      return;
    }

    if (selectedTemplate === "annual") {
      const rawYear = planYear.trim();
      const yearNum = /^\d{4}$/.test(rawYear)
        ? Number.parseInt(rawYear, 10)
        : NaN;
      if (!Number.isInteger(yearNum) || yearNum < 2000 || yearNum > 2100) {
        setErrorMsg("Năm kế hoạch phải là số nguyên 4 chữ số từ 2000 đến 2100.");
        return;
      }
      await run("kế hoạch", () =>
        apiClient.exportIqcAnnualPlanDocx({
          year: yearNum,
          department: planDepartment || undefined,
        }),
      );
      return;
    }

    if (qualMode === "qual_range") {
      const rangeErr = validateDateRange(qualFrom, qualTo);
      if (rangeErr) {
        setErrorMsg(rangeErr);
        return;
      }
      await run("sổ định tính", () =>
        apiClient.exportIqcQualitativeLogDocx({
          from: qualFrom || undefined,
          to: qualTo || undefined,
        }),
      );
      return;
    }

    if (qualMode === "qual_single") {
      if (!effectiveQualRecordId) {
        setErrorMsg("Chưa có phiếu đánh giá định tính nào để xuất.");
        return;
      }
      await run("phiếu định tính", () =>
        apiClient.exportIqcQualitativeLogDocx({
          record_id: effectiveQualRecordId,
        }),
      );
      return;
    }

    if (!effectiveBatchId) {
      setErrorMsg("Chưa có đợt tách chiết mẫu nội kiểm nào để xuất.");
      return;
    }
    const chosenBatch = aliquotBatches.find((b) => b.id === effectiveBatchId);
    await run("phiếu tách chiết", () =>
      apiClient.exportIqcAliquotBatchDocx(
        effectiveBatchId,
        chosenBatch?.batch_code,
      ),
    );
  };

  return (
    <ModalDialog
      open={open}
      onClose={onClose}
      preventClose={isDownloading}
      title="Trung tâm Xuất biểu mẫu Nội kiểm IQC"
      description="Chọn phôi biểu mẫu và bộ lọc tương ứng để tải tệp Word (.docx) hoặc Excel (.xlsx) chuẩn in ấn."
      className="w-[min(94vw,42rem)]"
    >
      <div className="space-y-4">
        {/* Chọn 1 trong 4 nhóm phôi (WAI-ARIA radiogroup hỗ trợ phím mũi tên) */}
        <div
          className="grid grid-cols-1 gap-2 sm:grid-cols-2"
          role="radiogroup"
          aria-label="Chọn nhóm phôi biểu mẫu IQC"
          onKeyDown={handleRadioKeyDown}
        >
          {TEMPLATE_ITEMS.map((item) => {
            const { Icon } = item;
            const active = selectedTemplate === item.key;
            return (
              <button
                key={item.key}
                ref={(el) => {
                  radioRefs.current[item.key] = el;
                }}
                type="button"
                role="radio"
                tabIndex={active ? 0 : -1}
                aria-checked={active}
                disabled={isDownloading}
                onClick={() => {
                  setSelectedTemplate(item.key);
                  setErrorMsg(null);
                  setSuccessMsg(null);
                }}
                className={cn(
                  "flex min-w-0 items-start gap-2.5 rounded-md border p-2.5 text-left transition-colors focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring",
                  active
                    ? "border-primary bg-primary/5 ring-1 ring-primary/30"
                    : "border-border bg-background hover:bg-muted/60",
                )}
              >
                <Icon
                  className={cn(
                    "mt-0.5 size-4 shrink-0",
                    active ? "text-primary" : "text-muted-foreground",
                  )}
                  aria-hidden="true"
                />
                <div className="min-w-0 flex-1 space-y-0.5">
                  <div className="flex flex-wrap items-center justify-between gap-1">
                    <span className="text-xs font-semibold text-foreground">
                      {item.title}
                    </span>
                    <span className="rounded bg-muted px-1.5 py-0.5 text-[10px] font-medium text-muted-foreground">
                      {item.formatLabel}
                    </span>
                  </div>
                  <p className="text-[11px] leading-snug text-muted-foreground">
                    {item.subtitle}
                  </p>
                </div>
              </button>
            );
          })}
        </div>

        {/* Bộ lọc theo phôi đang chọn */}
        <div className="rounded-md border border-border bg-muted/20 p-3.5">
          {selectedTemplate === "daily" ? (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-period`}>Tháng nội kiểm</Label>
                <Input
                  id={`${baseId}-period`}
                  type="month"
                  value={period}
                  disabled={isDownloading}
                  onChange={(e) => setPeriod(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-daily-level`}>Mức QC</Label>
                <Select
                  id={`${baseId}-daily-level`}
                  value={dailyLevel}
                  disabled={isDownloading}
                  onChange={(e) => setDailyLevel(e.target.value)}
                >
                  <option value="">Tất cả mức (L1–L3)</option>
                  <option value="1">Mức 1 (L1)</option>
                  <option value="2">Mức 2 (L2)</option>
                  <option value="3">Mức 3 (L3)</option>
                </Select>
              </div>
              {hasEquipmentModule ? (
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-daily-eq`}>Máy xét nghiệm</Label>
                  <Select
                    id={`${baseId}-daily-eq`}
                    value={dailyEquipmentId}
                    disabled={isDownloading}
                    onChange={(e) => setDailyEquipmentId(e.target.value)}
                  >
                    <option value="">Tất cả thiết bị</option>
                    {equipmentOptions.map((eq) => (
                      <option key={eq.id} value={eq.id}>
                        {eq.code} — {eq.name}
                      </option>
                    ))}
                  </Select>
                </div>
              ) : null}
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-daily-dept`}>Bộ phận</Label>
                <Select
                  id={`${baseId}-daily-dept`}
                  value={dailyDepartment}
                  disabled={isDownloading}
                  onChange={(e) => setDailyDepartment(e.target.value)}
                >
                  <option value="">Tất cả bộ phận</option>
                  {departmentOptions.map((d) => (
                    <option key={d.value} value={d.value}>
                      {d.label}
                    </option>
                  ))}
                </Select>
              </div>
            </div>
          ) : null}

          {selectedTemplate === "nonconforming" ? (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-nc-from`}>Từ ngày</Label>
                <Input
                  id={`${baseId}-nc-from`}
                  type="date"
                  value={ncFrom}
                  disabled={isDownloading}
                  onChange={(e) => setNcFrom(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-nc-to`}>Đến ngày</Label>
                <Input
                  id={`${baseId}-nc-to`}
                  type="date"
                  value={ncTo}
                  disabled={isDownloading}
                  onChange={(e) => setNcTo(e.target.value)}
                />
              </div>
              {hasEquipmentModule ? (
                <div className="space-y-1 sm:col-span-2">
                  <Label htmlFor={`${baseId}-nc-eq`}>
                    Máy xét nghiệm (tùy chọn)
                  </Label>
                  <Select
                    id={`${baseId}-nc-eq`}
                    value={ncEquipmentId}
                    disabled={isDownloading}
                    onChange={(e) => setNcEquipmentId(e.target.value)}
                  >
                    <option value="">Tất cả thiết bị</option>
                    {equipmentOptions.map((eq) => (
                      <option key={eq.id} value={eq.id}>
                        {eq.code} — {eq.name}
                      </option>
                    ))}
                  </Select>
                </div>
              ) : null}
            </div>
          ) : null}

          {selectedTemplate === "annual" ? (
            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-plan-year`}>Năm kế hoạch</Label>
                <Input
                  id={`${baseId}-plan-year`}
                  type="number"
                  min={2000}
                  max={2100}
                  value={planYear}
                  disabled={isDownloading}
                  onChange={(e) => setPlanYear(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor={`${baseId}-plan-dept`}>
                  Bộ phận (tùy chọn)
                </Label>
                <Select
                  id={`${baseId}-plan-dept`}
                  value={planDepartment}
                  disabled={isDownloading}
                  onChange={(e) => setPlanDepartment(e.target.value)}
                >
                  <option value="">Toàn bộ các bộ phận</option>
                  {departmentOptions.map((d) => (
                    <option key={d.value} value={d.value}>
                      {d.label}
                    </option>
                  ))}
                </Select>
              </div>
            </div>
          ) : null}

          {selectedTemplate === "qualitative" ? (
            <div className="space-y-3">
              <div className="flex flex-wrap gap-1.5">
                <Button
                  type="button"
                  size="sm"
                  variant={qualMode === "qual_range" ? "default" : "outline"}
                  aria-pressed={qualMode === "qual_range"}
                  disabled={isDownloading}
                  onClick={() => switchQualMode("qual_range")}
                >
                  <FlaskConical className="size-3.5" aria-hidden="true" />
                  Sổ Định tính (theo ngày)
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant={qualMode === "qual_single" ? "default" : "outline"}
                  aria-pressed={qualMode === "qual_single"}
                  disabled={isDownloading}
                  onClick={() => switchQualMode("qual_single")}
                >
                  <FileText className="size-3.5" aria-hidden="true" />
                  Phiếu Định tính đơn lẻ
                </Button>
                <Button
                  type="button"
                  size="sm"
                  variant={qualMode === "aliquot_batch" ? "default" : "outline"}
                  aria-pressed={qualMode === "aliquot_batch"}
                  disabled={isDownloading}
                  onClick={() => switchQualMode("aliquot_batch")}
                >
                  <TestTube2 className="size-3.5" aria-hidden="true" />
                  Phiếu Tách chiết mẫu
                </Button>
              </div>

              {qualMode === "qual_range" ? (
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-q-from`}>Từ ngày</Label>
                    <Input
                      id={`${baseId}-q-from`}
                      type="date"
                      value={qualFrom}
                      disabled={isDownloading}
                      onChange={(e) => setQualFrom(e.target.value)}
                    />
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor={`${baseId}-q-to`}>Đến ngày</Label>
                    <Input
                      id={`${baseId}-q-to`}
                      type="date"
                      value={qualTo}
                      disabled={isDownloading}
                      onChange={(e) => setQualTo(e.target.value)}
                    />
                  </div>
                </div>
              ) : null}

              {qualMode === "qual_single" ? (
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-q-rec`}>
                    Chọn phiếu đánh giá định tính
                  </Label>
                  {qualRecordsQuery.isLoading ? (
                    <p className="text-xs text-muted-foreground">
                      Đang tải danh sách phiếu định tính…
                    </p>
                  ) : qualRecordsQuery.isError ? (
                    <div className="flex flex-wrap items-center gap-2 text-xs text-destructive">
                      <span>
                        {extractApiErrorMessage(
                          qualRecordsQuery.error,
                          "Không tải được danh sách phiếu định tính.",
                        )}
                      </span>
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        className="h-6 px-2 text-xs"
                        onClick={() => void qualRecordsQuery.refetch()}
                      >
                        Thử lại
                      </Button>
                    </div>
                  ) : qualRecords.length === 0 ? (
                    <p className="text-xs text-muted-foreground">
                      Chưa có phiếu đánh giá IQC định tính nào trong Lab.
                    </p>
                  ) : (
                    <Select
                      id={`${baseId}-q-rec`}
                      value={effectiveQualRecordId}
                      disabled={isDownloading}
                      onChange={(e) => setSelectedQualRecordId(e.target.value)}
                    >
                      {qualRecords.map((rec) => (
                        <option key={rec.id} value={rec.id}>
                          {rec.record_code} · {formatDateVn(rec.performed_date)}{" "}
                          · {rec.reagent_name}
                        </option>
                      ))}
                    </Select>
                  )}
                </div>
              ) : null}

              {qualMode === "aliquot_batch" ? (
                <div className="space-y-1">
                  <Label htmlFor={`${baseId}-a-batch`}>
                    Chọn đợt tách chiết mẫu nội kiểm
                  </Label>
                  {aliquotBatchesQuery.isLoading ? (
                    <p className="text-xs text-muted-foreground">
                      Đang tải danh sách đợt tách chiết…
                    </p>
                  ) : aliquotBatchesQuery.isError ? (
                    <div className="flex flex-wrap items-center gap-2 text-xs text-destructive">
                      <span>
                        {extractApiErrorMessage(
                          aliquotBatchesQuery.error,
                          "Không tải được danh sách đợt tách chiết.",
                        )}
                      </span>
                      <Button
                        type="button"
                        variant="outline"
                        size="sm"
                        className="h-6 px-2 text-xs"
                        onClick={() => void aliquotBatchesQuery.refetch()}
                      >
                        Thử lại
                      </Button>
                    </div>
                  ) : aliquotBatches.length === 0 ? (
                    <p className="text-xs text-muted-foreground">
                      Chưa có đợt tách chiết mẫu nội kiểm nào trong Lab.
                    </p>
                  ) : (
                    <Select
                      id={`${baseId}-a-batch`}
                      value={effectiveBatchId}
                      disabled={isDownloading}
                      onChange={(e) => setSelectedBatchId(e.target.value)}
                    >
                      {aliquotBatches.map((b) => {
                        const meta = [b.eqa_provider, b.eqa_round_code]
                          .filter(Boolean)
                          .join(" · ");
                        return (
                          <option key={b.id} value={b.id}>
                            {b.batch_code} · {formatDateVn(b.aliquot_date)}
                            {meta ? ` · ${meta}` : ""}
                          </option>
                        );
                      })}
                    </Select>
                  )}
                </div>
              ) : null}
            </div>
          ) : null}
        </div>

        {/* Thông báo lỗi hoặc thành công */}
        {errorMsg ? (
          <Alert variant="destructive">
            <AlertCircle className="size-4" aria-hidden="true" />
            <AlertDescription>{errorMsg}</AlertDescription>
          </Alert>
        ) : null}

        {successMsg ? (
          <Alert variant="success">
            <CheckCircle2 className="size-4" aria-hidden="true" />
            <AlertDescription>{successMsg}</AlertDescription>
          </Alert>
        ) : null}

        {/* Thanh hành động — đặt autofocus vào nút Đóng theo chuẩn hộp thoại an toàn */}
        <div className="flex flex-wrap items-center justify-end gap-2 border-t border-border pt-3">
          <Button
            type="button"
            variant="outline"
            autoFocus
            data-dialog-autofocus=""
            disabled={isDownloading}
            onClick={onClose}
          >
            Đóng
          </Button>
          <Button
            type="button"
            disabled={isDownloading}
            onClick={() => void handleExport()}
          >
            {isDownloading ? (
              <>
                <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                <span>Đang tạo biểu mẫu...</span>
              </>
            ) : (
              <>
                <Download className="size-4" aria-hidden="true" />
                <span>Tải biểu mẫu</span>
              </>
            )}
          </Button>
        </div>
      </div>
    </ModalDialog>
  );
}
