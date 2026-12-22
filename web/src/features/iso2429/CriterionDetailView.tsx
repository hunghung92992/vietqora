import * as React from "react";
import {
  ArrowLeft, FileText, Globe, Image as ImageIcon, Music, Pencil, Plus, RefreshCw, RotateCcw, Trash2, Video,
} from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import {
  CRITERION_STATUS_LABELS, EVIDENCE_STATUS_LABELS, formatCriterionText, formatValidityRange,
  getSafeExternalUrl, isAudioEvidence, isEvidenceExpired, isImageEvidence, isVideoEvidence,
} from "./constants";
import { CriterionScoreSection } from "./CriterionScoreSection";
import { CriterionSubItemsCard } from "./CriterionSubItemsCard";
import type { CriterionStatusCode, EvaluationSummaryDto, EvidenceDto, SubItemEval } from "./types";

interface CriterionDetailViewProps {
  evaluation: EvaluationSummaryDto;
  items: EvidenceDto[];
  fiscalYear: number;
  canEdit: boolean;
  savingScore: boolean;
  busyEvidence: boolean;
  scoreError: string | null;
  onBack: () => void;
  onAddEvidence: (defaultSubCodes?: string[]) => void;
  onEditEvidence: (item: EvidenceDto) => void;
  onToggleStatus: (item: EvidenceDto, nextStatus: "ACTIVE" | "SUPERSEDED") => Promise<unknown>;
  onDeleteEvidence: (item: EvidenceDto) => Promise<unknown>;
  onPreviewEvidence: (item: EvidenceDto) => void;
  onJumpToCriterion: (code: string) => void;
  onSaveScore: (
    id: string,
    payload: { status: CriterionStatusCode; sub_items_json: SubItemEval[]; comment?: string },
  ) => void;
}

type PendingAction =
  | { kind: "toggle"; item: EvidenceDto; nextStatus: "ACTIVE" | "SUPERSEDED" }
  | { kind: "delete"; item: EvidenceDto };

function MediaIcon({ item }: { item: EvidenceDto }) {
  if (isImageEvidence(item.mime_type, item.file_name_snapshot)) return <ImageIcon className="size-4 shrink-0 text-primary" aria-hidden="true" />;
  if (isAudioEvidence(item.mime_type, item.file_name_snapshot)) return <Music className="size-4 shrink-0 text-primary" aria-hidden="true" />;
  if (isVideoEvidence(item.mime_type, item.file_name_snapshot)) return <Video className="size-4 shrink-0 text-primary" aria-hidden="true" />;
  if (item.live_link_json && getSafeExternalUrl(item.live_link_json.url)) return <Globe className="size-4 shrink-0 text-primary" aria-hidden="true" />;
  return <FileText className="size-4 shrink-0 text-primary" aria-hidden="true" />;
}

export function CriterionDetailView({
  evaluation, items, fiscalYear, canEdit, savingScore, busyEvidence, scoreError, onBack,
  onAddEvidence, onEditEvidence, onToggleStatus, onDeleteEvidence, onPreviewEvidence, onJumpToCriterion, onSaveScore,
}: CriterionDetailViewProps) {
  const [innerTab, setInnerTab] = React.useState<"evidence" | "score">("evidence");
  const [statusFilter, setStatusFilter] = React.useState<"ALL" | "ACTIVE" | "HISTORY">("ALL");
  const [selectedSubCode, setSelectedSubCode] = React.useState<string | null>(null);
  const [pending, setPending] = React.useState<PendingAction | null>(null);

  React.useEffect(() => {
    setSelectedSubCode(null);
  }, [evaluation.criterion_code]);

  const activeCount = items.filter((it) => it.status === "ACTIVE" && !isEvidenceExpired(it, fiscalYear)).length;
  const historyCount = items.length - activeCount;
  const visibleItems = items.filter((it) => {
    if (selectedSubCode && !(it.sub_item_codes ?? []).includes(selectedSubCode)) return false;
    const expired = isEvidenceExpired(it, fiscalYear);
    if (statusFilter === "ACTIVE") return it.status === "ACTIVE" && !expired;
    if (statusFilter === "HISTORY") return it.status !== "ACTIVE" || expired;
    return true;
  });

  const handleConfirm = async () => {
    if (!pending) return;
    if (pending.kind === "toggle") await onToggleStatus(pending.item, pending.nextStatus);
    else await onDeleteEvidence(pending.item);
    setPending(null);
  };

  return (
    <div className="space-y-4">
      <div className="space-y-2 border-b border-border pb-3">
        <div className="flex flex-wrap items-center justify-between gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onBack}>
            <ArrowLeft className="mr-1 size-3.5" aria-hidden="true" />
            Quay lại danh sách
          </Button>
          <div className="flex flex-wrap items-center gap-1.5">
            {evaluation.star_level > 0 && <Badge variant="warning">{evaluation.star_level}*</Badge>}
            <Badge variant={evaluation.status === "D" ? "success" : evaluation.status === "MP" ? "warning" : "outline"}>
              {evaluation.status ? CRITERION_STATUS_LABELS[evaluation.status] : "Chưa chấm"}
            </Badge>
            <Badge variant="secondary" className="tabular-nums">
              {evaluation.score !== null ? evaluation.score.toFixed(1) : "0.0"} / {evaluation.max_score} đ
            </Badge>
          </div>
        </div>
        <h3 className="text-sm font-semibold leading-snug text-foreground">
          {formatCriterionText(evaluation.criterion_code, evaluation.title)}
        </h3>
        <div className="flex flex-wrap items-center justify-between gap-2 pt-1">
          <div className="flex gap-1.5" role="tablist" aria-label="Chi tiết tiêu chí">
            <Button type="button" role="tab" aria-selected={innerTab === "evidence"} size="sm" variant={innerTab === "evidence" ? "default" : "outline"} onClick={() => setInnerTab("evidence")}>
              Hồ sơ &amp; Minh chứng ({items.length})
            </Button>
            <Button type="button" role="tab" aria-selected={innerTab === "score"} size="sm" variant={innerTab === "score" ? "default" : "outline"} onClick={() => setInnerTab("score")}>
              Đánh giá tiêu chí
            </Button>
          </div>
          {canEdit && innerTab === "evidence" && (
            <Button type="button" size="sm" onClick={() => onAddEvidence(selectedSubCode ? [selectedSubCode] : [])}>
              <Plus className="mr-1 size-3.5" aria-hidden="true" />
              Thêm minh chứng
            </Button>
          )}
        </div>
      </div>

      {innerTab === "evidence" ? (
        <div className="space-y-3">
          <CriterionSubItemsCard
            evaluation={evaluation}
            items={items}
            selectedSubCode={selectedSubCode}
            canEdit={canEdit}
            onSelectSubCode={setSelectedSubCode}
            onAddEvidenceForSub={(code) => onAddEvidence([code])}
          />

          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap gap-1.5">
              {([
                ["ALL", `Tất cả (${items.length})`],
                ["ACTIVE", `Đang hiệu lực (${activeCount})`],
                ["HISTORY", `Đã thay thế / Hết hạn (${historyCount})`],
              ] as const).map(([f, label]) => (
                <Button key={f} type="button" size="sm" variant={statusFilter === f ? "secondary" : "ghost"} onClick={() => setStatusFilter(f)}>
                  {label}
                </Button>
              ))}
            </div>
            {!canEdit && <span className="text-[11px] text-muted-foreground">Chế độ chỉ xem — nhấp vào từng mục để mở hồ sơ</span>}
          </div>

          {visibleItems.length === 0 ? (
            <div className="rounded-md border border-dashed border-border p-6 text-center text-xs text-muted-foreground">
              Chưa có hồ sơ minh chứng nào {selectedSubCode ? `gắn với tiểu mục ${selectedSubCode}` : `cho tiêu chí ${evaluation.criterion_code}`}.
            </div>
          ) : (
            <ul className="space-y-2">
              {visibleItems.map((item) => {
                const expired = isEvidenceExpired(item, fiscalYear);
                const related = item.related_criteria ?? [];
                const subCodes = item.sub_item_codes ?? [];
                const canToggleBack = item.status === "SUPERSEDED";
                return (
                  <li key={item.id} className="rounded-md border border-border bg-card p-3 text-xs">
                    <div className="flex flex-wrap items-start justify-between gap-2">
                      <button type="button" onClick={() => onPreviewEvidence(item)} className="flex min-w-0 flex-1 items-start gap-2 text-left hover:text-primary">
                        <MediaIcon item={item} />
                        <div className="min-w-0 space-y-1">
                          <div className="font-medium leading-snug text-foreground underline-offset-2 hover:underline">
                            {item.file_name_snapshot || "Hồ sơ minh chứng chưa đặt tên"}
                          </div>
                          {item.description.trim() && (
                            <p className="line-clamp-2 text-[11px] text-muted-foreground">{item.description}</p>
                          )}
                          <div className="flex flex-wrap items-center gap-1.5">
                            <Badge variant={expired ? "warning" : item.status === "ACTIVE" ? "success" : "secondary"}>
                              {expired ? `Hết hạn (${item.valid_until_year})` : (EVIDENCE_STATUS_LABELS[item.status] ?? item.status)}
                            </Badge>
                            <Badge variant="outline">
                              {item.evidence_scope === "MULTI_YEAR" ? "Đa năm" : `Hằng năm ${item.fiscal_year ?? fiscalYear}`}
                            </Badge>
                            <span className="text-[11px] text-muted-foreground">
                              Hiệu lực: {formatValidityRange(item.valid_from_year, item.valid_until_year)}
                            </span>
                            {subCodes.map((sc) => (
                              <Badge key={sc} variant="secondary" className="text-[10px]">{sc}</Badge>
                            ))}
                          </div>
                        </div>
                      </button>

                      {canEdit && (
                        <div className="flex shrink-0 items-center gap-1">
                          <Button type="button" variant="ghost" size="sm" aria-label="Sửa minh chứng" disabled={busyEvidence} onClick={() => onEditEvidence(item)}>
                            <Pencil className="size-3.5" aria-hidden="true" />
                          </Button>
                          {(item.status === "ACTIVE" || canToggleBack) && (
                            <Button
                              type="button" variant="ghost" size="sm"
                              aria-label={canToggleBack ? "Khôi phục Đang hiệu lực" : "Chuyển sang Đã thay thế"}
                              title={canToggleBack ? "Khôi phục Đang hiệu lực" : "Chuyển sang Đã thay thế"}
                              disabled={busyEvidence}
                              onClick={() => setPending({ kind: "toggle", item, nextStatus: canToggleBack ? "ACTIVE" : "SUPERSEDED" })}
                            >
                              {canToggleBack ? <RotateCcw className="size-3.5 text-primary" aria-hidden="true" /> : <RefreshCw className="size-3.5" aria-hidden="true" />}
                            </Button>
                          )}
                          <Button type="button" variant="ghost" size="sm" aria-label="Xóa minh chứng" disabled={busyEvidence} onClick={() => setPending({ kind: "delete", item })}>
                            <Trash2 className="size-3.5 text-destructive" aria-hidden="true" />
                          </Button>
                        </div>
                      )}
                    </div>

                    {related.length > 0 && (
                      <div className="mt-2 flex flex-wrap items-center gap-1.5 border-t border-border/60 pt-2 text-[11px]">
                        <span className="font-medium text-muted-foreground">Tiêu chí liên quan:</span>
                        {related.map((code) => (
                          <button key={code} type="button" onClick={() => onJumpToCriterion(code)} className="rounded-full border border-primary/30 bg-primary/5 px-2 py-0.5 font-medium text-primary hover:bg-primary/10">
                            {code}
                          </button>
                        ))}
                      </div>
                    )}
                  </li>
                );
              })}
            </ul>
          )}
        </div>
      ) : (
        <CriterionScoreSection evaluation={evaluation} canEdit={canEdit} saving={savingScore} error={scoreError} onSave={onSaveScore} />
      )}

      <ConfirmDialog
        open={Boolean(pending)}
        onClose={() => setPending(null)}
        onConfirm={handleConfirm}
        busy={busyEvidence}
        destructive={pending?.kind === "delete"}
        title={pending?.kind === "delete" ? "Xác nhận xóa minh chứng" : pending?.nextStatus === "SUPERSEDED" ? "Xác nhận chuyển sang Đã thay thế" : "Xác nhận khôi phục Đang hiệu lực"}
        description={
          pending?.kind === "delete"
            ? `Bạn có chắc muốn xóa hồ sơ "${pending.item.file_name_snapshot}" khỏi tiêu chí ${evaluation.criterion_code} không?`
            : pending?.nextStatus === "SUPERSEDED"
              ? `Bạn có muốn chuyển hồ sơ "${pending.item.file_name_snapshot}" từ Đang hiệu lực sang Đã thay thế không?`
              : `Bạn có muốn chuyển hồ sơ "${pending?.item.file_name_snapshot ?? ""}" từ Đã thay thế trở lại Đang hiệu lực không?`
        }
        confirmLabel={pending?.kind === "delete" ? "Xóa minh chứng" : pending?.nextStatus === "SUPERSEDED" ? "Đổi sang Đã thay thế" : "Đổi sang Đang hiệu lực"}
      />
    </div>
  );
}
