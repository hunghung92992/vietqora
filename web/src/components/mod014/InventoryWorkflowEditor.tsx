import * as React from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import type { EquipmentDto, InventoryItemDto, InventoryLotDto } from "@/lib/types";
import {
  incidentTypes, returnReasons, warehouseToday,
  type WarehouseRecord, type WarehouseRecordKind, type WarehouseValues,
} from "./inventoryWorkflow";

interface Props {
  kind: WarehouseRecordKind;
  items: InventoryItemDto[];
  lots: InventoryLotDto[];
  equipment: EquipmentDto[];
  initialLot?: InventoryLotDto;
  source?: WarehouseRecord;
  fullName?: string;
  busy: boolean;
  onSave: (date: string, payload: WarehouseValues) => void;
}

export function WarehouseField({ label, children }: { label: string; children: React.ReactNode }) {
  return <label className="grid min-w-0 gap-1 text-sm font-medium">{label}{children}</label>;
}

function Text({
  name, label, optional = false, defaultValue, type = "text", maxLength = 150,
}: { name: string; label: string; optional?: boolean; defaultValue?: string; type?: string; maxLength?: number }) {
  return <WarehouseField label={label}>
    <Input name={name} type={type} defaultValue={defaultValue} maxLength={maxLength} required={!optional} className="min-w-0 text-base sm:text-sm" />
  </WarehouseField>;
}

function Area({ name, label, optional = false, maxLength = 500 }: {
  name: string; label: string; optional?: boolean; maxLength?: number;
}) {
  return <WarehouseField label={label}>
    <textarea name={name} required={!optional} maxLength={maxLength} rows={2} className="w-full rounded-md border border-input bg-background p-2 text-base sm:text-sm" />
  </WarehouseField>;
}

function Choice({ name, label, options, optional = false, defaultValue, onChange }: {
  name: string; label: string; options: [string, string][]; optional?: boolean; defaultValue?: string; onChange?: (value: string) => void;
}) {
  return <WarehouseField label={label}>
    <Select name={name} required={!optional} defaultValue={defaultValue ?? ""} onChange={(e) => onChange?.(e.target.value)} className="min-w-0 text-base sm:text-sm">
      <option value="">{optional ? "—" : "Chọn"}</option>
      {options.map(([key, text]) => <option value={key} key={key}>{text}</option>)}
    </Select>
  </WarehouseField>;
}

function Qty({ name, label, min = "0", step = "0.01", onChange }: {
  name: string; label: string; min?: string; step?: string; onChange?: (value: string) => void;
}) {
  return <WarehouseField label={label}>
    <Input name={name} required type="number" min={min || undefined} step={step} inputMode="decimal"
      onChange={(e) => onChange?.(e.target.value)} className="min-w-0 tabular-nums text-base sm:text-sm" />
  </WarehouseField>;
}

const resultOptions: [string, string][] = [["yes", "Đạt"], ["no", "Không đạt"]];
const grid = "grid min-w-0 gap-3 sm:grid-cols-2";

function RowButtons({ count, min = 1, max, onChange, label }: {
  count: number; min?: number; max: number; onChange: (count: number) => void; label: string;
}) {
  return <div className="flex flex-wrap gap-2">
    {count < max && <Button type="button" variant="outline" size="sm" onClick={() => onChange(count + 1)}>Thêm {label}</Button>}
    {count > min && <Button type="button" variant="ghost" size="sm" onClick={() => onChange(count - 1)}>Bỏ {label} cuối</Button>}
  </div>;
}

function ComparisonRuns({ index }: { index: number }) {
  const [runs, setRuns] = React.useState(3);
  const [tea, setTea] = React.useState("");
  const [pairs, setPairs] = React.useState<Record<string, string>>({});
  const prefix = `m${index}_`;
  const save = (key: string, value: string) => setPairs((current) => ({ ...current, [key]: value }));
  const results = Array.from({ length: runs }, (_, run) => pairs[`new${run}`]);
  const mean = results.reduce((sum, value) => sum + Number(value) / runs, 0);
  const squares = results.reduce((sum, value) => sum + (Number(value) - mean) ** 2, 0);
  const cv = Math.sqrt(squares / (runs - 1)) / mean * 100;
  const limit = Number(tea) / 2;
  return <fieldset className="grid min-w-0 gap-3 rounded-md border p-3">
    <legend className="px-1 text-sm font-semibold">Thông số {index + 1}</legend>
    <input type="hidden" name={prefix + "runs"} value={runs} />
    <div className={grid}>
      <Text name={prefix + "parameter"} label="Thông số" />
      <Text name={prefix + "unit"} label="Đơn vị đo" maxLength={40} />
      <Qty name={prefix + "tea"} label="TEa (%)" min="0.000001" step="any" onChange={setTea} />
    </div>
    {Array.from({ length: runs }, (_, run) =>
      <fieldset className="grid min-w-0 gap-2 border-t pt-2" key={run}>
        <legend className="pr-2 text-xs font-semibold">Lần chạy {run + 1}</legend>
        <div className={grid}>
          <Qty name={`${prefix}old${run}`} label="Kết quả lô cũ" min="" step="any" />
          <Qty name={`${prefix}new${run}`} label="Kết quả lô mới" min="" step="any" onChange={(value) => save(`new${run}`, value)} />
        </div>
      </fieldset>
    )}
    {results.every(Boolean) && limit > 0 && mean > 0 && Number.isFinite(cv) &&
      <p className="text-xs tabular-nums">CV% LOT {cv.toLocaleString("vi-VN", { maximumFractionDigits: 4 })}% · ½ TEa {limit}% · {cv < limit ? "Đạt" : "Không đạt"}</p>}
    <RowButtons count={runs} min={3} max={12} onChange={setRuns} label="lần chạy" />
  </fieldset>;
}

export function InventoryWorkflowEditor({ kind, items, lots, equipment, initialLot, source, fullName, busy, onSave }: Props) {
  const [lines, setLines] = React.useState(1);
  const [members, setMembers] = React.useState(1);
  const [parameters, setParameters] = React.useState(1);
  const [newLot, setNewLot] = React.useState(initialLot?.id ?? "");
  const [itemId, setItemId] = React.useState("");
  const [formError, setFormError] = React.useState("");
  const itemOptions: [string, string][] = items.map((item) => [item.id, `${item.sku_code} · ${item.name}`]);
  const lotOptions = (data: InventoryLotDto[]): [string, string][] =>
    data.map((lot) => [lot.id, `${lot.item_name} · ${lot.lot_number}`]);
  const selectedNew = lots.find((lot) => lot.id === newLot);
  const availableLots = lots.filter((lot) => lot.qty_on_hand > 0);
  const equipmentId = items.find((item) => item.id === selectedNew?.item_id)?.equipment_id ?? undefined;

  function submit(event: React.FormEvent<HTMLFormElement>) {
    event.preventDefault();
    if (busy) return;
    setFormError("");
    const data = new FormData(event.currentTarget);
    const text = (key: string) => String(data.get(key) ?? "").trim();
    const yes = (key: string) => text(key) === "yes";
    const qty = (key: string) => Number(text(key));
    let payload: WarehouseValues;
    switch (kind) {
      case "receipt":
        payload = {
          request_code: text("request_code"), pharmacy_issue_code: text("pharmacy_issue_code"),
          inspector_name: text("inspector_name"), deliverer_name: text("deliverer_name"), overall_passed: yes("overall_passed"),
          lines: Array.from({ length: lines }, (_, i) => ({
            item_id: text(`item${i}`), qty_requested: qty(`requested${i}`), qty_issued: qty(`issued${i}`),
            lot_number: text(`lot${i}`), expiry_date: text(`expiry${i}`), transport_temp_status: text(`temp${i}`),
            integrity_passed: yes(`integrity${i}`), expiry_passed: yes(`expiry_pass${i}`), note: text(`note${i}`),
          })),
        };
        break;
      case "comparison": {
        const groups = Array.from({ length: parameters }, (_, i) => ({
          key: `m${i}_`,
          parameter: text(`m${i}_parameter`),
          unit: text(`m${i}_unit`),
        }));
        if (new Set(groups.map(({ parameter, unit }) => JSON.stringify([parameter, unit]))).size !== groups.length) {
          setFormError("Thông số và đơn vị đo bị trùng. Hãy thêm lần chạy vào thông số đã nhập.");
          return;
        }
        payload = {
          new_lot_id: text("new_lot"), old_lot_id: text("old_lot"), equipment_id: text("equipment"),
          evaluator_name: text("evaluator"), conclusion: text("conclusion"),
          measurements: groups.flatMap(({ key, parameter, unit }) =>
            Array.from({ length: qty(key + "runs") }, (_, run) => ({
              parameter_name: parameter, unit, tea_pct: qty(key + "tea"),
              old_lot_result: qty(key + "old" + run), new_lot_result: qty(key + "new" + run),
            })),
          ),
        };
        break;
      }
      case "preparation":
        payload = {
          item_id: text("item") || null, reagent_name: text("reagent_name"), formula_guide: text("formula_guide"),
          volume_or_qty: text("volume_or_qty"), prepared_by: text("prepared_by"), checked_by: text("checked_by"), note: text("note"),
        };
        break;
      default: {
        const lotLines = source ? [] : Array.from({ length: lines }, (_, i) => ({
          lot_id: text(`lot${i}`), qty: qty(`qty${i}`), note: text(`note${i}`),
        }));
        payload = kind === "return" ? { reason: text("reason"), note: text("note"), lines: lotLines } : {
          time: text("time"), resolution: text("resolution"), incident_type: text("incident_type"), lines: lotLines,
          council: Array.from({ length: members }, (_, i) => ({ name: text(`member${i}`), position: text(`position${i}`) })),
        };
      }
    }
    onSave(text("date"), payload);
  }

  return <form className="space-y-4" onSubmit={submit}>
    <Text name="date" label={kind === "receipt" ? "Ngày nhận" : kind === "preparation" ? "Ngày pha" : kind === "return" ? "Ngày trả" : "Ngày lập"} type="date" defaultValue={warehouseToday()} />
    {kind === "receipt" && <>
      <div className={grid}>
        <Text name="request_code" label="Số phiếu lĩnh" maxLength={64} />
        <Text name="pharmacy_issue_code" label="Số phiếu Khoa Dược" maxLength={64} />
        <Text name="inspector_name" label="Người kiểm tra" defaultValue={fullName} />
        <Text name="deliverer_name" label="Người giao" />
      </div>
      {Array.from({ length: lines }, (_, i) => <fieldset key={i} className={`${grid} rounded-md border p-3`}>
        <legend className="px-1 text-sm font-semibold">Mặt hàng {i + 1}</legend>
        <Choice name={`item${i}`} label="Mặt hàng" options={itemOptions} />
        <Text name={`lot${i}`} label="Số lô" maxLength={100} />
        <Qty name={`requested${i}`} label="Số lượng yêu cầu" min="0.01" />
        <Qty name={`issued${i}`} label="Số lượng phát" />
        <Text name={`expiry${i}`} label="Hạn sử dụng" type="date" />
        <Choice name={`temp${i}`} label="Nhiệt độ vận chuyển" options={[["COLD", "Lạnh"], ["AMBIENT", "Thường"]]} />
        <Choice name={`integrity${i}`} label="Tình trạng nguyên vẹn" options={resultOptions} />
        <Choice name={`expiry_pass${i}`} label="Kiểm tra hạn dùng" options={resultOptions} />
        <Area name={`note${i}`} label="Ghi chú" optional />
      </fieldset>)}
      <RowButtons count={lines} max={100} onChange={setLines} label="mặt hàng" />
      <Choice name="overall_passed" label="Kết luận nhận hàng" options={resultOptions} />
    </>}
    {kind === "comparison" && <>
      <div className={grid}>
        <Choice name="new_lot" label="Lô mới" options={lotOptions(lots.filter((lot) => lot.qc_status !== "QUARANTINED" && lot.expiry_date >= warehouseToday()))}
          defaultValue={newLot} onChange={setNewLot} />
        <Choice key={newLot} name="old_lot" label="Lô cũ đang dùng" options={lotOptions(availableLots.filter((lot) => lot.item_id === selectedNew?.item_id && lot.id !== newLot && lot.can_export))} />
        <Choice key={equipmentId ?? "equipment"} name="equipment" label="Máy phân tích" options={equipment.filter((machine) => !equipmentId || machine.id === equipmentId).map((machine) => [machine.id, machine.name])} defaultValue={equipmentId} />
        <Text name="evaluator" label="Người đánh giá" defaultValue={fullName} />
      </div>
      <p className="text-xs text-muted-foreground">Nhập ít nhất 3 lần chạy song song cho mỗi thông số. CV% LOT được tính từ độ lệch chuẩn mẫu và trung bình của các kết quả lô mới.</p>
      {Array.from({ length: parameters }, (_, index) => <ComparisonRuns key={index} index={index} />)}
      <RowButtons count={parameters} max={10} onChange={setParameters} label="thông số" />
      <Area name="conclusion" label="Ghi chú kết luận" optional />
    </>}
    {kind === "preparation" && <>
      <Choice name="item" label="Mặt hàng trong danh mục (nếu có)" options={itemOptions} optional onChange={setItemId} />
      {!itemId && <Text name="reagent_name" label="Tên hóa chất" maxLength={200} />}
      <Area name="formula_guide" label="Công thức / hướng dẫn" maxLength={1500} />
      <Text name="volume_or_qty" label="Thể tích / số lượng" maxLength={100} />
      <div className={grid}><Text name="prepared_by" label="Người pha" defaultValue={fullName} /><Text name="checked_by" label="Người kiểm soát" /></div>
      <Area name="note" label="Ghi chú" optional />
    </>}
    {kind === "incident" && <>
      <div className={grid}>
        <Text name="time" label="Giờ lập" type="time" />
        <Choice name="incident_type" label="Tình trạng" defaultValue={initialLot?.expiry_status === "EXPIRED" ? "EXPIRED" : undefined} options={Object.entries(incidentTypes)} />
      </div>
      {Array.from({ length: members }, (_, i) => <fieldset key={i} className={`${grid} rounded-md border p-3`}>
        <legend className="px-1 text-sm font-semibold">Thành viên hội đồng {i + 1}</legend>
        <Text name={`member${i}`} label="Họ tên" />
        <Text name={`position${i}`} label="Chức vụ" maxLength={100} />
      </fieldset>)}
      <RowButtons count={members} max={5} onChange={setMembers} label="thành viên" />
      <Area name="resolution" label="Biện pháp xử lý" maxLength={1000} />
    </>}
    {kind === "return" && <>
      <Choice name="reason" label="Lý do trả" options={source?.kind === "receipt" ? [["FAILED_RECEIPT", returnReasons.FAILED_RECEIPT]] : Object.entries(returnReasons)}
        defaultValue={source?.kind === "receipt" ? "FAILED_RECEIPT" : source?.payload.incident_type === "EXPIRED" ? "EXPIRED" : undefined} />
      <Area name="note" label="Ghi chú phiếu trả" optional />
      {source && <p className="text-sm text-muted-foreground">Mặt hàng được lấy từ hồ sơ nguồn đã lưu.</p>}
    </>}
    {(kind === "incident" || kind === "return") && !source && <>
      {Array.from({ length: lines }, (_, i) => <fieldset key={i} className={`${grid} rounded-md border p-3`}>
        <legend className="px-1 text-sm font-semibold">Lô hàng {i + 1}</legend>
        <Choice name={`lot${i}`} label="Lô hàng" options={lotOptions(availableLots)} defaultValue={i === 0 ? initialLot?.id : undefined} />
        <Qty name={`qty${i}`} label="Số lượng" min="0.01" />
        <Area name={`note${i}`} label="Ghi chú lô" optional />
      </fieldset>)}
      <RowButtons count={lines} max={100} onChange={setLines} label="lô hàng" />
    </>}
    {formError && <p role="alert" className="text-sm text-destructive">{formError}</p>}
    <Button type="submit" disabled={busy}>{busy ? "Đang lưu…" : "Lưu hồ sơ"}</Button>
  </form>;
}
