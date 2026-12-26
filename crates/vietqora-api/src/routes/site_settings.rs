//! Cấu hình toàn cục của nền tảng VIETQORA (`/api/v1/public/site-settings`,
//! `/api/v1/super/site-settings`).
//!
//! Lưu trong `public.tenants.settings_json -> 'platform'` của bản ghi hệ thống
//! (`SYSTEM_TENANT_ID`), không cần thêm bảng/migration mới và mặc định ẩn chân
//! trang pháp lý & chứng chỉ (`compliance_footer_visible = false`).

use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Extension, Json, Router, extract::State};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use serde_json::json;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, LabStatus, TenantContext};

use crate::auth::require_super_admin;
use crate::routes::auth::{SYSTEM_TENANT_ID, extract_client_ip};
use crate::state::AppState;

#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize, PartialEq, Eq)]
pub struct SiteSettings {
    pub compliance_footer_visible: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateSiteSettingsRequest {
    pub compliance_footer_visible: bool,
}

/// Route công khai chỉ đọc phục vụ `/login`, `/register-lab`, `/lab-status` và `AppShell`.
pub fn public_router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/public/site-settings",
        get(get_public_site_settings),
    )
}

/// Route bật/tắt cấu hình toàn cục — khóa chặt riêng cho `SUPER_ADMIN`.
pub fn super_router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/super/site-settings",
        get(get_super_site_settings).patch(update_super_site_settings),
    )
}

fn super_system_ctx(ctx: &TenantContext) -> TenantContext {
    let mut c = ctx.clone();
    c.tenant_id = SYSTEM_TENANT_ID;
    c.lab_status = LabStatus::Active;
    c
}

const READ_SQL: &str = r#"
SELECT CASE
    WHEN jsonb_typeof(settings_json -> 'platform' -> 'compliance_footer_visible') = 'boolean'
        THEN (settings_json -> 'platform' ->> 'compliance_footer_visible')::boolean
    ELSE false
END
FROM public.tenants
WHERE id = $1
  AND deleted_at IS NULL
"#;

const READ_FOR_UPDATE_SQL: &str = r#"
SELECT CASE
    WHEN jsonb_typeof(settings_json -> 'platform' -> 'compliance_footer_visible') = 'boolean'
        THEN (settings_json -> 'platform' ->> 'compliance_footer_visible')::boolean
    ELSE false
END
FROM public.tenants
WHERE id = $1
  AND deleted_at IS NULL
FOR UPDATE
"#;

const UPDATE_SQL: &str = r#"
UPDATE public.tenants
SET settings_json = jsonb_set(
    jsonb_set(
        COALESCE(settings_json, '{}'::jsonb),
        '{platform}',
        CASE
            WHEN jsonb_typeof(settings_json -> 'platform') = 'object'
                THEN settings_json -> 'platform'
            ELSE '{}'::jsonb
        END,
        true
    ),
    '{platform,compliance_footer_visible}',
    to_jsonb($2::boolean),
    true
)
WHERE id = $1
  AND deleted_at IS NULL
RETURNING CASE
    WHEN jsonb_typeof(settings_json -> 'platform' -> 'compliance_footer_visible') = 'boolean'
        THEN (settings_json -> 'platform' ->> 'compliance_footer_visible')::boolean
    ELSE false
END
"#;

async fn get_public_site_settings(
    State(state): State<AppState>,
) -> Result<ApiResponse<SiteSettings>, ApiError> {
    let visible: Option<bool> = sqlx::query_scalar(READ_SQL)
        .bind(SYSTEM_TENANT_ID)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    Ok(ApiResponse::ok(SiteSettings {
        compliance_footer_visible: visible.unwrap_or(false),
    }))
}

async fn get_super_site_settings(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<SiteSettings>, ApiError> {
    require_super_admin(&ctx)?;
    let sys_ctx = super_system_ctx(&ctx);
    let mut tx = TenantTx::begin(&state.db, &sys_ctx).await?;

    let visible: Option<bool> = sqlx::query_scalar(READ_SQL)
        .bind(SYSTEM_TENANT_ID)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    tx.commit().await?;

    Ok(ApiResponse::ok(SiteSettings {
        compliance_footer_visible: visible.unwrap_or(false),
    }))
}

async fn update_super_site_settings(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<UpdateSiteSettingsRequest>,
) -> Result<ApiResponse<SiteSettings>, ApiError> {
    require_super_admin(&ctx)?;
    let ip_addr = extract_client_ip(&headers);
    let sys_ctx = super_system_ctx(&ctx);
    let mut tx = TenantTx::begin(&state.db, &sys_ctx).await?;

    let previous: Option<bool> = sqlx::query_scalar(READ_FOR_UPDATE_SQL)
        .bind(SYSTEM_TENANT_ID)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    let Some(before_visible) = previous else {
        return Err(ApiError::not_found(
            "Không tìm thấy phân vùng cấu hình hệ thống (SYSTEM).",
        ));
    };

    let after_visible: bool = sqlx::query_scalar(UPDATE_SQL)
        .bind(SYSTEM_TENANT_ID)
        .bind(req.compliance_footer_visible)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    let audit_entry = AuditRecordInput {
        module_code: "MOD-017".to_owned(),
        action: "PLATFORM_SITE_SETTINGS_UPDATED".to_owned(),
        is_high_risk: false,
        before_json: Some(json!({ "compliance_footer_visible": before_visible })),
        after_json: Some(json!({ "compliance_footer_visible": after_visible })),
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(SiteSettings {
        compliance_footer_visible: after_visible,
    }))
}
