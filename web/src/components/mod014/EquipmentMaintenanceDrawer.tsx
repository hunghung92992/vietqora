import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  CheckCircle2,
  Clock,
  Download,
  FileText,
  Loader2,
  Paperclip,
  Plus,
  Upload,
} from "lucide-react";

import {
  DEVICE_STATUS_META,
  MAINTENANCE_LOG_TYPE_META,
  formatDateTimeVn,
  formatDateVn,
  formatFileSize,
  formatVnd,
  isSafeHttpUrl,
  parseOptionalNonNegativeNumber,
} from "@/components/mod014/constants";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { ApiError, apiClient } from "@/lib/api";
import { uploadEvidenceFileTwoStep, validateEvidenceFile } from "@/lib/file-upload";
import type {
  DeviceStatus,
  EquipmentDto,
  MaintenanceLogType,
} from "@/lib/types";

interface EquipmentMaintenanceDrawerProps {
  equipment: EquipmentDto | null;
  onClose: () => void;
  isViewer: boolean;
  showFinancial: boolean;
  onEquipmentMutated: () => void;
}

function toLocalDateTimeInput(d: Date): string {
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export function EquipmentMaintenanceDrawer({
  equipment,
  onClose,
  isViewer,
  showFinancial,
  onEquipmentMutated,
}: EquipmentMaintenanceDrawerProps) {
  const queryClient = useQueryClient();
  const [logType, setLogType] = React.useState<MaintenanceLogType>("CALIBRATION");
  const [reportedAt, setReportedAt] = React.useState("");
  const [startedAt, setStartedAt] = React.useState("");
  const [completedAt, setCompletedAt] = React.useState("");
  const [costAmount, setCostAmount] = React.useState("");
  const [performedBy, setPerformedBy] = React.useState("");
  const [notes, setNotes] = React.useState("");
  const [updateStatus, setUpdateStatus] = React.useState<string>("");
  const [nextCalDate, setNextCalDate] = React.useState("");
  const [pendingFile, setPendingFile] = React.useState<File | null>(null);
  const fileInputRef = React.useRef<HTMLInputElement | null>(null);
  const lastEquipIdRef = React.useRef<string | null>(null);
  const [bannerError, setBannerError] = React.useState<string | null>(null);
  const [bannerSuccess, setBannerSuccess] = React.useState<string | null>(null);
  const [uploadingLogId, setUploadingLogId] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!equipment) {
      lastEquipIdRef.current = null;
      return;
    }
    if (lastEquipIdRef.current === equipment.id) return;
    lastEquipIdRef.current = equipment.id;
    setBannerError(null);
    setBannerSuccess(null);
    setLogType("CALIBRATION");
    const now = new Date();
    const start = new Date(now.getTime() - 45 * 60_000);
    setReportedAt(toLocalDateTimeInput(start));
    setStartedAt(toLocalDateTimeInput(start));
    setCompletedAt(toLocalDateTimeInput(now));
    setCostAmount("");
    setPerformedBy("");
    setNotes("");
    setUpdateStatus("");
    setNextCalDate(equipment.next_calibration_date ?? "");
    setPendingFile(null);
    if (fileInputRef.current) fileInputRef.current.value = "";
  }, [equipment]);

  const logsQuery = useQuery({
    queryKey: ["mod014", "maintenance-logs", equipment?.id],
    queryFn: () => apiClient.listMaintenanceLogs(equipment!.id),
    enabled: Boolean(equipment),
  });

  const previewDowntimeMinutes = React.useMemo(() => {
    const startStr = reportedAt || startedAt;
    if (!startStr || !completedAt) return null;
    const s = new Date(startStr).getTime();
    const e = new Date(completedAt).getTime();
    if (Number.isNaN(s) || Number.isNaN(e) || e < s) return null;
    return Math.floor((e - s) / 60_000);
  }, [reportedAt, startedAt, completedAt]);

  const createMutation = useMutation({
    mutationFn: async () => {
      if (!equipment) throw new Error("Chưa chọn thiết bị.");
      if (pendingFile) {
        const fileErr = validateEvidenceFile(pendingFile);
        if (fileErr) throw new Error(fileErr);
      }
      const parsedCost = showFinancial
        ? parseOptionalNonNegativeNumber(costAmount, "Chi phí thực hiện")
        : undefined;

      const payload = {
        log_type: logType,
        reported_at: reportedAt ? new Date(reportedAt).toISOString() : null,
        started_at: startedAt ? new Date(startedAt).toISOString() : null,
        completed_at: completedAt ? new Date(completedAt).toISOString() : null,
        ...(parsedCost !== undefined ? { cost_amount: parsedCost } : {}),
        performed_by: performedBy.trim() || null,
        notes: notes.trim() || null,
        update_equipment_status: (updateStatus || null) as DeviceStatus | null,
        next_calibration_date: nextCalDate || null,
      };
      const created = await apiClient.createMaintenanceLog(equipment.id, payload);

      let uploadWarning: string | null = null;
      if (pendingFile) {
        try {
          await uploadEvidenceFileTwoStep({
            ownerModule: "MOD-014",
            ownerId: created.id,
            slotCode: `MAINT_${logType}`,
            file: pendingFile,
          });
        } catch (uploadErr) {
          uploadWarning =
            uploadErr instanceof ApiError
              ? uploadErr.detail
              : uploadErr instanceof Error
                ? uploadErr.message
                : "Tải tệp đính kèm thất bại.";
        }
      }
      return { created, hadFile: Boolean(pendingFile), uploadWarning };
    },
    onSuccess: async ({ hadFile, uploadWarning }) => {
      if (uploadWarning) {
        setBannerSuccess("Đã lưu nhật ký bảo trì vào hệ thống.");
        setBannerError(
          `Bản ghi nhật ký đã được tạo nhưng tải tệp đính kèm thất bại (${uploadWarning}). Bạn có thể dùng nút "Đính kèm tệp" trên dòng nhật ký bên dưới để thử lại.`,
        );
      } else {
        setBannerError(null);
        setBannerSuccess(
          hadFile
            ? "Đã ghi nhật ký và đính kèm chứng chỉ (xác thực SHA-256 thành công)."
            : "Đã ghi nhật ký bảo trì / hiệu chuẩn thành công.",
        );
      }
      setCostAmount("");
      setNotes("");
      setPendingFile(null);
      if (fileInputRef.current) fileInputRef.current.value = "";
      await queryClient.invalidateQueries({
        queryKey: ["mod014", "maintenance-logs", equipment?.id],
      });
      onEquipmentMutated();
    },
    onError: (err) => {
      setBannerSuccess(null);
      setBannerError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể ghi nhật ký bảo trì.",
      );
    },
  });

  const handleAttachToExistingLog = async (logId: string, file: File) => {
    setBannerError(null);
    setBannerSuccess(null);
    setUploadingLogId(logId);
    try {
      await uploadEvidenceFileTwoStep({
        ownerModule: "MOD-014",
        ownerId: logId,
        slotCode: "MAINT_CERT",
        file,
      });
      setBannerSuccess(`Đã đính kèm tệp ${file.name} (xác thực SHA-256).`);
      await queryClient.invalidateQueries({
        queryKey: ["mod014", "maintenance-logs", equipment?.id],
      });
    } catch (err) {
      setBannerError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Tải tệp chứng chỉ thất bại.",
      );
    } finally {
      setUploadingLogId(null);
    }
  };

  const handleDownloadFile = async (fileId: string) => {
    try {
      const res = await apiClient.getFileDownloadUrl(fileId);
      if (!isSafeHttpUrl(res.download_url)) {
        setBannerError("Liên kết tải tệp không hợp lệ.");
        return;
      }
      window.open(res.download_url, "_blank", "noopener,noreferrer");
    } catch (err) {
      setBannerError(
        err instanceof ApiError ? err.detail : "Không thể lấy liên kết tải tệp.",
      );
    }
  };

  return (
    <RightDrawer
      open={Boolean(equipment)}
      onClose={onClose}
      size="lg"
      title={equipment ? `Nhật ký Bảo trì / Hiệu chuẩn · ${equipment.code}` : "Nhật ký Thiết bị"}
      description={
        equipment
          ? `${equipment.name} (${equipment.model}) · Hạn hiệu chuẩn: ${formatDateVn(equipment.next_calibration_date)}`
          : undefined
      }
      badge={
        equipment ? (
          <Badge variant={DEVICE_STATUS_META[equipment.status].variant}>
            {DEVICE_STATUS_META[equipment.status].label}
          </Badge>
        ) : undefined
      }
      footer={
        <Button type="button" variant="outline" onClick={onClose}>
          Đóng
        </Button>
      }
    >
      <div className="space-y-5">
        {bannerError && (
          <Alert variant="destructive">
            <AlertCircle className="size-4" />
            <AlertTitle>Thao tác chưa hoàn tất</AlertTitle>
            <AlertDescription>{bannerError}</AlertDescription>
          </Alert>
        )}
        {bannerSuccess && (
          <Alert variant="success">
            <CheckCircle2 className="size-4" />
            <AlertDescription>{bannerSuccess}</AlertDescription>
          </Alert>
        )}

        {/* Form ghi nhật ký mới (ẩn hoàn toàn với VIEWER) */}
        {!isViewer && (
          <form
            onSubmit={(e) => {
              e.preventDefault();
              setBannerError(null);
              setBannerSuccess(null);
              createMutation.mutate();
            }}
            className="space-y-3 rounded-md border border-border bg-muted/25 p-3.5"
          >
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-xs font-semibold text-foreground">
                Ghi nhận Bảo trì / Hiệu chuẩn / Sự cố Downtime
              </h3>
              {previewDowntimeMinutes !== null && (
                <span className="inline-flex items-center gap-1 rounded bg-background px-2 py-0.5 text-[11px] font-medium text-muted-foreground border border-border tabular-nums">
                  <Clock className="size-3" aria-hidden="true" />
                  Downtime dự kiến: {previewDowntimeMinutes} phút
                </span>
              )}
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1">
                <Label htmlFor="ml-type">Loại nghiệp vụ</Label>
                <Select
                  id="ml-type"
                  value={logType}
                  onChange={(e) => setLogType(e.target.value as MaintenanceLogType)}
                >
                  <option value="CALIBRATION">Hiệu chuẩn / Kiểm định</option>
                  <option value="MAINTENANCE">Bảo trì định kỳ</option>
                  <option value="REPAIR">Sự cố / Sửa chữa (Downtime)</option>
                </Select>
              </div>
              <div className="space-y-1">
                <Label htmlFor="ml-performer">Đơn vị / Kỹ sư thực hiện</Label>
                <Input
                  id="ml-performer"
                  value={performedBy}
                  onChange={(e) => setPerformedBy(e.target.value)}
                  placeholder="VD: Trung tâm Kiểm định 3 hoặc KS. Trần Văn B"
                />
              </div>

              <div className="space-y-1">
                <Label htmlFor="ml-reported">Mốc 1 · Thời điểm báo / lập lịch</Label>
                <Input
                  id="ml-reported"
                  type="datetime-local"
                  value={reportedAt}
                  onChange={(e) => setReportedAt(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor="ml-started">Mốc 2 · Bắt đầu xử lý</Label>
                <Input
                  id="ml-started"
                  type="datetime-local"
                  value={startedAt}
                  onChange={(e) => setStartedAt(e.target.value)}
                />
              </div>
              <div className="space-y-1">
                <Label htmlFor="ml-completed">Mốc 3 · Hoàn tất</Label>
                <Input
                  id="ml-completed"
                  type="datetime-local"
                  value={completedAt}
                  onChange={(e) => setCompletedAt(e.target.value)}
                />
              </div>

              <div className="space-y-1">
                <Label htmlFor="ml-next-cal">Cập nhật hạn HC tiếp theo</Label>
                <Input
                  id="ml-next-cal"
                  type="date"
                  value={nextCalDate}
                  onChange={(e) => setNextCalDate(e.target.value)}
                />
              </div>

              <div className="space-y-1">
                <Label htmlFor="ml-status-sync">Đồng bộ trạng thái thiết bị</Label>
                <Select
                  id="ml-status-sync"
                  value={updateStatus}
                  onChange={(e) => setUpdateStatus(e.target.value)}
                >
                  <option value="">Giữ nguyên trạng thái hiện tại</option>
                  <option value="ACTIVE">Đang hoạt động (ACTIVE)</option>
                  <option value="MAINTENANCE">Đang bảo trì (MAINTENANCE)</option>
                  <option value="BROKEN">Đang sự cố (BROKEN)</option>
                </Select>
              </div>

              {showFinancial && (
                <div className="space-y-1">
                  <Label htmlFor="ml-cost">Chi phí thực hiện (VNĐ)</Label>
                  <Input
                    id="ml-cost"
                    type="number"
                    min={0}
                    step={1000}
                    value={costAmount}
                    onChange={(e) => setCostAmount(e.target.value)}
                    placeholder="VD: 3500000"
                  />
                </div>
              )}

              <div className="space-y-1 sm:col-span-2">
                <Label htmlFor="ml-notes">Nội dung công việc / Kết quả nghiệm thu</Label>
                <Input
                  id="ml-notes"
                  value={notes}
                  onChange={(e) => setNotes(e.target.value)}
                  placeholder="Mô tả chi tiết bảo trì, thay thế linh kiện hoặc sai số hiệu chuẩn…"
                />
              </div>

              <div className="space-y-1 sm:col-span-2">
                <Label htmlFor="ml-cert-file">
                  Chứng chỉ hiệu chuẩn / Biên bản đính kèm (PDF, PNG, JPEG, WebP — xác thực SHA-256)
                </Label>
                <div className="flex flex-wrap items-center gap-2">
                  <Input
                    ref={fileInputRef}
                    id="ml-cert-file"
                    type="file"
                    accept=".pdf,.png,.jpg,.jpeg,.webp,.docx,.xlsx"
                    className="h-9 max-w-sm text-xs file:mr-2 file:rounded file:border-0 file:bg-secondary file:px-2 file:py-1 file:text-xs file:font-medium"
                    onChange={(e) => setPendingFile(e.target.files?.[0] ?? null)}
                  />
                  {pendingFile && (
                    <span className="text-xs text-muted-foreground">
                      Đã chọn: {pendingFile.name} ({formatFileSize(pendingFile.size)})
                    </span>
                  )}
                </div>
              </div>
            </div>

            <div className="flex justify-end pt-1">
              <Button type="submit" size="sm" disabled={createMutation.isPending}>
                {createMutation.isPending ? (
                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                ) : (
                  <Plus className="size-3.5" aria-hidden="true" />
                )}
                Lưu nhật ký
              </Button>
            </div>
          </form>
        )}

        {/* Danh sách lịch sử nhật ký */}
        <section className="space-y-2.5">
          <div className="flex items-center justify-between gap-2">
            <h3 className="text-xs font-semibold text-foreground">
              Lịch sử Bảo trì & Hiệu chuẩn ({logsQuery.data?.total ?? 0})
            </h3>
            {logsQuery.data && (
              <span className="text-xs text-muted-foreground tabular-nums">
                Tổng Downtime tích lũy:{" "}
                <strong className="text-foreground">
                  {logsQuery.data.total_downtime_minutes} phút
                </strong>
              </span>
            )}
          </div>

          {logsQuery.isLoading ? (
            <div className="flex items-center justify-center py-8 text-sm text-muted-foreground">
              <Loader2 className="mr-2 size-4 animate-spin" aria-hidden="true" />
              Đang tải lịch sử nhật ký…
            </div>
          ) : !logsQuery.data?.items.length ? (
            <div className="rounded-md border border-dashed border-border py-8 text-center text-xs text-muted-foreground">
              Chưa có bản ghi bảo trì, hiệu chuẩn hoặc sự cố nào cho thiết bị này.
            </div>
          ) : (
            <div className="space-y-2.5">
              {logsQuery.data.items.map((log) => (
                <article
                  key={log.id}
                  className="rounded-md border border-border bg-card p-3 space-y-2"
                >
                  <div className="flex flex-wrap items-center justify-between gap-2">
                    <div className="flex items-center gap-2">
                      <Badge variant={MAINTENANCE_LOG_TYPE_META[log.log_type].variant}>
                        {MAINTENANCE_LOG_TYPE_META[log.log_type].label}
                      </Badge>
                      <span className="text-xs text-muted-foreground tabular-nums">
                        {formatDateTimeVn(log.completed_at ?? log.started_at ?? log.created_at)}
                      </span>
                    </div>
                    <div className="flex items-center gap-2 text-xs tabular-nums">
                      {log.downtime_minutes !== null && (
                        <Badge variant="outline">Downtime {log.downtime_minutes} phút</Badge>
                      )}
                      {showFinancial && log.cost_amount !== undefined && (
                        <span className="font-semibold text-foreground">
                          {formatVnd(log.cost_amount)}
                        </span>
                      )}
                    </div>
                  </div>

                  {(log.performed_by || log.notes) && (
                    <div className="text-xs text-foreground space-y-0.5">
                      {log.performed_by && (
                        <p className="text-muted-foreground">
                          Thực hiện: <span className="text-foreground font-medium">{log.performed_by}</span>
                        </p>
                      )}
                      {log.notes && <p>{log.notes}</p>}
                    </div>
                  )}

                  {/* Tệp bằng chứng đã COMMITTED */}
                  <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border/60 pt-2">
                    <div className="flex flex-wrap items-center gap-1.5">
                      {log.evidence_files.length === 0 ? (
                        <span className="text-[11px] text-muted-foreground inline-flex items-center gap-1">
                          <Paperclip className="size-3" aria-hidden="true" />
                          Chưa đính kèm chứng chỉ
                        </span>
                      ) : (
                        log.evidence_files.map((f) => (
                          <button
                            key={f.id}
                            type="button"
                            onClick={() => handleDownloadFile(f.id)}
                            className="inline-flex items-center gap-1.5 rounded border border-border bg-muted/40 px-2 py-0.5 text-[11px] font-medium text-primary hover:bg-muted transition-colors"
                            title={`SHA-256: ${f.sha256}`}
                          >
                            <FileText className="size-3 shrink-0" aria-hidden="true" />
                            <span className="max-w-[180px] truncate">{f.file_name}</span>
                            <Download className="size-3 shrink-0 opacity-70" aria-hidden="true" />
                          </button>
                        ))
                      )}
                    </div>

                    {!isViewer && (
                      <label className="inline-flex cursor-pointer items-center gap-1 rounded border border-border bg-card px-2 py-0.5 text-[11px] font-medium text-foreground hover:bg-muted focus-within:ring-2 focus-within:ring-ring">
                        {uploadingLogId === log.id ? (
                          <Loader2 className="size-3 animate-spin" aria-hidden="true" />
                        ) : (
                          <Upload className="size-3" aria-hidden="true" />
                        )}
                        Đính kèm tệp
                        <input
                          type="file"
                          className="sr-only"
                          accept=".pdf,.png,.jpg,.jpeg,.webp,.docx,.xlsx"
                          disabled={uploadingLogId === log.id}
                          onChange={(e) => {
                            const f = e.target.files?.[0];
                            if (f) void handleAttachToExistingLog(log.id, f);
                            e.target.value = "";
                          }}
                        />
                      </label>
                    )}
                  </div>
                </article>
              ))}
            </div>
          )}
        </section>
      </div>
    </RightDrawer>
  );
}
