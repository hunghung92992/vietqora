//! Phân hệ `MOD-018` (`/api/v1/audit-logs*`) — Nhật ký Kiểm toán Bất biến & Xác minh Chuỗi băm `SHA-256`.
//!
//! Quyền truy cập (`WEB_SPEC.md v3.0-RS §1.4 & §3.14`):
//! - Chỉ cho phép `SUPER_ADMIN`, `LAB_ADMIN`, hoặc thành viên sở hữu cờ Lớp 2 `VIEW_EXPORT_AUDIT_LOGS`.
//! - Mọi tài khoản khác (`LAB_STAFF` thiếu cờ, `VIEWER`...) bị chặn `403 FORBIDDEN`.
//! - 100% truy vấn đọc qua [`vietqora_db::TenantTx`] (`SET LOCAL ROLE vietqora_api`), cô lập chặt theo Lab.

use axum::extract::{Query, State};
use axum::routing::{get, post};
use axum::{Extension, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use vietqora_db::{
    AuditLogFilter, AuditLogRecord, TenantTx, query_audit_logs, verify_tenant_chain,
};
use vietqora_domain::{
    ApiError, ApiResponse, PageAccessLevel, PermissionFlag, RoleCode, TenantContext,
};

use crate::state::AppState;

const DEFAULT_PAGE: u32 = 1;
const DEFAULT_PER_PAGE: u32 = 50;
const MAX_PER_PAGE: u32 = 200;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/audit-logs", get(list_audit_logs))
        .route("/api/v1/audit-logs/verify-chain", post(verify_audit_chain))
}

/// Kiểm tra quyền truy cập Nhật ký Kiểm toán (`MOD-018`):
/// `SUPER_ADMIN`, `LAB_ADMIN`, thành viên được cấp `page_permissions["audit-logs"] = VIEW|EDIT`,
/// hoặc thành viên có cờ `VIEW_EXPORT_AUDIT_LOGS` (và không bị chặn `NONE`).
fn require_audit_access(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_user_active()?;
    if ctx.is_viewer() {
        return Err(ApiError::forbidden());
    }
    if ctx.role == RoleCode::SuperAdmin {
        return Ok(());
    }
    match ctx.effective_page_access("audit-logs") {
        Some(PageAccessLevel::None) => Err(ApiError::forbidden()),
        Some(PageAccessLevel::View | PageAccessLevel::Edit) => ctx.ensure_lab_active(),
        None => ctx.require_flag(PermissionFlag::ViewExportAuditLogs),
    }
}

#[derive(Debug, Deserialize)]
pub struct ListAuditLogsQuery {
    #[serde(default)]
    pub module_code: Option<String>,
    #[serde(default)]
    pub action: Option<String>,
    #[serde(default)]
    pub is_high_risk: Option<bool>,
    #[serde(default)]
    pub actor_id: Option<Uuid>,
    #[serde(default, alias = "created_from")]
    pub from: Option<DateTime<Utc>>,
    #[serde(default, alias = "created_to")]
    pub to: Option<DateTime<Utc>>,
    #[serde(default)]
    pub page: Option<u32>,
    #[serde(default, alias = "limit")]
    pub per_page: Option<u32>,
}

#[derive(Debug, Serialize)]
pub struct AuditLogsListResponse {
    pub tenant_id: Uuid,
    pub items: Vec<AuditLogRecord>,
    pub page: u32,
    pub per_page: u32,
    pub total: i64,
}

#[derive(Debug, Serialize)]
pub struct VerifyAuditChainResponse {
    pub tenant_id: Uuid,
    pub status: &'static str,
    pub valid: bool,
    pub checked_count: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub broken_at_id: Option<i64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    pub verified_at: DateTime<Utc>,
}

/// `GET /api/v1/audit-logs` — Tra cứu nhật ký kiểm toán của Lab hiện tại kèm bộ lọc và phân trang.
async fn list_audit_logs(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListAuditLogsQuery>,
) -> Result<ApiResponse<AuditLogsListResponse>, ApiError> {
    require_audit_access(&ctx)?;

    if let (Some(from), Some(to)) = (query.from, query.to)
        && from > to
    {
        return Err(ApiError::validation(
            "Thời điểm bắt đầu (`from`) không được lớn hơn thời điểm kết thúc (`to`).",
        ));
    }

    let page = query.page.unwrap_or(DEFAULT_PAGE);
    if page == 0 {
        return Err(ApiError::validation(
            "Số trang (`page`) phải lớn hơn hoặc bằng 1.",
        ));
    }
    let per_page = query.per_page.unwrap_or(DEFAULT_PER_PAGE);
    if per_page == 0 || per_page > MAX_PER_PAGE {
        return Err(ApiError::validation(format!(
            "Số bản ghi mỗi trang (`per_page`) phải nằm trong khoảng 1..={MAX_PER_PAGE}."
        )));
    }

    let offset = i64::from(page - 1) * i64::from(per_page);
    let filter = AuditLogFilter {
        module_code: query
            .module_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_uppercase),
        action: query
            .action
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(str::to_ascii_uppercase),
        is_high_risk: query.is_high_risk,
        actor_id: query.actor_id,
        from: query.from,
        to: query.to,
        limit: i64::from(per_page),
        offset,
    };

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    let (items, total) = query_audit_logs(&mut tx, &filter).await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(AuditLogsListResponse {
        tenant_id,
        items,
        page,
        per_page,
        total,
    }))
}

/// `POST /api/v1/audit-logs/verify-chain` — Đọc tuần tự toàn bộ `audit_logs` của Lab hiện tại
/// qua `TenantTx` RLS, tính lại toàn bộ chuỗi băm `H_n` và trả `VALID` hoặc `BROKEN`.
async fn verify_audit_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<VerifyAuditChainResponse>, ApiError> {
    require_audit_access(&ctx)?;

    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    let res = verify_tenant_chain(&mut tx).await?;
    tx.commit().await?;

    let status = if res.valid { "VALID" } else { "BROKEN" };

    Ok(ApiResponse::ok(VerifyAuditChainResponse {
        tenant_id,
        status,
        valid: res.valid,
        checked_count: res.checked_count,
        broken_at_id: res.broken_at_id,
        reason: res.reason,
        verified_at: Utc::now(),
    }))
}
