import * as React from "react";
import { useInfiniteQuery, useQuery, useQueryClient } from "@tanstack/react-query";
import { ChevronDown, Download, Settings2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { useAuth } from "@/contexts/auth-context";
import { ApiError, apiClient } from "@/lib/api";
import type { InventoryItemDto, InventoryLotDto } from "@/lib/types";
import { formatDateVn, formatQty, formatVnd } from "./constants";
import { InventoryWorkflowEditor, WarehouseField } from "./InventoryWorkflowEditor";
import {
  approveWarehouseRecord, createWarehouseRecord, incidentTypes, returnReasons, saveWarehouseTemplateConfig,
  valuesList, warehouseFormCodes, warehouseLedger, warehouseMonthlyReport, warehousePreparationRegister,
  warehouseRecordCursor, warehouseRecordPageSize, warehouseRecords, warehouseTemplateConfig, warehouseText, warehouseToday,
  type WarehouseForm, type WarehouseRecord, type WarehouseRecordKind,
} from "./inventoryWorkflow";
import type { WarehouseExportInput } from "./inventoryDocxExport";
import "./inventoryWarehouseWorkflow.css";

const recordLabels: Record<WarehouseRecordKind, string> = {
  receipt: "Kiểm tra hàng hóa (BM.01)",
  comparison: "So sánh lô mới (BM.02)",
  preparation: "Pha chế hóa chất (BM.05)",
  incident: "Biên bản mất/hỏng/vỡ (14D/BV-01)",
  return: "Phiếu trả lại Khoa Dược (05D/BV-01)",
};

const reportLabels = {
  "BM.06": "Báo cáo sử dụng & tồn kho tháng (BM.06)",
  "BM.03": "Sổ xuất & mở hộp HCSP (BM.03)",
  "BM.04": "Sổ xuất vật tư tiêu hao (BM.04)",
  "BM.05": "Sổ pha chế / hoàn nguyên (BM.05)",
} as const;
type Report = keyof typeof reportLabels;

export type WarehousePanel =
  | { kind: WarehouseRecordKind; initialLot?: InventoryLotDto; source?: WarehouseRecord }
  | { kind: Report }
  | { kind: "config" };

const menu = [
  ["BM.06", reportLabels["BM.06"]], ["BM.03", reportLabels["BM.03"]], ["BM.04", reportLabels["BM.04"]],
  ["BM.05", reportLabels["BM.05"]], ["incident", recordLabels.incident], ["return", recordLabels.return],
] as const;

function errorMessage(error: unknown) {
  return error instanceof ApiError ? error.detail : error instanceof Error ? error.message : "Không thể xử lý hồ sơ Kho.";
}

function useWarehouseDownload() {
  const active = React.useRef<symbol | null>(null);
  const [busy, setBusy] = React.useState(false);
  const [error, setError] = React.useState("");
  const reset = React.useCallback(() => {
    active.current = null;
    setBusy(false);
    setError("");
  }, []);
  React.useEffect(() => () => { active.current = null; }, []);

  async function download(load: () => Promise<WarehouseExportInput> | WarehouseExportInput) {
    if (active.current) return;
    const request = Symbol();
    active.current = request;
    setBusy(true);
    setError("");
    try {
      const input = await load();
      if (active.current !== request) return;
      const { buildInventoryDocx, inventoryDocxFilename } = await import("./inventoryDocxExport");
      const blob = await buildInventoryDocx(input);
      if (active.current !== request) return;
      const url = URL.createObjectURL(blob);
      const link = document.createElement("a");
      link.href = url;
      link.download = inventoryDocxFilename(input);
      document.body.append(link);
      link.click();
      link.remove();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (error) {
      if (active.current === request) setError(errorMessage(error));
    } finally {
      if (active.current === request) {
        active.current = null;
        setBusy(false);
      }
    }
  }
  return { download, busy, error, reset };
}

export function InventoryWarehouseCardButton({ item, canViewFinancial }: {
  item: InventoryItemDto; canViewFinancial: boolean;
}) {
  const { me } = useAuth();
  const { download, busy, error, reset } = useWarehouseDownload();
  React.useEffect(reset, [item.id, me?.tenant.id, canViewFinancial, reset]);
  return <div className="min-w-0">
    <Button type="button" variant="outline" size="sm" disabled={busy} onClick={() => void download(async () => ({
      form: "04D", config: warehouseTemplateConfig(me?.tenant), canViewFinancial, date: warehouseToday(),
      number: item.sku_code, record: { ...item }, rows: await warehouseLedger({ item_id: item.id }),
    }))}>
      <Download className="size-4" aria-hidden="true" /> Xuất Thẻ kho 04D/BV-01
    </Button>
    {error && <p role="alert" className="mt-1 text-sm text-destructive">{error}</p>}
  </div>;
}

export function InventoryWarehouseToolbar({ canApprove, onOpen }: {
  canApprove: boolean; onOpen: (panel: WarehousePanel) => void;
}) {
  const id = React.useId();
  const panel = React.useRef<HTMLDivElement>(null);
  const nativePopover = typeof HTMLElement !== "undefined" && "showPopover" in HTMLElement.prototype;
  const [fallbackOpen, setFallbackOpen] = React.useState(false);
  const close = () => {
    if (nativePopover) panel.current?.hidePopover();
    else setFallbackOpen(false);
  };
  const actions = menu.map(([kind, label]) => <button key={kind} type="button"
    className="block min-h-11 w-full rounded-sm px-3 py-2 text-left text-sm hover:bg-muted focus-visible:outline focus-visible:outline-2 focus-visible:outline-primary"
    onClick={() => { close(); onOpen({ kind }); }}>{label}</button>);
  return <div className="flex min-w-0 flex-wrap items-center gap-2">
    <Button type="button" size="sm" variant="outline"
      {...(nativePopover ? { popoverTarget: id } : { "aria-expanded": fallbackOpen, "aria-controls": id, onClick: () => setFallbackOpen(!fallbackOpen) })}>
      Xuất biểu mẫu Kho <ChevronDown className="size-4" aria-hidden="true" />
    </Button>
    {nativePopover
      ? <div id={id} ref={panel} popover="auto" className="warehouse-export-popover rounded-md border bg-card p-1 shadow-md">{actions}</div>
      : <div id={id} hidden={!fallbackOpen} className="w-full rounded-md border bg-card p-1"
          onKeyDown={(e) => { if (e.key === "Escape") close(); }}>{actions}</div>}
    {canApprove && <Button type="button" variant="outline" size="sm" onClick={() => onOpen({ kind: "config" })}>
      <Settings2 className="size-4" aria-hidden="true" /> Cấu hình mẫu Kho
    </Button>}
  </div>;
}

export function InventoryWarehousePanel({ panel, onOpen, onClose, items, lots, isViewer, canApprove, canViewFinancial }: {
  panel: WarehousePanel; onOpen: (panel: WarehousePanel) => void; onClose: () => void;
  items: InventoryItemDto[]; lots: InventoryLotDto[]; isViewer: boolean; canApprove: boolean; canViewFinancial: boolean;
}) {
  if (panel.kind === "config") return canApprove ? <WarehouseConfigPanel onClose={onClose} /> : null;
  if (panel.kind in reportLabels) return <WarehouseReportPanel
    form={panel.kind as Report} onClose={onClose} items={items} canViewFinancial={canViewFinancial}
    onPreparation={() => onOpen({ kind: "preparation" })} />;
  return <WarehouseRecordsPanel panel={panel as Extract<WarehousePanel, { kind: WarehouseRecordKind }>}
    onOpen={onOpen} onClose={onClose} items={items} lots={lots} isViewer={isViewer}
    canApprove={canApprove} canViewFinancial={canViewFinancial} />;
}

function WarehouseConfigPanel({ onClose }: { onClose: () => void }) {
  const { me } = useAuth();
  const config = warehouseTemplateConfig(me?.tenant);
  const [error, setError] = React.useState("");
  const fields = [
    ["organization", "Tên cơ sở"], ["department", "Tên khoa"], ["location", "Địa danh"],
    ["returnRecipient", "Đơn vị nhận phiếu trả lại"],
    ["version", "Phiên bản"], ["effectiveDate", "Ngày hiệu lực"], ["signerTitle", "Chức danh mặc định"],
    ["signerName", "Họ tên người ký mặc định"],
  ] as const;
  return <RightDrawer open onClose={onClose} title="Cấu hình mẫu Kho">
    <form className="space-y-3" onSubmit={(event) => {
      event.preventDefault();
      if (!me?.tenant.id) return;
      const data = new FormData(event.currentTarget);
      for (const [key] of fields) config[key] = String(data.get(key) ?? "");
      for (const code of Object.keys(config.codes) as WarehouseForm[]) config.codes[code] = String(data.get(code) ?? "");
      try {
        saveWarehouseTemplateConfig(me.tenant.id, config);
        onClose();
      } catch { setError("Không lưu được cấu hình trên trình duyệt."); }
    }}>
      {fields.map(([key, label]) => <WarehouseField key={key} label={label}>
        <Input name={key} type={key === "effectiveDate" ? "date" : "text"}
          maxLength={150} defaultValue={config[key]} className="text-base sm:text-sm" />
      </WarehouseField>)}
      <fieldset className="grid gap-2 rounded-md border p-3 sm:grid-cols-2">
        <legend className="px-1 text-sm font-semibold">Mã biểu mẫu</legend>
        {(Object.keys(config.codes) as WarehouseForm[]).map((code) => <WarehouseField key={code} label={warehouseFormCodes[code]}>
          <Input name={code} maxLength={64} defaultValue={config.codes[code]} className="text-base sm:text-sm" />
        </WarehouseField>)}
      </fieldset>
      {error && <p role="alert" className="text-sm text-destructive">{error}</p>}
      <Button type="submit">Lưu cấu hình mẫu</Button>
    </form>
  </RightDrawer>;
}

function WarehouseReportPanel({ form, onClose, items, canViewFinancial, onPreparation }: {
  form: Report; onClose: () => void; items: InventoryItemDto[]; canViewFinancial: boolean; onPreparation: () => void;
}) {
  const { me } = useAuth();
  const { download, busy, error } = useWarehouseDownload();
  const today = warehouseToday();
  const month = today.slice(0, 7);
  return <RightDrawer open onClose={onClose} title={reportLabels[form]}>
    <form className="space-y-3" onSubmit={(event) => {
      event.preventDefault();
      const data = new FormData(event.currentTarget);
      void download(async () => {
        const input = { form, date: today, config: warehouseTemplateConfig(me?.tenant), canViewFinancial };
        if (form === "BM.06") {
          const period = String(data.get("month"));
          const [year, month] = period.split("-");
          return { ...input, month: period, rows: await warehouseMonthlyReport(year, month) };
        }
        const from = String(data.get("from"));
        const to = String(data.get("to"));
        if (from > to) throw new Error("Ngày đến phải từ ngày bắt đầu trở đi.");
        if (form === "BM.05") {
          const records = await warehousePreparationRegister(from, to);
          return { ...input, from, to, rows: records.map(({ payload }) => payload) };
        }
        const itemId = String(data.get("item_id"));
        return { ...input, from, to, rows: await warehouseLedger({ from, to, register: form.slice(-1), ...(itemId ? { item_id: itemId } : {}) }) };
      });
    }}>
      {form === "BM.06" ? <WarehouseField label="Tháng / Năm">
        <Input name="month" type="month" defaultValue={month} min="1900-01" max="9998-12" required className="text-base sm:text-sm" />
      </WarehouseField> : <div className="grid min-w-0 gap-3 sm:grid-cols-2">
        <WarehouseField label="Từ ngày"><Input name="from" type="date" defaultValue={`${month}-01`} required className="min-w-0 text-base sm:text-sm" /></WarehouseField>
        <WarehouseField label="Đến ngày"><Input name="to" type="date" defaultValue={today} required className="min-w-0 text-base sm:text-sm" /></WarehouseField>
      </div>}
      {(form === "BM.03" || form === "BM.04") && <WarehouseField label="Mặt hàng">
        <select name="item_id" className="min-w-0 rounded-md border bg-background p-2 text-base sm:text-sm">
          <option value="">Tất cả mặt hàng trong nhóm</option>
          {items.filter((item) => {
            const supplies = item.warehouse_group ? item.warehouse_group === "VTTH" : ["CONSUMABLE", "OTHER"].includes(item.category);
            return form === "BM.04" ? supplies : !supplies;
          }).map((item) => <option key={item.id} value={item.id}>{item.name}</option>)}
        </select>
      </WarehouseField>}
      {error && <p role="alert" className="text-sm text-destructive">{error}</p>}
      <div className="flex flex-wrap gap-2">
        <Button type="submit" disabled={busy}><Download className="size-4" aria-hidden="true" />{busy ? "Đang xuất…" : "Tải Word"}</Button>
        {form === "BM.05" && <Button type="button" variant="outline" onClick={onPreparation}>Xem sổ pha chế</Button>}
      </div>
    </form>
  </RightDrawer>;
}

const recordForms: Record<WarehouseRecordKind, WarehouseForm[]> = {
  receipt: ["01D", "BM.01"], comparison: ["BM.02"], preparation: ["BM.05"], incident: ["14D"], return: ["05D"],
};

function recordName(record: WarehouseRecord) {
  const { payload, kind } = record;
  if (kind === "receipt") return warehouseText(payload.request_code);
  if (kind === "comparison") return [payload.item_name, payload.new_lot_number].map(warehouseText).join(" · ");
  if (kind === "preparation") return warehouseText(payload.reagent_name);
  if (kind === "incident") return incidentTypes[payload.incident_type as keyof typeof incidentTypes] ?? "Biên bản";
  return returnReasons[payload.reason as keyof typeof returnReasons] ?? "Phiếu trả";
}

function WarehouseRecordsPanel({ panel, onClose, onOpen, items, lots, isViewer, canApprove, canViewFinancial }: {
  panel: Extract<WarehousePanel, { kind: WarehouseRecordKind }>;
  onClose: () => void; onOpen: (panel: WarehousePanel) => void; items: InventoryItemDto[]; lots: InventoryLotDto[];
  isViewer: boolean; canApprove: boolean; canViewFinancial: boolean;
}) {
  const { me } = useAuth();
  const cache = useQueryClient();
  const { kind, source, initialLot } = panel;
  const [newRecord, setNewRecord] = React.useState(!isViewer && Boolean(source || initialLot));
  const [selected, setSelected] = React.useState<WarehouseRecord>();
  const [saving, setSaving] = React.useState(false);
  const write = React.useRef(false);
  const [error, setError] = React.useState("");
  const [reduceStock, setReduceStock] = React.useState(false);
  const { download, busy: downloading, error: exportError, reset } = useWarehouseDownload();
  React.useEffect(reset, [selected?.id, canViewFinancial, me?.tenant.id, reset]);

  const key = ["inventory-workflow", me?.tenant.id, me?.user.id, canViewFinancial, kind] as const;
  const records = useInfiniteQuery({
    queryKey: key,
    initialPageParam: {},
    queryFn: ({ pageParam }) => warehouseRecords(kind, pageParam),
    getNextPageParam: (lastPage) => lastPage.length === warehouseRecordPageSize
      ? warehouseRecordCursor(lastPage.at(-1)) : undefined,
  });
  const savedRecords = records.data?.pages.flat() ?? [];
  const equipment = useQuery({
    queryKey: ["inventory-workflow-equipment", me?.tenant.id],
    queryFn: async () => (await apiClient.listEquipment()).items,
    enabled: kind === "comparison" && newRecord && !isViewer,
  });

  async function persist(operation: () => Promise<WarehouseRecord>) {
    if (write.current || isViewer) return;
    write.current = true;
    setSaving(true);
    setError("");
    try {
      const record = await operation();
      setSelected(record);
      setNewRecord(false);
      await Promise.all([
        cache.invalidateQueries({ queryKey: key }),
        cache.invalidateQueries({ queryKey: ["mod014", "inventory"] }),
      ]);
    } catch (error) {
      setError(errorMessage(error));
    } finally {
      write.current = false;
      setSaving(false);
    }
  }

  function openRecord(record: WarehouseRecord) {
    reset();
    setSelected(record);
    setReduceStock(false);
  }

  const approvable = kind === "comparison" || kind === "incident";
  const mayReturn = selected && !isViewer && (
    (kind === "receipt" && selected.payload.overall_passed === false && valuesList(selected.payload.lines).some((line) => Number(line.qty_issued) > 0))
      || (kind === "incident" && Boolean(selected.approved_at))
  );
  const record = selected ? savedRecords.find((record) => record.id === selected.id) ?? selected : undefined;

  return <RightDrawer open onClose={onClose} title={recordLabels[kind]} size="lg" preventClose={saving}>
    <div className="space-y-4">
      {(error || exportError || records.error || equipment.error) && <p role="alert" className="text-sm text-destructive">
        {error || exportError || errorMessage(records.error || equipment.error)}
      </p>}
      {newRecord && !isViewer ? <>
        <Button type="button" variant="ghost" size="sm" disabled={saving} onClick={() => { setNewRecord(false); setError(""); }}>Danh sách hồ sơ</Button>
        <InventoryWorkflowEditor kind={kind} items={items} lots={lots} equipment={equipment.data ?? []}
          initialLot={initialLot} source={source} fullName={me?.user.full_name} busy={saving}
          onSave={(date, data) => void persist(() => createWarehouseRecord(kind, date, data, source?.id))} />
      </> : <>
        <div className="flex flex-wrap items-center gap-2">
          {!isViewer && <Button type="button" size="sm" onClick={() => { reset(); setSelected(undefined); setNewRecord(true); }}>
            {kind === "preparation" ? "Ghi mẻ pha" : "Lập hồ sơ"}
          </Button>}
          {kind === "preparation" && <Button type="button" variant="outline" size="sm" onClick={() => onOpen({ kind: "BM.05" })}>Xuất sổ BM.05</Button>}
        </div>
        {records.isLoading && <p role="status" className="text-sm text-muted-foreground">Đang tải hồ sơ…</p>}
        {records.isSuccess && savedRecords.length === 0 && !record && <p className="text-sm text-muted-foreground">Chưa có hồ sơ.</p>}
        {!!savedRecords.length && <WarehouseField label="Hồ sơ đã lưu">
          <select value={record?.id ?? ""} disabled={saving} className="min-w-0 rounded-md border bg-background p-2 text-base sm:text-sm"
            onChange={(event) => {
              const next = savedRecords.find((row) => row.id === event.target.value);
              if (next) openRecord(next);
              else { reset(); setSelected(undefined); }
            }}>
            <option value="">Chọn hồ sơ</option>
            {savedRecords.map((row) => <option key={row.id} value={row.id}>{formatDateVn(row.record_date)} · {recordName(row)}</option>)}
          </select>
        </WarehouseField>}
        {records.hasNextPage && <Button type="button" variant="outline" size="sm" disabled={records.isFetching || saving}
          onClick={() => void records.fetchNextPage()}>Tải thêm hồ sơ</Button>}
        {record && <section className="min-w-0 space-y-3 rounded-md border p-3" aria-label="Chi tiết hồ sơ">
          <div className="flex flex-wrap items-center justify-between gap-2">
            <h3 className="break-words text-sm font-semibold">{recordName(record)}</h3>
            <span className="text-xs text-muted-foreground">{formatDateVn(record.record_date)}
              {approvable && (record.approved_at ? " · Đã duyệt" : " · Chờ duyệt")}</span>
          </div>
          <RecordDetails record={record} canViewFinancial={canViewFinancial} />
          <div className="flex flex-wrap gap-2">
            {recordForms[kind].map((form) => <Button key={form} type="button" size="sm" variant="outline" disabled={downloading || saving}
              onClick={() => void download(() => ({
                form, config: warehouseTemplateConfig(me?.tenant), canViewFinancial, date: record.record_date,
                number: warehouseText(record.payload.request_code) || record.id.slice(0, 8),
                record: record.payload,
                ...(kind === "preparation" ? { from: record.record_date, to: record.record_date, rows: [record.payload] } : {}),
              }))}>
              <Download className="size-4" aria-hidden="true" /> Tải {form.endsWith("D") ? warehouseFormCodes[form] : form}
            </Button>)}
            {mayReturn && <Button type="button" size="sm" variant="outline" disabled={saving}
              onClick={() => onOpen({ kind: "return", source: record })}>Lập phiếu trả 05D/BV-01</Button>}
          </div>
          {canApprove && !isViewer && approvable && !record.approved_at && <div className="flex flex-wrap items-center gap-3 border-t pt-3">
            {kind === "incident" && <label className="flex items-center gap-2 text-sm">
              <input type="checkbox" checked={reduceStock} onChange={(event) => setReduceStock(event.target.checked)} /> Ghi giảm tồn kho
            </label>}
            <Button type="button" size="sm" disabled={saving} onClick={() => {
              if (reduceStock && !window.confirm("Xác nhận ghi giảm tồn kho theo số lượng trên biên bản?")) return;
              void persist(() => approveWarehouseRecord(record.id, reduceStock));
            }}>{kind === "incident" ? "Xác nhận biên bản" : "Duyệt kết quả"}</Button>
          </div>}
        </section>}
      </>}
    </div>
  </RightDrawer>;
}

function RecordDetails({ record, canViewFinancial }: { record: WarehouseRecord; canViewFinancial: boolean }) {
  const { payload, kind } = record;
  const list = valuesList(kind === "comparison" ? payload.measurements : payload.lines);
  const text = (key: string) => warehouseText(payload[key]);
  const status = (value: unknown) => value === true ? "Đạt" : "Không đạt";
  let details: [string, string][];
  switch (kind) {
    case "receipt":
      details = [["Phiếu Khoa Dược", text("pharmacy_issue_code")], ["Người kiểm tra", text("inspector_name")],
        ["Người giao", text("deliverer_name")], ["Kết luận", status(payload.overall_passed)]];
      break;
    case "comparison":
      details = [["Máy phân tích", text("equipment_name")], ["Lô cũ", text("old_lot_number")], ["Lô mới", text("new_lot_number")],
        ["Kết luận", [status(payload.passed), text("conclusion")].filter(Boolean).join(" · ")], ["Người đánh giá", text("evaluator_name")],
        ["Người duyệt", text("approver_name")]];
      break;
    case "preparation":
      details = [["Công thức / hướng dẫn", text("formula_guide")], ["Thể tích / số lượng", text("volume_or_qty")],
        ["Người pha", text("prepared_by")], ["Người kiểm soát", text("checked_by")], ["Ghi chú", text("note")]];
      break;
    case "incident":
      details = [["Giờ lập", text("time").slice(0, 5)], ["Biện pháp", text("resolution")], ["Hội đồng",
        valuesList(payload.council).map((member) => [member.name, member.position].map(warehouseText).join(" · ")).join("\n")],
        ["Người xác nhận", text("approver_name")], ["Tồn kho", record.approved_at && payload.stock_reduced ? "Đã ghi giảm" : ""]];
      break;
    default:
      details = [["Ghi chú", text("note")]];
  }
  return <>
    <dl className="grid min-w-0 gap-2 text-sm sm:grid-cols-2">
      {details.filter(([, value]) => value).map(([label, value]) => <div key={label} className="min-w-0">
        <dt className="text-xs text-muted-foreground">{label}</dt>
        <dd className="whitespace-pre-wrap break-words">{value}</dd>
      </div>)}
    </dl>
    {!!list.length && <ul className="divide-y rounded-md border">
      {list.map((line, index) => <li key={index} className="min-w-0 break-words p-2 text-sm">
        {kind === "comparison" ? <>
          <span className="font-medium">{warehouseText(line.parameter_name)}</span>
          <p className="tabular-nums">{warehouseText(line.old_lot_result)} → {warehouseText(line.new_lot_result)} {warehouseText(line.unit)}
            {" · CV "}{Number(line.cv_lot_pct).toLocaleString("vi-VN", { maximumFractionDigits: 4 })}%
            {" · ½ TEa "}{warehouseText(line.tea_half_limit)}% · {status(line.passed)}</p>
        </> : <>
          <span className="font-medium">{warehouseText(line.item_name)} · {warehouseText(line.lot_number)}</span>
          <p className="tabular-nums">HSD {formatDateVn(warehouseText(line.expiry_date))}
            {" · "}{kind === "receipt" ? `${warehouseText(line.qty_issued)}/${warehouseText(line.qty_requested)}` : formatQty(Number(line.qty))}
            {" "}{warehouseText(line.unit)}</p>
          {kind === "receipt" && <p>{line.transport_temp_status === "COLD" ? "Lạnh" : "Thường"}
            {" · Nguyên vẹn "}{status(line.integrity_passed)}{" · Hạn dùng "}{status(line.expiry_passed)}</p>}
          {canViewFinancial && typeof line.unit_price === "number" &&
            <p className="tabular-nums">Đơn giá {formatVnd(line.unit_price)} · Thành tiền {formatVnd(Number(line.total_amount))}</p>}
          {line.note != null && <p className="text-xs text-muted-foreground">{warehouseText(line.note)}</p>}
        </>}
      </li>)}
    </ul>}
  </>;
}
