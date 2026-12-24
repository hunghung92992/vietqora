#![forbid(unsafe_code)]

//! Cabinet read, auto-init, and 32-item evaluation routes for `/api/v1/hiv-dossier/*`.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::{get, patch};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};
use vietqora_reports::HIV_TEMPLATES;

use crate::state::AppState;

use super::catalog::{HIV_CHECKLIST_ITEMS, HIV_DRAWERS, find_item};
use super::support::{audit, begin_hiv_tx, db_error, edit_drawer_gate, ensure_zero_pii};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/hiv-dossier/cabinets/{year}", get(get_cabinet))
        .route(
            "/api/v1/hiv-dossier/cabinets/{year}/evaluations/{item_code}",
            patch(patch_evaluation),
        )
}

#[derive(Debug, Serialize)]
pub(crate) struct HivCabinetDto {
    pub id: Uuid,
    pub fiscal_year: i32,
    pub status: String,
    pub passed_items: i32,
    pub total_items: i32,
    pub integrity_hash: Option<String>,
    pub locked_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Serialize)]
pub(crate) struct HivEvaluationDto {
    pub drawer_no: i16,
    pub item_code: String,
    pub title: String,
    pub default_scope: String,
    pub template_hint: Option<String>,
    pub status: Option<String>,
    pub comment: String,
    pub evidence_count: i64,
}

#[derive(Debug, Serialize)]
pub(crate) struct HivTemplateItemDto {
    pub code: &'static str,
    pub title: &'static str,
    pub drawer_no: u8,
}

#[derive(Debug, Serialize)]
pub(crate) struct HivCabinetView {
    pub cabinet: HivCabinetDto,
    pub drawers: Vec<Value>,
    pub evaluations: Vec<HivEvaluationDto>,
    pub templates: Vec<HivTemplateItemDto>,
}

pub(crate) fn validate_year(year: i32) -> Result<i32, ApiError> {
    if !(2020..=2100).contains(&year) {
        return Err(ApiError::validation("Năm tủ hồ sơ phải từ 2020 đến 2100."));
    }
    Ok(year)
}

pub(crate) fn map_cabinet_row(r: &sqlx::postgres::PgRow) -> Result<HivCabinetDto, ApiError> {
    Ok(HivCabinetDto {
        id: r.try_get("id").map_err(|_| ApiError::internal())?,
        fiscal_year: r.try_get("fiscal_year").map_err(|_| ApiError::internal())?,
        status: r.try_get("status").map_err(|_| ApiError::internal())?,
        passed_items: r
            .try_get("passed_items")
            .map_err(|_| ApiError::internal())?,
        total_items: r.try_get("total_items").map_err(|_| ApiError::internal())?,
        integrity_hash: r
            .try_get("integrity_hash")
            .map_err(|_| ApiError::internal())?,
        locked_at: r.try_get("locked_at").map_err(|_| ApiError::internal())?,
    })
}

pub(crate) async fn ensure_cabinet_row(
    tx: &mut vietqora_db::TenantTx<'_>,
    year: i32,
    allow_create: bool,
) -> Result<HivCabinetDto, ApiError> {
    let load = "SELECT id, fiscal_year, status, passed_items, total_items, integrity_hash, locked_at \
                FROM public.hiv_cabinets WHERE tenant_id = $1 AND fiscal_year = $2";
    if let Some(row) = sqlx::query(load)
        .bind(tx.tenant_id())
        .bind(year)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "load hiv_cabinet"))?
    {
        return map_cabinet_row(&row);
    }
    if !allow_create {
        return Ok(HivCabinetDto {
            id: Uuid::nil(),
            fiscal_year: year,
            status: "OPEN".to_owned(),
            passed_items: 0,
            total_items: HIV_CHECKLIST_ITEMS.len() as i32,
            integrity_hash: None,
            locked_at: None,
        });
    }
    let row = sqlx::query(
        "INSERT INTO public.hiv_cabinets(tenant_id, fiscal_year, total_items) \
         VALUES($1, $2, $3) ON CONFLICT (tenant_id, fiscal_year) DO UPDATE SET updated_at = now() \
         RETURNING id, fiscal_year, status, passed_items, total_items, integrity_hash, locked_at",
    )
    .bind(tx.tenant_id())
    .bind(year)
    .bind(HIV_CHECKLIST_ITEMS.len() as i32)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "ensure hiv_cabinet"))?;
    map_cabinet_row(&row)
}

async fn get_cabinet(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<ApiResponse<HivCabinetView>, ApiError> {
    let year = validate_year(year)?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let cabinet = ensure_cabinet_row(&mut tx, year, !ctx.is_viewer()).await?;
    let eval_rows: Vec<(String, Option<String>, String)> = if cabinet.id.is_nil() {
        Vec::new()
    } else {
        sqlx::query_as("SELECT item_code, status, comment FROM public.hiv_evaluations WHERE tenant_id = $1 AND cabinet_id = $2")
            .bind(tx.tenant_id())
            .bind(cabinet.id)
            .fetch_all(tx.tx_mut().as_mut())
            .await
            .map_err(|e| db_error(e, "load hiv_evaluations"))?
    };
    let ev_rows: Vec<(String, Vec<String>)> = sqlx::query_as(
        "SELECT item_code, related_item_codes FROM public.hiv_evidence_items \
         WHERE tenant_id = $1 AND status = 'ACTIVE' AND valid_from_year <= $2 AND (valid_to_year IS NULL OR valid_to_year >= $2)",
    )
    .bind(tx.tenant_id())
    .bind(year)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "count hiv evidence"))?;

    let evaluations: Vec<HivEvaluationDto> = HIV_CHECKLIST_ITEMS
        .iter()
        .map(|def| {
            let found = eval_rows.iter().find(|(code, _, _)| code == def.item_code);
            let ev_count = ev_rows
                .iter()
                .filter(|(c, rel)| c == def.item_code || rel.iter().any(|r| r == def.item_code))
                .count() as i64;
            HivEvaluationDto {
                drawer_no: def.drawer_no,
                item_code: def.item_code.to_owned(),
                title: def.title.to_owned(),
                default_scope: def.default_scope.to_owned(),
                template_hint: def.template_hint.map(str::to_owned),
                status: found.and_then(|(_, st, _)| st.clone()),
                comment: found.map(|(_, _, c)| c.clone()).unwrap_or_default(),
                evidence_count: ev_count,
            }
        })
        .collect();
    let drawers: Vec<Value> = HIV_DRAWERS
        .iter()
        .map(|d| {
            let list: Vec<&HivEvaluationDto> = evaluations
                .iter()
                .filter(|e| e.drawer_no == d.drawer_no)
                .collect();
            let passed = list
                .iter()
                .filter(|e| e.status.as_deref() == Some("D"))
                .count();
            let active_ev: i64 = list.iter().map(|e| e.evidence_count).sum();
            json!({
                "drawer_no": d.drawer_no, "code": d.code, "short_title": d.short_title,
                "title": d.title, "legal_ref": d.legal_ref,
                "total_items": list.len(), "passed_items": passed, "evidence_count": active_ev,
            })
        })
        .collect();
    let templates = HIV_TEMPLATES
        .iter()
        .map(|t| HivTemplateItemDto {
            code: t.code,
            title: t.title,
            drawer_no: t.drawer_no,
        })
        .collect();
    tx.commit().await?;
    Ok(ApiResponse::ok(HivCabinetView {
        cabinet,
        drawers,
        evaluations,
        templates,
    }))
}

#[derive(Debug, Deserialize)]
struct PatchEvalReq {
    status: Option<String>,
    #[serde(default)]
    comment: Option<String>,
}

async fn patch_evaluation(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path((year, item_code)): Path<(i32, String)>,
    headers: HeaderMap,
    Json(req): Json<PatchEvalReq>,
) -> Result<ApiResponse<HivCabinetDto>, ApiError> {
    let year = validate_year(year)?;
    let def = find_item(&item_code)
        .ok_or_else(|| ApiError::validation(format!("Mã mục HIV không hợp lệ: {item_code}")))?;
    edit_drawer_gate(&ctx, def.drawer_no)?;
    if let Some(ref st) = req.status
        && !matches!(st.as_str(), "D" | "K" | "KAD")
    {
        return Err(ApiError::validation(
            "Trạng thái đánh giá phải là D, K hoặc KAD.",
        ));
    }
    let comment = req.comment.unwrap_or_default().trim().to_owned();
    ensure_zero_pii(&comment, "comment")?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let cab = ensure_cabinet_row(&mut tx, year, true).await?;
    if cab.status == "LOCKED" {
        return Err(ApiError::forbidden());
    }
    sqlx::query(
        "INSERT INTO public.hiv_evaluations(tenant_id, cabinet_id, drawer_no, item_code, status, comment, updated_by) \
         VALUES($1, $2, $3, $4, $5, $6, $7) ON CONFLICT (tenant_id, cabinet_id, item_code) \
         DO UPDATE SET status = EXCLUDED.status, comment = EXCLUDED.comment, updated_by = EXCLUDED.updated_by, updated_at = now()",
    )
    .bind(tx.tenant_id())
    .bind(cab.id)
    .bind(def.drawer_no)
    .bind(def.item_code)
    .bind(req.status.as_deref())
    .bind(&comment)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "upsert hiv_evaluation"))?;
    let passed: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM public.hiv_evaluations WHERE tenant_id = $1 AND cabinet_id = $2 AND status = 'D'",
    )
    .bind(tx.tenant_id())
    .bind(cab.id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "count passed hiv_evaluations"))?;
    let updated = sqlx::query(
        "UPDATE public.hiv_cabinets SET passed_items = $3, total_items = $4, updated_at = now() \
         WHERE tenant_id = $1 AND id = $2 \
         RETURNING id, fiscal_year, status, passed_items, total_items, integrity_hash, locked_at",
    )
    .bind(tx.tenant_id())
    .bind(cab.id)
    .bind(passed as i32)
    .bind(HIV_CHECKLIST_ITEMS.len() as i32)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "update hiv_cabinet totals"))?;
    let dto = map_cabinet_row(&updated)?;
    audit(
        &mut tx,
        &headers,
        "UPDATE_HIV_EVALUATION",
        json!({"year": year, "item_code": def.item_code, "status": req.status}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}
