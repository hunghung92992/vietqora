#![forbid(unsafe_code)]

//! Controlled SOP indexing. Reindexing is only permitted for ACTIVE documents.

use std::time::Duration;

use axum::http::HeaderMap;
use axum::routing::post;
use axum::{
    Extension, Router,
    extract::{Path, State},
};
use serde_json::json;
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};
use vietqora_reports::{
    ExtractedBlock, ExtractedPage, SopChunkOptions, chunk_sop_pages, extract_docx_pages,
    extract_pdf_pages,
};

use super::support::{audit, begin_documents_tx, db_error, edit_gate};
use crate::routes::assistant::sop_rag::deterministic_embedding;
use crate::state::AppState;

const MAX_INDEX_BYTES: usize = 10 * 1024 * 1024;

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/api/v1/documents/{id}/reindex", post(reindex))
}

#[derive(Debug, serde::Serialize)]
pub(crate) struct ReindexResponse {
    pub document_id: Uuid,
    pub indexed_chunks: usize,
    pub source_sha256: String,
    pub fallback_metadata: bool,
}

async fn reindex(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<ReindexResponse>, ApiError> {
    edit_gate(&ctx)?;
    let mut metadata_tx = begin_documents_tx(&state.db, &ctx).await?;
    let metadata: (String, String, String, Option<String>, String, String) = sqlx::query_as(
        "SELECT doc_code,title,version,s3_key,sha256,status FROM public.sop_documents WHERE tenant_id=$1 AND id=$2",
    )
    .bind(metadata_tx.tenant_id())
    .bind(id)
    .fetch_optional(metadata_tx.tx_mut().as_mut())
    .await
    .map_err(|error| db_error(error, "load SOP metadata for reindex"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy tài liệu SOP."))?;
    let _ = metadata_tx.rollback().await;
    if metadata.5 != "ACTIVE" {
        return Err(ApiError::conflict(
            "Chỉ tài liệu ACTIVE mới được lập chỉ mục.",
        ));
    }

    let (bytes, fallback_metadata) = load_source_bytes(
        &state,
        metadata.3.as_deref(),
        &metadata.0,
        &metadata.1,
        &metadata.2,
    )
    .await?;
    let source_sha256 = hex::encode(sha2::Sha256::digest(&bytes));
    if !fallback_metadata && source_sha256 != metadata.4 {
        return Err(ApiError::file_integrity_mismatch(
            "SHA-256 của tệp SOP không khớp metadata đã cam kết.",
        ));
    }
    let pages = extract_pages(&bytes, metadata.3.as_deref())
        .filter(|extracted| !extracted.is_empty())
        .unwrap_or_else(|| metadata_pages(&metadata.0, &metadata.1, &metadata.2));
    let chunks = chunk_sop_pages(&pages, &bytes, SopChunkOptions::default())
        .map_err(|_| ApiError::validation("Không thể phân tích nội dung SOP để lập chỉ mục."))?;

    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let document: (String, String, String, Option<String>, String, String) = sqlx::query_as(
        "SELECT doc_code,title,version,s3_key,sha256,status FROM public.sop_documents WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|error| db_error(error, "lock SOP before reindex commit"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy tài liệu SOP."))?;
    if document != metadata || document.5 != "ACTIVE" {
        return Err(ApiError::conflict(
            "SOP đã thay đổi trong khi lập chỉ mục; vui lòng thử lại.",
        ));
    }

    sqlx::query("UPDATE public.ai_document_chunks SET doc_status_cache='OBSOLETE', updated_at=now() WHERE tenant_id=$1 AND sop_document_id=$2 AND doc_version=$3 AND doc_status_cache='ACTIVE'")
        .bind(tx.tenant_id()).bind(id).bind(&document.2)
        .execute(tx.tx_mut().as_mut()).await.map_err(|error| db_error(error, "retire previous SOP chunks"))?;
    for chunk in &chunks {
        let embedding = deterministic_embedding(&chunk.content);
        sqlx::query(
            "INSERT INTO public.ai_document_chunks(tenant_id,sop_document_id,doc_status_cache,doc_code,doc_version,section_label,page_no,chunk_index,content,embedding,source_sha256) VALUES($1,$2,'ACTIVE',$3,$4,$5,$6,$7,$8,$9::extensions.vector,$10) ON CONFLICT (tenant_id,sop_document_id,doc_version,chunk_index) DO UPDATE SET doc_status_cache='ACTIVE',section_label=EXCLUDED.section_label,page_no=EXCLUDED.page_no,content=EXCLUDED.content,embedding=EXCLUDED.embedding,source_sha256=EXCLUDED.source_sha256,updated_at=now()",
        )
        .bind(tx.tenant_id()).bind(id).bind(&document.0).bind(&document.2)
        .bind(&chunk.section_label).bind(i32::try_from(chunk.page_no).map_err(|_| ApiError::validation("Số trang SOP không hợp lệ."))?)
        .bind(i32::try_from(chunk.chunk_index).map_err(|_| ApiError::validation("Số chunk SOP vượt giới hạn."))?)
        .bind(&chunk.content).bind(&embedding).bind(&source_sha256)
        .execute(tx.tx_mut().as_mut()).await.map_err(|error| db_error(error, "insert SOP chunk"))?;
    }
    audit(&mut tx, &headers, "REINDEX_SOP_DOCUMENT", id, None, json!({
        "status": "ACTIVE", "indexed_chunks": chunks.len(), "fallback_metadata": fallback_metadata,
    }), false).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(ReindexResponse {
        document_id: id,
        indexed_chunks: chunks.len(),
        source_sha256,
        fallback_metadata,
    }))
}

async fn load_source_bytes(
    state: &AppState,
    s3_key: Option<&str>,
    doc_code: &str,
    title: &str,
    version: &str,
) -> Result<(Vec<u8>, bool), ApiError> {
    let Some(key) = s3_key else {
        return Ok((metadata_bytes(doc_code, title, version), true));
    };
    let Some(storage) = state.storage.as_ref() else {
        return Ok((metadata_bytes(doc_code, title, version), true));
    };
    let (url, _) = storage.presign_get(key, None)?;
    let client = reqwest::Client::builder()
        .connect_timeout(Duration::from_secs(5))
        .read_timeout(Duration::from_secs(30))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| ApiError::internal())?;
    let mut response = client
        .get(url)
        .send()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    if !response.status().is_success() {
        return Err(ApiError::database_unavailable());
    }
    if response
        .content_length()
        .is_some_and(|length| length > MAX_INDEX_BYTES as u64)
    {
        return Err(ApiError::validation("Tệp SOP vượt giới hạn lập chỉ mục."));
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|_| ApiError::database_unavailable())?
    {
        if bytes.len().saturating_add(chunk.len()) > MAX_INDEX_BYTES {
            return Err(ApiError::validation("Tệp SOP vượt giới hạn lập chỉ mục."));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok((bytes, false))
}

fn metadata_bytes(doc_code: &str, title: &str, version: &str) -> Vec<u8> {
    format!("{doc_code}\n{title}\nVersion: {version}").into_bytes()
}

fn metadata_pages(doc_code: &str, title: &str, version: &str) -> Vec<ExtractedPage> {
    vec![ExtractedPage {
        page_no: 1,
        blocks: vec![
            ExtractedBlock {
                is_heading: true,
                text: format!("{doc_code} v{version}"),
            },
            ExtractedBlock {
                is_heading: false,
                text: title.to_owned(),
            },
        ],
    }]
}

fn extract_pages(bytes: &[u8], key: Option<&str>) -> Option<Vec<ExtractedPage>> {
    let lower = key.unwrap_or_default().to_ascii_lowercase();
    if lower.ends_with(".pdf") || bytes.starts_with(b"%PDF-") {
        extract_pdf_pages(bytes).ok()
    } else if lower.ends_with(".docx") || bytes.starts_with(b"PK\x03\x04") {
        extract_docx_pages(bytes).ok()
    } else {
        None
    }
}

use sha2::Digest;
