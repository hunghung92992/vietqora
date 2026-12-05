import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  ArrowRight,
  CheckCircle2,
  Download,
  FileText,
  Loader2,
  Lock,
  Plus,
  RotateCcw,
  Save,
  ShieldAlert,
  Trash2,
  Upload,
} from "lucide-react";

import {
  exportCapaBm01Docx,
  loadCapaDocxConfig,
} from "@/components/mod011/capaDocxExport";
import {
  CAPA_ACTION_TYPE_META,
  CAPA_EFFECTIVENESS_META,
  CAPA_EVIDENCE_SLOTS,
  CAPA_RISK_META,
  CAPA_SOURCE_LABELS,
  CAPA_STATUS_META,
  CAPA_STATUS_ORDER,
  CAPA_SUB_SOURCE_LABELS,
  formatDateTimeVn,
  formatDateVn,
  getCapaSlotLabel,
} from "@/components/mod011/constants";
import { LAB_DEPARTMENTS, formatFileSize, isSafeHttpUrl } from "@/components/mod014/constants";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import { uploadEvidenceFileTwoStep, validateEvidenceFile } from "@/lib/file-upload";
import type {
  CapaActionType,
  CapaRiskLevel,
  CapaStatus,
  UpdateCapaIncidentRequest,
} from "@/lib/types";
import { cn } from "@/lib/utils";

interface CapaDetailDrawerProps {
  ticketId: string | null;
  onClose: () => void;
  isViewer: boolean;
  canApprove: boolean;
  canReopen: boolean;
  currentUserId: string;
}

function errMsg(err: unknown, fallback: string): string {
  if (err instanceof ApiError) return err.detail;
  if (err instanceof Error && err.message) return err.message;
  return fallback;
}

export function CapaDetailDrawer({
  ticketId,
  onClose,
  isViewer,
  canApprove,
  canReopen,
  currentUserId,
}: CapaDetailDrawerProps) {
  const queryClient = useQueryClient();
  const { me } = useAuth();
  const open = Boolean(ticketId);

  const detailQuery = useQuery({
    queryKey: ["mod011", "detail", ticketId],
    queryFn: () => apiClient.getCapaIncident(ticketId!),
    enabled: open,
  });

  const assigneesQuery = useQuery({
    queryKey: ["mod011", "assignees"],
    queryFn: () => apiClient.listCapaAssignees(),
    enabled: open && canApprove,
  });

  const detail = detailQuery.data;
  const assignees = assigneesQuery.data ?? [];
  const isClosed = Boolean(detail?.closed_at || detail?.status === "CLOSED");
  const canEditTicket = !isViewer && !isClosed && canApprove;

  // Controlled form state for Classification + RCA (5-Why / 5M)
  const [riskLevel, setRiskLevel] = React.useState<CapaRiskLevel>("MEDIUM");
  const [assigneeId, setAssigneeId] = React.useState("");
  const [dueDate, setDueDate] = React.useState("");
  const [fiveWhy, setFiveWhy] = React.useState<string[]>(["", "", "", "", ""]);
  const [fishMan, setFishMan] = React.useState("");
  const [fishMachine, setFishMachine] = React.useState("");
  const [fishMaterial, setFishMaterial] = React.useState("");
  const [fishMethod, setFishMethod] = React.useState("");
  const [fishEnv, setFishEnv] = React.useState("");
  const [rootCauseSummary, setRootCauseSummary] = React.useState("");

  // Add Action form
  const [newActType, setNewActType] = React.useState<CapaActionType>("CORRECTIVE");
  const [newActDesc, setNewActDesc] = React.useState("");
  const [newActAssignee, setNewActAssignee] = React.useState("");
  const [newActDue, setNewActDue] = React.useState("");

  // Upload Evidence 2-step SHA-256
  const [uploadSlot, setUploadSlot] = React.useState("PART_A_INCIDENT");
  const [uploadingFile, setUploadingFile] = React.useState(false);
  const [exportingBm01, setExportingBm01] = React.useState(false);
  const exportingBm01Ref = React.useRef(false);
  const activeTicketIdRef = React.useRef<string | null>(ticketId);
  const activeTenantIdRef = React.useRef<string | undefined>(me?.tenant.id);
  const mountedRef = React.useRef(true);
  activeTicketIdRef.current = ticketId;
  activeTenantIdRef.current = me?.tenant.id;

  React.useEffect(() => {
    mountedRef.current = true;
    return () => {
      mountedRef.current = false;
    };
  }, []);

  // Close / Effectiveness form
  const [effStatus, setEffStatus] = React.useState<"EFFECTIVE" | "INEFFECTIVE">("EFFECTIVE");
  const [effNote, setEffNote] = React.useState("");
  const [recurrenceCheck, setRecurrenceCheck] = React.useState("");

  // Reopen form
  const [showReopenBox, setShowReopenBox] = React.useState(false);
  const [reopenReason, setReopenReason] = React.useState("");
  const [confirmDeleteAction, setConfirmDeleteAction] = React.useState<{
    id: string;
    description: string;
  } | null>(null);

  const [feedbackError, setFeedbackError] = React.useState<string | null>(null);
  const [feedbackSuccess, setFeedbackSuccess] = React.useState<string | null>(null);

  const syncedKeyRef = React.useRef<string | null>(null);
  React.useEffect(() => {
    if (!detail) return;
    const key = `${detail.id}:${detail.updated_at}`;
    if (syncedKeyRef.current === key) return;
    syncedKeyRef.current = key;

    setRiskLevel(detail.risk_level);
    setAssigneeId(detail.assignee_id ?? "");
    setDueDate(detail.due_date ?? "");

    const pb = detail.part_b_root_cause_json ?? {};
    const whys = Array.isArray(pb.five_why) ? pb.five_why : [];
    setFiveWhy([
      whys[0] ?? "",
      whys[1] ?? "",
      whys[2] ?? "",
      whys[3] ?? "",
      whys[4] ?? "",
    ]);
    setFishMan(pb.fishbone_5m?.man ?? "");
    setFishMachine(pb.fishbone_5m?.machine ?? "");
    setFishMaterial(pb.fishbone_5m?.material ?? "");
    setFishMethod(pb.fishbone_5m?.method ?? "");
    setFishEnv(pb.fishbone_5m?.environment ?? "");
    setRootCauseSummary(pb.root_cause_summary ?? "");
    setEffNote(pb.effectiveness_note ?? "");
    setRecurrenceCheck(pb.recurrence_check ?? "");
    if (detail.effectiveness_status === "INEFFECTIVE") {
      setEffStatus("INEFFECTIVE");
    } else {
      setEffStatus("EFFECTIVE");
    }
    setShowReopenBox(false);
    setReopenReason("");
  }, [detail]);

  React.useEffect(() => {
    syncedKeyRef.current = null;
    setFeedbackError(null);
    setFeedbackSuccess(null);
    setNewActType("CORRECTIVE");
    setNewActDesc("");
    setNewActAssignee("");
    setNewActDue("");
    setUploadSlot("PART_A_INCIDENT");
    setShowReopenBox(false);
    setReopenReason("");
    setConfirmDeleteAction(null);
  }, [open, ticketId]);

  const invalidateAll = () => {
    void queryClient.invalidateQueries({ queryKey: ["mod011"] });
    void queryClient.invalidateQueries({ queryKey: ["dashboard"] });
  };

  const buildRcaUpdatePayload = React.useCallback((): UpdateCapaIncidentRequest => {
    const cleanedWhys = fiveWhy.map((w) => w.trim()).filter(Boolean);
    return {
      risk_level: riskLevel,
      assignee_id: assigneeId || null,
      due_date: dueDate.trim() || null,
      part_b_root_cause_json: {
        five_why: cleanedWhys,
        fishbone_5m: {
          man: fishMan.trim() || undefined,
          machine: fishMachine.trim() || undefined,
          material: fishMaterial.trim() || undefined,
          method: fishMethod.trim() || undefined,
          environment: fishEnv.trim() || undefined,
        },
        root_cause_summary: rootCauseSummary.trim() || undefined,
        effectiveness_note: effNote.trim() || undefined,
        recurrence_check: recurrenceCheck.trim() || undefined,
      },
    };
  }, [
    assigneeId,
    dueDate,
    effNote,
    fishEnv,
    fishMachine,
    fishMan,
    fishMaterial,
    fishMethod,
    fiveWhy,
    recurrenceCheck,
    riskLevel,
    rootCauseSummary,
  ]);

  const isRcaDirty = React.useMemo(() => {
    if (!detail || !canEditTicket) return false;
    const pb = detail.part_b_root_cause_json ?? {};
    const origWhys = Array.isArray(pb.five_why) ? pb.five_why : [];
    const curWhys = fiveWhy.map((w) => w.trim()).filter(Boolean);
    const origWhysClean = origWhys.map((w) => w.trim()).filter(Boolean);
    if (curWhys.length !== origWhysClean.length) return true;
    for (let i = 0; i < curWhys.length; i += 1) {
      if (curWhys[i] !== origWhysClean[i]) return true;
    }
    return (
      riskLevel !== detail.risk_level ||
      assigneeId !== (detail.assignee_id ?? "") ||
      dueDate !== (detail.due_date ?? "") ||
      fishMan.trim() !== (pb.fishbone_5m?.man ?? "").trim() ||
      fishMachine.trim() !== (pb.fishbone_5m?.machine ?? "").trim() ||
      fishMaterial.trim() !== (pb.fishbone_5m?.material ?? "").trim() ||
      fishMethod.trim() !== (pb.fishbone_5m?.method ?? "").trim() ||
      fishEnv.trim() !== (pb.fishbone_5m?.environment ?? "").trim() ||
      rootCauseSummary.trim() !== (pb.root_cause_summary ?? "").trim()
    );
  }, [
    assigneeId,
    canEditTicket,
    detail,
    dueDate,
    fishEnv,
    fishMachine,
    fishMan,
    fishMaterial,
    fishMethod,
    fiveWhy,
    riskLevel,
    rootCauseSummary,
  ]);

  const saveRcaMutation = useMutation({
    mutationFn: async () => {
      if (!detail) throw new Error("Chưa tải được phiếu.");
      return apiClient.updateCapaIncident(detail.id, buildRcaUpdatePayload());
    },
    onSuccess: () => {
      setFeedbackError(null);
      setFeedbackSuccess("Đã lưu thông tin phân công & phân tích nguyên nhân gốc (RCA).");
      invalidateAll();
    },
    onError: (err) => {
      setFeedbackSuccess(null);
      setFeedbackError(errMsg(err, "Không thể lưu phân tích RCA."));
    },
  });

  const transitionMutation = useMutation({
    mutationFn: async (params: {
      target_status: CapaStatus;
      effectiveness_status?: "EFFECTIVE" | "INEFFECTIVE";
      effectiveness_note?: string;
      recurrence_check?: string;
      reopen_reason?: string;
      autoSaveRca?: boolean;
    }) => {
      if (!detail) throw new Error("Chưa tải được phiếu.");
      const { autoSaveRca, ...body } = params;
      if (autoSaveRca && canEditTicket && isRcaDirty) {
        await apiClient.updateCapaIncident(detail.id, buildRcaUpdatePayload());
      }
      return apiClient.transitionCapaIncident(detail.id, body);
    },
    onSuccess: (updated) => {
      setFeedbackError(null);
      setFeedbackSuccess(
        `Đã chuyển phiếu ${updated.ticket_code} sang trạng thái "${CAPA_STATUS_META[updated.status].shortLabel}".`,
      );
      setShowReopenBox(false);
      setReopenReason("");
      invalidateAll();
    },
    onError: (err) => {
      setFeedbackSuccess(null);
      setFeedbackError(errMsg(err, "Không thể chuyển trạng thái phiếu CAPA."));
    },
  });

  const addActionMutation = useMutation({
    mutationFn: async () => {
      if (!detail) throw new Error("Chưa tải được phiếu.");
      const desc = newActDesc.trim();
      if (!desc) throw new Error("Vui lòng nhập nội dung hành động.");
      return apiClient.createCapaAction(detail.id, {
        action_type: newActType,
        description: desc,
        assignee_id: newActAssignee || null,
        due_date: newActDue.trim() || null,
      });
    },
    onSuccess: () => {
      setNewActDesc("");
      setNewActDue("");
      setFeedbackError(null);
      setFeedbackSuccess("Đã thêm hành động khắc phục / phòng ngừa.");
      invalidateAll();
    },
    onError: (err) => {
      setFeedbackSuccess(null);
      setFeedbackError(errMsg(err, "Không thể thêm hành động."));
    },
  });

  const toggleActionMutation = useMutation({
    mutationFn: async ({
      actionId,
      completed,
    }: {
      actionId: string;
      completed: boolean;
    }) => {
      if (!detail) throw new Error("Chưa tải được phiếu.");
      return apiClient.updateCapaAction(detail.id, actionId, { completed });
    },
    onSuccess: () => {
      setFeedbackError(null);
      invalidateAll();
    },
    onError: (err) => {
      setFeedbackError(errMsg(err, "Không thể cập nhật tiến độ hành động."));
    },
  });

  const deleteActionMutation = useMutation({
    mutationFn: async (actionId: string) => {
      if (!detail) throw new Error("Chưa tải được phiếu.");
      return apiClient.deleteCapaAction(detail.id, actionId);
    },
    onSuccess: () => {
      setFeedbackError(null);
      invalidateAll();
    },
    onError: (err) => {
      setFeedbackError(errMsg(err, "Không thể xóa hành động."));
    },
  });

  const handleUploadEvidence = async (file: File) => {
    if (!detail || isViewer || isClosed) return;
    setFeedbackError(null);
    setFeedbackSuccess(null);
    const checkErr = validateEvidenceFile(file);
    if (checkErr) {
      setFeedbackError(checkErr);
      return;
    }
    setUploadingFile(true);
    try {
      await uploadEvidenceFileTwoStep({
        ownerModule: "MOD-011",
        ownerId: detail.id,
        slotCode: uploadSlot,
        file,
      });
      setFeedbackSuccess(`Đã tải lên và xác thực SHA-256 cho tệp "${file.name}".`);
      invalidateAll();
    } catch (err) {
      setFeedbackError(errMsg(err, "Tải lên tệp minh chứng thất bại."));
    } finally {
      setUploadingFile(false);
    }
  };

  const handleDownloadEvidence = async (fileId: string) => {
    try {
      const res = await apiClient.getFileDownloadUrl(fileId);
      if (!isSafeHttpUrl(res.download_url)) {
        setFeedbackError("Liên kết tải tệp không hợp lệ.");
        return;
      }
      window.open(res.download_url, "_blank", "noopener,noreferrer");
    } catch (err) {
      setFeedbackError(errMsg(err, "Không thể lấy liên kết tải tệp."));
    }
  };

  const handleExportBm01 = async () => {
    if (!detail || exportingBm01Ref.current) return;
    exportingBm01Ref.current = true;
    const snapTicketId = detail.id;
    const snapTenantId = me?.tenant.id;
    setFeedbackError(null);
    setFeedbackSuccess(null);
    setExportingBm01(true);
    try {
      const cfg = loadCapaDocxConfig(snapTenantId);
      const fileName = await exportCapaBm01Docx({
        detail,
        tenant: me?.tenant,
        config: cfg,
      });
      if (
        mountedRef.current &&
        activeTicketIdRef.current === snapTicketId &&
        activeTenantIdRef.current === snapTenantId
      ) {
        setFeedbackSuccess(`Đã xuất biểu mẫu Word "${fileName}".`);
      }
    } catch (err) {
      if (
        mountedRef.current &&
        activeTicketIdRef.current === snapTicketId &&
        activeTenantIdRef.current === snapTenantId
      ) {
        setFeedbackError(errMsg(err, "Không thể tạo tệp Word BM.01. Vui lòng thử lại."));
      }
    } finally {
      exportingBm01Ref.current = false;
      if (mountedRef.current) {
        setExportingBm01(false);
      }
    }
  };

  const canKtvSubmitVerify =
    !isViewer &&
    !canApprove &&
    detail?.status === "IN_PROGRESS" &&
    detail.assignee_id === currentUserId;

  const isSimplifiedRole = !canApprove;
  const canKtvUploadEvidence = React.useMemo(() => {
    if (!detail || isViewer || isClosed || canApprove) return false;
    if (detail.status === "VERIFYING") return false;
    const isCreatorOrAssignee =
      detail.created_by === currentUserId || detail.assignee_id === currentUserId;
    const isActionAssignee = detail.actions.some((a) => a.assignee_id === currentUserId);
    return isCreatorOrAssignee || isActionAssignee;
  }, [canApprove, currentUserId, detail, isClosed, isViewer]);

  const canUploadEvidence = !isViewer && !isClosed && (canApprove || canKtvUploadEvidence);
  const allowedEvidenceSlots = React.useMemo(
    () =>
      canApprove
        ? CAPA_EVIDENCE_SLOTS
        : CAPA_EVIDENCE_SLOTS.filter(
            (slot) => slot.code === "PART_A_INCIDENT" || slot.code === "ACTION_EVIDENCE",
          ),
    [canApprove],
  );

  const isBusy =
    saveRcaMutation.isPending ||
    transitionMutation.isPending ||
    addActionMutation.isPending ||
    toggleActionMutation.isPending ||
    deleteActionMutation.isPending ||
    uploadingFile ||
    exportingBm01;

  const departmentLabel = React.useMemo(() => {
    if (!detail?.department) return null;
    return LAB_DEPARTMENTS.find((d) => d.code === detail.department)?.label ?? detail.department;
  }, [detail?.department]);

  return (
    <>
    <RightDrawer
      open={open}
      preventClose={isBusy}
      onClose={() => {
        if (!isBusy) onClose();
      }}
      size="lg"
      title={
        detail
          ? `${detail.ticket_code} — ${detail.title}`
          : "Chi tiết Sự cố / SKPH & CAPA"
      }
      description={
        detail
          ? `${CAPA_SOURCE_LABELS[detail.source_type]}${detail.sub_source ? ` · ${CAPA_SUB_SOURCE_LABELS[detail.sub_source]}` : ""} · Tạo lúc ${formatDateTimeVn(detail.created_at)}`
          : undefined
      }
      footer={
        <div className="flex flex-wrap items-center justify-between gap-2">
          <div className="text-[11px] text-muted-foreground">
            {detail?.integrity_hash ? (
              <span className="inline-flex items-center gap-1 font-mono text-super">
                <Lock className="size-3" aria-hidden="true" />
                SHA-256: {detail.integrity_hash.slice(0, 16)}…
              </span>
            ) : detail ? (
              <span>Người báo: {detail.created_by_name ?? "—"}</span>
            ) : null}
          </div>
          <Button type="button" variant="outline" size="sm" onClick={onClose} disabled={isBusy}>
            Đóng
          </Button>
        </div>
      }
    >
      {detailQuery.isLoading ? (
        <div className="flex items-center justify-center gap-2 py-12 text-xs text-muted-foreground">
          <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
          <span>Đang tải hồ sơ CAPA…</span>
        </div>
      ) : detailQuery.isError || !detail ? (
        <Alert variant="destructive">
          <AlertCircle className="size-4" aria-hidden="true" />
          <AlertDescription>
            {errMsg(detailQuery.error, "Không thể tải chi tiết phiếu Sự cố / SKPH.")}
          </AlertDescription>
        </Alert>
      ) : (
        <div className="space-y-5">
          {feedbackError && (
            <Alert variant="destructive">
              <AlertCircle className="size-4" aria-hidden="true" />
              <AlertDescription>{feedbackError}</AlertDescription>
            </Alert>
          )}
          {feedbackSuccess && (
            <Alert variant="success">
              <CheckCircle2 className="size-4" aria-hidden="true" />
              <AlertDescription>{feedbackSuccess}</AlertDescription>
            </Alert>
          )}

          {/* Thanh tiến trình vòng đời 5 bước */}
          <div className="rounded-lg border border-border bg-muted/20 p-3">
            <div className="flex flex-wrap items-center justify-between gap-2 pb-2.5">
              <div className="flex flex-wrap items-center gap-1.5">
                <Badge variant={CAPA_STATUS_META[detail.status].variant}>
                  {CAPA_STATUS_META[detail.status].label}
                </Badge>
                <Badge variant={CAPA_RISK_META[detail.risk_level].variant}>
                  Mức độ: {CAPA_RISK_META[detail.risk_level].label}
                </Badge>
                {detail.is_overdue && <Badge variant="destructive">Quá hạn xử lý</Badge>}
                {detail.effectiveness_status && (
                  <Badge variant={CAPA_EFFECTIVENESS_META[detail.effectiveness_status].variant}>
                    {CAPA_EFFECTIVENESS_META[detail.effectiveness_status].label}
                  </Badge>
                )}
              </div>
              <div className="flex flex-wrap items-center gap-2">
                {detail.closed_at && (
                  <span className="inline-flex items-center gap-1 text-[11px] font-medium text-super tabular-nums">
                    <Lock className="size-3" aria-hidden="true" />
                    Đã khóa {formatDateTimeVn(detail.closed_at)}
                  </span>
                )}
                <Button
                  type="button"
                  variant="outline"
                  size="sm"
                  className="h-7 gap-1.5 px-2.5 text-xs"
                  disabled={exportingBm01}
                  onClick={() => void handleExportBm01()}
                  data-testid="capa-export-bm01-btn"
                >
                  {exportingBm01 ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <FileText className="size-3.5 text-primary" aria-hidden="true" />
                  )}
                  <span>{exportingBm01 ? "Đang tạo file…" : "Tải Phiếu BM.01"}</span>
                </Button>
              </div>
            </div>

            <ol
              className="grid grid-cols-2 gap-1.5 sm:grid-cols-5"
              aria-label="Tiến trình xử lý phiếu CAPA"
            >
              {CAPA_STATUS_ORDER.map((st) => {
                const stMeta = CAPA_STATUS_META[st];
                const curStep = CAPA_STATUS_META[detail.status].step;
                const active = stMeta.step === curStep;
                const done = stMeta.step < curStep || (detail.status === "CLOSED" && st === "CLOSED");
                return (
                  <li
                    key={st}
                    aria-current={active ? "step" : undefined}
                    className={cn(
                      "rounded border px-2 py-1.5 text-center text-[11px] font-medium",
                      active
                        ? "border-primary bg-primary text-primary-foreground"
                        : done
                          ? "border-success/40 bg-success/10 text-success"
                          : "border-border bg-card text-muted-foreground",
                    )}
                  >
                    <span className="block truncate">{stMeta.shortLabel}</span>
                  </li>
                );
              })}
            </ol>

            {/* Nút chuyển trạng thái nhanh theo vòng đời */}
            {!isViewer && !isClosed && (
              <div className="mt-3 flex flex-wrap items-center gap-2 border-t border-border/70 pt-2.5">
                {canApprove && detail.status === "NEW" && (
                  <Button
                    type="button"
                    size="sm"
                    disabled={transitionMutation.isPending}
                    onClick={() =>
                      transitionMutation.mutate({ target_status: "ANALYZING" })
                    }
                  >
                    Tiếp nhận & Bắt đầu Phân tích RCA
                    <ArrowRight className="size-3.5" aria-hidden="true" />
                  </Button>
                )}
                {canApprove && detail.status === "ANALYZING" && (
                  <Button
                    type="button"
                    size="sm"
                    disabled={transitionMutation.isPending || saveRcaMutation.isPending}
                    onClick={() =>
                      transitionMutation.mutate({
                        target_status: "IN_PROGRESS",
                        autoSaveRca: true,
                      })
                    }
                  >
                    {isRcaDirty
                      ? "Lưu RCA & Chuyển Đang thực hiện"
                      : "Chuyển sang Đang thực hiện"}
                    <ArrowRight className="size-3.5" aria-hidden="true" />
                  </Button>
                )}
                {(canApprove || canKtvSubmitVerify) && detail.status === "IN_PROGRESS" && (
                  <Button
                    type="button"
                    size="sm"
                    disabled={transitionMutation.isPending}
                    onClick={() =>
                      transitionMutation.mutate({ target_status: "VERIFYING" })
                    }
                  >
                    Chuyển Chờ đánh giá hiệu quả
                    <ArrowRight className="size-3.5" aria-hidden="true" />
                  </Button>
                )}
                {canApprove && detail.status === "VERIFYING" && (
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    disabled={transitionMutation.isPending}
                    onClick={() =>
                      transitionMutation.mutate({ target_status: "IN_PROGRESS" })
                    }
                  >
                    Trả về bước Thực hiện
                  </Button>
                )}
              </div>
            )}
          </div>

          {/* Phần A — Thông tin Sự cố & Xử lý tức thời */}
          <section className="space-y-2 rounded-lg border border-border bg-card p-3.5">
            <h3 className="text-xs font-bold tracking-wide text-foreground uppercase">
              Phần A · Mô tả sự cố & Xử lý tức thời
            </h3>
            <div className="grid grid-cols-1 gap-2 text-xs sm:grid-cols-2">
              <div>
                <span className="text-muted-foreground">Phụ trách xử lý:</span>{" "}
                <span className="font-medium text-foreground">
                  {detail.assignee_name ?? "Chưa phân công"}
                </span>
              </div>
              <div className="tabular-nums">
                <span className="text-muted-foreground">Hạn hoàn thành:</span>{" "}
                <span
                  className={cn(
                    "font-medium",
                    detail.is_overdue ? "text-destructive" : "text-foreground",
                  )}
                >
                  {formatDateVn(detail.due_date)}
                </span>
              </div>
              {departmentLabel && (
                <div>
                  <span className="text-muted-foreground">Bộ phận:</span>{" "}
                  <span className="font-medium text-foreground">{departmentLabel}</span>
                </div>
              )}
              <div>
                <span className="text-muted-foreground">Liên kết:</span>{" "}
                <span className="font-medium text-foreground">
                  {detail.equipment_code
                    ? detail.equipment_name
                      ? `${detail.equipment_code} (${detail.equipment_name})`
                      : detail.equipment_code
                    : detail.inventory_lot_number
                      ? `Lô kho ${detail.inventory_lot_number}`
                      : "Không gắn"}
                </span>
              </div>
            </div>
            <div className="rounded-md bg-muted/30 p-2.5 text-xs leading-relaxed text-foreground">
              <div className="font-semibold text-muted-foreground">Diễn biến sự cố</div>
              <p className="mt-1 whitespace-pre-wrap">{detail.description}</p>
            </div>
            {detail.immediate_action && (
              <div className="rounded-md bg-muted/30 p-2.5 text-xs leading-relaxed text-foreground">
                <div className="font-semibold text-muted-foreground">
                  Hành động xử lý tức thời
                </div>
                <p className="mt-1 whitespace-pre-wrap">{detail.immediate_action}</p>
              </div>
            )}
          </section>

          {/* Phần B.1 — Phân công & Phân tích Nguyên nhân gốc (5-Why / 5M) */}
          <section className="space-y-3 rounded-lg border border-border bg-card p-3.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold tracking-wide text-foreground uppercase">
                Phần B.1 · Phân công & Phân tích nguyên nhân gốc (5-Why / 5M)
              </h3>
              {canEditTicket && (
                <Button
                  type="button"
                  size="sm"
                  className="h-7 gap-1 px-2.5 text-xs"
                  disabled={saveRcaMutation.isPending}
                  onClick={() => saveRcaMutation.mutate()}
                >
                  <Save className="size-3.5" aria-hidden="true" />
                  {saveRcaMutation.isPending ? "Đang lưu…" : "Lưu phân tích RCA"}
                </Button>
              )}
            </div>

            {canEditTicket ? (
              <div className="space-y-3">
                <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
                  <div className="space-y-1">
                    <Label htmlFor="capa-d-risk" className="text-xs">
                      Mức độ rủi ro
                    </Label>
                    <Select
                      id="capa-d-risk"
                      value={riskLevel}
                      onChange={(e) => setRiskLevel(e.target.value as CapaRiskLevel)}
                      className="h-8 text-xs"
                    >
                      {(Object.keys(CAPA_RISK_META) as CapaRiskLevel[]).map((rk) => (
                        <option key={rk} value={rk}>
                          {CAPA_RISK_META[rk].label}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor="capa-d-assignee" className="text-xs">
                      Người phụ trách
                    </Label>
                    <Select
                      id="capa-d-assignee"
                      value={assigneeId}
                      onChange={(e) => setAssigneeId(e.target.value)}
                      className="h-8 text-xs"
                    >
                      <option value="">— Chưa phân công —</option>
                      {assignees.map((u) => (
                        <option key={u.id} value={u.id}>
                          {u.full_name}
                          {u.employee_code ? ` (${u.employee_code})` : ""}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor="capa-d-due" className="text-xs">
                      Hạn xử lý
                    </Label>
                    <Input
                      id="capa-d-due"
                      type="date"
                      value={dueDate}
                      onChange={(e) => setDueDate(e.target.value)}
                      className="h-8 text-xs tabular-nums"
                    />
                  </div>
                </div>

                <fieldset className="space-y-1.5">
                  <legend className="text-xs font-medium text-foreground">
                    Phân tích 5-Why
                  </legend>
                  <div className="space-y-1.5">
                    {fiveWhy.map((val, idx) => (
                      <div key={idx} className="flex items-center gap-2">
                        <span className="w-12 shrink-0 text-[11px] font-semibold text-muted-foreground tabular-nums">
                          Why {idx + 1}
                        </span>
                        <Input
                          aria-label={`Tại sao bước ${idx + 1}`}
                          value={val}
                          onChange={(e) =>
                            setFiveWhy((prev) =>
                              prev.map((item, i) => (i === idx ? e.target.value : item)),
                            )
                          }
                          placeholder={
                            idx === 0
                              ? "Vì sao sự cố xảy ra?"
                              : "Nguyên nhân sâu hơn tiếp theo…"
                          }
                          className="h-8 text-xs"
                        />
                      </div>
                    ))}
                  </div>
                </fieldset>

                <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
                  <div className="space-y-1">
                    <Label htmlFor="capa-5m-man" className="text-xs">
                      5M · Con người (Man)
                    </Label>
                    <Input
                      id="capa-5m-man"
                      value={fishMan}
                      onChange={(e) => setFishMan(e.target.value)}
                      className="h-8 text-xs"
                      placeholder="Đào tạo, thao tác, bàn giao ca…"
                    />
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor="capa-5m-machine" className="text-xs">
                      5M · Thiết bị (Machine)
                    </Label>
                    <Input
                      id="capa-5m-machine"
                      value={fishMachine}
                      onChange={(e) => setFishMachine(e.target.value)}
                      className="h-8 text-xs"
                      placeholder="Bảo trì, hiệu chuẩn, phần mềm…"
                    />
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor="capa-5m-mat" className="text-xs">
                      5M · Hóa chất / Mẫu (Material)
                    </Label>
                    <Input
                      id="capa-5m-mat"
                      value={fishMaterial}
                      onChange={(e) => setFishMaterial(e.target.value)}
                      className="h-8 text-xs"
                      placeholder="Lô hóa chất, bảo quản, ống mẫu…"
                    />
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor="capa-5m-method" className="text-xs">
                      5M · Quy trình / SOP (Method)
                    </Label>
                    <Input
                      id="capa-5m-method"
                      value={fishMethod}
                      onChange={(e) => setFishMethod(e.target.value)}
                      className="h-8 text-xs"
                      placeholder="SOP, checklist, hướng dẫn vận hành…"
                    />
                  </div>
                  <div className="space-y-1 sm:col-span-2">
                    <Label htmlFor="capa-5m-env" className="text-xs">
                      5M · Môi trường (Environment)
                    </Label>
                    <Input
                      id="capa-5m-env"
                      value={fishEnv}
                      onChange={(e) => setFishEnv(e.target.value)}
                      className="h-8 text-xs"
                      placeholder="Nhiệt độ, độ ẩm, nguồn điện, nước RO…"
                    />
                  </div>
                </div>

                <div className="space-y-1">
                  <Label htmlFor="capa-rca-summary" className="text-xs">
                    Kết luận nguyên nhân gốc rễ *
                  </Label>
                  <textarea
                    id="capa-rca-summary"
                    rows={3}
                    value={rootCauseSummary}
                    onChange={(e) => setRootCauseSummary(e.target.value)}
                    placeholder="Tóm tắt nguyên nhân gốc rễ đã xác định (không nhập thông tin cá nhân bệnh nhân)…"
                    className="w-full rounded-md border border-input bg-card px-2.5 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  />
                </div>
              </div>
            ) : (
              <div className="space-y-2.5 text-xs">
                {detail.part_b_root_cause_json?.five_why?.length ? (
                  <div className="space-y-1">
                    <div className="text-[11px] font-semibold text-muted-foreground">
                      Phân tích 5-Why
                    </div>
                    <ol className="list-decimal space-y-1 pl-4 text-foreground">
                      {detail.part_b_root_cause_json.five_why.map((w, idx) => (
                        <li key={idx}>{w}</li>
                      ))}
                    </ol>
                  </div>
                ) : null}

                {(() => {
                  const fb = detail.part_b_root_cause_json?.fishbone_5m;
                  const entries = [
                    { label: "Con người (Man)", value: fb?.man },
                    { label: "Thiết bị (Machine)", value: fb?.machine },
                    { label: "Hóa chất / Mẫu (Material)", value: fb?.material },
                    { label: "Quy trình / SOP (Method)", value: fb?.method },
                    { label: "Môi trường (Environment)", value: fb?.environment },
                  ].filter((e) => Boolean(e.value?.trim()));
                  if (entries.length === 0) return null;
                  return (
                    <div className="space-y-1.5">
                      <div className="text-[11px] font-semibold text-muted-foreground">
                        Biểu đồ xương cá 5M
                      </div>
                      <dl className="grid grid-cols-1 gap-1.5 sm:grid-cols-2">
                        {entries.map((item) => (
                          <div
                            key={item.label}
                            className="rounded-md border border-border/70 bg-muted/20 px-2.5 py-1.5"
                          >
                            <dt className="text-[11px] font-medium text-muted-foreground">
                              {item.label}
                            </dt>
                            <dd className="mt-0.5 text-foreground">{item.value}</dd>
                          </div>
                        ))}
                      </dl>
                    </div>
                  );
                })()}

                {detail.part_b_root_cause_json?.root_cause_summary ? (
                  <div className="rounded-md bg-muted/30 p-2.5 text-foreground">
                    <div className="text-[11px] font-semibold text-muted-foreground">
                      Kết luận nguyên nhân gốc rễ
                    </div>
                    <p className="mt-1 whitespace-pre-wrap">
                      {detail.part_b_root_cause_json.root_cause_summary}
                    </p>
                  </div>
                ) : !detail.part_b_root_cause_json?.five_why?.length ? (
                  <p className="text-muted-foreground">
                    Chưa có kết luận phân tích nguyên nhân gốc.
                  </p>
                ) : null}
              </div>
            )}
          </section>

          {/* Phần B.2 — Hành động Khắc phục & Phòng ngừa (capa_actions) */}
          <section className="space-y-3 rounded-lg border border-border bg-card p-3.5">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-xs font-bold tracking-wide text-foreground uppercase">
                Phần B.2 · Kế hoạch Hành động Khắc phục / Phòng ngừa ({detail.actions.length})
              </h3>
            </div>

            {detail.actions.length === 0 ? (
              <p className="py-2 text-xs text-muted-foreground">
                Chưa có hành động khắc phục / phòng ngừa nào.
              </p>
            ) : (
              <div className="divide-y divide-border rounded-md border border-border">
                {detail.actions.map((act) => {
                  const typeMeta = CAPA_ACTION_TYPE_META[act.action_type];
                  const canToggle =
                    !isViewer &&
                    !isClosed &&
                    (canApprove ||
                      (detail.status !== "VERIFYING" && act.assignee_id === currentUserId));
                  return (
                    <div
                      key={act.id}
                      className="flex items-start justify-between gap-2.5 p-2.5 text-xs"
                    >
                      <div className="flex min-w-0 items-start gap-2">
                        {canToggle ? (
                          <input
                            type="checkbox"
                            checked={Boolean(act.completed_at)}
                            disabled={toggleActionMutation.isPending}
                            onChange={(e) =>
                              toggleActionMutation.mutate({
                                actionId: act.id,
                                completed: e.target.checked,
                              })
                            }
                            aria-label={`Đánh dấu hoàn thành: ${act.description}`}
                            className="mt-0.5 size-4 shrink-0 accent-primary"
                          />
                        ) : (
                          <CheckCircle2
                            className={cn(
                              "mt-0.5 size-4 shrink-0",
                              act.completed_at ? "text-success" : "text-muted-foreground/40",
                            )}
                            aria-hidden="true"
                          />
                        )}
                        <div className="min-w-0 space-y-1">
                          <div className="flex flex-wrap items-center gap-1.5">
                            <Badge variant={typeMeta.variant} className="text-[10px]">
                              {typeMeta.shortLabel}
                            </Badge>
                            {act.completed_at ? (
                              <Badge variant="success" className="text-[10px] tabular-nums">
                                Xong {formatDateTimeVn(act.completed_at)}
                              </Badge>
                            ) : act.is_overdue ? (
                              <Badge variant="destructive" className="text-[10px]">
                                Quá hạn
                              </Badge>
                            ) : null}
                          </div>
                          <p
                            className={cn(
                              "text-foreground",
                              act.completed_at && "line-through text-muted-foreground",
                            )}
                          >
                            {act.description}
                          </p>
                          <div className="text-[11px] text-muted-foreground tabular-nums">
                            Thực hiện: {act.assignee_name ?? "Chưa giao"} · Hạn:{" "}
                            {formatDateVn(act.due_date)}
                          </div>
                        </div>
                      </div>

                      {canEditTicket && detail.status !== "VERIFYING" && (
                        <Button
                          type="button"
                          variant="ghost"
                          size="sm"
                          className="h-7 px-1.5 text-destructive hover:text-destructive"
                          disabled={deleteActionMutation.isPending}
                          onClick={() =>
                            setConfirmDeleteAction({
                              id: act.id,
                              description: act.description,
                            })
                          }
                          aria-label={`Xóa hành động ${act.description}`}
                        >
                          <Trash2 className="size-3.5" aria-hidden="true" />
                        </Button>
                      )}
                    </div>
                  );
                })}
              </div>
            )}

            {canEditTicket && (
              <div className="space-y-2 rounded-md border border-dashed border-border bg-muted/20 p-3">
                <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
                  <Select
                    aria-label="Loại hành động mới"
                    value={newActType}
                    onChange={(e) => setNewActType(e.target.value as CapaActionType)}
                    className="h-8 text-xs"
                  >
                    {(Object.keys(CAPA_ACTION_TYPE_META) as CapaActionType[]).map((t) => (
                      <option key={t} value={t}>
                        {CAPA_ACTION_TYPE_META[t].label}
                      </option>
                    ))}
                  </Select>
                  <Select
                    aria-label="Người thực hiện hành động mới"
                    value={newActAssignee}
                    onChange={(e) => setNewActAssignee(e.target.value)}
                    className="h-8 text-xs"
                  >
                    <option value="">— Chọn người thực hiện —</option>
                    {assignees.map((u) => (
                      <option key={u.id} value={u.id}>
                        {u.full_name}
                      </option>
                    ))}
                  </Select>
                  <Input
                    aria-label="Hạn hoàn thành hành động mới"
                    type="date"
                    value={newActDue}
                    onChange={(e) => setNewActDue(e.target.value)}
                    className="h-8 text-xs tabular-nums"
                  />
                </div>
                <div className="flex flex-col gap-2 sm:flex-row">
                  <Input
                    aria-label="Nội dung hành động khắc phục hoặc phòng ngừa"
                    value={newActDesc}
                    onChange={(e) => setNewActDesc(e.target.value)}
                    placeholder="Nhập nội dung hành động khắc phục / phòng ngừa…"
                    className="h-8 flex-1 text-xs"
                  />
                  <Button
                    type="button"
                    size="sm"
                    className="h-8 shrink-0 gap-1 text-xs"
                    disabled={addActionMutation.isPending || !newActDesc.trim()}
                    onClick={() => addActionMutation.mutate()}
                  >
                    <Plus className="size-3.5" aria-hidden="true" />
                    Thêm hành động
                  </Button>
                </div>
              </div>
            )}
          </section>

          {/* Phần Minh chứng đính kèm 2 bước SHA-256 (5 vị trí tùy chọn) */}
          <section className="space-y-3 rounded-lg border border-border bg-card p-3.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <h3 className="text-xs font-bold tracking-wide text-foreground uppercase">
                Minh chứng đính kèm ({detail.evidence_files.length})
              </h3>
              {canUploadEvidence && (
                <span className="text-[11px] text-muted-foreground">
                  {isSimplifiedRole
                    ? "Tệp đính kèm tùy chọn (PDF, ảnh, Word, Excel)"
                    : "Tùy chọn tệp (không chặn chuyển bước) · Xác thực SHA-256"}
                </span>
              )}
            </div>

            {canUploadEvidence && (
              <div className="flex flex-wrap items-center gap-2">
                <Select
                  aria-label="Chọn vị trí lưu minh chứng"
                  value={uploadSlot}
                  onChange={(e) => setUploadSlot(e.target.value)}
                  className="h-8 w-full text-xs sm:w-auto sm:min-w-[230px]"
                >
                  {allowedEvidenceSlots.map((slot) => (
                    <option key={slot.code} value={slot.code}>
                      {slot.label}
                    </option>
                  ))}
                </Select>
                <label className="inline-flex h-8 cursor-pointer items-center gap-1.5 rounded-md border border-input bg-card px-3 text-xs font-medium text-foreground transition-colors hover:bg-muted focus-within:ring-2 focus-within:ring-ring">
                  {uploadingFile ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Upload className="size-3.5 text-primary" aria-hidden="true" />
                  )}
                  <span>{uploadingFile ? "Đang tải lên…" : "Tải tệp minh chứng"}</span>
                  <input
                    type="file"
                    className="sr-only"
                    accept=".pdf,.png,.jpg,.jpeg,.webp,.docx,.xlsx"
                    disabled={uploadingFile}
                    onChange={(e) => {
                      const f = e.target.files?.[0];
                      if (f) void handleUploadEvidence(f);
                      e.target.value = "";
                    }}
                  />
                </label>
              </div>
            )}

            {detail.evidence_files.length === 0 ? (
              <p className="text-xs text-muted-foreground">
                Chưa có tệp minh chứng nào được đính kèm.
              </p>
            ) : (
              <div className="divide-y divide-border rounded-md border border-border">
                {detail.evidence_files.map((f) => (
                  <div
                    key={f.id}
                    className="flex items-center justify-between gap-2 px-3 py-2 text-xs"
                  >
                    <div className="min-w-0">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <span className="truncate font-medium text-foreground">
                          {f.file_name}
                        </span>
                        {f.is_locked && (
                          <Badge variant="super" className="text-[10px]">
                            <Lock className="size-2.5" aria-hidden="true" />
                            Đã khóa
                          </Badge>
                        )}
                      </div>
                      <div className="text-[11px] text-muted-foreground tabular-nums">
                        {getCapaSlotLabel(f.slot_code)} · {formatFileSize(f.file_size_bytes)} ·{" "}
                        {formatDateTimeVn(f.uploaded_at)}
                      </div>
                    </div>
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-7 shrink-0 gap-1 px-2 text-xs"
                      onClick={() => void handleDownloadEvidence(f.id)}
                    >
                      <Download className="size-3" aria-hidden="true" />
                      Tải xem
                    </Button>
                  </div>
                ))}
              </div>
            )}
          </section>

          {/* Phần B.4–B.5 — Đánh giá hiệu quả & Phê duyệt Đóng phiếu (Chỉ QA / TK / LAB_ADMIN) */}
          {canApprove && detail.status === "VERIFYING" && (
            <section className="space-y-3 rounded-lg border border-primary/35 bg-primary/5 p-3.5">
              <h3 className="text-xs font-bold tracking-wide text-primary uppercase">
                Phần B.4–B.5 · Đánh giá hiệu quả & Phê duyệt đóng phiếu
              </h3>
              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div className="space-y-1">
                  <Label htmlFor="capa-eff-status" className="text-xs">
                    Kết luận hiệu quả *
                  </Label>
                  <Select
                    id="capa-eff-status"
                    value={effStatus}
                    onChange={(e) =>
                      setEffStatus(e.target.value as "EFFECTIVE" | "INEFFECTIVE")
                    }
                    className="h-8 text-xs"
                  >
                    <option value="EFFECTIVE">Đạt hiệu quả — Không tái diễn</option>
                    <option value="INEFFECTIVE">Chưa đạt hiệu quả — Cần mở phiếu nối tiếp</option>
                  </Select>
                </div>
                <div className="space-y-1">
                  <Label htmlFor="capa-recurrence" className="text-xs">
                    Đánh giá không lặp lại
                  </Label>
                  <Input
                    id="capa-recurrence"
                    value={recurrenceCheck}
                    onChange={(e) => setRecurrenceCheck(e.target.value)}
                    placeholder="VD: Theo dõi 14 ngày không tái diễn"
                    className="h-8 text-xs"
                  />
                </div>
              </div>
              <div className="space-y-1">
                <Label htmlFor="capa-eff-note" className="text-xs">
                  Nhận xét đánh giá hiệu quả *
                </Label>
                <textarea
                  id="capa-eff-note"
                  rows={3}
                  value={effNote}
                  onChange={(e) => setEffNote(e.target.value)}
                  placeholder="Ghi rõ căn cứ xác nhận hiệu quả trước khi khóa bất biến phiếu SKPH…"
                  className="w-full rounded-md border border-input bg-card px-2.5 py-2 text-xs text-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                />
              </div>
              <div className="flex justify-end">
                <Button
                  type="button"
                  size="sm"
                  disabled={transitionMutation.isPending || !effNote.trim()}
                  onClick={() =>
                    transitionMutation.mutate({
                      target_status: "CLOSED",
                      effectiveness_status: effStatus,
                      effectiveness_note: effNote.trim(),
                      recurrence_check: recurrenceCheck.trim() || undefined,
                    })
                  }
                >
                  <Lock className="size-3.5" aria-hidden="true" />
                  {transitionMutation.isPending
                    ? "Đang chốt khóa…"
                    : "Phê duyệt & Đóng phiếu bất biến"}
                </Button>
              </div>
            </section>
          )}

          {/* Hiển thị kết luận đã chốt khi phiếu đã CLOSED */}
          {isClosed && (
            <section className="space-y-2.5 rounded-lg border border-super/30 bg-super/5 p-3.5 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="inline-flex items-center gap-1.5 font-bold text-super">
                  <Lock className="size-3.5" aria-hidden="true" />
                  Hồ sơ đã phê duyệt và Khóa
                </span>
                {canReopen && !showReopenBox && (
                  <Button
                    type="button"
                    variant="outline"
                    size="sm"
                    className="h-7 gap-1 text-xs"
                    onClick={() => setShowReopenBox(true)}
                  >
                    <RotateCcw className="size-3" aria-hidden="true" />
                    Mở lại phiếu
                  </Button>
                )}
              </div>
              {detail.part_b_root_cause_json?.effectiveness_note && (
                <p className="text-foreground">
                  <strong>Đánh giá hiệu quả:</strong>{" "}
                  {detail.part_b_root_cause_json.effectiveness_note}
                </p>
              )}
              {detail.part_b_root_cause_json?.recurrence_check && (
                <p className="text-muted-foreground">
                  <strong>Kiểm tra lặp lại:</strong>{" "}
                  {detail.part_b_root_cause_json.recurrence_check}
                </p>
              )}

              {canReopen && showReopenBox && (
                <div className="mt-2 space-y-2 rounded-md border border-amber-300 bg-card p-3">
                  <div className="flex items-center gap-1.5 font-semibold text-amber-800">
                    <ShieldAlert className="size-3.5" aria-hidden="true" />
                    <span>Mở lại phiếu đã khóa (Ghi nhật ký kiểm toán rủi ro cao)</span>
                  </div>
                  <Label htmlFor="capa-reopen-reason" className="sr-only">
                    Lý do mở lại phiếu đã khóa
                  </Label>
                  <textarea
                    id="capa-reopen-reason"
                    rows={2}
                    value={reopenReason}
                    onChange={(e) => setReopenReason(e.target.value)}
                    placeholder="Nhập lý do mở lại phiếu (tối thiểu 10 ký tự)…"
                    className="w-full rounded-md border border-input bg-card px-2.5 py-1.5 text-xs focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
                  />
                  <div className="flex justify-end gap-2">
                    <Button
                      type="button"
                      variant="outline"
                      size="sm"
                      className="h-7 text-xs"
                      onClick={() => {
                        setShowReopenBox(false);
                        setReopenReason("");
                      }}
                    >
                      Hủy
                    </Button>
                    <Button
                      type="button"
                      variant="destructive"
                      size="sm"
                      className="h-7 text-xs"
                      disabled={
                        transitionMutation.isPending ||
                        reopenReason.trim().length < 10
                      }
                      onClick={() =>
                        transitionMutation.mutate({
                          target_status: "ANALYZING",
                          reopen_reason: reopenReason.trim(),
                        })
                      }
                    >
                      Xác nhận mở lại phiếu
                    </Button>
                  </div>
                </div>
              )}
            </section>
          )}

          {/* Lịch sử mở lại phiếu (nếu phiếu từng được mở khóa ngược) */}
          {detail.part_b_root_cause_json?.reopen_history?.length ? (
            <section className="space-y-2 rounded-lg border border-amber-300/70 bg-amber-50/40 p-3.5 text-xs">
              <div className="flex items-center gap-1.5 font-semibold text-amber-900">
                <RotateCcw className="size-3.5" aria-hidden="true" />
                <span>
                  Lịch sử mở lại phiếu ({detail.part_b_root_cause_json.reopen_history.length})
                </span>
              </div>
              <div className="space-y-1.5">
                {detail.part_b_root_cause_json.reopen_history.map((item, idx) => (
                  <div
                    key={`${item.reopened_at}-${idx}`}
                    className="rounded border border-amber-200 bg-card px-2.5 py-1.5"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-1 text-[11px] text-muted-foreground tabular-nums">
                      <span>{formatDateTimeVn(item.reopened_at)}</span>
                      <span>
                        Chuyển về:{" "}
                        {CAPA_STATUS_META[item.target_status as CapaStatus]?.shortLabel ??
                          item.target_status}
                      </span>
                    </div>
                    <p className="mt-0.5 text-foreground">{item.reason}</p>
                  </div>
                ))}
              </div>
            </section>
          ) : null}
        </div>
      )}
    </RightDrawer>

    <ConfirmDialog
      open={Boolean(confirmDeleteAction)}
      onClose={() => {
        if (!deleteActionMutation.isPending) setConfirmDeleteAction(null);
      }}
      onConfirm={() => {
        if (!confirmDeleteAction) return;
        deleteActionMutation.mutate(confirmDeleteAction.id, {
          onSuccess: () => setConfirmDeleteAction(null),
        });
      }}
      title="Xóa hành động CAPA?"
      description={
        confirmDeleteAction
          ? `Hành động "${confirmDeleteAction.description}" sẽ bị xóa khỏi phiếu này và không thể hoàn tác.`
          : ""
      }
      confirmLabel="Xóa hành động"
      destructive
      busy={deleteActionMutation.isPending}
    />
    </>
  );
}
