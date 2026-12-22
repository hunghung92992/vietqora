#![forbid(unsafe_code)]

//! Read-only, tenant-scoped live-link aggregates for the twelve 2429-BYT chapters.

use std::collections::BTreeMap;

use axum::{
    Extension, Router,
    extract::{Path, State},
    routing::get,
};
use serde::Serialize;
use sqlx::AssertSqlSafe;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use super::support::{db_error, module_gate, read_gate};
use crate::state::AppState;

const CHAPTERS: [&str; 12] = [
    "CH01", "CH02", "CH03", "CH04", "CH05", "CH06", "CH07", "CH08", "CH09", "CH10", "CH11", "CH12",
];

#[derive(Debug, Default, Serialize)]
struct ChapterLiveLinks {
    chapter: String,
    count: i64,
    sources: BTreeMap<String, i64>,
}

#[derive(Debug, Serialize)]
struct LiveLinksResponse {
    fiscal_year: i32,
    cabinet_id: Uuid,
    chapters: Vec<ChapterLiveLinks>,
    counts: BTreeMap<String, i64>,
    total_count: i64,
}

/// Mounts `GET /api/v1/iso2429/cabinets/{year}/live-links`.
///
/// The module is intentionally read-only: the same response is available to
/// every role allowed to read MOD-004, including `VIEWER`.
pub(crate) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/iso2429/cabinets/{year}/live-links",
        get(get_live_links),
    )
}

async fn get_live_links(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<ApiResponse<LiveLinksResponse>, ApiError> {
    read_gate(&ctx)?;
    if !(2020..=2100).contains(&year) {
        return Err(ApiError::validation(
            "Năm tài chính phải nằm trong khoảng 2020..=2100.",
        ));
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();
    let cabinet_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.iso2429_cabinets WHERE tenant_id=$1 AND fiscal_year=$2",
    )
    .bind(tenant_id)
    .bind(year)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|error| db_error(error, "load live-link cabinet"))?;
    let cabinet_id = cabinet_id
        .ok_or_else(|| ApiError::not_found("Chưa có tủ hồ sơ 2429-BYT cho năm tài chính này."))?;

    let mut chapters: Vec<ChapterLiveLinks> = CHAPTERS
        .iter()
        .map(|chapter| ChapterLiveLinks {
            chapter: (*chapter).to_owned(),
            ..ChapterLiveLinks::default()
        })
        .collect();

    // These are intentionally counts only. No source query selects prices,
    // costs, inventory values, or any other financial/VND column.
    let source_queries = source_queries(cabinet_id);
    for (chapter, source, query) in source_queries {
        let count: i64 = sqlx::query_scalar(AssertSqlSafe(query))
            .bind(tenant_id)
            .bind(year)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(|error| db_error(error, "aggregate ISO 2429 live links"))?;
        let index = chapter_index(chapter)?;
        chapters[index].sources.insert(source.to_owned(), count);
        chapters[index].count = chapters[index].count.saturating_add(count);
    }

    tx.commit().await?;
    let counts = chapters
        .iter()
        .map(|chapter| (chapter.chapter.clone(), chapter.count))
        .collect::<BTreeMap<_, _>>();
    let total_count = chapters
        .iter()
        .fold(0_i64, |total, chapter| total.saturating_add(chapter.count));

    Ok(ApiResponse::ok(LiveLinksResponse {
        fiscal_year: year,
        cabinet_id,
        chapters,
        counts,
        total_count,
    }))
}

fn chapter_index(chapter: &str) -> Result<usize, ApiError> {
    CHAPTERS
        .iter()
        .position(|value| *value == chapter)
        .ok_or(ApiError::internal())
}

fn source_queries(cabinet_id: Uuid) -> Vec<(&'static str, &'static str, String)> {
    let mut queries = Vec::with_capacity(35);
    for (number, chapter) in CHAPTERS.iter().enumerate() {
        let chapter_no = number + 1;
        queries.push((
            *chapter,
            "evaluation_live_links",
            format!(
                "SELECT COALESCE(SUM(CASE WHEN jsonb_typeof(e.live_links_json)='array' THEN jsonb_array_length(e.live_links_json) ELSE 0 END),0)::bigint FROM public.iso2429_evaluations e WHERE e.tenant_id=$1 AND e.cabinet_id='{}' AND e.chapter_no={chapter_no}",
                cabinet_id
            ),
        ));
        queries.push((
            *chapter,
            "evidence_live_links",
            format!(
                "SELECT count(*)::bigint FROM public.iso2429_evidence_items e WHERE e.tenant_id=$1 AND e.chapter_no={chapter_no} AND e.source_kind='LIVE_LINK' AND e.status='ACTIVE' AND ((e.evidence_scope='ANNUAL' AND e.fiscal_year=$2) OR (e.evidence_scope='MULTI_YEAR' AND e.valid_from_year <= $2 AND (e.valid_until_year IS NULL OR e.valid_until_year >= $2)))"
            ),
        ));
    }

    // CH01–CH12 sources are kept explicit so every chapter has a stable,
    // auditable aggregate even when a source table is empty.
    queries.extend([
        ("CH01", "sop_documents", sop_query("1")),
        ("CH01", "calendar_events", calendar_query("MOD-004")),
        ("CH02", "sop_documents", sop_query("2")),
        ("CH02", "evidence_files", evidence_file_query()),
        ("CH03", "personnel_profiles", "SELECT count(*)::bigint FROM public.personnel_profiles p WHERE p.tenant_id=$1 AND p.is_active".to_owned()),
        ("CH03", "personnel_dossier_records", annual_or_multi_query("personnel_dossier_records", "valid_from_year", "valid_until_year")),
        ("CH04", "satisfaction_surveys", "SELECT count(*)::bigint FROM public.satisfaction_surveys s WHERE s.tenant_id=$1 AND s.fiscal_year=$2".to_owned()),
        ("CH04", "satisfaction_responses", "SELECT count(*)::bigint FROM public.satisfaction_responses r JOIN public.satisfaction_surveys s ON s.tenant_id=r.tenant_id AND s.id=r.survey_id WHERE r.tenant_id=$1 AND s.fiscal_year=$2".to_owned()),
        ("CH04", "external_referral_labs", "SELECT count(*)::bigint FROM public.external_referral_labs l WHERE l.tenant_id=$1 AND l.is_active".to_owned()),
        ("CH05", "equipment", "SELECT count(*)::bigint FROM public.equipment e WHERE e.tenant_id=$1 AND NOT e.is_deleted".to_owned()),
        ("CH05", "equipment_maintenance_logs", "SELECT count(*)::bigint FROM public.equipment_maintenance_logs m WHERE m.tenant_id=$1 AND EXTRACT(YEAR FROM m.reported_at)=$2".to_owned()),
        ("CH05", "calendar_events", calendar_query("MOD-014")),
        ("CH06", "capa_tickets", "SELECT count(*)::bigint FROM public.capa_tickets c WHERE c.tenant_id=$1 AND c.source_type='CLINICAL_2429' AND EXTRACT(YEAR FROM c.created_at)=$2".to_owned()),
        ("CH07", "inventory_items", "SELECT count(*)::bigint FROM public.inventory_items i WHERE i.tenant_id=$1 AND i.is_active".to_owned()),
        ("CH07", "inventory_item_regulatory_docs", "SELECT count(*)::bigint FROM public.inventory_item_regulatory_docs d WHERE d.tenant_id=$1".to_owned()),
        ("CH08", "validation_dossiers", "SELECT count(*)::bigint FROM public.validation_dossiers d WHERE d.tenant_id=$1 AND EXTRACT(YEAR FROM d.created_at)=$2".to_owned()),
        ("CH08", "sample_rejection_logs", "SELECT count(*)::bigint FROM public.sample_rejection_logs r WHERE r.tenant_id=$1 AND r.fiscal_year=$2".to_owned()),
        ("CH08", "critical_value_logs", "SELECT count(*)::bigint FROM public.critical_value_logs c WHERE c.tenant_id=$1 AND c.fiscal_year=$2".to_owned()),
        ("CH09", "data_transmission_audit_logs", "SELECT count(*)::bigint FROM public.data_transmission_audit_logs l WHERE l.tenant_id=$1 AND l.fiscal_year=$2".to_owned()),
        ("CH10", "capa_tickets", "SELECT count(*)::bigint FROM public.capa_tickets c WHERE c.tenant_id=$1 AND EXTRACT(YEAR FROM c.created_at)=$2".to_owned()),
        ("CH10", "risk_register_items", "SELECT count(*)::bigint FROM public.risk_register_items r WHERE r.tenant_id=$1 AND r.review_year=$2".to_owned()),
        ("CH11", "saved_reports", "SELECT count(*)::bigint FROM public.saved_reports r WHERE r.tenant_id=$1 AND EXTRACT(YEAR FROM r.created_at)=$2".to_owned()),
        ("CH11", "custom_quality_indicators", "SELECT count(*)::bigint FROM public.custom_quality_indicators q WHERE q.tenant_id=$1 AND q.is_active".to_owned()),
        ("CH11", "improvement_projects", "SELECT count(*)::bigint FROM public.improvement_projects p WHERE p.tenant_id=$1 AND p.fiscal_year=$2".to_owned()),
        ("CH12", "env_monitoring_logs", "SELECT count(*)::bigint FROM public.env_monitoring_logs e WHERE e.tenant_id=$1 AND e.fiscal_year=$2".to_owned()),
        ("CH12", "safety_equipment_checks", "SELECT count(*)::bigint FROM public.safety_equipment_checks s WHERE s.tenant_id=$1 AND s.fiscal_year=$2".to_owned()),
        ("CH12", "inventory_msds_links", "SELECT count(*)::bigint FROM public.inventory_items i WHERE i.tenant_id=$1 AND i.msds_file_id IS NOT NULL".to_owned()),
        ("CH12", "calendar_events", calendar_query("MOD-014")),
    ]);
    queries
}

fn sop_query(chapter_prefix: &str) -> String {
    format!(
        "SELECT count(*)::bigint FROM public.sop_documents s WHERE s.tenant_id=$1 AND s.status='ACTIVE' AND EXISTS (SELECT 1 FROM unnest(s.iso2429_criteria) criterion WHERE criterion LIKE '{chapter_prefix}.%')"
    )
}

fn calendar_query(module_code: &str) -> String {
    format!(
        "SELECT count(*)::bigint FROM public.calendar_events e WHERE e.tenant_id=$1 AND e.source_module='{module_code}' AND EXTRACT(YEAR FROM e.start_at)=$2"
    )
}

fn evidence_file_query() -> String {
    "SELECT count(*)::bigint FROM public.iso2429_evidence_items e WHERE e.tenant_id=$1 AND e.source_kind='S3' AND e.status='ACTIVE' AND ((e.evidence_scope='ANNUAL' AND e.fiscal_year=$2) OR (e.evidence_scope='MULTI_YEAR' AND e.valid_from_year <= $2 AND (e.valid_until_year IS NULL OR e.valid_until_year >= $2)))".to_owned()
}

fn annual_or_multi_query(table: &str, from_column: &str, until_column: &str) -> String {
    format!(
        "SELECT count(*)::bigint FROM public.{table} r WHERE r.tenant_id=$1 AND ((r.evidence_scope='ANNUAL' AND r.fiscal_year=$2) OR (r.evidence_scope='MULTI_YEAR' AND r.{from_column} <= $2 AND (r.{until_column} IS NULL OR r.{until_column} >= $2)))"
    )
}
