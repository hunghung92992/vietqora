import * as React from "react";
import { ExternalLink, FileText, Globe, Loader2, Music, Video } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { apiClient, ApiError } from "@/lib/api";
import {
  HIV_EVIDENCE_STATUS_LABELS,
  formatValidityRange,
  getEmbeddableUrl,
  getMediaKind,
  getSafeExternalUrl,
  isEvidenceExpiredForYear,
} from "./constants";
import type { HivEvidenceDto } from "./types";

interface HivEvidencePreviewModalProps {
  item: HivEvidenceDto | null;
  fiscalYear: number;
  onClose: () => void;
  onSelectRelatedItem?: (itemCode: string) => void;
}

export function HivEvidencePreviewModal({
  item,
  fiscalYear,
  onClose,
  onSelectRelatedItem,
}: HivEvidencePreviewModalProps) {
  const [url, setUrl] = React.useState<string | null>(null);
  const [pdfBlobUrl, setPdfBlobUrl] = React.useState<string | null>(null);
  const [loading, setLoading] = React.useState(false);
  const [error, setError] = React.useState<string | null>(null);

  React.useEffect(() => {
    let cancelled = false;
    let createdBlob: string | null = null;
    setUrl(null);
    setPdfBlobUrl(null);
    setError(null);
    if (!item?.evidence_file_id) {
      setLoading(false);
      return;
    }
    const kind = getMediaKind(item.file_name_snapshot);
    setLoading(true);
    apiClient
      .getFileDownloadUrl(item.evidence_file_id)
      .then(async (res) => {
        if (cancelled) return;
        setUrl(res.download_url);
        if (kind === "pdf") {
          try {
            const resp = await fetch(res.download_url);
            if (!cancelled && resp.ok) {
              const raw = await resp.blob();
              createdBlob = URL.createObjectURL(new Blob([raw], { type: "application/pdf" }));
              setPdfBlobUrl(createdBlob);
            }
          } catch {
            // Fallback to open link if CORS prevents inline blob fetch
          }
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) setError(err instanceof ApiError ? err.detail : "Không thể tải liên kết xem tệp.");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });
    return () => {
      cancelled = true;
      if (createdBlob) URL.revokeObjectURL(createdBlob);
    };
  }, [item]);

  const kind = item ? getMediaKind(item.file_name_snapshot) : "other";
  const externalUrl = item?.live_link_json ? getSafeExternalUrl(item.live_link_json.url) : null;
  const embedUrl = externalUrl ? getEmbeddableUrl(externalUrl) : null;
  const noteText =
    item?.live_link_json && typeof item.live_link_json.note === "string"
      ? item.live_link_json.note
      : null;
  const expired = item ? isEvidenceExpiredForYear(item, fiscalYear) : false;
  const openHref = url ?? externalUrl;

  return (
    <RightDrawer
      open={Boolean(item)}
      onClose={onClose}
      size="lg"
      title={item?.file_name_snapshot || "Xem hồ sơ minh chứng HIV"}
      description={
        item
          ? `Mục ${item.item_code} · ${item.evidence_scope === "MULTI_YEAR" ? "Đa năm" : "Theo năm"} · Hiệu lực ${formatValidityRange(item.valid_from_year, item.valid_to_year)}`
          : undefined
      }
      footer={
        <div className="flex flex-wrap items-center justify-between gap-2">
          <span className="font-mono text-[11px] text-muted-foreground">
            SHA-256: {item?.sha256.slice(0, 16) ?? "—"}…
          </span>
          <div className="flex items-center gap-2">
            {openHref && (
              <Button asChild size="sm" variant="outline">
                <a href={openHref} target="_blank" rel="noopener noreferrer">
                  <ExternalLink className="size-3.5" aria-hidden="true" /> Mở tab mới
                </a>
              </Button>
            )}
            <Button size="sm" onClick={onClose}>
              Đóng
            </Button>
          </div>
        </div>
      }
    >
      {item && (
        <div className="space-y-4">
          <div className="flex flex-wrap items-center gap-2">
            <Badge variant={item.status === "ACTIVE" ? "success" : "secondary"}>
              {HIV_EVIDENCE_STATUS_LABELS[item.status]}
            </Badge>
            {expired && <Badge variant="warning">Hết hạn cho năm {fiscalYear}</Badge>}
            {item.related_item_codes.map((rc) => (
              <button
                key={rc}
                type="button"
                onClick={() => onSelectRelatedItem?.(rc)}
                className="rounded-md border border-border bg-muted/50 px-2 py-0.5 text-xs font-medium text-foreground hover:border-primary"
              >
                Mục liên quan: {rc}
              </button>
            ))}
          </div>

          {item.description && (
            <div className="rounded-xl border border-border bg-muted/30 p-3 text-sm text-foreground whitespace-pre-wrap">
              {item.description}
            </div>
          )}

          {loading && (
            <div className="flex items-center justify-center gap-2 py-12 text-sm text-muted-foreground">
              <Loader2 className="size-4 animate-spin text-primary" /> Đang tải tệp minh chứng…
            </div>
          )}
          {error && <div className="rounded-lg border border-destructive/40 bg-destructive/5 p-3 text-sm text-destructive">{error}</div>}

          {!loading && url && kind === "image" && (
            <img src={url} alt={item.file_name_snapshot} className="max-h-[65vh] w-full rounded-xl border border-border object-contain bg-muted/20" />
          )}
          {!loading && (pdfBlobUrl || (url && kind === "pdf")) && (
            <iframe
              title={item.file_name_snapshot}
              src={pdfBlobUrl ?? url ?? undefined}
              className="h-[65vh] w-full rounded-xl border border-border bg-white"
            />
          )}
          {!loading && url && kind === "audio" && (
            <div className="rounded-xl border border-border p-4 space-y-2">
              <div className="flex items-center gap-2 text-sm font-medium"><Music className="size-4 text-primary" /> Tệp âm thanh minh chứng</div>
              <audio controls src={url} className="w-full" />
            </div>
          )}
          {!loading && url && kind === "video" && (
            <div className="rounded-xl border border-border p-3 space-y-2">
              <div className="flex items-center gap-2 text-sm font-medium"><Video className="size-4 text-primary" /> Video minh chứng</div>
              <video controls src={url} className="max-h-[60vh] w-full rounded-lg bg-black" />
            </div>
          )}
          {!loading && url && kind === "other" && (
            <div className="flex items-center gap-3 rounded-xl border border-border p-4 text-sm text-muted-foreground">
              <FileText className="size-5 text-primary" />
              <span>Tệp tài liệu văn phòng — bấm &ldquo;Mở tab mới&rdquo; phía dưới để xem hoặc tải về.</span>
            </div>
          )}

          {embedUrl && (
            <iframe
              title={item.file_name_snapshot}
              src={embedUrl}
              className="aspect-video w-full rounded-xl border border-border"
              sandbox="allow-scripts allow-same-origin allow-presentation"
              allowFullScreen
            />
          )}
          {externalUrl && !embedUrl && (
            <div className="flex items-center gap-2 rounded-xl border border-border p-3 text-sm">
              <Globe className="size-4 text-primary shrink-0" />
              <a href={externalUrl} target="_blank" rel="noopener noreferrer" className="truncate text-primary underline">
                {externalUrl}
              </a>
            </div>
          )}
          {noteText && (
            <div className="rounded-xl border border-border bg-card p-3 text-sm whitespace-pre-wrap">{noteText}</div>
          )}
        </div>
      )}
    </RightDrawer>
  );
}
