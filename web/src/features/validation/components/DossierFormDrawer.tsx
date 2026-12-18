import * as React from "react";

import { Alert, AlertDescription } from "@/components/ui/alert";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { getProtocolGuide } from "../protocolGuides";
import type {
  CreateDossierRequest,
  DossierDetailDto,
  DossierTargetType,
  DossierTemplateItem,
  UpdateDossierRequest,
  ValidationCatalogOptions,
} from "../types";
import { formatValidationError, lotQcStatusMeta } from "../utils";

export interface DossierFormDrawerProps {
  open: boolean;
  mode: "create" | "edit";
  dossier: DossierDetailDto | null;
  templates: DossierTemplateItem[];
  catalogs: ValidationCatalogOptions;
  busy: boolean;
  error: unknown;
  onClose: () => void;
  onCreate: (payload: CreateDossierRequest) => void;
  onUpdate: (id: string, payload: UpdateDossierRequest) => void;
}

function defaultDossierCode(): string {
  const now = new Date();
  const y = now.getFullYear();
  const m = String(now.getMonth() + 1).padStart(2, "0");
  const d = String(now.getDate()).padStart(2, "0");
  return `XNGTSD-${y}${m}${d}-${String(now.getTime() % 1000).padStart(3, "0")}`;
}

export function DossierFormDrawer({
  open,
  mode,
  dossier,
  templates,
  catalogs,
  busy,
  error,
  onClose,
  onCreate,
  onUpdate,
}: DossierFormDrawerProps) {
  const [dossierCode, setDossierCode] = React.useState("");
  const [templateCode, setTemplateCode] = React.useState("");
  const [targetType, setTargetType] = React.useState<DossierTargetType>("METHOD");
  const [title, setTitle] = React.useState("");
  const [equipmentId, setEquipmentId] = React.useState("");
  const [testId, setTestId] = React.useState("");
  const [inventoryLotId, setInventoryLotId] = React.useState("");
  const [status, setStatus] = React.useState<"DRAFT" | "REVIEW">("DRAFT");
  const [notes, setNotes] = React.useState("");
  const [formError, setFormError] = React.useState<string | null>(null);
  const initializedKeyRef = React.useRef<string | null>(null);

  React.useEffect(() => {
    if (!open) {
      initializedKeyRef.current = null;
      return;
    }
    const initKey = `${mode}:${dossier?.id ?? "new"}`;
    if (initializedKeyRef.current === initKey) return;
    initializedKeyRef.current = initKey;
    setFormError(null);
    if (mode === "edit" && dossier) {
      setDossierCode(dossier.dossier_code);
      setTemplateCode(dossier.template_code ?? "");
      setTargetType(dossier.target_type);
      setTitle(dossier.title);
      setEquipmentId(dossier.equipment_id ?? "");
      setTestId(dossier.test_id ?? "");
      setInventoryLotId(dossier.inventory_lot_id ?? "");
      setStatus(dossier.status === "REVIEW" ? "REVIEW" : "DRAFT");
      setNotes(dossier.notes ?? "");
    } else {
      const firstTpl = templates[0];
      setDossierCode(defaultDossierCode());
      setTemplateCode(firstTpl?.code ?? "");
      setTargetType(firstTpl?.target_type ?? "METHOD");
      setTitle(firstTpl?.name_vi ?? "");
      setEquipmentId("");
      setTestId("");
      setInventoryLotId("");
      setStatus("DRAFT");
      setNotes("");
    }
  }, [open, mode, dossier, templates]);

  const handleTemplateChange = (code: string) => {
    setTemplateCode(code);
    const tpl = templates.find((t) => t.code === code);
    if (!tpl) return;
    setTargetType(tpl.target_type);
    if (mode === "create" && (!title.trim() || templates.some((t) => t.name_vi === title))) {
      setTitle(tpl.name_vi);
    }
  };

  const selectedTemplate = templates.find((t) => t.code === templateCode);

  const handleSubmit = (event: React.FormEvent) => {
    event.preventDefault();
    if (mode === "create" && !dossierCode.trim()) {
      setFormError("Vui lòng nhập mã hồ sơ xác nhận.");
      return;
    }
    setFormError(null);
    if (mode === "create") {
      onCreate({
        dossier_code: dossierCode.trim(),
        target_type: targetType,
        title: title.trim() || undefined,
        notes: notes.trim() || null,
        template_code: templateCode || null,
        equipment_id: equipmentId || null,
        test_id: testId || null,
        inventory_lot_id: inventoryLotId || null,
      });
    } else if (dossier) {
      onUpdate(dossier.id, {
        title: title.trim(),
        notes: notes.trim() || null,
        template_code: templateCode || null,
        equipment_id: equipmentId || null,
        test_id: testId || null,
        inventory_lot_id: inventoryLotId || null,
        status,
      });
    }
  };

  const formId = "validation-dossier-form";
  const codeInvalid = Boolean(formError && !dossierCode.trim());
  const missingEq =
    mode === "edit" && dossier?.equipment && !catalogs.equipment.some((e) => e.id === dossier.equipment?.id)
      ? dossier.equipment
      : null;
  const missingTest =
    mode === "edit" && dossier?.test && !catalogs.tests.some((t) => t.id === dossier.test?.id)
      ? dossier.test
      : null;
  const missingLot =
    mode === "edit" && dossier?.inventory_lot && !catalogs.lots.some((l) => l.id === dossier.inventory_lot?.id)
      ? dossier.inventory_lot
      : null;

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="sm"
      preventClose={busy}
      title={mode === "create" ? "Tạo hồ sơ xác nhận mới" : "Cập nhật thông tin hồ sơ"}
      description="Liên kết mẫu hồ sơ chuẩn với Thiết bị, Chỉ tiêu xét nghiệm và Lô Kho FEFO."
      footer={
        <>
          <Button type="button" variant="outline" size="sm" disabled={busy} onClick={onClose}>
            Hủy bỏ
          </Button>
          <Button type="submit" form={formId} size="sm" disabled={busy}>
            {busy ? "Đang lưu…" : mode === "create" ? "Tạo hồ sơ" : "Lưu thay đổi"}
          </Button>
        </>
      }
    >
      <form id={formId} onSubmit={handleSubmit} className="space-y-4">
        <div className="space-y-1.5">
          <Label htmlFor="val-template">Mẫu hồ sơ chuẩn (7 mẫu)</Label>
          <Select id="val-template" value={templateCode} onChange={(e) => handleTemplateChange(e.target.value)}>
            <option value="">Tự chọn chuẩn thủ công</option>
            {templates.map((tpl) => (
              <option key={tpl.code} value={tpl.code}>{tpl.name_vi}</option>
            ))}
          </Select>
          {selectedTemplate ? (
            <p className="text-xs text-muted-foreground">
              {selectedTemplate.description_vi} (Gợi ý:{" "}
              {selectedTemplate.suggested_protocols.map((c) => getProtocolGuide(c).shortLabel).join(", ")})
            </p>
          ) : null}
        </div>

        <div className="grid gap-3 sm:grid-cols-2">
          <div className="space-y-1.5">
            <Label htmlFor="val-dossier-code">Mã hồ sơ</Label>
            <Input
              id="val-dossier-code"
              required
              disabled={mode === "edit"}
              value={dossierCode}
              onChange={(e) => setDossierCode(e.target.value)}
              placeholder="VD: XNGTSD-2026-001"
              aria-invalid={codeInvalid ? "true" : "false"}
              aria-describedby={codeInvalid ? "val-dossier-form-error" : undefined}
            />
          </div>
          <div className="space-y-1.5">
            <Label htmlFor="val-target-type">Loại đối tượng</Label>
            <Select id="val-target-type" disabled={mode === "edit"} value={targetType} onChange={(e) => setTargetType(e.target.value as DossierTargetType)}>
              <option value="METHOD">Phương pháp xét nghiệm</option>
              <option value="REAGENT_LOT">Lô Hóa chất / Sinh phẩm</option>
              <option value="CONSUMABLE">Vật tư tiêu hao</option>
            </Select>
          </div>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="val-title">Tên hồ sơ</Label>
          <Input id="val-title" value={title} onChange={(e) => setTitle(e.target.value)} placeholder="VD: Xác nhận phương pháp Glucose trên máy AU680" />
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="val-equipment">Thiết bị xét nghiệm</Label>
          <Select id="val-equipment" value={equipmentId} onChange={(e) => setEquipmentId(e.target.value)}>
            <option value="">— Không gắn thiết bị cụ thể —</option>
            {missingEq ? <option value={missingEq.id}>{missingEq.code} — {missingEq.name} (đang gắn)</option> : null}
            {catalogs.equipment.map((eq) => (
              <option key={eq.id} value={eq.id}>{eq.code} — {eq.name}</option>
            ))}
          </Select>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="val-test">Chỉ tiêu xét nghiệm</Label>
          <Select id="val-test" value={testId} onChange={(e) => setTestId(e.target.value)}>
            <option value="">— Không gắn chỉ tiêu cụ thể —</option>
            {missingTest ? <option value={missingTest.id}>{missingTest.code} — {missingTest.name} (đang gắn)</option> : null}
            {catalogs.tests.map((test) => (
              <option key={test.id} value={test.id}>
                {test.code} — {test.name}{test.unit ? ` (${test.unit})` : ""}
              </option>
            ))}
          </Select>
        </div>

        <div className="space-y-1.5">
          <Label htmlFor="val-lot">Lô Kho FEFO (nghiệm thu tự động khi chốt)</Label>
          <Select id="val-lot" value={inventoryLotId} onChange={(e) => setInventoryLotId(e.target.value)}>
            <option value="">— Không liên kết lô kho —</option>
            {missingLot ? <option value={missingLot.id}>{missingLot.code} — {missingLot.name} (đang gắn)</option> : null}
            {catalogs.lots.map((lot) => {
              const lotStatus = lotQcStatusMeta(lot.qc_status).label.replace(/^Lô Kho:\s*/, "");
              return (
                <option key={lot.id} value={lot.id}>
                  {lot.lot_number} — {lot.item_name} ({lotStatus}, HSD {lot.expiry_date})
                </option>
              );
            })}
          </Select>
        </div>

        {mode === "edit" ? (
          <div className="space-y-1.5">
            <Label htmlFor="val-status">Trạng thái xử lý</Label>
            <Select id="val-status" value={status} onChange={(e) => setStatus(e.target.value as "DRAFT" | "REVIEW")}>
              <option value="DRAFT">Đang soạn</option>
              <option value="REVIEW">Chờ soát xét</option>
            </Select>
          </div>
        ) : null}

        <div className="space-y-1.5">
          <Label htmlFor="val-notes">Ghi chú chuyên môn (Zero-PII)</Label>
          <Textarea id="val-notes" rows={3} value={notes} onChange={(e) => setNotes(e.target.value)} placeholder="Không nhập họ tên, SĐT hoặc CCCD bệnh nhân." />
        </div>

        {formError ? (
          <Alert id="val-dossier-form-error" variant="destructive" role="alert">
            <AlertDescription>{formError}</AlertDescription>
          </Alert>
        ) : null}
        {error ? (
          <Alert variant="destructive" role="alert">
            <AlertDescription>{formatValidationError(error)}</AlertDescription>
          </Alert>
        ) : null}
      </form>
    </RightDrawer>
  );
}
