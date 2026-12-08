//! Gói 2A — Chốt sổ tháng IQC bất biến (`Preview`, `QA Check`, `Lock`, `Reopen`, `Locks List`).
//!
//! Mọi thao tác ghi khóa tuần tự bằng `app.lock_iqc_operations`, lưu đồng thời
//! `iqc_sigma_snapshots` + `iqc_month_locks` (kèm SHA-256 `integrity_hash`) + đóng dấu
//! `iqc_runs.month_locked_at` trong một transaction nguyên tử và ghi `Audit Hash Chain`.

use std::collections::HashMap;

use axum::extract::{Extension, Query, State};
use axum::http::HeaderMap;
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::iqc::cusum;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, PermissionFlag, TenantContext};

use crate::auth::require_flag;
use crate::state::AppState;

use super::analytics::{ChainSigmaMetrics, DateWindow, SixSigmaSummary, load_chain_sigma_metrics};
use super::{
    audit_with_risk, begin, begin_read, database_error, lock_operations, locked, require_manage,
    validate_clean_text, validate_period_ym, validate_single_line_text,
};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MonthPreviewQuery {
    department: String,
    period_ym: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MonthLocksQuery {
    department: Option<String>,
    year: Option<i32>,
    status: Option<String>,
    limit: Option<i64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct QaCheckRequest {
    department: String,
    period_ym: String,
    note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MonthLockRequest {
    department: String,
    period_ym: String,
    lock_note: Option<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct MonthReopenRequest {
    department: String,
    period_ym: String,
    reason: String,
}

#[derive(Clone, Serialize)]
pub(super) struct MonthLockRecordDto {
    id: Uuid,
    department: String,
    period_ym: String,
    status: String,
    qa_checked_by: Option<Uuid>,
    qa_checked_by_name: Option<String>,
    qa_checked_at: Option<DateTime<Utc>>,
    locked_by: Option<Uuid>,
    locked_by_name: Option<String>,
    locked_at: Option<DateTime<Utc>>,
    reopened_by: Option<Uuid>,
    reopened_by_name: Option<String>,
    reopen_reason: Option<String>,
    integrity_hash: Option<String>,
    lock_note: Option<String>,
    summary_snapshot: Value,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct MonthPreviewChainItem {
    #[serde(flatten)]
    metrics: ChainSigmaMetrics,
    snapshot_status: String,
    snapshot_id: Option<Uuid>,
}

#[derive(Serialize)]
pub(super) struct MonthPeriodSummary {
    total_chains: usize,
    total_runs: i64,
    total_excluded: i64,
    total_warning: i64,
    total_reject: i64,
    unresolved_reject_count: i64,
    pending_staging_count: i64,
    total_qualitative_records: i64,
    draft_qualitative_count: i64,
    sigma_breakdown: SixSigmaSummary,
}

#[derive(Serialize)]
pub(super) struct MonthPreviewResponse {
    department: String,
    period_ym: String,
    from: NaiveDate,
    to: NaiveDate,
    lock_status: String,
    lock_record: Option<MonthLockRecordDto>,
    summary: MonthPeriodSummary,
    chains: Vec<MonthPreviewChainItem>,
}

#[derive(Serialize)]
pub(super) struct MonthActionResponse {
    lock_record: MonthLockRecordDto,
    snapshots_count: usize,
    affected_runs_count: u64,
    summary: MonthPeriodSummary,
}

#[derive(Serialize)]
pub(super) struct MonthLocksResponse {
    items: Vec<MonthLockRecordDto>,
}

async fn load_month_lock_record(
    tx: &mut TenantTx<'_>,
    department: &str,
    period_ym: &str,
) -> Result<Option<MonthLockRecordDto>, ApiError> {
    let row = sqlx::query(
        "SELECT m.id, m.department, m.period_ym, m.status,
                m.qa_checked_by, u_qa.full_name AS qa_checked_by_name, m.qa_checked_at,
                m.locked_by, u_lk.full_name AS locked_by_name, m.locked_at,
                m.reopened_by, u_ro.full_name AS reopened_by_name, m.reopen_reason,
                m.integrity_hash, m.lock_note, m.summary_snapshot_json, m.updated_at
         FROM public.iqc_month_locks m
         LEFT JOIN public.users u_qa ON u_qa.id = m.qa_checked_by
         LEFT JOIN public.users u_lk ON u_lk.id = m.locked_by
         LEFT JOIN public.users u_ro ON u_ro.id = m.reopened_by
         WHERE m.tenant_id = $1 AND m.department = $2 AND m.period_ym = $3",
    )
    .bind(tx.tenant_id())
    .bind(department)
    .bind(period_ym)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    Ok(row.map(|r| MonthLockRecordDto {
        id: r.get("id"),
        department: r.get("department"),
        period_ym: r.get("period_ym"),
        status: r.get("status"),
        qa_checked_by: r.get("qa_checked_by"),
        qa_checked_by_name: r.get("qa_checked_by_name"),
        qa_checked_at: r.get("qa_checked_at"),
        locked_by: r.get("locked_by"),
        locked_by_name: r.get("locked_by_name"),
        locked_at: r.get("locked_at"),
        reopened_by: r.get("reopened_by"),
        reopened_by_name: r.get("reopened_by_name"),
        reopen_reason: r.get("reopen_reason"),
        integrity_hash: r.get("integrity_hash"),
        lock_note: r.get("lock_note"),
        summary_snapshot: r.get("summary_snapshot_json"),
        updated_at: r.get("updated_at"),
    }))
}

async fn load_period_counts(
    tx: &mut TenantTx<'_>,
    department: &str,
    window: &DateWindow,
) -> Result<(i64, i64, i64, i64), ApiError> {
    let tenant_id = tx.tenant_id();
    let start_utc = window.start_utc();
    let end_utc = window.end_exclusive_utc();

    let (pending_runs, unresolved_reject): (i64, i64) = sqlx::query_as(
        "SELECT
           COUNT(*) FILTER (WHERE r.status = 'PENDING')::bigint,
           COUNT(*) FILTER (
             WHERE r.status = 'REJECT'
               AND NOT r.is_excluded
               AND COALESCE(btrim(r.corrective_note), '') = ''
               AND NOT EXISTS (
                 SELECT 1 FROM public.iqc_violations v
                 WHERE (v.tenant_id, v.run_id) = (r.tenant_id, r.id)
                   AND v.capa_ticket_id IS NOT NULL
               )
           )::bigint
         FROM public.iqc_runs r
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (r.tenant_id, r.chain_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE r.tenant_id = $1
           AND (t.department = $2 OR l.department = $2)
           AND r.measured_at >= $3 AND r.measured_at < $4",
    )
    .bind(tenant_id)
    .bind(department)
    .bind(start_utc)
    .bind(end_utc)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let pending_staged: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint
         FROM public.iqc_staged_points sp
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (sp.tenant_id, sp.chain_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE sp.tenant_id = $1
           AND sp.approved_run_id IS NULL
           AND (t.department = $2 OR l.department = $2)
           AND sp.measured_at >= $3 AND sp.measured_at < $4",
    )
    .bind(tenant_id)
    .bind(department)
    .bind(start_utc)
    .bind(end_utc)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let pending_staging = pending_runs + pending_staged;

    let (total_qual, draft_qual): (i64, i64) = sqlx::query_as(
        "SELECT
           COUNT(*)::bigint,
           COUNT(*) FILTER (WHERE approval_status = 'DRAFT')::bigint
         FROM public.iqc_qualitative_records
         WHERE tenant_id = $1
           AND department = $2
           AND performed_date >= $3 AND performed_date <= $4",
    )
    .bind(tenant_id)
    .bind(department)
    .bind(window.from)
    .bind(window.to)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    Ok((pending_staging, unresolved_reject, total_qual, draft_qual))
}

fn build_period_summary(
    metrics: &[ChainSigmaMetrics],
    pending_staging_count: i64,
    unresolved_reject_count: i64,
    total_qualitative_records: i64,
    draft_qualitative_count: i64,
) -> MonthPeriodSummary {
    let mut total_runs = 0i64;
    let mut total_excluded = 0i64;
    let mut total_warning = 0i64;
    let mut total_reject = 0i64;
    for m in metrics {
        total_runs += m.n as i64;
        total_excluded += m.n_excluded as i64;
        total_warning += m.n_warning as i64;
        total_reject += m.n_reject as i64;
    }
    MonthPeriodSummary {
        total_chains: metrics.len(),
        total_runs,
        total_excluded,
        total_warning,
        total_reject,
        unresolved_reject_count,
        pending_staging_count,
        total_qualitative_records,
        draft_qualitative_count,
        sigma_breakdown: SixSigmaSummary::from_items(metrics),
    }
}

fn build_cusum_snapshot(z_scores: &[f64]) -> Value {
    if z_scores.is_empty() {
        return json!({
            "k": cusum::DEFAULT_K,
            "h": cusum::DEFAULT_H,
            "total_points": 0,
            "pos_shift_count": 0,
            "neg_shift_count": 0,
            "max_s_h": 0.0,
            "max_s_l": 0.0,
        });
    }
    match cusum::tabular_cusum(z_scores, cusum::DEFAULT_K, cusum::DEFAULT_H) {
        Ok(pts) => {
            let pos = pts.iter().filter(|p| p.pos_shift).count();
            let neg = pts.iter().filter(|p| p.neg_shift).count();
            let max_h = pts.iter().map(|p| p.s_pos).fold(0.0_f64, f64::max);
            let max_l = pts.iter().map(|p| p.s_neg).fold(0.0_f64, f64::max);
            json!({
                "k": cusum::DEFAULT_K,
                "h": cusum::DEFAULT_H,
                "total_points": pts.len(),
                "pos_shift_count": pos,
                "neg_shift_count": neg,
                "max_s_h": if max_h.is_finite() { max_h } else { 0.0 },
                "max_s_l": if max_l.is_finite() { max_l } else { 0.0 },
            })
        }
        Err(_) => json!({
            "k": cusum::DEFAULT_K,
            "h": cusum::DEFAULT_H,
            "total_points": 0,
        }),
    }
}

async fn upsert_sigma_snapshots(
    tx: &mut TenantTx<'_>,
    period_ym: &str,
    metrics: &[ChainSigmaMetrics],
    z_by_chain: &HashMap<Uuid, Vec<f64>>,
    approval_status: &str,
    actor_id: Uuid,
    now: DateTime<Utc>,
) -> Result<usize, ApiError> {
    let tenant_id = tx.tenant_id();
    let is_lock = approval_status == "LOCKED";

    for m in metrics {
        let cusum_val = build_cusum_snapshot(
            z_by_chain
                .get(&m.chain_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]),
        );
        let mean_val = m.observed_mean.filter(|v| v.is_finite());
        let sd_val = m.observed_sd.filter(|v| v.is_finite() && *v >= 0.0);
        let cv_pct = m.cv_percent.filter(|v| v.is_finite() && *v >= 0.0);
        let bias_pct = m.bias_percent.filter(|v| v.is_finite());
        let te_pct = m.te_percent.filter(|v| v.is_finite() && *v >= 0.0);
        let tea_pct = m.tea_percent.filter(|v| v.is_finite() && *v > 0.0);
        let sigma_val = m.sigma.filter(|v| v.is_finite());

        sqlx::query(
            "INSERT INTO public.iqc_sigma_snapshots (
               tenant_id, chain_id, period_ym, n_points, n_excluded,
               mean_val, sd_val, cv_pct, bias_pct, te_pct, tea_pct,
               sigma_val, sigma_reason, sigma_tier, recommended_rules, cusum_json,
               approval_status, qa_checked_by, qa_checked_at, approved_by, locked_at, updated_at
             ) VALUES (
               $1, $2, $3, $4, $5,
               $6, $7, $8, $9, $10, $11,
               $12, $13, $14, $15, $16,
               $17, $18, $19, $20, $21, $19
             )
             ON CONFLICT (tenant_id, chain_id, period_ym) DO UPDATE SET
               n_points = EXCLUDED.n_points,
               n_excluded = EXCLUDED.n_excluded,
               mean_val = EXCLUDED.mean_val,
               sd_val = EXCLUDED.sd_val,
               cv_pct = EXCLUDED.cv_pct,
               bias_pct = EXCLUDED.bias_pct,
               te_pct = EXCLUDED.te_pct,
               tea_pct = EXCLUDED.tea_pct,
               sigma_val = EXCLUDED.sigma_val,
               sigma_reason = EXCLUDED.sigma_reason,
               sigma_tier = EXCLUDED.sigma_tier,
               recommended_rules = EXCLUDED.recommended_rules,
               cusum_json = EXCLUDED.cusum_json,
               approval_status = EXCLUDED.approval_status,
               qa_checked_by = CASE
                 WHEN $22 THEN COALESCE(public.iqc_sigma_snapshots.qa_checked_by, EXCLUDED.qa_checked_by)
                 ELSE EXCLUDED.qa_checked_by
               END,
               qa_checked_at = CASE
                 WHEN $22 THEN COALESCE(public.iqc_sigma_snapshots.qa_checked_at, EXCLUDED.qa_checked_at)
                 ELSE EXCLUDED.qa_checked_at
               END,
               approved_by = CASE WHEN $22 THEN EXCLUDED.approved_by ELSE public.iqc_sigma_snapshots.approved_by END,
               locked_at = CASE WHEN $22 THEN EXCLUDED.locked_at ELSE public.iqc_sigma_snapshots.locked_at END,
               updated_at = EXCLUDED.updated_at
             WHERE public.iqc_sigma_snapshots.approval_status <> 'LOCKED'",
        )
        .bind(tenant_id)
        .bind(m.chain_id)
        .bind(period_ym)
        .bind(m.n as i32)
        .bind(m.n_excluded as i32)
        .bind(mean_val)
        .bind(sd_val)
        .bind(cv_pct)
        .bind(bias_pct)
        .bind(te_pct)
        .bind(tea_pct)
        .bind(sigma_val)
        .bind(&m.sigma_reason)
        .bind(&m.sigma_tier)
        .bind(&m.recommendation.rules)
        .bind(cusum_val)
        .bind(approval_status)
        .bind(actor_id)
        .bind(now)
        .bind(is_lock.then_some(actor_id))
        .bind(is_lock.then_some(now))
        .bind(is_lock)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
    }

    Ok(metrics.len())
}

// =============================================================================
// 1) GET /api/v1/iqc/months/preview
// =============================================================================

pub(super) async fn preview(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<MonthPreviewQuery>,
) -> Result<ApiResponse<MonthPreviewResponse>, ApiError> {
    let department = validate_single_line_text(&req.department, "Khoa/phòng", 1, 64)?;
    let period_ym = req.period_ym.trim().to_owned();
    let (from, to) = validate_period_ym(&period_ym)?;
    let window = DateWindow {
        from,
        to,
        period_ym: Some(period_ym.clone()),
    };

    let mut tx = begin_read(&state, &ctx).await?;
    let lock_record = load_month_lock_record(&mut tx, &department, &period_ym).await?;
    let (metrics, _) = load_chain_sigma_metrics(
        &mut tx,
        &window,
        Some(&department),
        None,
        None,
        None,
        None,
        true,
    )
    .await?;

    let (pending_staging, unresolved_reject, total_qual, draft_qual) =
        load_period_counts(&mut tx, &department, &window).await?;

    let chain_ids: Vec<Uuid> = metrics.iter().map(|m| m.chain_id).collect();
    let mut snapshot_map: HashMap<Uuid, (Uuid, String)> = HashMap::new();
    if !chain_ids.is_empty() {
        let rows: Vec<(Uuid, Uuid, String)> = sqlx::query_as(
            "SELECT chain_id, id, approval_status
             FROM public.iqc_sigma_snapshots
             WHERE tenant_id = $1 AND period_ym = $2 AND chain_id = ANY($3)",
        )
        .bind(tx.tenant_id())
        .bind(&period_ym)
        .bind(&chain_ids)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        for (cid, sid, status) in rows {
            snapshot_map.insert(cid, (sid, status));
        }
    }
    tx.commit().await?;

    let summary = build_period_summary(
        &metrics,
        pending_staging,
        unresolved_reject,
        total_qual,
        draft_qual,
    );
    let lock_status = lock_record
        .as_ref()
        .map(|r| r.status.clone())
        .unwrap_or_else(|| "OPEN".to_owned());

    let chains = metrics
        .into_iter()
        .map(|m| {
            let (snapshot_id, snapshot_status) = snapshot_map
                .get(&m.chain_id)
                .map(|(sid, st)| (Some(*sid), st.clone()))
                .unwrap_or_else(|| (None, "OPEN".to_owned()));
            MonthPreviewChainItem {
                metrics: m,
                snapshot_status,
                snapshot_id,
            }
        })
        .collect();

    Ok(ApiResponse::ok(MonthPreviewResponse {
        department,
        period_ym,
        from,
        to,
        lock_status,
        lock_record,
        summary,
        chains,
    }))
}

// =============================================================================
// 2) GET /api/v1/iqc/months/locks
// =============================================================================

pub(super) async fn list_locks(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<MonthLocksQuery>,
) -> Result<ApiResponse<MonthLocksResponse>, ApiError> {
    let department = match req.department.as_deref() {
        Some(raw) => Some(validate_single_line_text(raw, "Khoa/phòng", 1, 64)?),
        None => None,
    };
    if let Some(year) = req.year
        && !(2000..=2100).contains(&year)
    {
        return Err(ApiError::validation("Năm lọc phải từ 2000 đến 2100."));
    }
    if let Some(ref st) = req.status
        && !matches!(st.as_str(), "OPEN" | "LOCKED" | "REOPENED")
    {
        return Err(ApiError::validation(
            "Trạng thái chốt sổ phải là OPEN, LOCKED hoặc REOPENED.",
        ));
    }
    let limit = req.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) {
        return Err(ApiError::validation("Giới hạn bản ghi từ 1 đến 200."));
    }

    let year_prefix = req.year.map(|y| format!("{y:04}-%"));
    let mut tx = begin_read(&state, &ctx).await?;
    let rows = sqlx::query(
        "SELECT m.id, m.department, m.period_ym, m.status,
                m.qa_checked_by, u_qa.full_name AS qa_checked_by_name, m.qa_checked_at,
                m.locked_by, u_lk.full_name AS locked_by_name, m.locked_at,
                m.reopened_by, u_ro.full_name AS reopened_by_name, m.reopen_reason,
                m.integrity_hash, m.lock_note, m.summary_snapshot_json, m.updated_at
         FROM public.iqc_month_locks m
         LEFT JOIN public.users u_qa ON u_qa.id = m.qa_checked_by
         LEFT JOIN public.users u_lk ON u_lk.id = m.locked_by
         LEFT JOIN public.users u_ro ON u_ro.id = m.reopened_by
         WHERE m.tenant_id = $1
           AND ($2::text IS NULL OR m.department = $2)
           AND ($3::text IS NULL OR m.period_ym LIKE $3)
           AND ($4::text IS NULL OR m.status = $4)
         ORDER BY m.period_ym DESC, m.department ASC
         LIMIT $5",
    )
    .bind(tx.tenant_id())
    .bind(department.as_deref())
    .bind(year_prefix.as_deref())
    .bind(req.status.as_deref())
    .bind(limit)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(|r| MonthLockRecordDto {
            id: r.get("id"),
            department: r.get("department"),
            period_ym: r.get("period_ym"),
            status: r.get("status"),
            qa_checked_by: r.get("qa_checked_by"),
            qa_checked_by_name: r.get("qa_checked_by_name"),
            qa_checked_at: r.get("qa_checked_at"),
            locked_by: r.get("locked_by"),
            locked_by_name: r.get("locked_by_name"),
            locked_at: r.get("locked_at"),
            reopened_by: r.get("reopened_by"),
            reopened_by_name: r.get("reopened_by_name"),
            reopen_reason: r.get("reopen_reason"),
            integrity_hash: r.get("integrity_hash"),
            lock_note: r.get("lock_note"),
            summary_snapshot: r.get("summary_snapshot_json"),
            updated_at: r.get("updated_at"),
        })
        .collect();

    Ok(ApiResponse::ok(MonthLocksResponse { items }))
}

// =============================================================================
// 3) POST /api/v1/iqc/months/qa-check
// =============================================================================

pub(super) async fn qa_check(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<QaCheckRequest>,
) -> Result<ApiResponse<MonthActionResponse>, ApiError> {
    require_manage(&ctx)?;
    let department = validate_single_line_text(&req.department, "Khoa/phòng", 1, 64)?;
    let period_ym = req.period_ym.trim().to_owned();
    let (from, to) = validate_period_ym(&period_ym)?;
    let note = match req.note.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Ghi chú QA", 1, 1000)?)
        }
        _ => None,
    };
    let window = DateWindow {
        from,
        to,
        period_ym: Some(period_ym.clone()),
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();
    let now = Utc::now();

    let existing_status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM public.iqc_month_locks
         WHERE tenant_id = $1 AND department = $2 AND period_ym = $3 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(&period_ym)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if existing_status.as_deref() == Some("LOCKED") {
        return Err(locked());
    }

    let (metrics, z_by_chain) = load_chain_sigma_metrics(
        &mut tx,
        &window,
        Some(&department),
        None,
        None,
        None,
        None,
        true,
    )
    .await?;
    let (pending_staging, unresolved_reject, total_qual, draft_qual) =
        load_period_counts(&mut tx, &department, &window).await?;
    let summary = build_period_summary(
        &metrics,
        pending_staging,
        unresolved_reject,
        total_qual,
        draft_qual,
    );
    let summary_json = serde_json::to_value(&summary).map_err(|_| ApiError::internal())?;

    let snapshots_count = upsert_sigma_snapshots(
        &mut tx,
        &period_ym,
        &metrics,
        &z_by_chain,
        "QA_CHECKED",
        ctx.user_id,
        now,
    )
    .await?;

    sqlx::query(
        "INSERT INTO public.iqc_month_locks (
           tenant_id, department, period_ym, status,
           qa_checked_by, qa_checked_at, lock_note, summary_snapshot_json, updated_at
         ) VALUES ($1, $2, $3, 'OPEN', $4, $5, $6, $7, $5)
         ON CONFLICT (tenant_id, department, period_ym) DO UPDATE SET
           qa_checked_by = EXCLUDED.qa_checked_by,
           qa_checked_at = EXCLUDED.qa_checked_at,
           lock_note = COALESCE(EXCLUDED.lock_note, public.iqc_month_locks.lock_note),
           summary_snapshot_json = EXCLUDED.summary_snapshot_json,
           updated_at = EXCLUDED.updated_at",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(&period_ym)
    .bind(ctx.user_id)
    .bind(now)
    .bind(note.as_deref())
    .bind(&summary_json)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let lock_record = load_month_lock_record(&mut tx, &department, &period_ym)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_MONTH_QA_CHECK",
        false,
        note.clone(),
        existing_status.map(|st| json!({ "status": st })),
        json!({
            "lock_id": lock_record.id,
            "department": department,
            "period_ym": period_ym,
            "snapshots_count": snapshots_count,
            "summary": summary_json,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(MonthActionResponse {
        lock_record,
        snapshots_count,
        affected_runs_count: 0,
        summary,
    }))
}

// =============================================================================
// 4) POST /api/v1/iqc/months/lock
// =============================================================================

pub(super) async fn lock_month(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<MonthLockRequest>,
) -> Result<ApiResponse<MonthActionResponse>, ApiError> {
    require_manage(&ctx)?;
    let department = validate_single_line_text(&req.department, "Khoa/phòng", 1, 64)?;
    let period_ym = req.period_ym.trim().to_owned();
    let (from, to) = validate_period_ym(&period_ym)?;
    let lock_note = match req.lock_note.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Ghi chú chốt sổ", 1, 1000)?)
        }
        _ => None,
    };
    let window = DateWindow {
        from,
        to,
        period_ym: Some(period_ym.clone()),
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();
    let now = Utc::now();

    let existing_status: Option<String> = sqlx::query_scalar(
        "SELECT status FROM public.iqc_month_locks
         WHERE tenant_id = $1 AND department = $2 AND period_ym = $3 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(&period_ym)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if existing_status.as_deref() == Some("LOCKED") {
        return Err(locked());
    }

    let (pending_staging, unresolved_reject, total_qual, draft_qual) =
        load_period_counts(&mut tx, &department, &window).await?;
    if pending_staging > 0 {
        return Err(ApiError::conflict(
            "Còn kết quả nội kiểm đang chờ duyệt (PENDING) trong kỳ, vui lòng xử lý trước khi chốt sổ.",
        ));
    }

    let (metrics, z_by_chain) = load_chain_sigma_metrics(
        &mut tx,
        &window,
        Some(&department),
        None,
        None,
        None,
        None,
        true,
    )
    .await?;

    let summary = build_period_summary(
        &metrics,
        pending_staging,
        unresolved_reject,
        total_qual,
        draft_qual,
    );
    let summary_json = serde_json::to_value(&summary).map_err(|_| ApiError::internal())?;

    // Tạo dấu vân tay toàn vẹn SHA-256 trên danh sách điểm thực tế + bản chụp Six Sigma của kỳ.
    type RunDigestRow = (Uuid, Option<f64>, Option<String>, String, bool);
    let run_digests: Vec<RunDigestRow> = sqlx::query_as(
        "SELECT r.id, r.value, r.qual_value, r.status, r.is_excluded
         FROM public.iqc_runs r
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (r.tenant_id, r.chain_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE r.tenant_id = $1
           AND (t.department = $2 OR l.department = $2)
           AND r.measured_at >= $3 AND r.measured_at < $4
         ORDER BY r.measured_at ASC, r.id ASC",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(window.start_utc())
    .bind(window.end_exclusive_utc())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let hash_payload = json!({
        "tenant_id": tenant_id,
        "department": department,
        "period_ym": period_ym,
        "locked_by": ctx.user_id,
        "locked_at": now,
        "runs": run_digests,
        "snapshots": metrics.iter().map(|m| json!({
            "chain_id": m.chain_id,
            "n": m.n,
            "n_excluded": m.n_excluded,
            "mean": m.observed_mean,
            "sd": m.observed_sd,
            "cv_percent": m.cv_percent,
            "bias_percent": m.bias_percent,
            "tea_percent": m.tea_percent,
            "sigma": m.sigma,
            "sigma_reason": m.sigma_reason,
        })).collect::<Vec<_>>(),
    });
    let integrity_hash = hex::encode(Sha256::digest(hash_payload.to_string().as_bytes()));

    let snapshots_count = upsert_sigma_snapshots(
        &mut tx,
        &period_ym,
        &metrics,
        &z_by_chain,
        "LOCKED",
        ctx.user_id,
        now,
    )
    .await?;

    sqlx::query(
        "INSERT INTO public.iqc_month_locks (
           tenant_id, department, period_ym, status,
           qa_checked_by, qa_checked_at, locked_by, locked_at,
           integrity_hash, lock_note, summary_snapshot_json, updated_at
         ) VALUES ($1, $2, $3, 'LOCKED', $4, $5, $4, $5, $6, $7, $8, $5)
         ON CONFLICT (tenant_id, department, period_ym) DO UPDATE SET
           status = 'LOCKED',
           qa_checked_by = COALESCE(public.iqc_month_locks.qa_checked_by, EXCLUDED.qa_checked_by),
           qa_checked_at = COALESCE(public.iqc_month_locks.qa_checked_at, EXCLUDED.qa_checked_at),
           locked_by = EXCLUDED.locked_by,
           locked_at = EXCLUDED.locked_at,
           integrity_hash = EXCLUDED.integrity_hash,
           lock_note = COALESCE(EXCLUDED.lock_note, public.iqc_month_locks.lock_note),
           summary_snapshot_json = EXCLUDED.summary_snapshot_json,
           updated_at = EXCLUDED.updated_at",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(&period_ym)
    .bind(ctx.user_id)
    .bind(now)
    .bind(&integrity_hash)
    .bind(lock_note.as_deref())
    .bind(&summary_json)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    // Đóng dấu bất biến month_locked_at cho toàn bộ điểm IQC thuộc khoa trong kỳ.
    let updated = sqlx::query(
        "UPDATE public.iqc_runs r
         SET month_locked_at = $5, updated_at = $5
         FROM public.iqc_chains c
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE (r.tenant_id, r.chain_id) = (c.tenant_id, c.id)
           AND r.tenant_id = $1
           AND (t.department = $2 OR l.department = $2)
           AND r.measured_at >= $3 AND r.measured_at < $4
           AND r.month_locked_at IS NULL",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(window.start_utc())
    .bind(window.end_exclusive_utc())
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .rows_affected();

    let lock_record = load_month_lock_record(&mut tx, &department, &period_ym)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_MONTH_LOCK",
        true,
        lock_note,
        existing_status.map(|st| json!({ "status": st })),
        json!({
            "lock_id": lock_record.id,
            "department": department,
            "period_ym": period_ym,
            "integrity_hash": integrity_hash,
            "snapshots_count": snapshots_count,
            "locked_runs_count": updated,
            "summary": summary_json,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(MonthActionResponse {
        lock_record,
        snapshots_count,
        affected_runs_count: updated,
        summary,
    }))
}

// =============================================================================
// 5) POST /api/v1/iqc/months/reopen
// =============================================================================

pub(super) async fn reopen_month(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<MonthReopenRequest>,
) -> Result<ApiResponse<MonthActionResponse>, ApiError> {
    require_manage(&ctx)?;
    require_flag(&ctx, PermissionFlag::ReopenLockedPeriod)?;
    let department = validate_single_line_text(&req.department, "Khoa/phòng", 1, 64)?;
    let period_ym = req.period_ym.trim().to_owned();
    let (from, to) = validate_period_ym(&period_ym)?;
    let reason = validate_clean_text(&req.reason, "Lý do mở lại kỳ chốt sổ", 5, 1000)?;
    let window = DateWindow {
        from,
        to,
        period_ym: Some(period_ym.clone()),
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();
    let now = Utc::now();

    let existing: Option<(Uuid, String, Option<String>)> = sqlx::query_as(
        "SELECT id, status, integrity_hash
         FROM public.iqc_month_locks
         WHERE tenant_id = $1 AND department = $2 AND period_ym = $3 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(&period_ym)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let (lock_id, status, prev_hash) =
        existing.ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ chốt sổ tháng này."))?;
    if status != "LOCKED" {
        return Err(ApiError::conflict(
            "Kỳ nội kiểm hiện không ở trạng thái đã chốt sổ (LOCKED).",
        ));
    }

    sqlx::query(
        "UPDATE public.iqc_month_locks
         SET status = 'REOPENED', reopened_by = $4, reopen_reason = $5, updated_at = $6
         WHERE tenant_id = $1 AND department = $2 AND period_ym = $3",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(&period_ym)
    .bind(ctx.user_id)
    .bind(&reason)
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    // Chỉ mở lại snapshot của các chuỗi thuộc khoa này mà không bị khoa khác còn đang LOCKED ràng buộc.
    let reopened_snapshots = sqlx::query(
        "UPDATE public.iqc_sigma_snapshots s
         SET approval_status = 'OPEN', locked_at = NULL, updated_at = $4
         FROM public.iqc_chains c
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE (s.tenant_id, s.chain_id) = (c.tenant_id, c.id)
           AND s.tenant_id = $1
           AND s.period_ym = $2
           AND s.approval_status = 'LOCKED'
           AND (t.department = $3 OR l.department = $3)
           AND NOT EXISTS (
             SELECT 1 FROM public.iqc_month_locks other_m
             WHERE other_m.tenant_id = s.tenant_id
               AND other_m.period_ym = s.period_ym
               AND other_m.status = 'LOCKED'
               AND other_m.department IN (t.department, l.department)
           )",
    )
    .bind(tenant_id)
    .bind(&period_ym)
    .bind(&department)
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .rows_affected();

    // Chỉ gỡ dấu month_locked_at cho các điểm không còn bị khóa bởi khoa liên quan khác.
    let reopened_runs = sqlx::query(
        "UPDATE public.iqc_runs r
         SET month_locked_at = NULL, updated_at = $5
         FROM public.iqc_chains c
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE (r.tenant_id, r.chain_id) = (c.tenant_id, c.id)
           AND r.tenant_id = $1
           AND (t.department = $2 OR l.department = $2)
           AND r.measured_at >= $3 AND r.measured_at < $4
           AND r.month_locked_at IS NOT NULL
           AND NOT app.iqc_period_is_locked(r.tenant_id, r.chain_id, r.measured_at)",
    )
    .bind(tenant_id)
    .bind(&department)
    .bind(window.start_utc())
    .bind(window.end_exclusive_utc())
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .rows_affected();

    let (metrics, _) = load_chain_sigma_metrics(
        &mut tx,
        &window,
        Some(&department),
        None,
        None,
        None,
        None,
        true,
    )
    .await?;
    let (pending_staging, unresolved_reject, total_qual, draft_qual) =
        load_period_counts(&mut tx, &department, &window).await?;
    let summary = build_period_summary(
        &metrics,
        pending_staging,
        unresolved_reject,
        total_qual,
        draft_qual,
    );

    let lock_record = load_month_lock_record(&mut tx, &department, &period_ym)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_MONTH_REOPEN",
        true,
        Some(reason.clone()),
        Some(json!({
            "lock_id": lock_id,
            "status": status,
            "integrity_hash": prev_hash,
        })),
        json!({
            "lock_id": lock_record.id,
            "department": department,
            "period_ym": period_ym,
            "status": "REOPENED",
            "reopen_reason": reason,
            "reopened_snapshots_count": reopened_snapshots,
            "reopened_runs_count": reopened_runs,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(MonthActionResponse {
        lock_record,
        snapshots_count: reopened_snapshots as usize,
        affected_runs_count: reopened_runs,
        summary,
    }))
}
