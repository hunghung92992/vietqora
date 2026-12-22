use axum::http::HeaderMap;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    routing::{patch, post},
};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};
use vietqora_storage::{validate_sha256_hex, validate_tenant_s3_key};

use super::support::{
    audit, begin_documents_tx, constraint_error, db_error, edit_gate, file_metadata,
    sync_sop_criteria, validate_criteria, validate_sha, validate_text,
};
use crate::state::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/documents", post(create))
        .route("/api/v1/documents/{id}", patch(update))
}

#[derive(Debug, Deserialize)]
pub(crate) struct CreateRequest {
    pub doc_code: String,
    pub title: String,
    pub category: String,
    pub version: String,
    pub effective_date: Option<NaiveDate>,
    pub next_review_date: Option<NaiveDate>,
    #[serde(default)]
    pub iso2429_criteria: Vec<String>,
    pub evidence_file_id: Option<Uuid>,
    pub s3_key: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
pub(crate) struct UpdateRequest {
    pub title: Option<String>,
    pub effective_date: Option<NaiveDate>,
    pub next_review_date: Option<NaiveDate>,
    pub iso2429_criteria: Option<Vec<String>>,
    pub evidence_file_id: Option<Uuid>,
    pub s3_key: Option<String>,
    pub sha256: Option<String>,
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(crate) struct DocumentDto {
    pub id: Uuid,
    pub doc_code: String,
    pub title: String,
    pub category: String,
    pub version: String,
    pub status: String,
    pub effective_date: Option<NaiveDate>,
    pub next_review_date: Option<NaiveDate>,
    pub iso2429_criteria: Vec<String>,
    pub s3_key: Option<String>,
    pub sha256: String,
    pub superseded_by_id: Option<Uuid>,
    pub approved_by: Option<Uuid>,
}

fn category(value: &str) -> Result<String, ApiError> {
    let value = value.trim().to_ascii_uppercase();
    if ["SOP", "FORM", "POLICY", "EXTERNAL"].contains(&value.as_str()) {
        Ok(value)
    } else {
        Err(ApiError::validation(
            "category phải là SOP, FORM, POLICY hoặc EXTERNAL.",
        ))
    }
}

async fn create(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateRequest>,
) -> Result<ApiResponse<DocumentDto>, ApiError> {
    edit_gate(&ctx)?;
    let doc_code = validate_text(&req.doc_code, "doc_code", 1, 64)?;
    let title = validate_text(&req.title, "title", 1, 500)?;
    let version = validate_text(&req.version, "version", 1, 16)?;
    let category = category(&req.category)?;
    let criteria = validate_criteria(&req.iso2429_criteria)?;
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let document_owner = tx.tenant_id();
    let (s3_key, sha256) = resolve_file(
        &mut tx,
        document_owner,
        req.evidence_file_id,
        req.s3_key,
        req.sha256,
    )
    .await?;
    let id = Uuid::new_v4();
    let row = sqlx::query_as::<_, DocumentDto>("INSERT INTO public.sop_documents(id,tenant_id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,s3_key,sha256) VALUES($1,$2,$3,$4,$5,$6,'DRAFT',$7,$8,$9,$10,$11) RETURNING id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,s3_key,sha256,superseded_by_id,approved_by")
        .bind(id).bind(tx.tenant_id()).bind(&doc_code).bind(&title).bind(&category).bind(&version).bind(req.effective_date).bind(req.next_review_date).bind(&criteria).bind(&s3_key).bind(&sha256)
        .fetch_one(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &headers,
        "CREATE_SOP_DOCUMENT",
        id,
        None,
        serde_json::json!({"doc_code": doc_code, "version": version}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(row))
}

async fn update(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<UpdateRequest>,
) -> Result<ApiResponse<DocumentDto>, ApiError> {
    edit_gate(&ctx)?;
    if req.title.is_none()
        && req.effective_date.is_none()
        && req.next_review_date.is_none()
        && req.iso2429_criteria.is_none()
        && req.evidence_file_id.is_none()
        && req.s3_key.is_none()
        && req.sha256.is_none()
    {
        return Err(ApiError::validation("Không có trường nào để cập nhật."));
    }
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let current = sqlx::query_as::<_, DocumentDto>("SELECT id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,s3_key,sha256,superseded_by_id,approved_by FROM public.sop_documents WHERE tenant_id=$1 AND id=$2 FOR UPDATE")
        .bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "lock document"))?.ok_or_else(|| ApiError::not_found("Không tìm thấy tài liệu."))?;
    if current.status == "OBSOLETE" {
        return Err(ApiError::record_locked(
            "Tài liệu OBSOLETE đã khóa bất biến.",
        ));
    }
    if current.status == "ACTIVE"
        && (req.title.is_some()
            || req.evidence_file_id.is_some()
            || req.s3_key.is_some()
            || req.sha256.is_some())
    {
        return Err(ApiError::conflict(
            "Bản ACTIVE chỉ được sửa ngày rà soát và tiêu chí.",
        ));
    }
    let title = req
        .title
        .map(|v| validate_text(&v, "title", 1, 500))
        .transpose()?
        .unwrap_or(current.title);
    let criteria_requested = req.iso2429_criteria.is_some();
    let criteria = req
        .iso2429_criteria
        .as_ref()
        .map(|v| validate_criteria(v))
        .transpose()?
        .unwrap_or(current.iso2429_criteria);
    let (s3_key, sha256) =
        if req.evidence_file_id.is_some() || req.s3_key.is_some() || req.sha256.is_some() {
            resolve_file(
                &mut tx,
                id,
                req.evidence_file_id,
                req.s3_key.or(current.s3_key.clone()),
                req.sha256.or(Some(current.sha256.clone())),
            )
            .await?
        } else {
            (
                current.s3_key.clone().unwrap_or_default(),
                current.sha256.clone(),
            )
        };
    let row = sqlx::query_as::<_, DocumentDto>("UPDATE public.sop_documents SET title=$3,effective_date=COALESCE($4,effective_date),next_review_date=COALESCE($5,next_review_date),iso2429_criteria=$6,s3_key=$7,sha256=$8,updated_at=now() WHERE tenant_id=$1 AND id=$2 RETURNING id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,s3_key,sha256,superseded_by_id,approved_by")
        .bind(tx.tenant_id()).bind(id).bind(&title).bind(req.effective_date).bind(req.next_review_date).bind(&criteria).bind(&s3_key).bind(&sha256).fetch_one(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    if current.status == "ACTIVE" && criteria_requested {
        let tenant_id = tx.tenant_id();
        sync_sop_criteria(
            tx.tx_mut().as_mut(),
            tenant_id,
            id,
            &row.iso2429_criteria,
            &row.title,
            &row.sha256,
            ctx.user_id,
        )
        .await?;
    }
    audit(
        &mut tx,
        &headers,
        "UPDATE_SOP_DOCUMENT",
        id,
        Some(serde_json::json!({"status": current.status})),
        serde_json::json!({"status": row.status}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(row))
}

async fn resolve_file(
    tx: &mut vietqora_db::TenantTx<'_>,
    document_id: Uuid,
    file_id: Option<Uuid>,
    s3_key: Option<String>,
    sha: Option<String>,
) -> Result<(String, String), ApiError> {
    if let Some(file_id) = file_id {
        let tenant_id = tx.tenant_id();
        let (owner_id, _name, hash, key) =
            file_metadata(tx.tx_mut().as_mut(), tenant_id, file_id).await?;
        if owner_id != document_id && owner_id != tenant_id {
            return Err(ApiError::not_found(
                "Tệp tài liệu không thuộc chủ sở hữu hợp lệ.",
            ));
        }
        if !key.to_ascii_uppercase().contains("/DOCUMENTS/") {
            return Err(ApiError::validation("Tệp tài liệu phải thuộc DOCUMENTS."));
        }
        return Ok((key, validate_sha(&hash)?));
    }
    let key = s3_key.ok_or_else(|| ApiError::validation("Cần evidence_file_id hoặc s3_key."))?;
    validate_tenant_s3_key(tx.tenant_id(), &key)?;
    if !key.to_ascii_uppercase().contains("/DOCUMENTS/") {
        return Err(ApiError::validation("s3_key phải thuộc thư mục DOCUMENTS."));
    }
    let hash = validate_sha(&sha.ok_or_else(|| ApiError::validation("Cần sha256."))?)?;
    let _ = validate_sha256_hex(&hash)?;
    Ok((key, hash))
}
