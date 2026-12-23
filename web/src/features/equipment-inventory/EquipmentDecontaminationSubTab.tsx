import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  CheckCircle2,
  FileDown,
  Loader2,
  Plus,
  ShieldCheck,
} from "lucide-react";

import {
  DECONTAMINATION_AGENT_PRESETS,
  DECONTAMINATION_POST_STATUS_LABELS,
  DECONTAMINATION_REASON_LABELS,
  formatDateTimeVn,
} from "@/features/equipment-inventory/constants";
import type { EquipmentDocxTemplateConfig } from "@/features/equipment-inventory/equipmentDocxConfig";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { ApiError, apiClient } from "@/lib/api";
import type {
  DecontaminationDetailsJson,
  DecontaminationPostStatus,
  DecontaminationReason,
  EquipmentDto,
  EquipmentLogsListResponse,
  MeResponse,
} from "@/lib/types";

interface EquipmentDecontaminationSubTabProps {
  equipmentList: EquipmentDto[];
  isViewer: boolean;
  me: MeResponse | null;
  docxConfig: EquipmentDocxTemplateConfig;
  onEquipmentMutated: () => void;
}

function toLocalDateTimeNow(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}T${pad(d.getHours())}:${pad(d.getMinutes())}`;
}

export async function listEquipmentDecontaminationRegister(equipmentId?: string) {
  const limit = 500;
  const items: EquipmentLogsListResponse["items"] = [];
  for (let offset = 0; ; offset += limit) {
    const page = await apiClient.listLabEquipmentLogs({
      log_type: "DECONTAMINATION",
      equipment_id: equipmentId,
      limit,
      offset,
    });
    items.push(...page.items);
    if (page.items.length < limit) return items;
  }
}

export function EquipmentDecontaminationSubTab({
  equipmentList,
  isViewer,
  me,
  docxConfig,
  onEquipmentMutated,
}: EquipmentDecontaminationSubTabProps) {
  const queryClient = useQueryClient();
  const [filterEqId, setFilterEqId] = React.useState("");
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [equipmentId, setEquipmentId] = React.useState("");
  const [performedAt, setPerformedAt] = React.useState(() => toLocalDateTimeNow());
  const [deconReason, setDeconReason] = React.useState<DecontaminationReason>("REPAIR");
  const [deconAgent, setDeconAgent] = React.useState("Cồn 70°");
  const [postStatus, setPostStatus] = React.useState<DecontaminationPostStatus>("SENT_REPAIR");
  const [performedBy, setPerformedBy] = React.useState("");
  const [notes, setNotes] = React.useState("");
  const [bannerSuccess, setBannerSuccess] = React.useState<string | null>(null);
  const [bannerError, setBannerError] = React.useState<string | null>(null);
  const [formError, setFormError] = React.useState<string | null>(null);
  const [exporting, setExporting] = React.useState(false);

  const logsQuery = useQuery({
    queryKey: ["mod014", "equipment-logs", "DECONTAMINATION", filterEqId],
    queryFn: () =>
      apiClient.listLabEquipmentLogs({
        log_type: "DECONTAMINATION",
        equipment_id: filterEqId || undefined,
      }),
  });

  const logs = logsQuery.data?.items ?? [];

  const openNewDrawer = () => {
    setFormError(null);
    setEquipmentId(filterEqId || equipmentList[0]?.id || "");
    setPerformedAt(toLocalDateTimeNow());
    setDeconReason("REPAIR");
    setDeconAgent("Cồn 70°");
    setPostStatus("SENT_REPAIR");
    setPerformedBy(me?.user.full_name ?? "");
    setNotes("");
    setDrawerOpen(true);
  };

  const createMutation = useMutation({
    mutationFn: async () => {
      if (!equipmentId) throw new Error("Vui lòng chọn thiết bị cần khử nhiễm.");
      if (!deconAgent.trim()) throw new Error("Vui lòng nhập vật liệu dùng khử nhiễm.");
      return apiClient.createMaintenanceLog(equipmentId, {
        log_type: "DECONTAMINATION",
        completed_at: performedAt ? new Date(performedAt).toISOString() : new Date().toISOString(),
        performed_by: performedBy.trim() || null,
        notes: notes.trim() || null,
        details_json: {
          decon_reason: deconReason,
          decon_agent: deconAgent.trim(),
          post_status: postStatus,
        },
      });
    },
    onSuccess: async () => {
      setDrawerOpen(false);
      setBannerError(null);
      setBannerSuccess("Đã ghi nhận Phiếu khử nhiễm trang thiết bị (BM.11) vào hồ sơ.");
      await queryClient.invalidateQueries({
        queryKey: ["mod014", "equipment-logs", "DECONTAMINATION"],
      });
      onEquipmentMutated();
    },
    onError: (err) => {
      setFormError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể lưu phiếu khử nhiễm.",
      );
    },
  });

  const handleExportBm11 = async () => {
    if (exporting) return;
    setBannerError(null);
    setExporting(true);
    try {
      const fileName = await (await import("./equipmentDocxExport")).exportEquipmentBm11Docx({
        logs: await listEquipmentDecontaminationRegister(filterEqId || undefined),
        tenant: me?.tenant,
        config: docxConfig,
      });
      setBannerSuccess(`Đã xuất ${fileName}.`);
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : "Không thể xuất BM.11.");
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

      <Card>
        <CardContent className="p-3">
          <div className="flex flex-col gap-2.5 sm:flex-row sm:items-center sm:justify-between">
            <div className="flex flex-wrap items-center gap-2">
              <Select
                value={filterEqId}
                onChange={(e) => setFilterEqId(e.target.value)}
                className="h-9 w-auto min-w-[220px] text-xs"
                aria-label="Lọc sổ khử nhiễm theo thiết bị"
              >
                <option value="">Tất cả thiết bị ({logs.length} lượt khử nhiễm)</option>
                {equipmentList.map((eq) => (
                  <option key={eq.id} value={eq.id}>
                    {eq.code} — {eq.name}
                  </option>
                ))}
              </Select>
            </div>

            <div className="flex flex-wrap items-center gap-2">
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-9 text-xs"
                disabled={exporting || logsQuery.isLoading}
                onClick={() => void handleExportBm11()}
                data-testid="bm11-export-docx-btn"
              >
                {exporting ? (
                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                ) : (
                  <FileDown className="size-3.5 text-primary" aria-hidden="true" />
                )}
                Xuất BM.11 (.docx)
              </Button>
              {!isViewer && (
                <Button
                  type="button"
                  size="sm"
                  className="h-9 text-xs"
                  disabled={equipmentList.length === 0}
                  onClick={openNewDrawer}
                  data-testid="bm11-new-btn"
                >
                  <Plus className="size-3.5" aria-hidden="true" />
                  Ghi khử nhiễm TTB
                </Button>
              )}
            </div>
          </div>
        </CardContent>
      </Card>

      <Card>
        <div
          className="overflow-x-auto rounded-lg focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
          tabIndex={0}
          role="region"
          aria-label="Bảng theo dõi khử nhiễm trang thiết bị BM.11"
        >
          <table className="w-full min-w-[860px] border-collapse text-[13px]">
            <thead>
              <tr className="border-b border-border bg-muted/50 text-left text-xs font-semibold text-muted-foreground">
                <th scope="col" className="h-9 px-3 text-center">STT</th>
                <th scope="col" className="h-9 px-3">Thời gian</th>
                <th scope="col" className="h-9 px-3">Thiết bị</th>
                <th scope="col" className="h-9 px-3">Lý do khử nhiễm (*)</th>
                <th scope="col" className="h-9 px-3">Vật liệu khử nhiễm</th>
                <th scope="col" className="h-9 px-3">Tình trạng sau khử nhiễm (**)</th>
                <th scope="col" className="h-9 px-3">Người thực hiện</th>
                <th scope="col" className="h-9 px-3">Ghi chú</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {logsQuery.isLoading ? (
                <tr>
                  <td colSpan={8} className="py-10 text-center text-muted-foreground">
                    <Loader2 className="mr-2 inline size-4 animate-spin" aria-hidden="true" />
                    Đang tải sổ khử nhiễm…
                  </td>
                </tr>
              ) : logs.length === 0 ? (
                <tr>
                  <td colSpan={8} className="py-10 text-center text-muted-foreground">
                    Chưa có lượt khử nhiễm nào được ghi nhận (bắt buộc theo XN.QTQL.014 trước sửa chữa, hiệu chuẩn hoặc thanh lý).
                  </td>
                </tr>
              ) : (
                logs.map((log, idx) => {
                  const d = (log.details_json ?? {}) as Partial<DecontaminationDetailsJson>;
                  return (
                    <tr key={log.id} className="h-10 hover:bg-muted/35">
                      <td className="px-3 text-center text-xs text-muted-foreground tabular-nums">
                        {idx + 1}
                      </td>
                      <td className="px-3 text-xs tabular-nums">
                        {formatDateTimeVn(log.completed_at ?? log.created_at)}
                      </td>
                      <td className="px-3">
                        <div className="font-medium text-foreground">{log.equipment_name}</div>
                        <div className="text-[11px] text-muted-foreground">{log.equipment_code}</div>
                      </td>
                      <td className="px-3">
                        <Badge variant="outline">
                          {d.decon_reason
                            ? (DECONTAMINATION_REASON_LABELS[d.decon_reason] ?? d.decon_reason)
                            : "—"}
                        </Badge>
                      </td>
                      <td className="px-3 text-xs text-foreground">{d.decon_agent ?? "—"}</td>
                      <td className="px-3">
                        <Badge variant="secondary">
                          {d.post_status
                            ? (DECONTAMINATION_POST_STATUS_LABELS[d.post_status] ?? d.post_status)
                            : "—"}
                        </Badge>
                      </td>
                      <td className="px-3 text-xs text-foreground">{log.performed_by ?? "—"}</td>
                      <td className="max-w-[200px] truncate px-3 text-xs text-muted-foreground">
                        {log.notes ?? "—"}
                      </td>
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </Card>

      {!isViewer && (
        <RightDrawer
          open={drawerOpen}
          onClose={() => setDrawerOpen(false)}
          size="sm"
          title="Ghi nhận Khử nhiễm Thiết bị (BM.11)"
          description="Thực hiện vệ sinh và khử nhiễm trước khi gửi hiệu chuẩn, sửa chữa hoặc làm thủ tục thanh lý theo XN.QTQL.014."
          footer={
            <>
              <Button
                type="button"
                variant="outline"
                onClick={() => setDrawerOpen(false)}
                disabled={createMutation.isPending}
              >
                Hủy
              </Button>
              <Button
                type="submit"
                form="bm11-decon-form"
                disabled={createMutation.isPending}
                data-testid="bm11-submit-btn"
              >
                {createMutation.isPending ? (
                  <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                ) : (
                  <ShieldCheck className="size-4" aria-hidden="true" />
                )}
                Lưu phiếu BM.11
              </Button>
            </>
          }
        >
          <form
            id="bm11-decon-form"
            className="space-y-4"
            onSubmit={(e) => {
              e.preventDefault();
              setFormError(null);
              createMutation.mutate();
            }}
          >
            {formError && (
              <Alert variant="destructive">
                <AlertCircle className="size-4" aria-hidden="true" />
                <AlertDescription>{formError}</AlertDescription>
              </Alert>
            )}

            <div className="space-y-1.5">
              <Label htmlFor="decon-eq">
                Thiết bị khử nhiễm <span className="text-destructive">*</span>
              </Label>
              <Select
                id="decon-eq"
                value={equipmentId}
                onChange={(e) => setEquipmentId(e.target.value)}
                required
              >
                {equipmentList.map((eq) => (
                  <option key={eq.id} value={eq.id}>
                    {eq.code} — {eq.name}
                  </option>
                ))}
              </Select>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="decon-time">Thời gian thực hiện</Label>
              <Input
                id="decon-time"
                type="datetime-local"
                value={performedAt}
                onChange={(e) => setPerformedAt(e.target.value)}
              />
            </div>

            <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
              <div className="space-y-1.5">
                <Label htmlFor="decon-reason">
                  Lý do khử nhiễm (*) <span className="text-destructive">*</span>
                </Label>
                <Select
                  id="decon-reason"
                  value={deconReason}
                  onChange={(e) => {
                    const next = e.target.value as DecontaminationReason;
                    setDeconReason(next);
                    if (next === "CALIBRATION") setPostStatus("SENT_CALIBRATION");
                    else if (next === "REPAIR") setPostStatus("SENT_REPAIR");
                    else if (next === "LIQUIDATION") setPostStatus("LIQUIDATION");
                    else setPostStatus("NORMAL");
                  }}
                >
                  {(Object.keys(DECONTAMINATION_REASON_LABELS) as DecontaminationReason[]).map((k) => (
                    <option key={k} value={k}>
                      {DECONTAMINATION_REASON_LABELS[k]}
                    </option>
                  ))}
                </Select>
              </div>
              <div className="space-y-1.5">
                <Label htmlFor="decon-post">
                  Tình trạng sau khử nhiễm (**) <span className="text-destructive">*</span>
                </Label>
                <Select
                  id="decon-post"
                  value={postStatus}
                  onChange={(e) => setPostStatus(e.target.value as DecontaminationPostStatus)}
                >
                  {(
                    Object.keys(DECONTAMINATION_POST_STATUS_LABELS) as DecontaminationPostStatus[]
                  ).map((k) => (
                    <option key={k} value={k}>
                      {DECONTAMINATION_POST_STATUS_LABELS[k]}
                    </option>
                  ))}
                </Select>
              </div>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="decon-agent">
                Vật liệu dùng khử nhiễm <span className="text-destructive">*</span>
              </Label>
              <Input
                id="decon-agent"
                value={deconAgent}
                onChange={(e) => setDeconAgent(e.target.value)}
                placeholder="VD: Cồn 70°, Javel 0.5%…"
                required
                maxLength={200}
              />
              <div className="flex flex-wrap gap-1.5 pt-1">
                {DECONTAMINATION_AGENT_PRESETS.map((preset) => (
                  <button
                    key={preset}
                    type="button"
                    onClick={() => setDeconAgent(preset)}
                    className="rounded border border-border bg-muted/50 px-2 py-0.5 text-[11px] text-foreground hover:bg-muted"
                  >
                    {preset}
                  </button>
                ))}
              </div>
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="decon-performer">Người thực hiện</Label>
              <Input
                id="decon-performer"
                value={performedBy}
                onChange={(e) => setPerformedBy(e.target.value)}
                maxLength={150}
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="decon-notes">Ghi chú</Label>
              <Textarea
                id="decon-notes"
                value={notes}
                onChange={(e) => setNotes(e.target.value)}
                rows={3}
                placeholder="Bề mặt máy, buồng đo, phụ kiện đi kèm đã vệ sinh đạt…"
                maxLength={1000}
              />
            </div>
          </form>
        </RightDrawer>
      )}
    </div>
  );
}
