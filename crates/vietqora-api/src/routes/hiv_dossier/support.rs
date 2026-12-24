#![forbid(unsafe_code)]

//! Shared TenantTx, RBAC, Zero-PII, audit, and binary export helpers for `/api/v1/hiv-dossier/*`.

use axum::body::Body;
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::Response;
use chrono::Utc;
use serde_json::Value;
use sqlx::PgPool;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, AuditRecordInput, RoleCode, TenantContext};
use vietqora_reports::ReportError;

use crate::routes::auth::extract_client_ip;
use crate::routes::validation::ensure_validation_zero_pii_text;

pub(crate) async fn begin_hiv_tx<'a>(
    db: &'a PgPool,
    ctx: &TenantContext,
) -> Result<TenantTx<'a>, ApiError> {
    let mut tx = TenantTx::begin(db, ctx).await?;
    let enabled: bool = sqlx::query_scalar(
        "SELECT ('MOD-004' = ANY(enabled_modules) OR 'DOCUMENTS' = ANY(enabled_modules)) \
           FROM public.tenants WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(tx.tenant_id())
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "check MOD-004 entitlement for HIV dossier"))?
    .unwrap_or(false);
    if !enabled && ctx.role != RoleCode::SuperAdmin {
        return Err(ApiError::forbidden());
    }
    Ok(tx)
}

pub(crate) fn edit_drawer_gate(ctx: &TenantContext, drawer_no: i16) -> Result<(), ApiError> {
    let Ok(drawer) = u8::try_from(drawer_no) else {
        return Err(ApiError::forbidden());
    };
    if ctx.can_edit_hiv_drawer(drawer) {
        return Ok(());
    }
    Err(ApiError::forbidden())
}

pub(crate) fn edit_any_drawer_gate(ctx: &TenantContext) -> Result<(), ApiError> {
    if ctx.is_viewer() || !ctx.is_active {
        return Err(ApiError::forbidden());
    }
    if ctx.role.may_approve() || !ctx.scoped_permissions.hiv_drawers.is_empty() {
        return Ok(());
    }
    Err(ApiError::forbidden())
}

pub(crate) fn lock_cabinet_gate(ctx: &TenantContext) -> Result<(), ApiError> {
    if ctx.is_viewer() || !ctx.is_active {
        return Err(ApiError::forbidden());
    }
    if ctx.role.may_approve() {
        return Ok(());
    }
    Err(ApiError::forbidden())
}

pub(crate) fn ensure_zero_pii(value: &str, field: &str) -> Result<(), ApiError> {
    if value.trim().is_empty() {
        return Ok(());
    }
    ensure_validation_zero_pii_text(value)?;
    let mut digits = 0usize;
    for b in value.bytes() {
        if b.is_ascii_digit() {
            digits += 1;
            if digits >= 10 {
                return Err(ApiError::pii_rejected(format!(
                    "Trường `{field}` không được chứa chuỗi từ 10 chữ số trở lên (CCCD/SĐT)."
                )));
            }
        } else {
            digits = 0;
        }
    }
    Ok(())
}

pub(crate) fn db_error(err: sqlx::Error, context: &str) -> ApiError {
    if let Some(db_err) = err.as_database_error() {
        match db_err.code().as_deref() {
            Some("42501") => return ApiError::forbidden(),
            Some("23505") => {
                return ApiError::conflict("Bản ghi đã tồn tại (trùng mã trong cùng Lab).");
            }
            Some("23514") => {
                return ApiError::pii_rejected(
                    "Dữ liệu vi phạm ràng buộc kiểm định hoặc chính sách Zero-PII.",
                );
            }
            Some("23503") => {
                return ApiError::validation("Tham chiếu bản ghi không hợp lệ trong cùng Lab.");
            }
            _ => {}
        }
    }
    tracing::error!(error = %err, %context, "hiv_dossier database error");
    ApiError::database_unavailable()
}

pub(crate) async fn audit(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    action: &str,
    after_json: Value,
    is_high_risk: bool,
    reason: Option<String>,
) -> Result<(), ApiError> {
    append_audit_log(
        tx,
        &AuditRecordInput {
            module_code: "MOD-004-HIV".to_owned(),
            action: action.to_owned(),
            is_high_risk,
            before_json: None,
            after_json: Some(after_json),
            reason,
            ip_addr: extract_client_ip(headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    Ok(())
}

pub(crate) fn map_report_err(err: ReportError) -> ApiError {
    match err {
        ReportError::ZeroPiiViolation(_) => {
            ApiError::pii_rejected("Dữ liệu xuất Tủ hồ sơ HIV vi phạm chính sách Zero-PII.")
        }
        ReportError::InvalidInput(msg) => ApiError::validation(msg),
        _ => ApiError::internal(),
    }
}

pub(crate) fn binary_download_response(
    bytes: Vec<u8>,
    content_type: &'static str,
    filename: &str,
) -> Result<Response, ApiError> {
    let safe_name: String = filename
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'))
        .collect();
    let disposition = format!("attachment; filename=\"{safe_name}\"");
    let mut resp = Response::builder()
        .status(StatusCode::OK)
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())?;
    let h = resp.headers_mut();
    h.insert(header::CONTENT_TYPE, HeaderValue::from_static(content_type));
    if let Ok(val) = HeaderValue::from_str(&disposition) {
        h.insert(header::CONTENT_DISPOSITION, val);
    }
    h.insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    h.insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    Ok(resp)
}
