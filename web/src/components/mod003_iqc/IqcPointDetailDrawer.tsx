import * as React from "react";
import { Link } from "react-router-dom";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import {
  AlertCircle,
  AlertTriangle,
  CheckCircle2,
  ExternalLink,
  Loader2,
  Lock,
  Save,
  ShieldAlert,
  Sparkles,
} from "lucide-react";

import {
  IQC_RULE_META,
  IQC_SCOPE_LABELS,
  IQC_SOURCE_LABELS,
  IQC_STATUS_META,
  QUICK_PICK_TROUBLESHOOTING,
  type LinkedCapaInfo,
  findLinkedCapa,
  formatDateTimeVn,
  formatDateVn,
  formatNumCompact,
  formatRuleBadgeLabel,
  formatTeaCompact,
  formatZScore,
  normalizeRunStatus,
} from "@/components/mod003_iqc/constants";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Textarea } from "@/components/ui/textarea";
import { ApiError, apiClient } from "@/lib/api";
import type {
  IqcCapaLinkDto,
  IqcChartPointDto,
  IqcTargetDto,
  TestDataType,
} from "@/lib/types";

export interface SelectedIqcPointContext {
  point: IqcChartPointDto;
  target: IqcTargetDto | null;
  equipmentName: string;
  testCode: string;
  testName: string;
  dataType: TestDataType;
  unit: string | null;
  lotNumber: string;
  batchCapa: LinkedCapaInfo | null;
}

interface IqcPointDetailDrawerProps {
  open: boolean;
  onClose: () => void;
  context: SelectedIqcPointContext | null;
  isViewer: boolean;
  canWrite: boolean;
  canManageIqc: boolean;
  hasCapaModule: boolean;
  onNoteUpdated?: (runId: string, correctiveNote: string) => void;
  onCapaCreated?: (link: IqcCapaLinkDto) => void;
}

export function IqcPointDetailDrawer({
  open,
  onClose,
  context,
  isViewer,
  canWrite,
  canManageIqc,
  hasCapaModule,
  onNoteUpdated,
  onCapaCreated,
}: IqcPointDetailDrawerProps) {
  const queryClient = useQueryClient();
  const point = context?.point ?? null;

  const [note, setNote] = React.useState("");
  const [noteError, setNoteError] = React.useState<string | null>(null);
  const [noteSuccess, setNoteSuccess] = React.useState<string | null>(null);
  const [capaError, setCapaError] = React.useState<string | null>(null);
  const [localCapa, setLocalCapa] = React.useState<LinkedCapaInfo | null>(null);
  const capaInFlightRef = React.useRef(false);
  const noteInFlightRef = React.useRef(false);
  const activePointIdRef = React.useRef<string | null>(point?.id ?? null);
  const activeBatchIdRef = React.useRef<string | null>(point?.batch_id ?? null);
  activePointIdRef.current = open && point ? point.id : null;
  activeBatchIdRef.current = open && point ? point.batch_id : null;

  React.useEffect(() => {
    if (!open || !point) return;
    setNote(point.corrective_note ?? "");
    setNoteError(null);
    setNoteSuccess(null);
    setCapaError(null);
    setLocalCapa(null);
    capaInFlightRef.current = false;
    noteInFlightRef.current = false;
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [open, point?.id]);

  const noteMutation = useMutation({
    mutationFn: (payload: { runId: string; text: string }) =>
      apiClient.updateIqcRunNote(payload.runId, { corrective_note: payload.text }),
    onSuccess: (res, vars) => {
      noteInFlightRef.current = false;
      onNoteUpdated?.(res.id, res.corrective_note);
      void queryClient.invalidateQueries({ queryKey: ["mod003-iqc", "chart"] });
      if (activePointIdRef.current === vars.runId) {
        setNote(res.corrective_note);
        setNoteError(null);
        setNoteSuccess("Đã lưu ghi chú khắc phục.");
      }
    },
    onError: (err, vars) => {
      noteInFlightRef.current = false;
      if (activePointIdRef.current !== vars.runId) return;
      setNoteSuccess(null);
      setNoteError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể lưu ghi chú khắc phục.",
      );
    },
  });

  const capaMutation = useMutation({
    mutationFn: (payload: { runId: string; batchId: string }) =>
      apiClient.createIqcCapaFromRun(payload.runId),
    onSuccess: (res, vars) => {
      capaInFlightRef.current = false;
      onCapaCreated?.(res);
      void queryClient.invalidateQueries({ queryKey: ["mod003-iqc", "chart"] });
      void queryClient.invalidateQueries({ queryKey: ["mod011"] });
      if (
        activePointIdRef.current === vars.runId ||
        activeBatchIdRef.current === vars.batchId ||
        activeBatchIdRef.current === res.iqc_batch_id
      ) {
        setCapaError(null);
        setLocalCapa({ id: res.id, ticket_code: res.ticket_code });
      }
    },
    onError: (err, vars) => {
      capaInFlightRef.current = false;
      if (activePointIdRef.current !== vars.runId) return;
      setCapaError(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể tạo nhanh phiếu SKPH (CAPA).",
      );
    },
  });

  if (!context || !point) {
    return (
      <RightDrawer open={open} onClose={onClose} size="sm" title="Chi tiết điểm IQC">
        <div className="text-xs text-muted-foreground">Không có dữ liệu điểm được chọn.</div>
      </RightDrawer>
    );
  }

  const statusKey = normalizeRunStatus(point.status);
  const statusMeta = IQC_STATUS_META[statusKey];
  const linkedCapa = localCapa ?? findLinkedCapa(point.violations) ?? context.batchCapa;
  const hasViolations = point.violations.length > 0;
  const canEditNote = canManageIqc && !isViewer && !point.is_locked;
  const canCreateCapa =
    hasViolations &&
    !linkedCapa &&
    canWrite &&
    !isViewer &&
    !point.is_locked &&
    hasCapaModule;

  const handleSaveNote = (e: React.FormEvent) => {
    e.preventDefault();
    if (noteInFlightRef.current || noteMutation.isPending) return;
    setNoteError(null);
    setNoteSuccess(null);
    const trimmed = note.trim();
    if (!trimmed) {
      setNoteError("Vui lòng nhập nội dung ghi chú xử lý trước khi lưu.");
      return;
    }
    if (trimmed.length > 1000) {
      setNoteError("Ghi chú xử lý tối đa 1.000 ký tự.");
      return;
    }
    noteInFlightRef.current = true;
    noteMutation.mutate({ runId: point.id, text: trimmed });
  };

  const handleCreateCapa = () => {
    if (capaInFlightRef.current || capaMutation.isPending || linkedCapa) return;
    capaInFlightRef.current = true;
    setCapaError(null);
    capaMutation.mutate({ runId: point.id, batchId: point.batch_id });
  };

  const isMutating = noteMutation.isPending || capaMutation.isPending;
  const handleSafeClose = () => {
    if (isMutating) return;
    onClose();
  };

  const handlePickPreset = (preset: string) => {
    setNoteError(null);
    setNoteSuccess(null);
    setNote((prev) => {
      const trimmed = prev.trim();
      if (!trimmed) return preset;
      if (trimmed.includes(preset)) return trimmed;
      return `${trimmed}\n${preset}`.slice(0, 1000);
    });
  };

  return (
    <RightDrawer
      open={open}
      onClose={handleSafeClose}
      size="sm"
      preventClose={isMutating}
      title={`${context.testCode} · Mức ${point.level_no}`}
      description={`${context.equipmentName} · Lô ${context.lotNumber}`}
      badge={
        <div className="flex flex-wrap items-center gap-1.5">
          <Badge variant={statusMeta.variant}>{statusMeta.label}</Badge>
          {point.is_excluded ? (
            <Badge variant="warning">Loại trừ (/!\)</Badge>
          ) : null}
          {point.is_locked ? (
            <Badge variant="super">
              <Lock className="size-3" aria-hidden="true" />
              Đã chốt sổ
            </Badge>
          ) : null}
        </div>
      }
      footer={
        <Button
          type="button"
          variant="outline"
          size="sm"
          disabled={isMutating}
          onClick={handleSafeClose}
        >
          Đóng
        </Button>
      }
    >
      <div className="space-y-4">
        {point.is_locked ? (
          <Alert variant="super">
            <Lock className="size-4" aria-hidden="true" />
            <AlertTitle>Kỳ nội kiểm đã chốt sổ</AlertTitle>
            <AlertDescription>
              Điểm đo này thuộc kỳ tháng đã khóa bất biến theo ISO 15189. Không thể
              chỉnh sửa ghi chú xử lý hoặc tạo mới phiếu SKPH.
            </AlertDescription>
          </Alert>
        ) : null}

        {point.is_excluded ? (
          <Alert variant="warning">
            <AlertTriangle className="size-4" aria-hidden="true" />
            <AlertTitle>Điểm đã loại trừ khỏi thống kê tháng</AlertTitle>
            <AlertDescription>
              {point.exclude_reason
                ? `Lý do: ${point.exclude_reason}`
                : "Điểm vẫn được giữ dạng tam giác rỗng (/!\\) trên biểu đồ để phục vụ kiểm toán."}
            </AlertDescription>
          </Alert>
        ) : null}

        {/* Thông số đo lường cốt lõi */}
        <section className="rounded-md border border-border bg-background p-3">
          <dl className="grid grid-cols-2 gap-x-4 gap-y-2.5 text-xs">
            <div className="min-w-0">
              <dt className="text-muted-foreground">Thời điểm chạy</dt>
              <dd className="mt-0.5 break-words font-semibold tabular-nums text-foreground">
                {formatDateTimeVn(point.measured_at)}
              </dd>
            </div>
            <div className="min-w-0">
              <dt className="text-muted-foreground">Người thực hiện</dt>
              <dd className="mt-0.5 break-words font-semibold text-foreground">
                {point.actor_name?.trim() || "—"}
              </dd>
            </div>
            <div className="min-w-0">
              <dt className="text-muted-foreground">Kết quả đo</dt>
              <dd className="mt-0.5 break-words font-semibold tabular-nums text-foreground">
                {context.dataType === "QUANT"
                  ? `${formatNumCompact(point.value, 2)}${context.unit ? ` ${context.unit}` : ""}`
                  : point.qual_value ?? "—"}
              </dd>
            </div>
            <div className="min-w-0">
              <dt className="text-muted-foreground">
                {context.dataType === "QUANT" ? "Z-score (SDI)" : "Chỉ số bậc"}
              </dt>
              <dd className="mt-0.5 break-words font-semibold tabular-nums text-foreground">
                {context.dataType === "QUANT"
                  ? formatZScore(point.z_score)
                  : point.value !== null
                    ? `Bậc ${point.value}`
                    : "—"}
              </dd>
            </div>
            <div className="min-w-0">
              <dt className="text-muted-foreground">Nguồn nhập</dt>
              <dd className="mt-0.5 break-words font-medium text-foreground">
                {IQC_SOURCE_LABELS[point.source] ?? point.source}
              </dd>
            </div>
            <div className="min-w-0">
              <dt className="text-muted-foreground">Lô QC</dt>
              <dd className="mt-0.5 break-all font-mono text-[11px] font-semibold text-foreground">
                {context.lotNumber}
              </dd>
            </div>
          </dl>

          {context.target ? (
            <div className="mt-3 border-t border-border pt-2.5 text-xs">
              <div className="flex items-center justify-between text-[11px] text-muted-foreground">
                <span>Mục tiêu hiệu lực áp dụng</span>
                <span className="tabular-nums">
                  Từ {formatDateVn(context.target.effective_from)}
                  {context.target.effective_to
                    ? ` – ${formatDateVn(context.target.effective_to)}`
                    : ""}
                </span>
              </div>
              {context.target.step_target ? (
                <div className="mt-1 flex flex-wrap items-center gap-2 font-medium text-foreground">
                  <span>
                    Đích: <strong>{context.target.step_target.expected}</strong>
                  </span>
                  <span className="text-muted-foreground">·</span>
                  <span>
                    Dung sai: ±{context.target.step_target.tolerance_steps} bậc
                  </span>
                </div>
              ) : (
                <div className="mt-1 flex flex-wrap items-center gap-3 tabular-nums text-foreground">
                  <span>
                    Mean: <strong>{formatNumCompact(context.target.target_mean, 2)}</strong>
                  </span>
                  <span>
                    SD: <strong>{formatNumCompact(context.target.target_sd, 3)}</strong>
                  </span>
                  <span>
                    TEa:{" "}
                    <strong>{formatTeaCompact(context.target.tea_percent)}</strong>
                  </span>
                </div>
              )}
            </div>
          ) : null}
        </section>

        {/* Luật vi phạm Westgard / Step Target */}
        <section className="space-y-2">
          <h3 className="text-xs font-semibold text-foreground">
            Đánh giá quy tắc kiểm soát ({point.violations.length})
          </h3>
          {point.violations.length === 0 ? (
            <div className="flex items-center gap-2 rounded-md border border-success/30 bg-success/5 px-3 py-2 text-xs text-emerald-950">
              <CheckCircle2 className="size-4 shrink-0 text-success" aria-hidden="true" />
              <span>Không ghi nhận vi phạm quy tắc Westgard hay sai lệch bậc.</span>
            </div>
          ) : (
            <ul className="space-y-1.5">
              {point.violations.map((v) => {
                const meta = IQC_RULE_META[v.rule_code];
                return (
                  <li
                    key={v.id}
                    className="rounded-md border border-border bg-card px-3 py-2 text-xs"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-1.5">
                      <div className="flex flex-wrap items-center gap-1.5">
                        <Badge
                          variant={v.severity === "REJECT" ? "destructive" : "warning"}
                        >
                          {formatRuleBadgeLabel(v.rule_code, v.scope)}
                        </Badge>
                        <Badge variant="outline">
                          {IQC_SCOPE_LABELS[v.scope] ?? v.scope}
                        </Badge>
                      </div>
                      <span className="text-[11px] font-semibold text-muted-foreground">
                        {v.severity === "REJECT" ? "Từ chối" : "Cảnh báo"}
                      </span>
                    </div>
                    {meta?.shortDesc ? (
                      <p className="mt-1 text-[11px] text-muted-foreground">
                        {meta.shortDesc}
                      </p>
                    ) : null}
                  </li>
                );
              })}
            </ul>
          )}
        </section>

        {/* Liên kết SKPH / CAPA */}
        {hasViolations || linkedCapa ? (
          <section className="space-y-2 rounded-md border border-border bg-card p-3">
            <div className="flex items-center justify-between gap-2">
              <h3 className="flex items-center gap-1.5 text-xs font-semibold text-foreground">
                <ShieldAlert className="size-3.5 text-destructive" aria-hidden="true" />
                Hồ sơ Sự không phù hợp (SKPH / CAPA)
              </h3>
              {linkedCapa ? (
                <Badge variant="super" className="font-mono">
                  {linkedCapa.ticket_code ?? "Đã liên kết"}
                </Badge>
              ) : null}
            </div>

            {capaError ? (
              <Alert variant="destructive">
                <AlertCircle className="size-4" aria-hidden="true" />
                <AlertDescription>{capaError}</AlertDescription>
              </Alert>
            ) : null}

            {linkedCapa ? (
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="text-xs text-muted-foreground">
                  Lượt chạy đã gắn phiếu{" "}
                  <strong className="font-mono text-foreground">
                    {linkedCapa.ticket_code ?? linkedCapa.id.slice(0, 8)}
                  </strong>
                  .
                </span>
                <div className="flex items-center gap-2">
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled
                    className="h-8 text-xs"
                  >
                    Đã có SKPH
                  </Button>
                  {hasCapaModule ? (
                    <Button asChild size="sm" variant="default" className="h-8 text-xs">
                      <Link to={`/capa?id=${encodeURIComponent(linkedCapa.id)}`}>
                        Mở phiếu SKPH
                        <ExternalLink className="size-3.5" aria-hidden="true" />
                      </Link>
                    </Button>
                  ) : null}
                </div>
              </div>
            ) : canCreateCapa ? (
              <div className="flex flex-wrap items-center justify-between gap-2">
                <p className="text-xs text-muted-foreground">
                  Lượt vi phạm chưa có phiếu SKPH. Mở nhanh để ghi nhận xử lý và phân
                  tích nguyên nhân gốc.
                </p>
                <Button
                  type="button"
                  size="sm"
                  variant="destructive"
                  disabled={capaMutation.isPending}
                  onClick={handleCreateCapa}
                  className="h-8 text-xs"
                >
                  {capaMutation.isPending ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <ShieldAlert className="size-3.5" aria-hidden="true" />
                  )}
                  Tạo nhanh SKPH (CAPA)
                </Button>
              </div>
            ) : (
              <p className="text-xs text-muted-foreground">
                {isViewer
                  ? "Chế độ chỉ xem không thể khởi tạo phiếu SKPH."
                  : point.is_locked
                    ? "Kỳ nội kiểm đã chốt sổ — không thể mở mới phiếu SKPH."
                    : !hasCapaModule
                      ? "Phân hệ SKPH / CAPA chưa được kích hoạt cho phòng xét nghiệm."
                      : "Chưa có phiếu SKPH liên kết cho lượt chạy này."}
              </p>
            )}
          </section>
        ) : null}

        {/* Ghi chú khắc phục (Quick-Pick cho Quản lý / QA / Trưởng khoa; chỉ xem cho KTV & Viewer) */}
        <section className="space-y-2 rounded-md border border-border bg-card p-3">
          <h3 className="text-xs font-semibold text-foreground">
            Ghi chú xử lý / Khắc phục
          </h3>

          {canEditNote ? (
            <form onSubmit={handleSaveNote} noValidate className="space-y-2.5">
              <div className="space-y-1">
                <span className="inline-flex items-center gap-1 text-[11px] font-medium text-muted-foreground">
                  <Sparkles className="size-3 text-primary" aria-hidden="true" />
                  Chọn nhanh nguyên nhân / biện pháp xử lý
                </span>
                <div className="flex flex-wrap gap-1.5">
                  {QUICK_PICK_TROUBLESHOOTING.map((preset) => (
                    <button
                      key={preset}
                      type="button"
                      onClick={() => handlePickPreset(preset)}
                      className="rounded border border-border bg-secondary px-2 py-1 text-left text-[11px] text-foreground transition-colors hover:border-primary/40 hover:bg-accent"
                    >
                      {preset}
                    </button>
                  ))}
                </div>
              </div>

              <div className="space-y-1">
                <Label htmlFor="iqc-corrective-note">Nội dung ghi chú</Label>
                <Textarea
                  id="iqc-corrective-note"
                  name="corrective_note"
                  rows={3}
                  maxLength={1000}
                  value={note}
                  onChange={(e) => {
                    setNote(e.target.value);
                    setNoteError(null);
                    setNoteSuccess(null);
                  }}
                  aria-invalid={noteError ? "true" : undefined}
                  aria-describedby="iqc-note-help"
                  placeholder="Mô tả thao tác kiểm tra, hiệu chuẩn lại hoặc nguyên nhân (không ghi thông tin bệnh nhân)…"
                />
                <div
                  id="iqc-note-help"
                  className="flex items-center justify-between text-[11px] text-muted-foreground"
                >
                  <span>Không chứa thông tin định danh cá nhân bệnh nhân.</span>
                  <span className="tabular-nums">{note.trim().length}/1000</span>
                </div>
              </div>

              {noteError ? (
                <Alert variant="destructive">
                  <AlertCircle className="size-4" aria-hidden="true" />
                  <AlertDescription>{noteError}</AlertDescription>
                </Alert>
              ) : null}
              {noteSuccess ? (
                <Alert variant="success">
                  <CheckCircle2 className="size-4" aria-hidden="true" />
                  <AlertDescription>{noteSuccess}</AlertDescription>
                </Alert>
              ) : null}

              <div className="flex justify-end">
                <Button
                  type="submit"
                  size="sm"
                  disabled={noteMutation.isPending}
                >
                  {noteMutation.isPending ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Save className="size-3.5" aria-hidden="true" />
                  )}
                  Lưu ghi chú
                </Button>
              </div>
            </form>
          ) : (
            <div className="space-y-1">
              <p className="whitespace-pre-wrap rounded bg-background px-3 py-2 text-xs text-foreground">
                {point.corrective_note?.trim()
                  ? point.corrective_note
                  : "Chưa có ghi chú xử lý cho điểm đo này."}
              </p>
              {!isViewer && !point.is_locked && !canManageIqc ? (
                <p className="text-[11px] text-muted-foreground">
                  Chỉ Quản lý chất lượng (QA), Trưởng khoa hoặc Quản trị Lab mới có
                  quyền cập nhật ghi chú khắc phục.
                </p>
              ) : null}
            </div>
          )}
        </section>
      </div>
    </RightDrawer>
  );
}
