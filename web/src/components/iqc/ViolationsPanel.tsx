import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import {
  AlertTriangle,
  CheckCircle2,
  ClipboardCheck,
  FileWarning,
  Loader2,
  MessageSquarePlus,
  ShieldAlert,
} from "lucide-react";

import { roundHalfUp } from "@/components/iqc/iqc-helpers";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import {
  Card,
  CardContent,
  CardDescription,
  CardHeader,
  CardTitle,
} from "@/components/ui/card";
import { Label } from "@/components/ui/label";
import { ModalDialog } from "@/components/ui/modal-dialog";
import {
  ApiError,
  apiClient,
  type IqcViolationDto,
  type ViolationCapaDto,
} from "@/lib/api";
import { cn } from "@/lib/utils";

type RiskLevel = "LOW" | "MEDIUM" | "HIGH" | "CRITICAL";

export interface ViolationsPanelProps {
  chainId?: string;
  fromDate?: string;
  toDate?: string;
  chainLabelMap: Map<string, string>;
  enabled: boolean;
}

const RISK_OPTIONS: { value: RiskLevel; label: string }[] = [
  { value: "LOW", label: "Thấp (LOW)" },
  { value: "MEDIUM", label: "Trung bình (MEDIUM)" },
  { value: "HIGH", label: "Cao (HIGH)" },
  { value: "CRITICAL", label: "Nghiêm trọng (CRITICAL)" },
];

export function ViolationsPanel({
  chainId,
  fromDate,
  toDate,
  chainLabelMap,
  enabled,
}: ViolationsPanelProps) {
  const queryClient = useQueryClient();
  const tableTitleId = React.useId();

  const [severityFilter, setSeverityFilter] = React.useState<"ALL" | "REJECTION" | "WARNING">(
    "ALL",
  );
  const [scopeAllLab, setScopeAllLab] = React.useState(false);

  // Modal state for corrective note
  const [noteTarget, setNoteTarget] = React.useState<IqcViolationDto | null>(null);
  const [noteText, setNoteText] = React.useState("");

  // Modal state for CAPA creation
  const [capaTarget, setCapaTarget] = React.useState<IqcViolationDto | null>(null);
  const [capaSummary, setCapaSummary] = React.useState("");
  const [capaRisk, setCapaRisk] = React.useState<RiskLevel>("HIGH");
  const [createdCapas, setCreatedCapas] = React.useState<Record<string, ViolationCapaDto>>({});

  const violationsQuery = useQuery({
    queryKey: [
      "iqc-violations",
      scopeAllLab ? "all" : (chainId ?? "none"),
      severityFilter,
      fromDate ?? "",
      toDate ?? "",
    ],
    queryFn: () =>
      apiClient.listViolations({
        chain_id: scopeAllLab ? undefined : chainId,
        severity: severityFilter === "ALL" ? undefined : severityFilter,
        from_date: fromDate || undefined,
        to_date: toDate || undefined,
      }),
    enabled,
    retry: 0,
  });

  const noteMutation = useMutation({
    mutationFn: ({
      targetChainId,
      measurementId,
      note,
    }: {
      targetChainId: string;
      measurementId: string;
      note: string;
    }) => apiClient.updateCorrectiveNote(targetChainId, measurementId, note),
    onSuccess: () => {
      queryClient.invalidateQueries({ queryKey: ["iqc-violations"] });
      queryClient.invalidateQueries({ queryKey: ["iqc-measurements"] });
      setNoteTarget(null);
      setNoteText("");
    },
  });

  const capaMutation = useMutation({
    mutationFn: ({
      violationId,
      summary,
      riskLevel,
    }: {
      violationId: string;
      summary: string;
      riskLevel: RiskLevel;
    }) =>
      apiClient.createViolationCapa(violationId, {
        summary,
        risk_level: riskLevel,
      }),
    onSuccess: (created) => {
      setCreatedCapas((prev) => ({ ...prev, [created.violation_id]: created }));
      queryClient.invalidateQueries({ queryKey: ["iqc-violations"] });
      setCapaTarget(null);
      setCapaSummary("");
    },
  });

  const openNoteModal = (violation: IqcViolationDto) => {
    noteMutation.reset();
    setNoteTarget(violation);
    setNoteText(violation.corrective_note ?? "");
  };

  const openCapaModal = (violation: IqcViolationDto) => {
    capaMutation.reset();
    const chainLabel = chainLabelMap.get(violation.chain_id) ?? violation.chain_id.slice(0, 8);
    setCapaTarget(violation);
    setCapaRisk(violation.severity === "REJECTION" ? "HIGH" : "MEDIUM");
    setCapaSummary(
      `Vi phạm Westgard ${violation.rule_code} (${violation.severity}, ${violation.scope}) tại chuỗi ${chainLabel} — Ngày ${violation.run_date} lượt #${violation.run_index}, Mức ${violation.level_no}, giá trị ${roundHalfUp(violation.measured_value, 2)} (SDI ${violation.sdi >= 0 ? "+" : ""}${roundHalfUp(violation.sdi, 2)}).`,
    );
  };

  const handleSaveNote = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!noteTarget || !noteText.trim()) return;
    noteMutation.mutate({
      targetChainId: noteTarget.chain_id,
      measurementId: noteTarget.measurement_id,
      note: noteText.trim(),
    });
  };

  const handleCreateCapa = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    if (!capaTarget || !capaSummary.trim()) return;
    capaMutation.mutate({
      violationId: capaTarget.id,
      summary: capaSummary.trim(),
      riskLevel: capaRisk,
    });
  };

  const violations = violationsQuery.data ?? [];
  const apiError = violationsQuery.error instanceof ApiError ? violationsQuery.error : null;

  return (
    <>
      <Card>
        <CardHeader className="flex flex-col gap-3 border-b pb-4 lg:flex-row lg:items-center lg:justify-between">
          <div>
            <CardTitle id={tableTitleId} className="flex items-center gap-2 text-base">
              <FileWarning className="size-4 text-destructive" aria-hidden="true" />
              <span>Danh sách Vi phạm Westgard &amp; Hành động Khắc phục / CAPA</span>
            </CardTitle>
            <CardDescription className="mt-1">
              Theo dõi vi phạm từ <code className="font-mono text-xs">GET /api/v1/iqc/violations</code>,
              nhập ghi chú khắc phục trực tiếp hoặc mở hồ sơ CAPA chuẩn ISO 15189.
            </CardDescription>
          </div>

          <div className="flex flex-wrap items-center gap-2">
            <div className="inline-flex rounded-md border bg-muted/40 p-0.5 text-xs">
              {(["ALL", "REJECTION", "WARNING"] as const).map((sev) => (
                <button
                  key={sev}
                  type="button"
                  onClick={() => setSeverityFilter(sev)}
                  className={cn(
                    "rounded px-2.5 py-1 font-medium transition-colors",
                    severityFilter === sev
                      ? "bg-card text-foreground shadow-sm"
                      : "text-muted-foreground hover:text-foreground",
                  )}
                >
                  {sev === "ALL" ? "Tất cả" : sev}
                </button>
              ))}
            </div>

            {chainId ? (
              <Button
                type="button"
                size="sm"
                variant={scopeAllLab ? "default" : "outline"}
                onClick={() => setScopeAllLab((prev) => !prev)}
              >
                {scopeAllLab ? "Đang xem: Toàn Lab" : "Đang xem: Chuỗi hiện tại"}
              </Button>
            ) : null}
          </div>
        </CardHeader>

        <CardContent className="pt-4">
          {!enabled ? (
            <div className="rounded-md border border-dashed p-6 text-center text-sm text-muted-foreground">
              Đăng nhập để tra cứu và xử lý danh sách vi phạm Westgard từ máy chủ Rust API.
            </div>
          ) : violationsQuery.isPending ? (
            <div className="flex items-center justify-center gap-2 py-8 text-sm text-muted-foreground">
              <Loader2 className="size-4 animate-spin text-primary" aria-hidden="true" />
              <span>Đang tải danh sách vi phạm…</span>
            </div>
          ) : apiError ? (
            <Alert variant="destructive">
              <AlertTriangle aria-hidden="true" />
              <AlertTitle>{apiError.code}</AlertTitle>
              <AlertDescription>{apiError.detail}</AlertDescription>
            </Alert>
          ) : violations.length === 0 ? (
            <div className="flex flex-col items-center justify-center gap-2 rounded-md border border-dashed bg-emerald-50/30 py-8 text-center">
              <CheckCircle2 className="size-6 text-emerald-600" aria-hidden="true" />
              <p className="text-sm font-medium text-foreground">
                Không có vi phạm Westgard trong bộ lọc hiện tại
              </p>
              <p className="text-xs text-muted-foreground">
                Toàn bộ điểm QC trong giai đoạn đã chọn đều đạt chuẩn hoặc chưa phát sinh cảnh báo.
              </p>
            </div>
          ) : (
            <div
              tabIndex={0}
              role="region"
              aria-labelledby={tableTitleId}
              className="iqc-table-wrapper rounded-md border"
            >
              <table className="w-full min-w-[820px] border-separate border-spacing-0 text-sm">
                <thead className="bg-muted/90 backdrop-blur">
                  <tr className="text-left text-xs font-semibold text-muted-foreground">
                    <th scope="col" className="border-b px-3 py-2.5">
                      Ngày / Lượt
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5">
                      Chuỗi QC
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5 text-center">
                      Mức
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5 text-right">
                      Giá trị / SDI
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5">
                      Quy tắc &amp; Mức độ
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5">
                      Ghi chú khắc phục
                    </th>
                    <th scope="col" className="border-b px-3 py-2.5 text-right">
                      Thao tác
                    </th>
                  </tr>
                </thead>
                <tbody className="divide-y bg-card">
                  {violations.map((v) => {
                    const capaCreated = createdCapas[v.id];
                    const chainLabel =
                      chainLabelMap.get(v.chain_id) ?? `${v.chain_id.slice(0, 8)}…`;

                    return (
                      <tr key={v.id} className="hover:bg-muted/35">
                        <th
                          scope="row"
                          className="whitespace-nowrap px-3 py-2.5 text-left font-mono text-xs font-semibold text-foreground tabular-nums"
                        >
                          <div>{v.run_date}</div>
                          <div className="text-[11px] font-normal text-muted-foreground">
                            Lượt #{v.run_index}
                          </div>
                        </th>

                        <td className="max-w-[220px] px-3 py-2.5 text-xs text-foreground">
                          <div className="truncate font-medium" title={chainLabel}>
                            {chainLabel}
                          </div>
                          <div className="font-mono text-[11px] text-muted-foreground">
                            {v.scope === "ACROSS_LEVEL" ? "Liên mức (Across-Level)" : "Trong mức"}
                          </div>
                        </td>

                        <td className="px-3 py-2.5 text-center font-mono text-xs tabular-nums">
                          L{v.level_no}
                        </td>

                        <td className="whitespace-nowrap px-3 py-2.5 text-right font-mono text-xs tabular-nums">
                          <div className="font-semibold text-foreground">
                            {roundHalfUp(v.measured_value, 2)}
                          </div>
                          <div
                            className={cn(
                              "text-[11px] font-semibold",
                              v.severity === "REJECTION"
                                ? "text-destructive"
                                : "text-amber-700",
                            )}
                          >
                            {v.sdi >= 0 ? "+" : ""}
                            {roundHalfUp(v.sdi, 2)} SD
                          </div>
                        </td>

                        <td className="whitespace-nowrap px-3 py-2.5">
                          <div className="flex items-center gap-1.5">
                            <Badge
                              variant={v.severity === "REJECTION" ? "destructive" : "warning"}
                              className="font-mono"
                            >
                              {v.rule_code}
                            </Badge>
                            <span className="text-[11px] font-medium text-muted-foreground">
                              {v.severity}
                            </span>
                          </div>
                        </td>

                        <td className="max-w-[240px] px-3 py-2.5 text-xs">
                          {v.corrective_note ? (
                            <p className="line-clamp-2 text-foreground" title={v.corrective_note}>
                              {v.corrective_note}
                            </p>
                          ) : (
                            <span className="italic text-muted-foreground">
                              Chưa có ghi chú khắc phục
                            </span>
                          )}
                          {capaCreated ? (
                            <div className="mt-1">
                              <Badge variant="success" className="font-mono text-[10px]">
                                CAPA: {capaCreated.incident_code}
                              </Badge>
                            </div>
                          ) : null}
                        </td>

                        <td className="whitespace-nowrap px-3 py-2.5 text-right">
                          <div className="inline-flex items-center gap-1.5">
                            <Button
                              type="button"
                              size="sm"
                              variant="outline"
                              onClick={() => openNoteModal(v)}
                            >
                              <MessageSquarePlus className="size-3.5" aria-hidden="true" />
                              <span>Ghi chú</span>
                            </Button>
                            <Button
                              type="button"
                              size="sm"
                              variant={v.severity === "REJECTION" ? "destructive" : "secondary"}
                              onClick={() => openCapaModal(v)}
                            >
                              <ClipboardCheck className="size-3.5" aria-hidden="true" />
                              <span>Tạo CAPA</span>
                            </Button>
                          </div>
                        </td>
                      </tr>
                    );
                  })}
                </tbody>
              </table>
            </div>
          )}
        </CardContent>
      </Card>

      {/* Modal: Update Corrective Note */}
      <ModalDialog
        open={Boolean(noteTarget)}
        onClose={() => setNoteTarget(null)}
        title="Ghi chú hành động khắc phục tức thời"
        description={
          noteTarget
            ? `Quy tắc ${noteTarget.rule_code} • Ngày ${noteTarget.run_date} lượt #${noteTarget.run_index} • Mức ${noteTarget.level_no}`
            : undefined
        }
      >
        <form onSubmit={handleSaveNote} className="space-y-4">
          {noteMutation.error instanceof ApiError ? (
            <Alert variant="destructive">
              <AlertTriangle aria-hidden="true" />
              <AlertTitle>{noteMutation.error.code}</AlertTitle>
              <AlertDescription>{noteMutation.error.detail}</AlertDescription>
            </Alert>
          ) : null}

          <div className="space-y-1.5">
            <Label htmlFor="iqc-corrective-note-input">
              Nội dung khắc phục <span aria-hidden="true" className="text-destructive">*</span>
            </Label>
            <textarea
              id="iqc-corrective-note-input"
              name="corrective_note"
              required
              autoFocus
              rows={4}
              maxLength={4000}
              placeholder="Mô tả nguyên nhân sơ bộ và thao tác khắc phục (VD: pha lọ QC mới, hiệu chuẩn lại kênh đo, chạy lại QC đạt)…"
              value={noteText}
              onChange={(e) => setNoteText(e.target.value)}
              className="w-full rounded-md border border-input bg-card px-3 py-2 text-sm shadow-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            />
          </div>

          <div className="flex items-center justify-end gap-2 border-t pt-4">
            <Button type="button" variant="outline" onClick={() => setNoteTarget(null)}>
              Hủy
            </Button>
            <Button type="submit" disabled={noteMutation.isPending}>
              {noteMutation.isPending ? (
                <>
                  <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                  <span>Đang lưu…</span>
                </>
              ) : (
                <span>Lưu ghi chú</span>
              )}
            </Button>
          </div>
        </form>
      </ModalDialog>

      {/* Modal: Create CAPA */}
      <ModalDialog
        open={Boolean(capaTarget)}
        onClose={() => setCapaTarget(null)}
        title="Mở hồ sơ Sự cố & CAPA (ISO 15189)"
        description={
          capaTarget
            ? `Liên kết vi phạm ${capaTarget.rule_code} (${capaTarget.severity}) ngày ${capaTarget.run_date} — yêu cầu quyền QA / Trưởng khoa / Quản trị.`
            : undefined
        }
      >
        <form onSubmit={handleCreateCapa} className="space-y-4">
          {capaMutation.error instanceof ApiError ? (
            <Alert variant="destructive">
              <ShieldAlert aria-hidden="true" />
              <AlertTitle>{capaMutation.error.code}</AlertTitle>
              <AlertDescription>{capaMutation.error.detail}</AlertDescription>
            </Alert>
          ) : null}

          <fieldset className="space-y-2">
            <legend className="text-sm font-medium text-foreground">Mức độ rủi ro</legend>
            <div className="grid grid-cols-2 gap-2">
              {RISK_OPTIONS.map((opt) => (
                <label
                  key={opt.value}
                  className={cn(
                    "flex cursor-pointer items-center gap-2 rounded-md border px-3 py-2 text-xs font-medium transition-colors",
                    capaRisk === opt.value
                      ? "border-primary bg-accent text-accent-foreground"
                      : "bg-background text-foreground hover:bg-muted/60",
                  )}
                >
                  <input
                    type="radio"
                    name="capa_risk_level"
                    value={opt.value}
                    checked={capaRisk === opt.value}
                    onChange={() => setCapaRisk(opt.value)}
                    className="accent-primary"
                  />
                  <span>{opt.label}</span>
                </label>
              ))}
            </div>
          </fieldset>

          <div className="space-y-1.5">
            <Label htmlFor="iqc-capa-summary-input">
              Tóm tắt sự cố CAPA <span aria-hidden="true" className="text-destructive">*</span>
            </Label>
            <textarea
              id="iqc-capa-summary-input"
              name="summary"
              required
              autoFocus
              rows={4}
              maxLength={2000}
              value={capaSummary}
              onChange={(e) => setCapaSummary(e.target.value)}
              className="w-full rounded-md border border-input bg-card px-3 py-2 text-sm shadow-sm focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring"
            />
          </div>

          <div className="flex items-center justify-end gap-2 border-t pt-4">
            <Button type="button" variant="outline" onClick={() => setCapaTarget(null)}>
              Hủy
            </Button>
            <Button type="submit" variant="destructive" disabled={capaMutation.isPending}>
              {capaMutation.isPending ? (
                <>
                  <Loader2 className="size-4 animate-spin" aria-hidden="true" />
                  <span>Đang tạo CAPA…</span>
                </>
              ) : (
                <span>Xác nhận tạo CAPA</span>
              )}
            </Button>
          </div>
        </form>
      </ModalDialog>
    </>
  );
}
