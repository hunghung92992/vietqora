//! Mở khóa ngược hồ sơ XNGTSD đã `LOCKED` (`POST /api/v1/validation/dossiers/{id}/reopen`).

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::post;
use axum::{Extension, Json, Router};
use chrono::Utc;
use serde_json::json;
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

use crate::routes::auth::extract_client_ip;
use crate::state::AppState;

use super::dossiers::load_dossier_detail;
use super::dto::{DossierDetailDto, ReopenDossierRequest};
use super::{
    MODULE, STATUS_LOCKED, STATUS_REVIEW, ensure_reopen, ensure_validation_enabled, map_constraint,
    map_db, validate_required_text,
};

pub(super) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/validation/dossiers/{id}/reopen",
        post(reopen_dossier),
    )
}

async fn reopen_dossier(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<ReopenDossierRequest>,
) -> Result<ApiResponse<DossierDetailDto>, ApiError> {
    ensure_reopen(&ctx)?;
    let reason = validate_required_text(&req.reopen_reason, "Lý do mở khóa", 1000)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let cur: Option<(String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT status, reopen_reason, btrim(integrity_hash) FROM public.validation_dossiers WHERE tenant_id = $1 AND id = $2 FOR NO KEY UPDATE",
    )
    .bind(tid)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "lock dossier reopen"))?;

    let Some((status, old_reason, old_hash)) = cur else {
        return Err(ApiError::not_found(
            "Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm.",
        ));
    };
    if status != STATUS_LOCKED {
        return Err(ApiError::conflict(
            "Chỉ hồ sơ ở trạng thái LOCKED mới được phép mở khóa.",
        ));
    }
    if old_reason.as_deref() == Some(reason.as_str()) {
        return Err(ApiError::validation(
            "Lý do mở khóa (`reopen_reason`) phải khác lần mở khóa trước đó.",
        ));
    }

    sqlx::query(
        r#"
        UPDATE public.validation_dossiers
        SET status = $3, reopen_reason = $4, updated_at = now()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tid)
    .bind(id)
    .bind(STATUS_REVIEW)
    .bind(&reason)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "reopen dossier"))?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "REOPEN_VALIDATION_DOSSIER".to_owned(),
            is_high_risk: true,
            before_json: Some(json!({ "status": STATUS_LOCKED, "integrity_hash": old_hash })),
            after_json: Some(json!({ "id": id, "status": STATUS_REVIEW })),
            reason: Some(reason),
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    let detail = load_dossier_detail(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}
