import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Pencil, Plus, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { lisBridgeApi } from "../api";
import { errorMessage } from "../permissions";
import type { ChannelMapping, CreateMappingRequest, SourceType } from "../types";

interface MappingsTabProps { canEdit: boolean; }
const emptyForm: CreateMappingRequest = { source_type: "ANALYZER", raw_test_code: "", equipment_id: "", test_id: "", level_no: 1, unit_multiplier: 1 };

export function MappingsTab({ canEdit }: MappingsTabProps) {
  const client = useQueryClient();
  const query = useQuery({ queryKey: ["lis-bridge", "mappings"], queryFn: lisBridgeApi.listMappings });
  const [search, setSearch] = React.useState("");
  const [drawerOpen, setDrawerOpen] = React.useState(false);
  const [editing, setEditing] = React.useState<ChannelMapping | null>(null);
  const [form, setForm] = React.useState<CreateMappingRequest>(emptyForm);
  const [error, setError] = React.useState<string | null>(null);
  const invalidate = () => void client.invalidateQueries({ queryKey: ["lis-bridge", "mappings"] });
  const closeDrawer = () => { setDrawerOpen(false); setEditing(null); setForm(emptyForm); };
  const save = useMutation({ mutationFn: async (): Promise<ChannelMapping | { updated: boolean }> => editing ? lisBridgeApi.updateMapping(editing.id, { ...form, is_active: editing.is_active }) : lisBridgeApi.createMapping(form), onSuccess: () => { invalidate(); closeDrawer(); }, onError: (e) => setError(errorMessage(e, "Không thể lưu ánh xạ.")) });
  const remove = useMutation({ mutationFn: (id: string) => lisBridgeApi.deleteMapping(id), onSuccess: invalidate, onError: (e) => setError(errorMessage(e, "Không thể xóa ánh xạ.")) });
  const rows = (query.data ?? []).filter((row) => row.raw_test_code.toLowerCase().includes(search.toLowerCase()));
  const openEdit = (row?: ChannelMapping) => { setEditing(row ?? null); setForm(row ? { source_type: row.source_type, raw_test_code: row.raw_test_code, qc_sample_pattern: row.qc_sample_pattern, raw_level_code: row.raw_level_code, equipment_id: row.equipment_id, test_id: row.test_id, level_no: row.level_no, unit_multiplier: row.unit_multiplier } : { ...emptyForm }); setDrawerOpen(true); };
  const update = <K extends keyof CreateMappingRequest>(key: K, value: CreateMappingRequest[K]) => setForm((current) => ({ ...current, [key]: value }));
  return <div className="space-y-4"><Card><CardHeader className="flex-row items-center justify-between"><div><CardTitle>Ánh xạ mã LIS / máy xét nghiệm</CardTitle><p className="mt-1 text-xs text-muted-foreground">Đối chiếu mã thô với chuỗi IQC nội bộ.</p></div>{canEdit && <Button size="sm" onClick={() => openEdit()}><Plus className="mr-1.5 size-3.5"/>Thêm ánh xạ</Button>}</CardHeader><CardContent><Input value={search} onChange={(e) => setSearch(e.target.value)} placeholder="Tìm mã thô…" aria-label="Tìm ánh xạ"/><div className="mt-3 overflow-x-auto"><table className="w-full text-left text-xs"><thead><tr className="h-9 border-b border-border text-muted-foreground"><th className="px-2">Nguồn</th><th className="px-2">Mã thô</th><th className="px-2">Thiết bị</th><th className="px-2">Test ID</th><th className="px-2 text-right">Hệ số</th><th className="px-2">Trạng thái</th>{canEdit && <th className="px-2">Thao tác</th>}</tr></thead><tbody>{rows.map((row) => <tr key={row.id} className="h-10 border-b border-border"><td className="px-2">{row.source_type}</td><td className="px-2 font-medium">{row.raw_test_code}</td><td className="px-2">{row.equipment_id}</td><td className="px-2">{row.test_id}</td><td className="px-2 text-right tabular-nums">{row.unit_multiplier}</td><td className="px-2">{row.is_active ? "Bật" : "Tắt"}</td>{canEdit && <td className="px-2"><Button variant="ghost" size="icon" onClick={() => openEdit(row)} aria-label="Sửa ánh xạ"><Pencil className="size-3.5"/></Button><Button variant="ghost" size="icon" onClick={() => remove.mutate(row.id)} aria-label="Xóa ánh xạ"><Trash2 className="size-3.5 text-destructive"/></Button></td>}</tr>)}</tbody></table>{rows.length === 0 && <p className="py-8 text-center text-xs text-muted-foreground">Chưa có ánh xạ phù hợp.</p>}</div></CardContent></Card>{error && <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive">{error}</div>}<RightDrawer open={drawerOpen} onClose={closeDrawer} title={editing ? "Sửa ánh xạ" : "Thêm ánh xạ"} footer={<Button disabled={!form.raw_test_code || save.isPending} onClick={() => save.mutate()}>Lưu ánh xạ</Button>}><div className="space-y-3"><label className="text-xs font-medium">Nguồn<select value={form.source_type} onChange={(e) => update("source_type", e.target.value as SourceType)} className="mt-1 h-9 w-full rounded-md border border-input bg-background px-2 text-sm"><option value="ANALYZER">ANALYZER</option><option value="LIS">LIS</option></select></label><label className="text-xs font-medium">Mã thô<Input value={form.raw_test_code} onChange={(e) => update("raw_test_code", e.target.value)} /></label><label className="text-xs font-medium">Thiết bị ID<Input value={form.equipment_id} onChange={(e) => update("equipment_id", e.target.value)} /></label><label className="text-xs font-medium">Test ID<Input value={form.test_id} onChange={(e) => update("test_id", e.target.value)} /></label><label className="text-xs font-medium">Mức QC<Input type="number" value={form.level_no} onChange={(e) => update("level_no", Number(e.target.value))} /></label><label className="text-xs font-medium">Hệ số quy đổi<Input type="number" step="any" value={form.unit_multiplier} onChange={(e) => update("unit_multiplier", Number(e.target.value))} /></label></div></RightDrawer></div>;
}
