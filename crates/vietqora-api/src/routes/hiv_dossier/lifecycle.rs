#![forbid(unsafe_code)]

//! Multi-year inheritance (0 S3 duplication), SHA-256 immutable lock, verify, and reopen routes.

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, PermissionFlag, TenantContext};

use crate::state::AppState;

use super::cabinet::{HivCabinetDto, ensure_cabinet_row, map_cabinet_row, validate_year};
use super::catalog::HIV_CHECKLIST_ITEMS;
use super::support::{
    audit, begin_hiv_tx, db_error, edit_any_drawer_gate, ensure_zero_pii, lock_cabinet_gate,
};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/hiv-dossier/cabinets/{year}/inherit-multi-year",
            post(inherit_multi_year),
        )
        .route(
            "/api/v1/hiv-dossier/cabinets/{year}/lock",
            post(lock_cabinet),
        )
        .route(
            "/api/v1/hiv-dossier/cabinets/{year}/reopen",
            post(reopen_cabinet),
        )
        .route(
            "/api/v1/hiv-dossier/cabinets/{year}/verify",
            get(verify_cabinet),
        )
}

async fn inherit_multi_year(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
    headers: HeaderMap,
) -> Result<ApiResponse<Value>, ApiError> {
    edit_any_drawer_gate(&ctx)?;
    let year = validate_year(year)?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let cab = ensure_cabinet_row(&mut tx, year, true).await?;
    let inherited: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM public.hiv_evidence_items \
         WHERE tenant_id = $1 AND evidence_scope = 'MULTI_YEAR' AND status = 'ACTIVE' \
           AND valid_from_year <= $2 AND (valid_to_year IS NULL OR valid_to_year >= $2)",
    )
    .bind(tx.tenant_id())
    .bind(year)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "count inherited multi-year hiv evidence"))?;
    let annual_missing = HIV_CHECKLIST_ITEMS
        .iter()
        .filter(|i| i.default_scope == "ANNUAL")
        .count();
    audit(
        &mut tx,
        &headers,
        "INHERIT_HIV_CABINET",
        json!({"year": year, "cabinet_id": cab.id, "inherited_multi_year": inherited}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({
        "cabinet_id": cab.id,
        "fiscal_year": year,
        "inherited_multi_year": inherited,
        "annual_items_to_refresh": annual_missing,
        "duplicated_s3_objects": 0,
    })))
}

async fn compute_cabinet_hash(
    tx: &mut vietqora_db::TenantTx<'_>,
    cabinet_id: Uuid,
    year: i32,
) -> Result<(String, Value), ApiError> {
    let evals: Vec<(String, Option<String>, String)> = sqlx::query_as(
        "SELECT item_code, status, comment FROM public.hiv_evaluations \
         WHERE tenant_id = $1 AND cabinet_id = $2 ORDER BY item_code",
    )
    .bind(tx.tenant_id())
    .bind(cabinet_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "snapshot hiv evals"))?;
    let evs: Vec<(Uuid, String, String, String)> = sqlx::query_as(
        "SELECT id, item_code, file_name_snapshot, sha256 FROM public.hiv_evidence_items \
         WHERE tenant_id = $1 AND status = 'ACTIVE' \
           AND valid_from_year <= $2 AND (valid_to_year IS NULL OR valid_to_year >= $2) \
         ORDER BY item_code, id",
    )
    .bind(tx.tenant_id())
    .bind(year)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "snapshot hiv evidence"))?;
    let snapshot = json!({
        "fiscal_year": year,
        "evaluations": evals.iter().map(|(c, s, m)| json!({"item_code": c, "status": s, "comment": m})).collect::<Vec<_>>(),
        "evidences": evs.iter().map(|(id, c, n, h)| json!({"id": id, "item_code": c, "name": n, "sha256": h})).collect::<Vec<_>>(),
    });
    let canonical = serde_json::to_vec(&snapshot).map_err(|_| ApiError::internal())?;
    let hash = hex::encode(Sha256::digest(&canonical));
    Ok((hash, snapshot))
}

async fn lock_cabinet(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
    headers: HeaderMap,
) -> Result<ApiResponse<HivCabinetDto>, ApiError> {
    lock_cabinet_gate(&ctx)?;
    let year = validate_year(year)?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let cab = ensure_cabinet_row(&mut tx, year, true).await?;
    if cab.status == "LOCKED" {
        return Err(ApiError::conflict(
            "Tủ hồ sơ HIV năm này đã được chốt khóa trước đó.",
        ));
    }
    let (hash, snapshot) = compute_cabinet_hash(&mut tx, cab.id, year).await?;
    let row = sqlx::query(
        "UPDATE public.hiv_cabinets \
         SET status = 'LOCKED', integrity_hash = $3, pinned_evidence_snapshot_json = $4, \
             locked_by = $5, locked_at = now(), updated_at = now() \
         WHERE tenant_id = $1 AND id = $2 \
         RETURNING id, fiscal_year, status, passed_items, total_items, integrity_hash, locked_at",
    )
    .bind(tx.tenant_id())
    .bind(cab.id)
    .bind(&hash)
    .bind(&snapshot)
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "lock hiv_cabinet"))?;
    let dto = map_cabinet_row(&row)?;
    audit(
        &mut tx,
        &headers,
        "LOCK_HIV_CABINET",
        json!({"year": year, "integrity_hash": hash}),
        true,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}

#[derive(Debug, Deserialize)]
struct ReopenReq {
    reason: String,
}

async fn reopen_cabinet(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
    headers: HeaderMap,
    Json(req): Json<ReopenReq>,
) -> Result<ApiResponse<HivCabinetDto>, ApiError> {
    if !ctx.has_flag(PermissionFlag::ReopenLockedPeriod) {
        return Err(ApiError::forbidden());
    }
    let reason = req.reason.trim().to_owned();
    if reason.len() < 6 {
        return Err(ApiError::validation(
            "Vui lòng nhập lý do mở khóa tối thiểu 6 ký tự.",
        ));
    }
    ensure_zero_pii(&reason, "reason")?;
    let year = validate_year(year)?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let cab = ensure_cabinet_row(&mut tx, year, false).await?;
    if cab.id.is_nil() || cab.status != "LOCKED" {
        return Err(ApiError::conflict(
            "Tủ hồ sơ HIV năm này chưa ở trạng thái khóa.",
        ));
    }
    let row = sqlx::query(
        "UPDATE public.hiv_cabinets SET status = 'OPEN', updated_at = now() \
         WHERE tenant_id = $1 AND id = $2 \
         RETURNING id, fiscal_year, status, passed_items, total_items, integrity_hash, locked_at",
    )
    .bind(tx.tenant_id())
    .bind(cab.id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "reopen hiv_cabinet"))?;
    let dto = map_cabinet_row(&row)?;
    audit(
        &mut tx,
        &headers,
        "REOPEN_HIV_CABINET",
        json!({"year": year}),
        true,
        Some(reason),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}

async fn verify_cabinet(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<ApiResponse<Value>, ApiError> {
    let year = validate_year(year)?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let cab = ensure_cabinet_row(&mut tx, year, false).await?;
    if cab.id.is_nil() || cab.integrity_hash.is_none() {
        return Ok(ApiResponse::ok(json!({
            "verified": false,
            "status": cab.status,
            "reason": "Tủ hồ sơ chưa chốt khóa SHA-256.",
        })));
    }
    let snap: Value = sqlx::query_scalar(
        "SELECT pinned_evidence_snapshot_json FROM public.hiv_cabinets \
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tx.tenant_id())
    .bind(cab.id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load hiv snapshot"))?;
    let canonical = serde_json::to_vec(&snap).map_err(|_| ApiError::internal())?;
    let computed = hex::encode(Sha256::digest(&canonical));
    let stored = cab.integrity_hash.unwrap_or_default();
    let matched = stored.len() == computed.len()
        && stored
            .as_bytes()
            .iter()
            .zip(computed.as_bytes())
            .fold(0u8, |acc, (a, b)| acc | (a ^ b))
            == 0;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({
        "verified": matched,
        "stored_hash": stored,
        "computed_hash": computed,
        "status": cab.status,
    })))
}
