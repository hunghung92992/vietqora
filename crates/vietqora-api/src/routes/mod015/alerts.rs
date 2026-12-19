use crate::{
    auth::require_write,
    routes::mod015::scanner::{compute_next_escalation_level, scan_six_sources, source_dedup_key},
    state::{AlertEvent, AppState},
};
use axum::{
    Extension, Router,
    extract::{Path, Query, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, RoleCode, TenantContext};

#[derive(Debug, Deserialize)]
pub struct AlertFilter {
    pub source_module: Option<String>,
    pub severity: Option<String>,
    pub open_only: Option<bool>,
}
#[derive(Debug, Serialize)]
pub struct AlertList {
    pub alerts: Vec<serde_json::Value>,
    pub summary: serde_json::Value,
    pub unprocessed_count: i64,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/alerts", get(list_alerts))
        .route("/api/v1/alerts/sync", post(sync_alerts))
        .route("/api/v1/alerts/{id}/acknowledge", post(acknowledge))
        .route("/api/v1/alerts/{id}/resolve", post(resolve))
}

pub(crate) async fn gate(tx: &mut TenantTx<'_>, ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_user_active()?;
    if ctx.role != RoleCode::SuperAdmin {
        ctx.ensure_lab_active()?;
    }
    let modules: Option<Vec<String>> = sqlx::query_scalar(
        "select enabled_modules from public.tenants where id=$1 and deleted_at is null",
    )
    .bind(ctx.tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    if modules.is_none_or(|m| !m.iter().any(|x| x == "MOD-015")) {
        return Err(ApiError::forbidden());
    }
    Ok(())
}

async fn list_alerts(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(f): Query<AlertFilter>,
) -> Result<ApiResponse<AlertList>, ApiError> {
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let rows = sqlx::query(
        "select id,source_module,severity,is_non_dismissible,escalation_level,occurrence_count,payload_json,acknowledged_by,resolved_at,created_at,updated_at from public.alerts where tenant_id=$1 and ($2::text is null or source_module=$2) and ($3::text is null or severity=$3) and ($4::bool is not true or resolved_at is null) order by created_at desc",
    )
    .bind(ctx.tenant_id)
    .bind(f.source_module)
    .bind(f.severity)
    .bind(f.open_only)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let alerts = rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.get::<Uuid, _>("id"),
                "source_module": r.get::<String, _>("source_module"),
                "severity": r.get::<String, _>("severity"),
                "is_non_dismissible": r.get::<bool, _>("is_non_dismissible"),
                "escalation_level": r.get::<i16, _>("escalation_level"),
                "occurrence_count": r.get::<i32, _>("occurrence_count"),
                "payload_json": r.get::<serde_json::Value, _>("payload_json"),
                "acknowledged_by": r.get::<Option<Uuid>, _>("acknowledged_by"),
                "resolved_at": r.get::<Option<DateTime<Utc>>, _>("resolved_at"),
                "created_at": r.get::<DateTime<Utc>, _>("created_at"),
                "updated_at": r.get::<DateTime<Utc>, _>("updated_at")
            })
        })
        .collect::<Vec<_>>();
    let mut summary = serde_json::Map::new();
    for source in [
        "EQUIPMENT",
        "INVENTORY",
        "IQC",
        "LIS",
        "EQA",
        "CAPA_VALIDATION",
    ] {
        let cnt = alerts
            .iter()
            .filter(|a| a["source_module"] == source && a["resolved_at"].is_null())
            .count();
        summary.insert(source.to_owned(), serde_json::json!(cnt));
    }
    let unprocessed = alerts
        .iter()
        .filter(|a| a["resolved_at"].is_null() && a["acknowledged_by"].is_null())
        .count() as i64;
    tx.commit().await?;
    Ok(ApiResponse::ok(AlertList {
        alerts,
        summary: serde_json::Value::Object(summary),
        unprocessed_count: unprocessed,
    }))
}

async fn sync_alerts(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let scanned = scan_six_sources(&mut tx, ctx.tenant_id).await?;
    let now = Utc::now();
    let mut active_keys = Vec::with_capacity(scanned.len());
    let mut ids = Vec::with_capacity(scanned.len());
    for alert in scanned {
        let key = source_dedup_key(ctx.tenant_id, &alert);
        active_keys.push(key.clone());
        let row = sqlx::query(
            "insert into public.alerts(tenant_id,source_module,severity,is_non_dismissible,dedup_key,payload_json) values($1,$2,$3,$4,$5,$6) on conflict(tenant_id,dedup_key) where resolved_at is null and dedup_key is not null do update set severity=excluded.severity,is_non_dismissible=excluded.is_non_dismissible,payload_json=excluded.payload_json,occurrence_count=public.alerts.occurrence_count+1,updated_at=now() returning id,created_at,escalation_level",
        )
        .bind(ctx.tenant_id)
        .bind(alert.source_module)
        .bind(alert.severity)
        .bind(alert.is_non_dismissible)
        .bind(&key)
        .bind(serde_json::json!({"entity_id": alert.entity_id, "rule_code": alert.rule_code, "message": alert.message}))
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        let id: Uuid = row.get("id");
        let cur_lvl: i16 = row.get("escalation_level");
        let next_lvl = compute_next_escalation_level(
            ctx.tenant_id,
            alert.source_module,
            row.get("created_at"),
            cur_lvl,
            now,
        );
        if next_lvl > cur_lvl {
            sqlx::query(
                "update public.alerts set escalation_level=$1,updated_at=now() where tenant_id=$2 and id=$3",
            )
            .bind(next_lvl)
            .bind(ctx.tenant_id)
            .bind(id)
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(|_| ApiError::database_unavailable())?;
        }
        ids.push(id);
    }
    sqlx::query("select set_config('app.system_resolve_alert', 'true', true)")
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    let resolved = sqlx::query(
        "update public.alerts set resolved_at=now(),updated_at=now() where tenant_id=$1 and resolved_at is null and dedup_key is not null and not (dedup_key = any($2))",
    )
    .bind(ctx.tenant_id)
    .bind(&active_keys)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .rows_affected();
    tx.commit().await?;
    for id in &ids {
        state.alert_events.publish(AlertEvent {
            tenant_id: ctx.tenant_id,
            event_type: "ALERT_UPDATED".to_owned(),
            payload: serde_json::json!({"id": id}),
        });
    }
    Ok(ApiResponse::ok(
        serde_json::json!({"synced": ids.len(), "auto_resolved": resolved}),
    ))
}

async fn acknowledge(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let n = sqlx::query(
        "update public.alerts set acknowledged_by=$1,updated_at=now() where tenant_id=$2 and id=$3",
    )
    .bind(ctx.user_id)
    .bind(ctx.tenant_id)
    .bind(id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::not_found("Không tìm thấy cảnh báo."));
    }
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-015".into(),
            action: "ACKNOWLEDGE_ALERT".into(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({"alert_id": id, "actor_id": ctx.user_id})),
            reason: None,
            ip_addr: None,
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"id": id, "acknowledged": true}),
    ))
}

async fn resolve(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let locked: bool = sqlx::query_scalar(
        "select is_non_dismissible from public.alerts where tenant_id=$1 and id=$2",
    )
    .bind(ctx.tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy cảnh báo."))?;
    if locked {
        return Err(ApiError::hard_lock_active(
            "Cảnh báo bắt buộc chỉ được tự đóng khi xử lý xong tại nguồn.",
        ));
    }
    sqlx::query(
        "update public.alerts set resolved_at=now(),updated_at=now() where tenant_id=$1 and id=$2",
    )
    .bind(ctx.tenant_id)
    .bind(id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"id": id, "resolved": true}),
    ))
}
