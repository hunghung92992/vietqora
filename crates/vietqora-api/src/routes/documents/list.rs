use axum::{
    Extension, Router,
    extract::{Path, Query, State},
    routing::get,
};
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use super::crud::DocumentDto;
use super::support::{begin_documents_tx, db_error};
use crate::state::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/documents", get(list))
        .route("/api/v1/documents/{id}", get(detail))
}

#[derive(Debug, Deserialize)]
pub(crate) struct ListQuery {
    pub status: Option<String>,
    pub category: Option<String>,
    pub chapter: Option<i16>,
    pub criterion: Option<String>,
    pub q: Option<String>,
    pub expiring_soon: Option<bool>,
}

#[derive(Debug, Serialize)]
pub(crate) struct ListItem {
    #[serde(flatten)]
    pub document: DocumentDto,
    pub ack_count: i64,
    pub my_acknowledged_at: Option<chrono::DateTime<Utc>>,
    pub evidence_file_id: Option<Uuid>,
    pub is_review_due: bool,
}

#[derive(Debug, sqlx::FromRow)]
struct ListRow {
    id: Uuid,
    doc_code: String,
    title: String,
    category: String,
    version: String,
    status: String,
    effective_date: Option<chrono::NaiveDate>,
    next_review_date: Option<chrono::NaiveDate>,
    iso2429_criteria: Vec<String>,
    s3_key: Option<String>,
    sha256: String,
    superseded_by_id: Option<Uuid>,
    approved_by: Option<Uuid>,
    ack_count: i64,
    my_acknowledged_at: Option<chrono::DateTime<Utc>>,
    evidence_file_id: Option<Uuid>,
}

async fn list(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListQuery>,
) -> Result<ApiResponse<Vec<ListItem>>, ApiError> {
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let manager = ctx.can_edit_documents();
    let status = if manager {
        query.status.clone()
    } else {
        Some("ACTIVE".to_owned())
    };
    if query
        .chapter
        .is_some_and(|value| !(1..=12).contains(&value))
    {
        return Err(ApiError::validation("chapter phải từ 1 đến 12."));
    }
    let rows = sqlx::query_as::<_, ListRow>(r#"
        SELECT d.id,d.doc_code,d.title,d.category,d.version,d.status,d.effective_date,
               d.next_review_date,d.iso2429_criteria,
               CASE WHEN $2 THEN d.s3_key ELSE NULL END AS s3_key,
               d.sha256,d.superseded_by_id,d.approved_by,
               COALESCE(a.ack_count, 0)::bigint AS ack_count,
               a.my_acknowledged_at,
               ef.evidence_file_id
        FROM public.sop_documents d
        LEFT JOIN LATERAL (
            SELECT count(*)::bigint AS ack_count,
                   max(acknowledged_at) FILTER (WHERE user_id = $9) AS my_acknowledged_at
            FROM public.document_acknowledgements
            WHERE tenant_id = $1 AND target_type = 'SOP' AND target_id = d.id
        ) a ON true
        LEFT JOIN LATERAL (
            SELECT id AS evidence_file_id
            FROM public.evidence_files
            WHERE tenant_id = $1 AND owner_module = 'DOCUMENTS' AND status = 'COMMITTED'
              AND (owner_id = d.id OR s3_key = d.s3_key)
            ORDER BY uploaded_at DESC
            LIMIT 1
        ) ef ON true
        WHERE d.tenant_id=$1 AND ($3::text IS NULL OR d.status=$3)
          AND ($4::text IS NULL OR d.category=$4)
          AND ($5::text IS NULL OR EXISTS (SELECT 1 FROM unnest(d.iso2429_criteria) c WHERE c LIKE $5 || '.%'))
          AND ($6::text IS NULL OR $6 = ANY(d.iso2429_criteria))
          AND ($7::text IS NULL OR d.doc_code ILIKE '%' || $7 || '%' OR d.title ILIKE '%' || $7 || '%')
          AND (NOT COALESCE($8,false) OR d.next_review_date <= CURRENT_DATE + 60)
        ORDER BY d.doc_code,d.version
    "#)
        .bind(tx.tenant_id()).bind(manager).bind(status).bind(query.category.map(|v| v.to_ascii_uppercase()))
        .bind(query.chapter.map(|v| v.to_string())).bind(query.criterion).bind(query.q)
        .bind(query.expiring_soon).bind(ctx.user_id)
        .fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "list documents"))?;
    let items = rows
        .into_iter()
        .map(|row| {
            let due = row
                .next_review_date
                .is_some_and(|date| date <= (Utc::now() + chrono::Duration::days(60)).date_naive());
            ListItem {
                document: DocumentDto {
                    id: row.id,
                    doc_code: row.doc_code,
                    title: row.title,
                    category: row.category,
                    version: row.version,
                    status: row.status,
                    effective_date: row.effective_date,
                    next_review_date: row.next_review_date,
                    iso2429_criteria: row.iso2429_criteria,
                    s3_key: row.s3_key,
                    sha256: row.sha256,
                    superseded_by_id: row.superseded_by_id,
                    approved_by: row.approved_by,
                },
                ack_count: row.ack_count,
                my_acknowledged_at: row.my_acknowledged_at,
                evidence_file_id: row.evidence_file_id,
                is_review_due: due,
            }
        })
        .collect();
    tx.commit().await?;
    Ok(ApiResponse::ok(items))
}

async fn detail(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<ListItem>, ApiError> {
    let mut tx = begin_documents_tx(&state.db, &ctx).await?;
    let manager = ctx.can_edit_documents();
    let document = sqlx::query_as::<_, DocumentDto>("SELECT id,doc_code,title,category,version,status,effective_date,next_review_date,iso2429_criteria,CASE WHEN $3 THEN s3_key ELSE NULL END AS s3_key,sha256,superseded_by_id,approved_by FROM public.sop_documents WHERE tenant_id=$1 AND id=$2 AND ($3 OR status='ACTIVE')")
        .bind(tx.tenant_id()).bind(id).bind(manager).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "document detail"))?.ok_or_else(|| ApiError::not_found("Không tìm thấy tài liệu."))?;
    let (ack_count, mine): (i64, Option<chrono::DateTime<Utc>>) = sqlx::query_as("SELECT count(*)::bigint, max(acknowledged_at) FILTER (WHERE user_id=$3) FROM public.document_acknowledgements WHERE tenant_id=$1 AND target_type='SOP' AND target_id=$2")
        .bind(tx.tenant_id()).bind(id).bind(ctx.user_id).fetch_one(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "document acknowledgements"))?;
    let evidence_file_id: Option<Uuid> = sqlx::query_scalar("SELECT id FROM public.evidence_files WHERE tenant_id=$1 AND owner_module='DOCUMENTS' AND status='COMMITTED' AND (owner_id=$2 OR s3_key=(SELECT s3_key FROM public.sop_documents WHERE tenant_id=$1 AND id=$2)) ORDER BY uploaded_at DESC LIMIT 1")
        .bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "document evidence file"))?;
    let due = document
        .next_review_date
        .is_some_and(|date| date <= (Utc::now() + chrono::Duration::days(60)).date_naive());
    tx.commit().await?;
    Ok(ApiResponse::ok(ListItem {
        document,
        ack_count,
        my_acknowledged_at: mine,
        evidence_file_id,
        is_review_due: due,
    }))
}
