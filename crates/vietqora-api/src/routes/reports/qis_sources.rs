//! Tenant-scoped source measurements for MOD-016 executive QIS.
#![forbid(unsafe_code)]

use chrono::NaiveDate;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

#[derive(Debug, Default)]
pub(super) struct PeriodSources {
    pub capa_closed_on_time: i64,
    pub capa_total_closed: i64,
    pub equipment_downtime_minutes: i64,
    pub equipment_count: i64,
    pub equipment_repair_count: i64,
    pub equipment_repair_hours: f64,
    pub expired_or_wasted_qty: f64,
    pub total_issued_and_wasted_qty: f64,
    pub validated_tests: i64,
    pub total_active_tests: i64,
    pub lis_disconnect_over_5m: i64,
    pub alerts_resolved_within_sla: i64,
    pub total_resolved_alerts: i64,
}

pub(super) async fn load_period_sources(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<PeriodSources, ApiError> {
    let row = sqlx::query(
        r#"SELECT
          (SELECT count(*) FROM public.capa_tickets c
           WHERE c.tenant_id=$1 AND c.closed_at >= $2::date AND c.closed_at < $3::date + 1
             AND (c.part_a_json->>'due_date') ~ '^\d{4}-\d{2}-\d{2}$'
             AND c.closed_at::date <= (c.part_a_json->>'due_date')::date) AS capa_on_time,
          (SELECT count(*) FROM public.capa_tickets c
           WHERE c.tenant_id=$1 AND c.closed_at >= $2::date AND c.closed_at < $3::date + 1
             AND (c.part_a_json->>'due_date') ~ '^\d{4}-\d{2}-\d{2}$') AS capa_total,
          (SELECT coalesce(sum(least(greatest(logs.minutes,0),($3-$2+1)*1440)),0)::bigint
           FROM (SELECT equipment_id,sum(greatest(downtime_minutes,0)) AS minutes
                 FROM public.equipment_maintenance_logs l
                 WHERE l.tenant_id=$1 AND coalesce(l.completed_at,l.started_at,l.reported_at,l.created_at)::date BETWEEN $2 AND $3
                 GROUP BY equipment_id) logs) AS downtime_minutes,
          (SELECT count(*) FROM public.equipment e WHERE e.tenant_id=$1 AND NOT e.is_deleted) AS equipment_count,
          (SELECT count(*) FROM public.equipment_maintenance_logs l
           WHERE l.tenant_id=$1 AND l.log_type='REPAIR' AND l.completed_at IS NOT NULL
             AND coalesce(l.completed_at,l.started_at,l.reported_at,l.created_at)::date BETWEEN $2 AND $3) AS repair_count,
          (SELECT coalesce(sum(greatest(extract(epoch FROM (l.completed_at-l.started_at))/3600.0,0)),0)::float8
           FROM public.equipment_maintenance_logs l
           WHERE l.tenant_id=$1 AND l.log_type='REPAIR' AND l.started_at IS NOT NULL AND l.completed_at IS NOT NULL
             AND coalesce(l.completed_at,l.started_at,l.reported_at,l.created_at)::date BETWEEN $2 AND $3) AS repair_hours,
          ((SELECT coalesce(sum(abs(t.qty_delta)),0) FROM public.inv_stock_transactions t
           WHERE t.tenant_id=$1 AND t.created_at::date BETWEEN $2 AND $3
             AND (t.tx_type='DISCARD' OR (t.tx_type='ADJUST' AND t.qty_delta<0)))
           + (SELECT coalesce(sum(l.qty_on_hand),0) FROM public.inventory_lots l
              WHERE l.tenant_id=$1 AND l.qty_on_hand>0
                AND least(l.expiry_date,coalesce(l.open_expiry_date,l.expiry_date)) BETWEEN $2 AND $3))::float8 AS waste_qty,
          ((SELECT coalesce(sum(abs(t.qty_delta)),0) FROM public.inv_stock_transactions t
           WHERE t.tenant_id=$1 AND t.created_at::date BETWEEN $2 AND $3 AND t.qty_delta<0
             AND (t.tx_type IN ('EXPORT','OPEN_VIAL','DISCARD') OR t.tx_type='ADJUST'))
           + (SELECT coalesce(sum(l.qty_on_hand),0) FROM public.inventory_lots l
              WHERE l.tenant_id=$1 AND l.qty_on_hand>0
                AND least(l.expiry_date,coalesce(l.open_expiry_date,l.expiry_date)) BETWEEN $2 AND $3))::float8 AS issued_waste_qty,
          (SELECT count(DISTINCT d.test_id) FROM public.validation_dossiers d
           JOIN public.test_catalogs t ON t.tenant_id=d.tenant_id AND t.id=d.test_id AND t.is_active
           WHERE d.tenant_id=$1 AND d.status='LOCKED' AND d.test_id IS NOT NULL) AS validated_tests,
          (SELECT count(*) FROM public.test_catalogs t WHERE t.tenant_id=$1 AND t.is_active) AS active_tests,
          (SELECT count(*) FROM public.lis_edge_agents a WHERE a.tenant_id=$1 AND a.status='OFFLINE'
             AND coalesce(a.last_heartbeat_at,a.created_at) < now()-interval '5 minutes') AS lis_disconnects,
          (SELECT count(*) FROM public.alerts a WHERE a.tenant_id=$1 AND a.resolved_at >= $2::date
             AND a.resolved_at < $3::date+1
             AND a.resolved_at-a.created_at <= CASE WHEN a.escalation_level>=3 THEN interval '120 minutes'
               WHEN a.escalation_level=2 THEN interval '30 minutes' ELSE interval '30 minutes' END) AS alerts_within_sla,
          (SELECT count(*) FROM public.alerts a WHERE a.tenant_id=$1 AND a.resolved_at >= $2::date
             AND a.resolved_at < $3::date+1) AS alerts_resolved"#,
    )
    .bind(ctx.tenant_id)
    .bind(from)
    .bind(to)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(PeriodSources {
        capa_closed_on_time: row.get("capa_on_time"),
        capa_total_closed: row.get("capa_total"),
        equipment_downtime_minutes: row.get("downtime_minutes"),
        equipment_count: row.get("equipment_count"),
        equipment_repair_count: row.get("repair_count"),
        equipment_repair_hours: row.get("repair_hours"),
        expired_or_wasted_qty: row.get("waste_qty"),
        total_issued_and_wasted_qty: row.get("issued_waste_qty"),
        validated_tests: row.get("validated_tests"),
        total_active_tests: row.get("active_tests"),
        lis_disconnect_over_5m: row.get("lis_disconnects"),
        alerts_resolved_within_sla: row.get("alerts_within_sla"),
        total_resolved_alerts: row.get("alerts_resolved"),
    })
}
