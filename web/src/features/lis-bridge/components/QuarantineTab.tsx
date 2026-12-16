import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { CheckCircle2, Loader2, XCircle } from "lucide-react";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import { lisBridgeApi } from "../api";
import { errorMessage, statusLabel } from "../permissions";
import type { QuarantineItem } from "../types";

interface QuarantineTabProps { canProcess: boolean; }
export function QuarantineTab({ canProcess }: QuarantineTabProps) {
  const client = useQueryClient();
  const query = useQuery({ queryKey: ["lis-bridge", "quarantine"], queryFn: lisBridgeApi.listQuarantine });
  const [selected, setSelected] = React.useState<QuarantineItem | null>(null);
  const [chainId, setChainId] = React.useState("");
  const [error, setError] = React.useState<string | null>(null);
  const invalidate = () => { void client.invalidateQueries({ queryKey: ["lis-bridge", "quarantine"] }); void client.invalidateQueries({ queryKey: ["lis-bridge", "stats"] }); };
  const reprocess = useMutation({ mutationFn: () => lisBridgeApi.reprocessQuarantine(selected?.id ?? "", chainId), onSuccess: () => { invalidate(); setSelected(null); }, onError: (e) => setError(errorMessage(e, "Không thể đẩy bản ghi sang IQC.")) });
  const dismiss = useMutation({ mutationFn: (id: string) => lisBridgeApi.dismissQuarantine(id), onSuccess: invalidate, onError: (e) => setError(errorMessage(e, "Không thể bỏ qua bản ghi.")) });
  const rows = query.data ?? [];
  return <div className="space-y-4"><Card><CardHeader><CardTitle className="flex items-center gap-2">Hàng đợi cách ly <span className="rounded-full bg-amber-100 px-2 py-0.5 text-xs text-amber-800">{rows.length}</span></CardTitle><p className="text-xs text-muted-foreground">Bản ghi chưa khớp mapping hoặc không hợp lệ cần QA/KTV xử lý.</p></CardHeader><CardContent><div className="overflow-x-auto"><table className="w-full text-left text-xs" aria-busy={query.isPending}><caption className="sr-only">Hàng đợi cách ly LIS</caption><thead><tr className="h-9 border-b border-border text-muted-foreground"><th scope="col" className="px-2">Lý do</th><th scope="col" className="px-2">Nguồn</th><th scope="col" className="px-2">Giá trị</th><th scope="col" className="px-2">Thời điểm nhận</th>{canProcess && <th scope="col" className="px-2">Xử lý</th>}</tr></thead><tbody>{query.isPending ? <tr><td colSpan={canProcess ? 5 : 4} className="py-8 text-center text-muted-foreground"><span className="inline-flex items-center gap-2" role="status"><Loader2 className="size-4 animate-spin" aria-hidden="true" />Đang tải hàng đợi…</span></td></tr> : query.isError ? <tr><td colSpan={canProcess ? 5 : 4} className="py-8 text-center text-destructive" role="alert">Không thể tải hàng đợi cách ly.</td></tr> : rows.map((row) => <tr key={row.id} className="h-10 border-b border-border"><td className="px-2"><span className="rounded bg-amber-100 px-1.5 py-0.5 text-amber-800">{statusLabel(row.reason)}</span></td><td className="px-2">{row.source}</td><td className="px-2 font-mono">{row.value ?? row.qual_value ?? "—"}</td><td className="px-2">{new Date(row.ingested_at).toLocaleString("vi-VN")}</td>{canProcess && <td className="px-2"><Button size="sm" variant="outline" onClick={() => setSelected(row)}><CheckCircle2 className="mr-1.5 size-3.5"/>Ánh xạ nhanh</Button><Button size="icon" variant="ghost" onClick={() => dismiss.mutate(row.id)} aria-label="Bỏ qua"><XCircle className="size-3.5 text-destructive"/></Button></td>}</tr>)}</tbody></table>{rows.length === 0 && <p className="py-8 text-center text-xs text-muted-foreground">Hàng đợi đang trống.</p>}</div></CardContent></Card>{error && <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive">{error}</div>}<RightDrawer open={Boolean(selected)} onClose={() => setSelected(null)} title="Ánh xạ nhanh sang IQC" description="Chọn chain_id đã được cấu hình để đưa điểm vào hàng chờ IQC." footer={<Button disabled={!chainId.trim() || reprocess.isPending} onClick={() => reprocess.mutate()}>Đẩy sang IQC</Button>}><div className="space-y-3"><div className="rounded-md border border-border bg-muted/30 p-3 text-xs">Bản ghi: <span className="font-mono">{selected?.source_message_id}</span></div><label className="text-xs font-medium">Chain ID đích<Input value={chainId} onChange={(e) => setChainId(e.target.value)} placeholder="UUID của chuỗi IQC" /></label></div></RightDrawer></div>;
}
