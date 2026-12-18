use super::dto::{LockRoundRequest, PhaseBRequest, ReasonRequest};
use super::{
    LOCKED, PHASE_A, PHASE_B, RoundDto, VOID, ensure_approval_role, ensure_eqa_enabled,
    ensure_reopen, map_db, validate_text,
};
use crate::routes::auth::extract_client_ip;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::HeaderMap,
};
use chrono::Utc;
use sha2::{Digest, Sha256};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/eqa/rounds/{id}/phase-b",
            axum::routing::post(phase_b),
        )
        .route("/api/v1/eqa/rounds/{id}/lock", axum::routing::post(lock))
        .route(
            "/api/v1/eqa/rounds/{id}/void",
            axum::routing::post(void_round),
        )
        .route(
            "/api/v1/eqa/rounds/{id}/reopen",
            axum::routing::post(reopen),
        )
}

type LockRoundRow = (
    String,
    serde_json::Value,
    Option<chrono::NaiveDate>,
    Option<chrono::NaiveDate>,
    Option<chrono::NaiveDate>,
);

pub(crate) async fn read_round(tx: &mut TenantTx<'_>, id: Uuid) -> Result<RoundDto, ApiError> {
    let r = sqlx::query(
        r#"
        SELECT r.id, r.program_id, r.round_code, r.program_name, r.phase,
               r.received_date, r.analyzed_date, r.report_received_date, r.due_date,
               COUNT(e.id)::smallint AS sample_count,
               COUNT(e.id) FILTER (WHERE e.verdict = 'FAIL') AS fail_count,
               r.integrity_hash,
               r.assigned_to,
               u_to.full_name AS assigned_to_name,
               u_to.employee_code AS assigned_to_code,
               r.assigned_by,
               u_by.full_name AS assigned_by_name,
               r.assigned_at
        FROM public.eqa_rounds r
        LEFT JOIN public.eqa_results e
          ON e.tenant_id = r.tenant_id AND e.round_id = r.id
        LEFT JOIN public.users u_to
          ON u_to.tenant_id = r.tenant_id AND u_to.id = r.assigned_to
        LEFT JOIN public.users u_by
          ON u_by.tenant_id = r.tenant_id AND u_by.id = r.assigned_by
        WHERE r.tenant_id = $1 AND r.id = $2
        GROUP BY r.id, u_to.full_name, u_to.employee_code, u_by.full_name
        "#,
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "read round"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy đợt EQA."))?;
    let phase: String = r.get("phase");
    Ok(RoundDto {
        id: r.get("id"),
        program_id: r.get("program_id"),
        round_code: r.get("round_code"),
        program_name: r.get("program_name"),
        excluded_from_statistics: phase == VOID,
        phase,
        received_date: r.get("received_date"),
        analyzed_date: r.get("analyzed_date"),
        report_received_date: r.get("report_received_date"),
        due_date: r.get("due_date"),
        sample_count: r.get("sample_count"),
        fail_count: r.get("fail_count"),
        integrity_hash: r.get("integrity_hash"),
        assigned_to: r.get("assigned_to"),
        assigned_to_name: r.get("assigned_to_name"),
        assigned_to_code: r.get("assigned_to_code"),
        assigned_by: r.get("assigned_by"),
        assigned_by_name: r.get("assigned_by_name"),
        assigned_at: r.get("assigned_at"),
    })
}

async fn phase_b(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    Json(req): Json<PhaseBRequest>,
) -> Result<ApiResponse<RoundDto>, ApiError> {
    ensure_approval_role(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let current: Option<String> = sqlx::query_scalar(
        "SELECT phase FROM public.eqa_rounds WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "phase-b lock"))?;
    if current.as_deref() != Some(PHASE_A) {
        return Err(ApiError::conflict(
            "Chỉ đợt PHASE_A_SUBMIT mới chuyển sang PHASE_B_EVAL.",
        ));
    }
    if let Some(v) = &req.review_form_json {
        crate::routes::mod011_capa::ensure_capa_zero_pii_json(v)?;
    }
    sqlx::query("UPDATE public.eqa_rounds SET phase=$3,review_form_json=COALESCE($4,review_form_json),updated_at=now() WHERE tenant_id=$1 AND id=$2").bind(tx.tenant_id()).bind(id).bind(PHASE_B).bind(req.review_form_json.as_ref()).execute(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"phase-b update"))?;
    let out = read_round(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn lock(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<LockRoundRequest>,
) -> Result<ApiResponse<RoundDto>, ApiError> {
    ensure_approval_role(&ctx)?;
    let note = req
        .approval_note
        .as_deref()
        .map(|v| validate_text(v, "approval_note", 1000))
        .transpose()?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let r:Option<LockRoundRow>=sqlx::query_as("SELECT phase,results_json,received_date,analyzed_date,report_received_date FROM public.eqa_rounds WHERE tenant_id=$1 AND id=$2 FOR UPDATE").bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"lock round"))?;
    let Some((phase, results, received, analyzed, report)) = r else {
        return Err(ApiError::not_found("Không tìm thấy đợt EQA."));
    };
    if phase != PHASE_B {
        return Err(ApiError::conflict("Đợt EQA chưa ở PHASE_B_EVAL."));
    }
    if received.is_none() || analyzed.is_none() || report.is_none() {
        return Err(ApiError::validation("Cần đủ ba mốc ngày trước khi khóa."));
    }
    let mut h = Sha256::new();
    h.update(results.to_string().as_bytes());
    h.update(id.as_bytes());
    let hash = hex::encode(h.finalize());
    if req.expected_sha256.as_deref().is_some_and(|x| x != hash) {
        return Err(ApiError::validation(
            "INTEGRITY_MISMATCH: SHA-256 không khớp.",
        ));
    }
    sqlx::query("UPDATE public.eqa_rounds SET phase=$3,integrity_hash=$4,locked_at=now(),approved_by=$5,updated_at=now() WHERE tenant_id=$1 AND id=$2").bind(tx.tenant_id()).bind(id).bind(LOCKED).bind(&hash).bind(ctx.user_id).execute(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"lock round update"))?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: super::MODULE.to_owned(),
            action: "EQA_ROUND_LOCK".to_owned(),
            is_high_risk: true,
            before_json: Some(serde_json::json!({"phase":phase})),
            after_json: Some(serde_json::json!({"phase":LOCKED,"integrity_hash":hash})),
            reason: note,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    let out = read_round(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn void_round(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<ReasonRequest>,
) -> Result<ApiResponse<RoundDto>, ApiError> {
    ensure_approval_role(&ctx)?;
    let reason = validate_text(&req.reason, "reason", 1000)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let phase: Option<String> = sqlx::query_scalar(
        "SELECT phase FROM public.eqa_rounds WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "void lock"))?;
    let Some(phase) = phase else {
        return Err(ApiError::not_found("Không tìm thấy đợt EQA."));
    };
    if phase == LOCKED || phase == VOID {
        return Err(ApiError::conflict(
            "Không thể VOID đợt đã khóa hoặc đã VOID.",
        ));
    }
    sqlx::query(
        "UPDATE public.eqa_rounds SET phase=$3,updated_at=now() WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(VOID)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "void update"))?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: super::MODULE.to_owned(),
            action: "EQA_ROUND_VOID".to_owned(),
            is_high_risk: true,
            before_json: Some(serde_json::json!({"phase":phase})),
            after_json: Some(serde_json::json!({"phase":VOID})),
            reason: Some(reason),
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    let out = read_round(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn reopen(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<ReasonRequest>,
) -> Result<ApiResponse<RoundDto>, ApiError> {
    ensure_reopen(&ctx)?;
    let reason = validate_text(&req.reason, "reason", 1000)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let phase: Option<String> = sqlx::query_scalar(
        "SELECT phase FROM public.eqa_rounds WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "reopen lock"))?;
    if phase.as_deref() != Some(LOCKED) {
        return Err(ApiError::conflict("Chỉ đợt LOCKED mới được mở lại."));
    }
    sqlx::query("UPDATE public.eqa_rounds SET phase=$3,reopen_reason=$4,updated_at=now() WHERE tenant_id=$1 AND id=$2").bind(tx.tenant_id()).bind(id).bind(PHASE_B).bind(&reason).execute(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"reopen update"))?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: super::MODULE.to_owned(),
            action: "EQA_ROUND_REOPEN".to_owned(),
            is_high_risk: true,
            before_json: Some(serde_json::json!({"phase":LOCKED})),
            after_json: Some(serde_json::json!({"phase":PHASE_B})),
            reason: Some(reason),
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    let out = read_round(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}
