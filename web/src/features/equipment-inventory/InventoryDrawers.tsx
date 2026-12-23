import * as React from "react";
import { useMutation, useQuery } from "@tanstack/react-query";
import {
  AlertCircle,
  ArrowRightCircle,
  CheckCircle2,
  Download,
  FileText,
  FlaskConical,
  Loader2,
  Lock,
  Save,
  ShieldCheck,
  Upload,
} from "lucide-react";

import {
  EXPIRY_STATUS_META,
  INVENTORY_CATEGORY_LABELS,
  LAB_DEPARTMENTS,
  LOT_QC_STATUS_META,
  STOCK_TX_TYPE_META,
  formatDateVn,
  formatQty,
  formatVnd,
  isSafeHttpUrl,
  parseOptionalNonNegativeNumber,
} from "@/features/equipment-inventory/constants";
import { Alert, AlertDescription, AlertTitle } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Label } from "@/components/ui/label";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import { uploadEvidenceFileTwoStep, validateEvidenceFile } from "@/lib/file-upload";
import type {
  ExpiryWarnMode,
  InventoryCategory,
  InventoryItemDto,
  InventoryLotDto,
  LotQcStatus,
  StockTxType,
  WarehouseGroup,
} from "@/lib/types";
import { warehouseGroups } from "./inventoryWorkflow";

// =============================================================================
// 1. InventoryItemDrawer — Thêm / Sửa Danh mục Vật tư & Hóa chất (480px)
// =============================================================================

interface InventoryItemDrawerProps {
  open: boolean;
  editing: InventoryItemDto | null;
  onClose: () => void;
  onSaved: (message: string) => void;
}

export function InventoryItemDrawer({
  open,
  editing,
  onClose,
  onSaved,
}: InventoryItemDrawerProps) {
  const { me } = useAuth();
  const [skuCode, setSkuCode] = React.useState("");
  const [name, setName] = React.useState("");
  const [category, setCategory] = React.useState<InventoryCategory>("REAGENT");
  const [unit, setUnit] = React.useState("Hộp");
  const [minStockQty, setMinStockQty] = React.useState("5");
  const [warnMode, setWarnMode] = React.useState<ExpiryWarnMode>("FIXED_DAYS");
  const [warnValue, setWarnValue] = React.useState("30");
  const [openVialDays, setOpenVialDays] = React.useState("");
  const [isIqcMaterial, setIsIqcMaterial] = React.useState(false);
  const [isActive, setIsActive] = React.useState(true);
  const [group, setGroup] = React.useState<WarehouseGroup | "">("");
  const [barcode, setBarcode] = React.useState("");
  const [origin, setOrigin] = React.useState("");
  const [manufacturer, setManufacturer] = React.useState("");
  const [equipmentId, setEquipmentId] = React.useState("");
  const equipment = useQuery({
    queryKey: ["inventory-item-equipment", me?.tenant.id],
    queryFn: async () => (await apiClient.listEquipment()).items,
    enabled: open,
  });
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!open) return;
    setErrorMsg(null);
    setGroup(editing?.warehouse_group ?? "");
    setBarcode(editing?.barcode ?? "");
    setOrigin(editing?.country_of_origin ?? "");
    setManufacturer(editing?.manufacturer ?? "");
    setEquipmentId(editing?.equipment_id ?? "");
    if (editing) {
      setSkuCode(editing.sku_code);
      setName(editing.name);
      setCategory(editing.category);
      setUnit(editing.unit);
      setMinStockQty(String(editing.min_stock_qty));
      setWarnMode(editing.expiry_warn_mode);
      setWarnValue(String(editing.expiry_warn_value));
      setOpenVialDays(editing.default_open_vial_days ? String(editing.default_open_vial_days) : "");
      setIsIqcMaterial(editing.is_iqc_material);
      setIsActive(editing.is_active);
    } else {
      setSkuCode("");
      setName("");
      setCategory("REAGENT");
      setUnit("Hộp");
      setMinStockQty("5");
      setWarnMode("FIXED_DAYS");
      setWarnValue("30");
      setOpenVialDays("");
      setIsIqcMaterial(false);
      setIsActive(true);
    }
  }, [open, editing]);

  const mutation = useMutation({
    mutationFn: async () => {
      const minQty = Number.parseFloat(minStockQty);
      const wVal = Number.parseInt(warnValue, 10);
      const ovDays = openVialDays.trim() ? Number.parseInt(openVialDays, 10) : null;

      if (Number.isNaN(minQty) || minQty < 0) {
        throw new Error("Ngưỡng tồn kho tối thiểu phải >= 0.");
      }
      if (Number.isNaN(wVal) || wVal < 0) {
        throw new Error("Giá trị cảnh báo cận hạn không hợp lệ.");
      }

      const body = {
        sku_code: skuCode.trim(),
        name: name.trim(),
        category,
        unit: unit.trim(),
        min_stock_qty: minQty,
        expiry_warn_mode: warnMode,
        expiry_warn_value: wVal,
        default_open_vial_days: ovDays,
        is_iqc_material: isIqcMaterial,
        is_active: isActive,
        warehouse_group: group || null,
        barcode: barcode.trim() || null,
        country_of_origin: origin.trim() || null,
        manufacturer: manufacturer.trim() || null,
        equipment_id: equipmentId || null,
      };
      return editing ? apiClient.updateInventoryItem(editing.id, body) : apiClient.createInventoryItem(body);
    },
    onSuccess: (saved) => {
      onSaved(
        editing
          ? `Đã cập nhật mặt hàng ${saved.sku_code} — ${saved.name}.`
          : `Đã thêm mới mặt hàng ${saved.sku_code} — ${saved.name}.`,
      );
      onClose();
    },
    onError: (err) => {
      setErrorMsg(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể lưu mặt hàng.",
      );
    },
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="sm"
      title={editing ? `Sửa vật tư · ${editing.sku_code}` : "Thêm danh mục Vật tư / Hóa chất"}
      description="Thiết lập chuẩn cảnh báo Cận HSD, tồn kho tối thiểu và hạn dùng sau mở nắp."
      footer={
        <>
          <Button type="button" variant="outline" onClick={onClose} disabled={mutation.isPending}>
            Hủy
          </Button>
          <Button type="submit" form="mod014-item-form" disabled={mutation.isPending}>
            {mutation.isPending ? (
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            ) : (
              <Save className="size-4" aria-hidden="true" />
            )}
            {editing ? "Lưu thay đổi" : "Tạo vật tư"}
          </Button>
        </>
      }
    >
      <form
        id="mod014-item-form"
        onSubmit={(e) => {
          e.preventDefault();
          setErrorMsg(null);
          mutation.mutate();
        }}
        className="space-y-3.5"
      >
        {errorMsg && (
          <Alert variant="destructive">
            <AlertCircle className="size-4" />
            <AlertDescription>{errorMsg}</AlertDescription>
          </Alert>
        )}

        <div className="grid grid-cols-2 gap-3">
          <div className="space-y-1">
            <Label htmlFor="item-sku">
              Mã SKU <span className="text-destructive">*</span>
            </Label>
            <Input
              id="item-sku"
              value={skuCode}
              onChange={(e) => setSkuCode(e.target.value)}
              placeholder="VD: RGT-GLU-01"
              required
              maxLength={64}
            />
          </div>
          <div className="space-y-1">
            <Label htmlFor="item-unit">
              Đơn vị tính <span className="text-destructive">*</span>
            </Label>
            <Input
              id="item-unit"
              value={unit}
              onChange={(e) => setUnit(e.target.value)}
              placeholder="Hộp / Lọ / Kit"
              required
              maxLength={32}
            />
          </div>
        </div>

        <div className="space-y-1">
          <Label htmlFor="item-name">
            Tên vật tư / hóa chất <span className="text-destructive">*</span>
          </Label>
          <Input
            id="item-name"
            value={name}
            onChange={(e) => setName(e.target.value)}
            placeholder="VD: Thuốc thử Glucose HK AU680"
            required
            maxLength={200}
          />
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div className="space-y-1">
            <Label htmlFor="item-cat">Phân loại</Label>
            <Select
              id="item-cat"
              value={category}
              onChange={(e) => {
                const next = e.target.value as InventoryCategory;
                setCategory(next);
                if (next === "IQC_MATERIAL") setIsIqcMaterial(true);
              }}
            >
              {(Object.keys(INVENTORY_CATEGORY_LABELS) as InventoryCategory[]).map((c) => (
                <option key={c} value={c}>
                  {INVENTORY_CATEGORY_LABELS[c]}
                </option>
              ))}
            </Select>
          </div>
          <div className="space-y-1">
            <Label htmlFor="item-min-stock">Ngưỡng tồn tối thiểu</Label>
            <Input
              id="item-min-stock"
              type="number"
              min={0}
              step="0.01"
              value={minStockQty}
              onChange={(e) => setMinStockQty(e.target.value)}
            />
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div className="space-y-1">
            <Label htmlFor="item-warehouse-group">Nhóm hàng hóa</Label>
            <Select id="item-warehouse-group" value={group} onChange={(event) => setGroup(event.target.value as WarehouseGroup | "")}>
              <option value="">Theo phân loại hiện tại</option>
              {Object.entries(warehouseGroups).map(([key, label]) => <option key={key} value={key}>{label}</option>)}
            </Select>
          </div>
          <div className="space-y-1">
            <Label htmlFor="item-barcode">Mã vạch</Label>
            <Input id="item-barcode" value={barcode} maxLength={64} onChange={(event) => setBarcode(event.target.value)} />
          </div>
          <div className="space-y-1">
            <Label htmlFor="item-origin">Nước sản xuất</Label>
            <Input id="item-origin" value={origin} maxLength={100} onChange={(event) => setOrigin(event.target.value)} />
          </div>
          <div className="space-y-1">
            <Label htmlFor="item-manufacturer">Hãng sản xuất</Label>
            <Input id="item-manufacturer" value={manufacturer} maxLength={200} onChange={(event) => setManufacturer(event.target.value)} />
          </div>
          <div className="col-span-2 space-y-1">
            <Label htmlFor="item-equipment">Máy sử dụng</Label>
            <Select id="item-equipment" value={equipmentId} onChange={(event) => setEquipmentId(event.target.value)}>
              <option value="">—</option>
              {equipmentId && !equipment.data?.some((machine) => machine.id === equipmentId) && <option value={equipmentId}>Máy đã liên kết</option>}
              {equipment.data?.map((machine) => <option key={machine.id} value={machine.id}>{machine.code} · {machine.name}</option>)}
            </Select>
            {equipment.isError && <p className="text-xs text-destructive">Không tải được danh sách thiết bị.</p>}
          </div>
        </div>

        <div className="grid grid-cols-2 gap-3">
          <div className="space-y-1">
            <Label htmlFor="item-warn-mode">Chế độ cảnh báo cận hạn</Label>
            <Select
              id="item-warn-mode"
              value={warnMode}
              onChange={(e) => setWarnMode(e.target.value as ExpiryWarnMode)}
            >
              <option value="FIXED_DAYS">Số ngày cố định trước HSD</option>
              <option value="LIFESPAN_PCT">% tuổi thọ còn lại (MFG→EXP)</option>
            </Select>
          </div>
          <div className="space-y-1">
            <Label htmlFor="item-warn-val">
              {warnMode === "LIFESPAN_PCT" ? "Ngưỡng (%)" : "Số ngày cảnh báo"}
            </Label>
            <Input
              id="item-warn-val"
              type="number"
              min={0}
              max={warnMode === "LIFESPAN_PCT" ? 100 : 3650}
              value={warnValue}
              onChange={(e) => setWarnValue(e.target.value)}
            />
          </div>
        </div>

        <div className="space-y-1">
          <Label htmlFor="item-open-days">Hạn sử dụng sau mở nắp mặc định (ngày)</Label>
          <Input
            id="item-open-days"
            type="number"
            min={1}
            max={3650}
            value={openVialDays}
            onChange={(e) => setOpenVialDays(e.target.value)}
            placeholder="VD: 14 hoặc 30 (để trống nếu dùng theo HSD đóng nắp)"
          />
        </div>

        <div className="space-y-2 rounded-md border border-border bg-muted/25 p-3">
          <label className="flex items-start gap-2 text-xs cursor-pointer">
            <input
              type="checkbox"
              className="mt-0.5 size-4 rounded border-input"
              checked={isIqcMaterial}
              onChange={(e) => setIsIqcMaterial(e.target.checked)}
            />
            <span>
              <strong className="text-foreground">Vật liệu nội kiểm (IQC Material)</strong>
              <span className="block text-muted-foreground">
                Cho phép đẩy lô đã nghiệm thu ĐẠT sang Danh mục LOT QC (liên thông MOD-002 / MOD-003).
              </span>
            </span>
          </label>

          {editing && (
            <label className="flex items-center gap-2 text-xs cursor-pointer pt-1">
              <input
                type="checkbox"
                className="size-4 rounded border-input"
                checked={isActive}
                onChange={(e) => setIsActive(e.target.checked)}
              />
              <span className="text-foreground font-medium">Đang hoạt động (cho phép nhập lô mới)</span>
            </label>
          )}
        </div>
      </form>
    </RightDrawer>
  );
}

// =============================================================================
// 2. ReceiveLotDrawer — Nhập lô mới (mặc định PENDING_ACCEPTANCE 2429-BYT)
// =============================================================================

interface ReceiveLotDrawerProps {
  open: boolean;
  items: InventoryItemDto[];
  defaultItemId?: string;
  showFinancial: boolean;
  canApprove: boolean;
  onClose: () => void;
  onSaved: (message: string) => void;
}

export function ReceiveLotDrawer({
  open,
  items,
  defaultItemId,
  showFinancial,
  canApprove,
  onClose,
  onSaved,
}: ReceiveLotDrawerProps) {
  const activeItems = React.useMemo(() => items.filter((i) => i.is_active), [items]);
  const [itemId, setItemId] = React.useState("");
  const [lotNumber, setLotNumber] = React.useState("");
  const [mfgDate, setMfgDate] = React.useState("");
  const [expiryDate, setExpiryDate] = React.useState("");
  const [openVialDays, setOpenVialDays] = React.useState("");
  const [initialQty, setInitialQty] = React.useState("10");
  const [unitPrice, setUnitPrice] = React.useState("");
  const [qcStatus, setQcStatus] = React.useState<LotQcStatus>("PENDING_ACCEPTANCE");
  const [refCode, setRefCode] = React.useState("");
  const [reason, setReason] = React.useState("");
  const [coaFile, setCoaFile] = React.useState<File | null>(null);
  const coaInputRef = React.useRef<HTMLInputElement | null>(null);
  const prevOpenRef = React.useRef(false);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  React.useEffect(() => {
    const justOpened = open && !prevOpenRef.current;
    prevOpenRef.current = open;
    if (!justOpened) return;
    setErrorMsg(null);
    const chosenId = defaultItemId || activeItems[0]?.id || "";
    setItemId(chosenId);
    const chosen = activeItems.find((i) => i.id === chosenId);
    setOpenVialDays(chosen?.default_open_vial_days ? String(chosen.default_open_vial_days) : "");
    setLotNumber("");
    setMfgDate("");
    setExpiryDate("");
    setInitialQty("10");
    setUnitPrice("");
    setQcStatus("PENDING_ACCEPTANCE");
    setRefCode("");
    setReason("");
    setCoaFile(null);
    if (coaInputRef.current) coaInputRef.current.value = "";
  }, [open, defaultItemId, activeItems]);

  const mutation = useMutation({
    mutationFn: async () => {
      if (!itemId) throw new Error("Vui lòng chọn vật tư/hóa chất.");
      const qty = Number.parseFloat(initialQty);
      if (Number.isNaN(qty) || qty < 0) {
        throw new Error("Số lượng nhập phải >= 0.");
      }
      if (coaFile) {
        const fileErr = validateEvidenceFile(coaFile);
        if (fileErr) throw new Error(fileErr);
      }
      const parsedPrice = showFinancial
        ? parseOptionalNonNegativeNumber(unitPrice, "Đơn giá nhập")
        : undefined;

      const created = await apiClient.createInventoryLot({
        item_id: itemId,
        lot_number: lotNumber.trim(),
        mfg_date: mfgDate || null,
        expiry_date: expiryDate,
        open_vial_days: openVialDays.trim() ? Number.parseInt(openVialDays, 10) : null,
        initial_qty: qty,
        ...(parsedPrice !== undefined ? { unit_price: parsedPrice } : {}),
        qc_status: canApprove ? qcStatus : "PENDING_ACCEPTANCE",
        ref_code: refCode.trim() || null,
        reason: reason.trim() || null,
      });

      let coaWarn: string | null = null;
      if (coaFile) {
        try {
          await uploadEvidenceFileTwoStep({
            ownerModule: "MOD-014",
            ownerId: created.id,
            slotCode: "LOT_COA",
            file: coaFile,
          });
        } catch (uploadErr) {
          coaWarn =
            uploadErr instanceof ApiError
              ? uploadErr.detail
              : uploadErr instanceof Error
                ? uploadErr.message
                : "Tải COA thất bại.";
        }
      }
      return { created, coaWarn };
    },
    onSuccess: ({ created, coaWarn }) => {
      const baseMsg = `Đã nhập lô ${created.lot_number} (${formatQty(created.qty_on_hand)} ${created.item_unit}) — trạng thái ${LOT_QC_STATUS_META[created.qc_status].label}.`;
      onSaved(
        coaWarn
          ? `${baseMsg} Lưu ý: tải tệp COA thất bại (${coaWarn}) — có thể tải bổ sung trong mục Nghiệm thu/COA.`
          : baseMsg,
      );
      onClose();
    },
    onError: (err) => {
      setErrorMsg(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể nhập lô mới.",
      );
    },
  });

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title="Nhập lô vật tư / hóa chất mới (2429-BYT)"
      description="Lô mới mặc định ở trạng thái CHỜ NGHIỆM THU — hệ thống FEFO khóa xuất kho cho đến khi QA / Trưởng khoa nghiệm thu ĐẠT."
      footer={
        <>
          <Button type="button" variant="outline" onClick={onClose} disabled={mutation.isPending}>
            Hủy
          </Button>
          <Button type="submit" form="mod014-receive-lot-form" disabled={mutation.isPending}>
            {mutation.isPending ? (
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            ) : (
              <Save className="size-4" aria-hidden="true" />
            )}
            Ghi nhận nhập lô
          </Button>
        </>
      }
    >
      <form
        id="mod014-receive-lot-form"
        onSubmit={(e) => {
          e.preventDefault();
          setErrorMsg(null);
          mutation.mutate();
        }}
        className="space-y-4"
      >
        {errorMsg && (
          <Alert variant="destructive">
            <AlertCircle className="size-4" />
            <AlertDescription>{errorMsg}</AlertDescription>
          </Alert>
        )}

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="space-y-1 sm:col-span-2">
            <Label htmlFor="lot-item">
              Mặt hàng vật tư / hóa chất <span className="text-destructive">*</span>
            </Label>
            <Select
              id="lot-item"
              value={itemId}
              onChange={(e) => {
                const nextId = e.target.value;
                setItemId(nextId);
                const found = activeItems.find((i) => i.id === nextId);
                setOpenVialDays(
                  found?.default_open_vial_days ? String(found.default_open_vial_days) : "",
                );
              }}
              required
            >
              <option value="">— Chọn mặt hàng —</option>
              {activeItems.map((it) => (
                <option key={it.id} value={it.id}>
                  [{it.sku_code}] {it.name} ({it.unit})
                </option>
              ))}
            </Select>
          </div>

          <div className="space-y-1">
            <Label htmlFor="lot-number">
              Số lô (Lot Number) <span className="text-destructive">*</span>
            </Label>
            <Input
              id="lot-number"
              value={lotNumber}
              onChange={(e) => setLotNumber(e.target.value)}
              placeholder="VD: LOT-2026-09A"
              required
              maxLength={64}
            />
          </div>

          <div className="space-y-1">
            <Label htmlFor="lot-qty">
              Số lượng nhập ban đầu <span className="text-destructive">*</span>
            </Label>
            <Input
              id="lot-qty"
              type="number"
              min={0}
              step="0.01"
              value={initialQty}
              onChange={(e) => setInitialQty(e.target.value)}
              required
            />
          </div>

          <div className="space-y-1">
            <Label htmlFor="lot-mfg">Ngày sản xuất (MFG)</Label>
            <Input
              id="lot-mfg"
              type="date"
              value={mfgDate}
              onChange={(e) => setMfgDate(e.target.value)}
            />
          </div>

          <div className="space-y-1">
            <Label htmlFor="lot-exp">
              Hạn sử dụng đóng nắp (EXP) <span className="text-destructive">*</span>
            </Label>
            <Input
              id="lot-exp"
              type="date"
              value={expiryDate}
              onChange={(e) => setExpiryDate(e.target.value)}
              required
            />
          </div>

          <div className="space-y-1">
            <Label htmlFor="lot-open-days">Hạn sau mở nắp (ngày)</Label>
            <Input
              id="lot-open-days"
              type="number"
              min={1}
              max={3650}
              value={openVialDays}
              onChange={(e) => setOpenVialDays(e.target.value)}
              placeholder="Kế thừa từ danh mục nếu để trống"
            />
          </div>

          <div className="space-y-1">
            <Label htmlFor="lot-ref">Số phiếu nhập / Hóa đơn</Label>
            <Input
              id="lot-ref"
              value={refCode}
              onChange={(e) => setRefCode(e.target.value)}
              placeholder="VD: PNK-2026-041"
              maxLength={64}
            />
          </div>

          {showFinancial && (
            <div className="space-y-1">
              <Label htmlFor="lot-price">Đơn giá nhập (VNĐ)</Label>
              <Input
                id="lot-price"
                type="number"
                min={0}
                step={1000}
                value={unitPrice}
                onChange={(e) => setUnitPrice(e.target.value)}
                placeholder="VD: 250000"
              />
            </div>
          )}

          <div className="space-y-1">
            {canApprove ? (
              <>
                <Label htmlFor="lot-qc-status">Trạng thái kiểm nhập 2429-BYT</Label>
                <Select
                  id="lot-qc-status"
                  value={qcStatus}
                  onChange={(e) => setQcStatus(e.target.value as LotQcStatus)}
                >
                  <option value="PENDING_ACCEPTANCE">CHỜ NGHIỆM THU (Khuyến nghị 2429-BYT)</option>
                  <option value="ACCEPTED">ĐÃ NGHIỆM THU (Cho phép xuất FEFO ngay)</option>
                  <option value="QUARANTINED">Ngừng Sử Dụng (Khóa xuất)</option>
                </Select>
              </>
            ) : (
              <>
                <span className="block text-xs font-medium text-foreground">
                  Trạng thái kiểm nhập 2429-BYT
                </span>
                <div className="flex h-9 items-center gap-2 rounded-md border border-border bg-muted/50 px-3 text-xs text-muted-foreground">
                  <Lock className="size-3.5" aria-hidden="true" />
                  Mặc định: CHỜ NGHIỆM THU (Cần QA/Trưởng khoa duyệt)
                </div>
              </>
            )}
          </div>

          <div className="space-y-1 sm:col-span-2">
            <Label htmlFor="lot-reason">Ghi chú nhập kho / Tình trạng bao bì, nhiệt độ giao nhận</Label>
            <Input
              id="lot-reason"
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              placeholder="VD: Bảo quản 2–8°C đạt, bao bì nguyên vẹn, đủ COA"
            />
          </div>

          <div className="space-y-1 sm:col-span-2">
            <Label htmlFor="lot-coa">Đính kèm COA / Phiếu kiểm nhập (PDF, PNG, JPEG — SHA-256)</Label>
            <Input
              ref={coaInputRef}
              id="lot-coa"
              type="file"
              accept=".pdf,.png,.jpg,.jpeg,.webp,.docx,.xlsx"
              className="h-9 text-xs file:mr-2 file:rounded file:border-0 file:bg-secondary file:px-2 file:py-1 file:text-xs file:font-medium"
              onChange={(e) => setCoaFile(e.target.files?.[0] ?? null)}
            />
          </div>
        </div>
      </form>
    </RightDrawer>
  );
}

// =============================================================================
// 3. LotAcceptanceDrawer — Nghiệm thu 2429-BYT, COA & Đẩy sang Danh mục LOT QC
// =============================================================================

interface LotAcceptanceDrawerProps {
  lot: InventoryLotDto | null;
  isViewer: boolean;
  canApprove: boolean;
  showFinancial: boolean;
  onClose: () => void;
  onUpdated: (message: string) => void;
}

export function LotAcceptanceDrawer({
  lot,
  isViewer,
  canApprove,
  showFinancial,
  onClose,
  onUpdated,
}: LotAcceptanceDrawerProps) {
  const [targetStatus, setTargetStatus] = React.useState<LotQcStatus>("ACCEPTED");
  const [reason, setReason] = React.useState("");
  const [unitPrice, setUnitPrice] = React.useState("");
  const [qcLevel, setQcLevel] = React.useState<"L1" | "L2" | "L3">("L1");
  const [qcDepartment, setQcDepartment] = React.useState("BIOCHEMISTRY");
  const [qcManufacturer, setQcManufacturer] = React.useState("");
  const [uploadingCoa, setUploadingCoa] = React.useState(false);
  const lastLotIdRef = React.useRef<string | null>(null);
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);
  const [successMsg, setSuccessMsg] = React.useState<string | null>(null);

  React.useEffect(() => {
    if (!lot) {
      lastLotIdRef.current = null;
      return;
    }
    if (lastLotIdRef.current === lot.id) return;
    lastLotIdRef.current = lot.id;
    setErrorMsg(null);
    setSuccessMsg(null);
    setTargetStatus(lot.qc_status === "ACCEPTED" ? "QUARANTINED" : "ACCEPTED");
    setReason("");
    setUnitPrice(lot.unit_price !== undefined ? String(lot.unit_price) : "");
    setQcLevel("L1");
    setQcDepartment("BIOCHEMISTRY");
    setQcManufacturer("");
  }, [lot]);

  const statusMutation = useMutation({
    mutationFn: async () => {
      if (!lot) throw new Error("Chưa chọn lô.");
      const parsedPrice = showFinancial
        ? parseOptionalNonNegativeNumber(unitPrice, "Đơn giá lô")
        : undefined;
      return apiClient.updateInventoryLot(lot.id, {
        qc_status: targetStatus,
        reason: reason.trim(),
        ...(parsedPrice !== undefined ? { unit_price: parsedPrice } : {}),
      });
    },
    onSuccess: (updated) => {
      onUpdated(
        `Đã chuyển lô ${updated.lot_number} sang trạng thái ${LOT_QC_STATUS_META[updated.qc_status].label}.`,
      );
      onClose();
    },
    onError: (err) => {
      setErrorMsg(err instanceof ApiError ? err.detail : "Không thể cập nhật trạng thái nghiệm thu.");
    },
  });

  const pushQcMutation = useMutation({
    mutationFn: async () => {
      if (!lot) throw new Error("Chưa chọn lô.");
      return apiClient.pushLotToQcLot(lot.id, {
        level: qcLevel,
        department: qcDepartment,
        manufacturer: qcManufacturer.trim() || undefined,
      });
    },
    onSuccess: (pushed) => {
      setErrorMsg(null);
      setSuccessMsg(
        `Đã đẩy lô ${pushed.lot_number} mức ${pushed.level} sang Danh mục LOT QC (sẵn sàng cho MOD-003).`,
      );
      onUpdated(`Đã đẩy lô ${pushed.lot_number} mức ${pushed.level} sang Danh mục LOT QC.`);
    },
    onError: (err) => {
      setSuccessMsg(null);
      setErrorMsg(err instanceof ApiError ? err.detail : "Không thể đẩy lô sang Danh mục LOT QC.");
    },
  });

  const handleUploadCoa = async (file: File) => {
    if (!lot) return;
    setErrorMsg(null);
    setSuccessMsg(null);
    setUploadingCoa(true);
    try {
      await uploadEvidenceFileTwoStep({
        ownerModule: "MOD-014",
        ownerId: lot.id,
        slotCode: "LOT_COA",
        file,
      });
      setSuccessMsg(`Đã tải COA ${file.name} thành công (SHA-256 đã xác thực).`);
      onUpdated(`Đã đính kèm COA ${file.name} cho lô ${lot.lot_number}.`);
    } catch (err) {
      setErrorMsg(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Tải COA thất bại.",
      );
    } finally {
      setUploadingCoa(false);
    }
  };

  const handleDownloadCoa = async (fileId: string) => {
    try {
      const res = await apiClient.getFileDownloadUrl(fileId);
      if (!isSafeHttpUrl(res.download_url)) {
        setErrorMsg("Liên kết tải tệp COA không hợp lệ.");
        return;
      }
      window.open(res.download_url, "_blank", "noopener,noreferrer");
    } catch (err) {
      setErrorMsg(err instanceof ApiError ? err.detail : "Không thể tải tệp COA.");
    }
  };

  return (
    <RightDrawer
      open={Boolean(lot)}
      onClose={onClose}
      size="lg"
      title={lot ? `Chi tiết & Nghiệm thu Lô · ${lot.lot_number}` : "Chi tiết Lô"}
      description={
        lot
          ? `[${lot.sku_code}] ${lot.item_name} · Tồn: ${formatQty(lot.qty_on_hand)} ${lot.item_unit}`
          : undefined
      }
      badge={
        lot ? (
          <Badge variant={LOT_QC_STATUS_META[lot.qc_status].variant}>
            {LOT_QC_STATUS_META[lot.qc_status].label}
          </Badge>
        ) : undefined
      }
      footer={
        <Button type="button" variant="outline" onClick={onClose}>
          Đóng
        </Button>
      }
    >
      {lot && (
        <div className="space-y-5">
          {errorMsg && (
            <Alert variant="destructive">
              <AlertCircle className="size-4" />
              <AlertDescription>{errorMsg}</AlertDescription>
            </Alert>
          )}
          {successMsg && (
            <Alert variant="success">
              <CheckCircle2 className="size-4" />
              <AlertDescription>{successMsg}</AlertDescription>
            </Alert>
          )}

          {/* Thông số lô */}
          <div className="grid grid-cols-2 gap-2.5 rounded-md border border-border bg-muted/25 p-3 text-xs sm:grid-cols-3">
            <div>
              <span className="text-muted-foreground">HSD đóng nắp</span>
              <p className="font-semibold text-foreground tabular-nums">
                {formatDateVn(lot.expiry_date)}
              </p>
            </div>
            <div>
              <span className="text-muted-foreground">Ngày mở nắp / HSD mở nắp</span>
              <p className="font-semibold text-foreground tabular-nums">
                {lot.open_date
                  ? `${formatDateVn(lot.open_date)} → ${formatDateVn(lot.open_expiry_date)}`
                  : lot.open_vial_days
                    ? `Chưa mở (${lot.open_vial_days} ngày sau mở)`
                    : "Chưa mở"}
              </p>
            </div>
            <div>
              <span className="text-muted-foreground">Cảnh báo hạn FEFO</span>
              <div className="mt-0.5">
                <Badge variant={EXPIRY_STATUS_META[lot.expiry_status].variant}>
                  {EXPIRY_STATUS_META[lot.expiry_status].label} ({lot.days_until_expiry} ngày)
                </Badge>
              </div>
            </div>
            {showFinancial && (
              <>
                <div>
                  <span className="text-muted-foreground">Đơn giá lô</span>
                  <p className="font-semibold text-foreground tabular-nums">
                    {formatVnd(lot.unit_price)}
                  </p>
                </div>
                <div>
                  <span className="text-muted-foreground">Giá trị tồn hiện tại</span>
                  <p className="font-semibold text-foreground tabular-nums">
                    {formatVnd(lot.line_total_value)}
                  </p>
                </div>
              </>
            )}
            <div>
              <span className="text-muted-foreground">Liên thông XNGTSD (MOD-002)</span>
              <div className="mt-0.5">
                <Badge variant={lot.qc_status === "ACCEPTED" ? "success" : "warning"}>
                  {lot.qc_status === "ACCEPTED" ? "Sẵn sàng liên thông" : "Chưa mở khóa"}
                </Badge>
              </div>
            </div>
          </div>

          {/* Tệp COA đính kèm */}
          <section className="space-y-2">
            <div className="flex items-center justify-between gap-2">
              <h3 className="text-xs font-semibold text-foreground">
                Chứng thư COA & Biên bản kiểm nhập ({lot.evidence_files.length})
              </h3>
              {!isViewer && (
                <label className="inline-flex cursor-pointer items-center gap-1.5 rounded border border-border bg-card px-2.5 py-1 text-xs font-medium text-foreground hover:bg-muted focus-within:ring-2 focus-within:ring-ring">
                  {uploadingCoa ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <Upload className="size-3.5" aria-hidden="true" />
                  )}
                  Tải lên COA (SHA-256)
                  <input
                    type="file"
                    className="sr-only"
                    accept=".pdf,.png,.jpg,.jpeg,.webp,.docx,.xlsx"
                    disabled={uploadingCoa}
                    onChange={(e) => {
                      const f = e.target.files?.[0];
                      if (f) void handleUploadCoa(f);
                      e.target.value = "";
                    }}
                  />
                </label>
              )}
            </div>
            {lot.evidence_files.length === 0 ? (
              <p className="text-xs text-muted-foreground">Chưa đính kèm tệp COA cho lô này.</p>
            ) : (
              <div className="flex flex-wrap gap-1.5">
                {lot.evidence_files.map((f) => (
                  <button
                    key={f.id}
                    type="button"
                    onClick={() => void handleDownloadCoa(f.id)}
                    className="inline-flex items-center gap-1.5 rounded border border-border bg-muted/40 px-2.5 py-1 text-xs font-medium text-primary hover:bg-muted"
                    title={`SHA-256: ${f.sha256}`}
                  >
                    <FileText className="size-3.5" aria-hidden="true" />
                    <span>{f.file_name}</span>
                    <Download className="size-3 opacity-70" aria-hidden="true" />
                  </button>
                ))}
              </div>
            )}
          </section>

          {/* Form duyệt nghiệm thu / Ngừng Sử Dụng (chỉ QA / Trưởng khoa / Lab Admin / Super) */}
          {canApprove && (
            <form
              onSubmit={(e) => {
                e.preventDefault();
                setErrorMsg(null);
                statusMutation.mutate();
              }}
              className="space-y-3 rounded-md border border-border bg-card p-3.5"
            >
              <div className="flex items-center gap-2">
                <ShieldCheck className="size-4 text-primary" aria-hidden="true" />
                <h3 className="text-xs font-semibold text-foreground">
                  Phê duyệt Nghiệm thu / Ngừng Sử Dụng lô (Chương VII 2429-BYT)
                </h3>
              </div>

              <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
                <div className="space-y-1">
                  <Label htmlFor="acc-status">Quyết định trạng thái mới</Label>
                  <Select
                    id="acc-status"
                    value={targetStatus}
                    onChange={(e) => setTargetStatus(e.target.value as LotQcStatus)}
                  >
                    <option value="ACCEPTED">ĐÃ NGHIỆM THU (Mở khóa xuất kho FEFO)</option>
                    <option value="QUARANTINED">Ngừng Sử Dụng (Khóa xuất kho ngay lập tức)</option>
                    <option value="PENDING_ACCEPTANCE">Đưa về CHỜ NGHIỆM THU</option>
                  </Select>
                </div>

                {showFinancial && (
                  <div className="space-y-1">
                    <Label htmlFor="acc-price">Cập nhật đơn giá (VNĐ)</Label>
                    <Input
                      id="acc-price"
                      type="number"
                      min={0}
                      step={1000}
                      value={unitPrice}
                      onChange={(e) => setUnitPrice(e.target.value)}
                    />
                  </div>
                )}

                <div className="space-y-1 sm:col-span-2">
                  <Label htmlFor="acc-reason">
                    Lý do / Kết luận kiểm nhập (ghi Audit Log) <span className="text-destructive">*</span>
                  </Label>
                  <Input
                    id="acc-reason"
                    value={reason}
                    onChange={(e) => setReason(e.target.value)}
                    placeholder="VD: Đạt COA, cảm quan tốt, kết quả kiểm chứng lô mới đạt yêu cầu 2429-BYT"
                    required
                    minLength={3}
                  />
                </div>
              </div>

              <div className="flex justify-end">
                <Button type="submit" size="sm" disabled={statusMutation.isPending}>
                  {statusMutation.isPending ? (
                    <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                  ) : (
                    <ShieldCheck className="size-3.5" aria-hidden="true" />
                  )}
                  Xác nhận quyết định
                </Button>
              </div>
            </form>
          )}

          {/* Đẩy sang Danh mục LOT QC (chỉ hiện cho lô IQC Material đã ACCEPTED) */}
          {lot.is_iqc_material && (
            <section className="space-y-3 rounded-md border border-super/30 bg-super/5 p-3.5">
              <div className="flex items-center justify-between gap-2">
                <div className="flex items-center gap-2">
                  <FlaskConical className="size-4 text-super" aria-hidden="true" />
                  <h3 className="text-xs font-semibold text-foreground">
                    Liên thông Danh mục LOT Nội kiểm IQC
                  </h3>
                </div>
                {lot.pushed_qc_lots.length > 0 && (
                  <Badge variant="super">
                    Đã đẩy {lot.pushed_qc_lots.length} mức:{" "}
                    {lot.pushed_qc_lots.map((q) => q.level).join(", ")}
                  </Badge>
                )}
              </div>

              {lot.qc_status !== "ACCEPTED" ? (
                <p className="text-xs text-muted-foreground">
                  Lô cần được nghiệm thu <strong>ĐÃ NGHIỆM THU (ACCEPTED)</strong> trước khi đẩy sang Danh mục LOT QC.
                </p>
              ) : canApprove ? (
                <div className="grid grid-cols-1 gap-2.5 sm:grid-cols-3">
                  <div className="space-y-1">
                    <Label htmlFor="push-level">Mức nồng độ QC</Label>
                    <Select
                      id="push-level"
                      value={qcLevel}
                      onChange={(e) => setQcLevel(e.target.value as "L1" | "L2" | "L3")}
                    >
                      <option value="L1">Mức 1 (L1)</option>
                      <option value="L2">Mức 2 (L2)</option>
                      <option value="L3">Mức 3 (L3)</option>
                    </Select>
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor="push-dept">Khoa xét nghiệm</Label>
                    <Select
                      id="push-dept"
                      value={qcDepartment}
                      onChange={(e) => setQcDepartment(e.target.value)}
                    >
                      {LAB_DEPARTMENTS.map((d) => (
                        <option key={d.code} value={d.code}>
                          {d.label}
                        </option>
                      ))}
                    </Select>
                  </div>
                  <div className="space-y-1">
                    <Label htmlFor="push-mfr">Hãng sản xuất</Label>
                    <Input
                      id="push-mfr"
                      value={qcManufacturer}
                      onChange={(e) => setQcManufacturer(e.target.value)}
                      placeholder="VD: Bio-Rad / Randox"
                    />
                  </div>
                  <div className="sm:col-span-3 flex justify-end">
                    <Button
                      type="button"
                      size="sm"
                      variant="outline"
                      onClick={() => pushQcMutation.mutate()}
                      disabled={pushQcMutation.isPending}
                    >
                      {pushQcMutation.isPending ? (
                        <Loader2 className="size-3.5 animate-spin" aria-hidden="true" />
                      ) : (
                        <ArrowRightCircle className="size-3.5" aria-hidden="true" />
                      )}
                      Đẩy sang Danh mục LOT QC
                    </Button>
                  </div>
                </div>
              ) : null}
            </section>
          )}
        </div>
      )}
    </RightDrawer>
  );
}

// =============================================================================
// 4. StockTransactionDrawer — Xuất kho FEFO / Mở nắp OPEN_VIAL / Nhập thêm / Hủy / Điều chỉnh
// =============================================================================

interface StockTransactionDrawerProps {
  open: boolean;
  initialTxType: StockTxType;
  initialLotId?: string;
  lots: InventoryLotDto[];
  showFinancial: boolean;
  canApprove: boolean;
  onClose: () => void;
  onSaved: (message: string) => void;
}

export function StockTransactionDrawer({
  open,
  initialTxType,
  initialLotId,
  lots,
  showFinancial,
  canApprove,
  onClose,
  onSaved,
}: StockTransactionDrawerProps) {
  const [recipientName, setRecipientName] = React.useState("");
  const [txType, setTxType] = React.useState<StockTxType>(initialTxType);
  const [lotId, setLotId] = React.useState("");
  const [qtyInput, setQtyInput] = React.useState("1");
  const [adjustDirection, setAdjustDirection] = React.useState<"PLUS" | "MINUS">("MINUS");
  const [openVialOverride, setOpenVialOverride] = React.useState("");
  const [unitPriceSnap, setUnitPriceSnap] = React.useState("");
  const [refCode, setRefCode] = React.useState("");
  const [reason, setReason] = React.useState("");
  const [errorMsg, setErrorMsg] = React.useState<string | null>(null);

  const fefoEligibleLots = React.useMemo(
    () =>
      lots
        .filter((l) => l.can_export)
        .sort((a, b) => a.effective_expiry_date.localeCompare(b.effective_expiry_date)),
    [lots],
  );

  const blockedLots = React.useMemo(
    () => lots.filter((l) => !l.can_export && l.qty_on_hand > 0),
    [lots],
  );

  const isFefoStrictMode = txType === "EXPORT" || txType === "OPEN_VIAL";
  const prevOpenRef = React.useRef(false);

  React.useEffect(() => {
    const justOpened = open && !prevOpenRef.current;
    prevOpenRef.current = open;
    if (!justOpened) return;
    setErrorMsg(null);
    setTxType(initialTxType);
    const defaultList =
      initialTxType === "EXPORT" || initialTxType === "OPEN_VIAL" ? fefoEligibleLots : lots;
    const validInitial =
      initialLotId && defaultList.some((l) => l.id === initialLotId)
        ? initialLotId
        : defaultList[0]?.id ?? "";
    setLotId(validInitial);
    const selected = lots.find((l) => l.id === validInitial);
    setOpenVialOverride(
      selected && !selected.open_date && selected.open_vial_days
        ? String(selected.open_vial_days)
        : "",
    );
    setQtyInput("1");
    setAdjustDirection("MINUS");
    setUnitPriceSnap("");
    setRefCode("");
    setReason("");
    setRecipientName("");
  }, [open, initialTxType, initialLotId, fefoEligibleLots, lots]);

  const selectedLot = React.useMemo(() => lots.find((l) => l.id === lotId) ?? null, [lots, lotId]);

  const mutation = useMutation({
    mutationFn: async () => {
      if (!lotId) throw new Error("Vui lòng chọn lô hợp lệ để thực hiện giao dịch.");
      const num = Number.parseFloat(qtyInput);
      if (Number.isNaN(num) || num < 0) {
        throw new Error("Số lượng phải là số không âm hợp lệ.");
      }
      if (txType !== "OPEN_VIAL" && num <= 0) {
        throw new Error("Số lượng giao dịch phải lớn hơn 0.");
      }

      let qtyDelta: number;
      if (txType === "IMPORT") {
        qtyDelta = num;
      } else if (txType === "EXPORT" || txType === "DISCARD" || txType === "OPEN_VIAL") {
        qtyDelta = num === 0 ? 0 : -num;
      } else {
        qtyDelta = adjustDirection === "PLUS" ? num : -num;
      }

      const parsedPrice = showFinancial
        ? parseOptionalNonNegativeNumber(unitPriceSnap, "Đơn giá giao dịch")
        : undefined;

      return apiClient.createStockTransaction({
        lot_id: lotId,
        tx_type: txType,
        qty_delta: qtyDelta,
        ...(parsedPrice !== undefined ? { unit_price_snapshot: parsedPrice } : {}),
        ...(txType === "OPEN_VIAL" &&
        !selectedLot?.open_date &&
        openVialOverride.trim() !== ""
          ? { open_vial_days_override: Number.parseInt(openVialOverride, 10) }
          : {}),
        ref_code: refCode.trim() || null,
        recipient_name: txType === "EXPORT" ? recipientName.trim() || null : null,
        reason: reason.trim() || null,
      });
    },
    onSuccess: (res) => {
      const openNote =
        txType === "OPEN_VIAL" && res.lot_open_expiry_date
          ? ` · Hạn mở nắp: ${formatDateVn(res.lot_open_expiry_date)}`
          : "";
      const txLabel = STOCK_TX_TYPE_META[res.transaction.tx_type]?.label ?? res.transaction.tx_type;
      onSaved(
        `Đã ghi phiếu ${txLabel} cho lô ${res.transaction.lot_number} (tồn sau GD: ${formatQty(res.lot_qty_on_hand)} ${res.transaction.item_unit}${openNote}).`,
      );
      onClose();
    },
    onError: (err) => {
      setErrorMsg(
        err instanceof ApiError
          ? err.detail
          : err instanceof Error
            ? err.message
            : "Không thể ghi giao dịch kho.",
      );
    },
  });

  const blockReasonText = (l: InventoryLotDto): string => {
    if (l.qc_status === "PENDING_ACCEPTANCE") return "CHỜ NGHIỆM THU";
    if (l.qc_status === "QUARANTINED") return "Ngừng Sử Dụng";
    if (l.expiry_status === "EXPIRED") return "HẾT HẠN";
    return "KHÔNG KHẢ DỤNG";
  };

  return (
    <RightDrawer
      open={open}
      onClose={onClose}
      size="lg"
      title={
        txType === "EXPORT"
          ? "Xuất kho theo nguyên tắc FEFO"
          : txType === "OPEN_VIAL"
            ? "Mở nắp lọ sử dụng (OPEN_VIAL)"
            : "Ghi sổ giao dịch kho bất biến"
      }
      description="Sổ thẻ kho 2429-BYT bất biến 3 lớp (chỉ ghi thêm). FEFO tự động ưu tiên lô ĐÃ NGHIỆM THU có hạn sử dụng gần nhất."
      footer={
        <>
          <Button type="button" variant="outline" onClick={onClose} disabled={mutation.isPending}>
            Hủy
          </Button>
          <Button
            type="submit"
            form="mod014-stock-tx-form"
            disabled={mutation.isPending || !lotId}
          >
            {mutation.isPending ? (
              <Loader2 className="size-4 animate-spin" aria-hidden="true" />
            ) : (
              <Save className="size-4" aria-hidden="true" />
            )}
            Ghi sổ giao dịch
          </Button>
        </>
      }
    >
      <form
        id="mod014-stock-tx-form"
        onSubmit={(e) => {
          e.preventDefault();
          setErrorMsg(null);
          mutation.mutate();
        }}
        className="space-y-4"
      >
        {errorMsg && (
          <Alert variant="destructive">
            <AlertCircle className="size-4" />
            <AlertTitle>Hệ thống FEFO từ chối giao dịch</AlertTitle>
            <AlertDescription>{errorMsg}</AlertDescription>
          </Alert>
        )}

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          <div className="space-y-1">
            <Label htmlFor="tx-type">Loại phiếu kho</Label>
            <Select
              id="tx-type"
              value={txType}
              onChange={(e) => {
                const next = e.target.value as StockTxType;
                setTxType(next);
                const list = next === "EXPORT" || next === "OPEN_VIAL" ? fefoEligibleLots : lots;
                if (!list.some((l) => l.id === lotId)) {
                  setLotId(list[0]?.id ?? "");
                }
              }}
            >
              <option value="EXPORT">Xuất kho FEFO (EXPORT)</option>
              <option value="OPEN_VIAL">Mở nắp lọ (OPEN_VIAL)</option>
              {canApprove && <option value="IMPORT">Nhập bổ sung vào lô (IMPORT)</option>}
              {canApprove && <option value="DISCARD">Hủy hàng hỏng / hết hạn (DISCARD)</option>}
              {canApprove && <option value="ADJUST">Điều chỉnh kiểm kê (ADJUST)</option>}
            </Select>
          </div>

          <div className="space-y-1">
            <Label htmlFor="tx-ref">Số phiếu / Chứng từ</Label>
            <Input
              id="tx-ref"
              value={refCode}
              onChange={(e) => setRefCode(e.target.value)}
              placeholder="VD: PXK-2026-102"
              maxLength={64}
            />
          </div>

          <div className="space-y-1 sm:col-span-2">
            {txType === "EXPORT" && <div className="mb-3 space-y-1">
              <Label htmlFor="tx-recipient">Người nhận</Label>
              <Input id="tx-recipient" value={recipientName} maxLength={150} onChange={(event) => setRecipientName(event.target.value)} />
            </div>}
            <Label htmlFor="tx-lot">
              Chọn Lô hàng{" "}
              {isFefoStrictMode && (
                <span className="text-success font-normal">
                  (Tự sắp xếp ưu tiên FEFO — HSD gần nhất lên đầu)
                </span>
              )}
            </Label>
            <Select
              id="tx-lot"
              value={lotId}
              onChange={(e) => {
                setLotId(e.target.value);
                const found = lots.find((l) => l.id === e.target.value);
                setOpenVialOverride(
                  found && !found.open_date && found.open_vial_days
                    ? String(found.open_vial_days)
                    : "",
                );
              }}
              required
            >
              <option value="">— Chọn lô —</option>
              {isFefoStrictMode ? (
                <>
                  {fefoEligibleLots.map((l) => (
                    <option key={l.id} value={l.id}>
                      {l.fefo_rank === 1 ? "★ #1 FEFO · " : `#${l.fefo_rank ?? "-"} · `}
                      [{l.sku_code}] {l.item_name} — Lô {l.lot_number} (Tồn:{" "}
                      {formatQty(l.qty_on_hand)} {l.item_unit} · HSD:{" "}
                      {formatDateVn(l.effective_expiry_date)})
                    </option>
                  ))}
                  {blockedLots.map((l) => (
                    <option key={l.id} value={l.id} disabled>
                      [KHÓA · {blockReasonText(l)}] [{l.sku_code}] {l.item_name} — Lô{" "}
                      {l.lot_number} (Tồn: {formatQty(l.qty_on_hand)})
                    </option>
                  ))}
                </>
              ) : (
                lots.map((l) => (
                  <option key={l.id} value={l.id}>
                    [{l.sku_code}] {l.item_name} — Lô {l.lot_number} (Tồn:{" "}
                    {formatQty(l.qty_on_hand)} {l.item_unit} · {LOT_QC_STATUS_META[l.qc_status].label})
                  </option>
                ))
              )}
            </Select>
          </div>
        </div>

        {/* Gợi ý FEFO & cảnh báo lô bị khóa */}
        {isFefoStrictMode && fefoEligibleLots.length === 0 && (
          <Alert variant="warning">
            <Lock className="size-4" />
            <AlertTitle>Chưa có lô hợp lệ để xuất FEFO</AlertTitle>
            <AlertDescription>
              Mọi lô hiện tại đều đang ở trạng thái CHỜ NGHIỆM THU, Ngừng Sử Dụng, HẾT HẠN hoặc hết tồn kho.
              Vui lòng duyệt nghiệm thu sang ĐÃ NGHIỆM THU (ACCEPTED) trước khi xuất kho.
            </AlertDescription>
          </Alert>
        )}

        {selectedLot && (
          <div className="flex flex-wrap items-center justify-between gap-2 rounded-md border border-border bg-muted/30 px-3 py-2 text-xs">
            <div className="flex flex-wrap items-center gap-2">
              {selectedLot.fefo_rank === 1 && (
                <Badge variant="success">Ưu tiên #1 FEFO</Badge>
              )}
              <span className="font-semibold text-foreground">
                Lô {selectedLot.lot_number}
              </span>
              <span className="text-muted-foreground tabular-nums">
                Tồn hiện tại:{" "}
                <strong className="text-foreground">
                  {formatQty(selectedLot.qty_on_hand)} {selectedLot.item_unit}
                </strong>
              </span>
            </div>
            <span className="text-muted-foreground tabular-nums">
              HSD hiệu lực: <strong className="text-foreground">{formatDateVn(selectedLot.effective_expiry_date)}</strong>
            </span>
          </div>
        )}

        <div className="grid grid-cols-1 gap-3 sm:grid-cols-2">
          {txType === "ADJUST" && (
            <div className="space-y-1">
              <Label htmlFor="tx-adj-dir">Chiều điều chỉnh</Label>
              <Select
                id="tx-adj-dir"
                value={adjustDirection}
                onChange={(e) => setAdjustDirection(e.target.value as "PLUS" | "MINUS")}
              >
                <option value="MINUS">Giảm tồn kho (-)</option>
                <option value="PLUS">Tăng tồn kho (+)</option>
              </Select>
            </div>
          )}

          <div className="space-y-1">
            <Label htmlFor="tx-qty">
              {txType === "OPEN_VIAL"
                ? "Số lượng trừ kho khi mở nắp (có thể bằng 0)"
                : "Số lượng giao dịch"}{" "}
              <span className="text-destructive">*</span>
            </Label>
            <Input
              id="tx-qty"
              type="number"
              min={txType === "OPEN_VIAL" ? 0 : 0.01}
              step="0.01"
              value={qtyInput}
              onChange={(e) => setQtyInput(e.target.value)}
              required
            />
          </div>

          {txType === "OPEN_VIAL" && (
            selectedLot?.open_date ? (
              <div className="space-y-1">
                <Label>Hạn dùng sau mở nắp (đã chốt)</Label>
                <p className="rounded-md border border-border bg-muted/30 px-2.5 py-2 text-xs text-muted-foreground tabular-nums">
                  Đã mở nắp từ {formatDateVn(selectedLot.open_date)} · Hạn hiệu lực{" "}
                  <strong className="font-semibold text-foreground">
                    {formatDateVn(selectedLot.open_expiry_date)}
                  </strong>
                </p>
              </div>
            ) : (
              <div className="space-y-1">
                <Label htmlFor="tx-open-days">Hạn dùng sau mở nắp (số ngày)</Label>
                <Input
                  id="tx-open-days"
                  type="number"
                  min={1}
                  max={
                    !canApprove && selectedLot?.open_vial_days
                      ? selectedLot.open_vial_days
                      : 3650
                  }
                  value={openVialOverride}
                  onChange={(e) => setOpenVialOverride(e.target.value)}
                  placeholder="VD: 14 ngày (tự tính ngày hết hạn mở nắp)"
                />
              </div>
            )
          )}

          {showFinancial && txType === "IMPORT" && (
            <div className="space-y-1">
              <Label htmlFor="tx-price">Đơn giá nhập (VNĐ — bỏ trống để giữ giá lô)</Label>
              <Input
                id="tx-price"
                type="number"
                min={0}
                step={1000}
                value={unitPriceSnap}
                onChange={(e) => setUnitPriceSnap(e.target.value)}
              />
            </div>
          )}

          <div className="space-y-1 sm:col-span-2">
            <Label htmlFor="tx-reason">
              Lý do / Mục đích sử dụng{" "}
              {(txType === "DISCARD" || txType === "ADJUST") && (
                <span className="text-destructive">* (Bắt buộc)</span>
              )}
            </Label>
            <Input
              id="tx-reason"
              value={reason}
              onChange={(e) => setReason(e.target.value)}
              placeholder="VD: Xuất hóa chất chạy máy sinh hóa AU680 ca sáng"
              required={txType === "DISCARD" || txType === "ADJUST"}
            />
          </div>
        </div>
      </form>
    </RightDrawer>
  );
}
