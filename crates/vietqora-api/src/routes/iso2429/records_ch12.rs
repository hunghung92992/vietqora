use super::records_ch04_07::begin;
use super::records_ch10::{YearQuery, check_evidence, check_year, fetch_json};
use super::support::{audit, clean_text, constraint_error};
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Query, State},
    http::HeaderMap,
    routing::get,
};
use chrono::{DateTime, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Deserialize)]
struct EnvIn {
    fiscal_year: i32,
    location_code: String,
    measured_at: DateTime<Utc>,
    temperature_c: Option<f64>,
    humidity_pct: Option<f64>,
    min_temperature_c: Option<f64>,
    max_temperature_c: Option<f64>,
    min_humidity_pct: Option<f64>,
    max_humidity_pct: Option<f64>,
    evidence_file_id: Option<Uuid>,
}
#[derive(Deserialize)]
struct SafetyIn {
    fiscal_year: i32,
    equipment_type: String,
    checked_at: DateTime<Utc>,
    outcome: String,
    notes: Option<String>,
    evidence_file_id: Option<Uuid>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/iso2429/env-logs", get(env_get).post(env_post))
        .route(
            "/api/v1/iso2429/safety-checks",
            get(safety_get).post(safety_post),
        )
}

fn finite(v: Option<f64>) -> Result<Option<f64>, ApiError> {
    if v.is_some_and(|x| !x.is_finite()) {
        Err(ApiError::validation("Giá trị số phải hữu hạn."))
    } else {
        Ok(v)
    }
}

fn humidity(v: Option<f64>) -> Result<Option<f64>, ApiError> {
    let v = finite(v)?;
    if v.is_some_and(|x| !(0.0..=100.0).contains(&x)) {
        Err(ApiError::validation("Độ ẩm phải trong khoảng 0 đến 100%."))
    } else {
        Ok(v)
    }
}

async fn env_get(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<YearQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 12, false).await?;
    let out = fetch_json(
        &mut tx,
        "SELECT jsonb_build_object('id',id,'fiscal_year',fiscal_year,'location_code',location_code,'measured_at',measured_at,'temperature_c',temperature_c::double precision,'humidity_pct',humidity_pct::double precision,'min_temperature_c',min_temperature_c::double precision,'max_temperature_c',max_temperature_c::double precision,'min_humidity_pct',min_humidity_pct::double precision,'max_humidity_pct',max_humidity_pct::double precision,'evidence_file_id',evidence_file_id) FROM public.env_monitoring_logs WHERE tenant_id=$1 AND ($2::int IS NULL OR fiscal_year=$2) ORDER BY measured_at DESC",
        q.year,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn env_post(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<EnvIn>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 12, true).await?;
    let y = check_year(r.fiscal_year)?;
    let loc = clean_text(&r.location_code, "Vị trí môi trường", 1, 64)?;
    let (hum, mh, xh) = (
        humidity(r.humidity_pct)?,
        humidity(r.min_humidity_pct)?,
        humidity(r.max_humidity_pct)?,
    );
    let (t, mt, xt) = (
        finite(r.temperature_c)?,
        finite(r.min_temperature_c)?,
        finite(r.max_temperature_c)?,
    );
    check_evidence(&mut tx, r.evidence_file_id).await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.env_monitoring_logs(id,tenant_id,fiscal_year,location_code,measured_at,temperature_c,humidity_pct,min_temperature_c,max_temperature_c,min_humidity_pct,max_humidity_pct,evidence_file_id) VALUES($1,$2,$3,$4,$5,$6::double precision::numeric(6,2),$7::double precision::numeric(6,2),$8::double precision::numeric(6,2),$9::double precision::numeric(6,2),$10::double precision::numeric(6,2),$11::double precision::numeric(6,2),$12)")
        .bind(id).bind(tx.tenant_id()).bind(y).bind(&loc).bind(r.measured_at).bind(t).bind(hum).bind(mt).bind(xt).bind(mh).bind(xh).bind(r.evidence_file_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_ENV_LOG",
        id,
        None,
        json!({"location_code": &loc, "fiscal_year": y}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({
        "id": id,
        "fiscal_year": y,
        "location_code": loc,
        "measured_at": r.measured_at,
        "humidity_pct": hum,
        "evidence_file_id": r.evidence_file_id
    })))
}

async fn safety_get(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<YearQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 12, false).await?;
    let out = fetch_json(
        &mut tx,
        "SELECT to_jsonb(s) - 'tenant_id' FROM public.safety_equipment_checks s WHERE s.tenant_id=$1 AND ($2::int IS NULL OR s.fiscal_year=$2) ORDER BY s.checked_at DESC",
        q.year,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn safety_post(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<SafetyIn>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 12, true).await?;
    let y = check_year(r.fiscal_year)?;
    let eq = clean_text(&r.equipment_type, "Loại thiết bị an toàn", 1, 32)?;
    if !matches!(r.outcome.as_str(), "PASS" | "FAIL" | "NA") {
        return Err(ApiError::validation(
            "Kết quả kiểm tra an toàn không hợp lệ.",
        ));
    }
    let notes = r
        .notes
        .as_deref()
        .map(|v| clean_text(v, "Ghi chú", 1, 4000))
        .transpose()?;
    check_evidence(&mut tx, r.evidence_file_id).await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.safety_equipment_checks(id,tenant_id,fiscal_year,equipment_type,checked_at,outcome,notes,evidence_file_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(tx.tenant_id()).bind(y).bind(&eq).bind(r.checked_at).bind(&r.outcome).bind(&notes).bind(r.evidence_file_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_SAFETY_CHECK",
        id,
        None,
        json!({"equipment_type": &eq, "outcome": &r.outcome}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({
        "id": id,
        "fiscal_year": y,
        "equipment_type": eq,
        "checked_at": r.checked_at,
        "outcome": r.outcome,
        "notes": notes,
        "evidence_file_id": r.evidence_file_id
    })))
}
