import * as React from "react";
import { ExternalLink, FileCheck2, Loader2, ShieldCheck } from "lucide-react";
import { useQuery } from "@tanstack/react-query";
import { apiClient, ApiError } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { documentsApi } from "./api";

interface DocumentControlledCopyBoxProps {
  tenantId: string;
  documentId: string;
  active: boolean;
}

export function DocumentControlledCopyBox({
  tenantId,
  documentId,
  active,
}: DocumentControlledCopyBoxProps) {
  const [viewerOpen, setViewerOpen] = React.useState(false);
  const [downloadUrl, setDownloadUrl] = React.useState<string | null>(null);
  const [pdfBlobUrl, setPdfBlobUrl] = React.useState<string | null>(null);
  const [loadingFile, setLoadingFile] = React.useState(false);
  const [fileErr, setFileErr] = React.useState<string | null>(null);

  const copyQ = useQuery({
    queryKey: ["documents", tenantId, "controlled-copy", documentId],
    queryFn: () => documentsApi.controlledCopy(documentId),
    enabled: active,
  });

  React.useEffect(() => {
    setViewerOpen(false);
    setDownloadUrl(null);
    setFileErr(null);
    setPdfBlobUrl((prev) => {
      if (prev) URL.revokeObjectURL(prev);
      return null;
    });
  }, [documentId]);

  React.useEffect(() => {
    return () => {
      if (pdfBlobUrl) URL.revokeObjectURL(pdfBlobUrl);
    };
  }, [pdfBlobUrl]);

  if (!active) return null;

  const copy = copyQ.data;
  const openControlledFile = async () => {
    if (!copy) return;
    setFileErr(null);
    setLoadingFile(true);
    try {
      let url = copy.download_url ?? null;
      if (!url && copy.evidence_file_id) {
        const res = await apiClient.getFileDownloadUrl(copy.evidence_file_id);
        url = res.download_url;
      }
      if (!url) {
        throw new Error("Tài liệu này chưa gắn tệp điện tử để tải xuống.");
      }
      setDownloadUrl(url);
      setViewerOpen(true);
      try {
        const resp = await fetch(url);
        const ct = resp.headers.get("content-type") ?? "";
        if (resp.ok && (ct.includes("pdf") || url.toLowerCase().includes(".pdf"))) {
          const blob = new Blob([await resp.blob()], { type: "application/pdf" });
          const nextBlob = URL.createObjectURL(blob);
          setPdfBlobUrl((prev) => {
            if (prev) URL.revokeObjectURL(prev);
            return nextBlob;
          });
        }
      } catch {
        // Fallback to direct external link if inline PDF fetch is blocked
      }
    } catch (err: unknown) {
      setFileErr(err instanceof ApiError ? err.detail : err instanceof Error ? err.message : "Không thể mở tệp bản sao có kiểm soát.");
    } finally {
      setLoadingFile(false);
    }
  };

  return (
    <div className="space-y-2.5 rounded-md border border-primary/25 bg-primary/5 p-3 text-xs">
      <div className="flex flex-wrap items-center justify-between gap-2">
        <div className="flex items-center gap-1.5 font-semibold text-foreground">
          <ShieldCheck className="size-4 text-primary" aria-hidden="true" />
          <span>Bản sao có kiểm soát</span>
        </div>
        <div className="flex flex-wrap items-center gap-1.5">
          {(copy?.download_url || copy?.evidence_file_id) && (
            <Button type="button" size="sm" variant="default" disabled={loadingFile} onClick={() => void openControlledFile()}>
              {loadingFile ? <Loader2 className="mr-1 size-3.5 animate-spin" aria-hidden="true" /> : <FileCheck2 className="mr-1 size-3.5" aria-hidden="true" />}
              Mở xem tài liệu
            </Button>
          )}
          {downloadUrl && (
            <a
              href={downloadUrl}
              target="_blank"
              rel="noopener noreferrer"
              className="inline-flex h-8 items-center gap-1 rounded-md border border-input bg-background px-2.5 text-xs font-medium text-foreground hover:bg-accent"
            >
              <ExternalLink className="size-3.5" aria-hidden="true" />
              Mở tab mới
            </a>
          )}
        </div>
      </div>

      <div className="rounded border border-dashed border-primary/40 bg-background/80 px-2.5 py-1.5 text-[11px] font-medium text-primary">
        {copy?.watermark_text ?? "Bản sao có kiểm soát · Không có giá trị nếu in không dấu đỏ"}
      </div>

      {fileErr && (
        <div role="alert" className="rounded border border-destructive/40 bg-destructive/5 p-2 text-destructive">
          {fileErr}
        </div>
      )}

      {viewerOpen && pdfBlobUrl && (
        <iframe
          title={`Bản sao có kiểm soát ${copy?.doc_code ?? ""}`}
          src={pdfBlobUrl}
          className="h-[55vh] w-full rounded-md border border-border bg-background"
        />
      )}
    </div>
  );
}
