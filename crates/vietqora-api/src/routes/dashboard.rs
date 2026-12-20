//! Compact tenant-scoped MOD-001 dashboard summary.
#![forbid(unsafe_code)]

use std::time::Instant;

use axum::{Extension, Router, extract::State, routing::get};
use serde::Serialize;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, PermissionFlag, RoleCode, TenantContext};

use crate::state::AppState;

#[derive(Debug, Serialize)]
struct DashboardSummary {
    role_group: &'static str,
    iqc: IqcKpi,
    eqa: EqaKpi,
    capa: CapaKpi,
    equipment: EquipmentKpi,
    inventory: InventoryKpi,
    validation: ValidationKpi,
    alerts: AlertKpi,
    query_ms: u64,
}
#[derive(Debug, Serialize)]
struct IqcKpi {
    runs_today: i64,
    open_violations: i64,
    hard_locked_equipment: i64,
}
#[derive(Debug, Serialize)]
struct EqaKpi {
    open_rounds: i64,
    pass_rate_pct: Option<f64>,
}
#[derive(Debug, Serialize)]
struct CapaKpi {
    open_tickets: i64,
    overdue_tickets: i64,
}
#[derive(Debug, Serialize)]
struct EquipmentKpi {
    active: i64,
    broken_or_maintenance: i64,
    overdue_calibration: i64,
}
#[derive(Debug, Serialize)]
struct InventoryKpi {
    expiring_lots: i64,
    expired_lots: i64,
    expiring_qc_lots: i64,
    expired_qc_lots: i64,
    #[serde(skip_serializing_if = "Option::is_none")]
    inventory_value_vnd: Option<i64>,
}
#[derive(Debug, Serialize)]
struct ValidationKpi {
    draft_review: i64,
    locked: i64,
}
#[derive(Debug, Serialize)]
struct AlertKpi {
    open: i64,
    unacknowledged: i64,
    events_next_7_days: i64,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/dashboard/summary", get(summary))
}

async fn summary(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<DashboardSummary>, ApiError> {
    let started = Instant::now();
    ctx.ensure_user_active()?;
    if ctx.role != RoleCode::SuperAdmin {
        ctx.ensure_lab_active()?;
    }
    let include_financial =
        !ctx.is_viewer() && ctx.has_flag(PermissionFlag::ViewInventoryFinancial);
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    let enabled: Option<bool> = sqlx::query_scalar(
        "SELECT 'MOD-001'=ANY(enabled_modules) FROM public.tenants WHERE id=$1 AND deleted_at IS NULL",
    )
    .bind(ctx.tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    if enabled != Some(true) {
        return Err(ApiError::forbidden());
    }
    let row = sqlx::query(
        r#"SELECT
        (SELECT count(*) FROM public.iqc_runs r WHERE r.tenant_id=$1 AND r.measured_at >= date_trunc('day', now() AT TIME ZONE 'Asia/Ho_Chi_Minh') AT TIME ZONE 'Asia/Ho_Chi_Minh' AND r.measured_at < (date_trunc('day', now() AT TIME ZONE 'Asia/Ho_Chi_Minh') + interval '1 day') AT TIME ZONE 'Asia/Ho_Chi_Minh') AS iqc_today,
        (SELECT count(*) FROM public.iqc_violations v WHERE v.tenant_id=$1 AND v.resolved_at IS NULL) AS iqc_open,
        (SELECT count(DISTINCT s.equipment_id) FROM public.iqc_schedules s WHERE s.tenant_id=$1 AND s.is_active AND s.hard_lock_active) AS hard_locked,
        (SELECT count(*) FROM public.eqa_rounds e WHERE e.tenant_id=$1 AND e.phase NOT IN ('LOCKED','VOID')) AS eqa_open,
        (SELECT count(*) FROM public.capa_tickets c WHERE c.tenant_id=$1 AND c.status <> 'CLOSED') AS capa_open,
        (SELECT count(*) FROM public.capa_tickets c WHERE c.tenant_id=$1 AND c.status <> 'CLOSED' AND (c.part_a_json->>'due_date') ~ '^\d{4}-\d{2}-\d{2}$' AND (c.part_a_json->>'due_date')::date < current_date) AS capa_overdue,
        (SELECT count(*) FROM public.equipment e WHERE e.tenant_id=$1 AND NOT e.is_deleted AND e.status='ACTIVE') AS equipment_active,
        (SELECT count(*) FROM public.equipment e WHERE e.tenant_id=$1 AND NOT e.is_deleted AND e.status IN ('BROKEN','MAINTENANCE')) AS equipment_unavailable,
        (SELECT count(*) FROM public.equipment e WHERE e.tenant_id=$1 AND NOT e.is_deleted AND e.next_calibration_date IS NOT NULL AND e.next_calibration_date < current_date) AS calibration_overdue,
        (SELECT count(*) FROM public.inventory_lots l WHERE l.tenant_id=$1 AND l.qty_on_hand > 0 AND LEAST(l.expiry_date,COALESCE(l.open_expiry_date,l.expiry_date)) BETWEEN current_date AND current_date + 30) AS inventory_expiring,
        (SELECT count(*) FROM public.inventory_lots l WHERE l.tenant_id=$1 AND l.qty_on_hand > 0 AND LEAST(l.expiry_date,COALESCE(l.open_expiry_date,l.expiry_date)) < current_date) AS inventory_expired,
        (SELECT count(*) FROM public.qc_lots q WHERE q.tenant_id=$1 AND q.is_active AND NOT q.is_deleted AND CASE WHEN q.open_date IS NOT NULL THEN q.open_expiry_date ELSE q.closed_expiry_date END BETWEEN current_date AND current_date + 30) AS qc_expiring,
        (SELECT count(*) FROM public.qc_lots q WHERE q.tenant_id=$1 AND q.is_active AND NOT q.is_deleted AND CASE WHEN q.open_date IS NOT NULL THEN q.open_expiry_date ELSE q.closed_expiry_date END < current_date) AS qc_expired,
        CASE WHEN $2 THEN (SELECT coalesce(sum(l.qty_on_hand * coalesce(l.unit_price,0)),0)::bigint FROM public.inventory_lots l WHERE l.tenant_id=$1) ELSE NULL END AS inventory_value,
        (SELECT count(*) FROM public.validation_dossiers d WHERE d.tenant_id=$1 AND d.status IN ('DRAFT','REVIEW')) AS validation_draft_review,
        (SELECT count(*) FROM public.validation_dossiers d WHERE d.tenant_id=$1 AND d.status='LOCKED') AS validation_locked,
        (SELECT count(*) FROM public.alerts a WHERE a.tenant_id=$1 AND a.resolved_at IS NULL) AS alerts_open,
        (SELECT count(*) FROM public.alerts a WHERE a.tenant_id=$1 AND a.resolved_at IS NULL AND a.acknowledged_by IS NULL) AS alerts_unacknowledged,
        (SELECT count(*) FROM public.calendar_events e WHERE e.tenant_id=$1 AND e.status IN ('OPEN','IN_PROGRESS') AND e.start_at >= now() AND e.start_at < now()+interval '7 days') AS upcoming"#,
    )
    .bind(ctx.tenant_id)
    .bind(include_financial)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let eqa = sqlx::query(
        "SELECT count(*)::float8 AS total, count(*) FILTER (WHERE EXISTS (SELECT 1 FROM public.eqa_results x WHERE x.tenant_id=r.tenant_id AND x.round_id=r.id AND x.verdict='PASS' AND x.is_assessable))::float8 AS passed FROM public.eqa_rounds r WHERE r.tenant_id=$1 AND r.phase <> 'VOID'",
    )
    .bind(ctx.tenant_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let total: f64 = eqa.get("total");
    let passed: f64 = eqa.get("passed");
    tx.commit().await?;
    let number = |key| row.get::<i64, _>(key);
    let role_group = match ctx.role {
        RoleCode::LabStaff => "LAB_STAFF",
        RoleCode::Viewer => "VIEWER",
        _ => "ADMIN_QA_TK",
    };
    let result = DashboardSummary {
        role_group,
        iqc: IqcKpi {
            runs_today: number("iqc_today"),
            open_violations: number("iqc_open"),
            hard_locked_equipment: number("hard_locked"),
        },
        eqa: EqaKpi {
            open_rounds: number("eqa_open"),
            pass_rate_pct: (total > 0.0).then_some(passed / total * 100.0),
        },
        capa: CapaKpi {
            open_tickets: number("capa_open"),
            overdue_tickets: number("capa_overdue"),
        },
        equipment: EquipmentKpi {
            active: number("equipment_active"),
            broken_or_maintenance: number("equipment_unavailable"),
            overdue_calibration: number("calibration_overdue"),
        },
        inventory: InventoryKpi {
            expiring_lots: number("inventory_expiring"),
            expired_lots: number("inventory_expired"),
            expiring_qc_lots: number("qc_expiring"),
            expired_qc_lots: number("qc_expired"),
            inventory_value_vnd: if include_financial {
                row.try_get("inventory_value").ok().flatten()
            } else {
                None
            },
        },
        validation: ValidationKpi {
            draft_review: number("validation_draft_review"),
            locked: number("validation_locked"),
        },
        alerts: AlertKpi {
            open: number("alerts_open"),
            unacknowledged: number("alerts_unacknowledged"),
            events_next_7_days: number("upcoming"),
        },
        query_ms: started.elapsed().as_millis().min(u128::from(u64::MAX)) as u64,
    };
    Ok(ApiResponse::ok(result))
}
