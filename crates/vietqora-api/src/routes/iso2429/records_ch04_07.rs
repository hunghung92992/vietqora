use super::support::{
    audit, constraint_error, db_error, edit_gate, is_level1_manager, module_gate, read_gate,
    write_gate,
};
use crate::routes::validation::ensure_validation_zero_pii_json;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::AssertSqlSafe;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::is_valid_sha256_hex;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Deserialize)]
pub(crate) struct YearQuery {
    pub(crate) fiscal_year: Option<i32>,
}
#[derive(Deserialize)]
struct SurveyCreate {
    fiscal_year: i32,
    token_hash: String,
    status: Option<String>,
}
#[derive(Deserialize)]
struct ResponseCreate {
    respondent_token: String,
    answers_json: Value,
}

const SURVEY_F: &str = "json_build_object('id',t.id,'fiscal_year',t.fiscal_year,'status',t.status,'created_at',t.created_at)";
pub(crate) const PLAIN_F: &str = "to_jsonb(t) - 'tenant_id'";

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/iso2429/surveys",
            get(list_surveys).post(create_survey),
        )
        .route(
            "/api/v1/iso2429/surveys/{id}/responses",
            post(create_response),
        )
        .route("/api/v1/iso2429/surveys/{id}/summary", get(survey_summary))
}

pub(crate) async fn begin<'a>(
    state: &'a AppState,
    ctx: &'a TenantContext,
    ch: u8,
    write: bool,
) -> Result<TenantTx<'a>, ApiError> {
    if write {
        write_gate(ctx)?;
        edit_gate(ctx, ch)?;
    } else {
        read_gate(ctx)?;
    }
    let mut tx = TenantTx::begin(&state.db, ctx).await?;
    module_gate(&mut tx, ctx).await?;
    Ok(tx)
}

pub(crate) async fn list_json(
    tx: &mut TenantTx<'_>,
    table: &str,
    fields: &str,
    year: Option<i32>,
) -> Result<Vec<Value>, ApiError> {
    let sql = if year.is_some() {
        format!(
            "SELECT {fields} AS v FROM public.{table} t WHERE t.tenant_id=$1 AND t.fiscal_year=$2 ORDER BY t.created_at DESC"
        )
    } else {
        format!(
            "SELECT {fields} AS v FROM public.{table} t WHERE t.tenant_id=$1 ORDER BY t.created_at DESC"
        )
    };
    let mut q = sqlx::query_scalar::<_, Value>(AssertSqlSafe(sql)).bind(tx.tenant_id());
    if let Some(y) = year {
        q = q.bind(y);
    }
    q.fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "list MOD-004"))
}

pub(crate) async fn one_json(
    tx: &mut TenantTx<'_>,
    table: &str,
    fields: &str,
    id: Uuid,
) -> Result<Value, ApiError> {
    let sql =
        format!("SELECT {fields} AS v FROM public.{table} t WHERE t.tenant_id=$1 AND t.id=$2");
    sqlx::query_scalar::<_, Value>(AssertSqlSafe(sql))
        .bind(tx.tenant_id())
        .bind(id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "load MOD-004"))
}

pub(crate) async fn committed_file(
    tx: &mut TenantTx<'_>,
    id: Uuid,
    expected: Option<&str>,
) -> Result<(), ApiError> {
    let sha: Option<String> = sqlx::query_scalar(
        "SELECT sha256 FROM public.evidence_files WHERE tenant_id=$1 AND id=$2 AND status='COMMITTED'",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "verify file"))?;
    let Some(sha) = sha else {
        return Err(ApiError::not_found(
            "Tệp bằng chứng chưa COMMITTED hoặc không thuộc Lab.",
        ));
    };
    if expected.is_some_and(|v| v != sha) {
        return Err(ApiError::validation(
            "SHA-256 không khớp tệp bằng chứng đã COMMITTED.",
        ));
    }
    Ok(())
}

async fn list_surveys(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<YearQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 4, false).await?;
    let out = list_json(&mut tx, "satisfaction_surveys", SURVEY_F, q.fiscal_year).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn create_survey(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<SurveyCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    if !is_level1_manager(&c) {
        return Err(ApiError::forbidden());
    }
    let mut tx = begin(&s, &c, 4, true).await?;
    if !(2020..=2100).contains(&r.fiscal_year) || !is_valid_sha256_hex(&r.token_hash) {
        return Err(ApiError::validation(
            "Năm hoặc token khảo sát không hợp lệ.",
        ));
    }
    let st = r.status.as_deref().unwrap_or("OPEN");
    if !matches!(st, "OPEN" | "CLOSED") {
        return Err(ApiError::validation("Trạng thái khảo sát không hợp lệ."));
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.satisfaction_surveys(id,tenant_id,fiscal_year,token_hash,status) VALUES($1,$2,$3,$4,$5)")
        .bind(id).bind(tx.tenant_id()).bind(r.fiscal_year).bind(&r.token_hash).bind(st).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let out = one_json(&mut tx, "satisfaction_surveys", SURVEY_F, id).await?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_SATISFACTION_SURVEY",
        id,
        None,
        json!({"fiscal_year": r.fiscal_year}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn create_response(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Path(sid): Path<Uuid>,
    Json(r): Json<ResponseCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 4, true).await?;
    if !is_valid_sha256_hex(&r.respondent_token) {
        return Err(ApiError::validation("Token phản hồi không hợp lệ."));
    }
    ensure_validation_zero_pii_json(&r.answers_json)?;
    let open: bool = sqlx::query_scalar(
        "SELECT status='OPEN' FROM public.satisfaction_surveys WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tx.tenant_id())
    .bind(sid)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "check survey"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy khảo sát."))?;
    if !open {
        return Err(ApiError::conflict("Khảo sát đã đóng."));
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.satisfaction_responses(id,tenant_id,survey_id,respondent_token,answers_json) VALUES($1,$2,$3,$4,$5)")
        .bind(id).bind(tx.tenant_id()).bind(sid).bind(&r.respondent_token).bind(&r.answers_json).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_SATISFACTION_RESPONSE",
        id,
        None,
        json!({"survey_id": sid}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({"id": id, "survey_id": sid})))
}

async fn survey_summary(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Path(sid): Path<Uuid>,
) -> Result<ApiResponse<Value>, ApiError> {
    if !is_level1_manager(&c) {
        return Err(ApiError::forbidden());
    }
    let mut tx = begin(&s, &c, 4, false).await?;
    let year: Option<i32> = sqlx::query_scalar(
        "SELECT fiscal_year FROM public.satisfaction_surveys WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tx.tenant_id())
    .bind(sid)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load survey"))?;
    let Some(fiscal_year) = year else {
        return Err(ApiError::not_found("Không tìm thấy khảo sát."));
    };
    let total: i64 = sqlx::query_scalar("SELECT count(*)::bigint FROM public.satisfaction_responses WHERE tenant_id=$1 AND survey_id=$2")
        .bind(tx.tenant_id()).bind(sid).fetch_one(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "count responses"))?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"survey_id": sid, "fiscal_year": fiscal_year, "total_responses": total}),
    ))
}
