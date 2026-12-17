//! Vòng đời phê duyệt & từ chối hồ sơ XNGTSD (`approve`, `reject`) cho `MOD-002`.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::post;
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
use super::dto::{ApproveDossierRequest, DossierDetailDto, RejectDossierRequest};
use super::{
    MODULE, STATUS_APPROVED, STATUS_LOCKED, STATUS_REJECTED, ensure_approve,
    ensure_validation_enabled, map_constraint, map_db, validate_optional_text,
    validate_required_text,
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/validation/dossiers/{id}/approve",
            post(approve_dossier),
        )
        .route(
            "/api/v1/validation/dossiers/{id}/reject",
            post(reject_dossier),
        )
}

pub(super) fn resolve_overall_verdict(
    requested: Option<&str>,
    notes: Option<&str>,
    study_verdicts: &[Option<String>],
) -> Result<String, ApiError> {
    let any_fail = study_verdicts.iter().any(|v| v.as_deref() == Some("FAIL"));
    let any_cond = study_verdicts
        .iter()
        .any(|v| v.as_deref() == Some("CONDITIONAL"));
    let any_pending = study_verdicts
        .iter()
        .any(|v| matches!(v.as_deref(), None | Some("PENDING")));
    let has_notes = notes.is_some_and(|n| !n.trim().is_empty());

    // Tuyệt đối chặn duyệt/chốt hồ sơ nếu còn bất kỳ nghiên cứu nào chưa chạy tính toán (PENDING)
    if any_pending {
        return Err(ApiError::validation(
            "Vui lòng chạy tính toán cho toàn bộ nghiên cứu trước khi duyệt/chốt hồ sơ.",
        ));
    }

    if let Some(raw) = requested {
        let upper = raw.trim().to_ascii_uppercase();
        return match upper.as_str() {
            "PASS" => {
                if any_fail || any_cond {
                    return Err(ApiError::validation(
                        "Không thể kết luận PASS khi còn nghiên cứu FAIL hoặc CONDITIONAL (chỉ cho phép CONDITIONAL có giải trình).",
                    ));
                }
                Ok(upper)
            }
            "CONDITIONAL" => {
                if !has_notes {
                    return Err(ApiError::validation(
                        "Kết luận CONDITIONAL bắt buộc kèm ghi chú giải trình (`notes`).",
                    ));
                }
                Ok(upper)
            }
            "FAIL" => Ok(upper),
            _ => Err(ApiError::validation(
                "overall_verdict phải là PASS, FAIL hoặc CONDITIONAL.",
            )),
        };
    }

    if any_fail {
        Ok("FAIL".to_owned())
    } else if any_cond {
        if !has_notes {
            return Err(ApiError::validation(
                "Kết luận CONDITIONAL bắt buộc kèm ghi chú giải trình (`notes`).",
            ));
        }
        Ok("CONDITIONAL".to_owned())
    } else {
        Ok("PASS".to_owned())
    }
}

pub(super) async fn load_study_check_state(
    tx: &mut TenantTx<'_>,
    dossier_id: Uuid,
) -> Result<(usize, bool, Vec<Option<String>>), ApiError> {
    let rows: Vec<(bool, Option<String>)> = sqlx::query_as(
        "SELECT is_sample_data, verdict FROM public.validation_studies WHERE tenant_id = $1 AND dossier_id = $2",
    )
    .bind(tx.tenant_id())
    .bind(dossier_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "load studies for verdict"))?;

    let has_sample = rows.iter().any(|(s, _)| *s);
    let verdicts: Vec<Option<String>> = rows.into_iter().map(|(_, v)| v).collect();
    Ok((verdicts.len(), has_sample, verdicts))
}

async fn approve_dossier(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<ApproveDossierRequest>,
) -> Result<ApiResponse<DossierDetailDto>, ApiError> {
    ensure_approve(&ctx)?;
    let notes_in = validate_optional_text(req.notes, "Ghi chú phê duyệt", 4000)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let cur: PgRow = sqlx::query(
        "SELECT status, notes FROM public.validation_dossiers WHERE tenant_id = $1 AND id = $2 FOR NO KEY UPDATE",
    )
    .bind(tid)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "lock dossier approve"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm."))?;

    let status: String = cur.get("status");
    if status == STATUS_LOCKED {
        return Err(ApiError::record_locked("Hồ sơ XNGTSD đã khóa bất biến."));
    }
    if status == STATUS_APPROVED || status == STATUS_REJECTED {
        return Err(ApiError::conflict(
            "Hồ sơ XNGTSD đã ở trạng thái kết thúc, không thể phê duyệt lại.",
        ));
    }

    let (count, has_sample, verdicts) = load_study_check_state(&mut tx, id).await?;
    if count == 0 {
        return Err(ApiError::validation(
            "Không thể phê duyệt hồ sơ XNGTSD khi chưa có nghiên cứu nào.",
        ));
    }
    if has_sample {
        return Err(ApiError::sample_data_lock_blocked());
    }

    let final_notes = notes_in.or_else(|| cur.get("notes"));
    let verdict = resolve_overall_verdict(
        req.overall_verdict.as_deref(),
        final_notes.as_deref(),
        &verdicts,
    )?;

    sqlx::query(
        r#"
        UPDATE public.validation_dossiers
        SET status = $3, overall_verdict = $4, notes = $5,
            approved_by = $6, approved_at = now(), updated_at = now()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tid)
    .bind(id)
    .bind(STATUS_APPROVED)
    .bind(&verdict)
    .bind(&final_notes)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "approve dossier"))?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "APPROVE_VALIDATION_DOSSIER".to_owned(),
            is_high_risk: true,
            before_json: Some(json!({ "status": status })),
            after_json: Some(json!({
                "id": id,
                "status": STATUS_APPROVED,
                "overall_verdict": verdict,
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

async fn reject_dossier(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<RejectDossierRequest>,
) -> Result<ApiResponse<DossierDetailDto>, ApiError> {
    ensure_approve(&ctx)?;
    let reason = validate_required_text(&req.reason, "Lý do từ chối", 4000)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let cur: Option<(String, Option<String>)> = sqlx::query_as(
        "SELECT status, notes FROM public.validation_dossiers WHERE tenant_id = $1 AND id = $2 FOR NO KEY UPDATE",
    )
    .bind(tid)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "lock dossier reject"))?;

    let Some((old_status, old_notes)) = cur else {
        return Err(ApiError::not_found(
            "Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm.",
        ));
    };
    if old_status == STATUS_LOCKED {
        return Err(ApiError::record_locked("Hồ sơ XNGTSD đã khóa bất biến."));
    }
    if old_status == STATUS_REJECTED {
        return Err(ApiError::conflict("Hồ sơ XNGTSD đã bị từ chối trước đó."));
    }

    sqlx::query(
        r#"
        UPDATE public.validation_dossiers
        SET status = $3, overall_verdict = 'FAIL', notes = $4,
            approved_by = $5, approved_at = now(), updated_at = now()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tid)
    .bind(id)
    .bind(STATUS_REJECTED)
    .bind(&reason)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "reject dossier"))?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "REJECT_VALIDATION_DOSSIER".to_owned(),
            is_high_risk: true,
            before_json: Some(json!({ "status": old_status, "notes": old_notes })),
            after_json: Some(json!({ "id": id, "status": STATUS_REJECTED })),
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
