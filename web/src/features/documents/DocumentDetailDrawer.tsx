import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, CopyPlus, Loader2, Lock, Pencil, Send, ShieldCheck, Sparkles, Trash2 } from "lucide-react";
import { useNavigate } from "react-router-dom";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { RightDrawer } from "@/components/ui/right-drawer";
import { documentsApi } from "./api";
import { DOC_CATEGORY_LABELS, DOC_STATUS_LABELS, formatDateTimeVi, formatIsoDateVi } from "./constants";
import { DocumentControlledCopyBox } from "./DocumentControlledCopyBox";
import type { DocumentListItem, ReindexDocumentResponse } from "./types";

interface DocumentDetailDrawerProps {
  tenantId: string;
  document: DocumentListItem | null;
  canEdit: boolean;
  canViewAck: boolean;
  canAck: boolean;
  canNewVersion: boolean;
  canReindex: boolean;
  reindexing: boolean;
  lastReindex: ReindexDocumentResponse | null;
  busy: boolean;
  onClose: () => void;
  onEdit: (doc: DocumentListItem) => void;
  onCreateNewVersion: (doc: DocumentListItem) => void;
  onSubmit: (id: string) => Promise<unknown>;
  onPublish: (id: string) => Promise<unknown>;
  onObsolete: (id: string) => Promise<unknown>;
  onAck: (id: string) => Promise<unknown>;
  onReindex: (id: string) => Promise<unknown>;
}

type ConfirmAction = "submit" | "publish" | "obsolete";

export function DocumentDetailDrawer({
  tenantId, document, canEdit, canViewAck, canAck, canNewVersion, canReindex, reindexing, lastReindex, busy,
  onClose, onEdit, onCreateNewVersion, onSubmit, onPublish, onObsolete, onAck, onReindex,
}: DocumentDetailDrawerProps) {
  const navigate = useNavigate();
  const [confirmKind, setConfirmKind] = React.useState<ConfirmAction | null>(null);

  const ackListQ = useQuery({
    queryKey: ["documents", tenantId, "acknowledgements", document?.id],
    queryFn: () => documentsApi.acknowledgements(document!.id),
    enabled: Boolean(document && canViewAck),
  });

  const handleConfirm = async () => {
    if (!document || !confirmKind) return;
    if (confirmKind === "submit") await onSubmit(document.id);
    else if (confirmKind === "publish") await onPublish(document.id);
    else await onObsolete(document.id);
    setConfirmKind(null);
  };

  return (
    <>
      <RightDrawer
        open={Boolean(document)}
        onClose={onClose}
        size="lg"
        title={document ? `${document.doc_code} · v${document.version}` : "Chi tiết tài liệu"}
        description={document?.title}
        badge={
          document ? (
            <Badge
              variant={
                document.status === "ACTIVE"
                  ? "success"
                  : document.status === "PENDING"
                    ? "warning"
                    : "secondary"
              }
            >
              {DOC_STATUS_LABELS[document.status]}
            </Badge>
          ) : undefined
        }
        footer={
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div className="flex flex-wrap gap-1.5">
              {document && canAck && (
                <Button type="button" size="sm" variant={document.my_acknowledged_at ? "outline" : "default"} disabled={busy} onClick={() => void onAck(document.id)}>
                  <CheckCircle2 className="mr-1 size-3.5" aria-hidden="true" />
                  {document.my_acknowledged_at ? "Đã xác nhận đọc" : "Xác nhận đã đọc"}
                </Button>
              )}
              {document && canEdit && document.status !== "OBSOLETE" && (
                <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => onEdit(document)}>
                  <Pencil className="mr-1 size-3.5" aria-hidden="true" />
                  Chỉnh sửa
                </Button>
              )}
              {document && canNewVersion && (
                <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => onCreateNewVersion(document)}>
                  <CopyPlus className="mr-1 size-3.5" aria-hidden="true" />
                  Tạo phiên bản mới
                </Button>
              )}
            </div>
            <Button type="button" variant="outline" size="sm" onClick={onClose}>
              Đóng
            </Button>
          </div>
        }
      >
        {document && (
          <div className="space-y-4 text-xs">
            {document.status === "OBSOLETE" && (
              <div className="flex items-start gap-2 rounded-md border border-border bg-muted/40 p-3 text-muted-foreground">
                <Lock className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                <span>Tài liệu đã thu hồi (Obsolete) — bị khóa bất biến, chỉ dùng cho mục đích tra cứu lịch sử kiểm toán.</span>
              </div>
            )}

            {document.status === "ACTIVE" && document.is_review_due && (
              <div className="flex items-start gap-2 rounded-md border border-amber-300 bg-amber-50 p-3 text-amber-900">
                <AlertTriangle className="mt-0.5 size-4 shrink-0" aria-hidden="true" />
                <span>Tài liệu sắp đến hạn rà soát định kỳ ({formatIsoDateVi(document.next_review_date)}). Vui lòng xem xét ban hành phiên bản mới hoặc gia hạn ngày rà soát.</span>
              </div>
            )}

            <div className="grid grid-cols-1 gap-2 rounded-md border border-border bg-card p-3 sm:grid-cols-2">
              <div><span className="text-muted-foreground">Phân loại:</span> <span className="font-medium">{DOC_CATEGORY_LABELS[document.category]}</span></div>
              <div><span className="text-muted-foreground">Ngày hiệu lực:</span> <span className="font-medium">{formatIsoDateVi(document.effective_date)}</span></div>
              <div><span className="text-muted-foreground">Rà soát kế tiếp:</span> <span className="font-medium">{formatIsoDateVi(document.next_review_date)}</span></div>
              <div>
                <span className="text-muted-foreground">Xác nhận đọc của tôi:</span>{" "}
                <span className="font-medium">
                  {document.my_acknowledged_at ? formatDateTimeVi(document.my_acknowledged_at) : "Chưa xác nhận"}
                </span>
              </div>
              <div className="sm:col-span-2 break-all text-[11px] text-muted-foreground">
                SHA-256: <span className="font-mono text-foreground">{document.sha256}</span>
              </div>
            </div>

            {document.iso2429_criteria.length > 0 && (
              <div className="rounded-md border border-border bg-card p-3">
                <div className="mb-1.5 font-medium text-foreground">Liên kết Tiêu chí 2429-BYT</div>
                <div className="flex flex-wrap gap-1.5">
                  {document.iso2429_criteria.map((code) => (
                    <button
                      key={code}
                      type="button"
                      onClick={() => { onClose(); void navigate("/iso-2429"); }}
                      className="rounded-full border border-primary/30 bg-primary/5 px-2 py-0.5 text-[11px] font-medium text-primary hover:bg-primary/10"
                    >
                      Tiêu chí {code}
                    </button>
                  ))}
                </div>
              </div>
            )}

            <DocumentControlledCopyBox tenantId={tenantId} documentId={document.id} active={document.status === "ACTIVE"} />

            {canEdit && document.status !== "OBSOLETE" && (
              <div className="flex flex-wrap items-center gap-2 rounded-md border border-border bg-muted/20 p-3">
                <span className="font-medium text-foreground">Luồng phê duyệt &amp; ban hành:</span>
                {document.status === "DRAFT" && (
                  <Button type="button" size="sm" variant="outline" disabled={busy} onClick={() => setConfirmKind("submit")}>
                    <Send className="mr-1 size-3.5" aria-hidden="true" />
                    Gửi duyệt
                  </Button>
                )}
                {(document.status === "DRAFT" || document.status === "PENDING") && (
                  <Button type="button" size="sm" disabled={busy} onClick={() => setConfirmKind("publish")}>
                    <ShieldCheck className="mr-1 size-3.5" aria-hidden="true" />
                    Ban hành (Active)
                  </Button>
                )}
                {document.status === "ACTIVE" && canReindex && (
                  <Button
                    type="button"
                    size="sm"
                    variant="outline"
                    disabled={busy}
                    data-testid="doc-reindex-ai-btn"
                    onClick={() => void onReindex(document.id)}
                  >
                    {reindexing ? (
                      <Loader2 className="mr-1 size-3.5 animate-spin" aria-hidden="true" />
                    ) : (
                      <Sparkles className="mr-1 size-3.5 text-primary" aria-hidden="true" />
                    )}
                    {reindexing ? "Đang lập chỉ mục AI…" : "Lập chỉ mục AI"}
                  </Button>
                )}
                {document.status === "ACTIVE" && (
                  <Button type="button" size="sm" variant="destructive" disabled={busy} onClick={() => setConfirmKind("obsolete")}>
                    <Trash2 className="mr-1 size-3.5" aria-hidden="true" />
                    Thu hồi (Obsolete)
                  </Button>
                )}
              </div>
            )}

            {canReindex && document.status === "ACTIVE" && lastReindex && (
              <div
                role="status"
                data-testid="doc-reindex-status"
                className="flex flex-wrap items-center gap-2 rounded-md border border-primary/25 bg-primary/5 px-3 py-2 text-[11px] text-primary"
              >
                <Sparkles className="size-3.5 shrink-0" aria-hidden="true" />
                <span>
                  Đã lập chỉ mục AI: <strong>{lastReindex.indexed_chunks} đoạn trích dẫn</strong>
                  {lastReindex.fallback_metadata ? " (siêu dữ liệu SOP)" : " (tệp gốc đã xác minh SHA-256)"} ·{" "}
                  <span className="font-mono">{lastReindex.source_sha256.slice(0, 12)}…</span>
                </span>
              </div>
            )}

            {canViewAck && (
              <div className="space-y-2 rounded-md border border-border bg-card p-3">
                <div className="flex items-center justify-between">
                  <span className="font-semibold text-foreground">Bảng theo dõi xác nhận đã đọc</span>
                  {ackListQ.data && (
                    <Badge variant="secondary">
                      {ackListQ.data.acknowledged_count} / {ackListQ.data.total_active_users} nhân sự
                    </Badge>
                  )}
                </div>
                {ackListQ.isLoading ? (
                  <p className="text-muted-foreground">Đang tải danh sách nhân sự…</p>
                ) : (
                  <div className="max-h-52 overflow-y-auto rounded border border-border/70">
                    <table className="w-full text-left text-[11px]">
                      <thead className="border-b border-border bg-muted/30 text-muted-foreground">
                        <tr>
                          <th className="px-2.5 py-1.5 font-medium">Nhân sự</th>
                          <th className="px-2.5 py-1.5 font-medium">Trạng thái</th>
                        </tr>
                      </thead>
                      <tbody className="divide-y divide-border/60">
                        {(ackListQ.data?.items ?? []).map((u) => (
                          <tr key={u.user_id}>
                            <td className="px-2.5 py-1.5 font-medium text-foreground">
                              {u.full_name} {u.employee_code ? `(${u.employee_code})` : ""}
                            </td>
                            <td className="px-2.5 py-1.5">
                              {u.acknowledged_at ? (
                                <Badge variant="success">{formatDateTimeVi(u.acknowledged_at)}</Badge>
                              ) : (
                                <Badge variant="outline">Chưa đọc</Badge>
                              )}
                            </td>
                          </tr>
                        ))}
                      </tbody>
                    </table>
                  </div>
                )}
              </div>
            )}
          </div>
        )}
      </RightDrawer>

      <ConfirmDialog
        open={Boolean(confirmKind && document)}
        onClose={() => setConfirmKind(null)}
        onConfirm={handleConfirm}
        busy={busy}
        destructive={confirmKind === "obsolete"}
        title={
          confirmKind === "submit"
            ? "Gửi duyệt tài liệu"
            : confirmKind === "publish"
              ? "Xác nhận ban hành tài liệu"
              : "Xác nhận thu hồi (Obsolete)"
        }
        description={
          confirmKind === "submit"
            ? `Chuyển tài liệu ${document?.doc_code ?? ""} (v${document?.version ?? ""}) sang trạng thái Chờ phê duyệt?`
            : confirmKind === "publish"
              ? `Ban hành ${document?.doc_code ?? ""} (v${document?.version ?? ""}) sẽ tự động thu hồi phiên bản cũ (nếu có) và đồng bộ sang Tủ 2429-BYT.`
              : `Thu hồi ${document?.doc_code ?? ""} (v${document?.version ?? ""}) sẽ khóa bất biến tài liệu này và gỡ khỏi danh sách hiệu lực của nhân viên.`
        }
        confirmLabel={
          confirmKind === "submit" ? "Gửi duyệt" : confirmKind === "publish" ? "Ban hành ngay" : "Thu hồi tài liệu"
        }
      />
    </>
  );
}
