//! Tạo mới & cập nhật Hồ sơ XNGTSD (`POST /api/v1/validation/dossiers`, `PATCH .../dossiers/{id}`).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{patch, post};
use axum::{Extension, Json, Router};
use chrono::Utc;
use serde_json::json;
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

use crate::routes::auth::extract_client_ip;
use crate::state::AppState;

use super::dossiers::load_dossier_detail;
use super::dto::{CreateDossierRequest, DossierDetailDto, UpdateDossierRequest};
use super::{
    MODULE, STATUS_APPROVED, STATUS_DRAFT, STATUS_LOCKED, STATUS_REJECTED, STATUS_REVIEW,
    ensure_validation_enabled, ensure_write, map_constraint, map_db, validate_dossier_code,
    validate_optional_text, validate_target_type, verify_dossier_refs,
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/validation/dossiers", post(create_dossier))
        .route("/api/v1/validation/dossiers/{id}", patch(update_dossier))
}

async fn create_dossier(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateDossierRequest>,
) -> Result<(StatusCode, ApiResponse<DossierDetailDto>), ApiError> {
    ensure_write(&ctx)?;
    let dossier_code = validate_dossier_code(&req.dossier_code)?;
    let target_type = validate_target_type(&req.target_type)?;
    let title = validate_optional_text(Some(req.title), "Tiêu đề hồ sơ", 200)?.unwrap_or_default();
    let notes = validate_optional_text(req.notes, "Ghi chú hồ sơ", 4000)?;
    let template_code = validate_optional_text(req.template_code, "Mã mẫu hồ sơ", 32)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    verify_dossier_refs(
        &mut tx,
        req.equipment_id,
        true,
        req.test_id,
        req.inventory_lot_id,
    )
    .await?;

    let id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO public.validation_dossiers (
            id, tenant_id, dossier_code, target_type, title, notes, template_code,
            equipment_id, test_id, inventory_lot_id, status, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
        "#,
    )
    .bind(id)
    .bind(tx.tenant_id())
    .bind(&dossier_code)
    .bind(&target_type)
    .bind(&title)
    .bind(&notes)
    .bind(&template_code)
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(req.inventory_lot_id)
    .bind(STATUS_DRAFT)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "create dossier"))?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "CREATE_VALIDATION_DOSSIER".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(json!({
                "id": id,
                "dossier_code": dossier_code,
                "target_type": target_type,
                "title": title,
                "status": STATUS_DRAFT,
                "inventory_lot_id": req.inventory_lot_id,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    let detail = load_dossier_detail(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(detail)))
}

async fn update_dossier(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateDossierRequest>,
) -> Result<ApiResponse<DossierDetailDto>, ApiError> {
    ensure_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let existing: PgRow = sqlx::query(
        r#"
        SELECT status, title, notes, template_code, equipment_id, test_id, inventory_lot_id
        FROM public.validation_dossiers
        WHERE tenant_id = $1 AND id = $2
        FOR NO KEY UPDATE
        "#,
    )
    .bind(tid)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "lock dossier for patch"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm."))?;

    let old_status: String = existing.get("status");
    if matches!(
        old_status.as_str(),
        STATUS_APPROVED | STATUS_LOCKED | STATUS_REJECTED
    ) {
        return Err(ApiError::record_locked(
            "Hồ sơ XNGTSD đã phê duyệt, từ chối hoặc khóa bất biến; không thể cập nhật.",
        ));
    }

    let next_status = match req.status.as_deref().map(|s| s.trim().to_ascii_uppercase()) {
        None => old_status.clone(),
        Some(s) if s == STATUS_DRAFT || s == STATUS_REVIEW => s,
        Some(_) => {
            return Err(ApiError::validation(
                "PATCH hồ sơ chỉ hỗ trợ chuyển trạng thái giữa DRAFT và REVIEW.",
            ));
        }
    };

    let old_title: String = existing.get("title");
    let old_notes: Option<String> = existing.get("notes");
    let old_eq: Option<Uuid> = existing.get("equipment_id");
    let old_test: Option<Uuid> = existing.get("test_id");
    let old_lot: Option<Uuid> = existing.get("inventory_lot_id");

    let next_title = match req.title {
        Some(t) => validate_optional_text(Some(t), "Tiêu đề hồ sơ", 200)?.unwrap_or_default(),
        None => old_title.clone(),
    };
    let next_notes = match req.notes {
        Some(opt) => validate_optional_text(opt, "Ghi chú hồ sơ", 4000)?,
        None => old_notes.clone(),
    };
    let next_template = match req.template_code {
        Some(opt) => validate_optional_text(opt, "Mã mẫu hồ sơ", 32)?,
        None => existing.get("template_code"),
    };
    let next_eq = req.equipment_id.unwrap_or(old_eq);
    let next_test = req.test_id.unwrap_or(old_test);
    let next_lot = req.inventory_lot_id.unwrap_or(old_lot);

    if next_lot != old_lot {
        let lot_bound: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM public.inventory_lots WHERE tenant_id = $1 AND validation_dossier_id = $2)",
        )
        .bind(tid)
        .bind(id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "check bound inventory_lot"))?;
        if lot_bound {
            return Err(ApiError::conflict(
                "Không thể đổi lô kho liên kết vì lô kho trước đó đã được nghiệm thu/cách ly bởi hồ sơ này.",
            ));
        }
    }

    verify_dossier_refs(&mut tx, next_eq, next_eq != old_eq, next_test, next_lot).await?;

    sqlx::query(
        r#"
        UPDATE public.validation_dossiers
        SET title = $3, notes = $4, template_code = $5, equipment_id = $6,
            test_id = $7, inventory_lot_id = $8, status = $9, updated_at = now()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tid)
    .bind(id)
    .bind(&next_title)
    .bind(&next_notes)
    .bind(&next_template)
    .bind(next_eq)
    .bind(next_test)
    .bind(next_lot)
    .bind(&next_status)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "update dossier"))?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "UPDATE_VALIDATION_DOSSIER".to_owned(),
            is_high_risk: false,
            before_json: Some(json!({
                "status": old_status,
                "title": old_title,
                "notes": old_notes,
                "equipment_id": old_eq,
                "test_id": old_test,
                "inventory_lot_id": old_lot,
            })),
            after_json: Some(json!({
                "id": id,
                "status": next_status,
                "title": next_title,
                "inventory_lot_id": next_lot,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    let detail = load_dossier_detail(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}
