#![forbid(unsafe_code)]

use super::dto::CreateResultRequest;
use super::results::{compute, ensure_finite, read_result};
use super::{
    ResultDto, VOID, ensure_eqa_enabled, ensure_write_role, map_constraint, map_db, validate_text,
};
use crate::auth::require_write;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/eqa/rounds/{round_id}/results",
        axum::routing::post(create),
    )
}

const INSERT_SQL: &str = "INSERT INTO public.eqa_results(id,tenant_id,round_id,test_id,equipment_id,sample_code,assessment_type,peer_tier,lab_value,peer_mean,peer_sd,z_score,sdi,bias_pct,en_score,verdict,is_assessable,assigned_value,u_lab,u_ref,qualitative_expected,qualitative_reported,unit,note) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24)";
const INSERT_SQL_SEMI_QUANT: &str = "INSERT INTO public.eqa_results(id,tenant_id,round_id,test_id,equipment_id,sample_code,assessment_type,peer_tier,lab_value,peer_mean,peer_sd,z_score,sdi,bias_pct,en_score,verdict,is_assessable,assigned_value,u_lab,u_ref,qualitative_expected,qualitative_reported,semi_quant_lab,semi_quant_peer,unit,note) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25,$26)";

async fn ensure_tenant_references(
    tx: &mut TenantTx<'_>,
    test_id: Uuid,
    equipment_id: Option<Uuid>,
) -> Result<(), ApiError> {
    let tenant_id = tx.tenant_id();
    let test_exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM public.test_catalogs WHERE tenant_id=$1 AND id=$2)",
    )
    .bind(tenant_id)
    .bind(test_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "check test tenant"))?;
    if !test_exists {
        return Err(ApiError::not_found(
            "Không tìm thấy chỉ tiêu EQA trong phòng xét nghiệm.",
        ));
    }
    if let Some(equipment_id) = equipment_id {
        let equipment_exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.equipment WHERE tenant_id=$1 AND id=$2)",
        )
        .bind(tenant_id)
        .bind(equipment_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "check equipment tenant"))?;
        if !equipment_exists {
            return Err(ApiError::not_found(
                "Không tìm thấy thiết bị EQA trong phòng xét nghiệm.",
            ));
        }
    }
    Ok(())
}

async fn create(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(round_id): Path<Uuid>,
    Json(req): Json<CreateResultRequest>,
) -> Result<(StatusCode, ApiResponse<ResultDto>), ApiError> {
    ensure_write_role(&ctx)?;
    require_write(&ctx)?;
    let sample = validate_text(&req.sample_code, "sample_code", 64)?;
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
    let metrics = compute(&req)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    ensure_tenant_references(&mut tx, req.test_id, req.equipment_id).await?;
    let phase: Option<String> = sqlx::query_scalar(
        "SELECT phase FROM public.eqa_rounds WHERE tenant_id=$1 AND id=$2 FOR SHARE",
    )
    .bind(tx.tenant_id())
    .bind(round_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "check round"))?;
    match phase.as_deref() {
        None => return Err(ApiError::not_found("Không tìm thấy đợt EQA.")),
        Some(VOID) => return Err(ApiError::conflict("Đợt EQA đã VOID.")),
        Some("LOCKED") => return Err(ApiError::record_locked("Đợt EQA đã LOCKED.")),
        _ => {}
    }
    let id = Uuid::new_v4();
    let insert_sql = if req.semi_quant_lab.is_some() || req.semi_quant_peer.is_some() {
        INSERT_SQL_SEMI_QUANT
    } else {
        INSERT_SQL
    };
    let result = if req.semi_quant_lab.is_some() || req.semi_quant_peer.is_some() {
        sqlx::query(insert_sql)
            .bind(id)
            .bind(tx.tenant_id())
            .bind(round_id)
            .bind(req.test_id)
            .bind(req.equipment_id)
            .bind(&sample)
            .bind(&req.assessment_type)
            .bind(&req.peer_tier)
            .bind(req.lab_value)
            .bind(req.peer_mean)
            .bind(req.peer_sd)
            .bind(metrics.z_score)
            .bind(metrics.sdi)
            .bind(metrics.bias_pct)
            .bind(metrics.en_score)
            .bind(&metrics.verdict)
            .bind(metrics.is_assessable)
            .bind(req.assigned_value)
            .bind(req.u_lab)
            .bind(req.u_ref)
            .bind(qualitative_expected.as_deref())
            .bind(qualitative_reported.as_deref())
            .bind(req.semi_quant_lab)
            .bind(req.semi_quant_peer)
            .bind(unit.as_deref())
            .bind(note.as_deref())
            .execute(tx.tx_mut().as_mut())
            .await
    } else {
        sqlx::query(insert_sql)
            .bind(id)
            .bind(tx.tenant_id())
            .bind(round_id)
            .bind(req.test_id)
            .bind(req.equipment_id)
            .bind(&sample)
            .bind(&req.assessment_type)
            .bind(&req.peer_tier)
            .bind(req.lab_value)
            .bind(req.peer_mean)
            .bind(req.peer_sd)
            .bind(metrics.z_score)
            .bind(metrics.sdi)
            .bind(metrics.bias_pct)
            .bind(metrics.en_score)
            .bind(&metrics.verdict)
            .bind(metrics.is_assessable)
            .bind(req.assigned_value)
            .bind(req.u_lab)
            .bind(req.u_ref)
            .bind(qualitative_expected.as_deref())
            .bind(qualitative_reported.as_deref())
            .bind(unit.as_deref())
            .bind(note.as_deref())
            .execute(tx.tx_mut().as_mut())
            .await
    };
    result.map_err(|e| {
        if e.to_string().contains("duplicate") {
            ApiError::conflict("Kết quả EQA trùng sample/test/peer tier.")
        } else {
            map_constraint(e, "create result")
        }
    })?;
    let out = read_result(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(out)))
}
