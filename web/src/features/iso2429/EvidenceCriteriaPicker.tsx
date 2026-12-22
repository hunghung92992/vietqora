import * as React from "react";
import { Badge } from "@/components/ui/badge";
import { formatCriterionText, formatSubItemLabel } from "./constants";
import type { EvaluationSummaryDto, SubItemDefDto } from "./types";

interface EvidenceCriteriaPickerProps {
  primaryCode: string;
  subItemDefs: SubItemDefDto[];
  selectedSubCodes: string[];
  onToggleSubCode: (code: string) => void;
  allEvaluations: EvaluationSummaryDto[];
  relatedCodes: string[];
  onToggleRelated: (code: string) => void;
}

export function EvidenceCriteriaPicker({
  primaryCode,
  subItemDefs,
  selectedSubCodes,
  onToggleSubCode,
  allEvaluations,
  relatedCodes,
  onToggleRelated,
}: EvidenceCriteriaPickerProps) {
  const [relSearch, setRelSearch] = React.useState("");

  const filteredRelated = React.useMemo(() => {
    const q = relSearch.trim().toLowerCase();
    return allEvaluations
      .filter((e) => e.criterion_code !== primaryCode)
      .filter((e) => !q || e.criterion_code.toLowerCase().includes(q) || e.title.toLowerCase().includes(q))
      .slice(0, 30);
  }, [allEvaluations, primaryCode, relSearch]);

  return (
    <div className="space-y-3">
      {subItemDefs.length > 0 && (
        <div className="space-y-1.5 rounded-md border border-border p-2.5">
          <div className="font-medium text-foreground">
            Tiểu mục áp dụng của tiêu chí {primaryCode} (tùy chọn)
          </div>
          <p className="text-[11px] text-muted-foreground">
            Chọn tiểu mục a, b, c… tương ứng hoặc bỏ trống nếu hồ sơ dùng chung cho cả tiêu chí.
          </p>
          <div className="max-h-40 space-y-1 overflow-y-auto pt-1">
            {subItemDefs.map((sub) => (
              <label
                key={sub.code}
                className="flex cursor-pointer items-start gap-2 rounded px-1.5 py-1 hover:bg-muted/40"
              >
                <input
                  type="checkbox"
                  checked={selectedSubCodes.includes(sub.code)}
                  onChange={() => onToggleSubCode(sub.code)}
                  className="mt-0.5"
                />
                <span className="leading-snug">{formatSubItemLabel(sub.code, sub.title)}</span>
              </label>
            ))}
          </div>
        </div>
      )}

      <div className="space-y-1.5 rounded-md border border-border p-2.5">
        <div className="font-medium text-foreground">
          Tiêu chí liên quan (1 hồ sơ minh chứng cho nhiều tiêu chí)
        </div>
        {relatedCodes.length > 0 && (
          <div className="flex flex-wrap gap-1">
            {relatedCodes.map((code) => (
              <Badge key={code} variant="secondary" className="cursor-pointer gap-1" onClick={() => onToggleRelated(code)}>
                {code} ×
              </Badge>
            ))}
          </div>
        )}
        <input
          type="text"
          value={relSearch}
          onChange={(e) => setRelSearch(e.target.value)}
          placeholder="Tìm mã hoặc tên tiêu chí liên quan (VD: 1.2, 2.1)..."
          className="h-8 w-full rounded-md border border-input bg-background px-2"
        />
        <div className="max-h-36 space-y-1 overflow-y-auto pt-1">
          {filteredRelated.map((ev) => (
            <label key={ev.criterion_code} className="flex cursor-pointer items-start gap-2 rounded px-1.5 py-1 hover:bg-muted/40">
              <input
                type="checkbox"
                checked={relatedCodes.includes(ev.criterion_code)}
                onChange={() => onToggleRelated(ev.criterion_code)}
                className="mt-0.5"
              />
              <span className="line-clamp-1">{formatCriterionText(ev.criterion_code, ev.title)}</span>
            </label>
          ))}
        </div>
      </div>
    </div>
  );
}
