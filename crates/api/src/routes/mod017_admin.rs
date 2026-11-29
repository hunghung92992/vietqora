//! MOD-017 — Quản trị Hệ thống, Multi-Tenant Đa Lab & Phân quyền.
//!
//! CRUD cho `saas_tenants` (danh sách Lab) và `iam_member_permissions`
//! (ma trận quyền CRUD chi tiết theo module). Truy vấn đọc Lab đi qua
//! `TenantTx` để RLS (`app.current_tenant_id`) áp dụng nhất quán.
//!
//! Phân quyền:
//! - `GET /tenants`: mọi role đã xác thực — `SUPERADMIN` thấy toàn hệ thống,
//!   role khác chỉ thấy Lab của mình.
//! - `POST /tenants`: chỉ `SUPERADMIN`; Lab mới vào `LAB-01 Pending`
//!   (`WS-BR-004`).
//! - Quản lý permission: `SUPERADMIN` hoặc `ADMIN` của chính Lab đó (RBAC Guard).

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::get;
use axum::{Extension, Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vietqora_shared::error::ErrorCode;
use vietqora_shared::response::ApiResponse;
use vietqora_shared::roles::{LabStatus, RoleCode};
use vietqora_shared::tenant::TenantContext;
use vietqora_shared::ApiError;

use crate::auth::rbac;
use crate::auth::tenant_tx::begin_with_tenant;
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/me", get(me))
        .route("/api/v1/tenants", get(list_tenants).post(create_tenant))
        .route(
            "/api/v1/tenants/{id}",
            get(get_tenant).delete(delete_tenant),
        )
        .route(
            "/api/v1/tenants/{id}/permissions",
            get(list_permissions).post(grant_permission),
        )
}

// ------------------------------- DTO ----------------------------------------

/// Khớp 100% `MeResponse` trong `web/src/lib/api.ts`.
#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user_id: Uuid,
    pub email: Option<String>,
    pub full_name: Option<String>,
    pub role: RoleCode,
    pub tenant_id: Uuid,
    pub lab_code: Option<String>,
    pub lab_name: Option<String>,
    pub lab_status: LabStatus,
}

/// `GET /api/v1/me` — hồ sơ người dùng + Lab hiện tại (dùng cho Topbar frontend).
async fn me(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<Json<ApiResponse<MeResponse>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row: (Option<String>, Option<String>, Option<String>) = sqlx::query_as(
        r#"
        select u.email::text, t.lab_code, t.lab_name
        from public.iam_users u
        left join public.saas_tenants t on t.id = u.tenant_id
        where u.id = $1 and u.is_active and not u.is_deleted
        "#,
    )
    .bind(ctx.user_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(ApiError::unauthorized)?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    let (email, lab_code, lab_name) = row;
    Ok(Json(ApiResponse::ok(MeResponse {
        user_id: ctx.user_id,
        email,
        full_name: None,
        role: ctx.role,
        tenant_id: ctx.tenant_id,
        lab_code,
        lab_name,
        lab_status: ctx.lab_status,
    })))
}

#[derive(Debug, Serialize)]
pub struct TenantDto {
    pub id: Uuid,
    pub lab_code: String,
    pub lab_name: String,
    pub status: String,
    pub subscription_plan: String,
    pub created_at_utc: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateTenantRequest {
    pub lab_code: String,
    pub lab_name: String,
    pub subscription_plan: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct MemberPermissionDto {
    pub user_id: Uuid,
    pub module_code: String,
    pub can_view: bool,
    pub can_create: bool,
    pub can_update: bool,
    pub can_delete: bool,
    pub can_approve: bool,
    pub can_export: bool,
}

#[derive(Debug, Deserialize)]
pub struct GrantPermissionRequest {
    pub user_id: Uuid,
    pub module_code: String,
    pub can_view: bool,
    pub can_create: bool,
    pub can_update: bool,
    pub can_delete: bool,
    pub can_approve: bool,
    pub can_export: bool,
}

type TenantRow = (Uuid, String, String, String, String, String);

fn into_dto(row: TenantRow) -> TenantDto {
    let (id, lab_code, lab_name, status, subscription_plan, created_at_utc) = row;
    TenantDto {
        id,
        lab_code,
        lab_name,
        status,
        subscription_plan,
        created_at_utc,
    }
}

// ------------------------------ Handlers ------------------------------------

/// `GET /api/v1/tenants` — danh sách Lab người dùng được thấy.
async fn list_tenants(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<Json<ApiResponse<Vec<TenantDto>>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let is_super = ctx.role == RoleCode::Superadmin;
    let rows = sqlx::query_as::<_, TenantRow>(
        r#"
        select id, lab_code, lab_name, status, subscription_plan, created_at_utc::text
        from public.saas_tenants
        where deleted_at is null
          and ($1 or id = $2)
        order by created_at_utc desc
        limit 200
        "#,
    )
        .bind(is_super)
        .bind(ctx.tenant_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(into_dto).collect(),
    )))
}

/// `GET /api/v1/tenants/:id` — chi tiết một Lab.
async fn get_tenant(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<TenantDto>>, ApiError> {
    if ctx.role != RoleCode::Superadmin && id != ctx.tenant_id {
        return Err(ApiError::forbidden());
    }
    let row = sqlx::query_as::<_, TenantRow>(
        "select id, lab_code, lab_name, status, subscription_plan, created_at_utc::text
         from public.saas_tenants where id = $1",
    )
        .bind(id)
        .fetch_optional(&state.db)
        .await
        .map_err(|_| ApiError::database_unavailable())?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy phòng xét nghiệm."))?;

    Ok(Json(ApiResponse::ok(into_dto(row))))
}

/// `POST /api/v1/tenants` — đăng ký Lab mới, vào trạng thái `LAB-01 Pending`.
async fn create_tenant(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateTenantRequest>,
) -> Result<(StatusCode, Json<ApiResponse<TenantDto>>), ApiError> {
    if ctx.role != RoleCode::Superadmin {
        return Err(ApiError::forbidden());
    }
    let lab_code = body.lab_code.trim().to_ascii_lowercase();
    let lab_name = body.lab_name.trim();
    if lab_code.is_empty()
        || lab_code.len() > 32
        || !lab_code
            .chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
    {
        return Err(ApiError::validation(
            "lab_code phải 1..32 ký tự, chỉ gồm [a-z0-9-_].",
        ));
    }
    if lab_name.is_empty() || lab_name.chars().count() > 200 {
        return Err(ApiError::validation(
            "lab_name phải 1..200 ký tự.",
        ));
    }
    let plan = body.subscription_plan.unwrap_or_else(|| "FREE".to_owned());

    let row = sqlx::query_as::<_, TenantRow>(
        r#"
        insert into public.saas_tenants (lab_code, lab_name, status, subscription_plan)
        values ($1, $2, 'LAB-01', $3)
        returning id, lab_code, lab_name, status, subscription_plan, created_at_utc::text
        "#,
    )
        .bind(&lab_code)
        .bind(lab_name)
        .bind(&plan)
        .fetch_one(&state.db)
        .await
        .map_err(|e| match e {
            sqlx::Error::Database(ref db) if db.code().as_deref() == Some("23505") => {
                ApiError::new(ErrorCode::Conflict, "lab_code đã tồn tại.")
            }
            _ => ApiError::database_unavailable(),
        })?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(into_dto(row)))))
}

/// `DELETE /api/v1/tenants/:id` — soft-delete (đặt `deleted_at`).
async fn delete_tenant(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    if ctx.role != RoleCode::Superadmin {
        return Err(ApiError::forbidden());
    }
    let result = sqlx::query(
        "update public.saas_tenants set deleted_at = now() where id = $1 and deleted_at is null",
    )
    .bind(id)
    .execute(&state.db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Không tìm thấy phòng xét nghiệm."));
    }
    Ok(Json(ApiResponse::ok(())))
}

type PermissionRow = (Uuid, String, bool, bool, bool, bool, bool, bool);

fn into_permission_dto(row: PermissionRow) -> MemberPermissionDto {
    let (user_id, module_code, can_view, can_create, can_update, can_delete, can_approve, can_export) =
        row;
    MemberPermissionDto {
        user_id,
        module_code,
        can_view,
        can_create,
        can_update,
        can_delete,
        can_approve,
        can_export,
    }
}

/// `GET /api/v1/tenants/:id/permissions` — ma trận quyền của Lab.
async fn list_permissions(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<Vec<MemberPermissionDto>>>, ApiError> {
    rbac::check_may_approve(ctx.role)?;
    if ctx.role != RoleCode::Superadmin && id != ctx.tenant_id {
        return Err(ApiError::forbidden());
    }
    let rows = sqlx::query_as::<_, PermissionRow>(
        r#"
        select user_id, module_code, can_view, can_create, can_update, can_delete, can_approve, can_export
        from public.iam_member_permissions
        where tenant_id = $1
        order by module_code, user_id
        "#,
    )
        .bind(id)
        .fetch_all(&state.db)
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(into_permission_dto).collect(),
    )))
}

/// `POST /api/v1/tenants/:id/permissions` — cấp/cập nhật quyền cho thành viên.
async fn grant_permission(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    Json(body): Json<GrantPermissionRequest>,
) -> Result<(StatusCode, Json<ApiResponse<MemberPermissionDto>>), ApiError> {
    rbac::check_may_approve(ctx.role)?;
    let target_tenant = if ctx.role == RoleCode::Superadmin {
        id
    } else {
        ctx.tenant_id
    };
    if !is_valid_module_code(&body.module_code) {
        return Err(ApiError::validation(
            "module_code phải theo dạng MOD-001..MOD-018.",
        ));
    }

    let row = sqlx::query_as::<_, PermissionRow>(
        r#"
        insert into public.iam_member_permissions (
            tenant_id, user_id, module_code, can_view, can_create,
            can_update, can_delete, can_approve, can_export, updated_by
        )
        values ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        on conflict (tenant_id, user_id, module_code)
        do update set
            can_view = excluded.can_view,
            can_create = excluded.can_create,
            can_update = excluded.can_update,
            can_delete = excluded.can_delete,
            can_approve = excluded.can_approve,
            can_export = excluded.can_export,
            updated_by = excluded.updated_by,
            updated_at_utc = now()
        returning user_id, module_code, can_view, can_create, can_update, can_delete, can_approve, can_export
        "#,
    )
        .bind(target_tenant)
        .bind(body.user_id)
        .bind(&body.module_code)
        .bind(body.can_view)
        .bind(body.can_create)
        .bind(body.can_update)
        .bind(body.can_delete)
        .bind(body.can_approve)
        .bind(body.can_export)
        .bind(ctx.user_id)
        .fetch_one(&state.db)
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(into_permission_dto(row))),
    ))
}

fn is_valid_module_code(code: &str) -> bool {
    let Some(num) = code.strip_prefix("MOD-") else {
        return false;
    };
    num.len() == 3
        && num.chars().all(|c| c.is_ascii_digit())
        && matches!(num.parse::<u8>(), Ok(1..=18))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn module_code_validation() {
        assert!(is_valid_module_code("MOD-001"));
        assert!(is_valid_module_code("MOD-017"));
        assert!(is_valid_module_code("MOD-018"));
        assert!(!is_valid_module_code("MOD-000"));
        assert!(!is_valid_module_code("MOD-019"));
        assert!(!is_valid_module_code("MOD-1"));
        assert!(!is_valid_module_code("mod-003"));
        assert!(!is_valid_module_code("MOD-0a3"));
        assert!(!is_valid_module_code(""));
    }
}
