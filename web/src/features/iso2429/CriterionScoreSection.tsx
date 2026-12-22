import * as React from "react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { CRITERION_STATUS_LABELS, formatSubItemLabel } from "./constants";
import type { CriterionStatusCode, EvaluationSummaryDto, SubItemEval } from "./types";

interface CriterionScoreSectionProps {
  evaluation: EvaluationSummaryDto;
  canEdit: boolean;
  saving: boolean;
  error: string | null;
  onSave: (
    id: string,
    payload: { status: CriterionStatusCode; sub_items_json: SubItemEval[]; comment?: string },
  ) => void;
}

const STATUS_OPTIONS: readonly CriterionStatusCode[] = ["D", "MP", "K", "KAD"];

export function CriterionScoreSection({
  evaluation,
  canEdit,
  saving,
  error,
  onSave,
}: CriterionScoreSectionProps) {
  const [status, setStatus] = React.useState<CriterionStatusCode>(evaluation.status ?? "K");
  const [comment, setComment] = React.useState(evaluation.comment ?? "");
  const [subItems, setSubItems] = React.useState<SubItemEval[]>([]);

  React.useEffect(() => {
    setStatus(evaluation.status ?? "K");
    setComment(evaluation.comment ?? "");
    const existing = new Map(evaluation.sub_items_json.map((s) => [s.code, s.passed]));
    if (evaluation.sub_item_defs.length > 0) {
      setSubItems(
        evaluation.sub_item_defs.map((d) => ({ code: d.code, passed: existing.get(d.code) ?? false })),
      );
    } else {
      setSubItems(evaluation.sub_items_json);
    }
  }, [evaluation]);

  const titleMap = new Map(evaluation.sub_item_defs.map((d) => [d.code, d.title]));

  return (
    <div className="space-y-4 rounded-md border border-border bg-card p-4 text-xs">
      {error && (
        <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/5 p-2.5 text-destructive">
          {error}
        </div>
      )}
      {!canEdit && (
        <div className="rounded-md border border-border bg-muted/30 p-2.5 text-muted-foreground">
          Chế độ chỉ đọc — bạn không có quyền thay đổi đánh giá cho chương này.
        </div>
      )}
      <fieldset className="space-y-2" disabled={!canEdit || saving}>
        <legend className="font-medium text-foreground">Mức đánh giá tiêu chí</legend>
        <div className="grid grid-cols-2 gap-2 sm:grid-cols-4">
          {STATUS_OPTIONS.map((code) => (
            <label
              key={code}
              className={`flex cursor-pointer items-center gap-2 rounded-md border px-2.5 py-2 ${
                status === code ? "border-primary bg-primary/5 font-medium" : "border-border"
              }`}
            >
              <input type="radio" name="criterion-status" value={code} checked={status === code} onChange={() => setStatus(code)} />
              <span>{CRITERION_STATUS_LABELS[code]}</span>
            </label>
          ))}
        </div>
      </fieldset>

      {subItems.length > 0 && (
        <div className="space-y-1.5">
          <div className="font-medium text-foreground">Tiểu mục ({subItems.length})</div>
          <div className="space-y-1">
            {subItems.map((s, idx) => (
              <label key={s.code} className="flex items-start gap-2 rounded border border-border/70 px-2.5 py-1.5">
                <input
                  type="checkbox"
                  checked={s.passed}
                  disabled={!canEdit || saving}
                  className="mt-0.5"
                  onChange={(e) =>
                    setSubItems((prev) =>
                      prev.map((item, i) => (i === idx ? { ...item, passed: e.target.checked } : item)),
                    )
                  }
                />
                <span className="flex flex-wrap items-baseline gap-1.5 leading-snug">
                  <Badge variant="outline" className="px-1.5 py-0 text-[10px]">{s.code}</Badge>
                  <span>{formatSubItemLabel(s.code, titleMap.get(s.code))}</span>
                </span>
              </label>
            ))}
          </div>
        </div>
      )}

      <label className="block space-y-1">
        <span className="font-medium text-foreground">Ghi chú đánh giá (Zero-PII)</span>
        <textarea
          rows={3}
          value={comment}
          disabled={!canEdit || saving}
          onChange={(e) => setComment(e.target.value)}
          placeholder="Nhập nhận xét tự đánh giá (tuyệt đối không ghi tên/CCCD/SĐT bệnh nhân)..."
          className="w-full rounded-md border border-input bg-background p-2"
        />
      </label>

      {canEdit && (
        <div className="flex justify-end">
          <Button
            type="button"
            size="sm"
            disabled={saving}
            onClick={() =>
              onSave(evaluation.id, {
                status,
                sub_items_json: subItems,
                comment: comment.trim() || undefined,
              })
            }
          >
            {saving ? "Đang lưu…" : "Lưu đánh giá"}
          </Button>
        </div>
      )}
    </div>
  );
}
