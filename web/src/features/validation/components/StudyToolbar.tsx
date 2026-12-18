import * as React from "react";
import {
  ClipboardPaste,
  DatabaseZap,
  Eraser,
  Sparkles,
} from "lucide-react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Textarea } from "@/components/ui/textarea";
import { getProtocolGuide } from "../protocolGuides";
import type { ProtocolCatalogItem, ValidationPermissions } from "../types";

export interface StudyToolbarProps {
  protocol: ProtocolCatalogItem | null;
  canEdit: boolean;
  permissions: ValidationPermissions;
  pullBusy: boolean;
  clearBusy: boolean;
  onPullSource: () => void;
  onApplyExcelPaste: (rawText: string) => string | null;
  onLoadSample: () => void;
  onClearData: () => void;
}

export function StudyToolbar({
  protocol,
  canEdit,
  permissions,
  pullBusy,
  clearBusy,
  onPullSource,
  onApplyExcelPaste,
  onLoadSample,
  onClearData,
}: StudyToolbarProps) {
  const [pasteOpen, setPasteOpen] = React.useState(false);
  const [pasteText, setPasteText] = React.useState("");
  const [pasteError, setPasteError] = React.useState<string | null>(null);

  if (!protocol) return null;
  const guide = getProtocolGuide(protocol.code);

  const handleConfirmPaste = () => {
    if (!pasteText.trim()) {
      setPasteError("Vui lòng dán bảng số liệu từ Excel/TSV/CSV trước khi nạp.");
      return;
    }
    const err = onApplyExcelPaste(pasteText);
    if (err) {
      setPasteError(err);
      return;
    }
    setPasteError(null);
    setPasteText("");
    setPasteOpen(false);
  };

  return (
    <>
      <section
        aria-label="Khối 2: Tiêu đề phương pháp và thao tác nhanh"
        className="flex flex-col gap-3 rounded-lg border border-border bg-card p-4 sm:flex-row sm:items-center sm:justify-between"
      >
        <div className="min-w-0 space-y-1">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-base font-semibold tracking-tight text-foreground">
              {protocol.name_vi}
            </h2>
            <Badge variant="outline">{protocol.standard_ref}</Badge>
            {!permissions.isSimplified ? (
              <Badge variant="secondary">v{protocol.version}</Badge>
            ) : null}
          </div>
          <p className="text-xs text-muted-foreground">{protocol.description_vi}</p>
        </div>

        {canEdit ? (
          <div className="flex flex-wrap items-center gap-2">
            <Button
              type="button"
              variant="outline"
              size="sm"
              disabled={pullBusy}
              onClick={onPullSource}
            >
              <DatabaseZap className="size-3.5" aria-hidden="true" />
              <span>{pullBusy ? "Đang kéo…" : "Kéo từ LIS/IQC"}</span>
            </Button>

            {guide.supportsExcelPaste ? (
              <Button
                type="button"
                variant="outline"
                size="sm"
                onClick={() => {
                  setPasteError(null);
                  setPasteOpen(true);
                }}
              >
                <ClipboardPaste className="size-3.5" aria-hidden="true" />
                <span>Dán Excel</span>
              </Button>
            ) : null}

            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={onLoadSample}
            >
              <Sparkles className="size-3.5 text-amber-600" aria-hidden="true" />
              <span>Nạp dữ liệu ví dụ</span>
            </Button>

            <Button
              type="button"
              variant="ghost"
              size="sm"
              disabled={clearBusy}
              onClick={onClearData}
            >
              <Eraser className="size-3.5" aria-hidden="true" />
              <span>{clearBusy ? "Đang xóa…" : "Xóa trắng"}</span>
            </Button>
          </div>
        ) : null}
      </section>

      <RightDrawer
        open={pasteOpen}
        onClose={() => setPasteOpen(false)}
        size="sm"
        title={`Dán dữ liệu Excel — ${guide.shortLabel}`}
        description={guide.excelFormatHint}
        footer={
          <>
            <Button
              type="button"
              variant="outline"
              size="sm"
              onClick={() => setPasteOpen(false)}
            >
              Hủy bỏ
            </Button>
            <Button type="button" size="sm" onClick={handleConfirmPaste}>
              Nạp vào bảng nhập liệu
            </Button>
          </>
        }
      >
        <div className="space-y-3">
          <p className="text-xs text-muted-foreground">
            Sao chép trực tiếp vùng số liệu từ Excel hoặc CSV (không dán cột tên hay mã định danh bệnh nhân) và dán vào ô bên dưới.
          </p>
          <Textarea
            rows={10}
            aria-label="Vùng dán dữ liệu Excel"
            aria-invalid={pasteError ? "true" : "false"}
            aria-describedby={pasteError ? "val-excel-paste-error" : undefined}
            value={pasteText}
            onChange={(e) => {
              setPasteText(e.target.value);
              setPasteError(null);
            }}
            placeholder={guide.excelFormatHint}
            className="font-mono text-xs"
          />
          {pasteError ? (
            <Alert id="val-excel-paste-error" variant="destructive" role="alert">
              <AlertDescription>{pasteError}</AlertDescription>
            </Alert>
          ) : null}
        </div>
      </RightDrawer>
    </>
  );
}
