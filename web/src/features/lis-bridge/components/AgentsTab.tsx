import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Copy, Plus, RotateCcw, ShieldOff, Terminal } from "lucide-react";
import { ApiError } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { Input } from "@/components/ui/input";
import { ModalDialog } from "@/components/ui/modal-dialog";
import { RightDrawer } from "@/components/ui/right-drawer";
import { lisBridgeApi } from "../api";
import { errorMessage, statusLabel } from "../permissions";
import type { EdgeAgent } from "../types";

interface AgentsTabProps { canAdminister: boolean; canOperate: boolean; }

export function AgentsTab({ canAdminister, canOperate }: AgentsTabProps) {
  const client = useQueryClient();
  const agents = useQuery({ queryKey: ["lis-bridge", "agents"], queryFn: lisBridgeApi.listAgents });
  const channels = useQuery({ queryKey: ["lis-bridge", "channels"], queryFn: lisBridgeApi.listChannels });
  const [agentName, setAgentName] = React.useState("");
  const [token, setToken] = React.useState<string | null>(null);
  const [selected, setSelected] = React.useState<EdgeAgent | null>(null);
  const [dryRunChannel, setDryRunChannel] = React.useState<string | null>(null);
  const [channelDrawer, setChannelDrawer] = React.useState(false);
  const [channelAgent, setChannelAgent] = React.useState("");
  const [channelEquipment, setChannelEquipment] = React.useState("");
  const [sample, setSample] = React.useState("");
  const [dryResult, setDryResult] = React.useState<string | null>(null);
  const [error, setError] = React.useState<string | null>(null);

  const invalidate = () => void client.invalidateQueries({ queryKey: ["lis-bridge"] });
  const create = useMutation({ mutationFn: () => lisBridgeApi.createAgent(agentName.trim()), onSuccess: (data) => { setToken(data.raw_token); setAgentName(""); invalidate(); }, onError: (e) => setError(errorMessage(e, "Không thể tạo trạm Edge.")) });
  const rotate = useMutation({ mutationFn: (id: string) => lisBridgeApi.rotateAgent(id), onSuccess: (data) => { setToken(data.raw_token); invalidate(); }, onError: (e) => setError(errorMessage(e, "Không thể xoay vòng token.")) });
  const revoke = useMutation({ mutationFn: (id: string) => lisBridgeApi.revokeAgent(id), onSuccess: invalidate, onError: (e) => setError(errorMessage(e, "Không thể thu hồi trạm Edge.")) });
  const dryRun = useMutation({ mutationFn: () => lisBridgeApi.dryRun({ channel_id: dryRunChannel ?? "", sample_frame: sample }), onSuccess: (data) => setDryResult(JSON.stringify(data, null, 2)), onError: (e) => setDryResult(e instanceof ApiError ? `${e.status}: ${e.detail}` : errorMessage(e, "Dry-Run thất bại.")) });
  const createChannel = useMutation({ mutationFn: () => lisBridgeApi.createChannel({ agent_id: channelAgent, equipment_id: channelEquipment, source_type: "ANALYZER", channel_type: "TCP_CLIENT", transport_config: { type: "TCP_CLIENT", host: "127.0.0.1", port: 9100, mllp_enabled: false, reconnect_interval_secs: 5 }, dialect_profile: { dialect: "CUSTOM", message_format: "HL7", field_separator: "|", segment_terminator: "\\r" } }), onSuccess: () => { setChannelDrawer(false); invalidate(); }, onError: (e) => setError(errorMessage(e, "Không thể tạo kênh vật lý.")) });

  return <div className="space-y-4">
    {error && <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive">{error}</div>}
    <Card>
      <CardHeader className="flex-row items-center justify-between"><div><CardTitle>Trạm Edge cục bộ</CardTitle><p className="mt-1 text-xs text-muted-foreground">Theo dõi heartbeat, daemon và hàng đợi offline.</p></div>{canAdminister && <Button size="sm" onClick={() => setSelected({ id: "new", tenant_id: "", device_name: "", status: "OFFLINE", last_heartbeat_at: null, daemon_version: null, pending_offline_count: 0, connection_info_json: {}, created_at: "", updated_at: "" })}><Plus className="mr-1.5 size-3.5" />Thêm trạm</Button>}</CardHeader>
      <CardContent><div className="grid gap-3 md:grid-cols-2">{agents.data?.map((agent) => <div key={agent.id} className="rounded-md border border-border p-3"><div className="flex items-start justify-between gap-2"><div><div className="font-medium">{agent.device_name}</div><div className="mt-1 text-xs text-muted-foreground">{statusLabel(agent.status)} · daemon {agent.daemon_version ?? "—"}</div></div><span className="rounded-full bg-muted px-2 py-0.5 text-[11px]">{agent.pending_offline_count} chờ</span></div><div className="mt-3 flex flex-wrap gap-2 text-[11px] text-muted-foreground"><span>Heartbeat: {agent.last_heartbeat_at ? new Date(agent.last_heartbeat_at).toLocaleString("vi-VN") : "chưa có"}</span><span>Cổng: {agent.connection_info_json.scanned_ports?.join(", ") || "chưa quét"}</span></div>{canAdminister && <div className="mt-3 flex gap-2"><Button variant="outline" size="sm" onClick={() => rotate.mutate(agent.id)}><RotateCcw className="mr-1.5 size-3.5" />Xoay token</Button><Button variant="outline" size="sm" onClick={() => revoke.mutate(agent.id)}><ShieldOff className="mr-1.5 size-3.5" />Thu hồi</Button></div>}</div>)}</div></CardContent>
    </Card>
    <Card><CardHeader className="flex-row items-center justify-between"><CardTitle>Kênh vật lý & kiểm thử khung tin</CardTitle>{canAdminister && <Button size="sm" onClick={() => setChannelDrawer(true)}><Plus className="mr-1.5 size-3.5"/>Thêm kênh</Button>}</CardHeader><CardContent><div className="grid gap-2 md:grid-cols-2">{channels.data?.map((channel) => <div key={channel.id} className="flex items-center justify-between rounded-md border border-border p-3"><div><div className="font-medium">{channel.channel_type} · {channel.source_type}</div><div className="text-xs text-muted-foreground">Phiên bản cấu hình {channel.config_version}</div></div>{canOperate && <Button size="sm" variant="outline" onClick={() => setDryRunChannel(channel.id)}><Terminal className="mr-1.5 size-3.5" />Dry-Run</Button>}</div>)}</div>{canAdminister && <p className="mt-3 text-xs text-muted-foreground">Form kênh chi tiết và lệnh TEST_PORT/RELOAD_CONFIG sẽ dùng cùng Drawer cấu hình; LAB_STAFF chỉ được Dry-Run.</p>}</CardContent></Card>
    <ModalDialog open={Boolean(token)} onClose={() => setToken(null)} title="Token Edge — chỉ hiển thị một lần" description="Sao chép token ngay bây giờ. Sau khi đóng, token không thể xem lại."><div className="space-y-3"><div className="rounded-md border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900">Không gửi token qua tin nhắn hoặc lưu vào mã nguồn.</div><div className="flex gap-2"><Input readOnly value={token ?? ""} aria-label="Token Edge"/><Button onClick={() => void navigator.clipboard.writeText(token ?? "")}><Copy className="mr-1.5 size-4"/>Sao chép</Button></div></div></ModalDialog>
    <RightDrawer open={Boolean(selected)} onClose={() => setSelected(null)} title="Tạo trạm Edge" size="sm" footer={<Button disabled={!agentName.trim() || create.isPending} onClick={() => create.mutate()}>Tạo trạm</Button>}><div className="space-y-3"><label className="text-xs font-medium" htmlFor="edge-device-name">Tên trạm</label><Input id="edge-device-name" value={agentName} onChange={(e) => setAgentName(e.target.value)} placeholder="Máy Edge khoa xét nghiệm" /></div></RightDrawer>
    <RightDrawer open={Boolean(dryRunChannel)} onClose={() => { setDryRunChannel(null); setDryResult(null); }} title="Dry-Run khung tin Zero-PII" size="lg" footer={<Button disabled={!sample.trim() || dryRun.isPending} onClick={() => dryRun.mutate()}>Giải mã mẫu</Button>}><div className="space-y-3"><textarea value={sample} onChange={(e) => setSample(e.target.value)} className="min-h-48 w-full rounded-md border border-input bg-background p-3 font-mono text-xs" placeholder="Dán khung HL7/ASTM đã loại P/PID" aria-label="Khung tin mẫu" />{dryResult && <pre className="max-h-72 overflow-auto rounded-md bg-muted p-3 text-xs">{dryResult}</pre>}</div></RightDrawer>
    <RightDrawer open={channelDrawer} onClose={() => setChannelDrawer(false)} title="Thêm kênh vật lý" footer={<Button disabled={!channelAgent || !channelEquipment || createChannel.isPending} onClick={() => createChannel.mutate()}>Tạo kênh</Button>}><div className="space-y-3"><label className="text-xs font-medium">Agent ID<Input value={channelAgent} onChange={(e) => setChannelAgent(e.target.value)} /></label><label className="text-xs font-medium">Thiết bị ID<Input value={channelEquipment} onChange={(e) => setChannelEquipment(e.target.value)} /></label><div className="rounded-md border border-border bg-muted/30 p-3 text-xs">Mặc định TCP Client + HL7 Custom. Có thể chỉnh đầy đủ transport/dialect sau khi tạo.</div></div></RightDrawer>
  </div>;
}
