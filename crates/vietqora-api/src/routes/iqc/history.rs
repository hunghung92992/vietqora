use axum::extract::{Extension, Query, State};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as DbJson;
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::state::AppState;

use super::{begin_read, database_error, reads::ChartViolation, validate_clinical_date};

#[derive(Deserialize)]
pub(super) struct HistoryQuery {
    from: NaiveDate,
    to: NaiveDate,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    source: Option<HistorySource>,
    status: Option<HistoryStatus>,
    before_at: Option<DateTime<Utc>>,
    before_id: Option<Uuid>,
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum HistorySource {
    Manual,
    Excel,
    #[serde(alias = "LIS")]
    LisAuto,
    #[serde(alias = "EDGE")]
    AnalyzerAuto,
}

impl HistorySource {
    fn code(&self) -> &'static str {
        match self {
            Self::Manual => "MANUAL",
            Self::Excel => "EXCEL",
            Self::LisAuto => "LIS",
            Self::AnalyzerAuto => "EDGE",
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum HistoryStatus {
    Pass,
    Warning,
    Reject,
}

impl HistoryStatus {
    fn rank(&self) -> i32 {
        match self {
            Self::Pass => 1,
            Self::Warning => 2,
            Self::Reject => 3,
        }
    }
}

#[derive(Serialize, Deserialize)]
struct FilterChain {
    equipment_id: Uuid,
    equipment_name: String,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    qc_lot_id: Uuid,
    lot_number: String,
}

#[derive(Serialize, Deserialize)]
struct HistoryBatch {
    batch_id: Uuid,
    created_at: DateTime<Utc>,
    measured_at: DateTime<Utc>,
    equipment_id: Uuid,
    equipment_name: String,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    method_name: Option<String>,
    data_type: String,
    source: String,
    status: String,
    actor_name: Option<String>,
    points: Vec<HistoryPoint>,
}

#[derive(Serialize, Deserialize)]
struct HistoryPoint {
    id: Uuid,
    chain_id: Uuid,
    qc_lot_id: Uuid,
    lot_number: String,
    level_no: i16,
    value: Option<f64>,
    qual_value: Option<String>,
    z_score: Option<f64>,
    status: String,
    is_excluded: bool,
    is_locked: bool,
    is_hard_locked: bool,
    violations: Vec<ChartViolation>,
}

#[derive(Serialize)]
struct HistoryCursor {
    before_at: DateTime<Utc>,
    before_id: Uuid,
}

#[derive(Serialize)]
pub(super) struct HistoryResponse {
    items: Vec<HistoryBatch>,
    filter_chains: Vec<FilterChain>,
    next_cursor: Option<HistoryCursor>,
}

pub(super) async fn list(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<HistoryQuery>,
) -> Result<ApiResponse<HistoryResponse>, ApiError> {
    validate_clinical_date(req.from)?;
    validate_clinical_date(req.to)?;
    if req.from > req.to || req.before_at.is_some() != req.before_id.is_some() {
        return Err(ApiError::validation(
            "Khoảng ngày hoặc tham số phân trang không hợp lệ.",
        ));
    }
    let mut tx = begin_read(&state, &ctx).await?;
    let tenant = tx.tenant_id();
    let filters: Vec<DbJson<FilterChain>> = sqlx::query_scalar(
        "SELECT to_jsonb(f) FROM (
           SELECT DISTINCT r.equipment_id, e.name AS equipment_name, r.test_id,
             t.code AS test_code, t.name AS test_name, r.qc_lot_id, l.lot_number
           FROM public.iqc_runs r
           JOIN public.equipment e ON (e.tenant_id, e.id) = (r.tenant_id, r.equipment_id)
           JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (r.tenant_id, r.test_id)
           JOIN public.qc_lots l ON (l.tenant_id, l.id) = (r.tenant_id, r.qc_lot_id)
           WHERE r.tenant_id = $1 AND r.status <> 'PENDING'
             AND r.measured_at >= ($2::date::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
             AND r.measured_at < (($3::date + 1)::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
         ) f ORDER BY f.equipment_name, f.test_code, f.lot_number",
    )
    .bind(tenant)
    .bind(req.from)
    .bind(req.to)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    const PAGE: usize = 50;
    let mut rows: Vec<DbJson<HistoryBatch>> = sqlx::query_scalar(
        "WITH matching AS (
           SELECT coalesce(r.batch_id, r.id) AS batch_id, max(r.created_at) AS created_at,
             max(CASE r.status WHEN 'REJECT' THEN 3 WHEN 'WARNING' THEN 2 ELSE 1 END) AS grade
           FROM public.iqc_runs r
           WHERE r.tenant_id = $1 AND r.status <> 'PENDING'
             AND r.measured_at >= ($2::date::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
             AND r.measured_at < (($3::date + 1)::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
             AND ($4::uuid IS NULL OR r.equipment_id = $4)
             AND ($5::uuid IS NULL OR r.test_id = $5)
             AND ($7::varchar IS NULL OR r.source = $7)
           GROUP BY coalesce(r.batch_id, r.id)
           HAVING ($6::uuid IS NULL OR bool_or(r.qc_lot_id = $6))
         ), page AS (
           SELECT * FROM matching
           WHERE ($8::int IS NULL OR grade = $8)
             AND ($9::timestamptz IS NULL OR (created_at, batch_id) < ($9, $10))
           ORDER BY created_at DESC, batch_id DESC LIMIT $11
         )
         SELECT jsonb_build_object(
           'batch_id', p.batch_id, 'created_at', p.created_at, 'measured_at', first.measured_at,
           'equipment_id', first.equipment_id, 'equipment_name', e.name, 'test_id', first.test_id,
           'test_code', t.code, 'test_name', t.name, 'method_name', c.method_name,
           'data_type', t.data_type, 'source', first.source,
           'status', CASE p.grade WHEN 3 THEN 'REJECT' WHEN 2 THEN 'WARNING' ELSE 'PASS' END,
           'actor_name', u.full_name, 'points', details.points)
         FROM page p
         JOIN LATERAL (
           SELECT r.* FROM public.iqc_runs r
           WHERE r.tenant_id = $1 AND coalesce(r.batch_id, r.id) = p.batch_id AND r.status <> 'PENDING'
           ORDER BY r.level_no, r.id LIMIT 1
         ) first ON true
         JOIN public.equipment e ON (e.tenant_id, e.id) = (first.tenant_id, first.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (first.tenant_id, first.test_id)
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (first.tenant_id, first.chain_id)
         LEFT JOIN public.users u ON (u.tenant_id, u.id) = (first.tenant_id, first.actor_id)
         CROSS JOIN LATERAL (
           SELECT jsonb_agg(jsonb_build_object(
             'id', r.id, 'chain_id', r.chain_id, 'qc_lot_id', r.qc_lot_id, 'lot_number', l.lot_number,
             'level_no', r.level_no, 'value', r.value, 'qual_value', r.qual_value, 'z_score', r.z_score,
             'status', r.status, 'is_excluded', r.is_excluded, 'is_hard_locked', r.is_hard_locked,
             'is_locked', r.month_locked_at IS NOT NULL OR app.iqc_period_is_locked(r.tenant_id, r.chain_id, r.measured_at),
             'violations', v.items
           ) ORDER BY r.level_no, r.id) AS points
           FROM public.iqc_runs r
           JOIN public.qc_lots l ON (l.tenant_id, l.id) = (r.tenant_id, r.qc_lot_id)
           CROSS JOIN LATERAL (
             SELECT coalesce(jsonb_agg(jsonb_build_object(
               'id', x.id, 'rule_code', x.rule_code, 'severity', x.severity, 'scope', x.scope,
               'capa_ticket_id', x.capa_ticket_id, 'capa_ticket_code', ct.ticket_code
             ) ORDER BY x.rule_code, x.scope, x.id), '[]'::jsonb) AS items
             FROM public.iqc_violations x
             LEFT JOIN public.capa_tickets ct ON (ct.tenant_id, ct.id) = (x.tenant_id, x.capa_ticket_id)
             WHERE (x.tenant_id, x.run_id) = (r.tenant_id, r.id)
           ) v
           WHERE r.tenant_id = $1 AND coalesce(r.batch_id, r.id) = p.batch_id AND r.status <> 'PENDING'
         ) details
         ORDER BY p.created_at DESC, p.batch_id DESC",
    )
    .bind(tenant)
    .bind(req.from)
    .bind(req.to)
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(req.qc_lot_id)
    .bind(req.source.as_ref().map(HistorySource::code))
    .bind(req.status.as_ref().map(HistoryStatus::rank))
    .bind(req.before_at)
    .bind(req.before_id)
    .bind((PAGE + 1) as i64)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let next_cursor = if rows.len() > PAGE {
        rows.pop();
        rows.last().map(|row| HistoryCursor {
            before_at: row.0.created_at,
            before_id: row.0.batch_id,
        })
    } else {
        None
    };
    tx.commit().await?;
    Ok(ApiResponse::ok(HistoryResponse {
        items: rows.into_iter().map(|row| row.0).collect(),
        filter_chains: filters.into_iter().map(|row| row.0).collect(),
        next_cursor,
    }))
}
