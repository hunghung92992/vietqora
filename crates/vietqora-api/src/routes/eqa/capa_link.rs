use super::dto::CreateEqaCapaRequest as CreateRequest;
use super::{VOID, ensure_eqa_enabled, ensure_read, ensure_write_role, map_db};
use crate::auth::require_write;
use crate::routes::auth::extract_client_ip;
use crate::routes::mod011_capa::{
    ensure_capa_enabled, ensure_capa_zero_pii_json, ensure_capa_zero_pii_text, next_ticket_code,
};
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::StatusCode,
};
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/eqa/results/{id}/capa",
        axum::routing::get(get).post(create),
    )
}
#[derive(Debug, serde::Serialize)]
pub struct CapaLink {
    pub linked: bool,
    pub capa_id: Option<Uuid>,
    pub ticket_code: Option<String>,
    pub source_ref_id: Option<Uuid>,
}

async fn get(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<CapaLink>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let r=sqlx::query_as::<_,(Option<Uuid>,Option<String>)>("SELECT t.id,t.ticket_code FROM public.eqa_results e LEFT JOIN public.capa_tickets t ON t.tenant_id=e.tenant_id AND t.id=e.capa_ticket_id WHERE e.tenant_id=$1 AND e.id=$2").bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"get eqa capa"))?.ok_or_else(||ApiError::not_found("Không tìm thấy kết quả EQA."))?;
    tx.commit().await?;
    Ok(ApiResponse::ok(CapaLink {
        linked: r.0.is_some(),
        capa_id: r.0,
        ticket_code: r.1,
        source_ref_id: Some(id),
    }))
}

async fn create(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: axum::http::HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateRequest>,
) -> Result<(StatusCode, ApiResponse<CapaLink>), ApiError> {
    ensure_write_role(&ctx)?;
    require_write(&ctx)?;
    let reason =
        ensure_capa_zero_pii_text(req.reason.trim()).map(|_| req.reason.trim().to_owned())?;
    if reason.len() < 10 {
        return Err(ApiError::validation("reason tối thiểu 10 ký tự."));
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    ensure_capa_enabled(&mut tx, &ctx).await?;
    let row=sqlx::query_as::<_,(String,Option<Uuid>,Uuid,String,Option<Uuid>,Option<f64>,Option<f64>,Option<f64>,Option<String>)>("SELECT r.phase,e.capa_ticket_id,e.round_id,e.sample_code,e.test_id,e.z_score,e.bias_pct,e.en_score,e.verdict FROM public.eqa_results e JOIN public.eqa_rounds r ON r.tenant_id=e.tenant_id AND r.id=e.round_id WHERE e.tenant_id=$1 AND e.id=$2 FOR UPDATE").bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"lock eqa for capa"))?.ok_or_else(||ApiError::not_found("Không tìm thấy kết quả EQA."))?;
    if row.0 == VOID {
        return Err(ApiError::conflict("Kết quả thuộc đợt VOID."));
    }
    if !matches!(row.8.as_deref(), Some("FAIL") | Some("WARNING")) {
        return Err(ApiError::validation(
            "Chỉ kết quả WARNING/FAIL mới được mở CAPA.",
        ));
    }
    if let Some(ticket) = row.1 {
        let code: Option<String> = sqlx::query_scalar(
            "SELECT ticket_code FROM public.capa_tickets WHERE tenant_id=$1 AND id=$2",
        )
        .bind(tx.tenant_id())
        .bind(ticket)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "read linked capa"))?;
        tx.commit().await?;
        return Ok((
            StatusCode::OK,
            ApiResponse::ok(CapaLink {
                linked: true,
                capa_id: Some(ticket),
                ticket_code: code,
                source_ref_id: Some(id),
            }),
        ));
    }
    let tenant_id = tx.tenant_id();
    let code = next_ticket_code(&mut tx, tenant_id).await?;
    let capa_id = Uuid::new_v4();
    let part = serde_json::json!({"title":"Sai lệch kết quả EQA","description":reason,"eqa_result_id":id,"round_id":row.2,"sample_code":row.3,"test_id":row.4,"z_score":row.5,"bias_pct":row.6,"en_score":row.7,"suggestion":"Đối chiếu IQC cùng ngày và rà soát 6 nhóm nguyên nhân XN.QTQL.016."});
    ensure_capa_zero_pii_json(&part)?;
    let risk_level = match req.risk_level.as_deref().map(str::trim) {
        None | Some("") => "MEDIUM".to_owned(),
        Some(value) => match value.to_ascii_uppercase().as_str() {
            "LOW" | "MEDIUM" | "HIGH" | "CRITICAL" => value.to_ascii_uppercase(),
            _ => return Err(ApiError::validation("risk_level không hợp lệ.")),
        },
    };
    sqlx::query("INSERT INTO public.capa_tickets(id,tenant_id,ticket_code,source_type,source_ref_id,risk_level,status,part_a_json,created_by) VALUES($1,$2,$3,'EQA',$4,$5,'NEW',$6,$7)").bind(capa_id).bind(tx.tenant_id()).bind(&code).bind(id).bind(risk_level).bind(&part).bind(ctx.user_id).execute(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"create eqa capa"))?;
    sqlx::query("UPDATE public.eqa_results SET capa_ticket_id=$3,updated_at=now() WHERE tenant_id=$1 AND id=$2").bind(tx.tenant_id()).bind(id).bind(capa_id).execute(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"link eqa capa"))?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-011".to_owned(),
            action: "EQA_CREATE_CAPA".to_owned(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(
                serde_json::json!({"result_id":id,"capa_id":capa_id,"ticket_code":code}),
            ),
            reason: Some(reason),
            ip_addr: extract_client_ip(&headers),
            created_at: chrono::Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(CapaLink {
            linked: true,
            capa_id: Some(capa_id),
            ticket_code: Some(code),
            source_ref_id: Some(id),
        }),
    ))
}
