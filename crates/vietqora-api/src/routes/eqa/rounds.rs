use super::dto::{CreateRoundRequest, ListRoundsQuery, UpdateRoundAssigneeRequest};
use super::{
    LOCKED, MODULE, PHASE_A, RoundDto, VOID, ensure_approval_role, ensure_eqa_enabled, ensure_read,
    ensure_valid_assignee, map_constraint, map_db, parse_date, validate_text,
};
use crate::auth::require_write;
use crate::routes::auth::extract_client_ip;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::{HeaderMap, StatusCode},
};
use chrono::Utc;
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, RoleCode, TenantContext};

/// Trả về `Some(ctx.user_id)` cho tài khoản thuộc cùng Lab; trả `None` nếu `SUPER_ADMIN`
/// (vì `SUPER_ADMIN` thuộc `SYSTEM` tenant và vết actor đã lưu trong `audit_logs.actor_id`).
fn resolve_assigned_by(ctx: &TenantContext) -> Option<Uuid> {
    if ctx.role == RoleCode::SuperAdmin {
        None
    } else {
        Some(ctx.user_id)
    }
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/eqa/rounds", axum::routing::get(list).post(create))
        .route("/api/v1/eqa/rounds/{id}", axum::routing::get(detail))
        .route(
            "/api/v1/eqa/rounds/{id}/assignee",
            axum::routing::patch(update_assignee),
        )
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
        r#"
        SELECT id FROM public.eqa_rounds
        WHERE tenant_id = $1
          AND ($2::uuid IS NULL OR program_id = $2)
          AND ($3::text IS NULL OR phase = $3)
          AND ($4::bool OR phase <> $5)
          AND ($6::uuid IS NULL OR assigned_to = $6)
          AND (NOT $7::bool OR assigned_to IS NULL)
        ORDER BY due_date DESC
        "#,
    )
    .bind(tx.tenant_id())
    .bind(q.program_id)
    .bind(q.phase.as_deref())
    .bind(q.include_void.unwrap_or(false))
    .bind(VOID)
    .bind(q.assigned_to)
    .bind(q.unassigned.unwrap_or(false))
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
    headers: HeaderMap,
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
        "SELECT program_name FROM public.eqa_programs WHERE tenant_id = $1 AND id = $2 AND is_active",
    )
    .bind(tenant_id)
    .bind(req.program_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "check program"))?;
    let program_name =
        program_name.ok_or_else(|| ApiError::not_found("Không tìm thấy chương trình EQA."))?;

    let (assigned_to, assigned_by, assigned_at) = match req.assigned_to {
        Some(uid) => {
            ensure_valid_assignee(&mut tx, uid).await?;
            (Some(uid), resolve_assigned_by(&ctx), Some(Utc::now()))
        }
        None => (None, None, None),
    };

    let id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO public.eqa_rounds
          (id, tenant_id, program_id, program_name, round_code, received_date,
           analyzed_date, report_received_date, due_date, phase, review_form_json,
           assigned_to, assigned_by, assigned_at)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14)
        "#,
    )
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
    .bind(assigned_to)
    .bind(assigned_by)
    .bind(assigned_at)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "create round"))?;

    if let Some(uid) = assigned_to {
        append_audit_log(
            &mut tx,
            &AuditRecordInput {
                module_code: MODULE.to_owned(),
                action: "ASSIGN_EQA_ROUND".to_owned(),
                is_high_risk: false,
                before_json: Some(serde_json::json!({ "round_id": id, "old_assigned_to": null })),
                after_json: Some(serde_json::json!({ "round_id": id, "new_assigned_to": uid })),
                reason: None,
                ip_addr: extract_client_ip(&headers),
                created_at: Utc::now(),
            },
        )
        .await?;
    }

    let out = super::lifecycle::read_round(&mut tx, id).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(out)))
}

async fn update_assignee(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRoundAssigneeRequest>,
) -> Result<ApiResponse<RoundDto>, ApiError> {
    ensure_approval_role(&ctx)?;
    require_write(&ctx)?;
    let requested = req.assigned_to.ok_or_else(|| {
        ApiError::validation("Thiếu trường assigned_to (UUID nhân sự hoặc null).")
    })?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let current = sqlx::query(
        "SELECT phase, assigned_to FROM public.eqa_rounds WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "lock round assignee"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy đợt EQA."))?;

    let phase: String = current.get("phase");
    if phase == LOCKED || phase == VOID {
        return Err(ApiError::record_locked(
            "Đợt ngoại kiểm đã khóa hoặc đã hủy, không thể thay đổi người thực hiện.",
        ));
    }

    let old_assigned_to: Option<Uuid> = current.get("assigned_to");
    if old_assigned_to == requested {
        let out = super::lifecycle::read_round(&mut tx, id).await?;
        tx.commit().await?;
        return Ok(ApiResponse::ok(out));
    }

    let (new_assigned_to, new_assigned_by, new_assigned_at) = match requested {
        Some(uid) => {
            ensure_valid_assignee(&mut tx, uid).await?;
            (Some(uid), resolve_assigned_by(&ctx), Some(Utc::now()))
        }
        None => (None, None, None),
    };

    sqlx::query(
        r#"
        UPDATE public.eqa_rounds
        SET assigned_to = $3, assigned_by = $4, assigned_at = $5, updated_at = now()
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(new_assigned_to)
    .bind(new_assigned_by)
    .bind(new_assigned_at)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_constraint(e, "update round assignee"))?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: "ASSIGN_EQA_ROUND".to_owned(),
            is_high_risk: false,
            before_json: Some(serde_json::json!({
                "round_id": id,
                "old_assigned_to": old_assigned_to
            })),
            after_json: Some(serde_json::json!({
                "round_id": id,
                "new_assigned_to": new_assigned_to
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    let out = super::lifecycle::read_round(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}
