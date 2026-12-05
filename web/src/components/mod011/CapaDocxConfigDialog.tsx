import * as React from "react";
import { RotateCcw } from "lucide-react";

import {
  DEFAULT_CAPA_DOCX_CONFIG,
  type CapaDocxTemplateConfig,
} from "@/components/mod011/capaDocxExport";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ModalDialog } from "@/components/ui/modal-dialog";

interface CapaDocxConfigDialogProps {
  open: boolean;
  onClose: () => void;
  config: CapaDocxTemplateConfig;
  onSave: (next: CapaDocxTemplateConfig) => void;
  onSaveAndExportBm02?: (next: CapaDocxTemplateConfig) => void;
  exporting?: boolean;
  exportDisabled?: boolean;
}

export function CapaDocxConfigDialog({
  open,
  onClose,
  config,
  onSave,
  onSaveAndExportBm02,
  exporting = false,
  exportDisabled = false,
}: CapaDocxConfigDialogProps) {
  const [bm01Code, setBm01Code] = React.useState(config.bm01Code);
  const [bm02Code, setBm02Code] = React.useState(config.bm02Code);
  const [version, setVersion] = React.useState(config.version);
  const [effectiveDate, setEffectiveDate] = React.useState(config.effectiveDate);

  React.useEffect(() => {
    if (!open) return;
    setBm01Code(config.bm01Code);
    setBm02Code(config.bm02Code);
    setVersion(config.version);
    setEffectiveDate(config.effectiveDate);
  }, [open, config]);

  const currentValues = (): CapaDocxTemplateConfig => ({
    bm01Code: bm01Code.trim() || DEFAULT_CAPA_DOCX_CONFIG.bm01Code,
    bm02Code: bm02Code.trim() || DEFAULT_CAPA_DOCX_CONFIG.bm02Code,
    version: version.trim() || DEFAULT_CAPA_DOCX_CONFIG.version,
    effectiveDate: effectiveDate.trim() || DEFAULT_CAPA_DOCX_CONFIG.effectiveDate,
  });

  const handleResetDefaults = () => {
    setBm01Code(DEFAULT_CAPA_DOCX_CONFIG.bm01Code);
    setBm02Code(DEFAULT_CAPA_DOCX_CONFIG.bm02Code);
    setVersion(DEFAULT_CAPA_DOCX_CONFIG.version);
    setEffectiveDate(DEFAULT_CAPA_DOCX_CONFIG.effectiveDate);
  };

  return (
    <ModalDialog
      open={open}
      onClose={onClose}
      preventClose={exporting}
      title="Cấu hình biểu mẫu Word (.docx)"
      description="Tùy chỉnh mã biểu mẫu, phiên bản và ngày hiệu lực in ở đầu/chân trang cho cả BM.01 và BM.02."
      className="w-[min(94vw,28rem)]"
    >
      <form
        className="space-y-3.5"
        onSubmit={(e) => {
          e.preventDefault();
          onSave(currentValues());
          onClose();
        }}
      >
        <div className="space-y-1">
          <Label htmlFor="capa-docx-bm01" className="text-xs">
            Mã Biểu mẫu 1 (Phiếu Khắc phục & Phòng ngừa)
          </Label>
          <Input
            id="capa-docx-bm01"
            value={bm01Code}
            onChange={(e) => setBm01Code(e.target.value)}
            maxLength={48}
            className="h-8 text-xs font-mono"
          />
        </div>

        <div className="space-y-1">
          <Label htmlFor="capa-docx-bm02" className="text-xs">
            Mã Biểu mẫu 2 (Sổ theo dõi sự không phù hợp)
          </Label>
          <Input
            id="capa-docx-bm02"
            value={bm02Code}
            onChange={(e) => setBm02Code(e.target.value)}
            maxLength={48}
            className="h-8 text-xs font-mono"
          />
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div className="space-y-1">
            <Label htmlFor="capa-docx-ver" className="text-xs">
              Phiên bản
            </Label>
            <Input
              id="capa-docx-ver"
              value={version}
              onChange={(e) => setVersion(e.target.value)}
              maxLength={24}
              className="h-8 text-xs tabular-nums"
            />
          </div>
          <div className="space-y-1">
            <Label htmlFor="capa-docx-eff" className="text-xs">
              Ngày hiệu lực
            </Label>
            <Input
              id="capa-docx-eff"
              value={effectiveDate}
              onChange={(e) => setEffectiveDate(e.target.value)}
              placeholder="dd/mm/yyyy"
              maxLength={24}
              className="h-8 text-xs tabular-nums"
            />
          </div>
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-8 gap-1 px-2 text-xs text-muted-foreground"
            disabled={exporting}
            onClick={handleResetDefaults}
          >
            <RotateCcw className="size-3.5" aria-hidden="true" />
            Mặc định
          </Button>

          <div className="flex items-center gap-2">
            <Button
              type="submit"
              variant="outline"
              size="sm"
              className="h-8 text-xs"
              disabled={exporting}
            >
              Lưu cấu hình
            </Button>
            {onSaveAndExportBm02 && (
              <Button
                type="button"
                size="sm"
                className="h-8 text-xs"
                disabled={exporting || exportDisabled}
                onClick={() => {
                  onSaveAndExportBm02(currentValues());
                }}
              >
                {exporting ? "Đang xuất…" : "Lưu & Xuất Sổ BM.02"}
              </Button>
            )}
          </div>
        </div>
      </form>
    </ModalDialog>
  );
}
