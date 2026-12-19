use crate::routes::mod015::alerts::gate;
use crate::routes::validation::ensure_validation_zero_pii_text as ensure_zero_pii_text;
use crate::{auth::require_write, state::AppState};
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    routing::{get, post, put},
};
use serde::Deserialize;
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, RoleCode, TenantContext};

#[derive(Debug, Deserialize)]
pub struct PlanInput {
    pub title: String,
    pub items_json: serde_json::Value,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/calendar/annual-plans", get(list))
        .route("/api/v1/calendar/annual-plans/{year}", put(upsert))
        .route(
            "/api/v1/calendar/annual-plans/{year}/approve",
            post(approve),
        )
}

async fn list(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<serde_json::Value>>, ApiError> {
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let rs = sqlx::query(
        "select id,plan_year,title,items_json,status,approved_by,approved_at,sha256 from public.quality_annual_plans where tenant_id=$1 order by plan_year desc",
    )
    .bind(c.tenant_id)
    .fetch_all(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let o = rs
        .iter()
        .map(|r| {
            serde_json::json!({
                "id": r.get::<Uuid, _>("id"),
                "plan_year": r.get::<i16, _>("plan_year"),
                "title": r.get::<String, _>("title"),
                "items_json": r.get::<serde_json::Value, _>("items_json"),
                "status": r.get::<String, _>("status"),
                "approved_by": r.get::<Option<Uuid>, _>("approved_by"),
                "approved_at": r.get::<Option<chrono::DateTime<chrono::Utc>>, _>("approved_at"),
                "sha256": r.get::<Option<String>, _>("sha256")
            })
        })
        .collect();
    t.commit().await?;
    Ok(ApiResponse::ok(o))
}

async fn upsert(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Path(year): Path<i16>,
    Json(i): Json<PlanInput>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&c)?;
    if !(2000..=2200).contains(&year) || i.title.trim().is_empty() {
        return Err(ApiError::validation(
            "Năm hoặc tiêu đề kế hoạch không hợp lệ.",
        ));
    }
    ensure_zero_pii_text(&i.title)?;
    ensure_zero_pii_text(&i.items_json.to_string())?;
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let id: Uuid = sqlx::query_scalar(
        "insert into public.quality_annual_plans(tenant_id,plan_year,title,items_json)values($1,$2,$3,$4)on conflict(tenant_id,plan_year)do update set title=excluded.title,items_json=excluded.items_json,updated_at=now() returning id",
    )
    .bind(c.tenant_id)
    .bind(year)
    .bind(i.title.trim())
    .bind(i.items_json)
    .fetch_one(t.tx_mut().as_mut())
    .await
    .map_err(|err| {
        if err
            .as_database_error()
            .is_some_and(|db| db.code().as_deref() == Some("42501"))
        {
            ApiError::record_locked("Kế hoạch năm đã khóa bất biến (LOCKED).")
        } else {
            ApiError::database_unavailable()
        }
    })?;
    t.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"id": id, "plan_year": year}),
    ))
}

async fn approve(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Path(year): Path<i16>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&c)?;
    if !matches!(
        c.role,
        RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::SuperAdmin
    ) {
        return Err(ApiError::forbidden());
    }
    let mut t = TenantTx::begin(&s.db, &c).await?;
    gate(&mut t, &c).await?;
    let row = sqlx::query(
        "select id,title,items_json,status from public.quality_annual_plans where tenant_id=$1 and plan_year=$2 for update",
    )
    .bind(c.tenant_id)
    .bind(year)
    .fetch_optional(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy kế hoạch."))?;
    if row.get::<String, _>("status") == "LOCKED" {
        return Err(ApiError::record_locked("Kế hoạch đã khóa."));
    }
    let canonical = serde_json::to_vec(&serde_json::json!({
        "title": row.get::<String, _>("title"),
        "items": row.get::<serde_json::Value, _>("items_json"),
        "year": year
    }))
    .map_err(|_| ApiError::internal())?;
    let hash = hex::encode(Sha256::digest(canonical));
    let id: Uuid = row.get("id");
    sqlx::query(
        "update public.quality_annual_plans set status='LOCKED',approved_by=$1,approved_at=now(),sha256=$2,updated_at=now() where tenant_id=$3 and id=$4",
    )
    .bind(c.user_id)
    .bind(hash.clone())
    .bind(c.tenant_id)
    .bind(id)
    .execute(t.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    t.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"id": id, "status": "LOCKED", "sha256": hash}),
    ))
}
