import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Loader2, Pencil, Plus, ShieldAlert } from "lucide-react";
import { Link } from "react-router-dom";

import { RightDrawer } from "@/components/ui/right-drawer";
import { Alert, AlertDescription } from "@/components/ui/alert";
import { Badge } from "@/components/ui/badge";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { Select } from "@/components/ui/select";
import { ApiError } from "@/lib/api";
import { eqaApi } from "../api";
import { getEqaPermissions } from "../permissions";
import { formatAssigneeLabel } from "./assigneeUi";
import type {
  AssessmentType,
  CreateResultRequest,
  EqaCatalogOption,
  EqaResult,
  EqaRound,
  PeerTier,
  UpdateResultRequest,
} from "../types";

function errorText(error: unknown): string {
  return error instanceof ApiError ? error.detail : error instanceof Error ? error.message : "Không thể hoàn tất thao tác.";
}

function verdictVariant(verdict: EqaResult["verdict"]): "success" | "warning" | "destructive" | "secondary" {
  if (verdict === "FAIL") return "destructive";
  if (verdict === "WARNING") return "warning";
  if (verdict === "PASS") return "success";
  return "secondary";
}

function formatNumber(value: number | null): string {
  return value === null ? "—" : new Intl.NumberFormat("vi-VN", { maximumFractionDigits: 3 }).format(value);
}

function optionLabel(option: EqaCatalogOption | undefined, id: string | null): string {
  if (!id) return "Chưa chọn";
  return option ? `${option.code} · ${option.name}` : "Danh mục không còn hoạt động";
}

export function ResultsEvaluationTab({ roundId, round, roundLoading, roundError, permissions }: { roundId: string; round: EqaRound | null; roundLoading: boolean; roundError?: unknown; permissions: ReturnType<typeof getEqaPermissions> }) {
  const client = useQueryClient();
  const [sampleCode, setSampleCode] = React.useState("");
  const [peerTier, setPeerTier] = React.useState<PeerTier | "">("");
  const [drawer, setDrawer] = React.useState(false);
  const [editing, setEditing] = React.useState<EqaResult | null>(null);
  const [capaResult, setCapaResult] = React.useState<EqaResult | null>(null);
  const [message, setMessage] = React.useState<string | null>(null);
  const results = useQuery({
    queryKey: ["eqa", "results", roundId, sampleCode, peerTier],
    queryFn: () => eqaApi.listResults(roundId, { sample_code: sampleCode || undefined, peer_tier: peerTier || undefined }),
    enabled: Boolean(roundId),
  });
  const catalogs = useQuery({ queryKey: ["eqa", "catalogs"], queryFn: eqaApi.listCatalogs, enabled: Boolean(roundId) });
  const write = useMutation({
    mutationFn: (body: CreateResultRequest | UpdateResultRequest) => editing ? eqaApi.updateResult(editing.id, body) : eqaApi.createResult(roundId, body as CreateResultRequest),
    onSuccess: () => {
      setDrawer(false);
      setEditing(null);
      setMessage("Đã lưu kết quả EQA.");
      void client.invalidateQueries({ queryKey: ["eqa", "results", roundId] });
    },
  });
  const capa = useMutation({
    mutationFn: (result: EqaResult) => eqaApi.createCapa(result.id, { reason: `Sai lệch kết quả EQA ${result.sample_code}; cần rà soát nguyên nhân và hành động khắc phục.`, risk_level: result.verdict === "FAIL" ? "HIGH" : "MEDIUM" }),
    onSuccess: (link) => {
      setCapaResult(null);
      setMessage(link.ticket_code ? `Đã liên kết phiếu ${link.ticket_code}.` : "Đã tạo liên kết CAPA.");
      void client.invalidateQueries({ queryKey: ["eqa", "results", roundId] });
    },
  });
  const locked = !round || round.phase === "LOCKED" || round.phase === "VOID";
  const canWrite = permissions.canWriteResults && !locked;
  const items = results.data ?? [];
  const testOptions = catalogs.data?.tests ?? [];
  const equipmentOptions = catalogs.data?.equipment ?? [];
  const testById = new Map(testOptions.map((item) => [item.id, item]));
  const equipmentById = new Map(equipmentOptions.map((item) => [item.id, item]));

  if (!roundId) return <Card><CardContent className="p-8 text-center text-sm text-muted-foreground">Chọn một đợt mẫu để nhập và đánh giá kết quả.</CardContent></Card>;
  return (
    <div className="space-y-4">
      {message ? <Alert role="status"><AlertDescription>{message}</AlertDescription></Alert> : null}
      {roundError ? <Alert variant="destructive"><AlertDescription>{errorText(roundError)}</AlertDescription></Alert> : roundLoading ? <Alert><AlertDescription>Đang tải thông tin đợt mẫu…</AlertDescription></Alert> : !round ? <Alert variant="destructive"><AlertDescription>Không thể tải thông tin đợt mẫu. Vui lòng chọn lại đợt.</AlertDescription></Alert> : null}
      {catalogs.isError ? <Alert variant="destructive"><AlertDescription>{errorText(catalogs.error)}</AlertDescription></Alert> : null}
      {results.isError ? <Alert variant="destructive"><AlertDescription>{errorText(results.error)}</AlertDescription></Alert> : null}
      {round ? <div className="flex flex-wrap items-center justify-between gap-3"><div><h2 className="text-base font-semibold">Kết quả đợt {round.round_code}</h2><p className="text-xs text-muted-foreground">{round.program_name} · Người thực hiện: <strong className="font-medium text-foreground">{formatAssigneeLabel(round.assigned_to_name, round.assigned_to_code, permissions.canAssign)}</strong> · {round.phase === "VOID" ? "Đợt đã hủy, không tính thống kê" : `Hạn ${round.due_date}`}</p></div>{canWrite ? <Button size="sm" onClick={() => { setEditing(null); setDrawer(true); }}><Plus aria-hidden="true" /> Nhập kết quả</Button> : <Badge variant={locked ? "destructive" : "secondary"}>{locked ? "Đã khóa · Chỉ xem" : "Chỉ xem"}</Badge>}</div> : null}
      <Card>
        <CardHeader className="flex-row items-center justify-between space-y-0"><CardTitle>Bảng đánh giá</CardTitle><div className="flex flex-wrap gap-2"><Input className="w-32" aria-label="Lọc mã mẫu" placeholder="Mã mẫu S1" value={sampleCode} onChange={(event) => setSampleCode(event.target.value)} /><Select className="w-44" aria-label="Lọc tầng Peer Group" value={peerTier} onChange={(event) => setPeerTier(event.target.value as PeerTier | "")}><option value="">Tất cả Peer Group</option><option value="ALL_METHODS">Tất cả phương pháp</option><option value="SAME_INSTRUMENT">Cùng thiết bị</option></Select></div></CardHeader>
        <CardContent className="p-0"><div className="overflow-x-auto" tabIndex={0} role="region" aria-label="Bảng kết quả EQA"><table className="w-full min-w-[1200px] text-sm" aria-busy={results.isPending}><caption className="sr-only">Kết quả EQA theo mẫu, chỉ tiêu, thiết bị và điểm đánh giá</caption><thead className="bg-muted/50 text-left"><tr><th scope="col" className="px-3 py-2">Mẫu</th><th scope="col" className="px-3 py-2">Chỉ tiêu</th><th scope="col" className="px-3 py-2">Thiết bị</th><th scope="col" className="px-3 py-2">Kiểu</th><th scope="col" className="px-3 py-2">Peer Group</th><th scope="col" className="px-3 py-2 text-right">Giá trị Lab</th><th scope="col" className="px-3 py-2 text-right">Z-score</th><th scope="col" className="px-3 py-2 text-right">SDI</th><th scope="col" className="px-3 py-2 text-right">Bias %</th><th scope="col" className="px-3 py-2">Đánh giá</th>{canWrite ? <th scope="col" className="px-3 py-2">Thao tác</th> : null}</tr></thead><tbody>{results.isPending ? <tr><td colSpan={canWrite ? 11 : 10} className="px-3 py-8 text-center text-muted-foreground"><span className="inline-flex items-center gap-2" role="status"><Loader2 className="size-4 animate-spin" aria-hidden="true" />Đang tải kết quả…</span></td></tr> : items.length === 0 ? <tr><td colSpan={canWrite ? 11 : 10} className="px-3 py-8 text-center text-muted-foreground">Chưa có kết quả phù hợp.</td></tr> : items.map((item) => <tr key={item.id} className="border-t"><td className="px-3 py-2 font-medium">{item.sample_code}</td><td className="px-3 py-2"><span className="font-medium">{optionLabel(testById.get(item.test_id), item.test_id)}</span></td><td className="px-3 py-2"><span className="text-xs">{optionLabel(equipmentById.get(item.equipment_id ?? ""), item.equipment_id)}</span></td><td className="px-3 py-2">{item.assessment_type}</td><td className="px-3 py-2 text-xs">{item.peer_tier === "ALL_METHODS" ? "Tất cả phương pháp" : "Cùng thiết bị"}</td><td className="px-3 py-2 text-right tabular-nums">{formatNumber(item.lab_value)} {item.unit ?? ""}</td><td className="px-3 py-2 text-right tabular-nums">{formatNumber(item.z_score)}</td><td className="px-3 py-2 text-right tabular-nums">{formatNumber(item.sdi)}</td><td className="px-3 py-2 text-right tabular-nums">{formatNumber(item.bias_pct)}</td><td className="px-3 py-2"><div className="flex flex-wrap items-center gap-1"><Badge variant={verdictVariant(item.verdict)}>{item.verdict ?? "Chưa đánh giá"}</Badge>{item.excluded_from_statistics ? <Badge variant="secondary">Loại khỏi thống kê</Badge> : null}{item.capa_ticket_id ? <Link className="text-xs text-primary hover:underline" to={`/capa?id=${item.capa_ticket_id}`}>CAPA</Link> : null}</div></td>{canWrite ? <td className="px-3 py-2"><div className="flex gap-1"><Button variant="ghost" size="icon" aria-label={`Sửa kết quả ${item.sample_code}`} onClick={() => { setEditing(item); setDrawer(true); }}><Pencil aria-hidden="true" /></Button>{(item.verdict === "WARNING" || item.verdict === "FAIL") && !item.capa_ticket_id ? <Button variant="ghost" size="icon" aria-label={`Lập CAPA cho ${item.sample_code}`} onClick={() => setCapaResult(item)}><ShieldAlert aria-hidden="true" /></Button> : null}</div></td> : null}</tr>)}</tbody></table></div></CardContent>
      </Card>
      <ResultDrawer key={`${editing?.id ?? "new"}-${drawer ? "open" : "closed"}`} open={drawer} result={editing} tests={testOptions} equipment={equipmentOptions} saving={write.isPending} error={write.error} onClose={() => { setDrawer(false); setEditing(null); }} onSubmit={(body) => write.mutate(body)} />
      {capaResult ? <RightDrawer open title="Lập SKPH / CAPA" description="Hành động này sẽ tạo liên kết idempotent với kết quả EQA." preventClose={capa.isPending} onClose={() => setCapaResult(null)} footer={<><Button variant="outline" onClick={() => setCapaResult(null)}>Hủy</Button><Button variant="destructive" onClick={() => capa.mutate(capaResult)} disabled={capa.isPending}>{capa.isPending ? "Đang tạo…" : "Tạo CAPA"}</Button></>}><div className="space-y-3 text-sm"><p>Kết quả <strong>{capaResult.sample_code}</strong> đang ở mức <strong>{capaResult.verdict}</strong>.</p>{capa.error ? <Alert variant="destructive"><AlertDescription>{errorText(capa.error)}</AlertDescription></Alert> : null}</div></RightDrawer> : null}
    </div>
  );
}

function ResultDrawer({ open, result, tests, equipment, saving, error, onClose, onSubmit }: { open: boolean; result: EqaResult | null; tests: EqaCatalogOption[]; equipment: EqaCatalogOption[]; saving: boolean; error: unknown; onClose: () => void; onSubmit: (body: CreateResultRequest | UpdateResultRequest) => void }) {
  const testLabel = (item: EqaCatalogOption) => `${item.code} · ${item.name}`;
  return <RightDrawer open={open} size="lg" title={result ? "Sửa kết quả EQA" : "Nhập kết quả EQA"} description="Tính điểm ISO 13528 sẽ được thực hiện ở máy chủ." preventClose={saving} onClose={onClose} footer={<><Button variant="outline" type="button" onClick={onClose}>Hủy</Button><Button type="submit" form="eqa-result-form" disabled={saving}>{saving ? "Đang lưu…" : "Lưu kết quả"}</Button></>}><form id="eqa-result-form" className="space-y-3" onSubmit={(event) => { event.preventDefault(); const form = event.currentTarget; const value = (name: string) => (form.elements.namedItem(name) as HTMLInputElement | HTMLSelectElement | HTMLTextAreaElement).value.trim(); const numberValue = (name: string) => value(name) ? Number(value(name)) : undefined; const type = value("assessment_type") as AssessmentType; const body: CreateResultRequest = { test_id: value("test_id"), equipment_id: value("equipment_id") || undefined, sample_code: value("sample_code"), assessment_type: type, peer_tier: value("peer_tier") as PeerTier, lab_value: numberValue("lab_value"), peer_mean: numberValue("peer_mean"), peer_sd: numberValue("peer_sd"), assigned_value: numberValue("assigned_value"), u_lab: numberValue("u_lab"), u_ref: numberValue("u_ref"), qualitative_expected: value("qualitative_expected") || undefined, qualitative_reported: value("qualitative_reported") || undefined, semi_quant_lab: numberValue("semi_quant_lab"), semi_quant_peer: numberValue("semi_quant_peer"), unit: value("unit") || undefined, note: value("note") || undefined }; if (result) { const { test_id: _testId, equipment_id: _equipmentId, sample_code: _sample, assessment_type: _type, peer_tier: _peer, ...update } = body; onSubmit(update); } else onSubmit(body); }}><fieldset className="space-y-3"><legend className="text-sm font-semibold">Thông tin điểm đo</legend><div className="grid gap-3 sm:grid-cols-2"><label className="block space-y-1 text-xs font-medium" htmlFor="eqa-test-id">Chỉ tiêu xét nghiệm<Select id="eqa-test-id" name="test_id" required disabled={Boolean(result)} defaultValue={result?.test_id ?? ""}><option value="">Chọn chỉ tiêu</option>{tests.map((item) => <option key={item.id} value={item.id}>{testLabel(item)}</option>)}</Select></label><label className="block space-y-1 text-xs font-medium" htmlFor="eqa-equipment-id">Thiết bị<Select id="eqa-equipment-id" name="equipment_id" disabled={Boolean(result)} defaultValue={result?.equipment_id ?? ""}><option value="">Không chọn thiết bị</option>{equipment.map((item) => <option key={item.id} value={item.id}>{testLabel(item)}</option>)}</Select></label></div><div className="grid gap-3 sm:grid-cols-3"><label className="block space-y-1 text-xs font-medium" htmlFor="eqa-sample-code">Mã mẫu<Input id="eqa-sample-code" name="sample_code" required disabled={Boolean(result)} defaultValue={result?.sample_code ?? "S1"} /></label><label className="block space-y-1 text-xs font-medium" htmlFor="eqa-assessment-type">Kiểu đánh giá<Select id="eqa-assessment-type" name="assessment_type" disabled={Boolean(result)} defaultValue={result?.assessment_type ?? "QUANT"}><option value="QUANT">Định lượng</option><option value="SEMI_QUANT">Bán định lượng</option><option value="QUAL">Định tính</option></Select></label><label className="block space-y-1 text-xs font-medium" htmlFor="eqa-peer-tier">Peer Group<Select id="eqa-peer-tier" name="peer_tier" disabled={Boolean(result)} defaultValue={result?.peer_tier ?? "SAME_INSTRUMENT"}><option value="ALL_METHODS">Tất cả phương pháp</option><option value="SAME_INSTRUMENT">Cùng thiết bị</option></Select></label></div><div className="grid gap-3 sm:grid-cols-4"><Field label="Giá trị Lab" name="lab_value" value={result?.lab_value} type="number" /><Field label="Peer mean" name="peer_mean" value={result?.peer_mean} type="number" /><Field label="Peer SD" name="peer_sd" value={result?.peer_sd} type="number" /><Field label="Đơn vị" name="unit" value={result?.unit} /></div><div className="grid gap-3 sm:grid-cols-3"><Field label="Giá trị gán" name="assigned_value" value={result?.assigned_value} type="number" /><Field label="u Lab" name="u_lab" value={result?.u_lab} type="number" /><Field label="u Ref" name="u_ref" value={result?.u_ref} type="number" /></div><div className="grid gap-3 sm:grid-cols-2"><Field label="Semi-quant Lab" name="semi_quant_lab" value={result?.semi_quant_lab} type="number" /><Field label="Semi-quant Peer" name="semi_quant_peer" value={result?.semi_quant_peer} type="number" /></div><div className="grid gap-3 sm:grid-cols-2"><Field label="Kỳ vọng định tính" name="qualitative_expected" value={result?.qualitative_expected} /><Field label="Báo cáo định tính" name="qualitative_reported" value={result?.qualitative_reported} /></div><label className="block space-y-1 text-xs font-medium" htmlFor="eqa-note">Ghi chú<textarea id="eqa-note" name="note" defaultValue={result?.note ?? ""} className="min-h-20 w-full rounded-md border border-input bg-card px-3 py-2 text-sm" /></label></fieldset>{error ? <Alert variant="destructive"><AlertDescription>{errorText(error)}</AlertDescription></Alert> : null}</form></RightDrawer>;
}

function Field({ label, name, value, type = "text" }: { label: string; name: string; value: number | string | null | undefined; type?: "text" | "number" }) {
  return <label className="block space-y-1 text-xs font-medium" htmlFor={`eqa-${name}`}>{label}<Input id={`eqa-${name}`} name={name} type={type} step={type === "number" ? "any" : undefined} defaultValue={value ?? ""} /></label>;
}
