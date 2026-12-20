//! MOD-016 BI endpoints with explicit module and tenant guards.
#![forbid(unsafe_code)]

use axum::Router;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, RoleCode, TenantContext};

use crate::state::AppState;

mod clusters;
mod export;
mod management_review;
mod multi_lab;
mod qis;
mod qis_sources;
mod raw_csv;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(qis::router())
        .merge(clusters::router())
        .merge(multi_lab::router())
        .merge(export::router())
        .merge(management_review::router())
}

pub(super) async fn gate(tx: &mut TenantTx<'_>, ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_user_active()?;
    if ctx.role != RoleCode::SuperAdmin {
        ctx.ensure_lab_active()?;
    }
    let modules: Option<Vec<String>> = sqlx::query_scalar(
        "SELECT enabled_modules FROM public.tenants WHERE id=$1 AND deleted_at IS NULL",
    )
    .bind(ctx.tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    if modules.is_none_or(|items| !items.iter().any(|item| item == "MOD-016")) {
        return Err(ApiError::forbidden());
    }
    Ok(())
}

pub(super) fn can_view_financial(ctx: &TenantContext) -> bool {
    !ctx.is_viewer() && ctx.has_flag(vietqora_domain::PermissionFlag::ViewInventoryFinancial)
}

#[cfg(test)]
mod tests {
    use super::can_view_financial;
    use uuid::Uuid;
    use vietqora_domain::{LabStatus, PermissionFlag, RoleCode, ScopedPermissions, TenantContext};

    fn context(role: RoleCode, flags: Vec<PermissionFlag>) -> TenantContext {
        TenantContext {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role,
            lab_status: LabStatus::Active,
            is_active: true,
            permission_flags: flags,
            scoped_permissions: ScopedPermissions::default(),
            super_session_id: None,
        }
    }

    #[test]
    fn financial_visibility_never_includes_viewers() {
        assert!(!can_view_financial(&context(RoleCode::Viewer, vec![])));
        assert!(!can_view_financial(&context(RoleCode::Qa, vec![])));
        assert!(can_view_financial(&context(
            RoleCode::Qa,
            vec![PermissionFlag::ViewInventoryFinancial]
        )));
    }
}

#[derive(Debug, Clone, Default)]
pub(super) struct Metrics {
    pub iqc_total: i64,
    pub iqc_passed: i64,
    pub violations: i64,
    pub hard_locks: i64,
    pub eqa_open: i64,
    pub eqa_total: i64,
    pub eqa_passed: i64,
    pub capa_open: i64,
    pub capa_overdue: i64,
    pub equipment_active: i64,
    pub equipment_offline: i64,
    pub calibration_overdue: i64,
    pub expiring_lots: i64,
    pub expired_lots: i64,
    pub inventory_value: Option<i64>,
    pub validation_open: i64,
    pub validation_locked: i64,
    pub alerts_open: i64,
    pub alerts_unacknowledged: i64,
    pub cme_practice_count: i64,
    pub cme_ack_count: i64,
}

pub(super) async fn load_metrics(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
) -> Result<Metrics, ApiError> {
    let row = sqlx::query(r#"SELECT
      (SELECT count(*) FROM public.iqc_runs WHERE tenant_id=$1 AND status <> 'PENDING' AND NOT is_excluded) AS iqc_total,
      (SELECT count(*) FROM public.iqc_runs WHERE tenant_id=$1 AND status='PASS' AND NOT is_excluded) AS iqc_passed,
      (SELECT count(*) FROM public.iqc_violations WHERE tenant_id=$1 AND resolved_at IS NULL) AS violations,
      (SELECT count(DISTINCT equipment_id) FROM public.iqc_schedules WHERE tenant_id=$1 AND is_active AND hard_lock_active) AS hard_locks,
      (SELECT count(*) FROM public.eqa_rounds WHERE tenant_id=$1 AND phase NOT IN ('LOCKED','VOID')) AS eqa_open,
      (SELECT count(*) FROM public.eqa_rounds WHERE tenant_id=$1 AND phase <> 'VOID') AS eqa_total,
      (SELECT count(*) FROM public.eqa_rounds r WHERE r.tenant_id=$1 AND r.phase <> 'VOID' AND EXISTS (SELECT 1 FROM public.eqa_results x WHERE x.tenant_id=r.tenant_id AND x.round_id=r.id AND x.verdict='PASS' AND x.is_assessable)) AS eqa_passed,
      (SELECT count(*) FROM public.capa_tickets WHERE tenant_id=$1 AND status <> 'CLOSED') AS capa_open,
      (SELECT count(*) FROM public.capa_tickets WHERE tenant_id=$1 AND status <> 'CLOSED' AND (part_a_json->>'due_date') ~ '^\d{4}-\d{2}-\d{2}$' AND (part_a_json->>'due_date')::date < current_date) AS capa_overdue,
      (SELECT count(*) FROM public.equipment WHERE tenant_id=$1 AND NOT is_deleted AND status='ACTIVE') AS equipment_active,
      (SELECT count(*) FROM public.equipment WHERE tenant_id=$1 AND NOT is_deleted AND status IN ('BROKEN','MAINTENANCE')) AS equipment_offline,
      (SELECT count(*) FROM public.equipment WHERE tenant_id=$1 AND NOT is_deleted AND next_calibration_date < current_date) AS calibration_overdue,
      (SELECT count(*) FROM public.inventory_lots WHERE tenant_id=$1 AND qty_on_hand>0 AND LEAST(expiry_date,COALESCE(open_expiry_date,expiry_date)) BETWEEN current_date AND current_date+30) AS expiring_lots,
      (SELECT count(*) FROM public.inventory_lots WHERE tenant_id=$1 AND qty_on_hand>0 AND LEAST(expiry_date,COALESCE(open_expiry_date,expiry_date))<current_date) AS expired_lots,
      CASE WHEN $2 THEN (SELECT coalesce(sum(qty_on_hand*coalesce(unit_price,0)),0)::bigint FROM public.inventory_lots WHERE tenant_id=$1) ELSE NULL END AS inventory_value,
      (SELECT count(*) FROM public.validation_dossiers WHERE tenant_id=$1 AND status IN ('DRAFT','REVIEW')) AS validation_open,
      (SELECT count(*) FROM public.validation_dossiers WHERE tenant_id=$1 AND status='LOCKED') AS validation_locked,
      (SELECT count(*) FROM public.alerts WHERE tenant_id=$1 AND resolved_at IS NULL) AS alerts_open,
      (SELECT count(*) FROM public.alerts WHERE tenant_id=$1 AND resolved_at IS NULL AND acknowledged_by IS NULL) AS alerts_unacknowledged,
      (SELECT count(*) FROM public.knowledge_practice_logs WHERE tenant_id=$1) AS cme_practice_count,
      (SELECT count(*) FROM public.document_acknowledgements WHERE tenant_id=$1) AS cme_ack_count"#)
        .bind(ctx.tenant_id).bind(can_view_financial(ctx))
        .fetch_one(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let n = |key| row.get::<i64, _>(key);
    let inventory_value = if can_view_financial(ctx) {
        row.try_get("inventory_value").ok().flatten()
    } else {
        None
    };
    Ok(Metrics {
        iqc_total: n("iqc_total"),
        iqc_passed: n("iqc_passed"),
        violations: n("violations"),
        hard_locks: n("hard_locks"),
        eqa_open: n("eqa_open"),
        eqa_total: n("eqa_total"),
        eqa_passed: n("eqa_passed"),
        capa_open: n("capa_open"),
        capa_overdue: n("capa_overdue"),
        equipment_active: n("equipment_active"),
        equipment_offline: n("equipment_offline"),
        calibration_overdue: n("calibration_overdue"),
        expiring_lots: n("expiring_lots"),
        expired_lots: n("expired_lots"),
        inventory_value,
        validation_open: n("validation_open"),
        validation_locked: n("validation_locked"),
        alerts_open: n("alerts_open"),
        alerts_unacknowledged: n("alerts_unacknowledged"),
        cme_practice_count: n("cme_practice_count"),
        cme_ack_count: n("cme_ack_count"),
    })
}
