import * as React from "react";
import { ExternalLink, FileText, Globe, Loader2, Music, Video } from "lucide-react";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { apiClient, ApiError } from "@/lib/api";
import {
  EVIDENCE_STATUS_LABELS, formatValidityRange, getEmbeddableLinkUrl, getSafeExternalUrl,
  isAudioEvidence, isEvidenceExpired, isImageEvidence, isPdfEvidence, isVideoEvidence,
} from "./constants";
import type { EvidenceDto } from "./types";

interface EvidencePreviewModalProps {
  item: EvidenceDto | null;
  fiscalYear: number;
  onClose: () => void;
  onSelectRelatedCriterion?: (code: string) => void;
}

export function EvidencePreviewModal({
  item,
  fiscalYear,
  onClose,
  onSelectRelatedCriterion,
}: EvidencePreviewModalProps) {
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

    const fileId = item.evidence_file_id;
    const isPdf = isPdfEvidence(item.mime_type, item.file_name_snapshot);
    setLoading(true);

    apiClient
      .getFileDownloadUrl(fileId)
      .then(async (res) => {
        if (cancelled) return;
        setUrl(res.download_url);
        if (isPdf) {
          try {
            const resp = await fetch(res.download_url);
            if (!cancelled && resp.ok) {
              const raw = await resp.blob();
              const pdfBlob = new Blob([raw], { type: "application/pdf" });
              createdBlob = URL.createObjectURL(pdfBlob);
              setPdfBlobUrl(createdBlob);
            }
          } catch {
            // Fallback to external link if inline PDF fetch is blocked by CORS
          }
        }
      })
      .catch((err: unknown) => {
        if (cancelled) return;
        setError(err instanceof ApiError ? err.detail : "Không thể tải liên kết xem tệp.");
      })
      .finally(() => {
        if (!cancelled) setLoading(false);
      });

    return () => {
      cancelled = true;
      if (createdBlob) URL.revokeObjectURL(createdBlob);
    };
  }, [item]);

  const isImg = item ? isImageEvidence(item.mime_type, item.file_name_snapshot) : false;
  const isPdf = item ? isPdfEvidence(item.mime_type, item.file_name_snapshot) : false;
  const isAudio = item ? isAudioEvidence(item.mime_type, item.file_name_snapshot) : false;
  const isVideo = item ? isVideoEvidence(item.mime_type, item.file_name_snapshot) : false;
  const noteText =
    item?.live_link_json && typeof item.live_link_json.note === "string"
      ? item.live_link_json.note
      : null;
  const externalUrl = item?.live_link_json ? getSafeExternalUrl(item.live_link_json.url) : null;
  const embedUrl = externalUrl ? getEmbeddableLinkUrl(externalUrl) : null;
  const expired = item ? isEvidenceExpired(item, fiscalYear) : false;
  const related = item?.related_criteria ?? [];
  const openHref = url ?? externalUrl;

  return (
    <RightDrawer
      open={Boolean(item)}
      onClose={onClose}
      size="lg"
      title={item?.file_name_snapshot || "Xem hồ sơ minh chứng"}
      description={
        item
          ? `Tiêu chí ${item.criterion_code} · Chương ${item.chapter_no} · ${
              item.evidence_scope === "MULTI_YEAR"
                ? "Đa năm"
                : `Năm ${item.fiscal_year ?? item.valid_from_year}`
            }`
          : undefined
      }
      badge={
        item ? (
          <Badge variant={expired ? "warning" : item.status === "ACTIVE" ? "success" : "secondary"}>
            {expired ? `Hết hạn (${item.valid_until_year})` : (EVIDENCE_STATUS_LABELS[item.status] ?? item.status)}
          </Badge>
        ) : undefined
      }
      footer={
        <div className="flex items-center justify-between gap-2">
          {openHref ? (
            <a
              href={openHref}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex h-8 items-center gap-1.5 rounded-md border border-input bg-background px-3 text-xs font-medium text-foreground hover:bg-accent"
            >
              <ExternalLink className="size-3.5" aria-hidden="true" />
              {url ? "Mở / Tải tệp gốc" : "Mở đường link"}
            </a>
          ) : (
            <span />
          )}
          <Button type="button" variant="outline" size="sm" onClick={onClose}>
            Đóng
          </Button>
        </div>
      }
    >
      {item && (
        <div className="space-y-4">
          {loading && (
            <div className="flex items-center gap-2 py-8 text-xs text-muted-foreground">
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
              <span>Đang tải hồ sơ minh chứng…</span>
            </div>
          )}

          {error && (
            <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/5 p-3 text-xs text-destructive">
              {error}
            </div>
          )}

          {!loading && url && isImg && (
            <div className="overflow-hidden rounded-md border border-border bg-muted/20 p-2 text-center">
              <img
                src={url}
                alt={item.file_name_snapshot || `Minh chứng tiêu chí ${item.criterion_code}`}
                className="mx-auto max-h-[65vh] w-auto rounded object-contain"
              />
            </div>
          )}

          {!loading && isPdf && (pdfBlobUrl || url) && (
            <iframe
              title={item.file_name_snapshot || "Tài liệu PDF"}
              src={pdfBlobUrl ?? url ?? undefined}
              className="h-[65vh] w-full rounded-md border border-border bg-background"
            />
          )}

          {!loading && url && isAudio && (
            <div className="space-y-3 rounded-md border border-border bg-muted/20 p-4">
              <div className="flex items-center gap-2 text-xs font-medium text-foreground">
                <Music className="size-4 text-primary" aria-hidden="true" />
                <span>Trình phát âm thanh minh chứng</span>
              </div>
              <audio controls src={url} className="w-full" />
            </div>
          )}

          {!loading && url && isVideo && (
            <div className="space-y-2 rounded-md border border-border bg-muted/20 p-2">
              <div className="flex items-center gap-1.5 px-1 text-xs font-medium text-foreground">
                <Video className="size-4 text-primary" aria-hidden="true" />
                <span>Video minh chứng</span>
              </div>
              <video controls playsInline src={url} className="max-h-[65vh] w-full rounded bg-black" />
            </div>
          )}

          {!loading && url && !isImg && !isPdf && !isAudio && !isVideo && (
            <div className="flex flex-col items-center justify-center gap-3 rounded-md border border-border bg-muted/20 p-6 text-center">
              <FileText className="size-10 text-primary" aria-hidden="true" />
              <div className="text-sm font-medium text-foreground">{item.file_name_snapshot}</div>
              <p className="text-xs text-muted-foreground">
                Định dạng tệp ({item.mime_type ?? "tài liệu"}) sẵn sàng mở hoặc tải xuống để xem đầy đủ.
              </p>
              <a
                href={url}
                target="_blank"
                rel="noopener noreferrer"
                className="inline-flex h-8 items-center gap-1.5 rounded-md bg-primary px-3 text-xs font-medium text-primary-foreground hover:opacity-90"
              >
                <ExternalLink className="size-3.5" aria-hidden="true" />
                Mở tệp ngay
              </a>
            </div>
          )}

          {!item.evidence_file_id && externalUrl && (
            <div className="space-y-3 rounded-md border border-border bg-muted/20 p-4 text-xs">
              <div className="flex items-center gap-2 font-medium text-foreground">
                <Globe className="size-4 text-primary" aria-hidden="true" />
                <span>Đường link minh chứng</span>
              </div>
              {embedUrl && (
                <iframe
                  title={item.file_name_snapshot || "Nội dung nhúng minh chứng"}
                  src={embedUrl}
                  allow="fullscreen"
                  sandbox="allow-scripts allow-same-origin allow-presentation"
                  className="aspect-video w-full rounded-md border border-border bg-black"
                />
              )}
              <a
                href={externalUrl}
                target="_blank"
                rel="noopener noreferrer"
                className="block break-all text-primary underline underline-offset-2"
              >
                {externalUrl}
              </a>
            </div>
          )}

          {item.description.trim() && (
            <div className="space-y-1.5 rounded-md border border-border bg-muted/20 p-3.5 text-xs">
              <div className="font-medium text-foreground">Nội dung diễn giải hồ sơ</div>
              <p className="whitespace-pre-wrap text-foreground">{item.description}</p>
            </div>
          )}

          {!item.evidence_file_id && (noteText || (!externalUrl && !item.description.trim())) && (
            <div className="space-y-2 rounded-md border border-border bg-muted/20 p-4 text-xs">
              <div className="font-medium text-foreground">Nội dung văn bản / ghi chú minh chứng</div>
              <p className="whitespace-pre-wrap text-foreground">
                {noteText || item.file_name_snapshot || "Không có nội dung chi tiết."}
              </p>
            </div>
          )}

          {(item.sub_item_codes?.length ?? 0) > 0 && (
            <div className="rounded-md border border-border bg-card p-3 text-xs">
              <div className="mb-1.5 font-medium text-foreground">Tiểu mục áp dụng</div>
              <div className="flex flex-wrap gap-1.5">
                {item.sub_item_codes.map((code) => (
                  <Badge key={code} variant="secondary">{code}</Badge>
                ))}
              </div>
            </div>
          )}

          {related.length > 0 && (
            <div className="rounded-md border border-border bg-card p-3 text-xs">
              <div className="mb-1.5 font-medium text-foreground">Tiêu chí liên quan</div>
              <div className="flex flex-wrap gap-1.5">
                {related.map((code) => (
                  <button
                    key={code}
                    type="button"
                    onClick={() => {
                      onClose();
                      onSelectRelatedCriterion?.(code);
                    }}
                    className="rounded-full border border-primary/30 bg-primary/5 px-2 py-0.5 text-[11px] font-medium text-primary hover:bg-primary/10"
                  >
                    Tiêu chí {code}
                  </button>
                ))}
              </div>
            </div>
          )}

          <div className="space-y-1 rounded-md border border-border/70 bg-card p-3 text-[11px] text-muted-foreground">
            <div>Nguồn: <span className="font-medium text-foreground">{item.source_kind}</span></div>
            <div>Hiệu lực: <span className="font-medium text-foreground">{formatValidityRange(item.valid_from_year, item.valid_until_year)}</span></div>
            {item.sha256 && !item.sha256.startsWith("00000000") && (
              <div className="break-all">SHA-256: <span className="font-mono">{item.sha256}</span></div>
            )}
          </div>
        </div>
      )}
    </RightDrawer>
  );
}
