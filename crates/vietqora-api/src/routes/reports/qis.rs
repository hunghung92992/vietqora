//! MOD-016 six-pillar executive quality indicators and BI calculations.
#![forbid(unsafe_code)]

use axum::{
    Extension, Router,
    extract::{Query, State},
    routing::get,
};
use chrono::NaiveDate;
use serde::Deserialize;
use sqlx::Row;
use vietqora_calc_engine::bi::{
    CapaCause5M, EqaRoundInput, ExecutiveQiRawInput, compute_capa_pareto_5m, compute_executive_qis,
    pearson_correlation,
};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use super::qis_sources::load_period_sources;
use super::{can_view_financial, gate, load_metrics};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
struct Period {
    from: NaiveDate,
    to: NaiveDate,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/reports/qis", get(qis))
}

async fn qis(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(period): Query<Period>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    if period.from > period.to || (period.to - period.from).num_days() > 366 {
        return Err(ApiError::validation(
            "Khoảng ngày báo cáo không hợp lệ hoặc vượt 366 ngày.",
        ));
    }
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let metrics = load_metrics(&mut tx, &ctx).await?;
    let source = load_period_sources(&mut tx, &ctx, period.from, period.to).await?;
    let period_metrics = sqlx::query(
        r"SELECT (SELECT count(*) FROM public.iqc_runs WHERE tenant_id=$1 AND measured_at::date BETWEEN $2 AND $3 AND status<>'PENDING' AND NOT is_excluded) AS iqc_total, (SELECT count(*) FROM public.iqc_runs WHERE tenant_id=$1 AND measured_at::date BETWEEN $2 AND $3 AND status='PASS' AND NOT is_excluded) AS iqc_passed, (SELECT count(DISTINCT equipment_id) FROM public.iqc_hard_lock_events WHERE tenant_id=$1 AND created_at::date BETWEEN $2 AND $3 AND event_type LIKE 'LOCKED_%') AS hard_locks, (SELECT count(*) FROM public.capa_tickets WHERE tenant_id=$1 AND created_at::date BETWEEN $2 AND $3 AND status<>'CLOSED') AS capa_open, (SELECT count(*) FROM public.capa_tickets WHERE tenant_id=$1 AND created_at::date BETWEEN $2 AND $3 AND status<>'CLOSED' AND (part_a_json->>'due_date') ~ '^\d{4}-\d{2}-\d{2}$' AND (part_a_json->>'due_date')::date<current_date) AS capa_overdue",
    )
    .bind(ctx.tenant_id)
    .bind(period.from)
    .bind(period.to)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let sigma_rows = sqlx::query("SELECT sigma_val FROM public.iqc_sigma_snapshots WHERE tenant_id=$1 AND created_at::date BETWEEN $2 AND $3 AND sigma_val IS NOT NULL")
        .bind(ctx.tenant_id).bind(period.from).bind(period.to).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let sigma_values = sigma_rows
        .iter()
        .filter_map(|row| row.try_get::<f64, _>("sigma_val").ok())
        .collect::<Vec<_>>();
    let eqa_rows = sqlx::query("SELECT EXISTS(SELECT 1 FROM public.eqa_results x WHERE x.tenant_id=r.tenant_id AND x.round_id=r.id AND x.verdict='PASS' AND x.is_assessable) AS passed FROM public.eqa_rounds r WHERE r.tenant_id=$1 AND r.phase <> 'VOID' AND r.created_at::date BETWEEN $2 AND $3")
        .bind(ctx.tenant_id).bind(period.from).bind(period.to).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let eqa_rounds = eqa_rows
        .iter()
        .map(|row| EqaRoundInput {
            passed: row.get("passed"),
            is_void: false,
        })
        .collect::<Vec<_>>();
    let causes = sqlx::query("SELECT part_b_root_cause_json->>'cause_5m' AS cause FROM public.capa_tickets WHERE tenant_id=$1 AND created_at::date BETWEEN $2 AND $3")
        .bind(ctx.tenant_id).bind(period.from).bind(period.to).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let causes = causes
        .iter()
        .filter_map(|row| {
            match row
                .try_get::<Option<String>, _>("cause")
                .ok()
                .flatten()?
                .to_ascii_uppercase()
                .as_str()
            {
                "MAN" => Some(CapaCause5M::Man),
                "MACHINE" => Some(CapaCause5M::Machine),
                "MATERIAL" => Some(CapaCause5M::Material),
                "METHOD" => Some(CapaCause5M::Method),
                "ENVIRONMENT" => Some(CapaCause5M::Environment),
                "OTHER" => Some(CapaCause5M::Other),
                _ => None,
            }
        })
        .collect::<Vec<_>>();
    let corr_rows = sqlx::query("WITH sigma AS (SELECT chain_id,avg(sigma_val)::float8 AS sigma FROM public.iqc_sigma_snapshots WHERE tenant_id=$1 AND created_at::date BETWEEN $2 AND $3 AND sigma_val IS NOT NULL GROUP BY chain_id), runs AS (SELECT chain_id,avg(z_score)::float8 AS z FROM public.iqc_runs WHERE tenant_id=$1 AND measured_at::date BETWEEN $2 AND $3 AND z_score IS NOT NULL AND NOT is_excluded AND status<>'PENDING' GROUP BY chain_id) SELECT sigma.sigma,runs.z FROM sigma JOIN runs USING(chain_id) LIMIT 2000")
        .bind(ctx.tenant_id).bind(period.from).bind(period.to).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let pairs = corr_rows
        .iter()
        .filter_map(|row| {
            Some((
                row.try_get::<f64, _>("sigma").ok()?,
                row.try_get::<f64, _>("z").ok()?,
            ))
        })
        .collect::<Vec<_>>();
    tx.commit().await?;
    let include_financial = can_view_financial(&ctx);
    let input = ExecutiveQiRawInput {
        sigma_values,
        iqc_passed_runs: u32::try_from(period_metrics.get::<i64, _>("iqc_passed"))
            .unwrap_or(u32::MAX),
        iqc_total_runs: u32::try_from(period_metrics.get::<i64, _>("iqc_total"))
            .unwrap_or(u32::MAX),
        iqc_hard_lock_count: u32::try_from(period_metrics.get::<i64, _>("hard_locks"))
            .unwrap_or(u32::MAX),
        iqc_excluded_points: 0,
        eqa_rounds,
        capa_open_count: u32::try_from(period_metrics.get::<i64, _>("capa_open"))
            .unwrap_or(u32::MAX),
        capa_overdue_count: u32::try_from(period_metrics.get::<i64, _>("capa_overdue"))
            .unwrap_or(u32::MAX),
        capa_closed_on_time: u32::try_from(source.capa_closed_on_time).unwrap_or(u32::MAX),
        capa_total_closed: u32::try_from(source.capa_total_closed).unwrap_or(u32::MAX),
        equipment_scheduled_hours: (period.to - period.from).num_days().saturating_add(1) as f64
            * 24.0
            * source.equipment_count as f64,
        equipment_downtime_hours: source.equipment_downtime_minutes as f64 / 60.0,
        equipment_failure_count: u32::try_from(source.equipment_repair_count).unwrap_or(u32::MAX),
        equipment_total_repair_hours: source.equipment_repair_hours,
        equipment_active_count: u32::try_from(metrics.equipment_active).unwrap_or(u32::MAX),
        equipment_overdue_calibration_count: u32::try_from(metrics.calibration_overdue)
            .unwrap_or(u32::MAX),
        expired_or_wasted_qty: source.expired_or_wasted_qty,
        total_issued_and_wasted_qty: source.total_issued_and_wasted_qty,
        inventory_value_vnd: metrics.inventory_value.map(|v| v as f64),
        waste_cost_vnd: None,
        procurement_spend_vnd: None,
        validated_tests: u32::try_from(source.validated_tests).unwrap_or(u32::MAX),
        total_active_tests: u32::try_from(source.total_active_tests).unwrap_or(u32::MAX),
        alerts_resolved_within_sla: u32::try_from(source.alerts_resolved_within_sla)
            .unwrap_or(u32::MAX),
        total_resolved_alerts: u32::try_from(source.total_resolved_alerts).unwrap_or(u32::MAX),
        lis_disconnect_over_5m: u32::try_from(source.lis_disconnect_over_5m).unwrap_or(u32::MAX),
        include_financial,
    };
    let executive = compute_executive_qis(&input).map_err(|_| ApiError::internal())?;
    let pareto = compute_capa_pareto_5m(&causes).map_err(|_| ApiError::internal())?;
    let correlation = pearson_correlation(&pairs).map_err(|_| ApiError::internal())?;
    let mut output = serde_json::json!({
        "iqc": executive.iqc,
        "eqa": executive.eqa,
        "capa": executive.capa,
        "equipment": executive.equipment,
        "inventory": executive.inventory,
        "validation_lis_alerts": {
            "xngtsd_coverage_pct": executive.xngtsd_coverage_pct,
            "alert_sla_on_time_pct": executive.alert_sla_on_time_pct,
            "lis_disconnect_over_5m": executive.lis_disconnect_over_5m
        }
    });
    if !include_financial {
        if let Some(inventory) = output
            .get_mut("inventory")
            .and_then(serde_json::Value::as_object_mut)
        {
            inventory.remove("inventory_value_vnd");
            inventory.remove("waste_cost_vnd");
            inventory.remove("procurement_spend_vnd");
        }
    }
    Ok(ApiResponse::ok(
        serde_json::json!({"from":period.from,"to":period.to,"pillars":output,"capa_pareto_5m":pareto,"iqc_sigma_vs_zscore_correlation":correlation,"cme":{"practice_completions":metrics.cme_practice_count,"document_acknowledgements":metrics.cme_ack_count}}),
    ))
}
