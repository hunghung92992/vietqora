#![forbid(unsafe_code)]

//! Zero-PII anonymous specimen & IQC C/T logs for `/api/v1/hiv-dossier/specimen-logs`.

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Extension, Json, Router};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::state::AppState;

use super::support::{audit, begin_hiv_tx, db_error, edit_drawer_gate, ensure_zero_pii};

pub(crate) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/hiv-dossier/specimen-logs",
        get(list_specimen_logs).post(create_specimen_log),
    )
}

#[derive(Debug, Deserialize)]
struct LogQuery {
    log_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct HivSpecimenLogDto {
    pub id: Uuid,
    pub log_type: String,
    pub log_date: NaiveDate,
    pub anonymous_code: String,
    pub reagent_or_unit: String,
    pub result_summary: String,
    pub note: String,
}

fn map_log(r: &sqlx::postgres::PgRow) -> Result<HivSpecimenLogDto, ApiError> {
    Ok(HivSpecimenLogDto {
        id: r.try_get("id").map_err(|_| ApiError::internal())?,
        log_type: r.try_get("log_type").map_err(|_| ApiError::internal())?,
        log_date: r.try_get("log_date").map_err(|_| ApiError::internal())?,
        anonymous_code: r
            .try_get("anonymous_code")
            .map_err(|_| ApiError::internal())?,
        reagent_or_unit: r
            .try_get("reagent_or_unit")
            .map_err(|_| ApiError::internal())?,
        result_summary: r
            .try_get("result_summary")
            .map_err(|_| ApiError::internal())?,
        note: r.try_get("note").map_err(|_| ApiError::internal())?,
    })
}

async fn list_specimen_logs(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<LogQuery>,
) -> Result<ApiResponse<Vec<HivSpecimenLogDto>>, ApiError> {
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let rows = sqlx::query(
        "SELECT id, log_type, log_date, anonymous_code, reagent_or_unit, result_summary, note \
           FROM public.hiv_specimen_logs \
          WHERE tenant_id = $1 AND ($2::text IS NULL OR log_type = $2) \
          ORDER BY log_date DESC, created_at DESC LIMIT 200",
    )
    .bind(tx.tenant_id())
    .bind(q.log_type.as_deref().filter(|s| !s.is_empty()))
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "list hiv_specimen_logs"))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in &rows {
        out.push(map_log(r)?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

#[derive(Debug, Deserialize)]
struct CreateLogReq {
    log_type: String,
    log_date: Option<NaiveDate>,
    anonymous_code: String,
    #[serde(default)]
    reagent_or_unit: String,
    #[serde(default)]
    result_summary: String,
    #[serde(default)]
    note: String,
}

async fn create_specimen_log(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateLogReq>,
) -> Result<ApiResponse<HivSpecimenLogDto>, ApiError> {
    if !matches!(
        req.log_type.as_str(),
        "SEND_RECEIVE" | "REJECT" | "DISCARD" | "IQC_CT"
    ) {
        return Err(ApiError::validation("Loại nhật ký không hợp lệ."));
    }
    let target_drawer = if req.log_type == "IQC_CT" { 8 } else { 5 };
    edit_drawer_gate(&ctx, target_drawer)?;
    let code = req.anonymous_code.trim();
    if code.is_empty() || code.chars().count() > 64 {
        return Err(ApiError::validation(
            "Mã mẫu / mã phiên ẩn danh không hợp lệ.",
        ));
    }
    ensure_zero_pii(code, "anonymous_code")?;
    ensure_zero_pii(&req.reagent_or_unit, "reagent_or_unit")?;
    ensure_zero_pii(&req.result_summary, "result_summary")?;
    ensure_zero_pii(&req.note, "note")?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let row = sqlx::query(
        "INSERT INTO public.hiv_specimen_logs( \
            tenant_id, log_type, log_date, anonymous_code, reagent_or_unit, result_summary, note, created_by \
         ) VALUES($1,$2,COALESCE($3, current_date),$4,$5,$6,$7,$8) \
         RETURNING id, log_type, log_date, anonymous_code, reagent_or_unit, result_summary, note",
    )
    .bind(tx.tenant_id())
    .bind(&req.log_type)
    .bind(req.log_date)
    .bind(code)
    .bind(req.reagent_or_unit.trim())
    .bind(req.result_summary.trim())
    .bind(req.note.trim())
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "insert hiv_specimen_log"))?;
    let dto = map_log(&row)?;
    audit(
        &mut tx,
        &headers,
        "CREATE_HIV_SPECIMEN_LOG",
        json!({"id": dto.id, "log_type": dto.log_type}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}
