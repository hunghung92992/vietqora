#![forbid(unsafe_code)]

//! Read-only hybrid retrieval over tenant-scoped, active SOP chunks.

use std::collections::HashMap;

use chrono::Utc;
use serde_json::json;
use sha2::{Digest, Sha256};
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;
use vietqora_reports::rrf_fuse;

use super::dto::Citation;
use super::quota::db_unavailable;
use super::tools::ToolExecution;

const MAX_QUERY_CHARS: usize = 240;
const MAX_RESULTS: i64 = 10;
const MAX_SNIPPET_CHARS: usize = 360;

/// Deterministic 768-dimensional fallback used when no embedding provider is configured.
pub fn deterministic_embedding(text: &str) -> String {
    let mut values = Vec::with_capacity(768);
    for index in 0..96u32 {
        let mut hasher = Sha256::new();
        hasher.update(text.as_bytes());
        hasher.update(index.to_le_bytes());
        let digest = hasher.finalize();
        for chunk in digest.chunks_exact(4) {
            let raw = u32::from_le_bytes([chunk[0], chunk[1], chunk[2], chunk[3]]);
            let value = (raw as f32 / u32::MAX as f32) * 2.0 - 1.0;
            values.push(format!("{value:.7}"));
        }
    }
    format!("[{}]", values.join(","))
}

pub async fn execute_search_sop_documents(
    tx: &mut TenantTx<'_>,
    query: &str,
    doc_code: Option<&str>,
    limit: Option<i64>,
) -> Result<ToolExecution, ApiError> {
    let query: String = query.trim().chars().take(MAX_QUERY_CHARS).collect();
    let code = doc_code
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(|value| value.chars().take(64).collect::<String>());
    let limit = limit.unwrap_or(5).clamp(1, MAX_RESULTS);
    let embedding = deterministic_embedding(&query);
    let rows = sqlx::query(
        r#"
        WITH lexical AS (
          SELECT c.id::text AS chunk_id,
                 row_number() OVER (
                   ORDER BY public.similarity(c.content, $1) DESC, c.id
                 ) AS lexical_rank
            FROM public.ai_document_chunks AS c
           WHERE c.tenant_id = $3
             AND c.doc_status_cache = 'ACTIVE'
             AND ($5::text IS NULL OR c.doc_code = $5)
             AND ($1 = '' OR c.doc_code ILIKE '%' || $1 || '%' OR c.content ILIKE '%' || $1 || '%'
                  OR public.similarity(c.content, $1) > 0.05)
           LIMIT 100
        ), vector AS (
          SELECT c.id::text AS chunk_id,
                 row_number() OVER (
                   ORDER BY c.embedding <=> $2::extensions.vector, c.id
                 ) AS vector_rank
            FROM public.ai_document_chunks AS c
           WHERE c.tenant_id = $3
             AND c.doc_status_cache = 'ACTIVE'
             AND ($5::text IS NULL OR c.doc_code = $5)
           LIMIT 100
        ), candidates AS (
          SELECT chunk_id, lexical_rank::bigint, NULL::bigint AS vector_rank FROM lexical
          UNION ALL
          SELECT chunk_id, NULL::bigint AS lexical_rank, vector_rank::bigint FROM vector
        ), ranks AS (
          SELECT chunk_id, min(lexical_rank) AS lexical_rank, min(vector_rank) AS vector_rank
            FROM candidates GROUP BY chunk_id
        )
        SELECT c.id::text AS chunk_id, c.doc_code, c.doc_version, c.section_label,
               c.page_no, c.chunk_index, left(c.content, $4) AS snippet,
               r.lexical_rank, r.vector_rank
          FROM ranks r
          JOIN public.ai_document_chunks c ON c.id::text = r.chunk_id
         ORDER BY coalesce(r.lexical_rank, r.vector_rank), c.id
        "#,
    )
    .bind(&query)
    .bind(&embedding)
    .bind(tx.tenant_id())
    .bind(i32::try_from(MAX_SNIPPET_CHARS).map_err(|_| ApiError::internal())?)
    .bind(code.as_deref())
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|error| db_unavailable("search_sop_documents", error))?;

    let mut lexical = Vec::with_capacity(rows.len());
    let mut vector = Vec::with_capacity(rows.len());
    let mut details = HashMap::with_capacity(rows.len());
    for row in rows {
        let chunk_id: String = row.try_get("chunk_id").map_err(|_| ApiError::internal())?;
        let doc_code: String = row.try_get("doc_code").map_err(|_| ApiError::internal())?;
        let doc_version: String = row
            .try_get("doc_version")
            .map_err(|_| ApiError::internal())?;
        let section_label: Option<String> = row
            .try_get("section_label")
            .map_err(|_| ApiError::internal())?;
        let page_no: Option<i32> = row.try_get("page_no").map_err(|_| ApiError::internal())?;
        let chunk_index: i32 = row
            .try_get("chunk_index")
            .map_err(|_| ApiError::internal())?;
        let snippet: String = row.try_get("snippet").map_err(|_| ApiError::internal())?;
        let lexical_rank: Option<i64> = row
            .try_get("lexical_rank")
            .map_err(|_| ApiError::internal())?;
        let vector_rank: Option<i64> = row
            .try_get("vector_rank")
            .map_err(|_| ApiError::internal())?;
        if let Some(rank) = lexical_rank {
            lexical.push((chunk_id.clone(), rank));
        }
        if let Some(rank) = vector_rank {
            vector.push((chunk_id.clone(), rank));
        }
        details.insert(
            chunk_id,
            (
                doc_code,
                doc_version,
                section_label,
                page_no,
                chunk_index,
                snippet,
            ),
        );
    }
    lexical.sort_by_key(|(_, rank)| *rank);
    vector.sort_by_key(|(_, rank)| *rank);
    let lexical_ids: Vec<String> = lexical.into_iter().map(|(id, _)| id).collect();
    let vector_ids: Vec<String> = vector.into_iter().map(|(id, _)| id).collect();
    let ranked = rrf_fuse(&lexical_ids, &vector_ids, limit as usize);
    let mut results = Vec::with_capacity(ranked.len());
    let mut first_reference = None;
    for score in ranked {
        let chunk_id = score.id;
        let relevance = score.score;
        let Some((doc_code, doc_version, section_label, page_no, _chunk_index, snippet)) =
            details.remove(&chunk_id)
        else {
            continue;
        };
        if first_reference.is_none() {
            first_reference = Some(format!("{doc_code} ({doc_version})"));
        }
        results.push(json!({
            "doc_code": doc_code, "doc_version": doc_version, "section_label": section_label,
            "page_no": page_no, "snippet": snippet, "relevance": relevance,
        }));
    }

    Ok(ToolExecution {
        tool_name: "search_sop_documents",
        summary_json: json!({
            "query": query,
            "doc_code": code,
            "active_only": true,
            "results": results,
        }),
        citation: Citation {
            source_type: "SOP_RAG".to_owned(),
            label: "SOP đang hiệu lực".to_owned(),
            reference: first_reference,
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}

#[cfg(test)]
mod tests {
    use super::deterministic_embedding;

    #[test]
    fn fallback_embedding_has_fixed_dimension_and_is_deterministic() {
        let first = deterministic_embedding("quy trình");
        assert_eq!(first, deterministic_embedding("quy trình"));
        assert_eq!(first.trim_matches(['[', ']']).split(',').count(), 768);
    }
}
