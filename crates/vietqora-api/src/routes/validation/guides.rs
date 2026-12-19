use super::guide_model::{
    GUIDE_BY_CODE, GUIDE_SELECT, GuideDto, GuideRow, UpdateGuideRequest, map_guide,
};
use super::guide_url::validate_safe_video_url;
use super::pii::{ensure_validation_zero_pii_json, ensure_validation_zero_pii_text};
use super::{PROTOCOL_REGISTRY, ensure_read, ensure_validation_enabled};
use crate::auth::require_validation_guide_edit;
use crate::state::AppState;
use axum::extract::{Path, State};
use axum::routing::{get, post, put};
use axum::{Extension, Json, Router};
use chrono::Utc;
use serde_json::{Value, json};
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/validation/guides", get(list_guides))
        .route(
            "/api/v1/validation/guides/{protocol_code}/ensure",
            post(ensure_guide),
        )
        .route(
            "/api/v1/validation/guides/{protocol_code}",
            put(update_guide).delete(reset_guide),
        )
}

async fn list_guides(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<GuideDto>>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let rows: Vec<GuideRow> = sqlx::query_as(GUIDE_SELECT)
        .bind(tx.tenant_id())
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(rows.into_iter().map(map_guide).collect()))
}

async fn ensure_guide(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(raw): Path<String>,
) -> Result<ApiResponse<GuideDto>, ApiError> {
    require_validation_guide_edit(&ctx)?;
    let code = canonical_code(&raw)?;
    let meta = PROTOCOL_REGISTRY
        .get(&code)
        .ok_or_else(|| ApiError::validation("Chuẩn validation không nằm trong danh mục."))?
        .metadata();
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    sqlx::query(r#"INSERT INTO public.validation_protocol_guides(tenant_id,protocol_code,section_ref,sample_prep_title,principles_json,records_to_keep_json,video_title,video_duration_hint,updated_by) VALUES($1,$2,$3,$4,'["Hướng dẫn thực hiện theo quy trình đã phê duyệt."]','["Hồ sơ kết quả kiểm định."]',$5,'Chưa cung cấp',$6) ON CONFLICT(tenant_id,protocol_code) DO NOTHING"#)
        .bind(tenant).bind(&code).bind(meta.standard_ref).bind("Chuẩn bị mẫu theo quy trình lab").bind(meta.name_vi).bind(ctx.user_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    let row = fetch_guide(&mut tx, tenant, &code).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(map_guide(row)))
}

async fn update_guide(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(raw): Path<String>,
    Json(req): Json<UpdateGuideRequest>,
) -> Result<ApiResponse<GuideDto>, ApiError> {
    require_validation_guide_edit(&ctx)?;
    let code = canonical_code(&raw)?;
    let protocol = PROTOCOL_REGISTRY
        .get(&code)
        .ok_or_else(|| ApiError::validation("Chuẩn validation không nằm trong danh mục."))?;
    let _metadata = protocol.metadata();
    for (text, label, max) in [
        (&req.section_ref, "section_ref", 160),
        (&req.sample_prep_title, "sample_prep_title", 200),
        (&req.video_title, "video_title", 200),
        (&req.video_duration_hint, "video_duration_hint", 32),
    ] {
        validate_text(text, label, max)?;
    }
    validate_text_list(&req.principles, "principles")?;
    validate_text_list(&req.records_to_keep, "records_to_keep")?;
    let principles = json!(
        req.principles
            .iter()
            .map(|v| v.trim())
            .collect::<Vec<&str>>()
    );
    let records = json!(
        req.records_to_keep
            .iter()
            .map(|v| v.trim())
            .collect::<Vec<&str>>()
    );
    ensure_validation_zero_pii_json(&principles)?;
    ensure_validation_zero_pii_json(&records)?;
    let source = req.video_source_type.trim().to_ascii_uppercase();
    let (url, file_id) = match source.as_str() {
        "URL" => {
            let safe = validate_safe_video_url(req.video_url.as_deref().unwrap_or_default())?;
            (Some(safe), None)
        }
        "UPLOAD" => (
            None,
            Some(
                req.video_file_id
                    .ok_or_else(|| ApiError::validation("video_file_id bắt buộc với UPLOAD."))?,
            ),
        ),
        "NONE" => (None, None),
        _ => {
            return Err(ApiError::validation(
                "video_source_type chỉ nhận NONE, URL hoặc UPLOAD.",
            ));
        }
    };
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM public.validation_protocol_guides WHERE tenant_id=$1 AND protocol_code=$2 FOR UPDATE")
        .bind(tenant).bind(&code).fetch_optional(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    let guide_id = existing.unwrap_or_else(Uuid::new_v4);
    if let Some(id) = file_id {
        verify_video_owner(&mut tx, tenant, id, guide_id).await?;
    }
    sqlx::query("INSERT INTO public.validation_protocol_guides(id,tenant_id,protocol_code,section_ref,sample_prep_title,principles_json,records_to_keep_json,video_title,video_duration_hint,video_source_type,video_url,video_file_id,updated_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13) ON CONFLICT(tenant_id,protocol_code) DO UPDATE SET section_ref=excluded.section_ref,sample_prep_title=excluded.sample_prep_title,principles_json=excluded.principles_json,records_to_keep_json=excluded.records_to_keep_json,video_title=excluded.video_title,video_duration_hint=excluded.video_duration_hint,video_source_type=excluded.video_source_type,video_url=excluded.video_url,video_file_id=excluded.video_file_id,updated_by=excluded.updated_by,updated_at=now()")
        .bind(guide_id).bind(tenant).bind(&code).bind(req.section_ref.trim()).bind(req.sample_prep_title.trim()).bind(principles).bind(records).bind(req.video_title.trim()).bind(req.video_duration_hint.trim()).bind(source).bind(url).bind(file_id).bind(ctx.user_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    validate_row_binding(&mut tx, tenant, &code, guide_id).await?;
    let row = fetch_guide(&mut tx, tenant, &code).await?;
    append_guide_audit(
        &mut tx,
        &ctx,
        "VALIDATION_GUIDE_UPSERT",
        None,
        Some(json!({"protocol_code":code})),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(map_guide(row)))
}

async fn validate_row_binding(
    tx: &mut TenantTx<'_>,
    tenant: Uuid,
    code: &str,
    guide_id: Uuid,
) -> Result<(), ApiError> {
    let exists:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.validation_protocol_guides WHERE tenant_id=$1 AND protocol_code=$2 AND id=$3)")
        .bind(tenant).bind(code).bind(guide_id).fetch_one(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    if exists {
        Ok(())
    } else {
        Err(ApiError::conflict(
            "Guide id changed during concurrent update.",
        ))
    }
}

async fn reset_guide(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(raw): Path<String>,
) -> Result<ApiResponse<Value>, ApiError> {
    require_validation_guide_edit(&ctx)?;
    let code = canonical_code(&raw)?;
    if PROTOCOL_REGISTRY.get(&code).is_none() {
        return Err(ApiError::validation(
            "Chuẩn validation không nằm trong danh mục.",
        ));
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let result = sqlx::query(
        "DELETE FROM public.validation_protocol_guides WHERE tenant_id=$1 AND protocol_code=$2",
    )
    .bind(tx.tenant_id())
    .bind(&code)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(db_error)?;
    let restored = result.rows_affected() > 0;
    append_guide_audit(
        &mut tx,
        &ctx,
        "VALIDATION_GUIDE_RESET",
        None,
        Some(json!({"protocol_code":code,"restored_default":restored})),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"protocol_code":code,"restored_default":restored}),
    ))
}

async fn fetch_guide(
    tx: &mut TenantTx<'_>,
    tenant: Uuid,
    code: &str,
) -> Result<GuideRow, ApiError> {
    sqlx::query_as(GUIDE_BY_CODE)
        .bind(tenant)
        .bind(code)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(db_error)?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy hướng dẫn validation."))
}

async fn verify_video_owner(
    tx: &mut TenantTx<'_>,
    tenant: Uuid,
    file: Uuid,
    guide: Uuid,
) -> Result<(), ApiError> {
    let valid:bool=sqlx::query_scalar("SELECT EXISTS(SELECT 1 FROM public.evidence_files WHERE tenant_id=$1 AND id=$2 AND owner_module='MOD-002' AND owner_id=$3 AND slot_code='VALIDATION_GUIDE_VIDEO' AND status='COMMITTED' AND mime_type IN ('video/mp4','video/webm'))").bind(tenant).bind(file).bind(guide).fetch_one(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    if valid {
        Ok(())
    } else {
        Err(ApiError::validation(
            "Tệp video chưa COMMITTED hoặc không thuộc slot hướng dẫn hợp lệ.",
        ))
    }
}

async fn append_guide_audit(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    action: &str,
    before: Option<Value>,
    after: Option<Value>,
) -> Result<(), ApiError> {
    append_audit_log(
        tx,
        &AuditRecordInput {
            module_code: "MOD-002".into(),
            action: action.into(),
            is_high_risk: false,
            before_json: before,
            after_json: after,
            reason: None,
            ip_addr: None,
            created_at: Utc::now(),
        },
    )
    .await?;
    let _ = ctx;
    Ok(())
}

fn canonical_code(raw: &str) -> Result<String, ApiError> {
    let code = raw.trim().to_ascii_uppercase();
    if PROTOCOL_REGISTRY.get(&code).is_some() {
        Ok(code)
    } else {
        Err(ApiError::validation(
            "Chuẩn validation không nằm trong danh mục.",
        ))
    }
}
fn validate_text(raw: &str, label: &str, max: usize) -> Result<(), ApiError> {
    let value = raw.trim();
    if value.is_empty() || value.chars().count() > max {
        return Err(ApiError::validation(format!(
            "{label} phải có từ 1 đến {max} ký tự."
        )));
    }
    ensure_validation_zero_pii_text(value)
}
fn validate_text_list(values: &[String], label: &str) -> Result<(), ApiError> {
    if !(1..=20).contains(&values.len()) || values.iter().any(|v| v.trim().is_empty()) {
        return Err(ApiError::validation(format!(
            "{label} phải gồm 1 đến 20 dòng không rỗng."
        )));
    }
    for value in values {
        validate_text(value, label, 500)?;
    }
    Ok(())
}
fn db_error(error: sqlx::Error) -> ApiError {
    tracing::error!(error=%error,"validation guides database operation failed");
    ApiError::database_unavailable()
}
