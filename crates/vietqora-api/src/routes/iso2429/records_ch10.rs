use super::records_ch04_07::begin;
use super::support::{audit, clean_text, constraint_error, db_error};
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, patch},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, Row};
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Deserialize, Default)]
pub(crate) struct YearQuery {
    pub(crate) year: Option<i32>,
}
#[derive(Deserialize)]
struct RiskIn {
    risk_code: String,
    description: String,
    probability: i16,
    severity: i16,
    review_year: i32,
    status: Option<String>,
    owner_user_id: Option<Uuid>,
}
#[derive(Deserialize, Default)]
struct RiskPatch {
    description: Option<String>,
    probability: Option<i16>,
    severity: Option<i16>,
    review_year: Option<i32>,
    status: Option<String>,
    owner_user_id: Option<Uuid>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/iso2429/risks", get(risks_get).post(risks_post))
        .route("/api/v1/iso2429/risks/{id}", patch(risks_patch))
}

pub(crate) fn check_year(v: i32) -> Result<i32, ApiError> {
    (2020..=2100)
        .contains(&v)
        .then_some(v)
        .ok_or_else(|| ApiError::validation("Năm tài chính không hợp lệ."))
}

fn check_score(v: i16) -> Result<i16, ApiError> {
    (1..=5)
        .contains(&v)
        .then_some(v)
        .ok_or_else(|| ApiError::validation("Xác suất và mức độ phải từ 1 đến 5."))
}

pub(crate) async fn check_evidence(
    tx: &mut TenantTx<'_>,
    id: Option<Uuid>,
) -> Result<(), ApiError> {
    if let Some(id) = id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM public.evidence_files WHERE tenant_id=$1 AND id=$2 AND status='COMMITTED')",
        )
        .bind(tx.tenant_id())
        .bind(id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "verify evidence"))?;
        if !ok {
            return Err(ApiError::validation(
                "Tệp minh chứng phải ở trạng thái COMMITTED trong Lab.",
            ));
        }
    }
    Ok(())
}

pub(crate) async fn fetch_json(
    tx: &mut TenantTx<'_>,
    sql: &str,
    year: Option<i32>,
) -> Result<Vec<Value>, ApiError> {
    sqlx::query_scalar::<_, Value>(AssertSqlSafe(sql))
        .bind(tx.tenant_id())
        .bind(year)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "list CH10-12"))
}

async fn risks_get(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<YearQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 10, false).await?;
    let out = fetch_json(
        &mut tx,
        "SELECT to_jsonb(r) - 'tenant_id' || jsonb_build_object('risk_score',(r.probability*r.severity)::int) FROM public.risk_register_items r WHERE r.tenant_id=$1 AND ($2::int IS NULL OR r.review_year=$2) ORDER BY r.review_year DESC,r.risk_code",
        q.year,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn risks_post(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<RiskIn>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 10, true).await?;
    let (p, sv, y) = (
        check_score(r.probability)?,
        check_score(r.severity)?,
        check_year(r.review_year)?,
    );
    let code = clean_text(&r.risk_code, "Mã rủi ro", 1, 64)?;
    let desc = clean_text(&r.description, "Mô tả rủi ro", 1, 4000)?;
    let st = r.status.unwrap_or_else(|| "OPEN".to_owned());
    if !matches!(st.as_str(), "OPEN" | "MITIGATED" | "ACCEPTED" | "CLOSED") {
        return Err(ApiError::validation("Trạng thái rủi ro không hợp lệ."));
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.risk_register_items(id,tenant_id,risk_code,description,probability,severity,review_year,status,owner_user_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9)")
        .bind(id).bind(tx.tenant_id()).bind(&code).bind(&desc).bind(p).bind(sv).bind(y).bind(&st).bind(r.owner_user_id).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let rs = i32::from(p) * i32::from(sv);
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_RISK",
        id,
        None,
        json!({"risk_code": &code, "risk_score": rs}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"id": id, "risk_code": code, "probability": p, "severity": sv, "risk_score": rs, "review_year": y, "status": st}),
    ))
}

async fn risks_patch(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(r): Json<RiskPatch>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 10, true).await?;
    if let Some(v) = r.probability {
        check_score(v)?;
    }
    if let Some(v) = r.severity {
        check_score(v)?;
    }
    if let Some(v) = r.review_year {
        check_year(v)?;
    }
    let desc = r
        .description
        .as_deref()
        .map(|v| clean_text(v, "Mô tả rủi ro", 1, 4000))
        .transpose()?;
    if let Some(v) = r.status.as_deref()
        && !matches!(v, "OPEN" | "MITIGATED" | "ACCEPTED" | "CLOSED")
    {
        return Err(ApiError::validation("Trạng thái rủi ro không hợp lệ."));
    }
    let row = sqlx::query("UPDATE public.risk_register_items SET description=COALESCE($3,description),probability=COALESCE($4,probability),severity=COALESCE($5,severity),review_year=COALESCE($6,review_year),status=COALESCE($7,status),owner_user_id=COALESCE($8,owner_user_id),updated_at=now() WHERE tenant_id=$1 AND id=$2 RETURNING probability,severity,review_year,status")
        .bind(tx.tenant_id()).bind(id).bind(desc).bind(r.probability).bind(r.severity).bind(r.review_year).bind(r.status).bind(r.owner_user_id)
        .fetch_optional(tx.tx_mut().as_mut()).await.map_err(constraint_error)?.ok_or_else(|| ApiError::not_found("Không tìm thấy rủi ro trong Lab."))?;
    let p: i16 = row.try_get("probability").map_err(|e| db_error(e, "p"))?;
    let sv: i16 = row.try_get("severity").map_err(|e| db_error(e, "s"))?;
    let ry: i32 = row.try_get("review_year").map_err(|e| db_error(e, "y"))?;
    let st: String = row.try_get("status").map_err(|e| db_error(e, "st"))?;
    let rs = i32::from(p) * i32::from(sv);
    audit(
        &mut tx,
        &h,
        "UPDATE_ISO2429_RISK",
        id,
        None,
        json!({"risk_score": rs}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"id": id, "probability": p, "severity": sv, "risk_score": rs, "review_year": ry, "status": st}),
    ))
}
