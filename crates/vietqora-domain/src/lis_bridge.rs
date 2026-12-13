//! Kiểu miền & DTO cho MOD-013 LIS Bridge (`WEB_SPEC.md v3.0-RS §3.5`).
//!
//! Bao gồm: `SourceType`, `LisEdgeAgent`, `LisEdgeChannel`, `LisChannelMapping`,
//! `LisQuarantineItem`, `LisEdgeCommand`, `LisEdgeArchiveEntry`, và DTOs
//! cho API Edge Daemon & Admin. Tất cả enum dùng `SCREAMING_SNAKE_CASE`.

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use crate::pii::ZeroPiiString;

/// Nguồn gốc dữ liệu IQC từ LIS Bridge — khớp giá trị `iqc_staged_points.source`.
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SourceType {
    Lis,
    Analyzer,
}

impl SourceType {
    /// Giá trị lưu trong các cột `varchar` của MOD-013.
    pub const fn as_str(self) -> &'static str {
        match self {
            SourceType::Lis => "LIS",
            SourceType::Analyzer => "ANALYZER",
        }
    }

    /// Trả về giá trị source dùng trong `iqc_staged_points.source`.
    pub const fn as_staged_source(self) -> &'static str {
        match self {
            SourceType::Lis => "LIS_AUTO",
            SourceType::Analyzer => "ANALYZER_AUTO",
        }
    }
}

/// Trạng thái Agent Edge (`lis_edge_agents.status`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AgentStatus {
    Offline,
    Active,
    Revoked,
}

/// Kiểu kênh truyền tải (`lis_edge_channels.channel_type`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ChannelType {
    Serial,
    TcpServer,
    TcpClient,
    DropFolder,
}

/// Cấu hình truyền tải (tagged enum giống `ConnectionType` trong entities.rs).
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransportConfig {
    Serial {
        port_name: String,
        baud_rate: u32,
        data_bits: u8,
        parity: String,
        stop_bits: u8,
        flow_control: String,
        dtr_on_open: bool,
        astm_enq_ack_timeout_ms: u64,
    },
    TcpServer {
        bind_address: String,
        port: u16,
        protocol: String,
    },
    TcpClient {
        host: String,
        port: u16,
        protocol: String,
        reconnect_interval_secs: u32,
    },
    DropFolder {
        path: String,
        file_pattern: String,
        poll_interval_secs: u32,
        archive_subfolder: String,
    },
}

/// Hồ sơ ngôn ngữ máy (AnalyzerDialectProfile) — 6 preset + tham số tùy chỉnh.
#[derive(Debug, Serialize, Deserialize, Clone, PartialEq, Eq)]
#[serde(tag = "dialect", rename_all = "SCREAMING_SNAKE_CASE")]
#[allow(clippy::large_enum_variant)]
pub enum AnalyzerDialectProfile {
    AbbottArchitect {
        custom_delimiter: Option<String>,
    },
    RocheCobas {
        use_astm_e1394: bool,
    },
    SiemensAtellica {
        hl7_version: String,
    },
    BeckmanCoulterAu {
        obx_sub_id_handling: String,
    },
    OrthoClinical {
        custom_segment_terminator: Option<String>,
    },
    SysmexXn {
        qc_flag_mapping: serde_json::Value,
    },
    Custom {
        message_format: String, // "HL7" | "ASTM"
        segment_terminator: String,
        field_separator: String,
        component_separator: String,
        repetition_separator: String,
        escape_character: String,
        subcomponent_separator: String,
        qc_sample_id_regex: String,
        qc_level_regex: String,
        test_code_field: String,
        value_field: String,
        unit_field: String,
        timestamp_field: String,
        qc_flag_field: String,
    },
}

/// Loại lệnh điều khiển từ Web xuống Edge (`lis_edge_commands.command_type`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EdgeCommandType {
    ReplayArchive,
    TestPort,
    ReloadConfig,
}

/// Trạng thái lệnh Edge (`lis_edge_commands.status`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum EdgeCommandStatus {
    Pending,
    Dispatched,
    Succeeded,
    Failed,
}

/// Trạng thái parse của entry archive (`lis_edge_archive_entries.parse_status`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ArchiveParseStatus {
    Captured,
    Parsed,
    ParseFailed,
}

/// Trạng thái đồng bộ archive (`lis_edge_archive_entries.sync_status`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ArchiveSyncStatus {
    Pending,
    Synced,
    Failed,
}

/// Trạng thái lô ingest (`lis_ingest_batches.status`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum IngestBatchStatus {
    Pending,
    Committed,
    Failed,
}

/// Lý do cách ly (`lis_quarantine_items.reason`).
#[derive(Debug, Serialize, Deserialize, Clone, Copy, PartialEq, Eq, sqlx::Type)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
#[sqlx(type_name = "varchar", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QuarantineReason {
    NoMapping,
    InvalidFormat,
    PiiDetected,
}

/// ===== CORE ENTITIES (sqlx::FromRow cho repo) =====
///
/// `lis_edge_agents` — Hồ sơ trạm Edge & Ed25519 Device Token.
#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct LisEdgeAgent {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub device_name: ZeroPiiString,
    pub token_hash: String,   // SHA256(token) hex (64 chars)
    pub token_prefix: String, // first 8 chars of token
    pub status: AgentStatus,
    pub last_heartbeat_at: Option<DateTime<Utc>>,
    pub daemon_version: Option<String>,
    pub pending_offline_count: i32,
    pub connection_info_json: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// `lis_edge_channels` — Cấu hình cổng vật lý từng máy XN gắn với trạm.
#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct LisEdgeChannel {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub agent_id: Uuid,
    pub equipment_id: Uuid,
    pub source_type: SourceType,
    pub channel_type: ChannelType,
    pub enabled: bool,
    pub transport_config: serde_json::Value,
    pub dialect_profile: serde_json::Value,
    pub config_version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// `lis_channel_mappings` — Ánh xạ mã thô từ LIS/Máy → equipment/test/level/unit_multiplier.
#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct LisChannelMapping {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub source_type: SourceType,
    pub raw_test_code: ZeroPiiString,
    pub qc_sample_pattern: Option<ZeroPiiString>,
    pub raw_level_code: Option<ZeroPiiString>,
    pub equipment_id: Uuid,
    pub test_id: Uuid,
    pub level_no: i16,
    pub unit_multiplier: f64,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// `lis_ingest_batches` — Nhật ký lô đẩy dữ liệu idempotent từ Edge → Cloud.
#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct LisIngestBatch {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub agent_id: Uuid,
    pub idempotency_key: Uuid,
    pub status: IngestBatchStatus,
    pub points_received: i16,
    pub points_staged: i16,
    pub points_quarantined: i16,
    pub received_at: DateTime<Utc>,
    pub committed_at: Option<DateTime<Utc>>,
    pub failed_reason: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// `lis_quarantine_items` — Hàng đợi cách ly bản ghi chưa khớp mapping hoặc sai định dạng.
#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct LisQuarantineItem {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub batch_id: Uuid,
    pub chain_id: Option<Uuid>,
    pub source: SourceType,
    pub source_message_id: Uuid,
    pub measured_at: DateTime<Utc>,
    pub value: Option<f64>,
    pub qual_value: Option<String>,
    pub reason: QuarantineReason,
    pub ingested_at: DateTime<Utc>,
    pub reprocessed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// `lis_edge_commands` — Hàng đợi lệnh điều khiển từ Web xuống Trạm Edge.
#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct LisEdgeCommand {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub agent_id: Uuid,
    pub channel_id: Option<Uuid>,
    pub command_type: EdgeCommandType,
    pub payload: serde_json::Value,
    pub status: EdgeCommandStatus,
    pub result_message: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

/// `lis_edge_archive_entries` — Bản sao chỉ mục & khung tin đã lọc Zero-PII.
#[derive(Debug, Serialize, Deserialize, Clone, sqlx::FromRow)]
pub struct LisEdgeArchiveEntry {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub agent_id: Uuid,
    pub channel_id: Option<Uuid>,
    pub local_archive_id: String,
    pub received_at: DateTime<Utc>,
    pub transport_meta: serde_json::Value,
    pub scrubbed_payload: Vec<u8>, // Zero-PII đã lọc, đã mã hoá
    pub parse_status: ArchiveParseStatus,
    pub sync_status: ArchiveSyncStatus,
    pub error_reason: Option<String>,
    pub retention_until: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

/// ===== DTOs FOR EDGE DAEMON API =====
///
/// Yêu cầu Heartbeat từ Edge Daemon.
#[derive(Debug, Deserialize)]
pub struct HeartbeatRequest {
    pub daemon_version: Option<String>,
    pub scanned_ports: Vec<String>,
    pub pending_offline_count: i32,
}

/// Điểm dữ liệu IQC trong lô ingest (từ Edge → Cloud).
#[derive(Debug, Deserialize)]
pub struct IngestPointRequest {
    pub chain_id: Uuid,
    pub source: SourceType,
    pub source_message_id: Uuid,
    pub measured_at: DateTime<Utc>,
    pub value: Option<f64>,
    pub qual_value: Option<String>,
    pub equipment_id: Uuid,
    pub raw_test_code: String,
    #[serde(default)]
    pub qc_sample_pattern: Option<String>,
    #[serde(default)]
    pub raw_level_code: Option<String>,
}

/// Yêu cầu Ingest lô điểm QC.
#[derive(Debug, Deserialize)]
pub struct IngestRequest {
    pub idempotency_key: Uuid,
    pub points: Vec<IngestPointRequest>,
}

/// Kết quả ingest trả về Edge Daemon.
#[derive(Debug, Serialize)]
pub struct IngestResponse {
    pub batch_id: Uuid,
    pub staged: i16,
    pub quarantined: i16,
}

/// Heartbeat response includes commands atomically claimed for this agent.
#[derive(Debug, Serialize)]
pub struct HeartbeatResponse {
    pub agent_id: Uuid,
    pub daemon_version: Option<String>,
    pub config_version: i32,
    pub commands: Vec<LisEdgeCommandDto>,
}

/// Yêu cầu lưu archive từ Edge Daemon.
#[derive(Debug, Deserialize)]
pub struct ArchiveReportRequest {
    pub local_archive_id: String,
    pub channel_id: Option<Uuid>,
    pub received_at: DateTime<Utc>,
    pub transport_meta: serde_json::Value,
    pub scrubbed_payload: Vec<u8>, // đã mã hoá base64 hoặc raw bytes qua JSON
    pub parse_status: ArchiveParseStatus,
    pub error_reason: Option<String>,
}

/// Response archive commit.
#[derive(Debug, Serialize)]
pub struct ArchiveReportResponse {
    pub archive_entry_id: Uuid,
}

/// Yêu cầu ACK lệnh từ Edge Daemon.
#[derive(Debug, Deserialize)]
pub struct CommandAckRequest {
    pub status: EdgeCommandStatus,
    pub result_message: Option<String>,
}

/// ===== DTOs FOR ADMIN API =====
///
/// Tạo Agent Edge mới (Admin).
#[derive(Debug, Deserialize)]
pub struct CreateEdgeAgentRequest {
    pub device_name: String,
}

/// Response tạo Agent — trả **raw token chỉ 1 lần**.
#[derive(Debug, Serialize)]
pub struct CreateEdgeAgentResponse {
    pub agent: LisEdgeAgentDto,
    pub raw_token: String, // chỉ có ở lần tạo
}

/// Xoay vòng token (Admin).
#[derive(Debug, Deserialize)]
pub struct RotateTokenRequest {
    // empty body, server generates new token
}

/// Response xoay vòng token — trả **raw token chỉ 1 lần**.
#[derive(Debug, Serialize)]
pub struct RotateTokenResponse {
    pub agent: LisEdgeAgentDto,
    pub raw_token: String, // chỉ có ở lần xoay
}

/// DTO Agent cho API response (không chứa token_hash/prefix).
#[derive(Debug, Serialize)]
pub struct LisEdgeAgentDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub device_name: String,
    pub status: AgentStatus,
    pub last_heartbeat_at: Option<DateTime<Utc>>,
    pub daemon_version: Option<String>,
    pub pending_offline_count: i32,
    pub connection_info_json: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LisEdgeAgentDto {
    pub fn from(agent: LisEdgeAgent) -> Self {
        Self {
            id: agent.id,
            tenant_id: agent.tenant_id,
            device_name: agent.device_name.into_inner(),
            status: agent.status,
            last_heartbeat_at: agent.last_heartbeat_at,
            daemon_version: agent.daemon_version,
            pending_offline_count: agent.pending_offline_count,
            connection_info_json: agent.connection_info_json,
            created_at: agent.created_at,
            updated_at: agent.updated_at,
        }
    }
}

/// Tạo kênh Edge mới (Admin).
#[derive(Debug, Deserialize)]
pub struct CreateEdgeChannelRequest {
    pub agent_id: Uuid,
    pub equipment_id: Uuid,
    pub source_type: SourceType,
    pub channel_type: ChannelType,
    pub enabled: Option<bool>,
    pub transport_config: TransportConfig,
    pub dialect_profile: AnalyzerDialectProfile,
}

/// Cập nhật kênh Edge (Admin).
#[derive(Debug, Deserialize)]
pub struct UpdateEdgeChannelRequest {
    pub enabled: Option<bool>,
    pub transport_config: Option<TransportConfig>,
    pub dialect_profile: Option<AnalyzerDialectProfile>,
}

/// DTO Channel cho API response.
#[derive(Debug, Serialize)]
pub struct LisEdgeChannelDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub agent_id: Uuid,
    pub equipment_id: Uuid,
    pub source_type: SourceType,
    pub channel_type: ChannelType,
    pub enabled: bool,
    pub transport_config: serde_json::Value,
    pub dialect_profile: serde_json::Value,
    pub config_version: i32,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LisEdgeChannelDto {
    pub fn from(ch: LisEdgeChannel) -> Self {
        Self {
            id: ch.id,
            tenant_id: ch.tenant_id,
            agent_id: ch.agent_id,
            equipment_id: ch.equipment_id,
            source_type: ch.source_type,
            channel_type: ch.channel_type,
            enabled: ch.enabled,
            transport_config: ch.transport_config,
            dialect_profile: ch.dialect_profile,
            config_version: ch.config_version,
            created_at: ch.created_at,
            updated_at: ch.updated_at,
        }
    }
}

/// Tạo mapping kênh (Admin).
#[derive(Debug, Deserialize)]
pub struct CreateMappingRequest {
    pub source_type: SourceType,
    pub raw_test_code: String,
    pub qc_sample_pattern: Option<String>,
    pub raw_level_code: Option<String>,
    pub equipment_id: Uuid,
    pub test_id: Uuid,
    pub level_no: i16,
    pub unit_multiplier: Option<f64>,
}

/// Cập nhật mapping kênh (Admin).
#[derive(Debug, Deserialize)]
pub struct UpdateMappingRequest {
    pub is_active: Option<bool>,
    pub unit_multiplier: Option<f64>,
    pub qc_sample_pattern: Option<String>,
    pub raw_level_code: Option<String>,
}

/// DTO Mapping cho API response.
#[derive(Debug, Serialize)]
pub struct LisChannelMappingDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub source_type: SourceType,
    pub raw_test_code: String,
    pub qc_sample_pattern: Option<String>,
    pub raw_level_code: Option<String>,
    pub equipment_id: Uuid,
    pub test_id: Uuid,
    pub level_no: i16,
    pub unit_multiplier: f64,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

impl LisChannelMappingDto {
    pub fn from(m: LisChannelMapping) -> Self {
        Self {
            id: m.id,
            tenant_id: m.tenant_id,
            source_type: m.source_type,
            raw_test_code: m.raw_test_code.into_inner(),
            qc_sample_pattern: m.qc_sample_pattern.map(|s| s.into_inner()),
            raw_level_code: m.raw_level_code.map(|s| s.into_inner()),
            equipment_id: m.equipment_id,
            test_id: m.test_id,
            level_no: m.level_no,
            unit_multiplier: m.unit_multiplier,
            is_active: m.is_active,
            created_at: m.created_at,
            updated_at: m.updated_at,
        }
    }
}

/// Bộ lọc liệt kê quarantine.
#[derive(Debug, Deserialize, Default)]
pub struct QuarantineFilter {
    pub reason: Option<QuarantineReason>,
    pub source: Option<SourceType>,
    pub chain_id: Option<Uuid>,
    pub from_date: Option<DateTime<Utc>>,
    pub to_date: Option<DateTime<Utc>>,
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

/// DTO Quarantine cho API response.
#[derive(Debug, Serialize)]
pub struct LisQuarantineItemDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub batch_id: Uuid,
    pub chain_id: Option<Uuid>,
    pub source: SourceType,
    pub source_message_id: Uuid,
    pub measured_at: DateTime<Utc>,
    pub value: Option<f64>,
    pub qual_value: Option<String>,
    pub reason: QuarantineReason,
    pub ingested_at: DateTime<Utc>,
    pub reprocessed_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl QuarantineReason {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NoMapping => "NO_MAPPING",
            Self::InvalidFormat => "INVALID_FORMAT",
            Self::PiiDetected => "PII_DETECTED",
        }
    }
}

impl ArchiveSyncStatus {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Pending => "PENDING",
            Self::Synced => "SYNCED",
            Self::Failed => "FAILED",
        }
    }
}

impl LisQuarantineItemDto {
    pub fn from(q: LisQuarantineItem) -> Self {
        Self {
            id: q.id,
            tenant_id: q.tenant_id,
            batch_id: q.batch_id,
            chain_id: q.chain_id,
            source: q.source,
            source_message_id: q.source_message_id,
            measured_at: q.measured_at,
            value: q.value,
            qual_value: q.qual_value,
            reason: q.reason,
            ingested_at: q.ingested_at,
            reprocessed_at: q.reprocessed_at,
            created_at: q.created_at,
        }
    }
}

/// Yêu cầu reprocess quarantine.
#[derive(Debug, Deserialize)]
pub struct ReprocessQuarantineRequest {
    pub chain_id: Uuid,
}

/// DTO Command cho API response.
#[derive(Debug, Serialize)]
pub struct LisEdgeCommandDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub agent_id: Uuid,
    pub channel_id: Option<Uuid>,
    pub command_type: EdgeCommandType,
    pub payload: serde_json::Value,
    pub status: EdgeCommandStatus,
    pub result_message: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub completed_at: Option<DateTime<Utc>>,
}

impl LisEdgeCommandDto {
    pub fn from(c: LisEdgeCommand) -> Self {
        Self {
            id: c.id,
            tenant_id: c.tenant_id,
            agent_id: c.agent_id,
            channel_id: c.channel_id,
            command_type: c.command_type,
            payload: c.payload,
            status: c.status,
            result_message: c.result_message,
            created_by: c.created_by,
            created_at: c.created_at,
            completed_at: c.completed_at,
        }
    }
}

/// Yêu cầu tạo lệnh Edge (Admin).
#[derive(Debug, Deserialize)]
pub struct CreateEdgeCommandRequest {
    pub agent_id: Uuid,
    pub channel_id: Option<Uuid>,
    pub command_type: EdgeCommandType,
    pub payload: serde_json::Value,
}

/// DTO Archive Entry cho API response.
#[derive(Debug, Serialize)]
pub struct LisEdgeArchiveEntryDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub agent_id: Uuid,
    pub channel_id: Option<Uuid>,
    pub local_archive_id: String,
    pub received_at: DateTime<Utc>,
    pub transport_meta: serde_json::Value,
    pub parse_status: ArchiveParseStatus,
    pub sync_status: ArchiveSyncStatus,
    pub error_reason: Option<String>,
    pub retention_until: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
}

impl LisEdgeArchiveEntryDto {
    pub fn from(a: LisEdgeArchiveEntry) -> Self {
        Self {
            id: a.id,
            tenant_id: a.tenant_id,
            agent_id: a.agent_id,
            channel_id: a.channel_id,
            local_archive_id: a.local_archive_id,
            received_at: a.received_at,
            transport_meta: a.transport_meta,
            parse_status: a.parse_status,
            sync_status: a.sync_status,
            error_reason: a.error_reason,
            retention_until: a.retention_until,
            created_at: a.created_at,
        }
    }
}

/// Stats cho dashboard LIS Bridge.
#[derive(Debug, Serialize)]
pub struct LisBridgeStats {
    pub agents_online: i64,
    pub agents_total: i64,
    pub points_staged_today: i64,
    pub quarantine_pending: i64,
}

/// ===== REPO HELPER TYPES =====
///
/// Bộ lọc mapping cho repo.
#[derive(Debug, Default)]
pub struct MappingFilter {
    pub source_type: Option<SourceType>,
    pub equipment_id: Option<Uuid>,
    pub test_id: Option<Uuid>,
    pub is_active: Option<bool>,
}

/// Kết quả ingest batch từ repo.
#[derive(Debug)]
pub struct IngestResult {
    pub batch_id: Uuid,
    pub staged: i16,
    pub quarantined: i16,
}

/// Điểm ingest nội bộ (dùng trong repo::ingest_batch).
#[derive(Debug)]
pub struct IngestPoint {
    pub chain_id: Uuid,
    pub source: SourceType,
    pub source_message_id: Uuid,
    pub measured_at: DateTime<Utc>,
    pub value: Option<f64>,
    pub qual_value: Option<String>,
    pub equipment_id: Uuid,
    pub raw_test_code: String,
    pub qc_sample_pattern: Option<String>,
    pub raw_level_code: Option<String>,
}

/// Patch cho update mapping.
#[derive(Debug, Default)]
pub struct MappingPatch {
    pub is_active: Option<bool>,
    pub unit_multiplier: Option<f64>,
    pub qc_sample_pattern: Option<String>,
    pub raw_level_code: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn source_type_serializes_as_screaming_snake() {
        assert_eq!(serde_json::to_string(&SourceType::Lis).unwrap(), "\"LIS\"");
        assert_eq!(
            serde_json::to_string(&SourceType::Analyzer).unwrap(),
            "\"ANALYZER\""
        );
    }

    #[test]
    fn source_type_as_staged_source() {
        assert_eq!(SourceType::Lis.as_staged_source(), "LIS_AUTO");
        assert_eq!(SourceType::Analyzer.as_staged_source(), "ANALYZER_AUTO");
    }

    #[test]
    fn transport_config_serializes_with_tag() {
        let serial = TransportConfig::Serial {
            port_name: "COM3".to_owned(),
            baud_rate: 9600,
            data_bits: 8,
            parity: "N".to_owned(),
            stop_bits: 1,
            flow_control: "NONE".to_owned(),
            dtr_on_open: false,
            astm_enq_ack_timeout_ms: 2_000,
        };
        let v = serde_json::to_value(&serial).unwrap();
        assert_eq!(v["type"], "SERIAL");
        assert_eq!(v["port_name"], "COM3");
    }

    #[test]
    fn analyzer_dialect_profile_serializes_with_tag() {
        let custom = AnalyzerDialectProfile::Custom {
            message_format: "HL7".to_owned(),
            segment_terminator: "\r".to_owned(),
            field_separator: "|".to_owned(),
            component_separator: "^".to_owned(),
            repetition_separator: "~".to_owned(),
            escape_character: "\\".to_owned(),
            subcomponent_separator: "&".to_owned(),
            qc_sample_id_regex: "^QC-".to_owned(),
            qc_level_regex: "^L[1-3]$".to_owned(),
            test_code_field: "OBX-3.1".to_owned(),
            value_field: "OBX-5".to_owned(),
            unit_field: "OBX-6".to_owned(),
            timestamp_field: "OBX-14".to_owned(),
            qc_flag_field: "OBX-8".to_owned(),
        };
        let v = serde_json::to_value(&custom).unwrap();
        assert_eq!(v["dialect"], "CUSTOM");
    }

    #[test]
    fn zero_pii_string_enforced_on_mapping_fields() {
        assert!(ZeroPiiString::try_new("PID|1||BN001").is_err());
        assert!(ZeroPiiString::try_new("GLU-FAST").is_ok());
    }
}
