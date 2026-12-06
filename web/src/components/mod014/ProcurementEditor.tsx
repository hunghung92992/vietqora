import { useId, useRef, useState, type FormEvent, type ReactNode } from "react";
import { useQuery } from "@tanstack/react-query";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { Select } from "@/components/ui/select";
import { Textarea } from "@/components/ui/textarea";
import { warehouseGroups } from "./inventoryWorkflow";
import {
  appendixLabels, criteriaLabels, formTitles, formatCents, lineAmountCents, procurementRequest, quantity, recommendations,
  recordForms, supplierFields, todayVn, type AnnualPlan, type Appendix, type AppendixRow, type BidFields,
  type Catalog, type CatalogItem, type Estimate, type EstimateLine, type Evaluation, type FailedSource,
  type Feedback, type ProcurementRecord, type RecordKind, type Supplier, type SupplierField,
  type TemplateConfig, templateFields,
} from "./procurement";

const formGrid = "grid min-w-0 grid-cols-1 gap-3 sm:grid-cols-2";

function Field({ label, children }: { label: string; children: ReactNode }) {
  return <label className="grid min-w-0 content-start gap-1 text-sm font-medium">
    <span>{label}</span>{children}
  </label>;
}

function Text({ name, label, value, max = 200, required, type }: {
  name: string; label: string; value?: string | null; max?: number; required?: boolean; type?: string;
}) {
  return <Field label={label}><Input name={name} defaultValue={value ?? ""} type={type ?? "text"}
    maxLength={max} required={required} /></Field>;
}

function NumberInput({ name, label, value, min = 0, max = 9_999_999_999.99, step = "0.01", required }: {
  name: string; label: string; value?: number | null; min?: number; max?: number; step?: string; required?: boolean;
}) {
  return <Field label={label}><Input name={name} type="number" defaultValue={value ?? ""}
    min={min} max={max} step={step} required={required} className="text-right tabular-nums" /></Field>;
}

function Note({ name, label, value, max = 500, required }: {
  name: string; label: string; value?: string | null; max?: number; required?: boolean;
}) {
  return <Field label={label}><Textarea name={name} defaultValue={value ?? ""} maxLength={max} required={required} rows={2} /></Field>;
}

function Choice({ name, label, value, options, required, onChange }: {
  name: string; label: string; value?: string | null; options: [string, string][];
  required?: boolean; onChange?: (value: string) => void;
}) {
  return <Field label={label}>
    <Select name={name} defaultValue={value ?? ""} required={required} onChange={(e) => onChange?.(e.target.value)}>
      {options.map(([key, text]) => <option key={key} value={key}>{text}</option>)}
    </Select>
  </Field>;
}

function Editor({ title, onClose, readOnly, size, children, onSave }: {
  title: string; onClose: () => void; readOnly?: boolean; size?: "sm" | "lg";
  children: ReactNode; onSave: (data: FormData) => Promise<unknown> | void;
}) {
  const formId = useId();
  const locked = useRef(false);
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState("");
  async function submit(e: FormEvent<HTMLFormElement>) {
    e.preventDefault();
    if (readOnly || locked.current) return;
    locked.current = true;
    const data = new FormData(e.currentTarget);
    setSaving(true);
    setError("");
    try {
      await onSave(data);
      onClose();
    } catch (err) {
      setError(err instanceof Error ? err.message : "Không lưu được hồ sơ.");
    } finally {
      locked.current = false;
      setSaving(false);
    }
  }
  return <RightDrawer open size={size} title={title} preventClose={saving} onClose={onClose}
    footer={<>
      <Button type="button" variant="outline" disabled={saving} onClick={onClose}>{readOnly ? "Đóng" : "Hủy"}</Button>
      {!readOnly && <Button type="submit" form={formId} disabled={saving}>{saving ? "Đang lưu…" : "Lưu"}</Button>}
    </>}>
    <form id={formId} onSubmit={submit}>
      <fieldset disabled={saving || readOnly} className="min-w-0 space-y-4">{children}</fieldset>
      {error && <p role="alert" className="mt-3 text-sm text-destructive">{error}</p>}
    </form>
  </RightDrawer>;
}

const str = (data: FormData, key: string) => String(data.get(key) ?? "").trim();
const optionalNumber = (data: FormData, key: string) => str(data, key) === "" ? null : Number(str(data, key));
const resultOptions: [string, string][] = [["true", "Đạt"], ["false", "Không đạt"]];
const bool = (data: FormData, key: string) => str(data, key) === "true";
const supplierKeys = Object.keys(supplierFields) as SupplierField[];

const supplierOptions = (suppliers: Supplier[], current?: string | null): [string, string][] => [
  ["", "Chọn nhà cung cấp"],
  ...suppliers.filter((s) => s.is_active || s.id === current).map((s): [string, string] =>
    [s.id, s.name + (s.is_active ? "" : " (Ngừng cung cấp)")]),
];

export function SupplierEditor({ value, readOnly, onClose, onSaved }: {
  value?: Supplier; readOnly?: boolean; onClose: () => void; onSaved: () => void;
}) {
  return <Editor title={readOnly ? "Hồ sơ nhà cung cấp" : value ? "Sửa nhà cung cấp" : "Thêm nhà cung cấp"}
    readOnly={readOnly} onClose={onClose} onSave={async (d) => {
      const fields = Object.fromEntries(supplierKeys.map((key) => [key, str(d, key)]));
      await procurementRequest("suppliers", {
        method: "POST",
        body: { ...fields, id: value?.id, updated_at: value?.updated_at, is_active: bool(d, "is_active") },
      });
      onSaved();
    }}>
    {supplierKeys.map((key) => <Text key={key} name={key} label={supplierFields[key]} value={value?.[key]}
      max={key.endsWith("phone") || key === "phone" ? 64 : key === "name" ? 200 : key === "support_engineer_name" ? 150 : 500}
      required={key === "name"} type={key.includes("phone") ? "tel" : "text"} />)}
    <Choice name="is_active" label="Trạng thái" value={String(value?.is_active ?? true)}
      options={[["true", "Đang cung cấp"], ["false", "Ngừng cung cấp"]]} />
  </Editor>;
}

export function BidEditor({ item, suppliers, onClose, onSaved }: {
  item: CatalogItem; suppliers: Supplier[]; onClose: () => void; onSaved: () => void;
}) {
  return <Editor title={"Thông tin thầu · " + item.name} onClose={onClose} onSave={async (d) => {
    const body: BidFields = {
      updated_at: item.updated_at,
      trade_name: str(d, "trade_name") || null, bid_decision: str(d, "bid_decision") || null,
      supplier_id: str(d, "supplier_id") || null, lead_time_months: optionalNumber(d, "lead_time_months"),
      avg_monthly_usage: optionalNumber(d, "avg_monthly_usage"),
      warehouse_group: (str(d, "warehouse_group") || null) as BidFields["warehouse_group"],
    };
    await procurementRequest("catalog/" + item.id, { method: "PUT", body });
    onSaved();
  }}>
    <Text name="trade_name" label="Tên thương mại" value={item.trade_name} />
    <Text name="bid_decision" label="Quyết định trúng thầu" value={item.bid_decision} />
    <Choice name="supplier_id" label="Công ty trúng thầu / Nhà cung cấp" value={item.supplier_id}
      options={supplierOptions(suppliers, item.supplier_id)} />
    <Choice required name="warehouse_group" label="Nhóm danh mục hàng hóa" value={item.warehouse_group}
      options={[["", "Chọn nhóm hàng hóa"], ...Object.entries(warehouseGroups)]} />
    <NumberInput name="lead_time_months" label="Thời gian giao hàng (tháng)" value={item.lead_time_months} max={9999.9999} step="0.0001" />
    <NumberInput name="avg_monthly_usage" label="SL sử dụng trung bình / tháng" value={item.avg_monthly_usage} max={99_999_999.9999} step="0.0001" />
  </Editor>;
}

export function TemplateEditor({ value, onClose, onSave }: {
  value: TemplateConfig; onClose: () => void; onSave: (value: TemplateConfig) => void;
}) {
  const keys = Object.keys(templateFields) as (keyof TemplateConfig)[];
  return <Editor title="Cấu hình mẫu mua sắm" onClose={onClose} onSave={(data) => {
    onSave(Object.fromEntries(keys.map((key) => [key, str(data, key)])) as unknown as TemplateConfig);
  }}>
    {keys.map((key) => <Text key={key} name={key} label={templateFields[key]} value={value[key]}
      required={key === "organization" || key === "version"} />)}
  </Editor>;
}

function FeedbackFields({ value, sourceId, allowEdit, scope }: {
  value?: Feedback; sourceId?: string | null; allowEdit: boolean; scope: string;
}) {
  const failedSources = useQuery({
    queryKey: ["procurement", scope, "sources"],
    queryFn: ({ signal }) => procurementRequest<FailedSource[]>("sources", { signal }),
    enabled: allowEdit,
  });
  const [suggested, setSuggested] = useState({ category: value?.item_category ?? "", lot: value?.lot_and_expiry ?? "" });
  const options: [string, string][] = (failedSources.data ?? []).map((source) => {
    const suffix = [source.code, source.lot_number, source.record_date].filter(Boolean).join(" · ");
    const form = source.kind === "receipt" ? "Biên bản nhận hàng" : "So sánh lô";
    return [source.id, form + " · " + suffix];
  });
  if (sourceId && !options.some(([id]) => id === sourceId)) options.push([sourceId, "Hồ sơ đầu vào đã liên kết"]);
  return <>
    {allowEdit && <Choice name="source_id" label="Hồ sơ đầu vào không đạt" value={sourceId}
      options={[["", "Không liên kết"], ...options]} onChange={(id) => {
        const source = failedSources.data?.find((s) => s.id === id);
        if (!source) return;
        const lots = Array.isArray(source.lines) ? source.lines : [];
        const lotText = lots.length ? lots.map((l) => [l.lot_number, l.expiry_date].filter(Boolean).join(" / ")).join("; ")
          : [source.lot_number, source.expiry_date].filter(Boolean).join(" / ");
        setSuggested((old) => ({
          category: lots.map((l) => l.item_name).filter(Boolean).join(", ").slice(0, 200) || old.category,
          lot: lotText.slice(0, 200) || old.lot,
        }));
      }} />}
    {failedSources.isError && <p role="alert" className="text-sm text-destructive">Không tải được hồ sơ đầu vào.</p>}
    <div className={formGrid}>
      <Field label="Loại hàng hóa phản hồi"><Input name="item_category" required maxLength={200}
        value={suggested.category} onChange={(e) => setSuggested({ ...suggested, category: e.target.value })} /></Field>
      <Field label="Số lô / Hạn dùng"><Input name="lot_and_expiry" maxLength={200}
        value={suggested.lot} onChange={(e) => setSuggested({ ...suggested, lot: e.target.value })} /></Field>
    </div>
    {criteriaLabels.map((label, i) => <Note key={label} name={"criterion-" + i}
      label={(i + 1) + ". " + label} value={value?.criteria?.[i]} />)}
    <Note name="remediation_request" label="Đề nghị khắc phục" value={value?.remediation_request} max={2000} />
    <Text name="remediation_deadline" label="Thời hạn khắc phục" value={value?.remediation_deadline} type="date" />
  </>;
}

function EvaluationFields({ value }: { value?: Evaluation }) {
  return <>
    <div className={formGrid}>
      <NumberInput name="evaluation_year" label="Năm đánh giá" value={value?.evaluation_year ?? Number(todayVn().slice(0, 4))}
        min={1900} max={9999} step="1" required />
      <Text name="supplied_categories" label="Loại hàng hóa cung cấp" value={value?.supplied_categories} required max={500} />
    </div>
    {criteriaLabels.map((label, i) => <fieldset key={label} className="min-w-0 space-y-2 rounded-md border p-2">
      <legend className="max-w-full px-1 text-sm font-medium">{(i + 1) + ". " + label}</legend>
      <div className={formGrid}>
        <Choice name={"passed-" + i} label="Kết quả" value={value?.criteria?.[i] ? String(value.criteria[i].passed) : ""}
          options={[["", "Chọn kết quả"], ...resultOptions]} required />
        <Text name={"note-" + i} label="Ghi chú" value={value?.criteria?.[i]?.note} max={500} />
      </div>
    </fieldset>)}
    <div className={formGrid}>
      <Choice name="overall_passed" label="Kết luận chung" value={value ? String(value.overall_passed) : ""}
        options={[["", "Chọn kết luận"], ...resultOptions]} required />
      <Choice name="recommendation" label="Kiến nghị" value={value?.recommendation}
        options={[["", "Chọn kiến nghị"], ...Object.entries(recommendations)]} required />
    </div>
    <Note name="specific_comments" label="Ý kiến cụ thể" value={value?.specific_comments} max={2000} />
  </>;
}

type VisibleLine = EstimateLine & { item: CatalogItem; total_amount?: number };

function EstimateFields({ initial, items, lines, setLines, allowEdit, showFinancial }: {
  initial?: Estimate; items: CatalogItem[]; lines: VisibleLine[]; setLines: (lines: VisibleLine[]) => void;
  allowEdit: boolean; showFinancial: boolean;
}) {
  const [planType, setPlanType] = useState(initial?.plan_type ?? "MONTHLY");
  const [itemId, setItemId] = useState("");
  const selected = items.find((i) => i.id === itemId);
  const amounts = lines.map((l) => l.unit_price == null ? null : lineAmountCents(l.qty, l.unit_price));
  const missingAmount = lines.some((l, i) => amounts[i] === null && (l.qty !== 0 || l.unit_price != null));
  const total = missingAmount ? [] : amounts.filter((amount) => amount !== null);
  function add(i: CatalogItem) {
    setLines([...lines, {
      item_id: i.id, item: i, monthly_needed: i.avg_monthly_usage ?? 0,
      qty: Math.round(i.suggested_qty * 100) / 100,
    }]);
    setItemId("");
  }

  return <>
    <div className={formGrid}>
      <Choice name="plan_type" label="Loại dự trù" value={planType}
        onChange={(type) => setPlanType(type as Estimate["plan_type"])}
        options={[["MONTHLY", "Định kỳ tháng"], ["SUPPLEMENTAL", "Bổ sung đột xuất"]]} />
      <NumberInput name="period_month" label="Tháng dự trù" value={initial?.period_month ?? Number(todayVn().slice(5, 7))}
        min={1} max={12} step="1" required />
      <NumberInput name="period_year" label="Năm dự trù" value={initial?.period_year ?? Number(todayVn().slice(0, 4))}
        min={1900} max={9999} step="1" required />
      <Note name="reason" label="Lý do" value={initial?.reason} required={planType === "SUPPLEMENTAL"} />
    </div>
    {allowEdit && <div className="space-y-2">
      <Field label="Mặt hàng dự trù">
        <Select value={itemId} onChange={(e) => setItemId(e.target.value)}>
          <option value="">Chọn mặt hàng</option>
          {items.filter((i) => i.warehouse_group && !lines.some((l) => l.item_id === i.id))
            .map((i) => <option key={i.id} value={i.id}>{i.sku_code} · {i.name}</option>)}
        </Select>
      </Field>
      <Button type="button" variant="outline" disabled={!selected || lines.length >= 250}
        onClick={() => selected && add(selected)}>Thêm dòng dự trù</Button>
    </div>}
    {([false, true] as const).map((consumable) => {
      const group = lines.filter((l) => (l.item.warehouse_group === "VTTH") === consumable);
      if (group.length === 0) return null;
      return <section key={String(consumable)} className="space-y-2">
        <h3 className="text-sm font-semibold">{consumable ? "II. Vật tư y tế tiêu hao" : "I. Hóa chất – Sinh phẩm XN"}</h3>
        {group.map((line) => {
          const item = line.item;
          const suggestion = Math.max(0, item.minimum_stock + line.monthly_needed - item.stock);
          const update = (field: "monthly_needed" | "qty" | "unit_price", value: string) =>
            setLines(lines.map((l) => l.item_id === line.item_id ? {
              ...l, [field]: field === "unit_price" && value === "" ? null : Number(value),
            } : l));
          return <fieldset key={item.id} className="min-w-0 space-y-2 rounded-md border p-2">
            <legend className="max-w-full break-words px-1 text-sm font-medium">{item.name} · {item.unit}</legend>
            <p className="text-sm text-muted-foreground tabular-nums">
              Tồn khả dụng {quantity.format(item.stock)} · Lưu kho tối thiểu {quantity.format(item.minimum_stock)}
              {" · Gợi ý " + quantity.format(suggestion)}
            </p>
            <div className={formGrid}>
              <Field label="SL cần mỗi tháng"><Input type="number" min={0} max={9_999_999_999.99} step="0.0001"
                value={line.monthly_needed} onChange={(e) => update("monthly_needed", e.target.value)}
                className="text-right tabular-nums" required /></Field>
              <Field label="SL dự trù"><Input type="number" min={0} max={9_999_999_999.99} step="0.01"
                value={line.qty} onChange={(e) => update("qty", e.target.value)} className="text-right tabular-nums" required /></Field>
              {showFinancial && <>
                <Field label="Đơn giá"><Input type="number" min={0} max={999_999_999_999.99} step="0.01"
                  value={line.unit_price ?? ""} onChange={(e) => update("unit_price", e.target.value)}
                  className="text-right tabular-nums" /></Field>
                <div className="text-right text-sm tabular-nums">Thành tiền {line.unit_price == null ? "" : formatCents(lineAmountCents(line.qty, line.unit_price))}</div>
              </>}
            </div>
            {allowEdit && <div className="flex flex-wrap gap-2">
              <Button type="button" variant="outline" size="sm" onClick={() => update("qty", String(Math.round(suggestion * 100) / 100))}>
                Dùng số gợi ý
              </Button>
              <Button type="button" variant="ghost" size="sm" onClick={() => setLines(lines.filter((l) => l.item_id !== line.item_id))}>
                Bỏ dòng
              </Button>
            </div>}
          </fieldset>;
        })}
      </section>;
    })}
    {showFinancial && total.length > 0 && <p className="text-right text-sm font-semibold tabular-nums">
      Tổng cộng {formatCents(total.reduce((sum, value) => sum + value, 0n))}
    </p>}
  </>;
}

const newAppendixRow = (): AppendixRow => ({
  name: "", packaging: "", model: "", manufacturer: "", equipment: "", specifications: "", qty: 1, note: "",
});

const appendixKeys = Object.keys(appendixLabels) as Appendix[];
type DraftAppendixRow = AppendixRow & { key: string };
type AppendixDraft = Record<Appendix, DraftAppendixRow[]>;
const draftRows = (rows: AppendixRow[]) => rows.map((row) => ({ ...row, key: crypto.randomUUID() }));

function AnnualFields({ initial, catalog, sections, setSections, allowEdit }: {
  initial?: AnnualPlan; catalog?: Catalog; sections: AppendixDraft;
  setSections: (value: AppendixDraft) => void; allowEdit: boolean;
}) {
  function importSuggestions(section: Appendix) {
    let rows: AppendixRow[];
    if (section === "appendix_1") {
      rows = (catalog?.equipment ?? []).map((equipment) => ({
        ...newAppendixRow(), name: equipment.name, model: equipment.model ?? "",
      }));
    } else {
      rows = (catalog?.items ?? [])
        .filter((item) => item.warehouse_group && (item.warehouse_group === "VTTH") === (section === "appendix_3"))
        .map((item) => ({
          ...newAppendixRow(), name: item.name, packaging: item.unit, equipment: item.equipment_name ?? "",
          qty: Math.round((item.avg_monthly_usage ?? 0) * 1200) / 100,
        }));
    }
    const knownNames = new Set(sections[section].map((row) => row.name.toLocaleLowerCase("vi")));
    const fresh = rows.filter((row) => {
      const key = row.name.toLocaleLowerCase("vi");
      if (knownNames.has(key)) return false;
      knownNames.add(key);
      return true;
    });
    setSections({ ...sections, [section]: [...sections[section], ...draftRows(fresh.slice(0, 150 - sections[section].length))] });
  }

  return <>
    <NumberInput name="plan_year" label="Năm kế hoạch" value={initial?.plan_year ?? Number(todayVn().slice(0, 4))}
      min={1900} max={9999} step="1" required />
    <Note name="notes" label="Ghi chú kế hoạch" value={initial?.notes} max={2000} />
    {appendixKeys.map((section) => <details key={section} open={sections[section].length > 0 || undefined}
      className="min-w-0 space-y-2 rounded-md border p-2">
      <summary className="cursor-pointer text-sm font-semibold">{appendixLabels[section]} ({sections[section].length})</summary>
      {allowEdit && <div className="flex flex-wrap gap-2">
        <Button type="button" variant="outline" size="sm" disabled={sections[section].length >= 150}
          onClick={() => setSections({ ...sections, [section]: [...sections[section], ...draftRows([newAppendixRow()])] })}>Thêm dòng</Button>
        <Button type="button" variant="outline" size="sm" disabled={!catalog || sections[section].length >= 150}
          onClick={() => importSuggestions(section)}>Nạp gợi ý từ danh mục</Button>
      </div>}
      {sections[section].map((row, i) => {
        const field = (key: keyof AppendixRow, label: string, maxLength: number, required = false) =>
          <Field label={label}><Input value={row[key]} maxLength={maxLength} required={required}
            onChange={(e) => update(key, e.target.value)} /></Field>;
        const update = (field: keyof AppendixRow, value: string | number) => setSections({
          ...sections, [section]: sections[section].map((r) => r.key === row.key ? { ...r, [field]: value } : r),
        });
        return <fieldset key={row.key} className="min-w-0 space-y-2 rounded-md border p-2">
          <legend className="px-1 text-sm">Dòng {i + 1}</legend>
          <div className={formGrid}>
            {field("name", "Tên thiết bị / hàng hóa", 200, true)}
            {field("packaging", "Quy cách", 500)}
            {section === "appendix_1" && <>{field("model", "Model / Mẫu mã", 500)}{field("manufacturer", "Hãng / Nước sản xuất", 500)}</>}
            {section === "appendix_2" && field("equipment", "Máy sử dụng", 500)}
            {field("specifications", section === "appendix_2" ? "Đặc tính kỹ thuật (CV% < 0,5 TEa)" : "Đặc tính kỹ thuật", 500)}
            <Field label="Số lượng"><Input type="number" value={row.qty} min={0} max={9_999_999_999.99} step="0.01"
              className="text-right tabular-nums" onChange={(e) => update("qty", Number(e.target.value))} required /></Field>
            {field("note", "Ghi chú", 500)}
          </div>
          {allowEdit && <Button type="button" variant="ghost" size="sm"
            onClick={() => setSections({ ...sections, [section]: sections[section].filter((r) => r.key !== row.key) })}>Bỏ dòng</Button>}
        </fieldset>;
      })}
    </details>)}
  </>;
}

export function RecordEditor({ kind, value, scope, suppliers, catalog, onClose, onSaved, allowEdit, showFinancial }: {
  kind: RecordKind; value?: ProcurementRecord; scope: string; suppliers: Supplier[]; catalog?: Catalog;
  onClose: () => void; onSaved: () => void; allowEdit: boolean; showFinancial: boolean;
}) {
  const estimate = value?.kind === "estimate" ? value.payload : undefined;
  const annual = value?.kind === "annual" ? value.payload : undefined;
  const supplierRecord = kind === "feedback" || kind === "evaluation";
  const [lines, setLines] = useState<VisibleLine[]>(() => (Array.isArray(estimate?.lines) ? estimate.lines : []).map((line) => ({
    item_id: line.id, monthly_needed: line.monthly_needed, qty: line.qty,
    unit_price: showFinancial ? line.unit_price : undefined, item: line,
  })));
  const [sections, setSections] = useState<AppendixDraft>(() => ({
    appendix_1: draftRows(Array.isArray(annual?.appendix_1) ? annual.appendix_1 : []),
    appendix_2: draftRows(Array.isArray(annual?.appendix_2) ? annual.appendix_2 : []),
    appendix_3: draftRows(Array.isArray(annual?.appendix_3) ? annual.appendix_3 : []),
  }));

  async function save(data: FormData) {
    let payload: Estimate | Feedback | Evaluation | AnnualPlan;
    switch (kind) {
      case "feedback":
        payload = {
          item_category: str(data, "item_category"), lot_and_expiry: str(data, "lot_and_expiry"),
          criteria: criteriaLabels.map((_, i) => str(data, "criterion-" + i)),
          remediation_request: str(data, "remediation_request"), remediation_deadline: str(data, "remediation_deadline") || null,
        };
        break;
      case "evaluation":
        payload = {
          evaluation_year: Number(str(data, "evaluation_year")), supplied_categories: str(data, "supplied_categories"),
          criteria: criteriaLabels.map((_, i) => ({ passed: bool(data, "passed-" + i), note: str(data, "note-" + i) })),
          overall_passed: bool(data, "overall_passed"), recommendation: str(data, "recommendation") as Evaluation["recommendation"],
          specific_comments: str(data, "specific_comments"),
        };
        break;
      case "estimate":
        if (!lines.length) throw new Error("Thêm ít nhất một mặt hàng vào đợt dự trù.");
        payload = {
          plan_type: str(data, "plan_type") as Estimate["plan_type"], period_month: Number(str(data, "period_month")),
          period_year: Number(str(data, "period_year")), reason: str(data, "reason"),
          lines: lines.map((l) => ({
            item_id: l.item_id, qty: l.qty, monthly_needed: l.monthly_needed,
            ...(showFinancial ? { unit_price: l.unit_price } : {}),
          })),
        };
        break;
      case "annual": {
        const extract = ({ key: _key, ...row }: DraftAppendixRow) => row;
        payload = {
          plan_year: Number(str(data, "plan_year")), notes: str(data, "notes"),
          appendix_1: sections.appendix_1.map(extract), appendix_2: sections.appendix_2.map(extract),
          appendix_3: sections.appendix_3.map(extract),
        };
        break;
      }
    }
    await procurementRequest("records/" + kind, {
      method: "POST",
      body: {
        id: value?.id, version: value?.version, code: str(data, "code"), record_date: str(data, "record_date"),
        supplier_id: str(data, "supplier_id") || null, source_id: str(data, "source_id") || null, payload,
      },
    });
    onSaved();
  }

  return <Editor title={formTitles[recordForms[kind]] + " · " + recordForms[kind]} size="lg"
    onClose={onClose} onSave={save} readOnly={!allowEdit}>
    <div className={formGrid}>
      <Text name="code" label={kind === "feedback" ? "Số phiếu phản hồi" : kind === "evaluation" ? "Số phiếu đánh giá" : "Mã hồ sơ"}
        value={value?.code} max={64} required />
      <Text name="record_date" label={kind === "feedback" ? "Ngày phản hồi" : kind === "evaluation" ? "Ngày đánh giá" : "Ngày lập"}
        value={value?.record_date ?? todayVn()} type="date" required />
    </div>
    {supplierRecord && <Choice name="supplier_id" label="Nhà cung cấp" value={value?.supplier_id}
      options={supplierOptions(suppliers, value?.supplier_id)} required />}
    {kind === "feedback" && <FeedbackFields value={value?.kind === "feedback" ? value.payload : undefined}
      scope={scope} allowEdit={allowEdit} sourceId={value?.source_id} />}
    {kind === "evaluation" && <EvaluationFields value={value?.kind === "evaluation" ? value.payload : undefined} />}
    {kind === "estimate" && <EstimateFields initial={estimate ? { ...estimate, lines } : undefined}
      items={catalog?.items ?? []} lines={lines} setLines={setLines} allowEdit={allowEdit} showFinancial={showFinancial} />}
    {kind === "annual" && <AnnualFields initial={annual} catalog={catalog} sections={sections}
      setSections={setSections} allowEdit={allowEdit} />}
  </Editor>;
}

