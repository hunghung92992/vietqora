import * as React from "react";
import { ChevronRight, FolderOpen, Plus } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { compareCriterionCode, formatCriterionText, isEvidenceExpired } from "./constants";
import type { EvaluationSummaryDto, EvidenceDto, EvidenceScope } from "./types";

interface EvidencePanelProps {
  year: number;
  items: EvidenceDto[];
  evaluations: EvaluationSummaryDto[];
  canEdit: boolean;
  onSelectCriterion: (criterionCode: string) => void;
  onAddEvidence: () => void;
}

interface CriterionGroup {
  code: string;
  title: string;
  items: EvidenceDto[];
  activeCount: number;
  historyCount: number;
  hasMultiYear: boolean;
  hasAnnual: boolean;
}

export function EvidencePanel({
  year,
  items,
  evaluations,
  canEdit,
  onSelectCriterion,
  onAddEvidence,
}: EvidencePanelProps) {
  const [scopeFilter, setScopeFilter] = React.useState<"ALL" | EvidenceScope>("ALL");

  const titleByCode = React.useMemo(
    () => new Map(evaluations.map((ev) => [ev.criterion_code, ev.title])),
    [evaluations],
  );

  const grouped = React.useMemo<CriterionGroup[]>(() => {
    const filtered = items.filter((it) => scopeFilter === "ALL" || it.evidence_scope === scopeFilter);
    const byCode = new Map<string, EvidenceDto[]>();
    for (const item of filtered) {
      const list = byCode.get(item.criterion_code) ?? [];
      list.push(item);
      byCode.set(item.criterion_code, list);
    }
    const groups: CriterionGroup[] = [];
    for (const [code, list] of byCode.entries()) {
      const activeCount = list.filter((it) => it.status === "ACTIVE" && !isEvidenceExpired(it, year)).length;
      groups.push({
        code,
        title: titleByCode.get(code) ?? "",
        items: list,
        activeCount,
        historyCount: list.length - activeCount,
        hasMultiYear: list.some((it) => it.evidence_scope === "MULTI_YEAR"),
        hasAnnual: list.some((it) => it.evidence_scope === "ANNUAL"),
      });
    }
    groups.sort((a, b) => compareCriterionCode(a.code, b.code));
    return groups;
  }, [items, scopeFilter, titleByCode, year]);

  return (
    <div className="space-y-3">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex flex-wrap gap-1.5" role="group" aria-label="Lọc phạm vi minh chứng">
          {([
            ["ALL", "Tất cả"],
            ["MULTI_YEAR", "Đa năm"],
            ["ANNUAL", `Hằng năm ${year}`],
          ] as const).map(([val, label]) => (
            <Button
              key={val}
              type="button"
              size="sm"
              variant={scopeFilter === val ? "default" : "outline"}
              onClick={() => setScopeFilter(val)}
            >
              {label}
            </Button>
          ))}
        </div>
        {canEdit && (
          <Button type="button" size="sm" onClick={onAddEvidence}>
            <Plus className="mr-1 size-3.5" aria-hidden="true" />
            Thêm minh chứng
          </Button>
        )}
      </div>

      {grouped.length === 0 ? (
        <div className="rounded-md border border-dashed border-border p-6 text-center text-xs text-muted-foreground">
          Chưa có hồ sơ minh chứng nào trong chương này cho năm {year}.
        </div>
      ) : (
        <div className="overflow-x-auto rounded-md border border-border">
          <table className="w-full text-left text-xs">
            <thead className="border-b border-border bg-muted/30 text-muted-foreground">
              <tr>
                <th scope="col" className="px-3 py-2 font-medium">Tiêu chí (nhấp để xem toàn bộ minh chứng)</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Phạm vi</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Tình trạng hồ sơ</th>
                <th scope="col" className="whitespace-nowrap px-3 py-2 text-right font-medium">Chi tiết</th>
              </tr>
            </thead>
            <tbody className="divide-y divide-border/60">
              {grouped.map((g) => (
                <tr
                  key={g.code}
                  onClick={() => onSelectCriterion(g.code)}
                  className="cursor-pointer transition-colors hover:bg-muted/30"
                >
                  <td className="px-3 py-2.5 align-top">
                    <div className="flex items-start gap-2">
                      <FolderOpen className="mt-0.5 size-4 shrink-0 text-primary" aria-hidden="true" />
                      <div>
                        <div className="font-medium leading-snug text-foreground">
                          {formatCriterionText(g.code, g.title)}
                        </div>
                        <div className="mt-0.5 text-[11px] text-muted-foreground">
                          Tổng {g.items.length} minh chứng (bao gồm hiệu lực &amp; hết hạn / đã thay thế)
                        </div>
                      </div>
                    </div>
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 align-top">
                    <div className="flex flex-wrap gap-1">
                      {g.hasMultiYear && <Badge variant="outline">Đa năm</Badge>}
                      {g.hasAnnual && <Badge variant="outline">Hằng năm {year}</Badge>}
                    </div>
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 align-top">
                    <div className="flex flex-wrap gap-1">
                      {g.activeCount > 0 && (
                        <Badge variant="success">{g.activeCount} đang hiệu lực</Badge>
                      )}
                      {g.historyCount > 0 && (
                        <Badge variant="secondary">{g.historyCount} thay thế / hết hạn</Badge>
                      )}
                    </div>
                  </td>
                  <td className="whitespace-nowrap px-3 py-2.5 text-right align-top">
                    <span className="inline-flex items-center gap-0.5 font-medium text-primary">
                      Mở ({g.items.length})
                      <ChevronRight className="size-3.5" aria-hidden="true" />
                    </span>
                  </td>
                </tr>
              ))}
            </tbody>
          </table>
        </div>
      )}
    </div>
  );
}
