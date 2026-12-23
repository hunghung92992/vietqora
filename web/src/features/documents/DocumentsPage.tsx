import * as React from "react";
import { useQuery } from "@tanstack/react-query";
import { AlertTriangle, CheckCircle2, FileCheck2, Plus, Search } from "lucide-react";
import { AccessDeniedCard } from "@/components/auth/AccessDeniedCard";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent } from "@/components/ui/card";
import { useAuth } from "@/contexts/auth-context";
import { ISO2429_CHAPTERS } from "@/features/iso2429/constants";
import { ApiError } from "@/lib/api";
import { documentsApi } from "./api";
import { DOC_CATEGORIES, DOC_CATEGORY_LABELS, DOC_STATUSES, DOC_STATUS_LABELS, formatIsoDateVi } from "./constants";
import { DocumentDetailDrawer } from "./DocumentDetailDrawer";
import { DocumentFormDrawer } from "./DocumentFormDrawer";
import { canAckDocument, canCreateNewVersion, canEditDocuments, canReindexDocument, canViewAckReport, isDocumentsEnabled } from "./permissions";
import type { DocumentCategory, DocumentListItem, DocumentStatus } from "./types";
import { useDocumentsMutations, type DocumentsNotice } from "./useDocumentsMutations";

export function DocumentsPage() {
  const { me } = useAuth();
  const tenantId = me?.tenant.id ?? "none";
  const enabled = isDocumentsEnabled(me);
  const editor = canEditDocuments(me);

  const [search, setSearch] = React.useState("");
  const [category, setCategory] = React.useState<DocumentCategory | "">("");
  const [status, setStatus] = React.useState<DocumentStatus | "">("");
  const [chapter, setChapter] = React.useState<number | null>(null);
  const [expiringOnly, setExpiringOnly] = React.useState(false);

  const [selectedDocId, setSelectedDocId] = React.useState<string | null>(null);
  const [formOpen, setFormOpen] = React.useState(false);
  const [editingDoc, setEditingDoc] = React.useState<DocumentListItem | null>(null);
  const [newVersionFrom, setNewVersionFrom] = React.useState<DocumentListItem | null>(null);
  const [notice, setNotice] = React.useState<DocumentsNotice | null>(null);

  const docsQ = useQuery({
    queryKey: ["documents", tenantId, { search, category, status, chapter, expiringOnly }],
    queryFn: () =>
      documentsApi.list({
        q: search,
        category,
        status: editor ? status : undefined,
        chapter,
        expiring_soon: expiringOnly,
      }),
    enabled,
  });

  const { createMut, updateMut, submitMut, publishMut, obsoleteMut, ackMut, reindexMut, lastIndexedByDoc, anyBusy } =
    useDocumentsMutations(tenantId, setNotice);

  if (!enabled) {
    return (
      <AccessDeniedCard
        moduleCode="DOCUMENTS"
        requiredPermission="DOCUMENTS"
        reason="Phòng xét nghiệm chưa kích hoạt phân hệ Quản lý Tài liệu, SOP & Biểu mẫu."
      />
    );
  }

  const docs = docsQ.data ?? [];
  const selectedDoc = selectedDocId ? docs.find((d) => d.id === selectedDocId) ?? null : null;
  const activeCount = docs.filter((d) => d.status === "ACTIVE").length;
  const reviewDueCount = docs.filter((d) => d.status === "ACTIVE" && d.is_review_due).length;
  const myAckCount = docs.filter((d) => Boolean(d.my_acknowledged_at)).length;

  return (
    <div className="space-y-4">
      <div className="flex flex-wrap items-center justify-between gap-3">
        <div>
          <h1 className="text-lg font-semibold tracking-tight text-foreground">
            Quản lý Tài liệu, SOP &amp; Biểu mẫu
          </h1>
          <p className="text-xs text-muted-foreground">
            {editor
              ? "Soạn thảo, phê duyệt, ban hành bản sao có kiểm soát và tự động đồng bộ sang Tủ 2429-BYT."
              : "Tra cứu tài liệu đang hiệu lực, mở bản sao có kiểm soát và xác nhận đã đọc."}
          </p>
        </div>
        {editor && (
          <Button
            type="button"
            size="sm"
            onClick={() => {
              setEditingDoc(null);
              setNewVersionFrom(null);
              setFormOpen(true);
            }}
          >
            <Plus className="mr-1 size-3.5" aria-hidden="true" />
            Thêm tài liệu
          </Button>
        )}
      </div>

      {notice && (
        <div
          role={notice.kind === "err" ? "alert" : "status"}
          className={`rounded-md border px-3 py-2 text-xs ${
            notice.kind === "err"
              ? "border-destructive/40 bg-destructive/5 text-destructive"
              : "border-green-200 bg-green-50 text-green-800"
          }`}
        >
          {notice.text}
        </div>
      )}

      <div className="grid grid-cols-2 gap-3 lg:grid-cols-4">
        <Card><CardContent className="p-3"><div className="text-[11px] text-muted-foreground">Tổng tài liệu</div><div className="mt-1 text-lg font-semibold tabular-nums">{docs.length}</div></CardContent></Card>
        <Card><CardContent className="p-3"><div className="text-[11px] text-muted-foreground">Đang hiệu lực</div><div className="mt-1 text-lg font-semibold tabular-nums text-green-700">{activeCount}</div></CardContent></Card>
        <Card><CardContent className="p-3"><div className="text-[11px] text-muted-foreground">Sắp đến hạn rà soát</div><div className="mt-1 text-lg font-semibold tabular-nums text-amber-700">{reviewDueCount}</div></CardContent></Card>
        <Card><CardContent className="p-3"><div className="text-[11px] text-muted-foreground">Đã xác nhận đọc</div><div className="mt-1 text-lg font-semibold tabular-nums text-primary">{myAckCount} / {activeCount}</div></CardContent></Card>
      </div>

      <Card>
        <CardContent className="space-y-3 p-4">
          <div className="flex flex-wrap items-center gap-2">
            <div className="relative min-w-[200px] flex-1">
              <Search className="pointer-events-none absolute left-2.5 top-2 size-4 text-muted-foreground" aria-hidden="true" />
              <input
                type="search"
                aria-label="Tìm mã hoặc tiêu đề tài liệu"
                value={search}
                onChange={(e) => setSearch(e.target.value)}
                placeholder="Tìm theo mã tài liệu hoặc tiêu đề…"
                className="h-8 w-full rounded-md border border-input bg-background pl-8 pr-2.5 text-xs"
              />
            </div>
            <select aria-label="Lọc phân loại" value={category} onChange={(e) => setCategory(e.target.value as DocumentCategory | "")} className="h-8 rounded-md border border-input bg-background px-2 text-xs">
              <option value="">Mọi phân loại</option>
              {DOC_CATEGORIES.map((c) => <option key={c} value={c}>{DOC_CATEGORY_LABELS[c]}</option>)}
            </select>
            <select aria-label="Lọc theo chương 2429" value={chapter ?? ""} onChange={(e) => setChapter(e.target.value ? Number(e.target.value) : null)} className="h-8 rounded-md border border-input bg-background px-2 text-xs">
              <option value="">Mọi chương 2429</option>
              {ISO2429_CHAPTERS.map((ch) => <option key={ch.no} value={ch.no}>Ch.{ch.roman} · {ch.shortTitle}</option>)}
            </select>
            {editor && (
              <select aria-label="Lọc trạng thái" value={status} onChange={(e) => setStatus(e.target.value as DocumentStatus | "")} className="h-8 rounded-md border border-input bg-background px-2 text-xs">
                <option value="">Mọi trạng thái</option>
                {DOC_STATUSES.map((st) => <option key={st} value={st}>{DOC_STATUS_LABELS[st]}</option>)}
              </select>
            )}
            <Button type="button" size="sm" variant={expiringOnly ? "default" : "outline"} onClick={() => setExpiringOnly((v) => !v)}>
              <AlertTriangle className="mr-1 size-3.5" aria-hidden="true" />
              Sắp đến hạn
            </Button>
          </div>

          {docsQ.isLoading ? (
            <p className="py-6 text-center text-xs text-muted-foreground">Đang tải danh sách tài liệu…</p>
          ) : docsQ.error ? (
            <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/5 p-3 text-xs text-destructive">
              {docsQ.error instanceof ApiError ? docsQ.error.detail : "Không tải được danh sách tài liệu."}
            </div>
          ) : docs.length === 0 ? (
            <div className="flex flex-col items-center gap-2 rounded-md border border-dashed border-border py-10 text-xs text-muted-foreground">
              <FileCheck2 className="size-8 text-muted-foreground/60" aria-hidden="true" />
              <span>Chưa có tài liệu nào phù hợp với bộ lọc hiện tại.</span>
            </div>
          ) : (
            <div className="overflow-x-auto rounded-md border border-border">
              <table className="w-full text-left text-xs">
                <thead className="border-b border-border bg-muted/30 text-muted-foreground">
                  <tr>
                    <th scope="col" className="px-3 py-2 font-medium">Mã &amp; Tiêu đề tài liệu</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Phân loại</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Tiêu chí 2429</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Rà soát</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2 font-medium">Trạng thái</th>
                    <th scope="col" className="whitespace-nowrap px-3 py-2 text-right font-medium">Xác nhận đọc</th>
                  </tr>
                </thead>
                <tbody className="divide-y divide-border/60">
                  {docs.map((doc) => (
                    <tr key={doc.id} onClick={() => setSelectedDocId(doc.id)} className="cursor-pointer transition-colors hover:bg-muted/30">
                      <td className="px-3 py-2.5 align-top">
                        <div className="flex flex-wrap items-center gap-1.5 font-medium text-foreground">
                          <span className="font-mono text-primary">{doc.doc_code}</span>
                          <Badge variant="outline" className="text-[10px]">v{doc.version}</Badge>
                        </div>
                        <div className="mt-0.5 text-foreground">{doc.title}</div>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 align-top text-muted-foreground">{DOC_CATEGORY_LABELS[doc.category]}</td>
                      <td className="px-3 py-2.5 align-top">
                        <div className="flex flex-wrap gap-1">
                          {doc.iso2429_criteria.length > 0
                            ? doc.iso2429_criteria.slice(0, 4).map((c) => <Badge key={c} variant="secondary" className="text-[10px]">{c}</Badge>)
                            : <span className="text-muted-foreground">—</span>}
                          {doc.iso2429_criteria.length > 4 && <Badge variant="outline" className="text-[10px]">+{doc.iso2429_criteria.length - 4}</Badge>}
                        </div>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 align-top">
                        <span className={doc.is_review_due && doc.status === "ACTIVE" ? "font-medium text-amber-700" : "text-muted-foreground"}>
                          {formatIsoDateVi(doc.next_review_date)}
                        </span>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 align-top">
                        <Badge variant={doc.status === "ACTIVE" ? "success" : doc.status === "PENDING" ? "warning" : "secondary"}>
                          {DOC_STATUS_LABELS[doc.status]}
                        </Badge>
                      </td>
                      <td className="whitespace-nowrap px-3 py-2.5 text-right align-top">
                        {doc.my_acknowledged_at ? (
                          <span className="inline-flex items-center gap-1 font-medium text-green-700">
                            <CheckCircle2 className="size-3.5" aria-hidden="true" />
                            Đã đọc ({doc.ack_count})
                          </span>
                        ) : (
                          <span className="text-muted-foreground">Chưa đọc ({doc.ack_count})</span>
                        )}
                      </td>
                    </tr>
                  ))}
                </tbody>
              </table>
            </div>
          )}
        </CardContent>
      </Card>

      <DocumentDetailDrawer
        tenantId={tenantId}
        document={selectedDoc}
        canEdit={editor}
        canViewAck={canViewAckReport(me)}
        canAck={selectedDoc ? canAckDocument(me, selectedDoc.status) : false}
        canNewVersion={selectedDoc ? canCreateNewVersion(me, selectedDoc.status) : false}
        canReindex={selectedDoc ? canReindexDocument(me, selectedDoc.status) : false}
        reindexing={reindexMut.isPending}
        lastReindex={selectedDoc ? lastIndexedByDoc[selectedDoc.id] ?? null : null}
        busy={anyBusy}
        onClose={() => setSelectedDocId(null)}
        onEdit={(doc) => { setEditingDoc(doc); setNewVersionFrom(null); setFormOpen(true); }}
        onCreateNewVersion={(doc) => { setEditingDoc(null); setNewVersionFrom(doc); setFormOpen(true); }}
        onSubmit={(id) => submitMut.mutateAsync(id)}
        onPublish={(id) => publishMut.mutateAsync(id)}
        onObsolete={(id) => obsoleteMut.mutateAsync(id)}
        onAck={(id) => ackMut.mutateAsync(id)}
        onReindex={(id) => reindexMut.mutateAsync(id)}
      />

      <DocumentFormDrawer
        open={formOpen}
        tenantId={tenantId}
        editingDoc={editingDoc}
        newVersionFrom={newVersionFrom}
        busy={anyBusy}
        onClose={() => { setFormOpen(false); setEditingDoc(null); setNewVersionFrom(null); }}
        onCreate={(body) => createMut.mutateAsync(body)}
        onUpdate={(id, body) => updateMut.mutateAsync({ id, body })}
      />
    </div>
  );
}
