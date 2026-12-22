use super::records_ch04_07::{PLAIN_F, YearQuery, begin, committed_file, list_json, one_json};
use super::support::{audit, clean_text, constraint_error};
use crate::routes::validation::ensure_validation_zero_pii_json;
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
use vietqora_calc_engine::iso2429::is_valid_sha256_hex;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Deserialize)]
struct RejectionCreate {
    fiscal_year: i32,
    rejected_at: DateTime<Utc>,
    reason_code: String,
    sample_code_hash: String,
    evidence_file_id: Option<Uuid>,
}
#[derive(Deserialize)]
struct CriticalCreate {
    fiscal_year: i32,
    reported_at: DateTime<Utc>,
    analyte_code: String,
    result_band: String,
    notification_channel: String,
    evidence_file_id: Option<Uuid>,
}
#[derive(Deserialize)]
struct TransmissionCreate {
    fiscal_year: i32,
    source_system: String,
    target_system: String,
    checked_at: DateTime<Utc>,
    outcome: String,
    findings_json: Option<Value>,
    evidence_file_id: Option<Uuid>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/iso2429/sample-rejections",
            get(list_rejections).post(create_rejection),
        )
        .route(
            "/api/v1/iso2429/critical-values",
            get(list_critical).post(create_critical),
        )
        .route(
            "/api/v1/iso2429/transmission-audits",
            get(list_transmission).post(create_transmission),
        )
}

async fn list_rejections(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<YearQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 8, false).await?;
    let v = list_json(&mut tx, "sample_rejection_logs", PLAIN_F, q.fiscal_year).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(v))
}

async fn create_rejection(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<RejectionCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 8, true).await?;
    let reason = clean_text(&r.reason_code, "Lý do từ chối", 1, 64)?;
    if !is_valid_sha256_hex(&r.sample_code_hash) {
        return Err(ApiError::validation("Mã mẫu ẩn danh không hợp lệ."));
    }
    if let Some(fid) = r.evidence_file_id {
        committed_file(&mut tx, fid, None).await?;
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.sample_rejection_logs(id,tenant_id,fiscal_year,rejected_at,reason_code,sample_code_hash,evidence_file_id) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(tx.tenant_id()).bind(r.fiscal_year).bind(r.rejected_at).bind(&reason).bind(&r.sample_code_hash).bind(r.evidence_file_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let out = one_json(&mut tx, "sample_rejection_logs", PLAIN_F, id).await?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_SAMPLE_REJECTION",
        id,
        None,
        json!({"fiscal_year": r.fiscal_year}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn list_critical(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<YearQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 8, false).await?;
    let v = list_json(&mut tx, "critical_value_logs", PLAIN_F, q.fiscal_year).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(v))
}

async fn create_critical(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<CriticalCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 8, true).await?;
    let analyte = clean_text(&r.analyte_code, "Mã chất phân tích", 1, 64)?;
    let band = clean_text(&r.result_band, "Khoảng kết quả", 1, 32)?;
    let ch = clean_text(&r.notification_channel, "Kênh thông báo", 1, 32)?;
    if let Some(fid) = r.evidence_file_id {
        committed_file(&mut tx, fid, None).await?;
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.critical_value_logs(id,tenant_id,fiscal_year,reported_at,analyte_code,result_band,notification_channel,evidence_file_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(tx.tenant_id()).bind(r.fiscal_year).bind(r.reported_at).bind(&analyte).bind(&band).bind(&ch).bind(r.evidence_file_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let out = one_json(&mut tx, "critical_value_logs", PLAIN_F, id).await?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_CRITICAL_VALUE",
        id,
        None,
        json!({"fiscal_year": r.fiscal_year}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn list_transmission(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<YearQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 9, false).await?;
    let v = list_json(
        &mut tx,
        "data_transmission_audit_logs",
        PLAIN_F,
        q.fiscal_year,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(v))
}

async fn create_transmission(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<TransmissionCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 9, true).await?;
    let src = clean_text(&r.source_system, "Hệ thống nguồn", 1, 32)?;
    let tgt = clean_text(&r.target_system, "Hệ thống đích", 1, 32)?;
    if !matches!(r.outcome.as_str(), "PASS" | "FAIL" | "PARTIAL") {
        return Err(ApiError::validation("Kết quả kiểm tra không hợp lệ."));
    }
    let findings = r.findings_json.unwrap_or_else(|| json!([]));
    ensure_validation_zero_pii_json(&findings)?;
    if let Some(fid) = r.evidence_file_id {
        committed_file(&mut tx, fid, None).await?;
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.data_transmission_audit_logs(id,tenant_id,fiscal_year,source_system,target_system,checked_at,outcome,findings_json,evidence_file_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(id).bind(tx.tenant_id()).bind(r.fiscal_year).bind(&src).bind(&tgt).bind(r.checked_at).bind(&r.outcome).bind(&findings).bind(r.evidence_file_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let out = one_json(&mut tx, "data_transmission_audit_logs", PLAIN_F, id).await?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_TRANSMISSION_AUDIT",
        id,
        None,
        json!({"fiscal_year": r.fiscal_year, "outcome": r.outcome}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}
