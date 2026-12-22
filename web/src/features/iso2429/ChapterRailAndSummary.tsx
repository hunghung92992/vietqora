import * as React from "react";
import { AlertTriangle, ChevronDown, ChevronUp, Paperclip } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import {
  CRITERION_STATUS_LABELS,
  ISO2429_CHAPTERS,
  compareCriterionCode,
  formatCriterionText,
  formatPct,
  formatQualityLevel,
  formatSubItemLabel,
} from "./constants";
import type { CabinetScoreResult, ChapterScoreSummary, EvaluationSummaryDto } from "./types";

const Radar12Chart = React.lazy(() =>
  import("./Radar12Chart").then((m) => ({ default: m.Radar12Chart })),
);

export function ScoreSummaryCard({
  score,
  radarOpen,
  onToggleRadar,
}: {
  score: CabinetScoreResult;
  radarOpen: boolean;
  onToggleRadar: () => void;
}) {
  return (
    <Card>
      <CardContent className="space-y-3 p-4">
        <div className="flex flex-wrap items-center justify-between gap-3">
          <div className="flex flex-wrap items-center gap-5">
            <div>
              <div className="text-[11px] text-muted-foreground">Tổng điểm áp dụng</div>
              <div className="text-lg font-semibold tabular-nums">
                {score.earned.toFixed(1)} / {score.applied_max.toFixed(0)}
              </div>
            </div>
            <div>
              <div className="text-[11px] text-muted-foreground">Tỷ lệ đạt</div>
              <div className="text-lg font-semibold tabular-nums">
                {formatPct(score.percentage)}
              </div>
            </div>
            <div>
              <div className="text-[11px] text-muted-foreground">Xếp mức chất lượng</div>
              <div className="flex flex-wrap items-center gap-1.5">
                <span className="text-lg font-semibold text-primary">
                  {formatQualityLevel(score.final_level)}
                </span>
                {score.star_gate_trace.downgrade_reason && (
                  <Badge variant="warning">
                    <AlertTriangle className="mr-1 size-3" aria-hidden="true" />
                    {score.star_gate_trace.downgrade_reason}
                  </Badge>
                )}
              </div>
            </div>
          </div>
          <Button type="button" variant="outline" size="sm" onClick={onToggleRadar}>
            {radarOpen ? (
              <ChevronUp className="mr-1 size-3.5" aria-hidden="true" />
            ) : (
              <ChevronDown className="mr-1 size-3.5" aria-hidden="true" />
            )}
            Biểu đồ Radar 12 Chương
          </Button>
        </div>

        {radarOpen && (
          <div className="border-t border-border pt-3">
            <React.Suspense
              fallback={<p className="text-xs text-muted-foreground">Đang tải biểu đồ Radar…</p>}
            >
              <Radar12Chart chapters={score.chapters} />
            </React.Suspense>
          </div>
        )}
      </CardContent>
    </Card>
  );
}

export function ChapterRail({
  chapterNo,
  onSelect,
  chapterScoreMap,
  liveLinkCounts,
}: {
  chapterNo: number;
  onSelect: (no: number) => void;
  chapterScoreMap: Map<number, ChapterScoreSummary>;
  liveLinkCounts: Record<string, number>;
}) {
  return (
    <nav aria-label="Danh sách 12 ngăn chương 2429-BYT" className="space-y-1">
      <div className="lg:hidden">
        <label className="sr-only" htmlFor="iso2429-mobile-chapter">
          Chọn ngăn chương
        </label>
        <select
          id="iso2429-mobile-chapter"
          value={chapterNo}
          onChange={(e) => onSelect(Number(e.target.value))}
          className="h-9 w-full rounded-md border border-input bg-background px-2.5 text-xs font-medium"
        >
          {ISO2429_CHAPTERS.map((m) => (
            <option key={m.no} value={m.no}>
              Chương {m.roman}: {m.shortTitle} ({formatPct(chapterScoreMap.get(m.no)?.percentage)})
            </option>
          ))}
        </select>
      </div>
      <div className="hidden space-y-1 lg:block">
        {ISO2429_CHAPTERS.map((meta) => {
          const cs = chapterScoreMap.get(meta.no);
          const active = meta.no === chapterNo;
          const linkCount = liveLinkCounts[meta.code] ?? 0;
          return (
            <button
              key={meta.no}
              type="button"
              onClick={() => onSelect(meta.no)}
              className={`w-full rounded-md border px-3 py-2 text-left transition-colors ${
                active
                  ? "border-primary bg-primary/5 text-foreground"
                  : "border-transparent bg-card text-muted-foreground hover:border-border hover:text-foreground"
              }`}
            >
              <div className="flex items-center justify-between gap-2 text-xs font-medium">
                <span className="truncate">
                  Ch.{meta.roman} · {meta.shortTitle}
                </span>
                <span className="shrink-0 tabular-nums">{formatPct(cs?.percentage)}</span>
              </div>
              <div className="mt-1 flex items-center justify-between text-[11px] text-muted-foreground">
                <span>
                  {(cs?.earned ?? 0).toFixed(1)}/{(cs?.applied_max ?? 0).toFixed(0)} đ
                </span>
                {linkCount > 0 && <span>{linkCount} liên kết</span>}
              </div>
            </button>
          );
        })}
      </div>
    </nav>
  );
}

export function CriteriaTable({
  evaluations,
  evidenceCounts,
  onSelect,
}: {
  evaluations: EvaluationSummaryDto[];
  evidenceCounts: Map<string, number>;
  onSelect: (ev: EvaluationSummaryDto) => void;
}) {
  const sorted = React.useMemo(
    () => [...evaluations].sort((a, b) => compareCriterionCode(a.criterion_code, b.criterion_code)),
    [evaluations],
  );

  return (
    <div className="overflow-x-auto rounded-md border border-border">
      <table className="w-full text-left text-xs">
        <thead className="border-b border-border bg-muted/30 text-muted-foreground">
          <tr>
            <th scope="col" className="px-3 py-2 font-medium">Tiêu chí</th>
            <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Mức sao</th>
            <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Hồ sơ</th>
            <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Trạng thái</th>
            <th scope="col" className="whitespace-nowrap px-3 py-2 text-right font-medium">Điểm</th>
          </tr>
        </thead>
        <tbody className="divide-y divide-border/60">
          {sorted.map((ev) => {
            const count = evidenceCounts.get(ev.criterion_code) ?? 0;
            return (
              <tr
                key={ev.id}
                onClick={() => onSelect(ev)}
                className="cursor-pointer hover:bg-muted/30"
              >
                <td className="px-3 py-2.5 align-top">
                  <div className="font-medium leading-snug text-foreground">
                    {formatCriterionText(ev.criterion_code, ev.title)}
                  </div>
                  {ev.sub_item_defs.length > 0 && (
                    <ul className="mt-1.5 space-y-0.5 border-l-2 border-primary/25 pl-2.5 text-[11px] text-muted-foreground">
                      {ev.sub_item_defs.map((sub) => {
                        const passed = ev.sub_items_json.some((s) => s.code === sub.code && s.passed);
                        return (
                          <li key={sub.code} className="flex items-start gap-1.5 leading-snug">
                            <span
                              aria-hidden="true"
                              className={`mt-1 inline-block size-1.5 shrink-0 rounded-full ${
                                passed ? "bg-green-600" : "bg-muted-foreground/40"
                              }`}
                            />
                            <span className={passed ? "text-foreground" : undefined}>
                              {formatSubItemLabel(sub.code, sub.title)}
                            </span>
                          </li>
                        );
                      })}
                    </ul>
                  )}
                  {ev.comment && (
                    <div className="mt-1 line-clamp-1 text-[11px] text-muted-foreground">
                      {ev.comment}
                    </div>
                  )}
                </td>
                <td className="whitespace-nowrap px-3 py-2.5 align-top">
                  {ev.star_level > 0 ? <Badge variant="warning">{ev.star_level}*</Badge> : "—"}
                </td>
                <td className="whitespace-nowrap px-3 py-2.5 align-top">
                  {count > 0 ? (
                    <Badge variant="secondary" className="gap-1">
                      <Paperclip className="size-3" aria-hidden="true" />
                      {count}
                    </Badge>
                  ) : (
                    <span className="text-muted-foreground">0</span>
                  )}
                </td>
                <td className="whitespace-nowrap px-3 py-2.5 align-top">
                  <Badge
                    variant={
                      ev.status === "D"
                        ? "success"
                        : ev.status === "MP"
                          ? "warning"
                          : ev.status === "KAD"
                            ? "secondary"
                            : "outline"
                    }
                  >
                    {ev.status ? CRITERION_STATUS_LABELS[ev.status] : "Chưa chấm"}
                  </Badge>
                </td>
                <td className="whitespace-nowrap px-3 py-2.5 text-right align-top tabular-nums">
                  {ev.score !== null ? ev.score.toFixed(1) : "0.0"} / {ev.max_score || 0}
                </td>
              </tr>
            );
          })}
        </tbody>
      </table>
    </div>
  );
}
