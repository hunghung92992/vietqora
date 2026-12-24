#![forbid(unsafe_code)]

//! Strategy III SP1/SP2/SP3 panel routes for `/api/v1/hiv-dossier/strategy-panels`.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::{get, patch};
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
    Router::new()
        .route(
            "/api/v1/hiv-dossier/strategy-panels",
            get(list_strategy_panels).post(create_strategy_panel),
        )
        .route(
            "/api/v1/hiv-dossier/strategy-panels/{id}",
            patch(patch_strategy_panel),
        )
}

#[derive(Debug, Serialize)]
pub(crate) struct HivStrategyPanelDto {
    pub id: Uuid,
    pub panel_code: String,
    pub effective_from: NaiveDate,
    pub effective_to: Option<NaiveDate>,
    pub status: String,
    pub sp1_name: String,
    pub sp1_principle: String,
    pub sp1_reg_no: String,
    pub sp2_name: String,
    pub sp2_principle: String,
    pub sp2_reg_no: String,
    pub sp3_name: String,
    pub sp3_principle: String,
    pub sp3_reg_no: String,
    pub algorithm_note: String,
}

fn map_panel(r: &sqlx::postgres::PgRow) -> Result<HivStrategyPanelDto, ApiError> {
    Ok(HivStrategyPanelDto {
        id: r.try_get("id").map_err(|_| ApiError::internal())?,
        panel_code: r.try_get("panel_code").map_err(|_| ApiError::internal())?,
        effective_from: r
            .try_get("effective_from")
            .map_err(|_| ApiError::internal())?,
        effective_to: r
            .try_get("effective_to")
            .map_err(|_| ApiError::internal())?,
        status: r.try_get("status").map_err(|_| ApiError::internal())?,
        sp1_name: r.try_get("sp1_name").map_err(|_| ApiError::internal())?,
        sp1_principle: r
            .try_get("sp1_principle")
            .map_err(|_| ApiError::internal())?,
        sp1_reg_no: r.try_get("sp1_reg_no").map_err(|_| ApiError::internal())?,
        sp2_name: r.try_get("sp2_name").map_err(|_| ApiError::internal())?,
        sp2_principle: r
            .try_get("sp2_principle")
            .map_err(|_| ApiError::internal())?,
        sp2_reg_no: r.try_get("sp2_reg_no").map_err(|_| ApiError::internal())?,
        sp3_name: r.try_get("sp3_name").map_err(|_| ApiError::internal())?,
        sp3_principle: r
            .try_get("sp3_principle")
            .map_err(|_| ApiError::internal())?,
        sp3_reg_no: r.try_get("sp3_reg_no").map_err(|_| ApiError::internal())?,
        algorithm_note: r
            .try_get("algorithm_note")
            .map_err(|_| ApiError::internal())?,
    })
}

async fn list_strategy_panels(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<HivStrategyPanelDto>>, ApiError> {
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let rows = sqlx::query(
        "SELECT id, panel_code, effective_from, effective_to, status, \
                sp1_name, sp1_principle, sp1_reg_no, sp2_name, sp2_principle, sp2_reg_no, \
                sp3_name, sp3_principle, sp3_reg_no, algorithm_note \
           FROM public.hiv_strategy_panels WHERE tenant_id = $1 \
          ORDER BY status ASC, effective_from DESC",
    )
    .bind(tx.tenant_id())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "list hiv_strategy_panels"))?;
    let mut out = Vec::with_capacity(rows.len());
    for r in &rows {
        out.push(map_panel(r)?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

#[derive(Debug, Deserialize)]
struct CreatePanelReq {
    panel_code: String,
    effective_from: NaiveDate,
    effective_to: Option<NaiveDate>,
    sp1_name: String,
    sp1_principle: String,
    #[serde(default)]
    sp1_reg_no: String,
    sp2_name: String,
    sp2_principle: String,
    #[serde(default)]
    sp2_reg_no: String,
    sp3_name: String,
    sp3_principle: String,
    #[serde(default)]
    sp3_reg_no: String,
    #[serde(default)]
    algorithm_note: String,
}

async fn create_strategy_panel(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreatePanelReq>,
) -> Result<ApiResponse<HivStrategyPanelDto>, ApiError> {
    edit_drawer_gate(&ctx, 4)?;
    let code = req.panel_code.trim();
    if code.is_empty()
        || req.sp1_name.trim().is_empty()
        || req.sp2_name.trim().is_empty()
        || req.sp3_name.trim().is_empty()
    {
        return Err(ApiError::validation(
            "Cần nhập mã phác đồ và đủ 3 sinh phẩm SP1, SP2, SP3.",
        ));
    }
    ensure_zero_pii(code, "panel_code")?;
    ensure_zero_pii(&req.algorithm_note, "algorithm_note")?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let row = sqlx::query(
        "INSERT INTO public.hiv_strategy_panels( \
            tenant_id, panel_code, effective_from, effective_to, sp1_name, sp1_principle, sp1_reg_no, \
            sp2_name, sp2_principle, sp2_reg_no, sp3_name, sp3_principle, sp3_reg_no, algorithm_note, created_by \
         ) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15) \
         RETURNING id, panel_code, effective_from, effective_to, status, \
                   sp1_name, sp1_principle, sp1_reg_no, sp2_name, sp2_principle, sp2_reg_no, \
                   sp3_name, sp3_principle, sp3_reg_no, algorithm_note",
    )
    .bind(tx.tenant_id())
    .bind(code)
    .bind(req.effective_from)
    .bind(req.effective_to)
    .bind(req.sp1_name.trim())
    .bind(req.sp1_principle.trim())
    .bind(req.sp1_reg_no.trim())
    .bind(req.sp2_name.trim())
    .bind(req.sp2_principle.trim())
    .bind(req.sp2_reg_no.trim())
    .bind(req.sp3_name.trim())
    .bind(req.sp3_principle.trim())
    .bind(req.sp3_reg_no.trim())
    .bind(req.algorithm_note.trim())
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "insert hiv_strategy_panel"))?;
    let dto = map_panel(&row)?;
    audit(
        &mut tx,
        &headers,
        "CREATE_HIV_STRATEGY_PANEL",
        json!({"id": dto.id, "panel_code": dto.panel_code}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}

#[derive(Debug, Deserialize)]
struct PatchPanelReq {
    status: Option<String>,
    effective_to: Option<NaiveDate>,
    algorithm_note: Option<String>,
}

async fn patch_strategy_panel(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PatchPanelReq>,
) -> Result<ApiResponse<HivStrategyPanelDto>, ApiError> {
    edit_drawer_gate(&ctx, 4)?;
    if let Some(ref st) = req.status
        && !matches!(st.as_str(), "ACTIVE" | "RETIRED")
    {
        return Err(ApiError::validation(
            "Trạng thái phác đồ phải là ACTIVE hoặc RETIRED.",
        ));
    }
    if let Some(ref note) = req.algorithm_note {
        ensure_zero_pii(note, "algorithm_note")?;
    }
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let row = sqlx::query(
        "UPDATE public.hiv_strategy_panels \
         SET status = COALESCE($3, status), effective_to = COALESCE($4, effective_to), \
             algorithm_note = COALESCE($5, algorithm_note), updated_at = now() \
         WHERE tenant_id = $1 AND id = $2 \
         RETURNING id, panel_code, effective_from, effective_to, status, \
                   sp1_name, sp1_principle, sp1_reg_no, sp2_name, sp2_principle, sp2_reg_no, \
                   sp3_name, sp3_principle, sp3_reg_no, algorithm_note",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(req.status.as_deref())
    .bind(req.effective_to)
    .bind(req.algorithm_note.as_deref().map(str::trim))
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "patch hiv_strategy_panel"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy phác đồ Chiến lược III."))?;
    let dto = map_panel(&row)?;
    audit(
        &mut tx,
        &headers,
        "UPDATE_HIV_STRATEGY_PANEL",
        json!({"id": dto.id, "status": dto.status}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}
