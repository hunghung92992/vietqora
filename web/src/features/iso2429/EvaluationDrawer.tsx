import * as React from "react";
import { AlertCircle, Lock } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { CRITERION_STATUS_LABELS } from "./constants";
import type { CriterionStatusCode, EvaluationSummaryDto, SubItemEval } from "./types";

interface EvaluationDrawerProps {
  evaluation: EvaluationSummaryDto | null;
  canEdit: boolean;
  saving: boolean;
  error: string | null;
  onClose: () => void;
  onSave: (
    id: string,
    payload: { status: CriterionStatusCode; sub_items_json: SubItemEval[]; comment?: string },
  ) => void;
}

const STATUS_OPTIONS: readonly CriterionStatusCode[] = ["D", "MP", "K", "KAD"];

export function EvaluationDrawer({
  evaluation,
  canEdit,
  saving,
  error,
  onClose,
  onSave,
}: EvaluationDrawerProps) {
  const [status, setStatus] = React.useState<CriterionStatusCode>("K");
  const [comment, setComment] = React.useState("");
  const [subItems, setSubItems] = React.useState<SubItemEval[]>([]);

  React.useEffect(() => {
    if (!evaluation) return;
    setStatus(evaluation.status ?? "K");
    setComment(evaluation.comment ?? "");
    setSubItems(Array.isArray(evaluation.sub_items_json) ? evaluation.sub_items_json : []);
  }, [evaluation]);

  const toggleSubItem = (code: string) => {
    setSubItems((prev) =>
      prev.map((item) => (item.code === code ? { ...item, passed: !item.passed } : item)),
    );
  };

  const handleSubmit = (e: React.FormEvent) => {
    e.preventDefault();
    if (!evaluation || !canEdit) return;
    onSave(evaluation.id, {
      status,
      sub_items_json: subItems,
      comment: comment.trim() || undefined,
    });
  };

  return (
    <RightDrawer
      open={Boolean(evaluation)}
      onClose={onClose}
      preventClose={saving}
      title={evaluation ? `Tiêu chí ${evaluation.criterion_code}` : "Đánh giá tiêu chí"}
      description={evaluation ? `Chương ${evaluation.chapter_no} · QĐ 2429/QĐ-BYT` : undefined}
      badge={
        evaluation && evaluation.star_level > 0 ? (
          <Badge variant="warning">{evaluation.star_level}* Bắt buộc</Badge>
        ) : undefined
      }
      footer={
        canEdit ? (
          <div className="flex items-center justify-end gap-2">
            <Button type="button" variant="outline" size="sm" onClick={onClose} disabled={saving}>
              Đóng
            </Button>
            <Button type="submit" form="iso2429-eval-form" size="sm" disabled={saving}>
              {saving ? "Đang lưu…" : "Lưu đánh giá"}
            </Button>
          </div>
        ) : (
          <div className="flex items-center justify-end">
            <Button type="button" variant="outline" size="sm" onClick={onClose}>
              Đóng
            </Button>
          </div>
        )
      }
    >
      {evaluation && (
        <form id="iso2429-eval-form" onSubmit={handleSubmit} className="space-y-4">
          {!canEdit && (
            <div className="flex items-start gap-2 rounded-md border border-border bg-muted/40 p-3 text-xs text-muted-foreground">
              <Lock className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
              <span>Chế độ chỉ đọc (Tủ đã khóa, Chế độ Đoàn Kiểm tra hoặc tài khoản không có quyền biên tập chương này).</span>
            </div>
          )}

          {error && (
            <div role="alert" className="flex items-start gap-2 rounded-md border border-destructive/40 bg-destructive/5 p-3 text-xs text-destructive">
              <AlertCircle className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
              <span>{error}</span>
            </div>
          )}

          <fieldset className="space-y-2" disabled={!canEdit || saving}>
            <legend className="text-xs font-medium text-foreground">Mức đánh giá tiêu chí</legend>
            <div className="grid grid-cols-2 gap-2">
              {STATUS_OPTIONS.map((opt) => (
                <label
                  key={opt}
                  className={`flex cursor-pointer items-center gap-2 rounded-md border px-3 py-2 text-xs transition-colors ${
                    status === opt
                      ? "border-primary bg-primary/5 font-medium text-foreground"
                      : "border-border text-muted-foreground hover:bg-muted/30"
                  }`}
                >
                  <input
                    type="radio"
                    name="criterion-status"
                    value={opt}
                    checked={status === opt}
                    onChange={() => setStatus(opt)}
                    className="accent-primary"
                  />
                  <span>{CRITERION_STATUS_LABELS[opt]}</span>
                </label>
              ))}
            </div>
          </fieldset>

          {subItems.length > 0 && (
            <fieldset className="space-y-2" disabled={!canEdit || saving}>
              <legend className="text-xs font-medium text-foreground">
                Tiểu mục (chấm Một phần yêu cầu đạt tối thiểu 50%)
              </legend>
              <div className="space-y-1.5 rounded-md border border-border p-2.5">
                {subItems.map((sub) => (
                  <label key={sub.code} className="flex items-center gap-2 text-xs">
                    <input
                      type="checkbox"
                      checked={sub.passed}
                      onChange={() => toggleSubItem(sub.code)}
                      className="accent-primary"
                    />
                    <span className="font-mono text-foreground">{sub.code}</span>
                  </label>
                ))}
              </div>
            </fieldset>
          )}

          <div className="space-y-1.5">
            <label htmlFor="iso2429-eval-comment" className="block text-xs font-medium text-foreground">
              Nhận xét & ghi chú minh chứng (không nhập thông tin cá nhân bệnh nhân)
            </label>
            <textarea
              id="iso2429-eval-comment"
              rows={4}
              value={comment}
              onChange={(e) => setComment(e.target.value)}
              disabled={!canEdit || saving}
              placeholder="Ghi chú căn cứ đánh giá hoặc hành động khắc phục..."
              className="w-full rounded-md border border-input bg-background px-3 py-2 text-xs text-foreground placeholder:text-muted-foreground focus-visible:outline-none focus-visible:ring-2 focus-visible:ring-ring disabled:opacity-60"
            />
          </div>
        </form>
      )}
    </RightDrawer>
  );
}
