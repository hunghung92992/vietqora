//! Kiểm soát quyền 2 lớp, kiểm định trường văn bản & ánh xạ lỗi CSDL cho `MOD-002`.

use uuid::Uuid;

use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, PermissionFlag, TenantContext};

use crate::auth::require_write;
use crate::routes::mod014_equipment::{ensure_lab_read_access, ensure_module_enabled};

use super::MODULE;
use super::pii::ensure_validation_zero_pii_text;

pub(crate) fn ensure_read(ctx: &TenantContext) -> Result<(), ApiError> {
    ensure_lab_read_access(ctx)
}

pub(crate) fn ensure_write(ctx: &TenantContext) -> Result<(), ApiError> {
    ensure_lab_read_access(ctx)?;
    require_write(ctx)
}

pub(crate) fn ensure_approve(ctx: &TenantContext) -> Result<(), ApiError> {
    ensure_write(ctx)?;
    ctx.require_flag(PermissionFlag::ApproveValidationDossier)
}

/// Mở khóa hồ sơ `LOCKED` yêu cầu 2 lớp: vai trò phê duyệt (Lớp 1) + cờ `REOPEN_LOCKED_PERIOD` (Lớp 2).
pub(crate) fn ensure_reopen(ctx: &TenantContext) -> Result<(), ApiError> {
    ensure_write(ctx)?;
    if !ctx.role.may_approve() {
        return Err(ApiError::forbidden());
    }
    ctx.require_flag(PermissionFlag::ReopenLockedPeriod)
}

pub(crate) async fn ensure_validation_enabled(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
) -> Result<(), ApiError> {
    ensure_module_enabled(tx, ctx, MODULE).await
}

async fn assert_ref_exists(
    tx: &mut TenantTx<'_>,
    id: Option<Uuid>,
    sql: &'static str,
    not_found_msg: &str,
) -> Result<(), ApiError> {
    let Some(ref_id) = id else {
        return Ok(());
    };
    let ok: bool = sqlx::query_scalar(sql)
        .bind(tx.tenant_id())
        .bind(ref_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "verify dossier ref"))?;
    if !ok {
        return Err(ApiError::not_found(not_found_msg));
    }
    Ok(())
}

pub(crate) async fn verify_dossier_refs(
    tx: &mut TenantTx<'_>,
    equipment_id: Option<Uuid>,
    require_active_eq: bool,
    test_id: Option<Uuid>,
    inventory_lot_id: Option<Uuid>,
) -> Result<(), ApiError> {
    let eq_sql = if require_active_eq {
        "SELECT EXISTS(SELECT 1 FROM public.equipment WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)"
    } else {
        "SELECT EXISTS(SELECT 1 FROM public.equipment WHERE tenant_id = $1 AND id = $2)"
    };
    assert_ref_exists(
        tx,
        equipment_id,
        eq_sql,
        "Không tìm thấy thiết bị tương ứng trong phòng xét nghiệm.",
    )
    .await?;
    assert_ref_exists(
        tx,
        test_id,
        "SELECT EXISTS(SELECT 1 FROM public.test_catalogs WHERE tenant_id = $1 AND id = $2)",
        "Không tìm thấy chỉ tiêu xét nghiệm tương ứng trong phòng xét nghiệm.",
    )
    .await?;
    assert_ref_exists(
        tx,
        inventory_lot_id,
        "SELECT EXISTS(SELECT 1 FROM public.inventory_lots WHERE tenant_id = $1 AND id = $2)",
        "Không tìm thấy lô kho hóa chất/vật tư tương ứng trong phòng xét nghiệm.",
    )
    .await
}

pub(crate) fn validate_dossier_code(raw: &str) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() || trimmed.chars().count() > 64 {
        return Err(ApiError::validation(
            "Mã hồ sơ (`dossier_code`) phải dài từ 1 đến 64 ký tự.",
        ));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() || matches!(c, '|' | '/' | '\\'))
    {
        return Err(ApiError::validation(
            "Mã hồ sơ (`dossier_code`) chứa ký tự không được phép.",
        ));
    }
    ensure_validation_zero_pii_text(trimmed)?;
    Ok(trimmed.to_owned())
}

pub(crate) fn validate_target_type(raw: &str) -> Result<String, ApiError> {
    let upper = raw.trim().to_ascii_uppercase();
    match upper.as_str() {
        "METHOD" | "REAGENT_LOT" | "CONSUMABLE" => Ok(upper),
        _ => Err(ApiError::validation(
            "Loại đối tượng (`target_type`) phải là METHOD, REAGENT_LOT hoặc CONSUMABLE.",
        )),
    }
}

pub(crate) fn validate_dossier_status_filter(raw: &str) -> Result<String, ApiError> {
    let upper = raw.trim().to_ascii_uppercase();
    match upper.as_str() {
        "DRAFT" | "REVIEW" | "APPROVED" | "REJECTED" | "LOCKED" => Ok(upper),
        _ => Err(ApiError::validation(
            "Trạng thái lọc (`status`) phải là DRAFT, REVIEW, APPROVED, REJECTED hoặc LOCKED.",
        )),
    }
}

pub(crate) fn validate_optional_text(
    raw: Option<String>,
    label: &str,
    max_len: usize,
) -> Result<Option<String>, ApiError> {
    let Some(s) = raw else {
        return Ok(None);
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_len {
        return Err(ApiError::validation(format!(
            "{label} không được vượt quá {max_len} ký tự."
        )));
    }
    ensure_validation_zero_pii_text(trimmed)?;
    Ok(Some(trimmed.to_owned()))
}

pub(crate) fn validate_required_text(
    raw: &str,
    label: &str,
    max_len: usize,
) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation(format!(
            "{label} không được để trống."
        )));
    }
    if trimmed.chars().count() > max_len {
        return Err(ApiError::validation(format!(
            "{label} không được vượt quá {max_len} ký tự."
        )));
    }
    ensure_validation_zero_pii_text(trimmed)?;
    Ok(trimmed.to_owned())
}

pub(crate) fn map_db(err: sqlx::Error, operation: &str) -> ApiError {
    tracing::error!(error = %err, operation, "MOD-002 database operation failed");
    ApiError::database_unavailable()
}

pub(crate) fn map_constraint(err: sqlx::Error, operation: &str) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        return match db_err.code().as_deref() {
            Some("23505") => ApiError::conflict(
                "Hồ sơ hoặc nghiên cứu XNGTSD bị trùng mã trong phòng xét nghiệm.",
            ),
            Some("23503") => ApiError::not_found(
                "Tham chiếu thiết bị, chỉ tiêu, lô kho hoặc phiếu SKPH không tồn tại trong Lab.",
            ),
            Some("23514") => {
                if db_err.constraint().is_some_and(|c| c.contains("zero_pii")) {
                    ApiError::pii_rejected(
                        "Dữ liệu vi phạm chính sách Zero-PII tại tầng cơ sở dữ liệu.",
                    )
                } else {
                    ApiError::validation("Dữ liệu XNGTSD vi phạm ràng buộc nghiệp vụ của CSDL.")
                }
            }
            Some("42501") => {
                let msg = db_err.message();
                if msg.contains("LOCKED") || msg.contains("APPROVED") || msg.contains("REJECTED") {
                    ApiError::record_locked(
                        "Hồ sơ XNGTSD đã được phê duyệt, từ chối hoặc khóa bất biến.",
                    )
                } else {
                    ApiError::forbidden()
                }
            }
            Some("P0001") => {
                let msg = db_err.message();
                tracing::warn!(operation, db_message = %msg, "MOD-002 trigger rejected mutation");
                if msg.contains("is_sample_data") {
                    ApiError::sample_data_lock_blocked()
                } else if msg.contains("0 study") {
                    ApiError::validation("Không thể chốt hồ sơ XNGTSD khi chưa có nghiên cứu nào.")
                } else if msg.contains("integrity_hash") {
                    ApiError::validation(
                        "Không thể chốt hồ sơ XNGTSD do thiếu mã toàn vẹn SHA-256 hợp lệ.",
                    )
                } else {
                    ApiError::validation(
                        "Thao tác trên hồ sơ XNGTSD không thỏa mãn điều kiện toàn vẹn dữ liệu.",
                    )
                }
            }
            _ => {
                tracing::error!(error = %err, operation, "MOD-002 unexpected DB constraint");
                ApiError::database_unavailable()
            }
        };
    }
    map_db(err, operation)
}
