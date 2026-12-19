use super::guard::{require_item_edit, valid_module, validate_content, validate_title_slug};
use crate::{
    routes::{
        auth::extract_client_ip,
        mod014_equipment::{ensure_lab_read_access, ensure_module_enabled},
    },
    state::AppState,
};
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{patch, post},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::FromRow;
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/knowledge/items", post(create_item))
        .route(
            "/api/v1/knowledge/items/{id}",
            patch(update_item).delete(delete_item),
        )
        .route("/api/v1/knowledge/items/{id}/publish", post(publish_item))
        .route("/api/v1/knowledge/items/{id}/archive", post(archive_item))
}
#[derive(Debug, Deserialize)]
struct CreateItem {
    module_code: String,
    scope: String,
    title: String,
    slug: String,
    content_json: Value,
    is_pinned: Option<bool>,
    require_ack: Option<bool>,
}
#[derive(Debug, Deserialize)]
struct UpdateItem {
    title: Option<String>,
    slug: Option<String>,
    content_json: Option<Value>,
    is_pinned: Option<bool>,
    require_ack: Option<bool>,
}
#[derive(Debug, FromRow)]
struct Existing {
    tenant_id: Option<Uuid>,
    module_code: String,
    title: String,
    slug: String,
    status: String,
    content_json: Value,
}

async fn create_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateItem>,
) -> Result<ApiResponse<Value>, ApiError> {
    ctx.ensure_user_active()?;
    let module = req.module_code.trim().to_ascii_uppercase();
    if !valid_module(&module) {
        return Err(ApiError::validation("module_code không hợp lệ."));
    }
    let scope = req.scope.trim().to_ascii_uppercase();
    if !["GLOBAL", "LAB"].contains(&scope.as_str()) {
        return Err(ApiError::validation("scope không hợp lệ."));
    }
    let global = scope == "GLOBAL";
    require_item_edit(&ctx, &module, global)?;
    if !global {
        ensure_lab_read_access(&ctx)?;
    }
    validate_title_slug(&req.title, &req.slug)?;
    validate_content(&req.content_json)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    if !global {
        ensure_module_enabled(&mut tx, &ctx, &module).await?;
    }
    let tenant = if global { None } else { Some(ctx.tenant_id) };
    let id:Uuid=sqlx::query_scalar("INSERT INTO public.knowledge_items(tenant_id,module_code,title,slug,content_json,created_by,is_pinned,require_ack) VALUES($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id").bind(tenant).bind(&module).bind(&req.title).bind(&req.slug).bind(&req.content_json).bind(ctx.user_id).bind(req.is_pinned.unwrap_or(false)).bind(req.require_ack.unwrap_or(false)).fetch_one(tx.tx_mut().as_mut()).await.map_err(map_db)?;
    audit(
        &mut tx,
        &ctx,
        &headers,
        &module,
        "CREATE",
        None,
        json!({"id":id,"scope":scope,"module_code":module}),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({"id":id})))
}
async fn load(tx: &mut TenantTx<'_>, id: Uuid) -> Result<Existing, ApiError> {
    sqlx::query_as::<_,Existing>("SELECT tenant_id,module_code,title,slug,status,content_json FROM public.knowledge_items WHERE id=$1 FOR UPDATE").bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(map_db)?.ok_or_else(||ApiError::not_found("Không tìm thấy nội dung tri thức."))
}
async fn update_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<UpdateItem>,
) -> Result<ApiResponse<Value>, ApiError> {
    ctx.ensure_user_active()?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let old = load(&mut tx, id).await?;
    let global = old.tenant_id.is_none();
    require_item_edit(&ctx, &old.module_code, global)?;
    if old.tenant_id.is_some_and(|t| t != ctx.tenant_id) {
        return Err(ApiError::not_found("Không tìm thấy nội dung tri thức."));
    }
    if !global {
        ensure_module_enabled(&mut tx, &ctx, &old.module_code).await?;
    }
    if old.status == "ARCHIVED" {
        return Err(ApiError::conflict("Nội dung đã lưu trữ."));
    }
    let title = req.title.unwrap_or(old.title.clone());
    let slug = req.slug.unwrap_or(old.slug.clone());
    let content = req.content_json.unwrap_or(old.content_json.clone());
    validate_title_slug(&title, &slug)?;
    validate_content(&content)?;
    sqlx::query("UPDATE public.knowledge_items SET title=$2,slug=$3,content_json=$4,is_pinned=COALESCE($5,is_pinned),require_ack=COALESCE($6,require_ack),status='DRAFT',published_at=NULL WHERE id=$1").bind(id).bind(&title).bind(&slug).bind(&content).bind(req.is_pinned).bind(req.require_ack).execute(tx.tx_mut().as_mut()).await.map_err(map_db)?;
    audit(
        &mut tx,
        &ctx,
        &headers,
        &old.module_code,
        "UPDATE",
        Some(json!({"id":id,"status":old.status})),
        json!({"id":id,"status":"DRAFT"}),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({"id":id})))
}
async fn publish_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<Value>, ApiError> {
    transition(State(state), ctx, id, headers, true).await
}
async fn archive_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<Value>, ApiError> {
    transition(State(state), ctx, id, headers, false).await
}
async fn transition(
    State(state): State<AppState>,
    ctx: TenantContext,
    id: Uuid,
    headers: HeaderMap,
    publish: bool,
) -> Result<ApiResponse<Value>, ApiError> {
    ctx.ensure_user_active()?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let old = load(&mut tx, id).await?;
    require_item_edit(&ctx, &old.module_code, old.tenant_id.is_none())?;
    if old.tenant_id.is_some_and(|t| t != ctx.tenant_id) {
        return Err(ApiError::not_found("Không tìm thấy nội dung tri thức."));
    }
    if old.tenant_id.is_some() {
        ensure_module_enabled(&mut tx, &ctx, &old.module_code).await?;
    }
    let status = if publish { "PUBLISHED" } else { "ARCHIVED" };
    sqlx::query("UPDATE public.knowledge_items SET status=$2,published_at=CASE WHEN $2='PUBLISHED' THEN now() ELSE published_at END WHERE id=$1").bind(id).bind(status).execute(tx.tx_mut().as_mut()).await.map_err(map_db)?;
    audit(
        &mut tx,
        &ctx,
        &headers,
        &old.module_code,
        if publish { "PUBLISH" } else { "ARCHIVE" },
        Some(json!({"id":id,"status":old.status})),
        json!({"id":id,"status":status}),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({"id":id,"status":status})))
}
async fn delete_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<Value>, ApiError> {
    ctx.ensure_user_active()?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let old = load(&mut tx, id).await?;
    require_item_edit(&ctx, &old.module_code, old.tenant_id.is_none())?;
    if old.tenant_id.is_some_and(|t| t != ctx.tenant_id) {
        return Err(ApiError::not_found("Không tìm thấy nội dung tri thức."));
    }
    if old.status != "DRAFT" {
        return Err(ApiError::conflict("Chỉ có thể xóa bản nháp."));
    }
    if old.tenant_id.is_some() {
        ensure_module_enabled(&mut tx, &ctx, &old.module_code).await?;
    }
    sqlx::query("DELETE FROM public.knowledge_items WHERE id=$1")
        .bind(id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(map_db)?;
    audit(
        &mut tx,
        &ctx,
        &headers,
        &old.module_code,
        "DELETE",
        Some(json!({"id":id,"status":old.status})),
        json!({"deleted":true}),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({"id":id})))
}
async fn audit(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    headers: &HeaderMap,
    module: &str,
    action: &str,
    before: Option<Value>,
    after: Value,
) -> Result<(), ApiError> {
    append_audit_log(
        tx,
        &AuditRecordInput {
            module_code: module.into(),
            action: format!("KNOWLEDGE_{action}"),
            is_high_risk: true,
            before_json: before,
            after_json: Some(json!({"actor_id":ctx.user_id,"details":after})),
            reason: None,
            ip_addr: extract_client_ip(headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    Ok(())
}
fn map_db(e: sqlx::Error) -> ApiError {
    if let Some(db) = e.as_database_error() {
        if db.code().as_deref() == Some("23505") {
            return ApiError::conflict("Slug đã được sử dụng.");
        }
        if db.code().as_deref() == Some("42501") {
            return ApiError::forbidden();
        }
    }
    tracing::error!(error=%e,"knowledge studio database error");
    ApiError::database_unavailable()
}
