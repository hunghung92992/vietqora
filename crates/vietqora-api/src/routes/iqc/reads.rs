use std::collections::{HashMap, HashSet};

use axum::extract::{Extension, Query, State};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::{Row, postgres::PgRow, types::Json as DbJson};
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::routes::mod014_equipment::vietnam_today;
use crate::state::AppState;

use super::{StepTarget, begin_read, database_error, validate_clinical_date};

const DEFAULT_CHART_LIMIT: i64 = 1000;
const MAX_CHART_LIMIT: i64 = 2000;
const MAX_MULTI_CHAINS: usize = 24;

fn default_true() -> bool {
    true
}

#[derive(Deserialize)]
pub(super) struct ChainsQuery {
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    on: Option<NaiveDate>,
    from: Option<NaiveDate>,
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
    #[serde(default = "default_true")]
    is_active_on_day: bool,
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
    if let Some(from) = req.from {
        validate_clinical_date(from)?;
        if from > day {
            return Err(ApiError::validation(
                "Ngày bắt đầu không được lớn hơn ngày kết thúc.",
            ));
        }
    }
    let mut tx = begin_read(&state, &ctx).await?;
    let ids = req.historical_id.map(|id| [id]);
    let items = load_chains(
        &mut tx,
        day,
        req.from,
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
    load_chains(tx, day, None, equipment, test, lot, ids, false).await
}

#[allow(clippy::too_many_arguments)]
async fn load_chains(
    tx: &mut TenantTx<'_>,
    day: NaiveDate,
    from: Option<NaiveDate>,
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
             'is_active_on_day', (
               c.is_active AND NOT c.is_deleted AND t.is_active
               AND NOT e.is_deleted AND e.status = 'ACTIVE' AND l.is_active AND NOT l.is_deleted
               AND $2 <= l.closed_expiry_date
               AND (l.open_expiry_date IS NULL OR $2 <= l.open_expiry_date)
               AND (l.open_date IS NULL OR l.open_date <= $2)
             ),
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
             AND m.effective_from <= $2
             AND (($7 OR $8::date IS NOT NULL) OR m.effective_to IS NULL OR m.effective_to >= $2)
           ORDER BY (m.effective_to IS NULL OR m.effective_to >= $2) DESC,
                    m.effective_from DESC, m.created_at DESC, m.id DESC
           LIMIT 1
         ) AS target ON true
         WHERE c.tenant_id = $1
           AND (
             $7
             OR (c.is_active AND NOT c.is_deleted AND t.is_active
               AND NOT e.is_deleted AND e.status = 'ACTIVE' AND l.is_active AND NOT l.is_deleted
               AND $2 <= l.closed_expiry_date
               AND (l.open_expiry_date IS NULL OR $2 <= l.open_expiry_date)
               AND (l.open_date IS NULL OR l.open_date <= $2))
             OR (
               $8::date IS NOT NULL
               AND NOT c.is_deleted
               AND NOT e.is_deleted
               AND NOT l.is_deleted
               AND EXISTS (
                 SELECT 1 FROM public.iqc_runs r
                 WHERE (r.tenant_id, r.chain_id) = (c.tenant_id, c.id)
                   AND r.status <> 'PENDING'
                   AND r.measured_at >= ($8::date::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
                   AND r.measured_at < (($2::date + 1)::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
               )
             )
           )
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
    .bind(from)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    Ok(rows.into_iter().map(|row| row.0).collect())
}

#[derive(Deserialize)]
pub(super) struct ChartQuery {
    chain_id: Option<Uuid>,
    chain_ids: Option<String>,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    method_name: Option<String>,
    levels: Option<String>,
    qc_lot_ids: Option<String>,
    level_no: Option<i16>,
    from: NaiveDate,
    to: NaiveDate,
    after_at: Option<DateTime<Utc>>,
    after_id: Option<Uuid>,
    limit: Option<i64>,
}

enum ChartSelector {
    Single(Uuid),
    MultiIds(Vec<Uuid>),
    Filter {
        equipment_id: Uuid,
        test_id: Uuid,
        method_name: Option<String>,
        levels: Option<Vec<i16>>,
        qc_lot_ids: Option<Vec<Uuid>>,
    },
}

fn parse_uuid_csv(raw: &str, field_label: &str) -> Result<Vec<Uuid>, ApiError> {
    if raw.trim().is_empty() {
        return Err(ApiError::validation(format!(
            "Danh sách {field_label} không được để trống."
        )));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for segment in raw.split(',') {
        let trimmed = segment.trim();
        if trimmed.is_empty() {
            return Err(ApiError::validation(format!(
                "Danh sách {field_label} chứa phần tử rỗng."
            )));
        }
        let id = Uuid::parse_str(trimmed).map_err(|_| {
            ApiError::validation(format!("Mã UUID không hợp lệ trong {field_label}."))
        })?;
        if seen.insert(id) {
            out.push(id);
            if out.len() > MAX_MULTI_CHAINS {
                return Err(ApiError::validation(format!(
                    "Chỉ hỗ trợ tối đa {MAX_MULTI_CHAINS} phần tử trong {field_label}."
                )));
            }
        }
    }
    Ok(out)
}

fn parse_levels_csv(raw: &str) -> Result<Vec<i16>, ApiError> {
    if raw.trim().is_empty() {
        return Err(ApiError::validation(
            "Danh sách mức QC không được để trống.",
        ));
    }
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for segment in raw.split(',') {
        let trimmed = segment.trim();
        let lvl: i16 = trimmed
            .parse()
            .map_err(|_| ApiError::validation("Mức QC không hợp lệ (chỉ nhận 1, 2 hoặc 3)."))?;
        if !(1..=3).contains(&lvl) {
            return Err(ApiError::validation(
                "Mức QC không hợp lệ (chỉ nhận 1, 2 hoặc 3).",
            ));
        }
        if seen.insert(lvl) {
            out.push(lvl);
        }
    }
    out.sort_unstable();
    Ok(out)
}

fn resolve_chart_selector(req: &ChartQuery) -> Result<ChartSelector, ApiError> {
    if let Some(chain_id) = req.chain_id {
        if req.chain_ids.is_some()
            || req.equipment_id.is_some()
            || req.test_id.is_some()
            || req.method_name.is_some()
            || req.levels.is_some()
            || req.qc_lot_ids.is_some()
        {
            return Err(ApiError::validation(
                "Không kết hợp chain_id với bộ lọc đa chuỗi (chain_ids / equipment_id / test_id).",
            ));
        }
        return Ok(ChartSelector::Single(chain_id));
    }

    if let Some(raw_ids) = req.chain_ids.as_deref() {
        if req.equipment_id.is_some()
            || req.test_id.is_some()
            || req.method_name.is_some()
            || req.levels.is_some()
            || req.qc_lot_ids.is_some()
            || req.level_no.is_some()
            || req.after_at.is_some()
            || req.after_id.is_some()
        {
            return Err(ApiError::validation(
                "Tham số truy vấn đa chuỗi chain_ids không tương thích với lọc bổ sung hoặc phân trang đơn chuỗi.",
            ));
        }
        let ids = parse_uuid_csv(raw_ids, "chain_ids")?;
        return Ok(ChartSelector::MultiIds(ids));
    }

    if req.after_at.is_some() || req.after_id.is_some() {
        return Err(ApiError::validation(
            "Phân trang cursor chỉ áp dụng cho truy vấn đơn chuỗi (chain_id).",
        ));
    }

    let (Some(equipment_id), Some(test_id)) = (req.equipment_id, req.test_id) else {
        return Err(ApiError::validation(
            "Cần truyền chain_id, chain_ids, hoặc cặp equipment_id + test_id.",
        ));
    };

    if req.levels.is_some() && req.level_no.is_some() {
        return Err(ApiError::validation(
            "Không kết hợp đồng thời levels và level_no.",
        ));
    }

    let levels = match (&req.levels, req.level_no) {
        (Some(raw), _) => Some(parse_levels_csv(raw)?),
        (None, Some(lvl)) => Some(vec![lvl]),
        (None, None) => None,
    };
    let qc_lot_ids = match req.qc_lot_ids.as_deref() {
        Some(raw) => Some(parse_uuid_csv(raw, "qc_lot_ids")?),
        None => None,
    };
    let method_name = req
        .method_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    Ok(ChartSelector::Filter {
        equipment_id,
        test_id,
        method_name,
        levels,
        qc_lot_ids,
    })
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
pub(super) struct ChartSeries {
    chain_id: Uuid,
    equipment_id: Uuid,
    equipment_name: String,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    method_name: Option<String>,
    qc_lot_id: Uuid,
    lot_number: String,
    level_no: i16,
    data_type: String,
    unit: Option<String>,
    reset_on_lot_change: bool,
    targets: Vec<Target>,
    points: Vec<ChartPoint>,
    next_cursor: Option<ChartCursor>,
}

#[derive(Serialize)]
pub(super) struct ChartResponse {
    chain_id: Option<Uuid>,
    data_type: String,
    unit: Option<String>,
    targets: Vec<Target>,
    points: Vec<ChartPoint>,
    next_cursor: Option<ChartCursor>,
    #[serde(skip_serializing_if = "Option::is_none")]
    series: Option<Vec<ChartSeries>>,
}

struct ChainMeta {
    id: Uuid,
    equipment_id: Uuid,
    equipment_name: String,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    method_name: Option<String>,
    qc_lot_id: Uuid,
    lot_number: String,
    level_no: i16,
    data_type: String,
    unit: Option<String>,
    test_dept: String,
    lot_dept: String,
    reset_on_lot_change: bool,
}

type TargetRow = (
    Uuid,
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

fn parse_chain_meta(row: &PgRow) -> Result<ChainMeta, sqlx::Error> {
    Ok(ChainMeta {
        id: row.try_get("id")?,
        equipment_id: row.try_get("equipment_id")?,
        equipment_name: row.try_get("equipment_name")?,
        test_id: row.try_get("test_id")?,
        test_code: row.try_get("test_code")?,
        test_name: row.try_get("test_name")?,
        method_name: row.try_get("method_name")?,
        qc_lot_id: row.try_get("qc_lot_id")?,
        lot_number: row.try_get("lot_number")?,
        level_no: row.try_get("level_no")?,
        data_type: row.try_get("data_type")?,
        unit: row.try_get("unit")?,
        test_dept: row.try_get("test_dept")?,
        lot_dept: row.try_get("lot_dept")?,
        reset_on_lot_change: row.try_get("reset_on_lot_change")?,
    })
}

macro_rules! chain_meta_sql {
    ($where_clause:literal) => {
        concat!(
            "SELECT c.id, c.equipment_id, e.name AS equipment_name,
                    c.test_id, t.code AS test_code, t.name AS test_name,
                    c.method_name, c.qc_lot_id, l.lot_number, c.level_no,
                    t.data_type, t.unit, t.department AS test_dept, l.department AS lot_dept,
                    coalesce(w.reset_on_lot_change, true) AS reset_on_lot_change
             FROM public.iqc_chains c
             JOIN public.equipment e ON (e.tenant_id, e.id) = (c.tenant_id, c.equipment_id)
             JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
             JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
             LEFT JOIN public.iqc_westgard_configs w ON (w.tenant_id, w.chain_id) = (c.tenant_id, c.id) ",
            $where_clause
        )
    };
}

async fn load_chart_chain_metas(
    tx: &mut TenantTx<'_>,
    selector: &ChartSelector,
) -> Result<Vec<ChainMeta>, ApiError> {
    let tenant = tx.tenant_id();
    match selector {
        ChartSelector::Single(chain_id) => {
            let row = sqlx::query(chain_meta_sql!("WHERE c.tenant_id = $1 AND c.id = $2"))
                .bind(tenant)
                .bind(chain_id)
                .fetch_optional(tx.tx_mut().as_mut())
                .await
                .map_err(database_error)?
                .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC."))?;
            Ok(vec![parse_chain_meta(&row).map_err(database_error)?])
        }
        ChartSelector::MultiIds(chain_ids) => {
            let rows = sqlx::query(chain_meta_sql!(
                "WHERE c.tenant_id = $1 AND c.id = ANY($2)
                 ORDER BY c.level_no, l.lot_number, c.id"
            ))
            .bind(tenant)
            .bind(chain_ids)
            .fetch_all(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
            // Chặn tuyệt đối IDOR hỗn hợp: bất kỳ chain_id nào không thuộc tenant hiện tại đều trả 404.
            if rows.len() != chain_ids.len() {
                return Err(ApiError::not_found("Không tìm thấy chuỗi IQC."));
            }
            rows.iter()
                .map(parse_chain_meta)
                .collect::<Result<Vec<_>, _>>()
                .map_err(database_error)
        }
        ChartSelector::Filter {
            equipment_id,
            test_id,
            method_name,
            levels,
            qc_lot_ids,
        } => {
            let rows = sqlx::query(chain_meta_sql!(
                "WHERE c.tenant_id = $1
                   AND NOT c.is_deleted
                   AND c.equipment_id = $2
                   AND c.test_id = $3
                   AND ($4::text IS NULL OR c.method_name = $4)
                   AND ($5::smallint[] IS NULL OR c.level_no = ANY($5))
                   AND ($6::uuid[] IS NULL OR c.qc_lot_id = ANY($6))
                 ORDER BY c.level_no, l.lot_number, c.id
                 LIMIT $7"
            ))
            .bind(tenant)
            .bind(equipment_id)
            .bind(test_id)
            .bind(method_name.as_deref())
            .bind(levels.as_deref())
            .bind(qc_lot_ids.as_deref())
            .bind(MAX_MULTI_CHAINS as i64)
            .fetch_all(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
            rows.iter()
                .map(parse_chain_meta)
                .collect::<Result<Vec<_>, _>>()
                .map_err(database_error)
        }
    }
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

    let selector = resolve_chart_selector(&req)?;
    let is_single_mode = matches!(selector, ChartSelector::Single(_));

    let mut tx = begin_read(&state, &ctx).await?;
    let tenant = tx.tenant_id();
    let metas = load_chart_chain_metas(&mut tx, &selector).await?;

    if metas.is_empty() {
        tx.commit().await?;
        return Ok(ApiResponse::ok(ChartResponse {
            chain_id: None,
            data_type: String::new(),
            unit: None,
            targets: Vec::new(),
            points: Vec::new(),
            next_cursor: None,
            series: Some(Vec::new()),
        }));
    }

    let chain_ids: Vec<Uuid> = metas.iter().map(|m| m.id).collect();
    let mut dept_set = HashSet::new();
    for meta in &metas {
        dept_set.insert(meta.test_dept.clone());
        dept_set.insert(meta.lot_dept.clone());
    }
    let departments: Vec<String> = dept_set.into_iter().collect();

    let from_ym = req.from.format("%Y-%m").to_string();
    let to_ym = req.to.format("%Y-%m").to_string();
    let lock_rows: Vec<(Option<String>, Option<Uuid>, String)> = sqlx::query_as(
        "SELECT m.department AS dept, NULL::uuid AS chain_id, trim(m.period_ym) AS period_ym
         FROM public.iqc_month_locks m
         WHERE m.tenant_id = $1
           AND m.department = ANY($2)
           AND m.status = 'LOCKED'
           AND m.period_ym >= $3::char(7)
           AND m.period_ym <= $4::char(7)
         UNION ALL
         SELECT NULL::text AS dept, s.chain_id, trim(s.period_ym) AS period_ym
         FROM public.iqc_sigma_snapshots s
         WHERE s.tenant_id = $1
           AND s.chain_id = ANY($5)
           AND s.approval_status = 'LOCKED'
           AND s.period_ym >= $3::char(7)
           AND s.period_ym <= $4::char(7)",
    )
    .bind(tenant)
    .bind(&departments)
    .bind(&from_ym)
    .bind(&to_ym)
    .bind(&chain_ids)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let mut locked_by_dept: HashMap<String, HashSet<String>> = HashMap::new();
    let mut locked_by_chain: HashMap<Uuid, HashSet<String>> = HashMap::new();
    for (dept, cid, ym) in lock_rows {
        if let Some(d) = dept {
            locked_by_dept.entry(d).or_default().insert(ym);
        } else if let Some(c) = cid {
            locked_by_chain.entry(c).or_default().insert(ym);
        }
    }

    let level_filter = if is_single_mode { req.level_no } else { None };
    let rows: Vec<PgRow> = sqlx::query(
        "SELECT
           pt.chain_id,
           pt.id,
           pt.batch_id,
           pt.control_limit_id,
           pt.level_no,
           pt.value,
           pt.qual_value,
           pt.z_score,
           pt.status,
           pt.source,
           pt.measured_at,
           pt.actor_name,
           pt.is_excluded,
           pt.exclude_reason,
           pt.corrective_note,
           pt.month_locked_at,
           pt.violations
         FROM unnest($2::uuid[]) WITH ORDINALITY AS sel(chain_id, ord)
         CROSS JOIN LATERAL (
           SELECT
             r.chain_id,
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
           WHERE r.tenant_id = $1 AND r.chain_id = sel.chain_id
             AND r.status <> 'PENDING'
             AND ($7::smallint IS NULL OR r.level_no = $7)
             AND r.measured_at >= ($3::date::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
             AND r.measured_at < (($4::date + 1)::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
             AND ($5::timestamptz IS NULL OR (r.measured_at, r.id) > ($5, $6))
           ORDER BY r.measured_at, r.id
           LIMIT $8
         ) AS pt
         ORDER BY sel.ord, pt.measured_at, pt.id",
    )
    .bind(tenant)
    .bind(&chain_ids)
    .bind(req.from)
    .bind(req.to)
    .bind(req.after_at)
    .bind(req.after_id)
    .bind(level_filter)
    .bind(limit + 1)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let meta_by_id: HashMap<Uuid, &ChainMeta> = metas.iter().map(|m| (m.id, m)).collect();
    let mut rows_by_chain: HashMap<Uuid, Vec<PgRow>> = HashMap::new();
    for row in rows {
        let cid: Uuid = row.try_get("chain_id").map_err(database_error)?;
        rows_by_chain.entry(cid).or_default().push(row);
    }

    let mut points_by_chain: HashMap<Uuid, Vec<ChartPoint>> = HashMap::new();
    let mut cursor_by_chain: HashMap<Uuid, Option<ChartCursor>> = HashMap::new();
    let mut referenced_limits: Vec<Uuid> = Vec::new();

    for cid in &chain_ids {
        let meta = meta_by_id[cid];
        let mut chain_rows = rows_by_chain.remove(cid).unwrap_or_default();
        let has_more = chain_rows.len() > limit as usize;
        if has_more {
            chain_rows.pop();
        }
        let points: Vec<ChartPoint> = chain_rows
            .into_iter()
            .map(|row| -> Result<ChartPoint, sqlx::Error> {
                let measured_at: DateTime<Utc> = row.try_get("measured_at")?;
                let month_locked_at: Option<DateTime<Utc>> = row.try_get("month_locked_at")?;
                let violations: DbJson<Vec<ChartViolation>> = row.try_get("violations")?;
                let period_ym = vietnam_period_ym(measured_at);
                let is_locked = month_locked_at.is_some()
                    || locked_by_chain
                        .get(cid)
                        .is_some_and(|set| set.contains(&period_ym))
                    || locked_by_dept
                        .get(&meta.test_dept)
                        .is_some_and(|set| set.contains(&period_ym))
                    || locked_by_dept
                        .get(&meta.lot_dept)
                        .is_some_and(|set| set.contains(&period_ym));
                let control_limit_id: Uuid = row.try_get("control_limit_id")?;
                Ok(ChartPoint {
                    id: row.try_get("id")?,
                    batch_id: row.try_get("batch_id")?,
                    control_limit_id,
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

        for pt in &points {
            referenced_limits.push(pt.control_limit_id);
        }
        let next_cursor = if has_more {
            points.last().map(|p| ChartCursor {
                after_at: p.measured_at,
                after_id: p.id,
            })
        } else {
            None
        };
        points_by_chain.insert(*cid, points);
        cursor_by_chain.insert(*cid, next_cursor);
    }

    referenced_limits.sort_unstable();
    referenced_limits.dedup();

    let target_rows: Vec<TargetRow> = sqlx::query_as(
        "SELECT m.chain_id, m.id, m.effective_from, m.effective_to, m.target_mean, m.target_sd,
                m.tea_percent, m.step_target
         FROM public.iqc_control_limits m
         WHERE m.tenant_id = $1 AND m.chain_id = ANY($2)
           AND (
             (m.effective_from <= $4 AND (m.effective_to IS NULL OR m.effective_to >= $3))
             OR m.id = ANY($5)
           )
         ORDER BY m.chain_id, m.effective_from, m.id",
    )
    .bind(tenant)
    .bind(&chain_ids)
    .bind(req.from)
    .bind(req.to)
    .bind(&referenced_limits)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let mut targets_by_chain: HashMap<Uuid, Vec<Target>> = HashMap::new();
    for (
        chain_id,
        id,
        effective_from,
        effective_to,
        target_mean,
        target_sd,
        tea_percent,
        step_target,
    ) in target_rows
    {
        targets_by_chain.entry(chain_id).or_default().push(Target {
            id,
            effective_from,
            effective_to,
            target_mean,
            target_sd,
            tea_percent,
            step_target: step_target.map(|s| s.0),
        });
    }

    tx.commit().await?;

    if is_single_mode {
        let meta = &metas[0];
        let targets = targets_by_chain.remove(&meta.id).unwrap_or_default();
        let points = points_by_chain.remove(&meta.id).unwrap_or_default();
        let next_cursor = cursor_by_chain.remove(&meta.id).flatten();
        return Ok(ApiResponse::ok(ChartResponse {
            chain_id: Some(meta.id),
            data_type: meta.data_type.clone(),
            unit: meta.unit.clone(),
            targets,
            points,
            next_cursor,
            series: None,
        }));
    }

    let series: Vec<ChartSeries> = metas
        .into_iter()
        .map(|meta| {
            let targets = targets_by_chain.remove(&meta.id).unwrap_or_default();
            let points = points_by_chain.remove(&meta.id).unwrap_or_default();
            let next_cursor = cursor_by_chain.remove(&meta.id).flatten();
            ChartSeries {
                chain_id: meta.id,
                equipment_id: meta.equipment_id,
                equipment_name: meta.equipment_name,
                test_id: meta.test_id,
                test_code: meta.test_code,
                test_name: meta.test_name,
                method_name: meta.method_name,
                qc_lot_id: meta.qc_lot_id,
                lot_number: meta.lot_number,
                level_no: meta.level_no,
                data_type: meta.data_type,
                unit: meta.unit,
                reset_on_lot_change: meta.reset_on_lot_change,
                targets,
                points,
                next_cursor,
            }
        })
        .collect();

    let first_chain_id = series.first().map(|s| s.chain_id);
    let first_data_type = series
        .first()
        .map(|s| s.data_type.clone())
        .unwrap_or_default();
    let first_unit = series.first().and_then(|s| s.unit.clone());

    Ok(ApiResponse::ok(ChartResponse {
        chain_id: first_chain_id,
        data_type: first_data_type,
        unit: first_unit,
        targets: Vec::new(),
        points: Vec::new(),
        next_cursor: None,
        series: Some(series),
    }))
}
