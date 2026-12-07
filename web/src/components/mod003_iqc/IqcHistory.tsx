import { useId } from "react";
import { Link } from "react-router-dom";
import { BarChart3 } from "lucide-react";

import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import type { IqcHistoryBatchDto } from "@/lib/types";
import { findLinkedCapa, formatDateTimeVn, formatDateVn, formatRuleBadgeLabel, formatZScore, IQC_SOURCE_LABELS, vietnamIsoDateFromInstant } from "./constants";
import type { IqcSharedSelection } from "./IqcEntryTab";
import { IqcStatus } from "./IqcReview";

export function IqcHistory({ items, next, loadingNext, hasCapaModule, onOpenCharts }: {
  items: IqcHistoryBatchDto[];
  next?: () => void;
  loadingNext: boolean;
  hasCapaModule: boolean;
  onOpenCharts: (selection: IqcSharedSelection) => void;
}) {
  const captionId = useId();
  const cell = "border-b px-3 py-2 align-top";
  return (
    <div className="space-y-3">
      <div className="max-h-[min(70vh,680px)] max-w-full overflow-auto overscroll-contain rounded-md border bg-card" role="region" tabIndex={0} aria-labelledby={captionId}>
        <table className="w-full min-w-[860px] border-separate border-spacing-0 text-xs">
          <caption id={captionId} className="sr-only">Lịch sử nhập IQC</caption>
          <thead className="sticky top-0 z-10 bg-slate-50">
            <tr>
              {["Thời điểm nhập", "Ngày chạy", "Máy và xét nghiệm", "Lô QC và kết quả", "Nguồn và người nhập", "Trạng thái"].map((label) => (
                <th key={label} scope="col" className={`${cell} text-left font-medium`}>{label}</th>
              ))}
            </tr>
          </thead>
          <tbody>
            {items.map((run) => {
              const day = vietnamIsoDateFromInstant(run.measured_at);
              const capa = findLinkedCapa(run.points.flatMap((point) => point.violations));
              return (
                <tr key={run.batch_id}>
                  <td className={`${cell} whitespace-nowrap tabular-nums`}>{formatDateTimeVn(run.created_at)}</td>
                  <td className={`${cell} whitespace-nowrap tabular-nums`}>{formatDateVn(day)}</td>
                  <th scope="row" className={`${cell} min-w-36 text-left font-normal`}>
                    <div className="font-semibold">{run.test_code} · {run.test_name}</div>
                    <div>{run.equipment_name}</div>
                    {run.method_name && <div className="text-muted-foreground">{run.method_name}</div>}
                  </th>
                  <td className={`${cell} min-w-64`}>
                    <ul className="divide-y">
                      {run.points.map((point) => (
                        <li key={point.id} className="space-y-1 py-1 first:pt-0 last:pb-0">
                          <div className="flex flex-wrap items-center gap-x-2 gap-y-1">
                            <span className="font-semibold">L{point.level_no} · {point.lot_number}</span>
                            <span className="ml-auto text-right tabular-nums">
                              {point.qual_value ?? point.value ?? "—"}{point.z_score === null ? "" : ` · Z ${formatZScore(point.z_score)}`}
                            </span>
                          </div>
                          <div className="flex flex-wrap items-center gap-1">
                            <IqcStatus status={point.status} />
                            {point.violations.map((rule) => (
                              <Badge key={rule.id} variant={rule.severity === "REJECT" ? "destructive" : "warning"}>
                                {formatRuleBadgeLabel(rule.rule_code, rule.scope)}
                              </Badge>
                            ))}
                            {point.is_excluded && <Badge variant="secondary">Đã loại trừ</Badge>}
                            {point.is_locked && <Badge variant="secondary">Đã chốt sổ</Badge>}
                            {point.is_hard_locked && <Badge variant="destructive">Khóa cứng</Badge>}
                          </div>
                          <Button type="button" size="sm" variant="link" className="h-auto min-h-6 px-0 py-0.5 [@media(pointer:coarse)]:min-h-11"
                            aria-label={`Xem biểu đồ ${run.test_code}, lô ${point.lot_number}, mức ${point.level_no}`}
                            onClick={() => onOpenCharts({
                              chainId: point.chain_id, equipmentId: run.equipment_id, testId: run.test_id,
                              methodName: run.method_name, lotId: point.qc_lot_id, levelNo: point.level_no,
                              dataType: run.data_type, runDate: day,
                            })}><BarChart3 aria-hidden="true" /> Xem biểu đồ</Button>
                        </li>
                      ))}
                    </ul>
                  </td>
                  <td className={cell}>
                    <div>{IQC_SOURCE_LABELS[run.source] ?? run.source}</div>
                    <div className="text-muted-foreground">{run.actor_name ?? "—"}</div>
                  </td>
                  <td className={cell}>
                    <IqcStatus status={run.status} />
                    {hasCapaModule && capa && (
                      <div className="mt-1.5"><Link className="text-primary underline"
                        to={`/capa?id=${encodeURIComponent(capa.id)}`}>{capa.ticket_code ?? "Mở phiếu SKPH"}</Link></div>
                    )}
                  </td>
                </tr>
              );
            })}
            {!items.length && <tr><td colSpan={6} className="p-4 text-muted-foreground">Không có lượt IQC trong bộ lọc này.</td></tr>}
          </tbody>
        </table>
      </div>
      {next && <Button type="button" variant="outline" size="sm" onClick={next} disabled={loadingNext}>
        {loadingNext ? "Đang tải…" : "Xem thêm lượt"}
      </Button>}
    </div>
  );
}
