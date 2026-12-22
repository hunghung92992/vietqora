import * as React from "react";
import { Loader2, Upload } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { uploadEvidenceFileTwoStep } from "@/lib/file-upload";
import { compareCriterionCode, formatCriterionText, getSafeExternalUrl } from "./constants";
import type { EvaluationSummaryDto, EvidenceDto, EvidencePatchPayload, EvidenceScope } from "./types";

const ZERO_SHA = "0000000000000000000000000000000000000000000000000000000000000000";
const ACCEPT_MEDIA = ".pdf,.docx,.xlsx,.csv,.png,.jpg,.jpeg,.webp,.mp4,.webm,.mp3,.wav,.ogg,.m4a,.weba";

type InputMode = "file" | "link" | "note";

interface EvidenceFormModalProps {
  open: boolean;
  tenantId: string;
  cabinetId: string;
  year: number;
  defaultChapterNo: number;
  defaultCriterionCode: string;
  lockPrimaryCriterion?: boolean;
  allEvaluations: EvaluationSummaryDto[];
  editingItem: EvidenceDto | null;
  busy: boolean;
  onClose: () => void;
  onCreate: (payload: Record<string, unknown>) => Promise<unknown>;
  onUpdate: (id: string, payload: EvidencePatchPayload) => Promise<unknown>;
}

export function EvidenceFormModal({
  open, tenantId, cabinetId, year, defaultChapterNo, defaultCriterionCode,
  lockPrimaryCriterion = false, allEvaluations, editingItem, busy, onClose, onCreate, onUpdate,
}: EvidenceFormModalProps) {
  const fileRef = React.useRef<HTMLInputElement | null>(null);
  const [mode, setMode] = React.useState<InputMode>("file");
  const [primaryCode, setPrimaryCode] = React.useState(defaultCriterionCode);
  const [scope, setScope] = React.useState<EvidenceScope>("MULTI_YEAR");
  const [validUntil, setValidUntil] = React.useState("");
  const [title, setTitle] = React.useState("");
  const [url, setUrl] = React.useState("");
  const [note, setNote] = React.useState("");
  const [selectedFile, setSelectedFile] = React.useState<File | null>(null);
  const [relatedCodes, setRelatedCodes] = React.useState<string[]>([]);
  const [relSearch, setRelSearch] = React.useState("");
  const [saving, setSaving] = React.useState(false);
  const [err, setErr] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!open) return;
    setErr(null);
    setSelectedFile(null);
    setRelSearch("");
    if (editingItem) {
      setPrimaryCode(editingItem.criterion_code);
      setScope(editingItem.evidence_scope);
      setValidUntil(editingItem.valid_until_year ? String(editingItem.valid_until_year) : "");
      setTitle(editingItem.file_name_snapshot);
      const rawUrl = editingItem.live_link_json && typeof editingItem.live_link_json.url === "string" ? editingItem.live_link_json.url : "";
      const rawNote = editingItem.live_link_json && typeof editingItem.live_link_json.note === "string" ? editingItem.live_link_json.note : "";
      setUrl(rawUrl);
      setNote(rawNote);
      setMode(editingItem.source_kind === "S3" ? "file" : rawUrl ? "link" : "note");
      setRelatedCodes(editingItem.related_criteria ?? []);
    } else {
      setPrimaryCode(defaultCriterionCode);
      setScope("MULTI_YEAR");
      setValidUntil("");
      setTitle("");
      setUrl("");
      setNote("");
      setMode("file");
      setRelatedCodes([]);
    }
  }, [open, editingItem, defaultCriterionCode]);

  const sortedEvals = React.useMemo(
    () => [...allEvaluations].sort((a, b) => compareCriterionCode(a.criterion_code, b.criterion_code)),
    [allEvaluations],
  );
  const chapterEvals = React.useMemo(
    () => sortedEvals.filter((e) => e.chapter_no === defaultChapterNo),
    [sortedEvals, defaultChapterNo],
  );
  const filteredRelated = React.useMemo(() => {
    const q = relSearch.trim().toLowerCase();
    return sortedEvals
      .filter((e) => e.criterion_code !== primaryCode)
      .filter((e) => !q || e.criterion_code.toLowerCase().includes(q) || e.title.toLowerCase().includes(q))
      .slice(0, 30);
  }, [sortedEvals, primaryCode, relSearch]);

  const toggleRelated = (code: string) =>
    setRelatedCodes((prev) => (prev.includes(code) ? prev.filter((c) => c !== code) : [...prev, code]));

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    const untilNum = validUntil.trim() ? Number.parseInt(validUntil.trim(), 10) : null;
    if (untilNum !== null && (Number.isNaN(untilNum) || untilNum < year)) {
      setErr(`Năm hết hiệu lực phải từ ${year} trở lên.`);
      return;
    }
    setSaving(true);
    try {
      if (editingItem) {
        if (!title.trim()) throw new Error("Vui lòng nhập tên hồ sơ minh chứng.");
        const payload: EvidencePatchPayload = {
          file_name_snapshot: title.trim(),
          valid_until_year: untilNum,
          related_criteria: relatedCodes,
        };
        if (editingItem.source_kind === "LIVE_LINK") {
          const cleanUrl = url.trim();
          if (cleanUrl && !getSafeExternalUrl(cleanUrl)) {
            throw new Error("Đường dẫn minh chứng phải dùng giao thức HTTPS hợp lệ.");
          }
          payload.live_link_json = {
            ...(cleanUrl ? { url: cleanUrl } : {}),
            ...(note.trim() ? { note: note.trim() } : {}),
            fiscal_year: year,
          };
        }
        await onUpdate(editingItem.id, payload);
        onClose();
        return;
      }

      const targetEval = sortedEvals.find((ev) => ev.criterion_code === primaryCode);
      const targetChapter = targetEval?.chapter_no ?? defaultChapterNo;
      if (mode === "file") {
        if (!selectedFile) throw new Error("Vui lòng chọn tệp (PDF, văn bản, ảnh, âm thanh hoặc video).");
        const committed = await uploadEvidenceFileTwoStep({
          ownerModule: "MOD-004",
          ownerId: scope === "ANNUAL" ? cabinetId : tenantId,
          slotCode: `CH${String(targetChapter).padStart(2, "0")}`,
          file: selectedFile,
        });
        await onCreate({
          cabinet_id: scope === "ANNUAL" ? cabinetId : null,
          criterion_code: primaryCode,
          chapter_no: targetChapter,
          evidence_scope: scope,
          fiscal_year: scope === "ANNUAL" ? year : null,
          valid_from_year: year,
          valid_until_year: scope === "ANNUAL" ? year : untilNum,
          source_kind: "S3",
          evidence_file_id: committed.file_id,
          file_name_snapshot: title.trim() || committed.file_name,
          sha256: committed.sha256,
          related_criteria: relatedCodes,
        });
      } else {
        const cleanUrl = mode === "link" ? url.trim() : "";
        if (mode === "link" && !getSafeExternalUrl(cleanUrl)) {
          throw new Error("Vui lòng nhập đường link HTTPS hợp lệ.");
        }
        if (mode === "note" && !note.trim()) {
          throw new Error("Vui lòng nhập nội dung văn bản minh chứng.");
        }
        const snapName = title.trim() || (mode === "link" ? cleanUrl : note.trim()).slice(0, 120);
        await onCreate({
          cabinet_id: scope === "ANNUAL" ? cabinetId : null,
          criterion_code: primaryCode,
          chapter_no: targetChapter,
          evidence_scope: scope,
          fiscal_year: scope === "ANNUAL" ? year : null,
          valid_from_year: year,
          valid_until_year: scope === "ANNUAL" ? year : untilNum,
          source_kind: "LIVE_LINK",
          live_link_json: {
            ...(cleanUrl ? { url: cleanUrl } : {}),
            ...(note.trim() ? { note: note.trim() } : {}),
            fiscal_year: year,
          },
          file_name_snapshot: snapName,
          sha256: ZERO_SHA,
          related_criteria: relatedCodes,
        });
      }
      onClose();
    } catch (subErr: unknown) {
      setErr(subErr instanceof Error ? subErr.message : "Không thể lưu minh chứng.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={editingItem ? `Sửa minh chứng · Tiêu chí ${editingItem.criterion_code}` : "Thêm hồ sơ minh chứng"}
      description="Hỗ trợ tệp (PDF/Word/Excel/CSV), hình ảnh, âm thanh, video, văn bản và đường link HTTPS."
      footer={
        <div className="flex justify-end gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose} disabled={saving || busy}>Hủy</Button>
          <Button type="submit" form="iso2429-ev-form" size="sm" disabled={saving || busy}>
            {saving && <Loader2 className="mr-1 size-3.5 animate-spin" aria-hidden="true" />}
            {editingItem ? "Lưu thay đổi" : "Lưu minh chứng"}
          </Button>
        </div>
      }
    >
      <form id="iso2429-ev-form" onSubmit={(e) => void handleSubmit(e)} className="space-y-3 text-xs">
        {err && <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/5 p-2.5 text-destructive">{err}</div>}
        {!editingItem && (
          <div className="flex flex-wrap gap-1.5">
            {([["file", "Tệp / Ảnh / Audio / Video"], ["link", "Đường link"], ["note", "Văn bản"]] as const).map(([m, label]) => (
              <Button key={m} type="button" size="sm" variant={mode === m ? "default" : "outline"} onClick={() => setMode(m)}>{label}</Button>
            ))}
          </div>
        )}
        {!editingItem && !lockPrimaryCriterion && (
          <label className="block space-y-1">
            <span className="font-medium">Tiêu chí chính</span>
            <select value={primaryCode} onChange={(e) => setPrimaryCode(e.target.value)} className="h-8 w-full rounded-md border border-input bg-background px-2">
              {chapterEvals.map((ev) => (
                <option key={ev.criterion_code} value={ev.criterion_code}>{formatCriterionText(ev.criterion_code, ev.title).slice(0, 95)}</option>
              ))}
            </select>
          </label>
        )}
        <div className="grid grid-cols-2 gap-2">
          {!editingItem && (
            <label className="space-y-1">
              <span className="font-medium">Phạm vi</span>
              <select value={scope} onChange={(e) => setScope(e.target.value as EvidenceScope)} className="h-8 w-full rounded-md border border-input bg-background px-2">
                <option value="MULTI_YEAR">Đa năm (dùng chung)</option>
                <option value="ANNUAL">Hằng năm ({year})</option>
              </select>
            </label>
          )}
          <label className={`space-y-1 ${editingItem ? "col-span-2" : ""}`}>
            <span className="font-medium">Hết hiệu lực (năm, để trống nếu vô thời hạn)</span>
            <input type="number" min={editingItem?.valid_from_year ?? year} max={2099} value={validUntil} onChange={(e) => setValidUntil(e.target.value)} className="h-8 w-full rounded-md border border-input bg-background px-2" />
          </label>
        </div>
        <label className="block space-y-1">
          <span className="font-medium">Tên / Tiêu đề minh chứng</span>
          <input type="text" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="VD: Quyết định thành lập PXN số 12/QĐ-BV" className="h-8 w-full rounded-md border border-input bg-background px-2.5" />
        </label>
        {!editingItem && mode === "file" && (
          <div className="space-y-1.5 rounded-md border border-dashed border-border p-3">
            <input ref={fileRef} type="file" accept={ACCEPT_MEDIA} className="hidden" onChange={(e) => setSelectedFile(e.target.files?.[0] ?? null)} />
            <Button type="button" size="sm" variant="outline" onClick={() => fileRef.current?.click()}>
              <Upload className="mr-1 size-3.5" aria-hidden="true" />
              Chọn tệp / Ảnh / Âm thanh / Video
            </Button>
            <div className="text-[11px] text-muted-foreground">
              {selectedFile ? `Đã chọn: ${selectedFile.name}` : "PDF, DOCX, XLSX, CSV, PNG/JPG/WebP, MP3/WAV/OGG/M4A, MP4/WebM (≤ 20 MB)"}
            </div>
          </div>
        )}
        {(mode === "link" || editingItem?.source_kind === "LIVE_LINK") && (
          <label className="block space-y-1">
            <span className="font-medium">Đường link minh chứng (HTTPS)</span>
            <input type="url" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://..." className="h-8 w-full rounded-md border border-input bg-background px-2.5" />
          </label>
        )}
        {(mode !== "file" || editingItem?.source_kind === "LIVE_LINK") && (
          <label className="block space-y-1">
            <span className="font-medium">Nội dung văn bản / mô tả</span>
            <textarea rows={3} value={note} onChange={(e) => setNote(e.target.value)} placeholder="Nhập nội dung minh chứng (không chứa thông tin cá nhân bệnh nhân)..." className="w-full rounded-md border border-input bg-background p-2" />
          </label>
        )}
        <div className="space-y-1.5 rounded-md border border-border p-2.5">
          <div className="font-medium text-foreground">Tiêu chí liên quan (1 nội dung dùng cho nhiều tiêu chí)</div>
          {relatedCodes.length > 0 && (
            <div className="flex flex-wrap gap-1">
              {relatedCodes.map((code) => (
                <Badge key={code} variant="secondary" className="cursor-pointer gap-1" onClick={() => toggleRelated(code)}>{code} ×</Badge>
              ))}
            </div>
          )}
          <input type="text" value={relSearch} onChange={(e) => setRelSearch(e.target.value)} placeholder="Tìm mã hoặc tên tiêu chí liên quan (VD: 1.2, 2.1)..." className="h-8 w-full rounded-md border border-input bg-background px-2" />
          <div className="max-h-36 space-y-1 overflow-y-auto pt-1">
            {filteredRelated.map((ev) => (
              <label key={ev.criterion_code} className="flex cursor-pointer items-start gap-2 rounded px-1.5 py-1 hover:bg-muted/40">
                <input type="checkbox" checked={relatedCodes.includes(ev.criterion_code)} onChange={() => toggleRelated(ev.criterion_code)} className="mt-0.5" />
                <span className="line-clamp-1">{formatCriterionText(ev.criterion_code, ev.title)}</span>
              </label>
            ))}
          </div>
        </div>
      </form>
    </RightDrawer>
  );
}
