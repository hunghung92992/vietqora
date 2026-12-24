//! # vietqora-domain
//!
//! Thực thể miền và kiểu cốt lõi cho toàn bộ workspace VIETQORA (`v3.0-RS`):
//! - [`ApiError`] / [`ErrorCode`]: lỗi chuẩn hóa RFC 9457 (`application/problem+json`).
//! - [`ApiResponse`]: vỏ phản hồi thành công thống nhất.
//! - [`ids`]: Newtype IDs định kiểu chặt (`TenantId`, `UserId`, `EquipmentId`, ...).
//! - [`pii`]: Newtype & bộ lọc **Zero-PII** chặn định danh bệnh nhân (`P|`, `PID|`, CCCD).
//! - [`rbac`]: 3 tầng tài khoản (`ACC-001`..`003`), 6 vai trò RBAC, 7 [`PermissionFlag`] và [`ScopedPermissions`].
//! - [`lifecycle`]: Type-State vòng đời Lab (`LAB-01`..`05`) và trạng thái khóa bất biến (`LOCKED`).
//! - [`tenant`]: [`TenantContext`] gắn cho mọi request đã xác thực (cưỡng chế RLS & phân quyền 2 lớp).
//! - [`entities`]: Thực thể miền chuẩn hóa (`Device`, `QcLot`, `InventoryTransactionType`, ...).
//! - [`westgard`]: 12 quy tắc Westgard chuẩn + `7T`.
//! - [`sources`]: 6 nguồn cảnh báo (`AlertSource`) & 7 nguồn SKPH/CAPA (`CapaSource`).

pub mod entities;
pub mod error;
pub mod ids;
pub mod lifecycle;
pub mod lis_bridge;
pub mod pii;
pub mod rbac;
pub mod response;
pub mod sources;
pub mod tenant;
pub mod westgard;

pub use entities::{
    AuditRecordInput, ConnectionType, Device, DeviceStatus, EvidenceFileStatus,
    InventoryTransactionType, QcLot,
};
pub use error::{ApiError, ErrorCode};
pub use ids::{
    EquipmentId, EvidenceFileId, QcLotId, SuperSessionId, TenantId, TestCatalogId, UserId,
};
pub use lifecycle::{
    ActiveLab, ApprovedLab, LabLifecycle, LabStatus, LockableRecord, LockedRecord, PendingLab,
    RejectedLab, SuspendedLab, UnlockedRecord,
};
pub use lis_bridge::{
    AgentStatus, AnalyzerDialectProfile, ArchiveParseStatus, ArchiveSyncStatus, ChannelType,
    CreateEdgeAgentRequest, CreateEdgeChannelRequest, CreateEdgeCommandRequest,
    CreateMappingRequest, EdgeCommandStatus, EdgeCommandType, HeartbeatResponse, IngestBatchStatus,
    IngestPoint, IngestPointRequest, IngestRequest, IngestResponse, LisBridgeStats,
    LisChannelMapping, LisChannelMappingDto, LisEdgeAgent, LisEdgeAgentDto, LisEdgeArchiveEntry,
    LisEdgeArchiveEntryDto, LisEdgeChannel, LisEdgeChannelDto, LisEdgeCommand, LisEdgeCommandDto,
    LisIngestBatch, LisQuarantineItem, LisQuarantineItemDto, MappingFilter, MappingPatch,
    QuarantineFilter, QuarantineReason, ReprocessQuarantineRequest, RotateTokenRequest,
    RotateTokenResponse, SourceType, TransportConfig, UpdateEdgeChannelRequest,
    UpdateMappingRequest,
};
pub use pii::{ZeroPiiString, assert_no_patient_segments};
pub use rbac::{
    ALLOWED_PAGE_KEYS, AccountTier, PageAccessLevel, PermissionFlag, RoleCode, ScopedPermissions,
    is_valid_page_key, knowledge_mod_to_page_key,
};
pub use response::ApiResponse;
pub use sources::{AlertSource, CapaSource};
pub use tenant::TenantContext;
pub use westgard::{RuleScope, RuleSeverity, WestgardRule};
