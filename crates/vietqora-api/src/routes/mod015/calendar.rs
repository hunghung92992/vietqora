use crate::routes::mod015::alerts::gate;
use crate::routes::validation::ensure_validation_zero_pii_text as ensure_zero_pii_text;
use crate::{auth::require_write, state::AppState};
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    routing::{get, patch},
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};
use vietqora_worker::{CalendarItem, export_calendar_ics};

#[derive(Debug, Deserialize)]
pub struct CalendarInput {
    pub title: String,
    pub event_type: String,
    pub start_at: DateTime<Utc>,
    pub end_at: Option<DateTime<Utc>>,
    pub assignee_id: Option<Uuid>,
    pub delegated_to_id: Option<Uuid>,
    pub status: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/calendar/events", get(list).post(create))
        .route("/api/v1/calendar/events.ics", get(ics))
        .route("/api/v1/calendar/events/{id}", patch(update).delete(remove))
}

async fn list(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<serde_json::Value>>, ApiError> {
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let rs = sqlx::query(
        "select id,title,event_type,start_at,end_at,assignee_id,delegated_to_id,status from public.calendar_events where tenant_id=$1 order by start_at",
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
                "title": r.get::<String, _>("title"),
                "event_type": r.get::<String, _>("event_type"),
                "start_at": r.get::<DateTime<Utc>, _>("start_at"),
                "end_at": r.get::<Option<DateTime<Utc>>, _>("end_at"),
                "assignee_id": r.get::<Option<Uuid>, _>("assignee_id"),
                "delegated_to_id": r.get::<Option<Uuid>, _>("delegated_to_id"),
                "status": r.get::<String, _>("status")
            })
        })
        .collect();
    t.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn create(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Json(i): Json<CalendarInput>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&c)?;
    ensure_zero_pii_text(&i.title)?;
    if i.title.trim().is_empty() || i.end_at.is_some_and(|e| e < i.start_at) {
        return Err(ApiError::validation("Sự kiện lịch không hợp lệ."));
    }
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let id: Uuid = sqlx::query_scalar(
        "insert into public.calendar_events(tenant_id,title,event_type,start_at,end_at,assignee_id,delegated_to_id,status) values($1,$2,$3,$4,$5,$6,$7,coalesce($8,'OPEN')) returning id",
    )
    .bind(c.tenant_id)
    .bind(i.title.trim())
    .bind(i.event_type.trim())
    .bind(i.start_at)
    .bind(i.end_at)
    .bind(i.assignee_id)
    .bind(i.delegated_to_id)
    .bind(i.status)
    .fetch_one(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    t.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"id": id})))
}

async fn update(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    Json(i): Json<CalendarInput>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&c)?;
    ensure_zero_pii_text(&i.title)?;
    if i.title.trim().is_empty() || i.end_at.is_some_and(|e| e < i.start_at) {
        return Err(ApiError::validation("Sự kiện lịch không hợp lệ."));
    }
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let n = sqlx::query(
        "update public.calendar_events set title=$1,event_type=$2,start_at=$3,end_at=$4,assignee_id=$5,delegated_to_id=$6,status=coalesce($7,status),updated_at=now() where tenant_id=$8 and id=$9",
    )
    .bind(i.title.trim())
    .bind(i.event_type.trim())
    .bind(i.start_at)
    .bind(i.end_at)
    .bind(i.assignee_id)
    .bind(i.delegated_to_id)
    .bind(i.status)
    .bind(c.tenant_id)
    .bind(id)
    .execute(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::not_found("Không tìm thấy sự kiện lịch."));
    }
    t.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"id": id})))
}

async fn remove(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&c)?;
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let n = sqlx::query(
        "delete from public.calendar_events where tenant_id=$1 and id=$2 and status in ('OPEN','CANCELLED')",
    )
    .bind(c.tenant_id)
    .bind(id)
    .execute(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .rows_affected();
    if n == 0 {
        return Err(ApiError::conflict(
            "Chỉ được xóa sự kiện OPEN hoặc CANCELLED.",
        ));
    }
    t.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({"deleted": true})))
}

async fn ics(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
) -> Result<axum::response::Response, ApiError> {
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let rs = sqlx::query(
        "select id,title,event_type,start_at,coalesce(end_at,start_at) end_at from public.calendar_events where tenant_id=$1 order by start_at",
    )
    .bind(c.tenant_id)
    .fetch_all(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let items = rs
        .iter()
        .map(|r| CalendarItem {
            uid: r.get("id"),
            starts_at: r.get("start_at"),
            ends_at: r.get("end_at"),
            summary: r.get("title"),
            description: String::new(),
            category: r.get("event_type"),
        })
        .collect::<Vec<_>>();
    t.commit().await?;
    let body = export_calendar_ics("VIETQORA Calendar", &items)
        .map_err(|_| ApiError::pii_rejected("Lịch chứa PII."))?;
    let mut resp = axum::response::Response::new(body.into());
    resp.headers_mut().insert(
        "content-type",
        "text/calendar; charset=utf-8"
            .parse()
            .map_err(|_| ApiError::internal())?,
    );
    resp.headers_mut().insert(
        "content-disposition",
        "attachment; filename=calendar.ics"
            .parse()
            .map_err(|_| ApiError::internal())?,
    );
    resp.headers_mut().insert(
        "x-content-type-options",
        "nosniff".parse().map_err(|_| ApiError::internal())?,
    );
    Ok(resp)
}
