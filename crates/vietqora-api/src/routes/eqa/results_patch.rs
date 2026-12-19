#![forbid(unsafe_code)]

use super::dto::{CreateResultRequest, UpdateResultRequest};
use super::results::{compute, ensure_finite, read_result};
use super::{ResultDto, VOID, ensure_eqa_enabled, ensure_write_role, map_db, validate_text};
use crate::auth::require_write;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/eqa/results/{id}", axum::routing::patch(update))
}

async fn update(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateResultRequest>,
) -> Result<ApiResponse<ResultDto>, ApiError> {
    ensure_write_role(&ctx)?;
    require_write(&ctx)?;
    for (value, name) in [
        (req.lab_value, "lab_value"),
        (req.peer_mean, "peer_mean"),
        (req.peer_sd, "peer_sd"),
        (req.assigned_value, "assigned_value"),
        (req.u_lab, "u_lab"),
        (req.u_ref, "u_ref"),
    ] {
        ensure_finite(value, name)?;
    }
    let unit = req
        .unit
        .as_deref()
        .map(|v| validate_text(v, "unit", 32))
        .transpose()?;
    let qualitative_expected = req
        .qualitative_expected
        .as_deref()
        .map(|v| validate_text(v, "qualitative_expected", 64))
        .transpose()?;
    let qualitative_reported = req
        .qualitative_reported
        .as_deref()
        .map(|v| validate_text(v, "qualitative_reported", 64))
        .transpose()?;
    let note = req
        .note
        .as_deref()
        .map(|v| validate_text(v, "note", 4000))
        .transpose()?;
    if req.lab_value.is_none()
        && req.peer_mean.is_none()
        && req.peer_sd.is_none()
        && req.assigned_value.is_none()
        && req.u_lab.is_none()
        && req.u_ref.is_none()
        && req.semi_quant_lab.is_none()
        && req.semi_quant_peer.is_none()
        && unit.is_none()
        && qualitative_expected.is_none()
        && qualitative_reported.is_none()
        && note.is_none()
    {
        return Err(ApiError::validation("Không có trường cập nhật."));
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let current = sqlx::query("SELECT e.test_id,e.equipment_id,e.sample_code,e.assessment_type,e.peer_tier,e.lab_value,e.peer_mean,e.peer_sd,e.assigned_value,e.u_lab,e.u_ref,e.qualitative_expected,e.qualitative_reported,(to_jsonb(e)->>'semi_quant_lab')::integer AS semi_quant_lab,(to_jsonb(e)->>'semi_quant_peer')::integer AS semi_quant_peer,e.unit,e.note,r.phase FROM public.eqa_results e JOIN public.eqa_rounds r ON r.tenant_id=e.tenant_id AND r.id=e.round_id WHERE e.tenant_id=$1 AND e.id=$2 FOR UPDATE")
        .bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await
        .map_err(|e| map_db(e, "lock result"))?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy kết quả EQA."))?;
    let phase: String = current.get("phase");
    match phase.as_str() {
        VOID => return Err(ApiError::conflict("Đợt EQA đã VOID.")),
        "LOCKED" => return Err(ApiError::record_locked("Đợt EQA đã LOCKED.")),
        _ => {}
    }

    let merged = CreateResultRequest {
        test_id: current.get("test_id"),
        equipment_id: current.get("equipment_id"),
        sample_code: current.get("sample_code"),
        assessment_type: current.get("assessment_type"),
        peer_tier: current.get("peer_tier"),
        lab_value: req.lab_value.or(current.get("lab_value")),
        peer_mean: req.peer_mean.or(current.get("peer_mean")),
        peer_sd: req.peer_sd.or(current.get("peer_sd")),
        assigned_value: req.assigned_value.or(current.get("assigned_value")),
        u_lab: req.u_lab.or(current.get("u_lab")),
        u_ref: req.u_ref.or(current.get("u_ref")),
        qualitative_expected: qualitative_expected.or(current.get("qualitative_expected")),
        qualitative_reported: qualitative_reported.or(current.get("qualitative_reported")),
        semi_quant_lab: req.semi_quant_lab.or(current.get("semi_quant_lab")),
        semi_quant_peer: req.semi_quant_peer.or(current.get("semi_quant_peer")),
        unit: unit.or(current.get("unit")),
        note: note.or(current.get("note")),
    };
    let metrics = compute(&merged)?;
    if req.semi_quant_lab.is_some() || req.semi_quant_peer.is_some() {
        sqlx::query("UPDATE public.eqa_results SET lab_value=$3,peer_mean=$4,peer_sd=$5,z_score=$6,sdi=$7,bias_pct=$8,en_score=$9,verdict=$10,is_assessable=$11,assigned_value=$12,u_lab=$13,u_ref=$14,qualitative_expected=$15,qualitative_reported=$16,semi_quant_lab=$17,semi_quant_peer=$18,unit=$19,note=$20,updated_at=now() WHERE tenant_id=$1 AND id=$2")
            .bind(tx.tenant_id()).bind(id).bind(merged.lab_value).bind(merged.peer_mean).bind(merged.peer_sd)
            .bind(metrics.z_score).bind(metrics.sdi).bind(metrics.bias_pct).bind(metrics.en_score)
            .bind(&metrics.verdict).bind(metrics.is_assessable).bind(merged.assigned_value).bind(merged.u_lab)
            .bind(merged.u_ref).bind(merged.qualitative_expected).bind(merged.qualitative_reported)
            .bind(merged.semi_quant_lab).bind(merged.semi_quant_peer).bind(merged.unit).bind(merged.note)
            .execute(tx.tx_mut().as_mut()).await.map_err(|e| map_db(e, "update result"))?;
    } else {
        sqlx::query("UPDATE public.eqa_results SET lab_value=$3,peer_mean=$4,peer_sd=$5,z_score=$6,sdi=$7,bias_pct=$8,en_score=$9,verdict=$10,is_assessable=$11,assigned_value=$12,u_lab=$13,u_ref=$14,qualitative_expected=$15,qualitative_reported=$16,unit=$17,note=$18,updated_at=now() WHERE tenant_id=$1 AND id=$2")
            .bind(tx.tenant_id()).bind(id).bind(merged.lab_value).bind(merged.peer_mean).bind(merged.peer_sd)
            .bind(metrics.z_score).bind(metrics.sdi).bind(metrics.bias_pct).bind(metrics.en_score)
            .bind(&metrics.verdict).bind(metrics.is_assessable).bind(merged.assigned_value).bind(merged.u_lab)
            .bind(merged.u_ref).bind(merged.qualitative_expected).bind(merged.qualitative_reported)
            .bind(merged.unit).bind(merged.note)
            .execute(tx.tx_mut().as_mut()).await.map_err(|e| map_db(e, "update result"))?;
    }
    let out = read_result(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}
