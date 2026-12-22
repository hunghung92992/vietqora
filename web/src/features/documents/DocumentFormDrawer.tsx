import * as React from "react";
import { Loader2, Upload } from "lucide-react";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { uploadEvidenceFileTwoStep } from "@/lib/file-upload";
import { DOC_CATEGORIES, DOC_CATEGORY_LABELS, bumpDocumentVersion, parseCriteriaCsv } from "./constants";
import type {
  DocumentCategory,
  DocumentCreatePayload,
  DocumentListItem,
  DocumentUpdatePayload,
} from "./types";

const ACCEPT_DOC_FILES = ".pdf,.docx,.xlsx,.png,.jpg,.jpeg,.webp";

interface DocumentFormDrawerProps {
  open: boolean;
  tenantId: string;
  editingDoc: DocumentListItem | null;
  newVersionFrom: DocumentListItem | null;
  busy: boolean;
  onClose: () => void;
  onCreate: (body: DocumentCreatePayload) => Promise<unknown>;
  onUpdate: (id: string, body: DocumentUpdatePayload) => Promise<unknown>;
}

export function DocumentFormDrawer({
  open,
  tenantId,
  editingDoc,
  newVersionFrom,
  busy,
  onClose,
  onCreate,
  onUpdate,
}: DocumentFormDrawerProps) {
  const fileRef = React.useRef<HTMLInputElement | null>(null);
  const [docCode, setDocCode] = React.useState("");
  const [title, setTitle] = React.useState("");
  const [category, setCategory] = React.useState<DocumentCategory>("SOP");
  const [version, setVersion] = React.useState("1.0");
  const [effectiveDate, setEffectiveDate] = React.useState("");
  const [nextReviewDate, setNextReviewDate] = React.useState("");
  const [criteriaText, setCriteriaText] = React.useState("");
  const [selectedFile, setSelectedFile] = React.useState<File | null>(null);
  const [saving, setSaving] = React.useState(false);
  const [err, setErr] = React.useState<string | null>(null);

  const isEditingActive = editingDoc?.status === "ACTIVE";

  React.useEffect(() => {
    if (!open) return;
    setErr(null);
    setSelectedFile(null);
    if (editingDoc) {
      setDocCode(editingDoc.doc_code);
      setTitle(editingDoc.title);
      setCategory(editingDoc.category);
      setVersion(editingDoc.version);
      setEffectiveDate(editingDoc.effective_date ?? "");
      setNextReviewDate(editingDoc.next_review_date ?? "");
      setCriteriaText(editingDoc.iso2429_criteria.join(", "));
    } else if (newVersionFrom) {
      setDocCode(newVersionFrom.doc_code);
      setTitle(newVersionFrom.title);
      setCategory(newVersionFrom.category);
      setVersion(bumpDocumentVersion(newVersionFrom.version));
      setEffectiveDate("");
      setNextReviewDate("");
      setCriteriaText(newVersionFrom.iso2429_criteria.join(", "));
    } else {
      setDocCode("");
      setTitle("");
      setCategory("SOP");
      setVersion("1.0");
      setEffectiveDate("");
      setNextReviewDate("");
      setCriteriaText("");
    }
  }, [open, editingDoc, newVersionFrom]);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    const criteria = parseCriteriaCsv(criteriaText);
    setSaving(true);
    try {
      if (editingDoc) {
        if (isEditingActive) {
          await onUpdate(editingDoc.id, {
            next_review_date: nextReviewDate || null,
            iso2429_criteria: criteria,
          });
        } else {
          if (!title.trim()) throw new Error("Vui lòng nhập tiêu đề tài liệu.");
          let fileId: string | undefined;
          if (selectedFile) {
            const committed = await uploadEvidenceFileTwoStep({
              ownerModule: "DOCUMENTS",
              ownerId: editingDoc.id,
              file: selectedFile,
            });
            fileId = committed.file_id;
          }
          await onUpdate(editingDoc.id, {
            title: title.trim(),
            effective_date: effectiveDate || null,
            next_review_date: nextReviewDate || null,
            iso2429_criteria: criteria,
            ...(fileId ? { evidence_file_id: fileId } : {}),
          });
        }
        onClose();
        return;
      }

      if (!docCode.trim()) throw new Error("Vui lòng nhập mã tài liệu (VD: XN.QTQL.001).");
      if (!title.trim()) throw new Error("Vui lòng nhập tiêu đề tài liệu.");
      if (!version.trim()) throw new Error("Vui lòng nhập phiên bản (VD: 1.0).");
      if (!selectedFile) throw new Error("Vui lòng chọn tệp PDF, DOCX, XLSX hoặc ảnh cho tài liệu.");

      const committed = await uploadEvidenceFileTwoStep({
        ownerModule: "DOCUMENTS",
        ownerId: tenantId,
        file: selectedFile,
      });

      await onCreate({
        doc_code: docCode.trim(),
        title: title.trim(),
        category,
        version: version.trim(),
        effective_date: effectiveDate || null,
        next_review_date: nextReviewDate || null,
        iso2429_criteria: criteria,
        evidence_file_id: committed.file_id,
      });
      onClose();
    } catch (subErr: unknown) {
      setErr(subErr instanceof Error ? subErr.message : "Lưu tài liệu không thành công.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={
        editingDoc
          ? `Chỉnh sửa ${editingDoc.doc_code} (v${editingDoc.version})`
          : newVersionFrom
            ? `Tạo phiên bản mới cho ${newVersionFrom.doc_code}`
            : "Thêm tài liệu / SOP mới"
      }
      description={
        isEditingActive
          ? "Tài liệu Đang hiệu lực chỉ cho phép cập nhật ngày rà soát kế tiếp và mã tiêu chí 2429-BYT."
          : "Tệp chỉ được tải lên kho lưu trữ sau khi bạn điền đủ thông tin và bấm Lưu tài liệu."
      }
      footer={
        <div className="flex justify-end gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose} disabled={saving || busy}>
            Hủy
          </Button>
          <Button type="submit" form="documents-form" size="sm" disabled={saving || busy}>
            {saving && <Loader2 className="mr-1 size-3.5 animate-spin" aria-hidden="true" />}
            {editingDoc ? "Lưu thay đổi" : "Lưu tài liệu"}
          </Button>
        </div>
      }
    >
      <form id="documents-form" onSubmit={(e) => void handleSubmit(e)} className="space-y-3 text-xs">
        {err && (
          <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/5 p-2.5 text-destructive">
            {err}
          </div>
        )}

        {!editingDoc && (
          <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
            <label className="space-y-1">
              <span className="font-medium">Mã tài liệu *</span>
              <input
                type="text"
                value={docCode}
                readOnly={Boolean(newVersionFrom)}
                onChange={(e) => setDocCode(e.target.value)}
                placeholder="VD: XN.QTQL.001"
                className="h-8 w-full rounded-md border border-input bg-background px-2.5"
              />
            </label>
            <label className="space-y-1">
              <span className="font-medium">Phân loại *</span>
              <select
                value={category}
                disabled={Boolean(newVersionFrom)}
                onChange={(e) => setCategory(e.target.value as DocumentCategory)}
                className="h-8 w-full rounded-md border border-input bg-background px-2"
              >
                {DOC_CATEGORIES.map((cat) => (
                  <option key={cat} value={cat}>
                    {DOC_CATEGORY_LABELS[cat]}
                  </option>
                ))}
              </select>
            </label>
            <label className="space-y-1">
              <span className="font-medium">Phiên bản *</span>
              <input
                type="text"
                value={version}
                onChange={(e) => setVersion(e.target.value)}
                placeholder="VD: 1.0"
                className="h-8 w-full rounded-md border border-input bg-background px-2.5"
              />
            </label>
          </div>
        )}

        {!isEditingActive && (
          <label className="block space-y-1">
            <span className="font-medium">Tên / Tiêu đề tài liệu * (Zero-PII)</span>
            <input
              type="text"
              value={title}
              onChange={(e) => setTitle(e.target.value)}
              placeholder="VD: Quy trình kiểm soát tài liệu và hồ sơ phòng xét nghiệm"
              className="h-8 w-full rounded-md border border-input bg-background px-2.5"
            />
          </label>
        )}

        <div className="grid grid-cols-1 gap-2 sm:grid-cols-2">
          {!isEditingActive && (
            <label className="space-y-1">
              <span className="font-medium">Ngày hiệu lực</span>
              <input
                type="date"
                value={effectiveDate}
                onChange={(e) => setEffectiveDate(e.target.value)}
                className="h-8 w-full rounded-md border border-input bg-background px-2"
              />
            </label>
          )}
          <label className={`space-y-1 ${isEditingActive ? "sm:col-span-2" : ""}`}>
            <span className="font-medium">Ngày rà soát kế tiếp</span>
            <input
              type="date"
              value={nextReviewDate}
              onChange={(e) => setNextReviewDate(e.target.value)}
              className="h-8 w-full rounded-md border border-input bg-background px-2"
            />
          </label>
        </div>

        <label className="block space-y-1">
          <span className="font-medium">Tiêu chí 2429-BYT liên kết (phân cách bởi dấu phẩy)</span>
          <input
            type="text"
            value={criteriaText}
            onChange={(e) => setCriteriaText(e.target.value)}
            placeholder="VD: 1.1, 2.1, 2.3 (tự động đồng bộ sang Tủ 2429 khi ban hành)"
            className="h-8 w-full rounded-md border border-input bg-background px-2.5"
          />
        </label>

        {!isEditingActive && (
          <div className="space-y-1.5 rounded-md border border-dashed border-border p-3">
            <input
              ref={fileRef}
              type="file"
              accept={ACCEPT_DOC_FILES}
              className="hidden"
              onChange={(e) => setSelectedFile(e.target.files?.[0] ?? null)}
            />
            <Button type="button" size="sm" variant="outline" onClick={() => fileRef.current?.click()}>
              <Upload className="mr-1 size-3.5" aria-hidden="true" />
              {editingDoc ? "Thay tệp bản nháp" : "Chọn tệp PDF / DOCX / XLSX *"}
            </Button>
            <div className="text-[11px] text-muted-foreground">
              {selectedFile
                ? `Đã chọn: ${selectedFile.name} (${Math.max(1, Math.round(selectedFile.size / 1024))} KB) — sẽ tải lên khi bấm Lưu tài liệu.`
                : editingDoc
                  ? "Để trống nếu giữ nguyên tệp hiện tại."
                  : "Chấp nhận PDF, DOCX, XLSX, PNG, JPEG, WebP (≤ 20 MB)."}
            </div>
          </div>
        )}
      </form>
    </RightDrawer>
  );
}
