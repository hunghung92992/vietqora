import * as React from "react";
import { Loader2, Upload } from "lucide-react";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { uploadEvidenceFileTwoStep } from "@/lib/file-upload";
import { compareCriterionCode, formatCriterionText, formatValidityRange, getSafeExternalUrl } from "./constants";
import { EvidenceCriteriaPicker } from "./EvidenceCriteriaPicker";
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
  defaultSubItemCodes?: string[];
  lockPrimaryCriterion?: boolean;
  allEvaluations: EvaluationSummaryDto[];
  editingItem: EvidenceDto | null;
  busy: boolean;
  onClose: () => void;
  onCreate: (payload: Record<string, unknown>) => Promise<unknown>;
  onUpdate: (id: string, payload: EvidencePatchPayload) => Promise<unknown>;
}

export function EvidenceFormModal({
  open, tenantId, cabinetId, year, defaultChapterNo, defaultCriterionCode, defaultSubItemCodes = [],
  lockPrimaryCriterion = false, allEvaluations, editingItem, busy, onClose, onCreate, onUpdate,
}: EvidenceFormModalProps) {
  const fileRef = React.useRef<HTMLInputElement | null>(null);
  const [mode, setMode] = React.useState<InputMode>("file");
  const [primaryCode, setPrimaryCode] = React.useState(defaultCriterionCode);
  const [scope, setScope] = React.useState<EvidenceScope>("MULTI_YEAR");
  const [validFrom, setValidFrom] = React.useState(String(year));
  const [validUntil, setValidUntil] = React.useState("");
  const [title, setTitle] = React.useState("");
  const [description, setDescription] = React.useState("");
  const [url, setUrl] = React.useState("");
  const [selectedFile, setSelectedFile] = React.useState<File | null>(null);
  const [subItemCodes, setSubItemCodes] = React.useState<string[]>([]);
  const [relatedCodes, setRelatedCodes] = React.useState<string[]>([]);
  const [saving, setSaving] = React.useState(false);
  const [err, setErr] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!open) return;
    setErr(null);
    setSelectedFile(null);
    if (editingItem) {
      setPrimaryCode(editingItem.criterion_code);
      setScope(editingItem.evidence_scope);
      setValidFrom(String(editingItem.valid_from_year));
      setValidUntil(editingItem.valid_until_year ? String(editingItem.valid_until_year) : "");
      setTitle(editingItem.file_name_snapshot);
      const rawUrl = editingItem.live_link_json && typeof editingItem.live_link_json.url === "string" ? editingItem.live_link_json.url : "";
      const legacyNote = editingItem.live_link_json && typeof editingItem.live_link_json.note === "string" ? editingItem.live_link_json.note : "";
      setDescription(editingItem.description || legacyNote);
      setUrl(rawUrl);
      setMode(editingItem.source_kind === "S3" ? "file" : rawUrl ? "link" : "note");
      setSubItemCodes(editingItem.sub_item_codes ?? []);
      setRelatedCodes(editingItem.related_criteria ?? []);
    } else {
      setPrimaryCode(defaultCriterionCode);
      setScope("MULTI_YEAR");
      setValidFrom(String(year));
      setValidUntil("");
      setTitle("");
      setDescription("");
      setUrl("");
      setMode("file");
      setSubItemCodes(defaultSubItemCodes);
      setRelatedCodes([]);
    }
  }, [open, editingItem, defaultCriterionCode, defaultSubItemCodes, year]);

  const sortedEvals = React.useMemo(() => [...allEvaluations].sort((a, b) => compareCriterionCode(a.criterion_code, b.criterion_code)), [allEvaluations]);
  const chapterEvals = React.useMemo(() => sortedEvals.filter((e) => e.chapter_no === defaultChapterNo), [sortedEvals, defaultChapterNo]);
  const currentEval = React.useMemo(() => sortedEvals.find((ev) => ev.criterion_code === primaryCode), [sortedEvals, primaryCode]);

  const toggleSubCode = (code: string) => setSubItemCodes((p) => (p.includes(code) ? p.filter((c) => c !== code) : [...p, code]));
  const toggleRelated = (code: string) => setRelatedCodes((p) => (p.includes(code) ? p.filter((c) => c !== code) : [...p, code]));

  const parsedFrom = Number.parseInt(validFrom.trim(), 10);
  const parsedUntil = validUntil.trim() ? Number.parseInt(validUntil.trim(), 10) : null;
  const validityPreview = Number.isNaN(parsedFrom) ? `${year}+` : formatValidityRange(parsedFrom, scope === "ANNUAL" && !editingItem ? parsedFrom : parsedUntil);

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    const effectiveFrom = scope === "ANNUAL" && !editingItem ? year : parsedFrom;
    if (Number.isNaN(effectiveFrom) || effectiveFrom < 2000 || effectiveFrom > 2100) {
      setErr("Năm bắt đầu hiệu lực phải nằm trong khoảng 2000–2100.");
      return;
    }
    const effectiveUntil = scope === "ANNUAL" && !editingItem ? year : parsedUntil;
    if (effectiveUntil !== null && (Number.isNaN(effectiveUntil) || effectiveUntil < effectiveFrom)) {
      setErr(`Năm hết hiệu lực phải từ ${effectiveFrom} trở lên (hoặc để trống).`);
      return;
    }
    setSaving(true);
    try {
      const cleanDesc = description.trim();
      if (editingItem) {
        if (!title.trim()) throw new Error("Vui lòng nhập tên hồ sơ minh chứng.");
        const payload: EvidencePatchPayload = {
          file_name_snapshot: title.trim(),
          description: cleanDesc,
          sub_item_codes: subItemCodes,
          valid_from_year: effectiveFrom,
          valid_until_year: effectiveUntil,
          related_criteria: relatedCodes,
        };
        if (editingItem.source_kind === "LIVE_LINK") {
          const cleanUrl = url.trim();
          if (cleanUrl && !getSafeExternalUrl(cleanUrl)) {
            throw new Error("Đường dẫn minh chứng phải dùng giao thức HTTPS hợp lệ.");
          }
          payload.live_link_json = {
            ...(cleanUrl ? { url: cleanUrl } : {}),
            ...(cleanDesc ? { note: cleanDesc } : {}),
            fiscal_year: year,
          };
        }
        await onUpdate(editingItem.id, payload);
        onClose();
        return;
      }

      const targetChapter = currentEval?.chapter_no ?? defaultChapterNo;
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
          valid_from_year: effectiveFrom,
          valid_until_year: effectiveUntil,
          source_kind: "S3",
          evidence_file_id: committed.file_id,
          file_name_snapshot: title.trim() || committed.file_name,
          description: cleanDesc,
          sub_item_codes: subItemCodes,
          sha256: committed.sha256,
          related_criteria: relatedCodes,
        });
      } else {
        const cleanUrl = mode === "link" ? url.trim() : "";
        if (mode === "link" && !getSafeExternalUrl(cleanUrl)) throw new Error("Vui lòng nhập đường link HTTPS hợp lệ.");
        if (mode === "note" && !cleanDesc && !title.trim()) throw new Error("Vui lòng nhập tên hoặc nội dung văn bản minh chứng.");
        const snapName = title.trim() || (mode === "link" ? cleanUrl : cleanDesc).slice(0, 120);
        await onCreate({
          cabinet_id: scope === "ANNUAL" ? cabinetId : null,
          criterion_code: primaryCode,
          chapter_no: targetChapter,
          evidence_scope: scope,
          fiscal_year: scope === "ANNUAL" ? year : null,
          valid_from_year: effectiveFrom,
          valid_until_year: effectiveUntil,
          source_kind: "LIVE_LINK",
          live_link_json: {
            ...(cleanUrl ? { url: cleanUrl } : {}),
            ...(cleanDesc ? { note: cleanDesc } : {}),
            fiscal_year: year,
          },
          file_name_snapshot: snapName,
          description: cleanDesc,
          sub_item_codes: subItemCodes,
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
      description="Điền đầy đủ thông tin và bấm Lưu / Thêm minh chứng để tải tệp lên kho lưu trữ."
      footer={
        <div className="flex justify-end gap-2">
          <Button type="button" variant="outline" size="sm" onClick={onClose} disabled={saving || busy}>Hủy</Button>
          <Button type="submit" form="iso2429-ev-form" size="sm" disabled={saving || busy}>
            {saving && <Loader2 className="mr-1 size-3.5 animate-spin" aria-hidden="true" />}
            {editingItem ? "Lưu thay đổi" : "Lưu / Thêm minh chứng"}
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
            <select value={primaryCode} onChange={(e) => { setPrimaryCode(e.target.value); setSubItemCodes([]); }} className="h-8 w-full rounded-md border border-input bg-background px-2">
              {chapterEvals.map((ev) => (
                <option key={ev.criterion_code} value={ev.criterion_code}>{formatCriterionText(ev.criterion_code, ev.title).slice(0, 95)}</option>
              ))}
            </select>
          </label>
        )}
        <div className="grid grid-cols-1 gap-2 sm:grid-cols-3">
          {!editingItem && (
            <label className="space-y-1">
              <span className="font-medium">Chế độ</span>
              <select value={scope} onChange={(e) => { const next = e.target.value as EvidenceScope; setScope(next); if (next === "ANNUAL") { setValidFrom(String(year)); setValidUntil(String(year)); } }} className="h-8 w-full rounded-md border border-input bg-background px-2">
                <option value="MULTI_YEAR">Đa năm (dùng chung)</option>
                <option value="ANNUAL">Theo năm ({year})</option>
              </select>
            </label>
          )}
          <label className="space-y-1">
            <span className="font-medium">Năm bắt đầu hiệu lực</span>
            <input type="number" min={2000} max={2100} value={validFrom} disabled={!editingItem && scope === "ANNUAL"} onChange={(e) => setValidFrom(e.target.value)} className="h-8 w-full rounded-md border border-input bg-background px-2" />
          </label>
          <label className="space-y-1">
            <span className="font-medium">Năm hết hiệu lực (tùy chọn)</span>
            <input type="number" min={parsedFrom || year} max={2100} value={validUntil} disabled={!editingItem && scope === "ANNUAL"} onChange={(e) => setValidUntil(e.target.value)} placeholder={`Để trống → ${parsedFrom || year}+`} className="h-8 w-full rounded-md border border-input bg-background px-2" />
          </label>
        </div>
        <div className="rounded bg-muted/30 px-2.5 py-1.5 text-[11px] text-muted-foreground">
          Hiển thị hiệu lực: <span className="font-medium text-foreground">{validityPreview}</span>
          {!validUntil.trim() && scope === "MULTI_YEAR" && " (có hiệu lực tới khi được thay thế hoặc cập nhật năm hết hạn)"}
        </div>
        <label className="block space-y-1">
          <span className="font-medium">Tên minh chứng</span>
          <input type="text" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="VD: Sổ tay chất lượng PXN phiên bản 2026" className="h-8 w-full rounded-md border border-input bg-background px-2.5" />
        </label>
        <label className="block space-y-1">
          <span className="font-medium">Văn bản diễn giải cho hồ sơ (lưu kèm cả tệp, link và văn bản)</span>
          <textarea rows={3} value={description} onChange={(e) => setDescription(e.target.value)} placeholder="Mô tả nội dung minh chứng, vị trí lưu bản giấy, phạm vi áp dụng (không ghi thông tin cá nhân bệnh nhân)..." className="w-full rounded-md border border-input bg-background p-2" />
        </label>
        {!editingItem && mode === "file" && (
          <div className="space-y-1.5 rounded-md border border-dashed border-border p-3">
            <input ref={fileRef} type="file" accept={ACCEPT_MEDIA} className="hidden" onChange={(e) => setSelectedFile(e.target.files?.[0] ?? null)} />
            <Button type="button" size="sm" variant="outline" onClick={() => fileRef.current?.click()}>
              <Upload className="mr-1 size-3.5" aria-hidden="true" />
              Chọn tệp / Ảnh / Âm thanh / Video
            </Button>
            <div className="text-[11px] text-muted-foreground">
              {selectedFile
                ? `Đã chọn: ${selectedFile.name} (${Math.max(1, Math.round(selectedFile.size / 1024))} KB) — chưa tải lên; chỉ upload S3 khi bấm Lưu / Thêm minh chứng.`
                : "PDF, DOCX, XLSX, CSV, PNG/JPG/WebP, MP3/WAV/OGG/M4A, MP4/WebM (≤ 20 MB)"}
            </div>
          </div>
        )}
        {(mode === "link" || editingItem?.source_kind === "LIVE_LINK") && (
          <label className="block space-y-1">
            <span className="font-medium">Đường link minh chứng (HTTPS)</span>
            <input type="url" value={url} onChange={(e) => setUrl(e.target.value)} placeholder="https://..." className="h-8 w-full rounded-md border border-input bg-background px-2.5" />
          </label>
        )}
        <EvidenceCriteriaPicker
          primaryCode={primaryCode}
          subItemDefs={currentEval?.sub_item_defs ?? []}
          selectedSubCodes={subItemCodes}
          onToggleSubCode={toggleSubCode}
          allEvaluations={sortedEvals}
          relatedCodes={relatedCodes}
          onToggleRelated={toggleRelated}
        />
      </form>
    </RightDrawer>
  );
}
