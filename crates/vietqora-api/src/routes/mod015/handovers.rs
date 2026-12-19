use crate::routes::mod015::alerts::gate;
use crate::routes::validation::ensure_validation_zero_pii_text as ensure_zero_pii_text;
use crate::{
    auth::require_write,
    state::{AlertEvent, AppState},
};
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Debug, Deserialize)]
pub struct HandoverInput {
    pub department: String,
    pub shift_code: String,
    pub handover_date: chrono::NaiveDate,
    pub to_user_id: Option<Uuid>,
    pub notes: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/shift-handovers", get(list).post(create))
        .route("/api/v1/shift-handovers/{id}/confirm", post(confirm))
}

async fn list(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<serde_json::Value>>, ApiError> {
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let rs = sqlx::query(
        "select id,department,shift_code,handover_date,from_user_id,to_user_id,hard_locked_snapshot_json,pending_items_json,notes,confirmed_at from public.shift_handovers where tenant_id=$1 order by handover_date desc, created_at desc",
    )
    .bind(c.tenant_id)
    .fetch_all(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let out = rs
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.get::<Uuid, _>("id"),
                "department": r.get::<String, _>("department"),
                "shift_code": r.get::<String, _>("shift_code"),
                "handover_date": r.get::<chrono::NaiveDate, _>("handover_date"),
                "from_user_id": r.get::<Uuid, _>("from_user_id"),
                "to_user_id": r.get::<Option<Uuid>, _>("to_user_id"),
                "hard_locked_snapshot_json": r.get::<serde_json::Value, _>("hard_locked_snapshot_json"),
                "pending_items_json": r.get::<serde_json::Value, _>("pending_items_json"),
                "notes": r.get::<Option<String>, _>("notes"),
                "confirmed_at": r.get::<Option<chrono::DateTime<chrono::Utc>>, _>("confirmed_at")
            })
        })
        .collect();
    t.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn create(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Json(i): Json<HandoverInput>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&c)?;
    if let Some(notes) = i.notes.as_deref() {
        ensure_zero_pii_text(notes)?;
    }
    ensure_zero_pii_text(&i.department)?;
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let row = sqlx::query(
        r#"insert into public.shift_handovers(tenant_id,department,shift_code,handover_date,from_user_id,to_user_id,notes,hard_locked_snapshot_json,pending_items_json)
        values($1,$2,$3,$4,$5,$6,$7,
          (select coalesce(jsonb_agg(jsonb_build_object('id',e.id,'equipment_id',e.equipment_id,'reason',e.reason,'created_at',e.created_at)), '[]'::jsonb)
             from public.iqc_hard_lock_events e where e.tenant_id=$1 and e.event_type like 'LOCKED_%' and e.resolution_run_id is null),
          (select coalesce(jsonb_agg(jsonb_build_object('id',a.id,'source_module',a.source_module,'severity',a.severity,'payload_json',a.payload_json)), '[]'::jsonb)
             from public.alerts a where a.tenant_id=$1 and a.resolved_at is null)
        ) returning id, hard_locked_snapshot_json, pending_items_json"#,
    )
    .bind(c.tenant_id)
    .bind(i.department.trim())
    .bind(i.shift_code.trim())
    .bind(i.handover_date)
    .bind(c.user_id)
    .bind(i.to_user_id)
    .bind(i.notes)
    .fetch_one(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let id: Uuid = row.get("id");
    let hard_locked: serde_json::Value = row.get("hard_locked_snapshot_json");
    let pending: serde_json::Value = row.get("pending_items_json");
    t.commit().await?;
    s.alert_events.publish(AlertEvent {
        tenant_id: c.tenant_id,
        event_type: "HANDOVER_CREATED".to_owned(),
        payload: serde_json::json!({"id": id}),
    });
    Ok(ApiResponse::ok(serde_json::json!({
        "id": id,
        "hard_locked_snapshot_json": hard_locked,
        "pending_items_json": pending
    })))
}

async fn confirm(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&c)?;
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let n = sqlx::query(
        "update public.shift_handovers set to_user_id=coalesce(to_user_id,$3),confirmed_at=now(),updated_at=now() where tenant_id=$1 and id=$2 and (to_user_id=$3 or to_user_id is null) and confirmed_at is null",
    )
    .bind(c.tenant_id)
    .bind(id)
    .bind(c.user_id)
    .execute(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::conflict(
            "Bàn giao đã xác nhận hoặc không dành cho người nhận.",
        ));
    }
    t.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"id": id, "confirmed": true}),
    ))
}
