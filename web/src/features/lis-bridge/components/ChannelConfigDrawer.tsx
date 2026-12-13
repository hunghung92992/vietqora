import * as React from "react";
import { Button } from "@/components/ui/button";
import { Input } from "@/components/ui/input";
import { RightDrawer } from "@/components/ui/right-drawer";
import type {
  AnalyzerDialectProfile,
  ChannelType,
  CreateChannelRequest,
  EdgeChannel,
  SourceType,
  TransportConfig,
} from "../types";

interface ChannelConfigDrawerProps {
  open: boolean;
  channel: EdgeChannel | null;
  agents: ReadonlyArray<{ id: string; device_name: string; status?: string }>;
  onClose: () => void;
  onSubmit: (request: CreateChannelRequest) => void;
  pending: boolean;
}

const dialectOptions: ReadonlyArray<{ value: AnalyzerDialectProfile["dialect"]; label: string }> = [
  { value: "ABBOTT_ARCHITECT", label: "Abbott Architect" },
  { value: "ROCHE_COBAS", label: "Roche Cobas" },
  { value: "SIEMENS_ATELLICA", label: "Siemens Atellica" },
  { value: "BECKMAN_COULTER_AU", label: "Beckman Coulter AU" },
  { value: "ORTHO_CLINICAL", label: "Ortho Clinical" },
  { value: "SYSMEX_XN", label: "Sysmex XN" },
  { value: "CUSTOM", label: "Tùy chỉnh" },
];

const defaultTransport = (type: ChannelType): TransportConfig => {
  switch (type) {
    case "SERIAL":
      return {
        type,
        port_name: "COM1",
        baud_rate: 9600,
        data_bits: 8,
        parity: "NONE",
        stop_bits: 1,
        flow_control: "NONE",
        dtr_on_open: false,
        astm_enq_ack_timeout_ms: 2000,
      };
    case "TCP_SERVER":
      return { type, bind_address: "0.0.0.0", port: 5000, protocol: "MLLP" };
    case "TCP_CLIENT":
      return { type, host: "127.0.0.1", port: 9100, protocol: "MLLP", reconnect_interval_secs: 5 };
    case "DROP_FOLDER":
      return { type, path: "", file_pattern: "*.hl7", poll_interval_secs: 5, archive_subfolder: "archive" };
  }
};

const defaultDialect = (): AnalyzerDialectProfile => ({
  dialect: "CUSTOM",
  message_format: "HL7",
  segment_terminator: "\\r",
  field_separator: "|",
  component_separator: "^",
  repetition_separator: "~",
  escape_character: "\\",
  subcomponent_separator: "&",
  qc_sample_id_regex: "^QC-",
  qc_level_regex: "^L[1-3]$",
  test_code_field: "OBX-3.1",
  value_field: "OBX-5",
  unit_field: "OBX-6",
  timestamp_field: "OBX-14",
  qc_flag_field: "OBX-8",
});

const numberValue = (value: string, fallback: number): number => {
  const parsed = Number(value);
  return Number.isFinite(parsed) ? parsed : fallback;
};

export function ChannelConfigDrawer({
  open,
  channel,
  agents,
  onClose,
  onSubmit,
  pending,
}: ChannelConfigDrawerProps) {
  const [agentId, setAgentId] = React.useState("");
  const [equipmentId, setEquipmentId] = React.useState("");
  const [sourceType, setSourceType] = React.useState<SourceType>("ANALYZER");
  const [channelType, setChannelType] = React.useState<ChannelType>("TCP_CLIENT");
  const [enabled, setEnabled] = React.useState(true);
  const [transport, setTransport] = React.useState<TransportConfig>(defaultTransport("TCP_CLIENT"));
  const [dialect, setDialect] = React.useState<AnalyzerDialectProfile>(defaultDialect());

  const selectableAgents = React.useMemo(
    () =>
      agents.filter(
        (agent) => agent.status === "ACTIVE" || agent.id === channel?.agent_id,
      ),
    [agents, channel?.agent_id],
  );

  React.useEffect(() => {
    if (!open) return;
    if (channel) {
      setAgentId(channel.agent_id);
      setEquipmentId(channel.equipment_id);
      setSourceType(channel.source_type);
      setChannelType(channel.channel_type);
      setEnabled(channel.enabled);
      setTransport(channel.transport_config);
      setDialect(channel.dialect_profile);
    } else {
      setEquipmentId("");
      setSourceType("ANALYZER");
      setChannelType("TCP_CLIENT");
      setEnabled(true);
      setTransport(defaultTransport("TCP_CLIENT"));
      setDialect(defaultDialect());
    }
  }, [channel, open]);

  React.useEffect(() => {
    if (!open || channel) return;
    setAgentId((current) =>
      selectableAgents.some((agent) => agent.id === current)
        ? current
        : (selectableAgents[0]?.id ?? ""),
    );
  }, [open, channel, selectableAgents]);

  const changeType = (next: ChannelType) => {
    setChannelType(next);
    setTransport(defaultTransport(next));
  };
  const updateTransport = (patch: Partial<TransportConfig>) => {
    setTransport((current) => ({ ...current, ...patch } as TransportConfig));
  };
  const updateDialect = (patch: Partial<AnalyzerDialectProfile>) => {
    setDialect((current) => ({ ...current, ...patch } as AnalyzerDialectProfile));
  };
  const submit = (event: React.FormEvent<HTMLFormElement>) => {
    event.preventDefault();
    onSubmit({
      agent_id: agentId,
      equipment_id: equipmentId,
      source_type: sourceType,
      channel_type: channelType,
      enabled,
      transport_config: transport,
      dialect_profile: dialect,
    });
  };

  return (
    <RightDrawer open={open} onClose={onClose} title={channel ? "Sửa kênh vật lý" : "Thêm kênh vật lý"} size="lg" footer={<Button type="submit" form="channel-config-form" disabled={!agentId || !equipmentId || pending}>{pending ? "Đang lưu…" : "Lưu cấu hình"}</Button>}>
      <form id="channel-config-form" className="space-y-4" onSubmit={submit}>
        <div className="grid gap-3 sm:grid-cols-2">
          <label className="text-xs font-medium">Trạm Edge<select className="mt-1 h-9 w-full rounded-md border border-input bg-background px-2 text-sm" value={agentId} onChange={(event) => setAgentId(event.target.value)} disabled={Boolean(channel)}><option value="">Chọn trạm</option>{selectableAgents.map((agent) => <option key={agent.id} value={agent.id}>{agent.device_name}</option>)}</select></label>
          <label className="text-xs font-medium">Thiết bị ID<Input className="mt-1" value={equipmentId} onChange={(event) => setEquipmentId(event.target.value)} placeholder="UUID thiết bị" /></label>
          <label className="text-xs font-medium">Nguồn<select className="mt-1 h-9 w-full rounded-md border border-input bg-background px-2 text-sm" value={sourceType} onChange={(event) => setSourceType(event.target.value as SourceType)}><option value="ANALYZER">Máy xét nghiệm</option><option value="LIS">LIS trung tâm</option></select></label>
          <label className="text-xs font-medium">Loại transport<select className="mt-1 h-9 w-full rounded-md border border-input bg-background px-2 text-sm" value={channelType} onChange={(event) => changeType(event.target.value as ChannelType)}><option value="SERIAL">Serial / RS-232</option><option value="TCP_SERVER">TCP Server</option><option value="TCP_CLIENT">TCP Client</option><option value="DROP_FOLDER">Thư mục theo dõi</option></select></label>
        </div>
        <label className="flex items-center gap-2 text-sm"><input type="checkbox" checked={enabled} onChange={(event) => setEnabled(event.target.checked)} /> Kích hoạt kênh</label>

        <fieldset className="space-y-3 rounded-md border border-border p-3"><legend className="px-1 text-xs font-semibold">Thông số transport</legend>{channelType === "SERIAL" && <div className="grid gap-3 sm:grid-cols-2">
          <Field label="Cổng" value={transport.type === "SERIAL" ? transport.port_name : ""} onChange={(value) => updateTransport({ port_name: value })} />
          <NumberField label="Baud rate" value={transport.type === "SERIAL" ? transport.baud_rate : 9600} onChange={(value) => updateTransport({ baud_rate: value })} />
          <NumberField label="Data bits" value={transport.type === "SERIAL" ? transport.data_bits : 8} onChange={(value) => updateTransport({ data_bits: value })} />
          <Field label="Parity" value={transport.type === "SERIAL" ? transport.parity : "NONE"} onChange={(value) => updateTransport({ parity: value.toUpperCase() })} />
          <NumberField label="Stop bits" value={transport.type === "SERIAL" ? transport.stop_bits : 1} onChange={(value) => updateTransport({ stop_bits: value })} />
          <Field label="Flow control" value={transport.type === "SERIAL" ? transport.flow_control : "NONE"} onChange={(value) => updateTransport({ flow_control: value.toUpperCase() })} />
          <NumberField label="ASTM ENQ/ACK timeout (ms)" value={transport.type === "SERIAL" ? transport.astm_enq_ack_timeout_ms : 2000} onChange={(value) => updateTransport({ astm_enq_ack_timeout_ms: value })} />
          <label className="flex items-center gap-2 self-end pb-2 text-xs"><input type="checkbox" checked={transport.type === "SERIAL" && transport.dtr_on_open} onChange={(event) => updateTransport({ dtr_on_open: event.target.checked })} /> DTR khi mở cổng</label>
        </div>}{channelType === "TCP_SERVER" && <div className="grid gap-3 sm:grid-cols-2"><Field label="Bind address" value={transport.type === "TCP_SERVER" ? transport.bind_address : "0.0.0.0"} onChange={(value) => updateTransport({ bind_address: value })} /><NumberField label="Port" value={transport.type === "TCP_SERVER" ? transport.port : 5000} onChange={(value) => updateTransport({ port: value })} /><Field label="Protocol" value={transport.type === "TCP_SERVER" ? transport.protocol : "MLLP"} onChange={(value) => updateTransport({ protocol: value.toUpperCase() })} /></div>}{channelType === "TCP_CLIENT" && <div className="grid gap-3 sm:grid-cols-2"><Field label="Host" value={transport.type === "TCP_CLIENT" ? transport.host : "127.0.0.1"} onChange={(value) => updateTransport({ host: value })} /><NumberField label="Port" value={transport.type === "TCP_CLIENT" ? transport.port : 9100} onChange={(value) => updateTransport({ port: value })} /><Field label="Protocol" value={transport.type === "TCP_CLIENT" ? transport.protocol : "MLLP"} onChange={(value) => updateTransport({ protocol: value.toUpperCase() })} /><NumberField label="Reconnect (giây)" value={transport.type === "TCP_CLIENT" ? transport.reconnect_interval_secs : 5} onChange={(value) => updateTransport({ reconnect_interval_secs: value })} /></div>}{channelType === "DROP_FOLDER" && <div className="grid gap-3 sm:grid-cols-2"><Field label="Đường dẫn" value={transport.type === "DROP_FOLDER" ? transport.path : ""} onChange={(value) => updateTransport({ path: value })} /><Field label="File pattern" value={transport.type === "DROP_FOLDER" ? transport.file_pattern : "*.hl7"} onChange={(value) => updateTransport({ file_pattern: value })} /><NumberField label="Chu kỳ quét (giây)" value={transport.type === "DROP_FOLDER" ? transport.poll_interval_secs : 5} onChange={(value) => updateTransport({ poll_interval_secs: value })} /><Field label="Thư mục archive" value={transport.type === "DROP_FOLDER" ? transport.archive_subfolder : "archive"} onChange={(value) => updateTransport({ archive_subfolder: value })} /></div>}</fieldset>

        <fieldset className="space-y-3 rounded-md border border-border p-3"><legend className="px-1 text-xs font-semibold">Dialect máy xét nghiệm</legend><label className="text-xs font-medium">Preset<select className="mt-1 h-9 w-full rounded-md border border-input bg-background px-2 text-sm" value={dialect.dialect} onChange={(event) => setDialect(presetDialect(event.target.value as AnalyzerDialectProfile["dialect"]))}>{dialectOptions.map((option) => <option key={option.value} value={option.value}>{option.label}</option>)}</select></label>{dialect.dialect === "CUSTOM" && <div className="grid gap-3 sm:grid-cols-2"><Field label="Message format" value={dialect.message_format ?? "HL7"} onChange={(value) => updateDialect({ message_format: value.toUpperCase() as "HL7" | "ASTM" })} /><Field label="Field separator" value={dialect.field_separator ?? "|"} onChange={(value) => updateDialect({ field_separator: value })} /><Field label="Segment terminator" value={dialect.segment_terminator ?? "\\r"} onChange={(value) => updateDialect({ segment_terminator: value })} /><Field label="Component separator" value={dialect.component_separator ?? "^"} onChange={(value) => updateDialect({ component_separator: value })} /><Field label="QC sample regex" value={dialect.qc_sample_id_regex ?? ""} onChange={(value) => updateDialect({ qc_sample_id_regex: value })} /><Field label="QC level regex" value={dialect.qc_level_regex ?? ""} onChange={(value) => updateDialect({ qc_level_regex: value })} /></div>}</fieldset>
      </form>
    </RightDrawer>
  );
}

function Field({ label, value, onChange }: { label: string; value: string; onChange: (value: string) => void }) {
  return <label className="text-xs font-medium">{label}<Input className="mt-1" value={value} onChange={(event) => onChange(event.target.value)} /></label>;
}
function NumberField({ label, value, onChange }: { label: string; value: number; onChange: (value: number) => void }) {
  return <label className="text-xs font-medium">{label}<Input className="mt-1" type="number" value={value} onChange={(event) => onChange(numberValue(event.target.value, value))} /></label>;
}
function presetDialect(dialect: AnalyzerDialectProfile["dialect"]): AnalyzerDialectProfile {
  switch (dialect) {
    case "ABBOTT_ARCHITECT": return { dialect, custom_delimiter: null };
    case "ROCHE_COBAS": return { dialect, use_astm_e1394: true };
    case "SIEMENS_ATELLICA": return { dialect, hl7_version: "2.5.1" };
    case "BECKMAN_COULTER_AU": return { dialect, obx_sub_id_handling: "FIRST" };
    case "ORTHO_CLINICAL": return { dialect, custom_segment_terminator: null };
    case "SYSMEX_XN": return { dialect, qc_flag_mapping: {} };
    case "CUSTOM": return defaultDialect();
  }
}
