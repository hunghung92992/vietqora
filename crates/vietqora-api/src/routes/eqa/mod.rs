//! MOD-011 EQA: ISO 13528 multi-sample workflow and tenant-safe API.

mod analytics;
mod capa_link;
#[allow(dead_code)]
mod dto;
mod export;
mod lifecycle;
mod programs;
mod results;
mod results_write;
mod rounds;

use axum::Router;
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, PermissionFlag, RoleCode, TenantContext};

use crate::routes::mod014_equipment::{ensure_lab_read_access, ensure_module_enabled};
use crate::state::AppState;

pub(crate) const MODULE: &str = "MOD-011";
pub(crate) const PHASE_A: &str = "PHASE_A_SUBMIT";
pub(crate) const PHASE_B: &str = "PHASE_B_EVAL";
pub(crate) const LOCKED: &str = "LOCKED";
pub(crate) const VOID: &str = "VOID";

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(programs::router())
        .merge(rounds::router())
        .merge(lifecycle::router())
        .merge(results::router())
        .merge(results_write::router())
        .merge(analytics::router())
        .merge(capa_link::router())
        .merge(export::router())
}

#[derive(Debug, Serialize)]
pub(crate) struct ProgramDto {
    pub id: Uuid,
    pub provider_name: String,
    pub program_name: String,
    pub department: Option<String>,
    pub stat_method: String,
    pub program_code: Option<String>,
    pub cycle_year: Option<i16>,
    pub plan_meta_json: serde_json::Value,
    pub ocr_template_json: Option<serde_json::Value>,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct RoundDto {
    pub id: Uuid,
    pub program_id: Uuid,
    pub round_code: String,
    pub program_name: String,
    pub phase: String,
    pub received_date: Option<NaiveDate>,
    pub analyzed_date: Option<NaiveDate>,
    pub report_received_date: Option<NaiveDate>,
    pub due_date: NaiveDate,
    pub sample_count: i16,
    pub fail_count: i64,
    pub integrity_hash: Option<String>,
    pub excluded_from_statistics: bool,
}

#[derive(Debug, Serialize)]
pub(crate) struct ResultDto {
    pub id: Uuid,
    pub round_id: Uuid,
    pub test_id: Uuid,
    pub equipment_id: Option<Uuid>,
    pub sample_code: String,
    pub assessment_type: String,
    pub peer_tier: String,
    pub lab_value: Option<f64>,
    pub peer_mean: Option<f64>,
    pub peer_sd: Option<f64>,
    pub z_score: Option<f64>,
    pub sdi: Option<f64>,
    pub bias_pct: Option<f64>,
    pub en_score: Option<f64>,
    pub verdict: Option<String>,
    pub is_assessable: bool,
    pub assigned_value: Option<f64>,
    pub u_lab: Option<f64>,
    pub u_ref: Option<f64>,
    pub qualitative_expected: Option<String>,
    pub qualitative_reported: Option<String>,
    pub semi_quant_lab: Option<i32>,
    pub semi_quant_peer: Option<i32>,
    pub unit: Option<String>,
    pub note: Option<String>,
    pub capa_ticket_id: Option<Uuid>,
    pub excluded_from_statistics: bool,
}

#[allow(dead_code)]
#[derive(Debug, Deserialize)]
pub(crate) struct DateFields {
    #[serde(default)]
    pub received_date: Option<String>,
    #[serde(default)]
    pub analyzed_date: Option<String>,
    #[serde(default)]
    pub report_received_date: Option<String>,
}

pub(crate) fn parse_date(value: Option<&str>, name: &str) -> Result<Option<NaiveDate>, ApiError> {
    value
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            NaiveDate::parse_from_str(s, "%Y-%m-%d")
                .map_err(|_| ApiError::validation(format!("{name} phải theo YYYY-MM-DD.")))
        })
        .transpose()
}

pub(crate) fn ensure_read(ctx: &TenantContext) -> Result<(), ApiError> {
    ensure_lab_read_access(ctx)
}

pub(crate) async fn ensure_eqa_enabled(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
) -> Result<(), ApiError> {
    ensure_module_enabled(tx, ctx, MODULE).await
}

pub(crate) fn ensure_write_role(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_can_write()?;
    Ok(())
}

pub(crate) fn ensure_approval_role(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_can_write()?;
    if matches!(
        ctx.role,
        RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::Qa
    ) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

pub(crate) fn ensure_reopen(ctx: &TenantContext) -> Result<(), ApiError> {
    ensure_approval_role(ctx)?;
    ctx.require_flag(PermissionFlag::ReopenLockedPeriod)
}

pub(crate) fn validate_text(value: &str, name: &str, max: usize) -> Result<String, ApiError> {
    let trimmed = value.trim();
    if trimmed.is_empty() || trimmed.chars().count() > max {
        return Err(ApiError::validation(format!("{name} không hợp lệ.")));
    }
    crate::routes::mod011_capa::ensure_capa_zero_pii_text(trimmed)?;
    if trimmed.contains('|') || trimmed.chars().any(char::is_control) {
        return Err(ApiError::validation(format!(
            "{name} chứa ký tự không được phép."
        )));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn map_db(err: sqlx::Error, operation: &str) -> ApiError {
    tracing::error!(error = %err, operation, "EQA database operation failed");
    ApiError::database_unavailable()
}

/// Ánh xạ lỗi ràng buộc CSDL thành mã lỗi nghiệp vụ ổn định
/// (`23514` -> `422`, `23503` -> `404`, `23505` -> `409`) thay vì `503`.
pub(crate) fn map_constraint(err: sqlx::Error, operation: &str) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        return match db_err.code().as_deref() {
            Some("23514") => {
                ApiError::validation("Dữ liệu EQA vi phạm ràng buộc nghiệp vụ của CSDL.")
            }
            Some("23503") => {
                ApiError::not_found("Tham chiếu EQA không tồn tại trong phòng xét nghiệm.")
            }
            Some("23505") => ApiError::conflict("Bản ghi EQA đã tồn tại (trùng khóa nghiệp vụ)."),
            _ => {
                tracing::error!(error = %err, operation, "EQA constraint violation");
                ApiError::database_unavailable()
            }
        };
    }
    map_db(err, operation)
}

pub(crate) fn map_calc(err: vietqora_calc_engine::CalcError) -> ApiError {
    ApiError::validation(format!("Tính EQA thất bại [{}]: {err}", err.code()))
}
