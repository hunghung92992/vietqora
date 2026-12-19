use crate::{
    auth::require_write,
    routes::mod015::alerts::gate,
    routes::mod015::scanner::{alert_source_from_module, level_to_tier},
    routes::validation::ensure_validation_zero_pii_text as ensure_zero_pii_text,
    state::AppState,
};
use axum::{Extension, Json, Router, extract::State, routing::get};
use chrono::{DateTime, Duration, Utc};
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, RoleCode, TenantContext};
use vietqora_worker::{
    ActiveAlert, AlertKind, AlertSeverity, ShiftHandoverNote, build_daily_digest,
};

#[derive(Debug, Deserialize)]
pub struct SettingsInput {
    pub email_enabled: bool,
    pub zalo_oa_enabled: bool,
    pub telegram_enabled: bool,
    pub email_endpoint: Option<String>,
    pub zalo_oa_endpoint: Option<String>,
    pub telegram_chat_id: Option<String>,
    pub quiet_hours_start_min: i16,
    pub quiet_hours_end_min: i16,
    pub daily_digest_enabled: bool,
    pub daily_digest_time_min: i16,
    pub delegations_json: serde_json::Value,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/alerts/digest-preview", get(digest_preview))
        .route(
            "/api/v1/alerts/settings",
            get(get_settings).put(update_settings),
        )
}

fn require_settings_role(ctx: &TenantContext) -> Result<(), ApiError> {
    if matches!(
        ctx.role,
        RoleCode::LabAdmin | RoleCode::Qa | RoleCode::TruongKhoa | RoleCode::SuperAdmin
    ) {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

async fn digest_preview(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let today_vn = (Utc::now() + Duration::hours(7)).date_naive();
    let rows = sqlx::query(
        "select id,source_module,severity,is_non_dismissible,escalation_level,occurrence_count,payload_json,created_at,updated_at from public.alerts where tenant_id=$1 and resolved_at is null order by created_at desc limit 50",
    )
    .bind(ctx.tenant_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let active: Vec<ActiveAlert> = rows
        .iter()
        .map(|r| {
            let p: serde_json::Value = r.get("payload_json");
            let sev = match r.get::<String, _>("severity").as_str() {
                "CRITICAL" => AlertSeverity::Critical,
                "WARNING" => AlertSeverity::High,
                _ => AlertSeverity::Low,
            };
            ActiveAlert {
                id: r.get("id"),
                tenant_id: ctx.tenant_id,
                source: alert_source_from_module(&r.get::<String, _>("source_module")),
                entity_id: p["entity_id"].as_str().unwrap_or_default().to_owned(),
                rule_code: p["rule_code"].as_str().unwrap_or_default().to_owned(),
                kind: if r.get::<bool, _>("is_non_dismissible") {
                    AlertKind::HardLock
                } else {
                    AlertKind::Violation
                },
                severity: sev,
                message: p["message"].as_str().unwrap_or("Cảnh báo").to_owned(),
                first_seen_at: r.get("created_at"),
                last_seen_at: r.get("updated_at"),
                occurrence_count: r.get::<i32, _>("occurrence_count").max(1) as u32,
                resolved_at: None,
                acknowledged_at: None,
                escalated_tier: level_to_tier(r.get("escalation_level")),
            }
        })
        .collect();
    let h_rows = sqlx::query(
        "select id,handover_date,coalesce(notes,'') as notes,confirmed_at from public.shift_handovers where tenant_id=$1 and handover_date=$2",
    )
    .bind(ctx.tenant_id)
    .bind(today_vn)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let notes: Vec<ShiftHandoverNote> = h_rows
        .iter()
        .map(|r| ShiftHandoverNote {
            id: r.get("id"),
            tenant_id: ctx.tenant_id,
            shift_date_vn: r.get("handover_date"),
            summary: r.get("notes"),
            is_closed: r.get::<Option<DateTime<Utc>>, _>("confirmed_at").is_some(),
        })
        .collect();
    tx.commit().await?;
    let digest = build_daily_digest(ctx.tenant_id, today_vn, &active, &notes)
        .map_err(|_| ApiError::pii_rejected("Bản tin chứa dữ liệu nhạy cảm."))?;
    Ok(ApiResponse::ok(
        serde_json::to_value(digest).map_err(|_| ApiError::internal())?,
    ))
}

async fn get_settings(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_settings_role(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let row = sqlx::query(
        "select tenant_id,email_enabled,zalo_oa_enabled,telegram_enabled,email_endpoint,zalo_oa_endpoint,telegram_chat_id,quiet_hours_start_min,quiet_hours_end_min,daily_digest_enabled,daily_digest_time_min,delegations_json from public.alert_channel_settings where tenant_id=$1",
    )
    .bind(ctx.tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        row.map(|r| {
            serde_json::json!({
                "tenant_id": r.get::<Uuid, _>("tenant_id"),
                "email_enabled": r.get::<bool, _>("email_enabled"),
                "zalo_oa_enabled": r.get::<bool, _>("zalo_oa_enabled"),
                "telegram_enabled": r.get::<bool, _>("telegram_enabled"),
                "email_endpoint": r.get::<Option<String>, _>("email_endpoint"),
                "zalo_oa_endpoint": r.get::<Option<String>, _>("zalo_oa_endpoint"),
                "telegram_chat_id": r.get::<Option<String>, _>("telegram_chat_id"),
                "quiet_hours_start_min": r.get::<i16, _>("quiet_hours_start_min"),
                "quiet_hours_end_min": r.get::<i16, _>("quiet_hours_end_min"),
                "daily_digest_enabled": r.get::<bool, _>("daily_digest_enabled"),
                "daily_digest_time_min": r.get::<i16, _>("daily_digest_time_min"),
                "delegations_json": r.get::<serde_json::Value, _>("delegations_json")
            })
        })
        .unwrap_or_else(|| {
            serde_json::json!({
                "tenant_id": ctx.tenant_id,
                "quiet_hours_start_min": 1320,
                "quiet_hours_end_min": 360,
                "daily_digest_enabled": true,
                "daily_digest_time_min": 450,
                "delegations_json": []
            })
        }),
    ))
}

async fn update_settings(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(i): Json<SettingsInput>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&ctx)?;
    require_settings_role(&ctx)?;
    if !(0..=1439).contains(&i.quiet_hours_start_min)
        || !(0..=1439).contains(&i.quiet_hours_end_min)
        || !(0..=1439).contains(&i.daily_digest_time_min)
    {
        return Err(ApiError::validation("Quiet Hours không hợp lệ."));
    }
    ensure_zero_pii_text(&i.delegations_json.to_string())?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let id: Uuid = sqlx::query_scalar(
        "insert into public.alert_channel_settings(tenant_id,email_enabled,zalo_oa_enabled,telegram_enabled,email_endpoint,zalo_oa_endpoint,telegram_chat_id,quiet_hours_start_min,quiet_hours_end_min,daily_digest_enabled,daily_digest_time_min,delegations_json)values($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)on conflict(tenant_id)do update set email_enabled=excluded.email_enabled,zalo_oa_enabled=excluded.zalo_oa_enabled,telegram_enabled=excluded.telegram_enabled,email_endpoint=excluded.email_endpoint,zalo_oa_endpoint=excluded.zalo_oa_endpoint,telegram_chat_id=excluded.telegram_chat_id,quiet_hours_start_min=excluded.quiet_hours_start_min,quiet_hours_end_min=excluded.quiet_hours_end_min,daily_digest_enabled=excluded.daily_digest_enabled,daily_digest_time_min=excluded.daily_digest_time_min,delegations_json=excluded.delegations_json,updated_at=now() returning tenant_id",
    )
    .bind(ctx.tenant_id)
    .bind(i.email_enabled)
    .bind(i.zalo_oa_enabled)
    .bind(i.telegram_enabled)
    .bind(i.email_endpoint)
    .bind(i.zalo_oa_endpoint)
    .bind(i.telegram_chat_id)
    .bind(i.quiet_hours_start_min)
    .bind(i.quiet_hours_end_min)
    .bind(i.daily_digest_enabled)
    .bind(i.daily_digest_time_min)
    .bind(i.delegations_json)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"tenant_id": id})))
}
