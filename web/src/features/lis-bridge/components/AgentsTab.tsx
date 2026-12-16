import * as React from "react";
import { useMutation, useQuery, useQueryClient } from "@tanstack/react-query";
import { Copy, Pencil, Plus, RotateCcw, ShieldOff, Terminal, Trash2, ToggleLeft, ToggleRight } from "lucide-react";
import { ApiError } from "@/lib/api";
import { Button } from "@/components/ui/button";
import { Card, CardContent, CardHeader, CardTitle } from "@/components/ui/card";
import { ConfirmDialog } from "@/components/ui/confirm-dialog";
import { Input } from "@/components/ui/input";
import { ModalDialog } from "@/components/ui/modal-dialog";
import { RightDrawer } from "@/components/ui/right-drawer";
import { lisBridgeApi } from "../api";
import { errorMessage, statusLabel } from "../permissions";
import type { CreateChannelRequest, EdgeAgent, EdgeChannel } from "../types";
import { ChannelConfigDrawer } from "./ChannelConfigDrawer";

interface AgentsTabProps { canAdminister: boolean; canOperate: boolean; }
type ConfirmAction =
  | { type: "rotate"; id: string; label: string }
  | { type: "revoke"; id: string; label: string }
  | { type: "delete_channel"; id: string; label: string };

export function AgentsTab({ canAdminister, canOperate }: AgentsTabProps) {
  const client = useQueryClient();
  const agents = useQuery({ queryKey: ["lis-bridge", "agents"], queryFn: lisBridgeApi.listAgents });
  const channels = useQuery({ queryKey: ["lis-bridge", "channels"], queryFn: lisBridgeApi.listChannels });
  const [agentName, setAgentName] = React.useState("");
  const [token, setToken] = React.useState<string | null>(null);
  const [selected, setSelected] = React.useState<EdgeAgent | null>(null);
  const [confirmAction, setConfirmAction] = React.useState<ConfirmAction | null>(null);
  const [dryRunChannel, setDryRunChannel] = React.useState<string | null>(null);
  const [channelDrawer, setChannelDrawer] = React.useState(false);
  const [editingChannel, setEditingChannel] = React.useState<EdgeChannel | null>(null);
  const [sample, setSample] = React.useState("");
  const [dryResult, setDryResult] = React.useState<string | null>(null);
  const [error, setError] = React.useState<string | null>(null);

  const invalidate = () => void client.invalidateQueries({ queryKey: ["lis-bridge"] });
  const create = useMutation({ mutationFn: () => lisBridgeApi.createAgent(agentName.trim()), onSuccess: (data) => { setSelected(null); setToken(data.raw_token); setAgentName(""); invalidate(); }, onError: (e) => setError(errorMessage(e, "Không thể tạo trạm Edge.")) });
  const rotate = useMutation({ mutationFn: (id: string) => lisBridgeApi.rotateAgent(id), onSuccess: (data) => { setConfirmAction(null); setToken(data.raw_token); invalidate(); }, onError: (e) => { setConfirmAction(null); setError(errorMessage(e, "Không thể xoay vòng token.")); } });
  const revoke = useMutation({ mutationFn: (id: string) => lisBridgeApi.revokeAgent(id), onSuccess: () => { setConfirmAction(null); invalidate(); }, onError: (e) => { setConfirmAction(null); setError(errorMessage(e, "Không thể thu hồi trạm Edge.")); } });
  const dryRun = useMutation({ mutationFn: () => lisBridgeApi.dryRun({ channel_id: dryRunChannel ?? "", sample_frame: sample }), onSuccess: (data) => setDryResult(JSON.stringify(data, null, 2)), onError: (e) => setDryResult(e instanceof ApiError ? `${e.status}: ${e.detail}` : errorMessage(e, "Dry-Run thất bại.")) });
  const createChannel = useMutation({ mutationFn: (body: CreateChannelRequest) => lisBridgeApi.createChannel(body), onSuccess: () => { setChannelDrawer(false); setEditingChannel(null); invalidate(); }, onError: (e) => setError(errorMessage(e, "Không thể tạo kênh vật lý.")) });
  const updateChannel = useMutation({ mutationFn: ({ id, body }: { id: string; body: CreateChannelRequest }) => lisBridgeApi.updateChannel(id, body), onSuccess: () => { setChannelDrawer(false); setEditingChannel(null); invalidate(); }, onError: (e) => setError(errorMessage(e, "Không thể cập nhật kênh vật lý.")) });
  const deleteChannel = useMutation({ mutationFn: (id: string) => lisBridgeApi.deleteChannel(id), onSuccess: () => { setConfirmAction(null); invalidate(); }, onError: (e) => { setConfirmAction(null); setError(errorMessage(e, "Không thể xóa kênh vật lý.")); } });
  const command = useMutation({ mutationFn: lisBridgeApi.createCommand, onSuccess: invalidate, onError: (e) => setError(errorMessage(e, "Không thể phát lệnh Edge.")) });
  const saveChannel = (body: CreateChannelRequest) => { if (editingChannel) updateChannel.mutate({ id: editingChannel.id, body }); else createChannel.mutate(body); };

  const confirmPending = rotate.isPending || revoke.isPending || deleteChannel.isPending;
  const runConfirmedAction = () => {
    if (!confirmAction) return;
    if (confirmAction.type === "rotate") rotate.mutate(confirmAction.id);
    else if (confirmAction.type === "revoke") revoke.mutate(confirmAction.id);
    else deleteChannel.mutate(confirmAction.id);
  };
  const confirmMeta = confirmAction?.type === "rotate"
    ? { title: "Xác nhận xoay vòng token Edge", description: `Token hiện tại của trạm "${confirmAction.label}" sẽ mất hiệu lực ngay lập tức và cần cập nhật token mới cho daemon Edge.`, confirmLabel: "Xoay token" }
    : confirmAction?.type === "revoke"
      ? { title: "Xác nhận thu hồi trạm Edge", description: `Trạm "${confirmAction.label}" sẽ bị thu hồi vĩnh viễn và không thể đồng bộ dữ liệu tiếp cho tới khi đăng ký trạm mới.`, confirmLabel: "Thu hồi trạm" }
      : { title: "Xác nhận xóa kênh vật lý", description: `Xóa vĩnh viễn cấu hình kênh "${confirmAction?.label ?? ""}" khỏi trạm Edge?`, confirmLabel: "Xóa kênh" };

  return (
    <div className="space-y-4">
      {error && <div role="alert" className="rounded-md border border-destructive/40 bg-destructive/10 px-3 py-2 text-xs text-destructive">{error}</div>}
      <AgentCard agents={agents.data ?? []} loading={agents.isPending} error={agents.error} canAdminister={canAdminister} onRotate={(agent) => setConfirmAction({ type: "rotate", id: agent.id, label: agent.device_name })} onRevoke={(agent) => setConfirmAction({ type: "revoke", id: agent.id, label: agent.device_name })} onAdd={() => setSelected({ id: "new", tenant_id: "", device_name: "", status: "OFFLINE", last_heartbeat_at: null, daemon_version: null, pending_offline_count: 0, connection_info_json: {}, created_at: "", updated_at: "" })} />
      <ChannelCard channels={channels.data ?? []} loading={channels.isPending} error={channels.error} canAdminister={canAdminister} canOperate={canOperate} onAdd={() => { setEditingChannel(null); setChannelDrawer(true); }} onEdit={(channel) => { setEditingChannel(channel); setChannelDrawer(true); }} onToggle={(channel) => updateChannel.mutate({ id: channel.id, body: { agent_id: channel.agent_id, equipment_id: channel.equipment_id, source_type: channel.source_type, channel_type: channel.channel_type, enabled: !channel.enabled, transport_config: channel.transport_config, dialect_profile: channel.dialect_profile } })} onDelete={(channel) => setConfirmAction({ type: "delete_channel", id: channel.id, label: `${channel.channel_type} · ${channel.source_type}` })} onDryRun={setDryRunChannel} onCommand={(channel, commandType) => command.mutate({ agent_id: channel.agent_id, channel_id: channel.id, command_type: commandType, payload: {} })} />
      <ConfirmDialog open={Boolean(confirmAction)} onClose={() => setConfirmAction(null)} onConfirm={runConfirmedAction} title={confirmMeta.title} description={confirmMeta.description} confirmLabel={confirmMeta.confirmLabel} destructive busy={confirmPending} />
      <RightDrawer open={Boolean(selected)} onClose={() => setSelected(null)} title="Tạo trạm Edge" size="sm" footer={<Button disabled={!agentName.trim() || create.isPending} onClick={() => create.mutate()}>Tạo trạm</Button>}><div className="space-y-3"><label className="text-xs font-medium" htmlFor="edge-device-name">Tên trạm</label><Input id="edge-device-name" value={agentName} onChange={(e) => setAgentName(e.target.value)} placeholder="Máy Edge khoa xét nghiệm" /></div></RightDrawer>
      <ModalDialog open={Boolean(token)} onClose={() => setToken(null)} title="Token Edge — chỉ hiển thị một lần" description="Sao chép token ngay bây giờ. Sau khi đóng, token không thể xem lại."><div className="space-y-3"><div className="rounded-md border border-amber-300 bg-amber-50 p-3 text-xs text-amber-900">Không gửi token qua tin nhắn hoặc lưu vào mã nguồn.</div><div className="flex gap-2"><Input readOnly value={token ?? ""} aria-label="Token Edge"/><Button onClick={() => void navigator.clipboard.writeText(token ?? "")}><Copy className="mr-1.5 size-4"/>Sao chép</Button></div></div></ModalDialog>
      <RightDrawer open={Boolean(dryRunChannel)} onClose={() => { setDryRunChannel(null); setDryResult(null); }} title="Dry-Run khung tin Zero-PII" size="lg" footer={<Button disabled={!sample.trim() || dryRun.isPending} onClick={() => dryRun.mutate()}>Giải mã mẫu</Button>}><div className="space-y-3"><textarea value={sample} onChange={(e) => setSample(e.target.value)} className="min-h-48 w-full rounded-md border border-input bg-background p-3 font-mono text-xs" placeholder="Dán khung HL7/ASTM đã loại P/PID" aria-label="Khung tin mẫu" />{dryResult && <pre className="max-h-72 overflow-auto rounded-md bg-muted p-3 text-xs">{dryResult}</pre>}</div></RightDrawer>
      <ChannelConfigDrawer open={channelDrawer} channel={editingChannel} agents={agents.data ?? []} onClose={() => { setChannelDrawer(false); setEditingChannel(null); }} onSubmit={saveChannel} pending={createChannel.isPending || updateChannel.isPending} />
    </div>
  );
}

interface AgentCardProps {
  agents: ReadonlyArray<EdgeAgent>;
  loading: boolean;
  error: unknown;
  canAdminister: boolean;
  onAdd: () => void;
  onRotate: (agent: EdgeAgent) => void;
  onRevoke: (agent: EdgeAgent) => void;
}

function AgentCard({ agents, loading, error, canAdminister, onAdd, onRotate, onRevoke }: AgentCardProps) {
  return <Card><CardHeader className="flex-row items-center justify-between"><div><CardTitle>Trạm Edge cục bộ</CardTitle><p className="mt-1 text-xs text-muted-foreground">Theo dõi heartbeat, daemon và hàng đợi offline.</p></div>{canAdminister && <Button size="sm" onClick={onAdd}><Plus className="mr-1.5 size-3.5" />Thêm trạm</Button>}</CardHeader><CardContent>{loading ? <p className="py-6 text-center text-sm text-muted-foreground" role="status">Đang tải trạm Edge…</p> : error ? <p className="py-6 text-center text-sm text-destructive" role="alert">Không thể tải danh sách trạm Edge.</p> : agents.length === 0 ? <p className="py-6 text-center text-sm text-muted-foreground">Chưa có trạm Edge.</p> : null}<div className="grid gap-3 md:grid-cols-2">{agents.map((agent) => <div key={agent.id} className="rounded-md border border-border p-3"><div className="flex items-start justify-between gap-2"><div><div className="font-medium">{agent.device_name}</div><div className="mt-1 text-xs text-muted-foreground">{statusLabel(agent.status)} · daemon {agent.daemon_version ?? "—"}</div></div><span className="rounded-full bg-muted px-2 py-0.5 text-[11px]">{agent.pending_offline_count} chờ</span></div><div className="mt-3 flex flex-wrap gap-2 text-[11px] text-muted-foreground"><span>Heartbeat: {agent.last_heartbeat_at ? new Date(agent.last_heartbeat_at).toLocaleString("vi-VN") : "chưa có"}</span><span>Cổng: {agent.connection_info_json.scanned_ports?.join(", ") || "chưa quét"}</span></div>{canAdminister && agent.status !== "REVOKED" && <div className="mt-3 flex gap-2"><Button variant="outline" size="sm" onClick={() => onRotate(agent)}><RotateCcw className="mr-1.5 size-3.5" />Xoay token</Button><Button variant="outline" size="sm" onClick={() => onRevoke(agent)}><ShieldOff className="mr-1.5 size-3.5" />Thu hồi</Button></div>}</div>)}</div></CardContent></Card>;
}

interface ChannelCardProps {
  channels: ReadonlyArray<EdgeChannel>;
  loading: boolean;
  error: unknown;
  canAdminister: boolean;
  canOperate: boolean;
  onAdd: () => void;
  onEdit: (channel: EdgeChannel) => void;
  onToggle: (channel: EdgeChannel) => void;
  onDelete: (channel: EdgeChannel) => void;
  onDryRun: (id: string) => void;
  onCommand: (channel: EdgeChannel, commandType: "TEST_PORT" | "RELOAD_CONFIG") => void;
}

function ChannelCard({ channels, loading, error, canAdminister, canOperate, onAdd, onEdit, onToggle, onDelete, onDryRun, onCommand }: ChannelCardProps) {
  return <Card><CardHeader className="flex-row items-center justify-between"><CardTitle>Kênh vật lý & kiểm thử khung tin</CardTitle>{canAdminister && <Button size="sm" onClick={onAdd}><Plus className="mr-1.5 size-3.5"/>Thêm kênh</Button>}</CardHeader><CardContent>{loading ? <p className="py-6 text-center text-sm text-muted-foreground" role="status">Đang tải kênh vật lý…</p> : error ? <p className="py-6 text-center text-sm text-destructive" role="alert">Không thể tải danh sách kênh vật lý.</p> : channels.length === 0 ? <p className="py-6 text-center text-sm text-muted-foreground">Chưa có kênh vật lý.</p> : null}<div className="grid gap-2 md:grid-cols-2">{channels.map((channel) => <div key={channel.id} className="flex items-center justify-between gap-2 rounded-md border border-border p-3"><div><div className="font-medium">{channel.channel_type} · {channel.source_type}</div><div className="text-xs text-muted-foreground">{channel.enabled ? "Đang bật" : "Đang tắt"} · cấu hình {channel.config_version}</div></div><div className="flex flex-wrap gap-1.5">{canOperate && <Button size="sm" variant="outline" onClick={() => onDryRun(channel.id)}><Terminal className="mr-1.5 size-3.5" />Dry-Run</Button>}{canAdminister && <><Button size="sm" variant="outline" aria-label="Chỉnh sửa kênh" onClick={() => onEdit(channel)}><Pencil className="size-3.5" /></Button><Button size="sm" variant="outline" aria-label="Bật tắt kênh" onClick={() => onToggle(channel)}>{channel.enabled ? <ToggleRight className="size-3.5" /> : <ToggleLeft className="size-3.5" />}</Button><Button size="sm" variant="outline" aria-label="Xóa kênh" onClick={() => onDelete(channel)}><Trash2 className="size-3.5" /></Button><Button size="sm" variant="outline" onClick={() => onCommand(channel, "TEST_PORT")}>Test cổng</Button><Button size="sm" variant="outline" onClick={() => onCommand(channel, "RELOAD_CONFIG")}>Nạp lại</Button></>}</div></div>)}</div>{canAdminister && <p className="mt-3 text-xs text-muted-foreground">Lệnh kiểm tra cổng và nạp lại cấu hình chỉ dành cho quản trị.</p>}</CardContent></Card>;
}
