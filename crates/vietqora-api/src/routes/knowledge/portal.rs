use super::guard::{MODULES, valid_module};
use crate::{
    routes::mod014_equipment::{ensure_lab_read_access, ensure_module_enabled},
    state::AppState,
};
use axum::{
    Extension, Router,
    extract::{Path, Query, State},
    routing::get,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::FromRow;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, RoleCode, TenantContext, knowledge_mod_to_page_key};
use vietqora_storage::{
    DEFAULT_LOGO_GET_TTL_SECS, StorageClient, is_allowed_logo_mime, validate_tenant_logo_s3_key,
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/knowledge/items", get(list_items))
        .route("/api/v1/knowledge/items/{id}", get(get_item))
        .route("/api/v1/knowledge/summary", get(summary))
}

#[derive(Debug, Deserialize)]
pub(super) struct ItemQuery {
    module_code: Option<String>,
    scope: Option<String>,
    status: Option<String>,
    is_pinned: Option<bool>,
    q: Option<String>,
    limit: Option<i64>,
    offset: Option<i64>,
}

#[derive(Debug, FromRow)]
struct ItemDbRow {
    id: Uuid,
    tenant_id: Option<Uuid>,
    module_code: String,
    title: String,
    slug: String,
    status: String,
    is_pinned: bool,
    require_ack: bool,
    content_json: serde_json::Value,
    published_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
    thumbnail_s3_key: Option<String>,
}

#[derive(Debug, Serialize)]
struct ItemRow {
    id: Uuid,
    tenant_id: Option<Uuid>,
    module_code: String,
    title: String,
    slug: String,
    status: String,
    is_pinned: bool,
    require_ack: bool,
    content_json: serde_json::Value,
    published_at: Option<DateTime<Utc>>,
    updated_at: DateTime<Utc>,
    thumbnail_url: Option<String>,
}

fn sign_knowledge_image_url_with_storage(
    storage: Option<&StorageClient>,
    tenant_id: Option<Uuid>,
    s3_key: Option<&str>,
) -> Option<String> {
    let tid = tenant_id?;
    let key = s3_key.map(str::trim).filter(|s| !s.is_empty())?;
    if validate_tenant_logo_s3_key(tid, key).is_err() {
        return None;
    }
    storage?
        .presign_inline_get(key, DEFAULT_LOGO_GET_TTL_SECS)
        .ok()
        .map(|(url, _)| url)
}

fn sign_knowledge_image_url(
    state: &AppState,
    tenant_id: Option<Uuid>,
    s3_key: Option<&str>,
) -> Option<String> {
    sign_knowledge_image_url_with_storage(state.storage.as_ref(), tenant_id, s3_key)
}

impl ItemDbRow {
    fn into_response(self, state: &AppState) -> ItemRow {
        let thumbnail_url =
            sign_knowledge_image_url(state, self.tenant_id, self.thumbnail_s3_key.as_deref());
        ItemRow {
            id: self.id,
            tenant_id: self.tenant_id,
            module_code: self.module_code,
            title: self.title,
            slug: self.slug,
            status: self.status,
            is_pinned: self.is_pinned,
            require_ack: self.require_ack,
            content_json: self.content_json,
            published_at: self.published_at,
            updated_at: self.updated_at,
            thumbnail_url,
        }
    }
}

async fn list_items(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<ItemQuery>,
) -> Result<ApiResponse<Vec<ItemRow>>, ApiError> {
    ctx.ensure_user_active()?;
    ensure_lab_read_access(&ctx)?;
    if let Some(m) = q.module_code.as_deref() {
        if !valid_module(m) && m != "MOD-002" {
            return Err(ApiError::validation("module_code không hợp lệ."));
        }
        if let Some(page_key) = knowledge_mod_to_page_key(m)
            && !ctx.can_view_page(page_key)
        {
            return Err(ApiError::forbidden());
        }
    }
    let scope = q.scope.as_deref().unwrap_or("ALL").to_ascii_uppercase();
    if !["ALL", "GLOBAL", "LAB"].contains(&scope.as_str()) {
        return Err(ApiError::validation("scope không hợp lệ."));
    }
    let status = q
        .status
        .as_deref()
        .unwrap_or("PUBLISHED")
        .to_ascii_uppercase();
    if !["DRAFT", "PENDING", "PUBLISHED", "ARCHIVED"].contains(&status.as_str()) {
        return Err(ApiError::validation("status không hợp lệ."));
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    if let Some(module) = q.module_code.as_deref() {
        if module != "MOD-002" || ctx.role != RoleCode::SuperAdmin {
            ensure_module_enabled(&mut tx, &ctx, module).await?;
        }
    }
    let enabled_modules: Vec<String> = if ctx.role == RoleCode::SuperAdmin {
        Vec::new()
    } else {
        let raw: Vec<String> = sqlx::query_scalar(
            "SELECT enabled_modules FROM public.tenants WHERE id=$1 AND deleted_at IS NULL",
        )
        .bind(ctx.tenant_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy phòng xét nghiệm."))?;
        raw.into_iter()
            .filter(|m| {
                knowledge_mod_to_page_key(m).is_none_or(|page_key| ctx.can_view_page(page_key))
            })
            .collect()
    };
    let can_review_lab = ctx.role.is_lab_admin_or_super();
    let can_review_global = ctx.role == RoleCode::SuperAdmin;
    let editable_modules: Vec<String> = MODULES
        .iter()
        .copied()
        .filter(|m| ctx.can_edit_knowledge_mod(m))
        .map(str::to_owned)
        .collect();
    let limit = q.limit.unwrap_or(50).clamp(1, 100);
    let offset = q.offset.unwrap_or(0).max(0);
    let is_non_super = ctx.role != RoleCode::SuperAdmin;
    let db_rows = sqlx::query_as::<_, ItemDbRow>(
        r#"SELECT ki.id, ki.tenant_id, ki.module_code, ki.title, ki.slug, ki.status,
                  ki.is_pinned, ki.require_ack, ki.content_json, ki.published_at, ki.updated_at,
                  thumb.s3_key AS thumbnail_s3_key
           FROM public.knowledge_items ki
           LEFT JOIN LATERAL (
               SELECT ef.s3_key
               FROM public.evidence_files ef
               WHERE ki.tenant_id IS NOT NULL
                 AND ef.tenant_id = ki.tenant_id
                 AND ef.owner_module = ki.module_code
                 AND ef.owner_id = ki.id
                 AND ef.status = 'COMMITTED'
                 AND ef.mime_type IN ('image/png', 'image/jpeg', 'image/webp')
               ORDER BY ef.uploaded_at DESC
               LIMIT 1
           ) thumb ON true
           WHERE ($1::text IS NULL OR ki.module_code = $1)
             AND ($2 = 'ALL' OR ($2 = 'GLOBAL' AND ki.tenant_id IS NULL) OR ($2 = 'LAB' AND ki.tenant_id IS NOT NULL))
             AND ($3::boolean IS NULL OR ki.is_pinned = $3)
             AND ($4::text IS NULL OR app.unaccent_immutable(ki.title) ILIKE '%' || app.unaccent_immutable($4) || '%' OR app.unaccent_immutable(ki.title) % app.unaccent_immutable($4))
             AND (NOT $11 OR ki.module_code = ANY($12))
             AND (($6 = 'PUBLISHED' AND ki.status = 'PUBLISHED') OR ($6 <> 'PUBLISHED' AND ki.status = $6 AND ((ki.tenant_id IS NULL AND $10) OR (ki.tenant_id IS NOT NULL AND ($5 OR ki.module_code = ANY($9))))))
           ORDER BY ki.is_pinned DESC, ki.published_at DESC NULLS LAST, ki.updated_at DESC
           LIMIT $7 OFFSET $8"#,
    )
    .bind(q.module_code)
    .bind(scope)
    .bind(q.is_pinned)
    .bind(q.q)
    .bind(can_review_lab)
    .bind(status)
    .bind(limit)
    .bind(offset)
    .bind(editable_modules)
    .bind(can_review_global)
    .bind(is_non_super)
    .bind(enabled_modules)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "knowledge list query failed");
        ApiError::database_unavailable()
    })?;
    tx.commit().await?;
    let rows = db_rows
        .into_iter()
        .map(|row| row.into_response(&state))
        .collect();
    Ok(ApiResponse::ok(rows))
}

#[derive(Debug, FromRow)]
struct FileDbRow {
    id: Uuid,
    file_name: String,
    mime_type: String,
    file_size_bytes: i64,
    sha256: String,
    uploaded_at: DateTime<Utc>,
    s3_key: String,
}

#[derive(Debug, Serialize)]
struct FileRow {
    id: Uuid,
    file_name: String,
    mime_type: String,
    file_size_bytes: i64,
    sha256: String,
    uploaded_at: DateTime<Utc>,
    preview_url: Option<String>,
}
#[derive(Debug, Serialize, FromRow)]
struct PracticeRow {
    id: Uuid,
    score_pct: f64,
    completed_at: DateTime<Utc>,
}
#[derive(Debug, Serialize)]
struct ItemDetail {
    item: ItemRow,
    evidence_files: Vec<FileRow>,
    recent_practice: Vec<PracticeRow>,
}

async fn get_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<ItemDetail>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let db_item = sqlx::query_as::<_, ItemDbRow>(
        "SELECT id, tenant_id, module_code, title, slug, status, is_pinned, require_ack, content_json, published_at, updated_at, NULL::text AS thumbnail_s3_key FROM public.knowledge_items WHERE id=$1",
    )
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %id, "knowledge detail query failed");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy nội dung tri thức."))?;
    let may_review = if db_item.tenant_id.is_none() {
        ctx.role == RoleCode::SuperAdmin
    } else if db_item.module_code == "MOD-002" {
        ctx.role.is_lab_admin_or_super()
    } else {
        ctx.can_edit_knowledge_mod(&db_item.module_code)
    };
    if db_item.status != "PUBLISHED" && !may_review {
        return Err(ApiError::not_found("Không tìm thấy nội dung tri thức."));
    }
    if db_item.tenant_id.is_some_and(|t| t != ctx.tenant_id) {
        return Err(ApiError::not_found("Không tìm thấy nội dung tri thức."));
    }
    if let Some(page_key) = knowledge_mod_to_page_key(&db_item.module_code)
        && !ctx.can_view_page(page_key)
    {
        return Err(ApiError::forbidden());
    }
    if db_item.module_code != "MOD-002" || ctx.role != RoleCode::SuperAdmin {
        ensure_module_enabled(&mut tx, &ctx, &db_item.module_code).await?;
    }
    let db_files = if db_item.tenant_id == Some(ctx.tenant_id) {
        sqlx::query_as::<_, FileDbRow>(
            "SELECT id, file_name, mime_type, file_size_bytes, sha256, uploaded_at, s3_key FROM public.evidence_files WHERE tenant_id=$1 AND owner_module=$2 AND owner_id=$3 AND status='COMMITTED' ORDER BY uploaded_at DESC LIMIT 200",
        )
        .bind(ctx.tenant_id)
        .bind(&db_item.module_code)
        .bind(id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?
    } else {
        Vec::new()
    };
    let recent = sqlx::query_as::<_, PracticeRow>("SELECT id,score_pct::float8 AS score_pct,completed_at FROM public.knowledge_practice_logs WHERE tenant_id=$1 AND user_id=$2 AND item_id=$3 ORDER BY completed_at DESC LIMIT 10").bind(ctx.tenant_id).bind(ctx.user_id).bind(id).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await?;
    let item_tenant_id = db_item.tenant_id;
    let files: Vec<FileRow> = db_files
        .into_iter()
        .map(|file| {
            let preview_url = if is_allowed_logo_mime(&file.mime_type) {
                sign_knowledge_image_url(&state, item_tenant_id, Some(&file.s3_key))
            } else {
                None
            };
            FileRow {
                id: file.id,
                file_name: file.file_name,
                mime_type: file.mime_type,
                file_size_bytes: file.file_size_bytes,
                sha256: file.sha256,
                uploaded_at: file.uploaded_at,
                preview_url,
            }
        })
        .collect();
    let mut item = db_item.into_response(&state);
    item.thumbnail_url = files.iter().find_map(|file| file.preview_url.clone());
    Ok(ApiResponse::ok(ItemDetail {
        item,
        evidence_files: files,
        recent_practice: recent,
    }))
}

#[derive(Debug, Serialize, FromRow)]
struct CountRow {
    module_code: String,
    published_count: i64,
}
async fn summary(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let is_non_super = ctx.role != RoleCode::SuperAdmin;
    let enabled_modules: Vec<String> = if ctx.role == RoleCode::SuperAdmin {
        Vec::new()
    } else {
        let raw: Vec<String> = sqlx::query_scalar(
            "SELECT enabled_modules FROM public.tenants WHERE id=$1 AND deleted_at IS NULL",
        )
        .bind(ctx.tenant_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy phòng xét nghiệm."))?;
        raw.into_iter()
            .filter(|m| {
                knowledge_mod_to_page_key(m).is_none_or(|page_key| ctx.can_view_page(page_key))
            })
            .collect()
    };
    let counts = sqlx::query_as::<_, CountRow>("SELECT modules.module_code, count(items.id)::bigint AS published_count FROM unnest($1::text[]) AS modules(module_code) LEFT JOIN public.knowledge_items AS items ON items.module_code=modules.module_code AND items.status='PUBLISHED' AND (NOT $2 OR items.module_code=ANY($3)) GROUP BY modules.module_code ORDER BY modules.module_code").bind(&MODULES[..]).bind(is_non_super).bind(&enabled_modules).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let cme: (i64, Option<f64>) = sqlx::query_as("SELECT count(*)::bigint, avg(score_pct)::float8 FROM public.knowledge_practice_logs WHERE tenant_id=$1 AND user_id=$2").bind(ctx.tenant_id).bind(ctx.user_id).fetch_one(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"published":counts,"cme":{"completed":cme.0,"average_score_pct":cme.1}}),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use vietqora_storage::StorageConfig;

    #[test]
    fn knowledge_inline_image_signing_enforces_tenant_and_safe_image_types() {
        let cfg = StorageConfig::new(
            "http://minio:9000",
            "us-east-1",
            "test-access",
            "test-secret",
        )
        .with_public_endpoint("https://s3.vietqora.io.vn");
        let storage = StorageClient::new(cfg).expect("storage client");
        let tenant_a = Uuid::new_v4();
        let tenant_b = Uuid::new_v4();
        let item_id = Uuid::new_v4();
        let file_id = Uuid::new_v4();
        let valid_key = format!("{tenant_a}/MOD-005/{item_id}/{file_id}_bach-cau-trung-tinh.jpg");

        let signed =
            sign_knowledge_image_url_with_storage(Some(&storage), Some(tenant_a), Some(&valid_key))
                .expect("committed jpeg must sign inline URL");
        assert!(signed.starts_with("https://s3.vietqora.io.vn/vietqora-evidence/"));
        assert!(signed.contains("X-Amz-Signature="));
        assert!(signed.contains("response-content-type=image%2Fjpeg"));

        // Chặn cross-tenant, global (None), staging và SVG
        assert!(
            sign_knowledge_image_url_with_storage(Some(&storage), Some(tenant_b), Some(&valid_key))
                .is_none()
        );
        assert!(
            sign_knowledge_image_url_with_storage(Some(&storage), None, Some(&valid_key)).is_none()
        );
        let staging_key = format!("{tenant_a}/_staging/{file_id}_slide.jpg");
        assert!(
            sign_knowledge_image_url_with_storage(
                Some(&storage),
                Some(tenant_a),
                Some(&staging_key)
            )
            .is_none()
        );
        let svg_key = format!("{tenant_a}/MOD-005/{item_id}/{file_id}_xss.svg");
        assert!(
            sign_knowledge_image_url_with_storage(Some(&storage), Some(tenant_a), Some(&svg_key))
                .is_none()
        );
    }
}
