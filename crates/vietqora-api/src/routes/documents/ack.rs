use axum::http::HeaderMap;
use axum::{
    Extension, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use super::support::{audit, begin_documents_tx, db_error};
use crate::state::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/documents/{id}/ack", post(acknowledge))
        .route(
            "/api/v1/documents/{id}/acknowledgements",
            get(acknowledgements),
        )
        .route(
            "/api/v1/documents/{id}/controlled-copy",
            get(controlled_copy),
        )
}

#[derive(Debug, Serialize)]
pub(crate) struct AckResponse {
    pub acknowledged_at: DateTime<Utc>,
}

async fn acknowledge(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<AckResponse>, ApiError> {
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let active: bool = sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.sop_documents WHERE tenant_id=$1 AND id=$2 AND status='ACTIVE')")
        .bind(tx.tenant_id()).bind(id).fetch_one(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "ack document"))?;
    if !active {
        return Err(ApiError::not_found("Không tìm thấy tài liệu ACTIVE."));
    }
    sqlx::query("INSERT INTO public.document_acknowledgements(tenant_id,target_type,target_id,user_id) VALUES($1,'SOP',$2,$3) ON CONFLICT (tenant_id,target_type,target_id,user_id) DO NOTHING")
        .bind(tx.tenant_id()).bind(id).bind(ctx.user_id).execute(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "insert acknowledgement"))?;
    let at: DateTime<Utc> = sqlx::query_scalar("SELECT acknowledged_at FROM public.document_acknowledgements WHERE tenant_id=$1 AND target_type='SOP' AND target_id=$2 AND user_id=$3")
        .bind(tx.tenant_id()).bind(id).bind(ctx.user_id).fetch_one(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "read acknowledgement"))?;
    if !ctx.is_viewer() {
        audit(
            &mut tx,
            &headers,
            "ACK_SOP_DOCUMENT",
            id,
            None,
            serde_json::json!({"acknowledged_at":at}),
            false,
        )
        .await?;
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(AckResponse {
        acknowledged_at: at,
    }))
}

#[derive(Debug, Serialize, sqlx::FromRow)]
pub(crate) struct AckItem {
    pub user_id: Uuid,
    pub full_name: String,
    pub employee_code: Option<String>,
    pub role: String,
    pub acknowledged_at: Option<DateTime<Utc>>,
}
#[derive(Debug, Serialize)]
pub(crate) struct AckList {
    pub acknowledged_count: i64,
    pub total_active_users: i64,
    pub items: Vec<AckItem>,
}

async fn acknowledgements(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<AckList>, ApiError> {
    if !ctx.can_edit_documents() {
        return Err(ApiError::forbidden());
    }
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM public.sop_documents WHERE tenant_id=$1 AND id=$2)",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "ack list document"))?;
    if !exists {
        return Err(ApiError::not_found("Không tìm thấy tài liệu."));
    }
    let items = sqlx::query_as::<_, AckItem>("SELECT u.id AS user_id,u.full_name,u.employee_code,u.role,a.acknowledged_at FROM public.users u LEFT JOIN public.document_acknowledgements a ON a.tenant_id=u.tenant_id AND a.user_id=u.id AND a.target_type='SOP' AND a.target_id=$2 WHERE u.tenant_id=$1 AND u.is_active ORDER BY u.full_name")
        .bind(tx.tenant_id()).bind(id).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "ack list"))?;
    let total_active_users = i64::try_from(items.len()).unwrap_or(i64::MAX);
    let acknowledged_count = items
        .iter()
        .filter(|item| item.acknowledged_at.is_some())
        .count();
    tx.commit().await?;
    Ok(ApiResponse::ok(AckList {
        acknowledged_count: i64::try_from(acknowledged_count).unwrap_or(i64::MAX),
        total_active_users,
        items,
    }))
}

#[derive(Debug, Serialize)]
pub(crate) struct ControlledCopy {
    pub watermark_text: &'static str,
    pub doc_code: String,
    pub title: String,
    pub version: String,
    pub effective_date: Option<chrono::NaiveDate>,
    pub sha256: String,
    pub status: String,
    pub evidence_file_id: Option<Uuid>,
    pub download_url: Option<String>,
    pub expires_in_seconds: Option<u64>,
}

async fn controlled_copy(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<ControlledCopy>, ApiError> {
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let row: (String, String, String, Option<chrono::NaiveDate>, String, String, String) = sqlx::query_as("SELECT doc_code,title,version,effective_date,sha256,status,s3_key FROM public.sop_documents WHERE tenant_id=$1 AND id=$2 AND status='ACTIVE'")
        .bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "controlled copy"))?.ok_or_else(|| ApiError::not_found("Không tìm thấy tài liệu ACTIVE."))?;
    let file: Option<(Uuid, String, String)> = sqlx::query_as("SELECT id,s3_key,file_name FROM public.evidence_files WHERE tenant_id=$1 AND owner_module='DOCUMENTS' AND status='COMMITTED' AND (owner_id=$2 OR s3_key=$3) ORDER BY uploaded_at DESC LIMIT 1")
        .bind(tx.tenant_id()).bind(id).bind(&row.6).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "controlled copy file"))?;
    let signed = match (state.storage.as_ref(), file.as_ref()) {
        (Some(storage), Some((_, key, name))) => Some(storage.presign_get(key, Some(name))?),
        _ => None,
    };
    tx.commit().await?;
    Ok(ApiResponse::ok(ControlledCopy {
        watermark_text: "Bản sao có kiểm soát · Không có giá trị nếu in không dấu đỏ",
        doc_code: row.0,
        title: row.1,
        version: row.2,
        effective_date: row.3,
        sha256: row.4,
        status: row.5,
        evidence_file_id: file.map(|(id, _, _)| id),
        download_url: signed.as_ref().map(|(url, _)| url.clone()),
        expires_in_seconds: signed.map(|(_, expires)| expires),
    }))
}
