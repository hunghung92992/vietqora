import { useRef, useState } from "react";
import { useQueryClient } from "@tanstack/react-query";
import { Link } from "react-router-dom";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { apiClient } from "@/lib/api";
import type { IqcCapaLinkDto, IqcGradedPointDto, IqcRunResultDto, IqcRunStatus } from "@/lib/types";
import { formatRuleBadgeLabel, formatZScore, IQC_RULE_META, IQC_STATUS_META } from "./constants";

export function IqcStatus({ status }: { status: IqcRunStatus }) {
  const meta = IQC_STATUS_META[status];
  return <Badge variant={meta.variant}>{meta.label}</Badge>;
}

export function IqcGrade({ point }: { point: IqcGradedPointDto }) {
  return (
    <div className="flex flex-wrap items-center gap-1">
      <IqcStatus status={point.status} />
      {point.z_score !== null && <span className="whitespace-nowrap tabular-nums">Z {formatZScore(point.z_score)}</span>}
      {point.violations.map((rule) => (
        <Badge key={rule.id} variant={rule.severity === "REJECT" ? "destructive" : "warning"}
          title={IQC_RULE_META[rule.rule_code]?.shortDesc}>
          {formatRuleBadgeLabel(rule.rule_code, rule.scope)}
        </Badge>
      ))}
      {point.sigma_frequency_warning && <Badge variant="warning">Tăng tần suất chạy QC</Badge>}
    </div>
  );
}

export function IqcSummary({ results }: { results: IqcRunResultDto[] }) {
  const counts = { PASS: 0, WARNING: 0, REJECT: 0 };
  results.forEach((result) => { counts[result.status] += 1; });
  return (
    <div className="flex flex-wrap items-center gap-1.5 text-xs tabular-nums" aria-live="polite">
      <Badge variant="success">{counts.PASS} đạt</Badge>
      <Badge variant="warning">{counts.WARNING} cảnh báo</Badge>
      <Badge variant="destructive">{counts.REJECT} từ chối</Badge>
    </div>
  );
}

export function IqcRejectConfirm({
  count, busy, onClose, onSave, hasCapaModule, approval = false,
}: {
  count: number; busy: boolean; onClose: () => void; onSave: () => Promise<void>;
  hasCapaModule: boolean; approval?: boolean;
}) {
  return (
    <ConfirmDialog open={count > 0} busy={busy} focusCancel onClose={onClose} onConfirm={onSave}
      title={approval ? "Duyệt kết quả vi phạm?" : "Lưu kết quả vi phạm?"}
      description={`${count} lượt bị từ chối. Hãy kiểm tra lại giá trị, lô QC và mức trước khi xác nhận.`}
      cancelLabel="Kiểm tra lại" confirmLabel={approval ? "Xác nhận duyệt" : "Xác nhận lưu"}>
      {hasCapaModule && <p className="text-xs text-muted-foreground">Sau khi lưu, bạn có thể tạo và mở phiếu SKPH ngay tại đây.</p>}
    </ConfirmDialog>
  );
}

export interface IqcSavedRun {
  name: string;
  result: IqcRunResultDto;
}

export function IqcSavedRuns({ runs, hasCapaModule }: { runs: IqcSavedRun[]; hasCapaModule: boolean }) {
  const queryClient = useQueryClient();
  const inFlight = useRef(new Set<string>());
  const [pending, setPending] = useState<Set<string>>(new Set());
  const [links, setLinks] = useState<Record<string, IqcCapaLinkDto>>({});
  const [errors, setErrors] = useState<Record<string, string>>({});

  async function createCapa(run: IqcRunResultDto) {
    const id = run.batch_id;
    const point = run.points.find((item) => item.status === "REJECT");
    if (!point || inFlight.current.has(id)) return;
    inFlight.current.add(id);
    setPending(new Set(inFlight.current));
    setErrors((current) => ({ ...current, [id]: "" }));
    try {
      const link = await apiClient.createIqcCapaFromRun(point.id);
      setLinks((current) => ({ ...current, [id]: link }));
      void queryClient.invalidateQueries({ queryKey: ["mod003-iqc"] });
    } catch (error) {
      setErrors((current) => ({ ...current, [id]: error instanceof Error ? error.message : "Không thể tạo phiếu SKPH." }));
    } finally {
      inFlight.current.delete(id);
      setPending(new Set(inFlight.current));
    }
  }

  if (!runs.length) return null;
  return (
    <div className="space-y-2 rounded-md border bg-card p-3 text-sm">
      <p role="status">Đã lưu {runs.length} lượt IQC.</p>
      <IqcSummary results={runs.map(({ result }) => result)} />
      {hasCapaModule && runs.filter(({ result }) => result.status === "REJECT").map(({ result, name }) => {
        const id = result.batch_id;
        const link = links[id];
        return (
          <div key={id} className="flex flex-wrap items-center gap-2 border-t pt-2">
            <span className="font-medium">{name}</span>
            {link ? (
              <Link className="text-primary underline" to={`/capa?id=${encodeURIComponent(link.id)}`}>{link.ticket_code}</Link>
            ) : (
              <Button type="button" size="sm" variant="outline" disabled={pending.has(id)} onClick={() => void createCapa(result)}>
                {pending.has(id) ? "Đang tạo…" : "Tạo phiếu SKPH"}
              </Button>
            )}
            {errors[id] && <span role="alert" className="text-destructive">{errors[id]}</span>}
          </div>
        );
      })}
    </div>
  );
}
