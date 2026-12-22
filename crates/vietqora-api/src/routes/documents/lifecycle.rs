use axum::http::HeaderMap;
use axum::{
    Extension, Router,
    extract::{Path, State},
    routing::post,
};
use chrono::{DateTime, Utc};
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use super::crud::DocumentDto;
use super::support::{
    audit, begin_documents_tx, constraint_error, db_error, edit_gate, sync_sop_criteria,
};
use crate::state::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/documents/{id}/submit", post(submit))
        .route("/api/v1/documents/{id}/publish", post(publish))
        .route("/api/v1/documents/{id}/obsolete", post(obsolete))
}

async fn submit(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<DocumentDto>, ApiError> {
    edit_gate(&ctx)?;
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, DocumentDto>("UPDATE public.sop_documents SET status='PENDING',updated_at=now() WHERE tenant_id=$1 AND id=$2 AND status='DRAFT' RETURNING id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,s3_key,sha256,superseded_by_id,approved_by")
        .bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "submit document"))?.ok_or_else(|| ApiError::conflict("Chỉ tài liệu DRAFT mới được gửi duyệt."))?;
    audit(
        &mut tx,
        &headers,
        "SUBMIT_SOP_DOCUMENT",
        id,
        Some(serde_json::json!({"status":"DRAFT"})),
        serde_json::json!({"status":"PENDING"}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(row))
}

async fn publish(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<DocumentDto>, ApiError> {
    edit_gate(&ctx)?;
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let current = sqlx::query_as::<_, DocumentDto>("SELECT id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,s3_key,sha256,superseded_by_id,approved_by FROM public.sop_documents WHERE tenant_id=$1 AND id=$2 FOR UPDATE")
        .bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "lock publish document"))?.ok_or_else(|| ApiError::not_found("Không tìm thấy tài liệu."))?;
    if !matches!(current.status.as_str(), "DRAFT" | "PENDING") {
        return Err(ApiError::conflict(
            "Chỉ tài liệu DRAFT hoặc PENDING mới được ban hành.",
        ));
    }
    sqlx::query("UPDATE public.sop_documents SET status='OBSOLETE',superseded_by_id=$3,updated_at=now() WHERE tenant_id=$1 AND doc_code=$2 AND status='ACTIVE' AND id<>$3")
        .bind(tx.tenant_id()).bind(&current.doc_code).bind(id).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let row = sqlx::query_as::<_, DocumentDto>("UPDATE public.sop_documents SET status='ACTIVE',approved_by=$3,effective_date=COALESCE(effective_date,CURRENT_DATE),updated_at=now() WHERE tenant_id=$1 AND id=$2 RETURNING id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,s3_key,sha256,superseded_by_id,approved_by")
        .bind(tx.tenant_id()).bind(id).bind(ctx.user_id).fetch_one(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let tenant_id = tx.tenant_id();
    sqlx::query("UPDATE public.iso2429_evidence_items SET status='SUPERSEDED',updated_at=now() WHERE tenant_id=$1 AND source_kind='SOP' AND sop_document_id IN (SELECT id FROM public.sop_documents WHERE tenant_id=$1 AND doc_code=$2 AND status='OBSOLETE') AND status='ACTIVE'")
        .bind(tenant_id)
        .bind(&current.doc_code)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(constraint_error)?;
    let display_name = format!("{} v{} - {}", row.doc_code, row.version, row.title);
    sync_sop_criteria(
        tx.tx_mut().as_mut(),
        tenant_id,
        id,
        &row.iso2429_criteria,
        &display_name,
        &row.sha256,
        ctx.user_id,
    )
    .await?;
    if let Some(review_date) = row.next_review_date {
        let start_at = DateTime::<Utc>::from_naive_utc_and_offset(
            review_date
                .and_hms_opt(0, 0, 0)
                .ok_or_else(|| ApiError::validation("Ngày rà soát không hợp lệ."))?,
            Utc,
        );
        let title = format!("SOP rà soát: {}", row.doc_code);
        let lock_key = format!("sop_review_event:{}:{}", tenant_id, id);
        sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
            .bind(&lock_key)
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(|e| db_error(e, "lock SOP review event key"))?;
        let event_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM public.calendar_events WHERE tenant_id=$1 AND source_module='MOD-015' AND source_ref_id=$2 AND event_type='SOP_REVIEW' FOR UPDATE")
            .bind(tenant_id).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "lock SOP review event"))?;
        if let Some(event_id) = event_id {
            sqlx::query("UPDATE public.calendar_events SET title=$3,start_at=$4,end_at=NULL,status='OPEN',updated_at=now() WHERE tenant_id=$1 AND id=$2")
                .bind(tenant_id).bind(event_id).bind(&title).bind(start_at).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
        } else {
            sqlx::query("INSERT INTO public.calendar_events(tenant_id,title,event_type,source_module,source_ref_id,start_at,status) VALUES($1,$2,'SOP_REVIEW','MOD-015',$3,$4,'OPEN')")
                .bind(tenant_id).bind(&title).bind(id).bind(start_at).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
        }
    }
    audit(
        &mut tx,
        &headers,
        "PUBLISH_SOP_DOCUMENT",
        id,
        Some(serde_json::json!({"status":current.status})),
        serde_json::json!({"status":"ACTIVE","criteria":row.iso2429_criteria}),
        true,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(row))
}

async fn obsolete(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<DocumentDto>, ApiError> {
    edit_gate(&ctx)?;
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, DocumentDto>("UPDATE public.sop_documents SET status='OBSOLETE',updated_at=now() WHERE tenant_id=$1 AND id=$2 AND status='ACTIVE' RETURNING id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,s3_key,sha256,superseded_by_id,approved_by")
        .bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "obsolete document"))?.ok_or_else(|| ApiError::conflict("Chỉ tài liệu ACTIVE mới được thu hồi."))?;
    sqlx::query("UPDATE public.iso2429_evidence_items SET status='ARCHIVED',updated_at=now() WHERE tenant_id=$1 AND source_kind='SOP' AND sop_document_id=$2 AND status='ACTIVE'")
        .bind(tx.tenant_id()).bind(id).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &headers,
        "OBSOLETE_SOP_DOCUMENT",
        id,
        Some(serde_json::json!({"status":"ACTIVE"})),
        serde_json::json!({"status":"OBSOLETE"}),
        true,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(row))
}
