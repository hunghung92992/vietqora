//! Tính toán xem trước (`POST /api/v1/validation/studies/compute`) & helper dùng chung cho `studies`.

use axum::extract::State;
use axum::routing::post;
use axum::{Extension, Json, Router};
use serde_json::Value;
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_calc_engine::ENGINE_VERSION;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::state::AppState;

use super::dto::{ComputeStudyRequest, ComputeStudyResponse, StudyDto};
use super::{
    PROTOCOL_REGISTRY, STATUS_APPROVED, STATUS_LOCKED, STATUS_REJECTED, ensure_validation_enabled,
    ensure_validation_zero_pii_json, ensure_write, map_db,
};

pub(super) const MAX_INPUT_PAYLOAD_BYTES: usize = 512 * 1024;
pub(super) const MAX_CROSS_LINKS_BYTES: usize = 32 * 1024;

pub(super) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/validation/studies/compute",
        post(compute_stateless),
    )
}

pub(super) fn ensure_json_object(
    val: &Value,
    label: &str,
    max_bytes: usize,
) -> Result<(), ApiError> {
    if !val.is_object() {
        return Err(ApiError::validation(format!(
            "{label} phải là đối tượng JSON."
        )));
    }
    let serialized = serde_json::to_vec(val)
        .map_err(|_| ApiError::validation(format!("{label} không thể tuần tự hóa JSON.")))?;
    if serialized.len() > max_bytes {
        return Err(ApiError::validation(format!(
            "{label} vượt quá giới hạn dung lượng cho phép ({} KB).",
            max_bytes / 1024
        )));
    }
    ensure_validation_zero_pii_json(val)
}

pub(super) fn run_protocol_compute(
    protocol_code: &str,
    input_payload: &Value,
) -> Result<(String, String, Option<String>, Value), ApiError> {
    let proto = PROTOCOL_REGISTRY.get(protocol_code).ok_or_else(|| {
        ApiError::validation(format!(
            "Chuẩn xác nhận `{protocol_code}` chưa được đăng ký trong ProtocolRegistry."
        ))
    })?;
    let meta = proto.metadata();
    let result = proto.compute(input_payload).map_err(|e| {
        ApiError::validation(format!(
            "Tính toán chuẩn {} thất bại [{}]: {e}",
            meta.code,
            e.code()
        ))
    })?;
    let verdict = result
        .get("verdict")
        .and_then(Value::as_str)
        .map(str::to_owned);
    Ok((
        meta.code.to_owned(),
        meta.version.to_owned(),
        verdict,
        result,
    ))
}

pub(super) fn map_study_row(row: &PgRow) -> StudyDto {
    StudyDto {
        id: row.get("id"),
        dossier_id: row.get("dossier_id"),
        protocol_code: row.get("protocol_code"),
        protocol_version: row.get("protocol_version"),
        engine_version: row.get("engine_version"),
        display_order: row.get("display_order"),
        is_sample_data: row.get("is_sample_data"),
        input_payload: row.get("input_payload"),
        result_payload: row.get("result_payload"),
        cross_links_json: row.get("cross_links_json"),
        verdict: row.get("verdict"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    }
}

pub(super) async fn ensure_parent_editable(
    tx: &mut TenantTx<'_>,
    dossier_id: Uuid,
    exclusive_for_upsert: bool,
) -> Result<(), ApiError> {
    let sql = if exclusive_for_upsert {
        "SELECT status FROM public.validation_dossiers WHERE tenant_id = $1 AND id = $2 FOR NO KEY UPDATE"
    } else {
        "SELECT status FROM public.validation_dossiers WHERE tenant_id = $1 AND id = $2 FOR SHARE"
    };
    let status: Option<String> = sqlx::query_scalar(sql)
        .bind(tx.tenant_id())
        .bind(dossier_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "lock parent dossier for study"))?;

    match status.as_deref() {
        None => Err(ApiError::not_found(
            "Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm.",
        )),
        Some(STATUS_APPROVED | STATUS_LOCKED | STATUS_REJECTED) => Err(ApiError::record_locked(
            "Hồ sơ XNGTSD đã phê duyệt, từ chối hoặc khóa bất biến; không thể sửa nghiên cứu.",
        )),
        Some(_) => Ok(()),
    }
}

/// `POST /api/v1/validation/studies/compute` — Tính toán xem trước (stateless, không ghi DB).
async fn compute_stateless(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<ComputeStudyRequest>,
) -> Result<ApiResponse<ComputeStudyResponse>, ApiError> {
    ensure_write(&ctx)?;
    ensure_json_object(&req.input_payload, "input_payload", MAX_INPUT_PAYLOAD_BYTES)?;

    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    tx.commit().await?;

    let (code, version, verdict, result_payload) =
        run_protocol_compute(&req.protocol_code, &req.input_payload)?;

    Ok(ApiResponse::ok(ComputeStudyResponse {
        protocol_code: code,
        protocol_version: version,
        engine_version: ENGINE_VERSION,
        verdict,
        result_payload,
    }))
}
