//! Super-administrator-only anonymized multi-lab benchmark.
#![forbid(unsafe_code)]

use axum::{Extension, Router, extract::State, routing::get};
use sqlx::Row;
use vietqora_calc_engine::bi::{LabBenchmarkInput, rank_multi_lab_benchmark};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, RoleCode, TenantContext};

use super::{gate, load_metrics};
use crate::{auth::require_super_admin, state::AppState};

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/reports/multi-lab", get(multi_lab))
}

async fn multi_lab(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_super_admin(&ctx)?;
    if !ctx.is_active {
        return Err(ApiError::account_disabled());
    }
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    // MOD-016 is checked against the selected tenant first. The platform-wide RLS exception is
    // deliberately scoped to this SUPER_ADMIN endpoint and reads only anonymous aggregates.
    gate(&mut tx, &ctx).await?;
    sqlx::query("SELECT set_config('app.current_tenant_id','',true), set_config('app.is_super','true',true)")
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    let rows=sqlx::query("SELECT id FROM public.tenants WHERE status='ACTIVE' AND deleted_at IS NULL AND 'MOD-016'=ANY(enabled_modules) ORDER BY code")
        .fetch_all(tx.tx_mut().as_mut()).await.map_err(|_|ApiError::database_unavailable())?;
    let mut tenant_ids = rows
        .iter()
        .map(|row| row.get::<uuid::Uuid, _>("id"))
        .collect::<Vec<_>>();
    tenant_ids.sort_unstable();
    tenant_ids.dedup();
    let mut labs = Vec::with_capacity(tenant_ids.len());
    for (index, tenant_id) in tenant_ids.iter().copied().enumerate() {
        sqlx::query("SELECT set_config('app.current_tenant_id',$1,true), set_config('app.is_super','true',true)")
            .bind(tenant_id.to_string())
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(|_| ApiError::database_unavailable())?;
        let scoped = TenantContext {
            tenant_id,
            role: RoleCode::Qa,
            permission_flags: Vec::new(),
            ..ctx.clone()
        };
        let metrics = load_metrics(&mut tx, &scoped).await?;
        let pass = if metrics.iqc_total > 0 {
            metrics.iqc_passed as f64 / metrics.iqc_total as f64 * 100.0
        } else {
            0.0
        };
        let eqa = if metrics.eqa_total > 0 {
            metrics.eqa_passed as f64 / metrics.eqa_total as f64 * 100.0
        } else {
            0.0
        };
        let score = [
            pass,
            eqa,
            (metrics.capa_open == 0) as u8 as f64 * 100.0,
            (metrics.equipment_active > 0) as u8 as f64 * 100.0,
            (metrics.expired_lots == 0) as u8 as f64 * 100.0,
            (metrics.alerts_open == 0) as u8 as f64 * 100.0,
        ];
        labs.push(LabBenchmarkInput {
            lab_code: format!("LAB-{:03}", index + 1),
            pillar_scores: score,
        });
    }
    // Restore the selected Super Lab scope before leaving the transaction.
    sqlx::query("SELECT set_config('app.current_tenant_id',$1,true), set_config('app.is_super','true',true)")
        .bind(ctx.tenant_id.to_string())
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    let result = rank_multi_lab_benchmark(true, &labs)
        .map_err(|_| ApiError::validation("Chưa có Lab ACTIVE đủ dữ liệu để đối sánh."))?;
    let value = serde_json::to_value(result).map_err(|_| ApiError::internal())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(value))
}
