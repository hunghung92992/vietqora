#![forbid(unsafe_code)]

//! Evidence PATCH route (edit, bidirectional ACTIVE<->SUPERSEDED toggle, soft ARCHIVED).

use axum::extract::{Path, State};
use axum::http::HeaderMap;
use axum::routing::patch;
use axum::{Extension, Json, Router};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::state::AppState;

use super::evidence::{HivEvidenceDto, clean_related, map_evidence};
use super::support::{audit, begin_hiv_tx, db_error, edit_drawer_gate, ensure_zero_pii};

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/api/v1/hiv-dossier/evidence/{id}", patch(patch_evidence))
}

#[derive(Debug, Deserialize)]
struct PatchEvidenceReq {
    file_name_snapshot: Option<String>,
    description: Option<String>,
    evidence_scope: Option<String>,
    valid_from_year: Option<i32>,
    valid_to_year: Option<Option<i32>>,
    related_item_codes: Option<Vec<String>>,
    status: Option<String>,
    live_link_json: Option<Value>,
}

async fn patch_evidence(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<PatchEvidenceReq>,
) -> Result<ApiResponse<HivEvidenceDto>, ApiError> {
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let existing = sqlx::query(
        "SELECT id, drawer_no, item_code, related_item_codes, evidence_scope, valid_from_year, \
                valid_to_year, status, source_kind, evidence_file_id, live_link_json, \
                file_name_snapshot, description, sha256, created_at \
           FROM public.hiv_evidence_items WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load hiv_evidence for patch"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ minh chứng HIV."))?;
    let cur = map_evidence(&existing)?;
    edit_drawer_gate(&ctx, cur.drawer_no)?;

    let title = req
        .file_name_snapshot
        .map(|s| s.trim().to_owned())
        .unwrap_or(cur.file_name_snapshot);
    let desc = req
        .description
        .map(|s| s.trim().to_owned())
        .unwrap_or(cur.description);
    let scope = req.evidence_scope.unwrap_or(cur.evidence_scope);
    let status = req.status.unwrap_or(cur.status);
    let v_from = req.valid_from_year.unwrap_or(cur.valid_from_year);
    let v_to = req.valid_to_year.unwrap_or(cur.valid_to_year);
    if !matches!(scope.as_str(), "MULTI_YEAR" | "ANNUAL")
        || !matches!(status.as_str(), "ACTIVE" | "SUPERSEDED" | "ARCHIVED")
        || !(2020..=2100).contains(&v_from)
        || v_to.is_some_and(|y| y < v_from || y > 2100)
    {
        return Err(ApiError::validation(
            "Tham số cập nhật minh chứng HIV không hợp lệ.",
        ));
    }
    let related = match req.related_item_codes {
        Some(list) => clean_related(&cur.item_code, list)?,
        None => cur.related_item_codes,
    };
    let link_val = req.live_link_json.unwrap_or(cur.live_link_json);
    ensure_zero_pii(&title, "file_name_snapshot")?;
    ensure_zero_pii(&desc, "description")?;
    ensure_zero_pii(&link_val.to_string(), "live_link_json")?;

    let updated = sqlx::query(
        "UPDATE public.hiv_evidence_items \
         SET file_name_snapshot=$3, description=$4, evidence_scope=$5, valid_from_year=$6, \
             valid_to_year=$7, related_item_codes=$8, status=$9, live_link_json=$10, updated_at=now() \
         WHERE tenant_id=$1 AND id=$2 \
         RETURNING id, drawer_no, item_code, related_item_codes, evidence_scope, valid_from_year, \
                   valid_to_year, status, source_kind, evidence_file_id, live_link_json, \
                   file_name_snapshot, description, sha256, created_at",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(&title)
    .bind(&desc)
    .bind(&scope)
    .bind(v_from)
    .bind(v_to)
    .bind(&related)
    .bind(&status)
    .bind(&link_val)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "update hiv_evidence_item"))?;

    let dto = map_evidence(&updated)?;
    audit(
        &mut tx,
        &headers,
        "UPDATE_HIV_EVIDENCE",
        json!({"id": dto.id, "status": dto.status}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}
