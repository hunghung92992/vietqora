//! Management Review export, immutable saved copies, and tenant-scoped listing.
#![forbid(unsafe_code)]

use axum::{
    Extension, Json, Router,
    body::Body,
    extract::State,
    http::Response,
    routing::{get, post},
};
use serde_json::Value;
use sha2::Digest;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, RoleCode, TenantContext};

use super::{can_view_financial, gate, load_metrics};
use crate::{
    auth::require_write, routes::validation::ensure_validation_zero_pii_text, state::AppState,
};

#[path = "management_review_support.rs"]
mod management_review_support;
use management_review_support::{
    ReviewRequest, binary_response, build_input, render, save_locked_report, validate_request,
};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/reports/management-review/export", post(review))
        .route("/api/v1/reports/saved", get(saved))
}

async fn review(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<ReviewRequest>,
) -> Result<Response<Body>, ApiError> {
    validate_request(&req)?;
    ensure_validation_zero_pii_text(&req.period_label)?;
    if req.lock {
        require_write(&ctx)?;
        if !matches!(
            ctx.role,
            RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::SuperAdmin
        ) {
            return Err(ApiError::forbidden());
        }
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let metrics = load_metrics(&mut tx, &ctx).await?;
    let lab = sqlx::query("SELECT coalesce(nullif(btrim(organization_name),''),name) AS organization_name,name AS department_name FROM public.tenants WHERE id=$1")
        .bind(ctx.tenant_id).fetch_one(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let financial = can_view_financial(&ctx);
    let mut input = build_input(&ctx, &req.period_label, financial, &metrics, &lab)?;
    let locked_sha = if req.lock {
        let snapshot = serde_json::to_vec(&input).map_err(|_| ApiError::internal())?;
        let sha = hex::encode(sha2::Sha256::digest(snapshot));
        input.locked_sha256 = Some(sha.clone());
        Some(sha)
    } else {
        None
    };
    let bytes = render(&input, &req.format)?;
    let sha = locked_sha.unwrap_or_else(|| hex::encode(sha2::Sha256::digest(&bytes)));
    if req.lock {
        save_locked_report(&mut tx, &ctx, &req, financial, &sha).await?;
    }
    tx.commit().await?;
    let filename = format!(
        "management-review-{}.{}",
        management_review_support::safe_filename(&req.period_label),
        req.format
    );
    binary_response(&req.format, &filename, bytes, sha)
}

async fn saved(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let rows = sqlx::query("SELECT id,report_type,period_label,sha256,locked_at,created_at FROM public.saved_reports WHERE tenant_id=$1 AND locked_at IS NOT NULL ORDER BY created_at DESC LIMIT 200")
        .bind(ctx.tenant_id).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let items = rows.iter().map(|row| serde_json::json!({
        "id": row.get::<uuid::Uuid,_>("id"), "report_type": row.get::<String,_>("report_type"),
        "period_label": row.get::<String,_>("period_label"), "sha256": row.get::<Option<String>,_>("sha256"),
        "locked_at": row.get::<Option<chrono::DateTime<chrono::Utc>>,_>("locked_at"),
        "created_at": row.get::<chrono::DateTime<chrono::Utc>,_>("created_at")
    })).collect();
    tx.commit().await?;
    Ok(ApiResponse::ok(items))
}
