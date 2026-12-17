//! Cập nhật & xóa nghiên cứu khi hồ sơ cha đang `DRAFT`/`REVIEW` (`PATCH`/`DELETE .../studies/{id}`).

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::patch;
use axum::{Extension, Json, Router};
use chrono::Utc;
use serde_json::{Value, json};
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_calc_engine::ENGINE_VERSION;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

use crate::routes::auth::extract_client_ip;
use crate::state::AppState;

use super::dto::{StudyDto, UpdateStudyRequest};
use super::studies_compute::{
    MAX_CROSS_LINKS_BYTES, MAX_INPUT_PAYLOAD_BYTES, ensure_json_object, ensure_parent_editable,
    map_study_row, run_protocol_compute,
};
use super::{MODULE, ensure_validation_enabled, ensure_write, map_constraint, map_db};

pub(super) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/validation/studies/{id}",
        patch(update_study).delete(delete_study),
    )
}

async fn update_study(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(study_id): Path<Uuid>,
    Json(req): Json<UpdateStudyRequest>,
) -> Result<ApiResponse<StudyDto>, ApiError> {
    ensure_write(&ctx)?;
    if let Some(ref v) = req.input_payload {
        ensure_json_object(v, "input_payload", MAX_INPUT_PAYLOAD_BYTES)?;
    }
    if let Some(ref v) = req.cross_links_json {
        ensure_json_object(v, "cross_links_json", MAX_CROSS_LINKS_BYTES)?;
    }
    if req.display_order.is_some_and(|o| o < 0) {
        return Err(ApiError::validation(
            "display_order phải lớn hơn hoặc bằng 0.",
        ));
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    // Khóa nhất quán cha trước con (parent FOR SHARE -> child FOR UPDATE) để tránh AB-BA deadlock
    let dossier_id: Uuid = sqlx::query_scalar(
        "SELECT dossier_id FROM public.validation_studies WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tid)
    .bind(study_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "find study parent for patch"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy nghiên cứu XNGTSD."))?;

    ensure_parent_editable(&mut tx, dossier_id, false).await?;

    let cur: PgRow = sqlx::query(
        r#"
        SELECT dossier_id, protocol_code, protocol_version, engine_version, display_order,
               is_sample_data, input_payload, result_payload, cross_links_json, verdict
        FROM public.validation_studies
        WHERE tenant_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(tid)
    .bind(study_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "lock study for patch"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy nghiên cứu XNGTSD."))?;

    let protocol_code: String = cur.get("protocol_code");
    let old_verdict: Option<String> = cur.get("verdict");
    let old_sample: bool = cur.get("is_sample_data");
    let old_order: i32 = cur.get("display_order");
    let next_order: i32 = req.display_order.unwrap_or(old_order);
    let next_sample: bool = req.is_sample_data.unwrap_or(old_sample);
    let next_cross: Value = req
        .cross_links_json
        .unwrap_or_else(|| cur.get("cross_links_json"));
    let input_changed = req.input_payload.is_some();
    let next_input: Value = req
        .input_payload
        .unwrap_or_else(|| cur.get("input_payload"));
    let has_input = next_input.as_object().is_some_and(|m| !m.is_empty());

    let (next_ver, next_eng, next_verdict, next_res) =
        if req.run_compute || (input_changed && has_input) {
            let (_, ver, verdict, res) = run_protocol_compute(&protocol_code, &next_input)?;
            (ver, Some(ENGINE_VERSION.to_owned()), verdict, res)
        } else if input_changed {
            // Xóa trắng input_payload -> đặt lại PENDING & xóa kết quả cũ để chống chốt sai
            (
                cur.get("protocol_version"),
                None,
                Some("PENDING".to_owned()),
                Value::Object(serde_json::Map::new()),
            )
        } else {
            (
                cur.get("protocol_version"),
                cur.get("engine_version"),
                old_verdict.clone(),
                cur.get("result_payload"),
            )
        };

    let updated: PgRow = sqlx::query(
        r#"
        UPDATE public.validation_studies
        SET protocol_version = $3, engine_version = $4, display_order = $5,
            is_sample_data = $6, input_payload = $7, result_payload = $8,
            cross_links_json = $9, verdict = $10, updated_at = now()
        WHERE tenant_id = $1 AND id = $2
        RETURNING id, dossier_id, protocol_code, protocol_version, engine_version, display_order,
                  is_sample_data, input_payload, result_payload, cross_links_json, verdict,
                  created_at, updated_at
        "#,
    )
    .bind(tid)
    .bind(study_id)
    .bind(&next_ver)
    .bind(&next_eng)
    .bind(next_order)
    .bind(next_sample)
    .bind(&next_input)
    .bind(&next_res)
    .bind(&next_cross)
    .bind(&next_verdict)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "patch study"))?;

    let dto = map_study_row(&updated);
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "UPDATE_VALIDATION_STUDY".to_owned(),
            is_high_risk: false,
            before_json: Some(json!({
                "study_id": study_id,
                "display_order": old_order,
                "is_sample_data": old_sample,
                "verdict": old_verdict,
            })),
            after_json: Some(json!({
                "study_id": dto.id,
                "dossier_id": dossier_id,
                "display_order": dto.display_order,
                "is_sample_data": dto.is_sample_data,
                "verdict": dto.verdict,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}

async fn delete_study(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(study_id): Path<Uuid>,
) -> Result<ApiResponse<Value>, ApiError> {
    ensure_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let dossier_id: Uuid = sqlx::query_scalar(
        "SELECT dossier_id FROM public.validation_studies WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tid)
    .bind(study_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "find study parent for delete"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy nghiên cứu XNGTSD."))?;

    ensure_parent_editable(&mut tx, dossier_id, false).await?;

    let protocol_code: String = sqlx::query_scalar(
        "DELETE FROM public.validation_studies WHERE tenant_id = $1 AND id = $2 RETURNING protocol_code",
    )
    .bind(tid)
    .bind(study_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "delete study"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy nghiên cứu XNGTSD."))?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "DELETE_VALIDATION_STUDY".to_owned(),
            is_high_risk: false,
            before_json: Some(json!({
                "study_id": study_id,
                "dossier_id": dossier_id,
                "protocol_code": protocol_code,
            })),
            after_json: None,
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(json!({ "deleted": true, "id": study_id })))
}
