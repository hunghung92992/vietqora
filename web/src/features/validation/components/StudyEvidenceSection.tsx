import * as React from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Download, FileCheck2, Paperclip, Upload } from "lucide-react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { validateEvidenceFile } from "@/lib/file-upload";
import { validationApi } from "../api";
import { isDossierEditableStatus } from "../permissions";
import type { DossierDetailDto, ValidationPermissions } from "../types";
import { formatValidationError } from "../utils";

export interface StudyEvidenceSectionProps {
  dossier: DossierDetailDto | null;
  protocolCode: string;
  permissions: ValidationPermissions;
}

export function StudyEvidenceSection({
  dossier,
  protocolCode,
  permissions,
}: StudyEvidenceSectionProps) {
  const queryClient = useQueryClient();
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [selectedFile, setSelectedFile] = React.useState<File | null>(null);
  const [uploadBusy, setUploadBusy] = React.useState(false);
  const [uploadError, setUploadError] = React.useState<string | null>(null);
  const [downloadError, setDownloadError] = React.useState<string | null>(null);
  const [downloadBusyId, setDownloadBusyId] = React.useState<string | null>(null);
  const [statusMessage, setStatusMessage] = React.useState<string | null>(null);

  React.useEffect(() => {
    setStatusMessage(null);
    setDownloadError(null);
  }, [dossier?.id, protocolCode]);

  const slotCode = `PROTOCOL_${protocolCode.toUpperCase()}`;
  const canUpload =
    Boolean(dossier) &&
    permissions.canWrite &&
    isDossierEditableStatus(dossier?.status);

  const filesQuery = useQuery({
    queryKey: ["validation", "evidence", dossier?.id],
    queryFn: () => validationApi.listEvidenceFiles(dossier!.id),
    enabled: Boolean(dossier?.id),
  });

  const protocolFiles = React.useMemo(
    () =>
      (filesQuery.data?.items ?? []).filter(
        (item) => (item.slot_code ?? "").toUpperCase() === slotCode,
      ),
    [filesQuery.data?.items, slotCode],
  );

  const handleUpload = async () => {
    if (!dossier) return;
    if (!selectedFile) {
      setUploadError("Vui lòng chọn một tệp minh chứng trước khi tải lên.");
      return;
    }
    const validationErr = validateEvidenceFile(selectedFile);
    if (validationErr) {
      setUploadError(validationErr);
      return;
    }
    setUploadBusy(true);
    setUploadError(null);
    try {
      await validationApi.uploadProtocolEvidence(dossier.id, protocolCode, selectedFile);
      setDrawerOpen(false);
      setSelectedFile(null);
      setStatusMessage("Đã tải lên và xác nhận mã SHA-256 tệp bằng chứng.");
      await Promise.all([
        queryClient.invalidateQueries({ queryKey: ["validation", "evidence", dossier.id] }),
        queryClient.invalidateQueries({ queryKey: ["validation", "dossier", dossier.id] }),
        queryClient.invalidateQueries({ queryKey: ["validation", "dossiers"] }),
      ]);
    } catch (err) {
      setUploadError(formatValidationError(err));
    } finally {
      setUploadBusy(false);
    }
  };

  const handleDownload = async (fileId: string) => {
    setDownloadBusyId(fileId);
    setDownloadError(null);
    try {
      const res = await validationApi.getEvidenceDownloadUrl(fileId);
      const parsed = new URL(res.download_url, window.location.origin);
      if (parsed.protocol !== "http:" && parsed.protocol !== "https:") {
        throw new Error("Liên kết tải tệp không hợp lệ.");
      }
      window.open(parsed.toString(), "_blank", "noopener,noreferrer");
    } catch (err) {
      setDownloadError(formatValidationError(err));
    } finally {
      setDownloadBusyId(null);
    }
  };

  return (
    <div className="space-y-3 border-t border-border pt-4">
      <div className="flex flex-wrap items-center justify-between gap-2 border-l-2 border-primary pl-2.5">
        <div className="flex items-center gap-2">
          <Paperclip className="size-4 text-primary" aria-hidden="true" />
          <h4 className="text-sm font-semibold text-foreground">
            Bằng chứng đính kèm mục này ({protocolFiles.length})
          </h4>
        </div>
        {canUpload ? (
          <Button
            type="button"
            variant="outline"
            size="sm"
            onClick={() => {
              setSelectedFile(null);
              setUploadError(null);
              setDrawerOpen(true);
            }}
          >
            <Upload className="size-3.5" aria-hidden="true" />
            <span>Tải lên bằng chứng</span>
          </Button>
        ) : null}
      </div>

      {statusMessage ? (
        <Alert role="status">
          <AlertDescription className="text-xs">{statusMessage}</AlertDescription>
        </Alert>
      ) : null}
      {filesQuery.isError ? (
        <Alert variant="destructive" role="alert">
          <AlertDescription className="text-xs">
            {formatValidationError(filesQuery.error)}
          </AlertDescription>
        </Alert>
      ) : null}
      {downloadError ? (
        <Alert variant="destructive" role="alert">
          <AlertDescription className="text-xs">{downloadError}</AlertDescription>
        </Alert>
      ) : null}

      {!dossier ? (
        <p className="text-xs text-muted-foreground">
          Chọn hoặc tạo hồ sơ để đính kèm tệp minh chứng cho chuẩn này.
        </p>
      ) : filesQuery.isPending ? (
        <p className="text-xs text-muted-foreground" role="status">
          Đang tải danh sách tệp minh chứng…
        </p>
      ) : protocolFiles.length === 0 ? (
        <p className="rounded-md border border-dashed border-border bg-background/50 p-3 text-xs text-muted-foreground">
          Chưa có tệp minh chứng nào đính kèm cho chuẩn này (hỗ trợ PDF, PNG, JPEG, WebP, DOCX, XLSX).
        </p>
      ) : (
        <ul className="space-y-2">
          {protocolFiles.map((file) => (
            <li
              key={file.id}
              className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border bg-background/50 px-3 py-2 text-xs"
            >
              <div className="min-w-0 flex-1 space-y-0.5">
                <p className="flex items-center gap-1.5 truncate font-medium text-foreground">
                  <FileCheck2 className="size-3.5 shrink-0 text-emerald-600" aria-hidden="true" />
                  <span className="truncate">{file.file_name}</span>
                </p>
                <p className="truncate font-mono text-[11px] text-muted-foreground tabular-nums">
                  {Math.max(1, Math.ceil(file.file_size_bytes / 1024))} KB · SHA-256:{" "}
                  {file.sha256.slice(0, 16)}…
                </p>
              </div>
              <Button
                type="button"
                variant="outline"
                size="sm"
                disabled={downloadBusyId === file.id}
                onClick={() => void handleDownload(file.id)}
              >
                <Download className="size-3.5" aria-hidden="true" />
                <span>{downloadBusyId === file.id ? "Đang mở…" : "Tải xuống"}</span>
              </Button>
            </li>
          ))}
        </ul>
      )}

      <RightDrawer
        open={drawerOpen}
        onClose={() => {
          if (!uploadBusy) setDrawerOpen(false);
        }}
        size="sm"
        preventClose={uploadBusy}
        title="Tải lên bằng chứng xác nhận"
        description="Tệp được tính SHA-256 tại trình duyệt và lưu trữ S3 bất biến 2 bước."
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={uploadBusy}
              onClick={() => setDrawerOpen(false)}
            >
              Hủy bỏ
            </Button>
            <Button
              type="button"
              size="sm"
              disabled={uploadBusy}
              onClick={() => void handleUpload()}
            >
              {uploadBusy ? "Đang tải lên…" : "Tải lên & xác nhận"}
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <label className="block space-y-1.5 text-xs font-medium text-foreground">
            <span>Chọn tệp minh chứng (tối đa 20 MB, không chứa PII bệnh nhân)</span>
            <input
              type="file"
              accept=".pdf,.png,.jpg,.jpeg,.webp,.docx,.xlsx"
              disabled={uploadBusy}
              aria-invalid={uploadError ? "true" : "false"}
              aria-describedby={uploadError ? "val-evidence-upload-error" : undefined}
              onChange={(e) => {
                setSelectedFile(e.target.files?.[0] ?? null);
                setUploadError(null);
              }}
              className="block w-full rounded-md border border-input bg-card p-2 text-xs"
            />
          </label>
          {selectedFile ? (
            <p className="text-xs text-muted-foreground tabular-nums">
              Đã chọn: <strong>{selectedFile.name}</strong> (
              {Math.max(1, Math.ceil(selectedFile.size / 1024))} KB)
            </p>
          ) : null}
          {uploadError ? (
            <Alert id="val-evidence-upload-error" variant="destructive" role="alert">
              <AlertDescription className="text-xs">{uploadError}</AlertDescription>
            </Alert>
          ) : null}
        </div>
      </RightDrawer>
    </div>
  );
}
