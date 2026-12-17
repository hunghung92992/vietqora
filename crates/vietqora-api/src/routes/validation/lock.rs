//! Chốt khóa `SHA-256` nguyên tử (`POST /api/v1/validation/dossiers/{id}/lock`)
//! liên thông Kho FEFO (`ACCEPTED` / `QUARANTINED`) và tạo CAPA idempotent khi `FAIL`.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::post;
use axum::{Extension, Json, Router};
use chrono::{NaiveDate, Utc};
use serde_json::json;
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log, normalize_audit_timestamp};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

use crate::routes::auth::extract_client_ip;
use crate::routes::mod014_equipment::vietnam_today;
use crate::state::AppState;

use super::capa_sync::{FailCapaContext, create_fail_capa_if_needed};
use super::dossiers::load_dossier_detail;
use super::dto::{DossierDetailDto, LockDossierRequest};
use super::integrity::{HashDossierFields, compute_hash_for_fields};
use super::lifecycle::{load_study_check_state, resolve_overall_verdict};
use super::{
    MODULE, STATUS_APPROVED, STATUS_LOCKED, STATUS_REJECTED, ensure_approve,
    ensure_validation_enabled, map_constraint, map_db, validate_optional_text,
};

pub(super) fn router() -> Router<AppState> {
    Router::new().route("/api/v1/validation/dossiers/{id}/lock", post(lock_dossier))
}

async fn sync_inventory_lot_for_lock(
    tx: &mut TenantTx<'_>,
    dossier_id: Uuid,
    lot_id: Uuid,
    overall_verdict: &str,
) -> Result<(String, &'static str), ApiError> {
    let tid = tx.tenant_id();
    let lot: Option<(String, Option<Uuid>, NaiveDate, Option<NaiveDate>)> = sqlx::query_as(
        r#"
        SELECT qc_status, validation_dossier_id, expiry_date, open_expiry_date
        FROM public.inventory_lots
        WHERE tenant_id = $1 AND id = $2
        FOR NO KEY UPDATE
        "#,
    )
    .bind(tid)
    .bind(lot_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "lock inventory_lot"))?;

    let Some((cur_qc, bound_dossier_id, expiry_date, open_expiry_date)) = lot else {
        return Err(ApiError::not_found(
            "Không tìm thấy lô kho liên kết trong phòng xét nghiệm.",
        ));
    };

    if bound_dossier_id.is_some_and(|other| other != dossier_id) {
        return Err(ApiError::conflict(
            "Lô kho này đã được gắn với một hồ sơ XNGTSD khác.",
        ));
    }
    if cur_qc != "PENDING_ACCEPTANCE" && bound_dossier_id != Some(dossier_id) {
        return Err(ApiError::conflict(
            "Lô kho không còn ở trạng thái PENDING_ACCEPTANCE và chưa gắn với hồ sơ này.",
        ));
    }

    let target_qc = if overall_verdict == "FAIL" {
        "QUARANTINED"
    } else {
        let today = vietnam_today();
        let effective_exp = match open_expiry_date {
            Some(od) if od < expiry_date => od,
            _ => expiry_date,
        };
        if effective_exp < today {
            return Err(ApiError::validation(
                "Không thể mở khóa lô kho sang ACCEPTED vì lô đã hết hạn sử dụng.",
            ));
        }
        "ACCEPTED"
    };

    sqlx::query(
        r#"
        UPDATE public.inventory_lots
        SET qc_status = $3, validation_dossier_id = $4, updated_at = now()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tid)
    .bind(lot_id)
    .bind(target_qc)
    .bind(dossier_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "sync inventory_lot qc_status"))?;

    Ok((cur_qc, target_qc))
}

async fn lock_dossier(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<LockDossierRequest>,
) -> Result<ApiResponse<DossierDetailDto>, ApiError> {
    ensure_approve(&ctx)?;
    let notes_in = validate_optional_text(req.notes, "Ghi chú chốt hồ sơ", 4000)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let cur: PgRow = sqlx::query(
        r#"
        SELECT dossier_code, target_type, equipment_id, test_id, inventory_lot_id,
               template_code, title, notes, status, overall_verdict, capa_ticket_id
        FROM public.validation_dossiers
        WHERE tenant_id = $1 AND id = $2
        FOR NO KEY UPDATE
        "#,
    )
    .bind(tid)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "lock dossier for lock"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm."))?;

    let old_status: String = cur.get("status");
    if old_status == STATUS_LOCKED {
        return Err(ApiError::record_locked(
            "Hồ sơ XNGTSD đã được khóa trước đó.",
        ));
    }
    if old_status == STATUS_REJECTED {
        return Err(ApiError::conflict(
            "Không thể chốt khóa hồ sơ XNGTSD đã bị từ chối.",
        ));
    }

    let (count, has_sample, verdicts) = load_study_check_state(&mut tx, id).await?;
    if count == 0 {
        return Err(ApiError::validation(
            "Không thể chốt khóa hồ sơ XNGTSD khi chưa có nghiên cứu nào (0 study).",
        ));
    }
    if has_sample {
        return Err(ApiError::sample_data_lock_blocked());
    }

    let final_notes = notes_in.or_else(|| cur.get("notes"));
    let existing_verdict: Option<String> = cur.get("overall_verdict");
    // Khi chốt hồ sơ đã APPROVED mà không truyền đè overall_verdict, giữ nguyên kết luận đã phê duyệt
    let requested_verdict = req.overall_verdict.as_deref().or_else(|| {
        (old_status == STATUS_APPROVED)
            .then_some(existing_verdict.as_deref())
            .flatten()
    });
    let overall_verdict =
        resolve_overall_verdict(requested_verdict, final_notes.as_deref(), &verdicts)?;

    let dossier_code: String = cur.get("dossier_code");
    let target_type: String = cur.get("target_type");
    let equipment_id: Option<Uuid> = cur.get("equipment_id");
    let test_id: Option<Uuid> = cur.get("test_id");
    let inventory_lot_id: Option<Uuid> = cur.get("inventory_lot_id");
    let existing_capa_id: Option<Uuid> = cur.get("capa_ticket_id");

    let (before_lot_qc, next_lot_qc) = if let Some(lot_id) = inventory_lot_id {
        let (b, n) = sync_inventory_lot_for_lock(&mut tx, id, lot_id, &overall_verdict).await?;
        (Some(b), Some(n))
    } else {
        (None, None)
    };

    let (final_capa_id, created_capa_code) = if overall_verdict == "FAIL" {
        create_fail_capa_if_needed(
            &mut tx,
            &ctx,
            &FailCapaContext {
                dossier_id: id,
                dossier_code: &dossier_code,
                target_type: &target_type,
                equipment_id,
                test_id,
                inventory_lot_id,
                existing_capa_id,
                notes: final_notes.as_deref(),
            },
        )
        .await?
    } else {
        (existing_capa_id, None)
    };

    let approved_at = normalize_audit_timestamp(Utc::now());
    let hash_fields = HashDossierFields {
        id,
        tenant_id: tid,
        dossier_code,
        target_type,
        equipment_id,
        test_id,
        inventory_lot_id,
        template_code: cur.get("template_code"),
        title: cur.get("title"),
        notes: final_notes.clone(),
        overall_verdict: Some(overall_verdict.clone()),
        capa_ticket_id: final_capa_id,
        approved_by: Some(ctx.user_id),
        approved_at: Some(approved_at),
    };
    let hash_out = compute_hash_for_fields(&mut tx, &hash_fields).await?;

    sqlx::query(
        r#"
        UPDATE public.validation_dossiers
        SET status = $3, overall_verdict = $4, notes = $5, integrity_hash = $6,
            approved_by = $7, approved_at = $8, capa_ticket_id = $9, updated_at = now()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tid)
    .bind(id)
    .bind(STATUS_LOCKED)
    .bind(&overall_verdict)
    .bind(&final_notes)
    .bind(&hash_out.hash)
    .bind(ctx.user_id)
    .bind(approved_at)
    .bind(final_capa_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "lock dossier update"))?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "LOCK_VALIDATION_DOSSIER".to_owned(),
            is_high_risk: true,
            before_json: Some(json!({
                "status": old_status,
                "inventory_lot_id": inventory_lot_id,
                "inventory_lot_qc_status": before_lot_qc,
            })),
            after_json: Some(json!({
                "id": id,
                "status": STATUS_LOCKED,
                "overall_verdict": overall_verdict,
                "integrity_hash": hash_out.hash,
                "inventory_lot_qc_status": next_lot_qc,
                "capa_ticket_id": final_capa_id,
                "capa_ticket_code": created_capa_code,
            })),
            reason: final_notes,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    let detail = load_dossier_detail(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}
