//! # vietqora-db
//!
//! Lớp truy cập PostgreSQL (SQLx) của VIETQORA (`v3.0-RS`):
//! - [`pool`]: khởi tạo `PgPool` kết nối lười (`connect_lazy`) và kiểm tra sức khỏe DB.
//! - [`tenant_tx`]: [`TenantTx`] RLS Guard bắt buộc hạ quyền về role `vietqora_api` (`NOBYPASSRLS`)
//!   và đặt biến phiên `app.current_tenant_id`, `app.current_user_id`, `app.is_super`, `app.is_viewer`.
//! - [`audit`]: bộ tính toán, nối chuỗi có `pg_advisory_xact_lock` và kiểm tra **`Audit Hash Chain`** (`SHA-256`).
//! - [`repo`]: các repository function (CRUD, ingest, quarantine) cho từng phân hệ.

pub mod audit;
pub mod pool;
pub mod repo;
pub mod tenant_tx;

pub use audit::{
    AuditHashEntry, AuditLogFilter, AuditLogRecord, ChainVerificationResult, GENESIS_HASH,
    append_audit_log, canonical_json, compute_audit_hash, normalize_audit_timestamp,
    query_audit_logs, redact_sensitive_json, verify_chain_entries, verify_tenant_chain,
};
pub use pool::{create_lazy_pool, health_check};
pub use repo::lis_bridge::*;
pub use tenant_tx::{PgTx, TenantTx, begin_with_tenant, current_tenant_id, set_tenant};
