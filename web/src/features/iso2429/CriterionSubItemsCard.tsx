import { CheckCircle2, Circle, Paperclip, Plus } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { formatSubItemLabel } from "./constants";
import type { EvaluationSummaryDto, EvidenceDto } from "./types";

interface CriterionSubItemsCardProps {
  evaluation: EvaluationSummaryDto;
  items: EvidenceDto[];
  selectedSubCode: string | null;
  canEdit: boolean;
  onSelectSubCode: (code: string | null) => void;
  onAddEvidenceForSub: (subCode: string) => void;
}

export function CriterionSubItemsCard({
  evaluation,
  items,
  selectedSubCode,
  canEdit,
  onSelectSubCode,
  onAddEvidenceForSub,
}: CriterionSubItemsCardProps) {
  if (evaluation.sub_item_defs.length === 0) return null;

  const passedSet = new Set(
    evaluation.sub_items_json.filter((s) => s.passed).map((s) => s.code),
  );
  const countBySub = new Map<string, number>();
  for (const it of items) {
    for (const code of it.sub_item_codes ?? []) {
      countBySub.set(code, (countBySub.get(code) ?? 0) + 1);
    }
  }

  return (
    <div className="space-y-2 rounded-md border border-border bg-muted/20 p-3 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="font-semibold text-foreground">
          Các tiểu mục áp dụng ({evaluation.sub_item_defs.length} tiểu mục)
        </div>
        {selectedSubCode && (
          <Button type="button" size="sm" variant="ghost" onClick={() => onSelectSubCode(null)}>
            Hiện tất cả tiểu mục
          </Button>
        )}
      </div>
      <ul className="space-y-1.5">
        {evaluation.sub_item_defs.map((sub) => {
          const passed = passedSet.has(sub.code);
          const count = countBySub.get(sub.code) ?? 0;
          const active = selectedSubCode === sub.code;
          return (
            <li
              key={sub.code}
              className={`flex flex-wrap items-start justify-between gap-2 rounded-md border px-2.5 py-2 transition-colors ${
                active ? "border-primary bg-primary/5" : "border-border/70 bg-card"
              }`}
            >
              <button
                type="button"
                onClick={() => onSelectSubCode(active ? null : sub.code)}
                className="flex min-w-0 flex-1 items-start gap-2 text-left"
              >
                {passed ? (
                  <CheckCircle2 className="mt-0.5 size-3.5 shrink-0 text-green-700" aria-hidden="true" />
                ) : (
                  <Circle className="mt-0.5 size-3.5 shrink-0 text-muted-foreground/60" aria-hidden="true" />
                )}
                <div className="min-w-0 space-y-1">
                  <div className="leading-snug text-foreground">
                    {formatSubItemLabel(sub.code, sub.title)}
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5">
                    <Badge variant={passed ? "success" : "outline"} className="text-[10px]">
                      {passed ? "Đạt" : "Chưa chấm / Chưa đạt"}
                    </Badge>
                    <Badge variant="secondary" className="gap-1 text-[10px]">
                      <Paperclip className="size-2.5" aria-hidden="true" />
                      {count} minh chứng
                    </Badge>
                  </div>
                </div>
              </button>
              {canEdit && (
                <Button
                  type="button"
                  size="sm"
                  variant="outline"
                  onClick={() => onAddEvidenceForSub(sub.code)}
                >
                  <Plus className="mr-1 size-3" aria-hidden="true" />
                  Gắn minh chứng
                </Button>
              )}
            </li>
          );
        })}
      </ul>
    </div>
  );
}
