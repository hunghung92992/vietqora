//! Upsert nguyên tử nghiên cứu theo `protocol_code` (`POST /api/v1/validation/dossiers/{id}/studies`).

use axum::extract::{Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::post;
use axum::{Extension, Json, Router};
use chrono::Utc;
use serde_json::{Value, json};
use sqlx::postgres::PgRow;
use uuid::Uuid;

use vietqora_calc_engine::ENGINE_VERSION;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

use crate::routes::auth::extract_client_ip;
use crate::state::AppState;

use super::dto::{StudyDto, UpsertStudyRequest};
use super::studies_compute::{
    MAX_CROSS_LINKS_BYTES, MAX_INPUT_PAYLOAD_BYTES, ensure_json_object, ensure_parent_editable,
    map_study_row, run_protocol_compute,
};
use super::{
    MODULE, PROTOCOL_REGISTRY, ensure_validation_enabled, ensure_write, map_constraint, map_db,
};

pub(super) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/validation/dossiers/{id}/studies",
        post(upsert_study),
    )
}

async fn upsert_study(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(dossier_id): Path<Uuid>,
    Json(req): Json<UpsertStudyRequest>,
) -> Result<(StatusCode, ApiResponse<StudyDto>), ApiError> {
    ensure_write(&ctx)?;
    ensure_json_object(&req.input_payload, "input_payload", MAX_INPUT_PAYLOAD_BYTES)?;
    ensure_json_object(
        &req.cross_links_json,
        "cross_links_json",
        MAX_CROSS_LINKS_BYTES,
    )?;
    let display_order = req.display_order.unwrap_or(0);
    if display_order < 0 {
        return Err(ApiError::validation(
            "display_order phải lớn hơn hoặc bằng 0.",
        ));
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    ensure_parent_editable(&mut tx, dossier_id, true).await?;
    let tid = tx.tenant_id();

    let proto = PROTOCOL_REGISTRY.get(&req.protocol_code).ok_or_else(|| {
        ApiError::validation(format!(
            "Chuẩn xác nhận `{}` chưa được đăng ký trong ProtocolRegistry.",
            req.protocol_code
        ))
    })?;
    let meta = proto.metadata();
    let has_input = req.input_payload.as_object().is_some_and(|m| !m.is_empty());

    let (protocol_code, protocol_version, engine_ver, verdict, result_payload) =
        if req.run_compute || has_input {
            let (c, v, vd, r) = run_protocol_compute(meta.code, &req.input_payload)?;
            (c, v, Some(ENGINE_VERSION), vd, r)
        } else {
            (
                meta.code.to_owned(),
                meta.version.to_owned(),
                None,
                Some("PENDING".to_owned()),
                Value::Object(serde_json::Map::new()),
            )
        };

    let existing: Option<(Uuid, Option<String>, bool)> = sqlx::query_as(
        r#"
        SELECT id, verdict, is_sample_data FROM public.validation_studies
        WHERE tenant_id = $1 AND dossier_id = $2 AND upper(protocol_code) = upper($3)
        FOR UPDATE
        "#,
    )
    .bind(tid)
    .bind(dossier_id)
    .bind(&protocol_code)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "check existing study"))?;

    let (status_code, action, before_json, row): (StatusCode, &str, Option<Value>, PgRow) =
        if let Some((sid, old_verdict, old_sample)) = existing {
            let updated = sqlx::query(
                r#"
                UPDATE public.validation_studies
                SET protocol_version = $3, engine_version = $4, display_order = $5,
                    is_sample_data = $6, input_payload = $7, result_payload = $8,
                    cross_links_json = $9, verdict = $10, updated_at = now()
                WHERE tenant_id = $1 AND id = $2
                RETURNING id, dossier_id, protocol_code, protocol_version, engine_version,
                          display_order, is_sample_data, input_payload, result_payload,
                          cross_links_json, verdict, created_at, updated_at
                "#,
            )
            .bind(tid)
            .bind(sid)
            .bind(&protocol_version)
            .bind(engine_ver)
            .bind(display_order)
            .bind(req.is_sample_data)
            .bind(&req.input_payload)
            .bind(&result_payload)
            .bind(&req.cross_links_json)
            .bind(&verdict)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(|e| map_constraint(e, "upsert update study"))?;
            (
                StatusCode::OK,
                "UPDATE_VALIDATION_STUDY",
                Some(json!({
                    "study_id": sid,
                    "verdict": old_verdict,
                    "is_sample_data": old_sample,
                })),
                updated,
            )
        } else {
            let sid = Uuid::new_v4();
            let inserted = sqlx::query(
                r#"
                INSERT INTO public.validation_studies (
                    id, tenant_id, dossier_id, protocol_code, protocol_version, engine_version,
                    display_order, is_sample_data, input_payload, result_payload,
                    cross_links_json, verdict
                )
                VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12)
                RETURNING id, dossier_id, protocol_code, protocol_version, engine_version,
                          display_order, is_sample_data, input_payload, result_payload,
                          cross_links_json, verdict, created_at, updated_at
                "#,
            )
            .bind(sid)
            .bind(tid)
            .bind(dossier_id)
            .bind(&protocol_code)
            .bind(&protocol_version)
            .bind(engine_ver)
            .bind(display_order)
            .bind(req.is_sample_data)
            .bind(&req.input_payload)
            .bind(&result_payload)
            .bind(&req.cross_links_json)
            .bind(&verdict)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(|e| map_constraint(e, "insert study"))?;
            (
                StatusCode::CREATED,
                "CREATE_VALIDATION_STUDY",
                None,
                inserted,
            )
        };

    let dto = map_study_row(&row);
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: action.to_owned(),
            is_high_risk: false,
            before_json,
            after_json: Some(json!({
                "study_id": dto.id,
                "dossier_id": dossier_id,
                "protocol_code": dto.protocol_code,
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
    Ok((status_code, ApiResponse::ok(dto)))
}
