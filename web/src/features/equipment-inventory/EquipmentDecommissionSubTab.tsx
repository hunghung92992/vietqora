import * as React from "react";
import { useMutation } from "@tanstack/react-query";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  FileDown,
  FileText,
  Loader2,
  Save,
  ShieldCheck,
} from "lucide-react";

import {
  DEVICE_STATUS_META,
  DIRECTOR_DECISION_LABELS,
  DIRECTOR_TRANSFER_TARGET_LABELS,
  formatDateVn,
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
  DirectorDecision,
  DirectorTransferTarget,
  EquipmentDto,
  MeResponse,
} from "@/lib/types";

interface EquipmentDecommissionSubTabProps {
  equipmentList: EquipmentDto[];
  isViewer: boolean;
  canManageEquipment: boolean;
  me: MeResponse | null;
  docxConfig: EquipmentDocxTemplateConfig;
  onEquipmentMutated: () => void;
  onOpenDecontamination: () => void;
}

export function EquipmentDecommissionSubTab({
  equipmentList,
  isViewer,
  canManageEquipment,
  me,
  docxConfig,
  onEquipmentMutated,
  onOpenDecontamination,
}: EquipmentDecommissionSubTabProps) {
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [targetEqId, setTargetEqId] = React.useState("");
  const [damageStatus, setDamageStatus] = React.useState("");
  const [otherRequests, setOtherRequests] = React.useState("");
  const [directorDecision, setDirectorDecision] = React.useState<DirectorDecision>("PENDING");
  const [transferTargets, setTransferTargets] = React.useState<DirectorTransferTarget[]>([]);
  const [directorNote1, setDirectorNote1] = React.useState("");
  const [directorNote2, setDirectorNote2] = React.useState("");
  const [markRetired, setMarkRetired] = React.useState(true);
  const [bannerSuccess, setBannerSuccess] = React.useState<string | null>(null);
  const [bannerError, setBannerError] = React.useState<string | null>(null);
  const [formError, setFormError] = React.useState<string | null>(null);
  const [exportingKey, setExportingKey] = React.useState<string | null>(null);

  const inactiveItems = React.useMemo(
    () =>
      equipmentList.filter(
        (e) => e.status === "RETIRED" || Boolean(e.qtql014_meta?.decommission_reason),
      ),
    [equipmentList],
  );

  const selectedEquipment = React.useMemo(
    () => equipmentList.find((e) => e.id === targetEqId) ?? null,
    [equipmentList, targetEqId],
  );

  const openProposalDrawer = (eq?: EquipmentDto) => {
    const chosen = eq ?? inactiveItems[0] ?? equipmentList[0];
    if (!chosen) return;
    const meta = chosen.qtql014_meta ?? {};
    setFormError(null);
    setTargetEqId(chosen.id);
    setDamageStatus(meta.decommission_reason ?? "");
    setOtherRequests(meta.decommission_request ?? "");
    setDirectorDecision(meta.director_decision ?? "PENDING");
    setTransferTargets(
      Array.isArray(meta.director_transfer_targets) ? meta.director_transfer_targets : [],
    );
    const notesArr = Array.isArray(meta.director_notes) ? meta.director_notes : [];
    setDirectorNote1(notesArr[0] ?? "");
    setDirectorNote2(notesArr[1] ?? "");
    setMarkRetired(chosen.status === "RETIRED");
    setDrawerOpen(true);
  };

  const toggleTarget = (target: DirectorTransferTarget) => {
    setTransferTargets((prev) =>
      prev.includes(target) ? prev.filter((t) => t !== target) : [...prev, target],
    );
  };

  const saveProposalMutation = useMutation({
    mutationFn: async () => {
      if (!selectedEquipment) throw new Error("Vui lòng chọn thiết bị.");
      if (damageStatus.trim().length < 2) {
        throw new Error("Vui lòng mô tả tình trạng hư hỏng (Mục 8 của BM.10).");
      }
      const notesList = [directorNote1.trim(), directorNote2.trim()].filter(Boolean);
      return apiClient.createMaintenanceLog(selectedEquipment.id, {
        log_type: "DECOMMISSION",
        completed_at: new Date().toISOString(),
        performed_by: me?.user.full_name ?? null,
        notes: otherRequests.trim() || "Lập phiếu đề nghị thanh lý trang thiết bị (BM.10)",
        update_equipment_status: markRetired ? "RETIRED" : null,
        details_json: {
          damage_status: damageStatus.trim(),
          other_requests: otherRequests.trim() || undefined,
          director_decision: directorDecision,
          director_transfer_targets: directorDecision === "APPROVED_TRANSFER" ? transferTargets : [],
          director_notes: notesList,
        },
      });
    },
    onSuccess: () => {
      setDrawerOpen(false);
      setBannerError(null);
      setBannerSuccess("Đã lưu Phiếu đề nghị thanh lý thiết bị (BM.10) và cập nhật danh sách BM.09.");
      onEquipmentMutated();
    },
    onError: (err) => {
      setFormError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể lưu phiếu đề nghị thanh lý.",
      );
    },
  });

  const handleExportBm09 = async () => {
    if (exportingKey) return;
    setBannerError(null);
    setExportingKey("BM09");
    try {
      const fileName = await (await import("./equipmentDocxExport")).exportEquipmentBm09Docx({
        items: inactiveItems,
        tenant: me?.tenant,
        config: docxConfig,
      });
      setBannerSuccess(`Đã xuất ${fileName}.`);
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : "Không thể xuất BM.09.");
    } finally {
      setExportingKey(null);
    }
  };

  const handleExportBm10 = async (eq: EquipmentDto) => {
    if (exportingKey) return;
    setBannerError(null);
    setExportingKey(eq.id);
    try {
      const fileName = await (await import("./equipmentDocxExport")).exportEquipmentBm10Docx({
        equipment: eq,
        tenant: me?.tenant,
        config: docxConfig,
      });
      setBannerSuccess(`Đã xuất ${fileName}.`);
    } catch (err) {
      setBannerError(err instanceof Error ? err.message : "Không thể xuất BM.10.");
    } finally {
      setExportingKey(null);
    }
  };

  const showActionsCol = !isViewer && canManageEquipment;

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
            <p className="text-xs text-muted-foreground">
              Theo Mục 5.6 (<strong className="text-foreground">XN.QTQL.014</strong>): thiết bị ngừng sử dụng / hỏng nặng cần{" "}
              <strong className="text-foreground">khử nhiễm (BM.11)</strong> trước khi cập nhật danh sách{" "}
              <strong className="text-foreground">BM.09</strong> và lập phiếu đề nghị thanh lý{" "}
              <strong className="text-foreground">BM.10</strong>.
            </p>
            <div className="flex flex-wrap items-center gap-2 shrink-0">
              <Button
                type="button"
                variant="outline"
                size="sm"
                className="h-9 text-xs"
                disabled={exportingKey === "BM09"}
                onClick={() => void handleExportBm09()}
                data-testid="bm09-export-docx-btn"
              >
                {exportingKey === "BM09" ? (
                  <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                ) : (
                  <FileDown className="size-3.5 text-primary" aria-hidden="true" />
                )}
                Xuất DS BM.09 (.docx)
              </Button>
              {showActionsCol && (
                <Button
                  type="button"
                  size="sm"
                  className="h-9 text-xs"
                  disabled={equipmentList.length === 0}
                  onClick={() => openProposalDrawer()}
                  data-testid="bm10-new-btn"
                >
                  <FileText className="size-3.5" aria-hidden="true" />
                  Lập phiếu BM.10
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
          aria-label="Danh sách thiết bị không sử dụng hoặc chờ thanh lý BM.09"
        >
          <table className="w-full min-w-[880px] border-collapse text-[13px]">
            <thead>
              <tr className="border-b border-border bg-muted/50 text-left text-xs font-semibold text-muted-foreground">
                <th scope="col" className="h-9 px-3 text-center">STT</th>
                <th scope="col" className="h-9 px-3">Thiết bị / Mã số</th>
                <th scope="col" className="h-9 px-3">Model / Serial</th>
                <th scope="col" className="h-9 px-3">Nước SX / Năm HĐ</th>
                <th scope="col" className="h-9 px-3">Khử nhiễm (BM.11)</th>
                <th scope="col" className="h-9 px-3">Trạng thái BM.10</th>
                {showActionsCol && (
                  <th scope="col" className="h-9 px-3 text-right">Thao tác</th>
                )}
              </tr>
            </thead>
            <tbody className="divide-y divide-border">
              {inactiveItems.length === 0 ? (
                <tr>
                  <td
                    colSpan={showActionsCol ? 7 : 6}
                    className="py-10 text-center text-muted-foreground"
                  >
                    Hiện không có thiết bị nào trong danh sách ngừng sử dụng / chờ thanh lý.
                  </td>
                </tr>
              ) : (
                inactiveItems.map((eq, idx) => {
                  const meta = eq.qtql014_meta ?? {};
                  const hasDecon = Boolean(meta.last_decontamination_at);
                  const yearInUse = eq.commissioned_date ? eq.commissioned_date.slice(0, 4) : "—";
                  return (
                    <tr key={eq.id} className="h-10 hover:bg-muted/35">
                      <td className="px-3 text-center text-xs text-muted-foreground tabular-nums">
                        {idx + 1}
                      </td>
                      <td className="px-3 py-1.5">
                        <div className="font-medium text-foreground">{eq.name}</div>
                        <div className="flex items-center gap-1.5 text-[11px] text-muted-foreground">
                          <span>{eq.code}</span>
                          <Badge variant={DEVICE_STATUS_META[eq.status].variant} className="text-[10px]">
                            {DEVICE_STATUS_META[eq.status].label}
                          </Badge>
                        </div>
                      </td>
                      <td className="px-3 py-1.5 text-xs">
                        <div>{eq.model || "—"}</div>
                        <div className="text-[11px] text-muted-foreground tabular-nums">
                          {eq.serial_number ? `SN: ${eq.serial_number}` : "—"}
                        </div>
                      </td>
                      <td className="px-3 py-1.5 text-xs">
                        <div>{eq.country_of_origin || "—"}</div>
                        <div className="text-[11px] text-muted-foreground tabular-nums">
                          Năm HĐ: {yearInUse}
                        </div>
                      </td>
                      <td className="px-3 py-1.5">
                        {hasDecon ? (
                          <Badge variant="success" className="gap-1">
                            <ShieldCheck className="size-3" aria-hidden="true" />
                            Đã KN {formatDateVn(meta.last_decontamination_at)}
                          </Badge>
                        ) : (
                          <Badge variant="warning" className="gap-1">
                            <AlertTriangle className="size-3" aria-hidden="true" />
                            Chưa khử nhiễm
                          </Badge>
                        )}
                      </td>
                      <td className="px-3 py-1.5 text-xs">
                        {meta.decommission_reason ? (
                          <div>
                            <Badge variant="outline">
                              {meta.director_decision
                                ? DIRECTOR_DECISION_LABELS[meta.director_decision]
                                : "Đã lập BM.10"}
                            </Badge>
                            <div className="mt-0.5 max-w-[200px] truncate text-[11px] text-muted-foreground">
                              {meta.decommission_reason}
                            </div>
                          </div>
                        ) : (
                          <span className="text-muted-foreground">Chưa lập phiếu BM.10</span>
                        )}
                      </td>
                      {showActionsCol && (
                        <td className="px-3 py-1.5 text-right">
                          <div className="inline-flex items-center justify-end gap-1">
                            <Button
                              type="button"
                              variant="outline"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              onClick={() => openProposalDrawer(eq)}
                            >
                              Hồ sơ BM.10
                            </Button>
                            <Button
                              type="button"
                              variant="ghost"
                              size="sm"
                              className="h-7 px-2 text-xs"
                              disabled={exportingKey === eq.id}
                              onClick={() => void handleExportBm10(eq)}
                              data-testid={`bm10-export-${eq.code}`}
                            >
                              {exportingKey === eq.id ? (
                                <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                              ) : (
                                <FileDown className="size-3.5 text-primary" aria-hidden="true" />
                              )}
                              BM.10
                            </Button>
                          </div>
                        </td>
                      )}
                    </tr>
                  );
                })
              )}
            </tbody>
          </table>
        </div>
      </Card>

      {showActionsCol && (
        <RightDrawer
          open={drawerOpen}
          onClose={() => setDrawerOpen(false)}
          size="lg"
          title="Phiếu Đề nghị Thanh lý Thiết bị (BM.10)"
          description="Cập nhật tình trạng hư hỏng (Mục 8), yêu cầu khác (Mục 9) và ý kiến Lãnh đạo BV (Mục 10) theo XN.QTQL.014."
          footer={
            <>
              <Button
                type="button"
                variant="outline"
                onClick={() => setDrawerOpen(false)}
                disabled={saveProposalMutation.isPending}
              >
                Hủy
              </Button>
              <Button
                type="submit"
                form="bm10-proposal-form"
                disabled={saveProposalMutation.isPending}
                data-testid="bm10-submit-btn"
              >
                {saveProposalMutation.isPending ? (
                  <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                ) : (
                  <Save className="size-4" aria-hidden="true" />
                )}
                Lưu đề nghị BM.10
              </Button>
            </>
          }
        >
          <form
            id="bm10-proposal-form"
            className="space-y-4"
            onSubmit={(e) => {
              e.preventDefault();
              setFormError(null);
              saveProposalMutation.mutate();
            }}
          >
            {formError && (
              <Alert variant="destructive">
                <AlertCircle className="size-4" aria-hidden="true" />
                <AlertDescription>{formError}</AlertDescription>
              </Alert>
            )}

            <div className="space-y-1.5">
              <Label htmlFor="bm10-eq">
                Chọn thiết bị đề nghị thanh lý <span className="text-destructive">*</span>
              </Label>
              <Select
                id="bm10-eq"
                value={targetEqId}
                onChange={(e) => {
                  const nextEq = equipmentList.find((item) => item.id === e.target.value);
                  setTargetEqId(e.target.value);
                  if (nextEq) {
                    setDamageStatus(nextEq.qtql014_meta?.decommission_reason ?? "");
                    setOtherRequests(nextEq.qtql014_meta?.decommission_request ?? "");
                  }
                }}
              >
                {equipmentList.map((eq) => (
                  <option key={eq.id} value={eq.id}>
                    {eq.code} — {eq.name} ({DEVICE_STATUS_META[eq.status].label})
                  </option>
                ))}
              </Select>
            </div>

            {selectedEquipment && !selectedEquipment.qtql014_meta?.last_decontamination_at && (
              <Alert variant="warning">
                <AlertTriangle className="size-4" aria-hidden="true" />
                <AlertDescription className="flex flex-wrap items-center justify-between gap-2">
                  <span>
                    Thiết bị này chưa có phiếu khử nhiễm (BM.11). Theo Mục 5.6 XN.QTQL.014, cần khử nhiễm trước khi thanh lý.
                  </span>
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-7 text-xs"
                    onClick={() => {
                      setDrawerOpen(false);
                      onOpenDecontamination();
                    }}
                  >
                    Mở tab Khử nhiễm BM.11
                  </Button>
                </AlertDescription>
              </Alert>
            )}

            <div className="space-y-1.5">
              <Label htmlFor="bm10-damage">
                8. Tình trạng hư hỏng <span className="text-destructive">*</span>
              </Label>
              <Textarea
                id="bm10-damage"
                value={damageStatus}
                onChange={(e) => setDamageStatus(e.target.value)}
                rows={3}
                required
                placeholder="Mô tả chi tiết tình trạng hư hỏng không thể khắc phục hoặc không còn phù hợp quy trình XN…"
                maxLength={2000}
              />
            </div>

            <div className="space-y-1.5">
              <Label htmlFor="bm10-other">9. Yêu cầu khác</Label>
              <Textarea
                id="bm10-other"
                value={otherRequests}
                onChange={(e) => setOtherRequests(e.target.value)}
                rows={2}
                placeholder="Đề nghị lưu kho chờ hội đồng kiểm kê / thanh lý tài sản…"
                maxLength={1000}
              />
            </div>

            <div className="space-y-3 rounded-md border border-border bg-muted/25 p-3.5">
              <h3 className="text-xs font-semibold text-foreground">10. Ý kiến Lãnh đạo Bệnh viện</h3>
              <div className="space-y-1.5">
                <Label htmlFor="bm10-decision" className="text-xs">
                  Trạng thái phê duyệt
                </Label>
                <Select
                  id="bm10-decision"
                  value={directorDecision}
                  onChange={(e) => setDirectorDecision(e.target.value as DirectorDecision)}
                >
                  <option value="PENDING">Chờ giải quyết</option>
                  <option value="APPROVED_TRANSFER">Đồng ý chuyển đến bộ phận xử lý</option>
                </Select>
              </div>

              {directorDecision === "APPROVED_TRANSFER" && (
                <div className="space-y-1.5">
                  <span className="text-xs font-medium text-foreground">Chuyển đến:</span>
                  <div className="flex flex-wrap gap-3">
                    {(
                      Object.keys(DIRECTOR_TRANSFER_TARGET_LABELS) as DirectorTransferTarget[]
                    ).map((t) => (
                      <label key={t} className="inline-flex cursor-pointer items-center gap-1.5 text-xs">
                        <input
                          type="checkbox"
                          checked={transferTargets.includes(t)}
                          onChange={() => toggleTarget(t)}
                          className="size-3.5 accent-primary"
                        />
                        <span>{DIRECTOR_TRANSFER_TARGET_LABELS[t]}</span>
                      </label>
                    ))}
                  </div>
                </div>
              )}

              <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                <Input
                  value={directorNote1}
                  onChange={(e) => setDirectorNote1(e.target.value)}
                  placeholder="Ý kiến bổ sung dòng 1 (○ …)"
                  className="h-8 text-xs"
                  maxLength={200}
                />
                <Input
                  value={directorNote2}
                  onChange={(e) => setDirectorNote2(e.target.value)}
                  placeholder="Ý kiến bổ sung dòng 2 (○ …)"
                  className="h-8 text-xs"
                  maxLength={200}
                />
              </div>
            </div>

            <label className="inline-flex cursor-pointer items-center gap-2 text-xs text-foreground">
              <input
                type="checkbox"
                checked={markRetired}
                onChange={(e) => setMarkRetired(e.target.checked)}
                className="size-4 accent-primary"
              />
              <span>Đồng bộ trạng thái thiết bị sang &ldquo;Ngừng sử dụng&rdquo; (RETIRED)</span>
            </label>
          </form>
        </RightDrawer>
      )}
    </div>
  );
}
