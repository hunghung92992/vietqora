use super::dto::{CreateRoundRequest, ListRoundsQuery};
use super::{
    PHASE_A, RoundDto, VOID, ensure_approval_role, ensure_eqa_enabled, ensure_read, map_db,
    parse_date, validate_text,
};
use crate::auth::require_write;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::StatusCode,
};
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/eqa/rounds", axum::routing::get(list).post(create))
        .route("/api/v1/eqa/rounds/{id}", axum::routing::get(detail))
}

async fn list(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<ListRoundsQuery>,
) -> Result<ApiResponse<Vec<RoundDto>>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT id FROM public.eqa_rounds WHERE tenant_id=$1 AND ($2::uuid IS NULL OR program_id=$2) AND ($3::text IS NULL OR phase=$3) AND ($4::bool OR phase<>$5) ORDER BY due_date DESC",
    )
    .bind(tx.tenant_id())
    .bind(q.program_id)
    .bind(q.phase.as_deref())
    .bind(q.include_void.unwrap_or(false))
    .bind(VOID)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "list rounds"))?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        out.push(super::lifecycle::read_round(&mut tx, id).await?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn detail(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<RoundDto>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let out = super::lifecycle::read_round(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn create(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<CreateRoundRequest>,
) -> Result<(StatusCode, ApiResponse<RoundDto>), ApiError> {
    ensure_approval_role(&ctx)?;
    require_write(&ctx)?;
    let code = validate_text(&req.round_code, "round_code", 64)?;
    let due = parse_date(Some(&req.due_date), "due_date")?
        .ok_or_else(|| ApiError::validation("due_date bắt buộc."))?;
    let received = parse_date(req.received_date.as_deref(), "received_date")?;
    let analyzed = parse_date(req.analyzed_date.as_deref(), "analyzed_date")?;
    let report = parse_date(req.report_received_date.as_deref(), "report_received_date")?;
    if let Some(v) = &req.review_form_json {
        crate::routes::mod011_capa::ensure_capa_zero_pii_json(v)?;
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();
    let program_name: Option<String> = sqlx::query_scalar(
        "SELECT program_name FROM public.eqa_programs WHERE tenant_id=$1 AND id=$2 AND is_active",
    )
    .bind(tenant_id)
    .bind(req.program_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "check program"))?;
    let program_name =
        program_name.ok_or_else(|| ApiError::not_found("Không tìm thấy chương trình EQA."))?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.eqa_rounds(id,tenant_id,program_id,program_name,round_code,received_date,analyzed_date,report_received_date,due_date,phase,review_form_json) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
        .bind(id)
        .bind(tenant_id)
        .bind(req.program_id)
        .bind(&program_name)
        .bind(code)
        .bind(received)
        .bind(analyzed)
        .bind(report)
        .bind(due)
        .bind(PHASE_A)
        .bind(req.review_form_json.as_ref())
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "create round"))?;
    let out = super::lifecycle::read_round(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(out)))
}
