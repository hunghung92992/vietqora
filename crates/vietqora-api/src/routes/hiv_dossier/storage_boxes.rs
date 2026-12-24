#![forbid(unsafe_code)]

//! HIVBM005 -20°C storage box grid (7x10) routes for `/api/v1/hiv-dossier/storage-boxes`.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::{get, patch};
use axum::{Extension, Json, Router};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::state::AppState;

use super::support::{audit, begin_hiv_tx, db_error, edit_drawer_gate, ensure_zero_pii};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/hiv-dossier/storage-boxes",
            get(list_storage_boxes).post(create_storage_box),
        )
        .route(
            "/api/v1/hiv-dossier/storage-boxes/{id}",
            patch(patch_storage_box),
        )
}

#[derive(Debug, Serialize)]
pub(crate) struct HivStorageBoxDto {
    pub id: Uuid,
    pub freezer_code: String,
    pub rack_code: String,
    pub box_code: String,
    pub temperature_c: String,
    pub rows_count: i16,
    pub cols_count: i16,
    pub started_date: NaiveDate,
    pub ended_date: Option<NaiveDate>,
    pub status: String,
    pub slots_json: Value,
}

fn map_box(r: &sqlx::postgres::PgRow) -> Result<HivStorageBoxDto, ApiError> {
    Ok(HivStorageBoxDto {
        id: r.try_get("id").map_err(|_| ApiError::internal())?,
        freezer_code: r
            .try_get("freezer_code")
            .map_err(|_| ApiError::internal())?,
        rack_code: r.try_get("rack_code").map_err(|_| ApiError::internal())?,
        box_code: r.try_get("box_code").map_err(|_| ApiError::internal())?,
        temperature_c: r
            .try_get("temperature_c")
            .map_err(|_| ApiError::internal())?,
        rows_count: r.try_get("rows_count").map_err(|_| ApiError::internal())?,
        cols_count: r.try_get("cols_count").map_err(|_| ApiError::internal())?,
        started_date: r
            .try_get("started_date")
            .map_err(|_| ApiError::internal())?,
        ended_date: r.try_get("ended_date").map_err(|_| ApiError::internal())?,
        status: r.try_get("status").map_err(|_| ApiError::internal())?,
        slots_json: r.try_get("slots_json").map_err(|_| ApiError::internal())?,
    })
}

async fn list_storage_boxes(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<HivStorageBoxDto>>, ApiError> {
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let rows = sqlx::query(
        "SELECT id, freezer_code, rack_code, box_code, temperature_c::text AS temperature_c, \
                rows_count, cols_count, started_date, ended_date, status, slots_json \
           FROM public.hiv_storage_boxes WHERE tenant_id = $1 \
          ORDER BY status ASC, started_date DESC LIMIT 100",
    )
    .bind(tx.tenant_id())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "list hiv_storage_boxes"))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in &rows {
        out.push(map_box(r)?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

#[derive(Debug, Deserialize)]
struct CreateBoxReq {
    freezer_code: String,
    #[serde(default)]
    rack_code: String,
    box_code: String,
    #[serde(default = "default_temp")]
    temperature_c: f64,
    #[serde(default = "default_rows")]
    rows_count: i16,
    #[serde(default = "default_cols")]
    cols_count: i16,
    #[serde(default)]
    slots_json: Value,
}
fn default_temp() -> f64 {
    -20.0
}
fn default_rows() -> i16 {
    7
}
fn default_cols() -> i16 {
    10
}

async fn create_storage_box(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateBoxReq>,
) -> Result<ApiResponse<HivStorageBoxDto>, ApiError> {
    edit_drawer_gate(&ctx, 5)?;
    if req.freezer_code.trim().is_empty() || req.box_code.trim().is_empty() {
        return Err(ApiError::validation(
            "Cần nhập mã tủ lạnh và số hộp lưu mẫu.",
        ));
    }
    if !req.temperature_c.is_finite() || !(-90.0..=25.0).contains(&req.temperature_c) {
        return Err(ApiError::validation(
            "Nhiệt độ lưu mẫu không hợp lệ (-90°C đến 25°C).",
        ));
    }
    if !(1..=12).contains(&req.rows_count) || !(1..=12).contains(&req.cols_count) {
        return Err(ApiError::validation(
            "Kích thước lưới hộp phải từ 1x1 đến 12x12.",
        ));
    }
    let slots = if req.slots_json.is_array() {
        req.slots_json
    } else {
        json!([])
    };
    ensure_zero_pii(&slots.to_string(), "slots_json")?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let row = sqlx::query(
        "INSERT INTO public.hiv_storage_boxes( \
            tenant_id, freezer_code, rack_code, box_code, temperature_c, rows_count, cols_count, slots_json, created_by \
         ) VALUES($1,$2,$3,$4,$5::numeric,$6,$7,$8,$9) \
         RETURNING id, freezer_code, rack_code, box_code, temperature_c::text AS temperature_c, \
                   rows_count, cols_count, started_date, ended_date, status, slots_json",
    )
    .bind(tx.tenant_id())
    .bind(req.freezer_code.trim())
    .bind(req.rack_code.trim())
    .bind(req.box_code.trim())
    .bind(format!("{:.1}", req.temperature_c))
    .bind(req.rows_count)
    .bind(req.cols_count)
    .bind(&slots)
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "insert hiv_storage_box"))?;
    let dto = map_box(&row)?;
    audit(
        &mut tx,
        &headers,
        "CREATE_HIV_STORAGE_BOX",
        json!({"id": dto.id, "box_code": dto.box_code}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}

#[derive(Debug, Deserialize)]
struct PatchBoxReq {
    status: Option<String>,
    slots_json: Option<Value>,
}

async fn patch_storage_box(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PatchBoxReq>,
) -> Result<ApiResponse<HivStorageBoxDto>, ApiError> {
    edit_drawer_gate(&ctx, 5)?;
    if let Some(ref st) = req.status
        && !matches!(st.as_str(), "ACTIVE" | "FULL" | "ARCHIVED")
    {
        return Err(ApiError::validation(
            "Trạng thái hộp phải là ACTIVE, FULL hoặc ARCHIVED.",
        ));
    }
    if let Some(ref slots) = req.slots_json {
        if !slots.is_array() {
            return Err(ApiError::validation("slots_json phải là mảng JSON."));
        }
        ensure_zero_pii(&slots.to_string(), "slots_json")?;
    }
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let row = sqlx::query(
        "UPDATE public.hiv_storage_boxes \
         SET status = COALESCE($3, status), slots_json = COALESCE($4, slots_json), updated_at = now() \
         WHERE tenant_id = $1 AND id = $2 \
         RETURNING id, freezer_code, rack_code, box_code, temperature_c::text AS temperature_c, \
                   rows_count, cols_count, started_date, ended_date, status, slots_json",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(req.status.as_deref())
    .bind(req.slots_json.as_ref())
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "patch hiv_storage_box"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy hộp lưu mẫu -20°C."))?;
    let dto = map_box(&row)?;
    audit(
        &mut tx,
        &headers,
        "UPDATE_HIV_STORAGE_BOX",
        json!({"id": dto.id, "box_code": dto.box_code}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}
