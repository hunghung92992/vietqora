import * as React from "react";
import { RotateCcw } from "lucide-react";

import {
  DEFAULT_EQUIPMENT_DOCX_CONFIG,
  type EquipmentDocxTemplateConfig,
} from "@/features/equipment-inventory/equipmentDocxConfig";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { ModalDialog } from "@/components/ui/modal-dialog";

interface EquipmentDocxConfigDialogProps {
  open: boolean;
  onClose: () => void;
  config: EquipmentDocxTemplateConfig;
  onSave: (next: EquipmentDocxTemplateConfig) => void;
}

const CODE_FIELDS: {
  key: keyof Pick<
    EquipmentDocxTemplateConfig,
    | "bm03Code"
    | "bm04Code"
    | "bm06Code"
    | "bm07Code"
    | "bm08Code"
    | "bm09Code"
    | "bm10Code"
    | "bm11Code"
  >;
  label: string;
}[] = [
  { key: "bm03Code", label: "BM.03 — Phiếu theo dõi sử dụng máy" },
  { key: "bm04Code", label: "BM.04 — Phiếu đề nghị bảo trì sửa chữa" },
  { key: "bm06Code", label: "BM.06 — Danh mục trang thiết bị" },
  { key: "bm07Code", label: "BM.07 — Kế hoạch bảo dưỡng & hiệu chuẩn" },
  { key: "bm08Code", label: "BM.08 — Phiếu xem xét hiệu chuẩn" },
  { key: "bm09Code", label: "BM.09 — DS thiết bị không SD / chờ thanh lý" },
  { key: "bm10Code", label: "BM.10 — Phiếu đề nghị thanh lý thiết bị" },
  { key: "bm11Code", label: "BM.11 — Phiếu theo dõi khử nhiễm TTB" },
];

export function EquipmentDocxConfigDialog({
  open,
  onClose,
  config,
  onSave,
}: EquipmentDocxConfigDialogProps) {
  const [draft, setDraft] = React.useState<EquipmentDocxTemplateConfig>(config);

  React.useEffect(() => {
    if (!open) return;
    setDraft(config);
  }, [open, config]);

  const handleReset = () => {
    setDraft({ ...DEFAULT_EQUIPMENT_DOCX_CONFIG });
  };

  return (
    <ModalDialog
      open={open}
      onClose={onClose}
      title="Cấu hình 8 biểu mẫu Word (.docx) — XN.QTQL.014"
      description="Tùy chỉnh mã tài liệu, phiên bản, ngày hiệu lực và địa danh in đầu/chân trang cho toàn bộ 8 biểu mẫu Trang Thiết Bị."
      className="w-[min(95vw,38rem)]"
    >
      <form
        className="space-y-4"
        onSubmit={(e) => {
          e.preventDefault();
          onSave(draft);
          onClose();
        }}
      >
        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="eq-docx-org" className="text-xs">
              Tên đơn vị (bỏ trống để lấy theo cấu hình Lab)
            </Label>
            <Input
              id="eq-docx-org"
              value={draft.organizationName}
              onChange={(e) => setDraft((prev) => ({ ...prev, organizationName: e.target.value }))}
              placeholder="VD: BỆNH VIỆN ĐA KHOA…"
              maxLength={120}
              className="h-8 text-xs"
            />
          </div>
          <div className="space-y-1">
            <Label htmlFor="eq-docx-dept" className="text-xs">
              Tên khoa (bỏ trống để lấy theo cấu hình Lab)
            </Label>
            <Input
              id="eq-docx-dept"
              value={draft.departmentName}
              onChange={(e) => setDraft((prev) => ({ ...prev, departmentName: e.target.value }))}
              placeholder="VD: KHOA XÉT NGHIỆM"
              maxLength={120}
              className="h-8 text-xs"
            />
          </div>
        </div>

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-3">
          <div className="space-y-1">
            <Label htmlFor="eq-docx-ver" className="text-xs">
              Phiên bản
            </Label>
            <Input
              id="eq-docx-ver"
              value={draft.version}
              onChange={(e) => setDraft((prev) => ({ ...prev, version: e.target.value }))}
              maxLength={24}
              className="h-8 text-xs tabular-nums"
            />
          </div>
          <div className="space-y-1">
            <Label htmlFor="eq-docx-eff" className="text-xs">
              Ngày hiệu lực
            </Label>
            <Input
              id="eq-docx-eff"
              value={draft.effectiveDate}
              onChange={(e) => setDraft((prev) => ({ ...prev, effectiveDate: e.target.value }))}
              placeholder="dd/mm/yyyy"
              maxLength={24}
              className="h-8 text-xs tabular-nums"
            />
          </div>
          <div className="space-y-1">
            <Label htmlFor="eq-docx-loc" className="text-xs">
              Địa danh ngày ký
            </Label>
            <Input
              id="eq-docx-loc"
              value={draft.locationName}
              onChange={(e) => setDraft((prev) => ({ ...prev, locationName: e.target.value }))}
              placeholder="VD: TP. Hồ Chí Minh"
              maxLength={64}
              className="h-8 text-xs"
            />
          </div>
        </div>

        <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-2">
          {CODE_FIELDS.map((field) => (
            <div key={field.key} className="space-y-1">
              <Label htmlFor={`eq-docx-${field.key}`} className="text-xs">
                {field.label}
              </Label>
              <Input
                id={`eq-docx-${field.key}`}
                value={draft[field.key]}
                onChange={(e) =>
                  setDraft((prev) => ({ ...prev, [field.key]: e.target.value }))
                }
                maxLength={48}
                className="h-8 font-mono text-xs"
              />
            </div>
          ))}
        </div>

        <div className="flex flex-wrap items-center justify-between gap-2 border-t border-border pt-3">
          <Button
            type="button"
            variant="ghost"
            size="sm"
            className="h-8 gap-1 px-2 text-xs text-muted-foreground"
            onClick={handleReset}
          >
            <RotateCcw className="size-3.5" aria-hidden="true" />
            Mặc định v2.0
          </Button>
          <div className="flex items-center gap-2">
            <Button type="button" variant="outline" size="sm" className="h-8 text-xs" onClick={onClose}>
              Hủy
            </Button>
            <Button type="submit" size="sm" className="h-8 text-xs">
              Lưu cấu hình
            </Button>
          </div>
        </div>
      </form>
    </ModalDialog>
  );
}
