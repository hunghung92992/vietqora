import { useEffect, useRef, useState } from "react";
import { useQuery, useQueryClient } from "@tanstack/react-query";
import { Download, Settings2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { useAuth } from "@/contexts/auth-context";
import type { MeTenantDetail } from "@/lib/types";
import { formatDateVn } from "./constants";
import { warehouseGroups } from "./inventoryWorkflow";
import { BidEditor, RecordEditor, SupplierEditor, TemplateEditor } from "./ProcurementEditor";
import {
  formatAmount, getTemplateConfig, procurementRequest, recordForms, saveTemplateConfig, todayVn,
  type Catalog, type CatalogItem, type ProcurementRecord, type RecordKind, type Supplier,
} from "./procurement";
import type { ProcurementExport } from "./procurementDocxExport";

function useExport() {
  const active = useRef<AbortController | null>(null);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  useEffect(() => () => active.current?.abort(), []);

  async function download(input: (signal: AbortSignal) => Promise<ProcurementExport> | ProcurementExport) {
    if (active.current) return;
    const controller = new AbortController();
    const { signal } = controller;
    active.current = controller;
    setBusy(true);
    setError("");
    try {
      const [args, { buildProcurementDocx }] = await Promise.all([input(signal), import("./procurementDocxExport")]);
      const blob = await buildProcurementDocx(args, signal);
      signal.throwIfAborted();
      const url = URL.createObjectURL(blob);
      const anchor = document.createElement("a");
      anchor.href = url;
      const suffix = args.record?.code ?? String(args.year);
      anchor.download = ("XN.QTQL.017-" + args.form + "_" + suffix + ".docx").replace(/[\\/:*?"<>|\u0000-\u001f]/g, "-");
      anchor.click();
      window.setTimeout(() => URL.revokeObjectURL(url), 1000);
    } catch (err) {
      if (!signal.aborted) setError(err instanceof Error ? err.message : "Không xuất được biểu mẫu.");
    } finally {
      if (active.current === controller) {
        active.current = null;
        if (!signal.aborted) setBusy(false);
      }
    }
  }
  function cancel() {
    if (!active.current) return;
    active.current.abort();
    active.current = null;
    setBusy(false);
  }
  return { download, cancel, busy, error };
}

export function CatalogDownload() {
  const { me } = useAuth();
  if (!me) return null;
  return <CatalogDownloadButton key={[me.tenant.id, me.user.id, me.super_context?.session_id].join(":")} tenant={me.tenant} />;
}

function CatalogDownloadButton({ tenant }: { tenant: MeTenantDetail }) {
  const { download, busy, error } = useExport();
  return <div className="space-y-1">
    <Button size="sm" variant="outline" disabled={busy} onClick={() => void download(async (signal) => {
      const { items } = await procurementRequest<Catalog>("catalog", { signal });
      const date = todayVn();
      return {
        form: "BM.03", config: getTemplateConfig(tenant), items, suppliers: [], date,
        year: Number(date.slice(0, 4)), canViewFinancial: false,
      };
    })}>
      <Download className="size-4" aria-hidden="true" />
      {busy ? "Đang xuất…" : "Xuất danh mục hàng hóa BM.03"}
    </Button>
    {error && <p role="alert" className="text-sm text-destructive">{error}</p>}
  </div>;
}

type View = RecordKind | "suppliers" | "catalog";
type EditorState =
  | { type: "record"; value?: ProcurementRecord; kind: RecordKind; readOnly: boolean }
  | { type: "supplier"; value?: Supplier; readOnly: boolean }
  | { type: "bid"; value: CatalogItem }
  | { type: "config" };

const planViews: [View, string][] = [
  ["estimate", "Bảng dự trù · BM.01"],
  ["annual", "Kế hoạch năm · KH.01"],
  ["catalog", "Thông tin thầu & danh mục hàng hóa"],
];
const supplierViews: [View, string][] = [
  ["suppliers", "Hồ sơ nhà cung cấp · BM.02"],
  ["feedback", "Phản hồi nhà cung cấp · BM.04"],
  ["evaluation", "Đánh giá nhà cung cấp · BM.05"],
];
const isRecordView = (view: View): view is RecordKind => view !== "suppliers" && view !== "catalog";

const createLabels: Record<RecordKind, string> = {
  estimate: "Lập dự trù", annual: "Lập kế hoạch năm", feedback: "Ghi phản hồi", evaluation: "Lập đánh giá",
};

function recordDescription(record: ProcurementRecord, suppliers: Supplier[]) {
  if (record.kind === "estimate") {
    return (record.payload.plan_type === "MONTHLY" ? "Định kỳ" : "Bổ sung") + " · "
      + record.payload.period_month + "/" + record.payload.period_year;
  }
  if (record.kind === "annual") return "Năm " + record.payload.plan_year;
  return suppliers.find((s) => s.id === record.supplier_id)?.name ?? "";
}

function Row({ title, description, children }: { title: string; description?: string; children: React.ReactNode }) {
  return <li className="flex min-h-10 min-w-0 flex-wrap items-center justify-between gap-x-4 gap-y-2 px-3 py-2">
    <div className="min-w-0 flex-1 basis-40 break-words">
      <p className="text-sm font-medium">{title}</p>
      {description && <p className="text-xs text-muted-foreground">{description}</p>}
    </div>
    <div className="flex flex-wrap items-center gap-1">{children}</div>
  </li>;
}

export function ProcurementPanel({ canApprove, showFinancial }: { canApprove: boolean; showFinancial: boolean }) {
  const { me, isViewer } = useAuth();
  if (!me || (!canApprove && !isViewer)) return null;
  const scope = [me.tenant.id, me.user.id, me.super_context?.session_id, canApprove, showFinancial].join(":");
  return <ProcurementContent key={scope} scope={scope} canEdit={canApprove && !isViewer}
    showFinancial={showFinancial && !isViewer} tenant={me.tenant} />;
}

function ProcurementContent({ scope, canEdit, showFinancial, tenant }: {
  scope: string; canEdit: boolean; showFinancial: boolean; tenant: MeTenantDetail;
}) {
  const queryClient = useQueryClient();
  const [view, setView] = useState<View>("estimate");
  const [page, setPage] = useState(0);
  const [search, setSearch] = useState("");
  const [editor, setEditorState] = useState<EditorState | null>(null);
  const [config, setConfig] = useState(() => getTemplateConfig(tenant));
  const [exportYear, setExportYear] = useState(todayVn().slice(0, 4));
  const { download, cancel, busy, error } = useExport();
  const setEditor = (next: EditorState | null) => {
    cancel();
    setEditorState(next);
  };

  const key = ["procurement", scope];
  const supplierQuery = useQuery({
    queryKey: [...key, "suppliers"], queryFn: ({ signal }) => procurementRequest<Supplier[]>("suppliers", { signal }),
  });
  const recordQuery = useQuery({
    queryKey: [...key, "records", view, page],
    queryFn: ({ signal }) => procurementRequest<{ records: ProcurementRecord[]; has_more: boolean }>(
      "records/" + view + "?page=" + page, { signal }),
    enabled: isRecordView(view),
  });
  const catalogQuery = useQuery({
    queryKey: [...key, "catalog"], queryFn: ({ signal }) => procurementRequest<Catalog>("catalog", { signal }),
    enabled: view === "catalog" || editor?.type === "bid" || (editor?.type === "record" && ["estimate", "annual"].includes(editor.kind)),
  });
  const supplierRows = supplierQuery.data ?? [];
  const currentRows = recordQuery.data?.records ?? [];
  const isPlanView = planViews.some(([id]) => id === view);
  const refresh = () => { void queryClient.invalidateQueries({ queryKey: key }); };
  const close = () => setEditor(null);
  const choose = (next: View) => {
    cancel();
    setView(next);
    setPage(0);
    setSearch("");
  };
  const exportYearValid = /^\d{4}$/.test(exportYear) && Number(exportYear) >= 1900;

  function exportDoc(record?: ProcurementRecord) {
    const form = record ? recordForms[record.kind] : view === "catalog" ? "BM.03" : "BM.02";
    void download(() => ({
      form, record, config, year: Number(exportYear), date: todayVn(),
      suppliers: supplierRows, items: catalogQuery.data?.items, canViewFinancial: showFinancial,
    }));
  }

  const matches = (label: string) => label.toLocaleLowerCase("vi").includes(search.trim().toLocaleLowerCase("vi"));
  const items = (catalogQuery.data?.items ?? []).filter((item) => matches(item.sku_code + " " + item.name));
  const visibleSuppliers = supplierRows.filter((s) => matches(s.name + " " + s.supplied_categories));

  return <div className="min-w-0 space-y-3 rounded-md border bg-card p-3">
    <header className="flex flex-wrap items-center justify-between gap-2">
      <div role="group" aria-label="Mua sắm và nhà cung cấp" className="flex flex-wrap gap-2">
        <Button size="sm" variant={isPlanView ? "default" : "outline"} aria-pressed={isPlanView}
          onClick={() => choose("estimate")}>Dự trù & Kế hoạch</Button>
        <Button size="sm" variant={isPlanView ? "outline" : "default"} aria-pressed={!isPlanView}
          onClick={() => choose("suppliers")}>Nhà cung cấp</Button>
      </div>
      {canEdit && <Button size="sm" variant="ghost" onClick={() => setEditor({ type: "config" })}>
        <Settings2 className="size-4" aria-hidden="true" /> Cấu hình mẫu
      </Button>}
    </header>
    <div className="flex min-w-0 flex-wrap items-center gap-2">
      <Select aria-label={isPlanView ? "Chọn mục dự trù và kế hoạch" : "Chọn mục nhà cung cấp"}
        value={view} onChange={(e) => choose(e.target.value as View)} className="max-w-full sm:w-[20rem]">
        {(isPlanView ? planViews : supplierViews).map(([id, label]) => <option key={id} value={id}>{label}</option>)}
      </Select>
      {canEdit && view === "suppliers" && <Button size="sm" onClick={() => setEditor({ type: "supplier", readOnly: false })}>Thêm nhà cung cấp</Button>}
      {canEdit && isRecordView(view) && <Button size="sm" disabled={supplierQuery.isPending}
        onClick={() => setEditor({ type: "record", kind: view, readOnly: false })}>{createLabels[view]}</Button>}
      {!isRecordView(view) && <>
        <label className="flex items-center gap-2 text-sm">Năm
          <Input type="number" min={1900} max={9999} value={exportYear} onChange={(e) => setExportYear(e.target.value)}
            className="w-24 text-right tabular-nums" />
        </label>
        <Button size="sm" variant="outline" disabled={busy || !exportYearValid || (view === "catalog" ? !catalogQuery.data : !supplierQuery.data)}
          onClick={() => exportDoc()}><Download className="size-4" aria-hidden="true" /> Xuất {view === "catalog" ? "BM.03" : "BM.02"}</Button>
      </>}
    </div>
    {(supplierQuery.isError || (isRecordView(view) && recordQuery.isError) || (view === "catalog" && catalogQuery.isError)) &&
      <p role="alert" className="text-sm text-destructive">Không tải được dữ liệu mua sắm.</p>}
    {error && <p role="alert" className="text-sm text-destructive">{error}</p>}
    {busy && <p role="status" className="text-sm text-muted-foreground">Đang xuất biểu mẫu…</p>}

    {view === "suppliers" && <>
      <Input value={search} onChange={(e) => setSearch(e.target.value)} aria-label="Tìm nhà cung cấp"
        placeholder="Tìm nhà cung cấp…" className="max-w-sm" />
      <ul className="divide-y rounded-md border">
        {visibleSuppliers.map((s) => <Row key={s.id} title={s.name}
          description={[s.supplied_categories, s.phone, s.is_active ? "" : "Ngừng cung cấp"].filter(Boolean).join(" · ")}>
          <Button size="sm" variant="outline" onClick={() => setEditor({ type: "supplier", readOnly: !canEdit, value: s })}>
            {canEdit ? "Sửa" : "Xem"}<span className="sr-only"> {s.name}</span>
          </Button>
        </Row>)}
        {visibleSuppliers.length === 0 && <li className="p-3 text-sm text-muted-foreground">
          {supplierQuery.isPending ? "Đang tải…" : "Chưa có nhà cung cấp phù hợp."}
        </li>}
      </ul>
    </>}
    {view === "catalog" && <>
      <Input value={search} onChange={(e) => setSearch(e.target.value)} aria-label="Tìm mặt hàng mua sắm"
        placeholder="Tìm mã hoặc tên mặt hàng…" className="max-w-sm" />
      <ul className="divide-y rounded-md border">
        {items.map((item) => <Row key={item.id} title={item.name}
          description={[item.sku_code, item.warehouse_group ? warehouseGroups[item.warehouse_group] : "Chưa phân nhóm",
            item.supplier_name, item.bid_decision].filter(Boolean).join(" · ")}>
          {canEdit && <Button size="sm" variant="outline" onClick={() => setEditor({ type: "bid", value: item })}>
            Sửa thông tin thầu<span className="sr-only"> {item.name}</span>
          </Button>}
        </Row>)}
        {items.length === 0 && <li className="p-3 text-sm text-muted-foreground">
          {catalogQuery.isPending ? "Đang tải…" : "Chưa có mặt hàng phù hợp."}
        </li>}
      </ul>
    </>}
    {isRecordView(view) && <>
      <ul className="divide-y rounded-md border">
        {currentRows.map((record) => <Row key={record.id} title={record.code} description={
          [formatDateVn(record.record_date), recordDescription(record, supplierRows)].filter(Boolean).join(" · ")
        }>
          {showFinancial && record.kind === "estimate" && record.payload.total_amount != null &&
            <span className="mr-2 text-right text-xs tabular-nums">Tổng cộng {formatAmount(record.payload.total_amount)} ₫</span>}
          <Button size="sm" variant="outline" onClick={() => setEditor({ type: "record", kind: view, value: record, readOnly: true })}>
            Xem<span className="sr-only"> {record.code}</span>
          </Button>
          {canEdit && <Button size="sm" variant="ghost" onClick={() => setEditor({ type: "record", kind: view, value: record, readOnly: false })}>
            Sửa<span className="sr-only"> {record.code}</span>
          </Button>}
          <Button size="sm" variant="outline" disabled={busy || (record.supplier_id != null && !supplierQuery.data)}
            onClick={() => exportDoc(record)}>Xuất {recordForms[record.kind]}<span className="sr-only"> {record.code}</span></Button>
        </Row>)}
        {currentRows.length === 0 && <li className="p-3 text-sm text-muted-foreground">
          {recordQuery.isPending ? "Đang tải…" : "Chưa có hồ sơ."}
        </li>}
      </ul>
      {(page > 0 || recordQuery.data?.has_more) && <div className="flex flex-wrap items-center gap-2">
        <Button size="sm" variant="outline" disabled={page === 0} onClick={() => { cancel(); setPage(page - 1); }}>Trang trước</Button>
        <span className="text-sm tabular-nums">Trang {page + 1}</span>
        <Button size="sm" variant="outline" disabled={!recordQuery.data?.has_more} onClick={() => { cancel(); setPage(page + 1); }}>Trang sau</Button>
      </div>}
    </>}

    {editor?.type === "record" && <RecordEditor kind={editor.kind} value={editor.value} scope={scope} suppliers={supplierRows}
      catalog={catalogQuery.data} onClose={close} onSaved={refresh} allowEdit={canEdit && !editor.readOnly} showFinancial={showFinancial} />}
    {editor?.type === "supplier" && <SupplierEditor value={editor.value} readOnly={editor.readOnly} onClose={close} onSaved={refresh} />}
    {editor?.type === "bid" && <BidEditor item={editor.value} suppliers={supplierRows} onClose={close} onSaved={refresh} />}
    {editor?.type === "config" && <TemplateEditor value={config} onClose={close} onSave={(value) => {
      saveTemplateConfig(tenant.id, value);
      setConfig(value);
    }} />}
  </div>;
}

