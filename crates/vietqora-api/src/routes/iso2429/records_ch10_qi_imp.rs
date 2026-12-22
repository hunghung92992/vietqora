use super::records_ch04_07::begin;
use super::records_ch10::{YearQuery, check_evidence, check_year, fetch_json};
use super::support::{audit, clean_text, constraint_error, db_error};
use crate::routes::validation::ensure_validation_zero_pii_json;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, patch},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Deserialize)]
struct QiIn {
    indicator_code: String,
    title: String,
    formula_json: Value,
    unit: String,
    is_active: Option<bool>,
}
#[derive(Deserialize, Default)]
struct QiPatch {
    title: Option<String>,
    formula_json: Option<Value>,
    unit: Option<String>,
    is_active: Option<bool>,
}
#[derive(Deserialize)]
struct ImprovementIn {
    fiscal_year: i32,
    project_code: String,
    title: String,
    pdca_stage: String,
    owner_user_id: Option<Uuid>,
    evidence_file_id: Option<Uuid>,
}
#[derive(Deserialize, Default)]
struct ImprovementPatch {
    fiscal_year: Option<i32>,
    title: Option<String>,
    pdca_stage: Option<String>,
    owner_user_id: Option<Uuid>,
    evidence_file_id: Option<Uuid>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/iso2429/custom-qis", get(qis_get).post(qis_post))
        .route("/api/v1/iso2429/custom-qis/{id}", patch(qis_patch))
        .route(
            "/api/v1/iso2429/improvements",
            get(improvements_get).post(improvements_post),
        )
        .route(
            "/api/v1/iso2429/improvements/{id}",
            patch(improvements_patch),
        )
}

async fn qis_get(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 10, false).await?;
    let out: Vec<Value> = sqlx::query_scalar("SELECT to_jsonb(q) - 'tenant_id' FROM public.custom_quality_indicators q WHERE q.tenant_id=$1 ORDER BY q.indicator_code")
        .bind(tx.tenant_id()).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "list qis"))?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn qis_post(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<QiIn>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 10, true).await?;
    ensure_validation_zero_pii_json(&r.formula_json)?;
    let code = clean_text(&r.indicator_code, "Mã QI", 1, 64)?;
    let title = clean_text(&r.title, "Tên QI", 1, 500)?;
    let unit = clean_text(&r.unit, "Đơn vị QI", 1, 24)?;
    let id = Uuid::new_v4();
    let active = r.is_active.unwrap_or(true);
    sqlx::query("INSERT INTO public.custom_quality_indicators(id,tenant_id,indicator_code,title,formula_json,unit,is_active) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(tx.tenant_id()).bind(&code).bind(&title).bind(&r.formula_json).bind(&unit).bind(active).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_CUSTOM_QI",
        id,
        None,
        json!({"indicator_code": &code}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"id": id, "indicator_code": code, "title": title, "formula_json": r.formula_json, "unit": unit, "is_active": active}),
    ))
}

async fn qis_patch(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(r): Json<QiPatch>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 10, true).await?;
    if let Some(ref v) = r.formula_json {
        ensure_validation_zero_pii_json(v)?;
    }
    let title = r
        .title
        .as_deref()
        .map(|v| clean_text(v, "Tên QI", 1, 500))
        .transpose()?;
    let unit = r
        .unit
        .as_deref()
        .map(|v| clean_text(v, "Đơn vị QI", 1, 24))
        .transpose()?;
    let row = sqlx::query("UPDATE public.custom_quality_indicators SET title=COALESCE($3,title),formula_json=COALESCE($4,formula_json),unit=COALESCE($5,unit),is_active=COALESCE($6,is_active),updated_at=now() WHERE tenant_id=$1 AND id=$2 RETURNING indicator_code,is_active")
        .bind(tx.tenant_id()).bind(id).bind(title).bind(r.formula_json).bind(unit).bind(r.is_active)
        .fetch_optional(tx.tx_mut().as_mut()).await.map_err(constraint_error)?.ok_or_else(|| ApiError::not_found("Không tìm thấy QI trong Lab."))?;
    let code: String = row
        .try_get("indicator_code")
        .map_err(|e| db_error(e, "code"))?;
    let active: bool = row
        .try_get("is_active")
        .map_err(|e| db_error(e, "active"))?;
    audit(
        &mut tx,
        &h,
        "UPDATE_ISO2429_CUSTOM_QI",
        id,
        None,
        json!({"indicator_code": &code}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"id": id, "indicator_code": code, "is_active": active}),
    ))
}

async fn improvements_get(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<YearQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 10, false).await?;
    let out = fetch_json(&mut tx, "SELECT to_jsonb(p) - 'tenant_id' FROM public.improvement_projects p WHERE p.tenant_id=$1 AND ($2::int IS NULL OR p.fiscal_year=$2) ORDER BY p.fiscal_year DESC,p.project_code", q.year).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn improvements_post(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<ImprovementIn>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 10, true).await?;
    let y = check_year(r.fiscal_year)?;
    let code = clean_text(&r.project_code, "Mã dự án", 1, 64)?;
    let title = clean_text(&r.title, "Tên dự án", 1, 500)?;
    if !matches!(r.pdca_stage.as_str(), "PLAN" | "DO" | "CHECK" | "ACT") {
        return Err(ApiError::validation("Giai đoạn PDCA không hợp lệ."));
    }
    check_evidence(&mut tx, r.evidence_file_id).await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.improvement_projects(id,tenant_id,fiscal_year,project_code,title,pdca_stage,owner_user_id,evidence_file_id) VALUES($1,$2,$3,$4,$5,$6,$7,$8)")
        .bind(id).bind(tx.tenant_id()).bind(y).bind(&code).bind(&title).bind(&r.pdca_stage).bind(r.owner_user_id).bind(r.evidence_file_id).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_IMPROVEMENT",
        id,
        None,
        json!({"project_code": &code, "pdca_stage": &r.pdca_stage}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"id": id, "fiscal_year": y, "project_code": code, "title": title, "pdca_stage": r.pdca_stage, "evidence_file_id": r.evidence_file_id}),
    ))
}

async fn improvements_patch(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(r): Json<ImprovementPatch>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 10, true).await?;
    if let Some(y) = r.fiscal_year {
        check_year(y)?;
    }
    if let Some(ref st) = r.pdca_stage
        && !matches!(st.as_str(), "PLAN" | "DO" | "CHECK" | "ACT")
    {
        return Err(ApiError::validation("Giai đoạn PDCA không hợp lệ."));
    }
    let title = r
        .title
        .as_deref()
        .map(|v| clean_text(v, "Tên dự án", 1, 500))
        .transpose()?;
    check_evidence(&mut tx, r.evidence_file_id).await?;
    let row = sqlx::query("UPDATE public.improvement_projects SET fiscal_year=COALESCE($3,fiscal_year),title=COALESCE($4,title),pdca_stage=COALESCE($5,pdca_stage),owner_user_id=COALESCE($6,owner_user_id),evidence_file_id=COALESCE($7,evidence_file_id),updated_at=now() WHERE tenant_id=$1 AND id=$2 RETURNING project_code,fiscal_year,pdca_stage")
        .bind(tx.tenant_id()).bind(id).bind(r.fiscal_year).bind(title).bind(r.pdca_stage).bind(r.owner_user_id).bind(r.evidence_file_id)
        .fetch_optional(tx.tx_mut().as_mut()).await.map_err(constraint_error)?.ok_or_else(|| ApiError::not_found("Không tìm thấy dự án cải tiến trong Lab."))?;
    let code: String = row
        .try_get("project_code")
        .map_err(|e| db_error(e, "code"))?;
    let fy: i32 = row.try_get("fiscal_year").map_err(|e| db_error(e, "fy"))?;
    let st: String = row.try_get("pdca_stage").map_err(|e| db_error(e, "st"))?;
    audit(
        &mut tx,
        &h,
        "UPDATE_ISO2429_IMPROVEMENT",
        id,
        None,
        json!({"project_code": &code}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"id": id, "project_code": code, "fiscal_year": fy, "pdca_stage": st}),
    ))
}
