#![forbid(unsafe_code)]
//! Phân hệ `MOD-002` (`/validation`) — Xác nhận Giá trị Sử dụng Phương pháp, Sinh phẩm & Hóa chất.
//!
//! - 100% truy vấn qua [`vietqora_db::TenantTx`] (RLS + `tenant_id = $1` tường minh).
//! - Kiểm soát gói `tenants.enabled_modules` chứa `"MOD-002"`, RBAC 2 lớp (`VIEWER` chỉ đọc,
//!   `APPROVE_VALIDATION_DOSSIER` cho duyệt/từ chối/chốt khóa, `REOPEN_LOCKED_PERIOD` cho mở khóa).
//! - Chống PII 2 lớp (`422 PII_REJECTED` ở ứng dụng + `CHECK` trong `M27`).

mod capa_sync;
mod catalog;
mod dossiers;
mod dossiers_write;
mod dto;
mod export;
mod guard;
mod guide_model;
mod guide_url;
pub(crate) mod guides;
mod integrity;
mod lifecycle;
mod lock;
mod mu_aggregate;
mod mu_pull;
mod pii;
mod reopen;
mod studies;
mod studies_compute;
mod studies_modify;
mod support;

use std::sync::LazyLock;

use axum::Router;
use vietqora_calc_engine::validation::ProtocolRegistry;

use crate::state::AppState;

pub(crate) const MODULE: &str = "MOD-002";
pub(crate) const STATUS_DRAFT: &str = "DRAFT";
pub(crate) const STATUS_REVIEW: &str = "REVIEW";
pub(crate) const STATUS_APPROVED: &str = "APPROVED";
pub(crate) const STATUS_REJECTED: &str = "REJECTED";
pub(crate) const STATUS_LOCKED: &str = "LOCKED";

pub(crate) static PROTOCOL_REGISTRY: LazyLock<ProtocolRegistry> =
    LazyLock::new(ProtocolRegistry::with_all_22);

pub(crate) use guard::{
    ensure_approve, ensure_read, ensure_reopen, ensure_validation_enabled, ensure_write,
    map_constraint, map_db, validate_dossier_code, validate_dossier_status_filter,
    validate_optional_text, validate_required_text, validate_target_type, verify_dossier_refs,
};
pub(crate) use pii::{ensure_validation_zero_pii_json, ensure_validation_zero_pii_text};

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(catalog::router())
        .merge(guides::router())
        .merge(dossiers::router())
        .merge(dossiers_write::router())
        .merge(export::router())
        .merge(studies_compute::router())
        .merge(studies::router())
        .merge(studies_modify::router())
        .merge(mu_pull::router())
        .merge(lifecycle::router())
        .merge(lock::router())
        .merge(reopen::router())
        .merge(integrity::router())
}
