use std::collections::HashSet;

use axum::extract::{Extension, Query, State};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Row, postgres::PgRow, types::Json as DbJson};
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::routes::mod014_equipment::{
    ensure_lab_read_access, ensure_module_enabled, vietnam_today,
};
use crate::state::AppState;

use super::{StepTarget, begin, database_error, validate_clinical_date};

const DEFAULT_CHART_LIMIT: i64 = 1000;
const MAX_CHART_LIMIT: i64 = 2000;

#[derive(Deserialize)]
pub(super) struct ChainsQuery {
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    on: Option<NaiveDate>,
    historical_id: Option<Uuid>,
}

#[derive(Clone, Deserialize, Serialize)]
pub(super) struct Target {
    pub id: Uuid,
    pub effective_from: NaiveDate,
    pub effective_to: Option<NaiveDate>,
    pub target_mean: Option<f64>,
    pub target_sd: Option<f64>,
    pub tea_percent: Option<f64>,
    pub step_target: Option<StepTarget>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct Chain {
    pub id: Uuid,
    pub equipment_id: Uuid,
    equipment_name: String,
    pub test_id: Uuid,
    test_code: String,
    test_name: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub qc_lot_id: Uuid,
    lot_number: String,
    pub level_no: i16,
    pub method_name: Option<String>,
    pub target: Option<Target>,
    #[serde(skip_serializing)]
    pub rules_json: Option<Value>,
    pub across_level_enabled: bool,
    pub reset_on_lot_change: bool,
    pub auto_sigma_mode: bool,
    has_run_today: bool,
}

#[derive(Serialize)]
pub(super) struct ChainsResponse {
    on: NaiveDate,
    items: Vec<Chain>,
}

pub(super) async fn list_chains(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<ChainsQuery>,
) -> Result<ApiResponse<ChainsResponse>, ApiError> {
    let day = req.on.unwrap_or_else(vietnam_today);
    validate_clinical_date(day)?;
    let mut tx = begin(&state, &ctx).await?;
    let ids = req.historical_id.map(|id| [id]);
    let items = load_chains(
        &mut tx,
        day,
        req.equipment_id,
        req.test_id,
        req.qc_lot_id,
        ids.as_ref().map(|ids| ids.as_slice()),
        req.historical_id.is_some(),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(ChainsResponse { on: day, items }))
}

pub(super) async fn active_chains(
    tx: &mut TenantTx<'_>,
    day: NaiveDate,
    equipment: Option<Uuid>,
    test: Option<Uuid>,
    lot: Option<Uuid>,
    ids: Option<&[Uuid]>,
) -> Result<Vec<Chain>, ApiError> {
    load_chains(tx, day, equipment, test, lot, ids, false).await
}

async fn load_chains(
    tx: &mut TenantTx<'_>,
    day: NaiveDate,
    equipment: Option<Uuid>,
    test: Option<Uuid>,
    lot: Option<Uuid>,
    ids: Option<&[Uuid]>,
    historical: bool,
) -> Result<Vec<Chain>, ApiError> {
    let rows: Vec<DbJson<Chain>> = sqlx::query_scalar(
        "SELECT jsonb_build_object(
             'id', c.id, 'equipment_id', c.equipment_id, 'equipment_name', e.name,
             'test_id', c.test_id, 'test_code', t.code, 'test_name', t.name,
             'data_type', t.data_type, 'unit', t.unit, 'qc_lot_id', c.qc_lot_id,
             'lot_number', l.lot_number, 'level_no', c.level_no, 'method_name', c.method_name,
             'target', to_jsonb(target), 'rules_json', w.rules_json,
             'across_level_enabled', coalesce(w.across_level_enabled, true),
             'reset_on_lot_change', coalesce(w.reset_on_lot_change, true),
             'auto_sigma_mode', coalesce(w.auto_sigma_mode, false),
             'has_run_today', NOT $7 AND EXISTS (
                SELECT 1 FROM public.iqc_runs r
                WHERE (r.tenant_id, r.chain_id) = (c.tenant_id, c.id)
                  AND r.status <> 'PENDING'
                  AND r.measured_at >= (date_trunc('day', now() AT TIME ZONE 'Asia/Ho_Chi_Minh')
                    AT TIME ZONE 'Asia/Ho_Chi_Minh')
                  AND r.measured_at < ((date_trunc('day', now() AT TIME ZONE 'Asia/Ho_Chi_Minh')
                    + interval '1 day') AT TIME ZONE 'Asia/Ho_Chi_Minh')
             )
         )
         FROM public.iqc_chains c
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.equipment e ON (e.tenant_id, e.id) = (c.tenant_id, c.equipment_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         LEFT JOIN public.iqc_westgard_configs w ON (w.tenant_id, w.chain_id) = (c.tenant_id, c.id)
         LEFT JOIN LATERAL (
           SELECT id, effective_from, effective_to, target_mean, target_sd, tea_percent, step_target
           FROM public.iqc_control_limits m
           WHERE (m.tenant_id, m.chain_id) = (c.tenant_id, c.id)
             AND m.effective_from <= $2 AND (m.effective_to IS NULL OR m.effective_to >= $2)
           ORDER BY m.effective_from DESC, m.created_at DESC, m.id DESC
           LIMIT 1
         ) AS target ON true
         WHERE c.tenant_id = $1 AND ($7 OR (c.is_active AND NOT c.is_deleted AND t.is_active
           AND NOT e.is_deleted AND e.status = 'ACTIVE' AND l.is_active AND NOT l.is_deleted
           AND $2 <= l.closed_expiry_date AND (l.open_expiry_date IS NULL OR $2 <= l.open_expiry_date)
           AND (l.open_date IS NULL OR l.open_date <= $2)))
           AND ($3::uuid IS NULL OR c.equipment_id = $3)
           AND ($4::uuid IS NULL OR c.test_id = $4)
           AND ($5::uuid IS NULL OR c.qc_lot_id = $5)
           AND ($6::uuid[] IS NULL OR c.id = ANY($6))
         ORDER BY c.level_no, c.equipment_id, c.test_id, c.qc_lot_id, c.id",
    )
    .bind(tx.tenant_id())
    .bind(day)
    .bind(equipment)
    .bind(test)
    .bind(lot)
    .bind(ids)
    .bind(historical)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    Ok(rows.into_iter().map(|row| row.0).collect())
}

#[derive(Deserialize)]
pub(super) struct ChartQuery {
    chain_id: Uuid,
    level_no: Option<i16>,
    from: NaiveDate,
    to: NaiveDate,
    after_at: Option<DateTime<Utc>>,
    after_id: Option<Uuid>,
    limit: Option<i64>,
}

#[derive(Deserialize, Serialize)]
pub(super) struct ChartViolation {
    id: Uuid,
    rule_code: String,
    severity: String,
    scope: String,
    capa_ticket_id: Option<Uuid>,
    #[serde(default)]
    capa_ticket_code: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ChartPoint {
    id: Uuid,
    batch_id: Uuid,
    control_limit_id: Uuid,
    level_no: i16,
    value: Option<f64>,
    qual_value: Option<String>,
    z_score: Option<f64>,
    status: String,
    source: String,
    measured_at: DateTime<Utc>,
    actor_name: Option<String>,
    is_excluded: bool,
    exclude_reason: Option<String>,
    corrective_note: Option<String>,
    is_locked: bool,
    violations: Vec<ChartViolation>,
}

#[derive(Serialize)]
pub(super) struct ChartCursor {
    after_at: DateTime<Utc>,
    after_id: Uuid,
}

#[derive(Serialize)]
pub(super) struct ChartResponse {
    chain_id: Uuid,
    data_type: String,
    unit: Option<String>,
    targets: Vec<Target>,
    points: Vec<ChartPoint>,
    next_cursor: Option<ChartCursor>,
}

type TargetRow = (
    Uuid,
    NaiveDate,
    Option<NaiveDate>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<DbJson<StepTarget>>,
);

fn vietnam_period_ym(ts: DateTime<Utc>) -> String {
    (ts + Duration::hours(7)).format("%Y-%m").to_string()
}

pub(super) async fn chart(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<ChartQuery>,
) -> Result<ApiResponse<ChartResponse>, ApiError> {
    let limit = req.limit.unwrap_or(DEFAULT_CHART_LIMIT);
    validate_clinical_date(req.from)?;
    validate_clinical_date(req.to)?;
    if req.from > req.to
        || req.level_no.is_some_and(|n| !(1..=3).contains(&n))
        || req.after_at.is_some() != req.after_id.is_some()
        || !(1..=MAX_CHART_LIMIT).contains(&limit)
    {
        return Err(ApiError::validation(
            "Khoảng ngày, mức hoặc tham số phân trang không hợp lệ.",
        ));
    }

    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    ensure_module_enabled(&mut tx, &ctx, "MOD-003").await?;
    let tenant = tx.tenant_id();
    let (data_type, unit, test_dept, lot_dept): (String, Option<String>, String, String) =
        sqlx::query_as(
            "SELECT t.data_type, t.unit, t.department, l.department
             FROM public.iqc_chains c
             JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
             JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
             WHERE c.tenant_id = $1 AND c.id = $2",
        )
        .bind(tenant)
        .bind(req.chain_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC."))?;

    let from_ym = req.from.format("%Y-%m").to_string();
    let to_ym = req.to.format("%Y-%m").to_string();
    let locked_periods: HashSet<String> = sqlx::query_scalar::<_, String>(
        "SELECT trim(m.period_ym) FROM public.iqc_month_locks m
         WHERE m.tenant_id = $1
           AND m.department IN ($2, $3)
           AND m.status = 'LOCKED'
           AND m.period_ym >= $4::char(7)
           AND m.period_ym <= $5::char(7)
         UNION
         SELECT trim(s.period_ym) FROM public.iqc_sigma_snapshots s
         WHERE s.tenant_id = $1
           AND s.chain_id = $6
           AND s.approval_status = 'LOCKED'
           AND s.period_ym >= $4::char(7)
           AND s.period_ym <= $5::char(7)",
    )
    .bind(tenant)
    .bind(&test_dept)
    .bind(&lot_dept)
    .bind(&from_ym)
    .bind(&to_ym)
    .bind(req.chain_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .into_iter()
    .collect();

    let mut rows: Vec<PgRow> = sqlx::query(
        "SELECT
           r.id,
           coalesce(r.batch_id, r.id) AS batch_id,
           r.control_limit_id,
           r.level_no,
           r.value,
           r.qual_value,
           r.z_score,
           r.status,
           r.source,
           r.measured_at,
           u.full_name AS actor_name,
           r.is_excluded,
           r.exclude_reason,
           r.corrective_note,
           r.month_locked_at,
           coalesce(v.items, '[]'::jsonb) AS violations
         FROM public.iqc_runs r
         LEFT JOIN public.users u ON (u.tenant_id, u.id) = (r.tenant_id, r.actor_id)
         LEFT JOIN LATERAL (
           SELECT jsonb_agg(jsonb_build_object(
             'id', x.id, 'rule_code', x.rule_code, 'severity', x.severity, 'scope', x.scope,
             'capa_ticket_id', x.capa_ticket_id, 'capa_ticket_code', ct.ticket_code
           ) ORDER BY x.rule_code, x.scope, x.id) AS items
           FROM public.iqc_violations x
           LEFT JOIN public.capa_tickets ct ON (ct.tenant_id, ct.id) = (x.tenant_id, x.capa_ticket_id)
           WHERE (x.tenant_id, x.run_id) = (r.tenant_id, r.id)
         ) AS v ON true
         WHERE r.tenant_id = $1 AND r.chain_id = $2
           AND ($7::smallint IS NULL OR r.level_no = $7)
           AND r.measured_at >= ($3::date::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
           AND r.measured_at < (($4::date + 1)::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
           AND ($5::timestamptz IS NULL OR (r.measured_at, r.id) > ($5, $6))
         ORDER BY r.measured_at, r.id LIMIT $8",
    )
    .bind(tenant)
    .bind(req.chain_id)
    .bind(req.from)
    .bind(req.to)
    .bind(req.after_at)
    .bind(req.after_id)
    .bind(req.level_no)
    .bind(limit + 1)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let has_more = rows.len() > limit as usize;
    if has_more {
        rows.pop();
    }

    let points: Vec<ChartPoint> = rows
        .into_iter()
        .map(|row| -> Result<ChartPoint, sqlx::Error> {
            let measured_at: DateTime<Utc> = row.try_get("measured_at")?;
            let month_locked_at: Option<DateTime<Utc>> = row.try_get("month_locked_at")?;
            let violations: DbJson<Vec<ChartViolation>> = row.try_get("violations")?;
            let is_locked = month_locked_at.is_some()
                || locked_periods.contains(&vietnam_period_ym(measured_at));
            Ok(ChartPoint {
                id: row.try_get("id")?,
                batch_id: row.try_get("batch_id")?,
                control_limit_id: row.try_get("control_limit_id")?,
                level_no: row.try_get("level_no")?,
                value: row.try_get("value")?,
                qual_value: row.try_get("qual_value")?,
                z_score: row.try_get("z_score")?,
                status: row.try_get("status")?,
                source: row.try_get("source")?,
                measured_at,
                actor_name: row.try_get("actor_name")?,
                is_excluded: row.try_get("is_excluded")?,
                exclude_reason: row.try_get("exclude_reason")?,
                corrective_note: row.try_get("corrective_note")?,
                is_locked,
                violations: violations.0,
            })
        })
        .collect::<Result<Vec<_>, _>>()
        .map_err(database_error)?;

    let next_cursor = if has_more {
        points.last().map(|p| ChartCursor {
            after_at: p.measured_at,
            after_id: p.id,
        })
    } else {
        None
    };

    let mut referenced_limits: Vec<Uuid> = points.iter().map(|p| p.control_limit_id).collect();
    referenced_limits.sort_unstable();
    referenced_limits.dedup();

    let target_rows: Vec<TargetRow> = sqlx::query_as(
        "SELECT m.id, m.effective_from, m.effective_to, m.target_mean, m.target_sd,
                m.tea_percent, m.step_target
         FROM public.iqc_control_limits m
         WHERE m.tenant_id = $1 AND m.chain_id = $2
           AND (
             (m.effective_from <= $4 AND (m.effective_to IS NULL OR m.effective_to >= $3))
             OR m.id = ANY($5)
           )
         ORDER BY m.effective_from, m.id",
    )
    .bind(tenant)
    .bind(req.chain_id)
    .bind(req.from)
    .bind(req.to)
    .bind(&referenced_limits)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let targets = target_rows
        .into_iter()
        .map(
            |(
                id,
                effective_from,
                effective_to,
                target_mean,
                target_sd,
                tea_percent,
                step_target,
            )| Target {
                id,
                effective_from,
                effective_to,
                target_mean,
                target_sd,
                tea_percent,
                step_target: step_target.map(|s| s.0),
            },
        )
        .collect();

    tx.commit().await?;
    Ok(ApiResponse::ok(ChartResponse {
        chain_id: req.chain_id,
        data_type,
        unit,
        targets,
        points,
        next_cursor,
    }))
}
