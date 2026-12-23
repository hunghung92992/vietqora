import * as React from "react";
import { Loader2, Upload } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Textarea } from "@/components/ui/textarea";
import { uploadEvidenceFileTwoStep } from "@/lib/file-upload";
import { compareItemCode, detectClientPii, formatValidityRange, getSafeExternalUrl } from "./constants";
import type { HivEvaluationDto, HivEvidenceDto, HivEvidenceScope } from "./types";

const ACCEPT_MEDIA = ".pdf,.docx,.xlsx,.csv,.png,.jpg,.jpeg,.webp,.mp4,.webm,.mp3,.wav,.ogg,.m4a,.weba";
type InputMode = "file" | "link" | "note";

interface HivEvidenceFormModalProps {
  open: boolean;
  tenantId: string;
  year: number;
  defaultItemCode: string;
  allItems: HivEvaluationDto[];
  editingItem: HivEvidenceDto | null;
  busy: boolean;
  onClose: () => void;
  onCreate: (payload: Record<string, unknown>) => Promise<unknown>;
  onUpdate: (id: string, payload: Record<string, unknown>) => Promise<unknown>;
}

export function HivEvidenceFormModal({
  open, tenantId, year, defaultItemCode, allItems, editingItem, busy, onClose, onCreate, onUpdate,
}: HivEvidenceFormModalProps) {
  const fileRef = React.useRef<HTMLInputElement | null>(null);
  const [mode, setMode] = React.useState<InputMode>("file");
  const [itemCode, setItemCode] = React.useState(defaultItemCode);
  const [relatedCodes, setRelatedCodes] = React.useState<string[]>([]);
  const [scope, setScope] = React.useState<HivEvidenceScope>("MULTI_YEAR");
  const [validFrom, setValidFrom] = React.useState(String(year));
  const [validTo, setValidTo] = React.useState("");
  const [title, setTitle] = React.useState("");
  const [description, setDescription] = React.useState("");
  const [url, setUrl] = React.useState("");
  const [selectedFile, setSelectedFile] = React.useState<File | null>(null);
  const [saving, setSaving] = React.useState(false);
  const [err, setErr] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!open) return;
    setErr(null);
    setSelectedFile(null);
    if (editingItem) {
      setItemCode(editingItem.item_code);
      setRelatedCodes(editingItem.related_item_codes);
      setScope(editingItem.evidence_scope);
      setValidFrom(String(editingItem.valid_from_year));
      setValidTo(editingItem.valid_to_year ? String(editingItem.valid_to_year) : "");
      setTitle(editingItem.file_name_snapshot);
      setDescription(editingItem.description);
      const rawUrl = typeof editingItem.live_link_json?.url === "string" ? editingItem.live_link_json.url : "";
      setUrl(rawUrl);
      setMode(editingItem.source_kind === "EVIDENCE_FILE" ? "file" : rawUrl ? "link" : "note");
    } else {
      const def = allItems.find((i) => i.item_code === defaultItemCode);
      setItemCode(defaultItemCode);
      setRelatedCodes([]);
      setScope(def?.default_scope ?? "MULTI_YEAR");
      setValidFrom(String(year));
      setValidTo("");
      setTitle("");
      setDescription("");
      setUrl("");
      setMode("file");
    }
  }, [open, editingItem, defaultItemCode, allItems, year]);

  const sortedItems = React.useMemo(
    () => [...allItems].sort((a, b) => compareItemCode(a.item_code, b.item_code)),
    [allItems],
  );
  const currentDef = sortedItems.find((i) => i.item_code === itemCode);

  const parsedFrom = Number.parseInt(validFrom.trim(), 10);
  const parsedTo = validTo.trim() ? Number.parseInt(validTo.trim(), 10) : null;
  const previewValidity = Number.isNaN(parsedFrom) ? `${year}+` : formatValidityRange(parsedFrom, parsedTo);

  const toggleRelated = (code: string) =>
    setRelatedCodes((prev) => (prev.includes(code) ? prev.filter((c) => c !== code) : [...prev, code]));

  const handleSubmit = async (e: React.FormEvent) => {
    e.preventDefault();
    setErr(null);
    const vf = Number.isNaN(parsedFrom) ? year : parsedFrom;
    if (vf < 2020 || vf > 2100 || (parsedTo !== null && (parsedTo < vf || parsedTo > 2100))) {
      setErr("Khoảng năm hiệu lực không hợp lệ (2020–2100)."); return;
    }
    const finalTitle = title.trim() || selectedFile?.name || "";
    if (!finalTitle) { setErr("Vui lòng nhập tên hồ sơ minh chứng hoặc chọn tệp."); return; }
    const piiErr = detectClientPii(finalTitle) ?? detectClientPii(description);
    if (piiErr) { setErr(piiErr); return; }
    let linkJson: Record<string, unknown> = {};
    if (mode === "link") {
      const safe = getSafeExternalUrl(url);
      if (!safe) { setErr("Đường link phải dùng giao thức https:// hợp lệ."); return; }
      linkJson = { url: safe };
    } else if (mode === "note") {
      if (!description.trim()) { setErr("Vui lòng nhập nội dung diễn giải cho minh chứng văn bản."); return; }
      linkJson = { note: description.trim() };
    }

    setSaving(true);
    try {
      if (editingItem) {
        await onUpdate(editingItem.id, {
          file_name_snapshot: finalTitle,
          description: description.trim(),
          evidence_scope: scope,
          valid_from_year: vf,
          valid_to_year: parsedTo,
          related_item_codes: relatedCodes.filter((c) => c !== itemCode),
          live_link_json: mode === "file" ? editingItem.live_link_json : linkJson,
        });
      } else {
        let fileId: string | null = null;
        if (mode === "file") {
          if (!selectedFile) {
            setErr("Vui lòng chọn tệp tài liệu, hình ảnh, âm thanh hoặc video.");
            setSaving(false);
            return;
          }
          const drawerNo = currentDef?.drawer_no ?? 1;
          const uploaded = await uploadEvidenceFileTwoStep({
            file: selectedFile,
            ownerModule: "MOD-004",
            ownerId: tenantId,
            slotCode: `CH0${drawerNo}`,
          });
          fileId = uploaded.file_id;
        }
        await onCreate({
          item_code: itemCode,
          related_item_codes: relatedCodes.filter((c) => c !== itemCode),
          evidence_scope: scope,
          valid_from_year: vf,
          valid_to_year: parsedTo,
          source_kind: mode === "file" ? "EVIDENCE_FILE" : "LIVE_LINK",
          evidence_file_id: fileId,
          live_link_json: linkJson,
          file_name_snapshot: finalTitle,
          description: description.trim(),
        });
      }
      onClose();
    } catch (ex: unknown) {
      setErr(ex instanceof Error ? ex.message : "Lưu minh chứng HIV thất bại.");
    } finally {
      setSaving(false);
    }
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={editingItem ? "Chỉnh sửa hồ sơ minh chứng HIV" : "Thêm hồ sơ minh chứng HIV"}
      description="Tệp chỉ tải lên kho S3 sau khi bấm Lưu · Tuyệt đối không nhập dữ liệu định danh người bệnh (Zero-PII)."
    >
      <form onSubmit={handleSubmit} className="space-y-4">
        {err && <div className="rounded-lg border border-destructive/40 bg-destructive/5 p-2.5 text-xs text-destructive">{err}</div>}

        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="hiv-ev-item">Mục hồ sơ chính</Label>
            <select
              id="hiv-ev-item"
              value={itemCode}
              disabled={Boolean(editingItem)}
              onChange={(e) => setItemCode(e.target.value)}
              className="h-9 w-full rounded-md border border-input bg-background px-2.5 text-sm"
            >
              {sortedItems.map((it) => (
                <option key={it.item_code} value={it.item_code}>
                  {it.item_code} — {it.title.slice(0, 64)}
                </option>
              ))}
            </select>
          </div>
          <div className="space-y-1">
            <Label htmlFor="hiv-ev-scope">Chế độ hiệu lực</Label>
            <select
              id="hiv-ev-scope"
              value={scope}
              onChange={(e) => setScope(e.target.value as HivEvidenceScope)}
              className="h-9 w-full rounded-md border border-input bg-background px-2.5 text-sm"
            >
              <option value="MULTI_YEAR">Đa năm (kế thừa sang năm sau)</option>
              <option value="ANNUAL">Theo năm (định kỳ hằng năm)</option>
            </select>
          </div>
        </div>

        <div className="grid gap-3 sm:grid-cols-3">
          <div className="space-y-1">
            <Label htmlFor="hiv-ev-from">Năm bắt đầu hiệu lực</Label>
            <Input id="hiv-ev-from" type="number" min={2020} max={2100} value={validFrom} onChange={(e) => setValidFrom(e.target.value)} />
          </div>
          <div className="space-y-1">
            <Label htmlFor="hiv-ev-to">Năm hết hạn (để trống = {validFrom || year}+)</Label>
            <Input id="hiv-ev-to" type="number" min={2020} max={2100} placeholder="Không giới hạn" value={validTo} onChange={(e) => setValidTo(e.target.value)} />
          </div>
          <div className="flex items-end pb-1.5 text-xs text-muted-foreground">
            Hiển thị: <strong className="ml-1 text-foreground">{previewValidity}</strong>
          </div>
        </div>

        {!editingItem && (
          <div className="flex flex-wrap gap-2">
            {(["file", "link", "note"] as const).map((m) => (
              <Button key={m} type="button" size="sm" variant={mode === m ? "default" : "outline"} onClick={() => setMode(m)}>
                {m === "file" ? "Tải tệp / Ảnh / Audio / Video" : m === "link" ? "Đường link (HTTPS)" : "Văn bản diễn giải"}
              </Button>
            ))}
          </div>
        )}

        {mode === "file" && !editingItem && (
          <div className="rounded-xl border border-dashed border-border p-3.5 space-y-2">
            <input
              ref={fileRef}
              type="file"
              accept={ACCEPT_MEDIA}
              className="hidden"
              onChange={(e) => {
                const f = e.target.files?.[0] ?? null;
                setSelectedFile(f);
                if (f && !title.trim()) setTitle(f.name);
              }}
            />
            <div className="flex items-center justify-between gap-2">
              <span className="text-xs text-muted-foreground">
                {selectedFile ? `Đã chọn: ${selectedFile.name} (${Math.round(selectedFile.size / 1024)} KB)` : "Chưa chọn tệp (PDF, DOCX, XLSX, PNG/JPG, MP3/WAV, MP4/WebM)"}
              </span>
              <Button type="button" size="sm" variant="outline" onClick={() => fileRef.current?.click()}>
                <Upload className="size-3.5" /> Chọn tệp
              </Button>
            </div>
          </div>
        )}

        {mode === "link" && (
          <div className="space-y-1">
            <Label htmlFor="hiv-ev-url">Đường link minh chứng (HTTPS / YouTube / Drive)</Label>
            <Input id="hiv-ev-url" type="url" placeholder="https://..." value={url} onChange={(e) => setUrl(e.target.value)} />
          </div>
        )}

        <div className="space-y-1">
          <Label htmlFor="hiv-ev-title">Tên hồ sơ minh chứng</Label>
          <Input id="hiv-ev-title" placeholder="VD: Giấy chứng nhận đủ điều kiện XN khẳng định HIV 2026" value={title} onChange={(e) => setTitle(e.target.value)} />
        </div>

        <div className="space-y-1">
          <Label htmlFor="hiv-ev-desc">Diễn giải nội dung minh chứng (Zero-PII)</Label>
          <Textarea id="hiv-ev-desc" rows={3} placeholder="Mô tả tóm tắt nội dung hồ sơ, số văn bản, ngày ban hành…" value={description} onChange={(e) => setDescription(e.target.value)} />
        </div>

        <div className="space-y-1.5">
          <Label>Mục hồ sơ liên quan (1 minh chứng dùng chung nhiều mục)</Label>
          <div className="flex max-h-28 flex-wrap gap-1.5 overflow-y-auto rounded-lg border border-border p-2">
            {sortedItems.filter((it) => it.item_code !== itemCode).map((it) => (
              <button
                key={it.item_code}
                type="button"
                onClick={() => toggleRelated(it.item_code)}
                className={`rounded-md border px-2 py-0.5 text-xs ${
                  relatedCodes.includes(it.item_code) ? "border-primary bg-primary text-primary-foreground" : "border-border bg-muted/40 text-foreground"
                }`}
              >
                {it.item_code}
              </button>
            ))}
          </div>
        </div>

        <div className="flex justify-end gap-2 pt-2">
          <Button type="button" variant="outline" onClick={onClose}>Hủy</Button>
          <Button type="submit" disabled={saving || busy}>
            {(saving || busy) && <Loader2 className="size-3.5 animate-spin" />}
            {editingItem ? "Lưu thay đổi" : "Lưu / Thêm minh chứng"}
          </Button>
        </div>
      </form>
    </RightDrawer>
  );
}
