import type { RoleCode } from "@/lib/types";

export type SourceType = "LIS" | "ANALYZER";
export type AgentStatus = "OFFLINE" | "ACTIVE" | "REVOKED";
export type ChannelType = "SERIAL" | "TCP_SERVER" | "TCP_CLIENT" | "DROP_FOLDER";
export type EdgeCommandType = "REPLAY_ARCHIVE" | "TEST_PORT" | "RELOAD_CONFIG";
export type EdgeCommandStatus = "PENDING" | "DISPATCHED" | "SUCCEEDED" | "FAILED";
export type ArchiveParseStatus = "CAPTURED" | "PARSED" | "PARSE_FAILED";
export type ArchiveSyncStatus = "PENDING" | "SYNCED" | "FAILED";
export type QuarantineReason = "NO_MAPPING" | "INVALID_FORMAT" | "PII_DETECTED";

export interface TransportSerial {
  type: "SERIAL";
  port_name: string;
  baud_rate: number;
  data_bits: number;
  parity: string;
  stop_bits: number;
  flow_control: string;
  dtr_on_open: boolean;
  astm_enq_ack_timeout_ms: number;
}
export interface TransportTcpServer {
  type: "TCP_SERVER";
  bind_address: string;
  port: number;
  protocol: string;
}
export interface TransportTcpClient {
  type: "TCP_CLIENT";
  host: string;
  port: number;
  protocol: string;
  reconnect_interval_secs: number;
}
export interface TransportDropFolder {
  type: "DROP_FOLDER";
  path: string;
  file_pattern: string;
  poll_interval_secs: number;
  archive_subfolder: string;
}
export type TransportConfig =
  | TransportSerial
  | TransportTcpServer
  | TransportTcpClient
  | TransportDropFolder;

export interface AnalyzerDialectProfile {
  dialect:
    | "ABBOTT_ARCHITECT"
    | "ROCHE_COBAS"
    | "SIEMENS_ATELLICA"
    | "BECKMAN_COULTER_AU"
    | "ORTHO_CLINICAL"
    | "SYSMEX_XN"
    | "CUSTOM";
  message_format?: "HL7" | "ASTM";
  custom_delimiter?: string | null;
  use_astm_e1394?: boolean;
  hl7_version?: string;
  obx_sub_id_handling?: string;
  custom_segment_terminator?: string | null;
  qc_flag_mapping?: Record<string, string>;
  segment_terminator?: string;
  field_separator?: string;
  component_separator?: string;
  repetition_separator?: string;
  escape_character?: string;
  subcomponent_separator?: string;
  qc_sample_id_regex?: string;
  qc_level_regex?: string;
  test_code_field?: string;
  value_field?: string;
  unit_field?: string;
  timestamp_field?: string;
  qc_flag_field?: string;
}

export interface EdgeAgent {
  id: string;
  tenant_id: string;
  device_name: string;
  status: AgentStatus;
  last_heartbeat_at: string | null;
  daemon_version: string | null;
  pending_offline_count: number;
  connection_info_json: { scanned_ports?: string[] } & Record<string, unknown>;
  created_at: string;
  updated_at: string;
}
export interface EdgeChannel {
  id: string;
  tenant_id: string;
  agent_id: string;
  equipment_id: string;
  source_type: SourceType;
  channel_type: ChannelType;
  enabled: boolean;
  transport_config: TransportConfig;
  dialect_profile: AnalyzerDialectProfile;
  config_version: number;
  created_at: string;
  updated_at: string;
}
export interface ChannelMapping {
  id: string;
  tenant_id: string;
  source_type: SourceType;
  raw_test_code: string;
  qc_sample_pattern: string | null;
  raw_level_code: string | null;
  equipment_id: string;
  test_id: string;
  level_no: number;
  unit_multiplier: number;
  is_active: boolean;
  created_at: string;
  updated_at: string;
}
export interface QuarantineItem {
  id: string;
  tenant_id: string;
  batch_id: string;
  chain_id: string | null;
  source: SourceType;
  source_message_id: string;
  measured_at: string;
  value: number | null;
  qual_value: string | null;
  reason: QuarantineReason;
  ingested_at: string;
  reprocessed_at: string | null;
  created_at: string;
}
export interface ArchiveEntry {
  id: string;
  tenant_id: string;
  agent_id: string;
  channel_id: string | null;
  local_archive_id: string;
  received_at: string;
  transport_meta: Record<string, unknown>;
  parse_status: ArchiveParseStatus;
  sync_status: ArchiveSyncStatus;
  error_reason: string | null;
  retention_until: string | null;
  created_at: string;
}
export interface EdgeCommand {
  id: string;
  tenant_id: string;
  agent_id: string;
  channel_id: string | null;
  command_type: EdgeCommandType;
  payload: Record<string, unknown>;
  status: EdgeCommandStatus;
  result_message: string | null;
  created_by: string | null;
  created_at: string;
  completed_at: string | null;
}
export interface DryRunObservation {
  test_code: string;
  value: number | null;
  raw_value: string;
  unit: string | null;
  qc_level: string | null;
  flag: string | null;
}
export interface DryRunResponse {
  parsed: boolean;
  persisted: boolean;
  dialect: string | null;
  observations: DryRunObservation[];
}
export interface EdgeStats {
  agents_online: number;
  agents_total: number;
  points_staged_today: number;
  quarantine_pending: number;
}
export interface CreateAgentResponse {
  agent: EdgeAgent;
  raw_token: string;
}
export interface RotateTokenResponse {
  agent: EdgeAgent;
  raw_token: string;
}
export interface CreateChannelRequest {
  agent_id: string;
  equipment_id: string;
  source_type: SourceType;
  channel_type: ChannelType;
  enabled?: boolean;
  transport_config: TransportConfig;
  dialect_profile: AnalyzerDialectProfile;
}
export interface CreateMappingRequest {
  source_type: SourceType;
  raw_test_code: string;
  qc_sample_pattern?: string | null;
  raw_level_code?: string | null;
  equipment_id: string;
  test_id: string;
  level_no: number;
  unit_multiplier?: number;
}
export interface DryRunRequest {
  channel_id: string;
  sample_frame: string;
}
export interface LisBridgePermissions {
  role: RoleCode;
  canAdminister: boolean;
  canOperate: boolean;
  canReplay: boolean;
  canEditMappings: boolean;
  canProcessQuarantine: boolean;
}
