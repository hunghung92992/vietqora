//! Auth middleware (`v3.0-RS` — Supabase Auth Hybrid):
//! 1. Trích Bearer token từ `Authorization: Bearer <token>`.
//! 2. Xác minh chữ ký & hạn dùng qua `JwksVerifier` (RS256/ES256).
//! 3. Tải `public.users` + `public.tenants` (cờ `is_active`, 7 `permission_flags`, `scoped_permissions`).
//! 4. Thu hồi tức thời bằng `401 ACCOUNT_DISABLED` nếu `is_active = false`.
//! 5. Inject [`TenantContext`] vào request extension.

use axum::extract::{Request, State};
use axum::http::header::{self, HeaderMap};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use uuid::Uuid;

use vietqora_domain::{
    ApiError, LabStatus, PermissionFlag, RoleCode, ScopedPermissions, TenantContext,
};

use crate::state::AppState;

type UserContextRow = (Uuid, String, bool, Vec<String>, serde_json::Value, Option<String>);

pub async fn auth_middleware(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut req: Request,
    next: Next,
) -> Response {
    match authenticate(&state, &headers).await {
        Ok(ctx) => {
            req.extensions_mut().insert(ctx);
            next.run(req).await
        }
        Err(err) => err.into_response(),
    }
}

async fn authenticate(state: &AppState, headers: &HeaderMap) -> Result<TenantContext, ApiError> {
    let auth_header = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(ApiError::unauthorized)?;
    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or_else(ApiError::unauthorized)?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let claims = state
        .jwks
        .verify(token, now)
        .await
        .map_err(|_| ApiError::unauthorized())?;

    let user_id: Uuid = claims
        .sub
        .parse()
        .map_err(|_| ApiError::unauthorized())?;

    load_tenant_context(&state.db, user_id).await
}

async fn load_tenant_context(db: &PgPool, user_id: Uuid) -> Result<TenantContext, ApiError> {
    let row: UserContextRow = sqlx::query_as(
        r#"
        SELECT u.tenant_id, u.role, u.is_active, u.permission_flags, u.scoped_permissions, t.status
        FROM public.users u
        LEFT JOIN public.tenants t ON t.id = u.tenant_id
        WHERE u.id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(ApiError::unauthorized)?;

    let (tenant_id, role_str, is_active, raw_flags, raw_scoped, lab_status_str) = row;
    if !is_active {
        return Err(ApiError::account_disabled());
    }

    let role = RoleCode::from_code(&role_str).ok_or_else(ApiError::unauthorized)?;
    let lab_status = lab_status_str
        .as_deref()
        .and_then(LabStatus::from_code)
        .unwrap_or(LabStatus::Pending);
    let permission_flags = raw_flags
        .iter()
        .filter_map(|s| PermissionFlag::from_code(s))
        .collect();
    let scoped_permissions: ScopedPermissions =
        serde_json::from_value(raw_scoped).unwrap_or_default();

    Ok(TenantContext {
        tenant_id,
        user_id,
        role,
        lab_status,
        is_active,
        permission_flags,
        scoped_permissions,
        super_session_id: None,
    })
}
