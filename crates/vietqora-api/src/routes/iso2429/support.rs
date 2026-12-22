use super::MODULE;
use crate::auth::{require_iso2429_chapter_edit, require_write};
use crate::routes::auth::extract_client_ip;
use crate::routes::mod014_equipment::{ensure_lab_read_access, ensure_module_enabled};
use crate::routes::validation::{ensure_validation_zero_pii_json, ensure_validation_zero_pii_text};
use axum::http::HeaderMap;
use chrono::Utc;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::{
    CriterionEvalInput, CriterionStatus, SubItemEvalInput, score_cabinet,
};
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, AuditRecordInput, PermissionFlag, RoleCode, TenantContext};

pub(crate) fn read_gate(ctx: &TenantContext) -> Result<(), ApiError> {
    ensure_lab_read_access(ctx)
}
pub(crate) fn is_level1_manager(ctx: &TenantContext) -> bool {
    matches!(
        ctx.role,
        RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::Qa
    )
}
pub(crate) fn write_gate(ctx: &TenantContext) -> Result<(), ApiError> {
    require_write(ctx)
}
pub(crate) async fn module_gate(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
) -> Result<(), ApiError> {
    ensure_module_enabled(tx, ctx, MODULE).await
}
pub(crate) fn edit_gate(ctx: &TenantContext, chapter: u8) -> Result<(), ApiError> {
    require_iso2429_chapter_edit(ctx, chapter)
}
pub(crate) fn inherit_gate(ctx: &TenantContext) -> Result<(), ApiError> {
    write_gate(ctx)?;
    if !matches!(ctx.role, RoleCode::Viewer) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}
pub(crate) fn lock_gate(ctx: &TenantContext) -> Result<(), ApiError> {
    write_gate(ctx)?;
    if matches!(
        ctx.role,
        RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::SuperAdmin
    ) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}
pub(crate) fn reopen_gate(ctx: &TenantContext) -> Result<(), ApiError> {
    write_gate(ctx)?;
    ctx.require_flag(PermissionFlag::ReopenLockedPeriod)
}
pub(crate) fn clean_text(
    value: &str,
    label: &str,
    min: usize,
    max: usize,
) -> Result<String, ApiError> {
    let text = value.trim();
    if text.chars().count() < min || text.chars().count() > max {
        return Err(ApiError::validation(format!(
            "{label} phải dài từ {min} đến {max} ký tự."
        )));
    }
    ensure_validation_zero_pii_text(text)?;
    Ok(text.to_owned())
}
pub(crate) fn db_error(error: sqlx::Error, operation: &str) -> ApiError {
    tracing::error!(error = %error, operation, "MOD-004 database operation failed");
    ApiError::database_unavailable()
}
pub(crate) fn constraint_error(error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db) = &error {
        match db.code().as_deref() {
            Some("23505") => return ApiError::conflict("Dữ liệu hồ sơ 2429-BYT đã tồn tại."),
            Some("23503") => {
                return ApiError::not_found("Tham chiếu hồ sơ 2429-BYT không tồn tại trong Lab.");
            }
            Some("23514") => {
                return ApiError::validation("Dữ liệu hồ sơ 2429-BYT vi phạm ràng buộc nghiệp vụ.");
            }
            Some("42501") => {
                return ApiError::record_locked("Dữ liệu hồ sơ 2429-BYT đã khóa bất biến.");
            }
            _ => {}
        }
    }
    db_error(error, "constraint")
}
pub(crate) fn status_value(raw: &str) -> Result<CriterionStatus, ApiError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "D" => Ok(CriterionStatus::Dat),
        "MP" => Ok(CriterionStatus::MotPhan),
        "K" => Ok(CriterionStatus::KhongDat),
        "KAD" => Ok(CriterionStatus::KhongApDung),
        _ => Err(ApiError::validation(
            "Trạng thái tiêu chí phải là D, MP, K hoặc KAD.",
        )),
    }
}
pub(crate) fn parse_sub_items(value: &Value) -> Result<Vec<SubItemEvalInput>, ApiError> {
    ensure_validation_zero_pii_json(value)?;
    serde_json::from_value(value.clone())
        .map_err(|_| ApiError::validation("Danh sách tiểu mục không hợp lệ."))
}
pub(crate) async fn score_for_cabinet(
    tx: &mut TenantTx<'_>,
    cabinet_id: Uuid,
) -> Result<vietqora_calc_engine::iso2429::CabinetScoreResult, ApiError> {
    let rows = sqlx::query("SELECT criterion_code,status,sub_items_json,comment FROM public.iso2429_evaluations WHERE tenant_id=$1 AND cabinet_id=$2 ORDER BY chapter_no,criterion_code")
        .bind(tx.tenant_id()).bind(cabinet_id).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "score evaluations"))?;
    let mut inputs = Vec::with_capacity(rows.len());
    for row in rows {
        let code: String = row
            .try_get("criterion_code")
            .map_err(|e| db_error(e, "criterion code"))?;
        let status: Option<String> = row
            .try_get("status")
            .map_err(|e| db_error(e, "criterion status"))?;
        let sub_items: Value = row
            .try_get("sub_items_json")
            .map_err(|e| db_error(e, "criterion subitems"))?;
        inputs.push(CriterionEvalInput {
            criterion_code: code,
            status: status_value(status.as_deref().unwrap_or("K"))?,
            sub_items: parse_sub_items(&sub_items)?,
            note: row.try_get("comment").ok(),
        });
    }
    score_cabinet(&inputs)
        .map_err(|e| ApiError::validation(format!("Không thể tính điểm tủ 2429-BYT: {e}")))
}
pub(crate) async fn audit(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    action: &str,
    id: Uuid,
    before: Option<Value>,
    after: Value,
    high_risk: bool,
) -> Result<(), ApiError> {
    append_audit_log(
        tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: action.to_owned(),
            is_high_risk: high_risk,
            before_json: before,
            after_json: Some(json!({"id": id, "data": after})),
            reason: None,
            ip_addr: extract_client_ip(headers),
            created_at: Utc::now(),
        },
    )
    .await
    .map(|_| ())
}
