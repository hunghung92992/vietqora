#![forbid(unsafe_code)]

//! Evidence list & create routes for `/api/v1/hiv-dossier/evidence`.

use axum::extract::{Query, State};
use axum::http::HeaderMap;
use axum::routing::get;
use axum::{Extension, Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::state::AppState;

use super::catalog::find_item;
use super::support::{audit, begin_hiv_tx, db_error, edit_drawer_gate, ensure_zero_pii};

pub(crate) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/hiv-dossier/evidence",
        get(list_evidence).post(create_evidence),
    )
}

#[derive(Debug, Deserialize)]
struct ListEvidenceQuery {
    drawer_no: Option<i16>,
    item_code: Option<String>,
    scope: Option<String>,
    status: Option<String>,
}

#[derive(Debug, Serialize)]
pub(crate) struct HivEvidenceDto {
    pub id: Uuid,
    pub drawer_no: i16,
    pub item_code: String,
    pub related_item_codes: Vec<String>,
    pub evidence_scope: String,
    pub valid_from_year: i32,
    pub valid_to_year: Option<i32>,
    pub status: String,
    pub source_kind: String,
    pub evidence_file_id: Option<Uuid>,
    pub live_link_json: Value,
    pub file_name_snapshot: String,
    pub description: String,
    pub sha256: String,
    pub created_at: DateTime<Utc>,
}

pub(crate) fn map_evidence(r: &sqlx::postgres::PgRow) -> Result<HivEvidenceDto, ApiError> {
    Ok(HivEvidenceDto {
        id: r.try_get("id").map_err(|_| ApiError::internal())?,
        drawer_no: r.try_get("drawer_no").map_err(|_| ApiError::internal())?,
        item_code: r.try_get("item_code").map_err(|_| ApiError::internal())?,
        related_item_codes: r
            .try_get("related_item_codes")
            .map_err(|_| ApiError::internal())?,
        evidence_scope: r
            .try_get("evidence_scope")
            .map_err(|_| ApiError::internal())?,
        valid_from_year: r
            .try_get("valid_from_year")
            .map_err(|_| ApiError::internal())?,
        valid_to_year: r
            .try_get("valid_to_year")
            .map_err(|_| ApiError::internal())?,
        status: r.try_get("status").map_err(|_| ApiError::internal())?,
        source_kind: r.try_get("source_kind").map_err(|_| ApiError::internal())?,
        evidence_file_id: r
            .try_get("evidence_file_id")
            .map_err(|_| ApiError::internal())?,
        live_link_json: r
            .try_get("live_link_json")
            .map_err(|_| ApiError::internal())?,
        file_name_snapshot: r
            .try_get("file_name_snapshot")
            .map_err(|_| ApiError::internal())?,
        description: r.try_get("description").map_err(|_| ApiError::internal())?,
        sha256: r.try_get("sha256").map_err(|_| ApiError::internal())?,
        created_at: r.try_get("created_at").map_err(|_| ApiError::internal())?,
    })
}

pub(crate) fn clean_related(primary: &str, raw: Vec<String>) -> Result<Vec<String>, ApiError> {
    let mut out = Vec::new();
    for code in raw {
        let t = code.trim();
        if t.is_empty() || t == primary {
            continue;
        }
        if find_item(t).is_none() {
            return Err(ApiError::validation(format!(
                "Mã mục liên quan không hợp lệ: {t}"
            )));
        }
        if !out.iter().any(|x: &String| x == t) {
            out.push(t.to_owned());
        }
    }
    Ok(out)
}

async fn list_evidence(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<ListEvidenceQuery>,
) -> Result<ApiResponse<Vec<HivEvidenceDto>>, ApiError> {
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let rows = sqlx::query(
        "SELECT id, drawer_no, item_code, related_item_codes, evidence_scope, valid_from_year, \
                valid_to_year, status, source_kind, evidence_file_id, live_link_json, \
                file_name_snapshot, description, sha256, created_at \
           FROM public.hiv_evidence_items \
          WHERE tenant_id = $1 AND status <> 'ARCHIVED' \
            AND ($2::smallint IS NULL OR drawer_no = $2) \
            AND ($3::text IS NULL OR item_code = $3 OR $3 = ANY(related_item_codes)) \
            AND ($4::text IS NULL OR evidence_scope = $4) \
            AND ($5::text IS NULL OR status = $5) \
          ORDER BY created_at DESC LIMIT 300",
    )
    .bind(tx.tenant_id())
    .bind(q.drawer_no)
    .bind(
        q.item_code
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty()),
    )
    .bind(q.scope.as_deref().filter(|s| !s.is_empty()))
    .bind(q.status.as_deref().filter(|s| !s.is_empty()))
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "list hiv_evidence_items"))?;
    let mut out = Vec::with_capacity(rows.len());
    for row in &rows {
        out.push(map_evidence(row)?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

#[derive(Debug, Deserialize)]
struct CreateEvidenceReq {
    item_code: String,
    #[serde(default)]
    related_item_codes: Vec<String>,
    evidence_scope: String,
    valid_from_year: i32,
    valid_to_year: Option<i32>,
    source_kind: String,
    evidence_file_id: Option<Uuid>,
    #[serde(default)]
    live_link_json: Value,
    file_name_snapshot: String,
    #[serde(default)]
    description: String,
}

async fn create_evidence(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateEvidenceReq>,
) -> Result<ApiResponse<HivEvidenceDto>, ApiError> {
    let def = find_item(&req.item_code)
        .ok_or_else(|| ApiError::validation("Mã mục hồ sơ HIV không hợp lệ."))?;
    edit_drawer_gate(&ctx, def.drawer_no)?;
    if !matches!(req.evidence_scope.as_str(), "MULTI_YEAR" | "ANNUAL")
        || !matches!(req.source_kind.as_str(), "EVIDENCE_FILE" | "LIVE_LINK")
    {
        return Err(ApiError::validation(
            "Phạm vi hoặc nguồn minh chứng không hợp lệ.",
        ));
    }
    if !(2020..=2100).contains(&req.valid_from_year)
        || req
            .valid_to_year
            .is_some_and(|y| y < req.valid_from_year || y > 2100)
    {
        return Err(ApiError::validation("Khoảng năm hiệu lực không hợp lệ."));
    }
    let title = req.file_name_snapshot.trim().to_owned();
    if title.is_empty() || title.chars().count() > 240 {
        return Err(ApiError::validation("Tên hồ sơ minh chứng không hợp lệ."));
    }
    let desc = req.description.trim().to_owned();
    let related = clean_related(def.item_code, req.related_item_codes)?;
    let link_val = if req.live_link_json.is_object() {
        req.live_link_json
    } else {
        json!({})
    };
    ensure_zero_pii(&title, "file_name_snapshot")?;
    ensure_zero_pii(&desc, "description")?;
    ensure_zero_pii(&link_val.to_string(), "live_link_json")?;

    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let sha256 = if req.source_kind == "EVIDENCE_FILE" {
        let fid = req
            .evidence_file_id
            .ok_or_else(|| ApiError::validation("Thiếu evidence_file_id."))?;
        let hash: Option<String> = sqlx::query_scalar(
            "SELECT sha256 FROM public.evidence_files WHERE tenant_id = $1 AND id = $2 AND status = 'COMMITTED'",
        )
        .bind(tx.tenant_id())
        .bind(fid)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "verify committed evidence_file"))?;
        hash.ok_or_else(|| {
            ApiError::validation("Tệp minh chứng chưa ở trạng thái COMMITTED thuộc Lab hiện tại.")
        })?
    } else {
        hex::encode(Sha256::digest(
            format!("{title}|{desc}|{link_val}").as_bytes(),
        ))
    };

    let row = sqlx::query(
        "INSERT INTO public.hiv_evidence_items( \
            tenant_id, drawer_no, item_code, related_item_codes, evidence_scope, valid_from_year, \
            valid_to_year, source_kind, evidence_file_id, live_link_json, file_name_snapshot, \
            description, sha256, created_by \
         ) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) \
         RETURNING id, drawer_no, item_code, related_item_codes, evidence_scope, valid_from_year, \
                   valid_to_year, status, source_kind, evidence_file_id, live_link_json, \
                   file_name_snapshot, description, sha256, created_at",
    )
    .bind(tx.tenant_id())
    .bind(def.drawer_no)
    .bind(def.item_code)
    .bind(&related)
    .bind(&req.evidence_scope)
    .bind(req.valid_from_year)
    .bind(req.valid_to_year)
    .bind(&req.source_kind)
    .bind(req.evidence_file_id)
    .bind(&link_val)
    .bind(&title)
    .bind(&desc)
    .bind(&sha256)
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "insert hiv_evidence_item"))?;

    let dto = map_evidence(&row)?;
    audit(
        &mut tx,
        &headers,
        "CREATE_HIV_EVIDENCE",
        json!({"id": dto.id, "item_code": dto.item_code}),
        false,
        None,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}
