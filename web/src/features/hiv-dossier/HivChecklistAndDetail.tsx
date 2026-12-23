import * as React from "react";
import { ArrowLeft, Eye, FileText, Pencil, Plus, RefreshCw, Trash2 } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import {
  HIV_EVAL_LABELS,
  HIV_EVIDENCE_STATUS_LABELS,
  compareItemCode,
  formatValidityRange,
  isEvidenceExpiredForYear,
} from "./constants";
import type { HivEvalStatus, HivEvaluationDto, HivEvidenceDto } from "./types";

interface HivChecklistAndDetailProps {
  mode: "checklist" | "evidence";
  fiscalYear: number;
  drawerTitle: string;
  drawerLegalRef: string;
  drawerItems: HivEvaluationDto[];
  allItems: HivEvaluationDto[];
  evidences: HivEvidenceDto[];
  selectedItemCode: string | null;
  canEdit: boolean;
  isLocked: boolean;
  busy: boolean;
  onSelectItem: (code: string | null) => void;
  onSaveEval: (itemCode: string, status: HivEvalStatus | null, comment: string) => Promise<unknown>;
  onOpenAddEvidence: (itemCode: string) => void;
  onEditEvidence: (ev: HivEvidenceDto) => void;
  onPreviewEvidence: (ev: HivEvidenceDto) => void;
  onChangeEvidenceStatus: (id: string, nextStatus: "ACTIVE" | "SUPERSEDED" | "ARCHIVED") => Promise<unknown>;
}

export function HivChecklistAndDetail({
  mode,
  fiscalYear,
  drawerTitle,
  drawerLegalRef,
  drawerItems,
  allItems,
  evidences,
  selectedItemCode,
  canEdit,
  isLocked,
  busy,
  onSelectItem,
  onSaveEval,
  onOpenAddEvidence,
  onEditEvidence,
  onPreviewEvidence,
  onChangeEvidenceStatus,
}: HivChecklistAndDetailProps) {
  const [confirmState, setConfirmState] = React.useState<{
    ev: HivEvidenceDto;
    nextStatus: "ACTIVE" | "SUPERSEDED" | "ARCHIVED";
  } | null>(null);
  const [commentDraft, setCommentDraft] = React.useState("");

  const sortedDrawerItems = React.useMemo(
    () => [...drawerItems].sort((a, b) => compareItemCode(a.item_code, b.item_code)),
    [drawerItems],
  );
  const detailItem = React.useMemo(
    () => (selectedItemCode ? allItems.find((i) => i.item_code === selectedItemCode) ?? null : null),
    [allItems, selectedItemCode],
  );

  React.useEffect(() => {
    setCommentDraft(detailItem?.comment ?? "");
  }, [detailItem]);

  const itemEvidences = React.useMemo(() => {
    if (!detailItem) return [];
    return evidences.filter(
      (ev) => ev.item_code === detailItem.item_code || ev.related_item_codes.includes(detailItem.item_code),
    );
  }, [detailItem, evidences]);

  if (detailItem) {
    return (
      <Card>
        <CardHeader className="space-y-2 pb-3">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <Button size="sm" variant="ghost" onClick={() => onSelectItem(null)} className="-ml-2">
              <ArrowLeft className="size-4" /> Quay lại danh sách
            </Button>
            {canEdit && (
              <Button size="sm" onClick={() => onOpenAddEvidence(detailItem.item_code)}>
                <Plus className="size-3.5" /> Thêm minh chứng cho mục {detailItem.item_code}
              </Button>
            )}
          </div>
          <CardTitle className="text-base">
            {detailItem.item_code}. {detailItem.title}
          </CardTitle>
          <div className="flex flex-wrap items-center gap-2 text-xs text-muted-foreground">
            <Badge variant="outline">
              {detailItem.default_scope === "MULTI_YEAR" ? "Minh chứng đa năm" : "Định kỳ hằng năm"}
            </Badge>
            {detailItem.template_hint && <Badge variant="secondary">Biểu mẫu gợi ý: {detailItem.template_hint}</Badge>}
          </div>
        </CardHeader>
        <CardContent className="space-y-5">
          <div className="rounded-xl border border-border bg-muted/20 p-3.5 space-y-2.5">
            <div className="flex flex-wrap items-center justify-between gap-2">
              <span className="text-xs font-semibold text-foreground">Tự đánh giá mục {detailItem.item_code} (Năm {fiscalYear})</span>
              {detailItem.status && (
                <Badge variant={detailItem.status === "D" ? "success" : detailItem.status === "K" ? "destructive" : "secondary"}>
                  {HIV_EVAL_LABELS[detailItem.status]}
                </Badge>
              )}
            </div>
            <div className="flex flex-wrap items-center gap-2">
              {(["D", "K", "KAD"] as const).map((st) => (
                <Button
                  key={st}
                  size="sm"
                  variant={detailItem.status === st ? "default" : "outline"}
                  disabled={!canEdit || isLocked || busy}
                  onClick={() => void onSaveEval(detailItem.item_code, st, commentDraft)}
                >
                  {HIV_EVAL_LABELS[st]}
                </Button>
              ))}
            </div>
            <div className="flex flex-wrap items-center gap-2">
              <Input
                value={commentDraft}
                disabled={!canEdit || isLocked}
                onChange={(e) => setCommentDraft(e.target.value)}
                placeholder="Ghi chú rà soát / kiến nghị khắc phục (Zero-PII)…"
                className="h-8 flex-1 min-w-[200px]"
              />
              {canEdit && !isLocked && (
                <Button size="sm" variant="outline" disabled={busy} onClick={() => void onSaveEval(detailItem.item_code, detailItem.status, commentDraft)}>
                  Lưu ghi chú
                </Button>
              )}
            </div>
          </div>

          <div className="space-y-2.5">
            <h3 className="text-sm font-semibold text-foreground">
              Hồ sơ minh chứng của mục {detailItem.item_code} ({itemEvidences.length})
            </h3>
            {itemEvidences.length === 0 ? (
              <p className="rounded-xl border border-dashed border-border py-6 text-center text-xs text-muted-foreground">
                Chưa có minh chứng nào gắn với mục {detailItem.item_code}.
              </p>
            ) : (
              <div className="space-y-2">
                {itemEvidences.map((ev) => {
                  const expired = isEvidenceExpiredForYear(ev, fiscalYear);
                  const nextToggle = ev.status === "ACTIVE" ? "SUPERSEDED" : "ACTIVE";
                  return (
                    <div key={ev.id} className="flex flex-wrap items-start justify-between gap-3 rounded-xl border border-border bg-card p-3">
                      <button
                        type="button"
                        onClick={() => onPreviewEvidence(ev)}
                        className="min-w-0 flex-1 text-left space-y-1"
                      >
                        <div className="flex flex-wrap items-center gap-1.5">
                          <FileText className="size-4 shrink-0 text-primary" />
                          <span className="text-sm font-medium text-primary hover:underline">{ev.file_name_snapshot}</span>
                          <Badge variant={ev.status === "ACTIVE" ? "success" : "secondary"}>
                            {HIV_EVIDENCE_STATUS_LABELS[ev.status]}
                          </Badge>
                          <Badge variant="outline" className="text-[10px]">
                            {ev.evidence_scope === "MULTI_YEAR" ? "Đa năm" : "Theo năm"} · {formatValidityRange(ev.valid_from_year, ev.valid_to_year)}
                          </Badge>
                          {expired && <Badge variant="warning">Hết hạn ({fiscalYear})</Badge>}
                        </div>
                        {ev.description && <p className="text-xs text-muted-foreground line-clamp-2">{ev.description}</p>}
                        {ev.related_item_codes.length > 0 && (
                          <div className="flex flex-wrap items-center gap-1 pt-0.5 text-[11px] text-muted-foreground">
                            <span>Mục liên quan:</span>
                            {ev.item_code !== detailItem.item_code && <Badge variant="outline" className="text-[10px]">{ev.item_code}</Badge>}
                            {ev.related_item_codes.map((rc) => (
                              <Badge key={rc} variant="outline" className="text-[10px]">{rc}</Badge>
                            ))}
                          </div>
                        )}
                      </button>
                      <div className="flex shrink-0 items-center gap-1">
                        <Button size="sm" variant="ghost" onClick={() => onPreviewEvidence(ev)} title="Xem hồ sơ"><Eye className="size-3.5" /></Button>
                        {canEdit && (
                          <>
                            <Button size="sm" variant="ghost" onClick={() => onEditEvidence(ev)} title="Chỉnh sửa"><Pencil className="size-3.5" /></Button>
                            <Button size="sm" variant="ghost" onClick={() => setConfirmState({ ev, nextStatus: nextToggle })} title={ev.status === "ACTIVE" ? "Đánh dấu Đã thay thế" : "Khôi phục Đang hiệu lực"}><RefreshCw className="size-3.5" /></Button>
                            <Button size="sm" variant="ghost" onClick={() => setConfirmState({ ev, nextStatus: "ARCHIVED" })} title="Ẩn / xóa mềm minh chứng"><Trash2 className="size-3.5 text-destructive" /></Button>
                          </>
                        )}
                      </div>
                    </div>
                  );
                })}
              </div>
            )}
          </div>
        </CardContent>

        <ConfirmDialog
          open={Boolean(confirmState)}
          title={confirmState?.nextStatus === "ARCHIVED" ? "Xác nhận ẩn hồ sơ minh chứng?" : "Xác nhận đổi trạng thái hiệu lực?"}
          description={
            confirmState
              ? confirmState.nextStatus === "ARCHIVED"
                ? `Hồ sơ "${confirmState.ev.file_name_snapshot}" sẽ được chuyển sang lưu trữ ẩn.`
                : `Chuyển "${confirmState.ev.file_name_snapshot}" sang "${HIV_EVIDENCE_STATUS_LABELS[confirmState.nextStatus]}"?`
              : ""
          }
          confirmLabel="Xác nhận thay đổi"
          destructive={confirmState?.nextStatus === "ARCHIVED"}
          busy={busy}
          onClose={() => setConfirmState(null)}
          onConfirm={() => {
            if (confirmState) void onChangeEvidenceStatus(confirmState.ev.id, confirmState.nextStatus).finally(() => setConfirmState(null));
          }}
        />
      </Card>
    );
  }

  return (
    <Card>
      <CardHeader className="flex flex-row flex-wrap items-start justify-between gap-2 pb-3">
        <div>
          <CardTitle className="text-base">{drawerTitle}</CardTitle>
          <p className="text-xs text-muted-foreground">{drawerLegalRef}</p>
        </div>
        {canEdit && sortedDrawerItems[0] && (
          <Button size="sm" onClick={() => onOpenAddEvidence(sortedDrawerItems[0].item_code)}>
            <Plus className="size-3.5" /> Thêm minh chứng
          </Button>
        )}
      </CardHeader>
      <CardContent>
        <div className="divide-y divide-border rounded-xl border border-border">
          {sortedDrawerItems.map((it) => {
            const linked = evidences.filter(
              (ev) => ev.item_code === it.item_code || ev.related_item_codes.includes(it.item_code),
            );
            const activeCount = linked.filter((e) => e.status === "ACTIVE").length;
            const supersededCount = linked.length - activeCount;
            return (
              <button
                key={it.item_code}
                type="button"
                onClick={() => onSelectItem(it.item_code)}
                className="flex w-full items-center justify-between gap-3 px-3.5 py-3 text-left transition hover:bg-muted/40"
              >
                <div className="min-w-0 space-y-1">
                  <div className="text-sm font-medium text-foreground">
                    <span className="mr-1.5 font-mono font-semibold text-primary">{it.item_code}.</span>
                    {it.title}
                  </div>
                  <div className="flex flex-wrap items-center gap-1.5 text-[11px] text-muted-foreground">
                    <span>{it.default_scope === "MULTI_YEAR" ? "Đa năm" : "Theo năm"}</span>
                    {mode === "evidence" && (
                      <span>
                        · {activeCount} hiệu lực{supersededCount > 0 ? `, ${supersededCount} đã thay thế` : ""}
                      </span>
                    )}
                  </div>
                </div>
                <div className="flex shrink-0 items-center gap-2">
                  <Badge variant="outline" className="text-[11px]">
                    {linked.length} hồ sơ
                  </Badge>
                  <Badge variant={it.status === "D" ? "success" : it.status === "K" ? "destructive" : "secondary"}>
                    {it.status ? HIV_EVAL_LABELS[it.status] : "Chưa chấm"}
                  </Badge>
                </div>
              </button>
            );
          })}
        </div>
      </CardContent>
    </Card>
  );
}
