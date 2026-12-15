use super::dto::{
    CreateProgramRequest as CreateRequest, ListProgramsQuery as ListQuery,
    UpdateProgramRequest as UpdateRequest,
};
use super::{
    ProgramDto, ensure_approval_role, ensure_eqa_enabled, ensure_read, map_db, validate_text,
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
        .route(
            "/api/v1/eqa/programs",
            axum::routing::get(list).post(create),
        )
        .route("/api/v1/eqa/programs/{id}", axum::routing::patch(update))
}

async fn list(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<ListQuery>,
) -> Result<ApiResponse<Vec<ProgramDto>>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let rows = sqlx::query_as::<_, (Uuid,String,String,Option<String>,String,Option<String>,Option<i16>,serde_json::Value,Option<serde_json::Value>,bool)>(r#"
        SELECT id,provider_name,program_name,department,stat_method,program_code,cycle_year,plan_meta_json,ocr_template_json,is_active
        FROM public.eqa_programs WHERE tenant_id=$1
          AND ($2::bool IS NULL OR is_active=$2)
          AND ($3::text IS NULL OR department=$3)
          AND ($4::text IS NULL OR provider_name ILIKE '%'||$4||'%' OR program_name ILIKE '%'||$4||'%')
        ORDER BY updated_at DESC"#)
        .bind(tx.tenant_id()).bind(q.active).bind(q.department.as_deref()).bind(q.q.as_deref())
        .fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| map_db(e, "list programs"))?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        rows.into_iter()
            .map(|r| ProgramDto {
                id: r.0,
                provider_name: r.1,
                program_name: r.2,
                department: r.3,
                stat_method: r.4,
                program_code: r.5,
                cycle_year: r.6,
                plan_meta_json: r.7,
                ocr_template_json: r.8,
                is_active: r.9,
            })
            .collect(),
    ))
}

async fn create(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<CreateRequest>,
) -> Result<(StatusCode, ApiResponse<ProgramDto>), ApiError> {
    ensure_approval_role(&ctx)?;
    require_write(&ctx)?;
    let provider = validate_text(&req.provider_name, "provider_name", 200)?;
    let name = validate_text(&req.program_name, "program_name", 200)?;
    if !req.plan_meta_json.is_object() {
        return Err(ApiError::validation("plan_meta_json phải là object."));
    }
    crate::routes::mod011_capa::ensure_capa_zero_pii_json(&req.plan_meta_json)?;
    let department = req
        .department
        .as_deref()
        .map(|v| validate_text(v, "department", 64))
        .transpose()?;
    let code = req
        .program_code
        .as_deref()
        .map(|v| validate_text(v, "program_code", 64))
        .transpose()?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.eqa_programs (id,tenant_id,provider_name,program_name,department,stat_method,program_code,cycle_year,plan_meta_json,ocr_template_json,is_active) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)")
      .bind(id).bind(tx.tenant_id()).bind(&provider).bind(&name).bind(department.as_deref()).bind(&req.stat_method).bind(code).bind(req.cycle_year).bind(&req.plan_meta_json).bind(req.ocr_template_json.as_ref()).bind(req.is_active).execute(tx.tx_mut().as_mut()).await.map_err(|e| map_db(e,"create program"))?;
    let row=sqlx::query_as::<_,(Uuid,String,String,Option<String>,String,Option<String>,Option<i16>,serde_json::Value,Option<serde_json::Value>,bool)>("SELECT id,provider_name,program_name,department,stat_method,program_code,cycle_year,plan_meta_json,ocr_template_json,is_active FROM public.eqa_programs WHERE tenant_id=$1 AND id=$2").bind(tx.tenant_id()).bind(id).fetch_one(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"read program"))?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(ProgramDto {
            id: row.0,
            provider_name: row.1,
            program_name: row.2,
            department: row.3,
            stat_method: row.4,
            program_code: row.5,
            cycle_year: row.6,
            plan_meta_json: row.7,
            ocr_template_json: row.8,
            is_active: row.9,
        }),
    ))
}

async fn update(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateRequest>,
) -> Result<ApiResponse<ProgramDto>, ApiError> {
    ensure_approval_role(&ctx)?;
    require_write(&ctx)?;
    if let Some(ref v) = req.plan_meta_json {
        if !v.is_object() {
            return Err(ApiError::validation("plan_meta_json phải là object."));
        }
        crate::routes::mod011_capa::ensure_capa_zero_pii_json(v)?;
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let old=sqlx::query_as::<_,(String,String,Option<String>,String,Option<String>,Option<i16>,serde_json::Value,Option<serde_json::Value>,bool)>("SELECT provider_name,program_name,department,stat_method,program_code,cycle_year,plan_meta_json,ocr_template_json,is_active FROM public.eqa_programs WHERE tenant_id=$1 AND id=$2 FOR UPDATE").bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"lock program"))?.ok_or_else(||ApiError::not_found("Không tìm thấy chương trình EQA."))?;
    let provider = req
        .provider_name
        .as_deref()
        .map(|v| validate_text(v, "provider_name", 200))
        .transpose()?
        .unwrap_or(old.0);
    let name = req
        .program_name
        .as_deref()
        .map(|v| validate_text(v, "program_name", 200))
        .transpose()?
        .unwrap_or(old.1);
    let dept = match req.department.as_ref() {
        Some(Some(value)) => Some(validate_text(value, "department", 64)?),
        Some(None) => None,
        None => old.2.clone(),
    };
    let method = req.stat_method.as_deref().unwrap_or(&old.3);
    let code = match req.program_code.as_ref() {
        Some(Some(value)) => Some(validate_text(value, "program_code", 64)?),
        Some(None) => None,
        None => old.4.clone(),
    };
    let year = match req.cycle_year {
        Some(value) => value,
        None => old.5,
    };
    let meta = req.plan_meta_json.as_ref().unwrap_or(&old.6);
    let ocr = req
        .ocr_template_json
        .as_ref()
        .and_then(|v| v.as_ref())
        .or(old.7.as_ref());
    let active = req.is_active.unwrap_or(old.8);
    sqlx::query("UPDATE public.eqa_programs SET provider_name=$3,program_name=$4,department=$5,stat_method=$6,program_code=$7,cycle_year=$8,plan_meta_json=$9,ocr_template_json=$10,is_active=$11,updated_at=now() WHERE tenant_id=$1 AND id=$2").bind(tx.tenant_id()).bind(id).bind(&provider).bind(&name).bind(dept.as_deref()).bind(method).bind(code.as_deref()).bind(year).bind(meta).bind(ocr).bind(active).execute(tx.tx_mut().as_mut()).await.map_err(|e|map_db(e,"update program"))?;
    tx.commit().await?;
    Ok(ApiResponse::ok(ProgramDto {
        id,
        provider_name: provider.to_owned(),
        program_name: name.to_owned(),
        department: dept,
        stat_method: method.to_owned(),
        program_code: code,
        cycle_year: year,
        plan_meta_json: meta.clone(),
        ocr_template_json: ocr.cloned(),
        is_active: active,
    }))
}
