//! Auth middleware: xác thực JWT, dựng `TenantContext` từ DB, inject extension.
//!
//! Router layer này:
//! 1. Trích token từ `Authorization: Bearer <token>`.
//! 2. Xác minh signature + expiry qua JwksVerifier.
//! 3. Load `iam_users` để lấy role + tenant_id + lab status.
//! 4. Inject `TenantContext` vào request extension.
//! 5. Cho phép `/health` bypass (public route).

use axum::extract::{Request, State};
use axum::http::header::{self, HeaderMap};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use sqlx::PgPool;
use uuid::Uuid;

use vietqora_shared::error::ApiError;
use vietqora_shared::roles::{LabStatus, RoleCode};
use vietqora_shared::tenant::TenantContext;

use crate::state::AppState;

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
    // Trích Bearer token.
    let auth_header = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(ApiError::unauthorized)?;
    let token = auth_header
        .strip_prefix("Bearer ")
        .ok_or_else(ApiError::unauthorized)?;

    // Xác minh JWT.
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
    let row: (Uuid, String, Option<String>) = sqlx::query_as(
        r#"
        select u.tenant_id, u.role_code, t.status
        from public.iam_users u
        left join public.saas_tenants t on t.id = u.tenant_id
        where u.id = $1 and u.is_active and not u.is_deleted
        "#,
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(ApiError::unauthorized)?;

    let (tenant_id, role_code, lab_status_str) = row;
    let role =
        RoleCode::from_code(&role_code).ok_or_else(ApiError::unauthorized)?;
    let lab_status = match lab_status_str.as_deref() {
        Some("LAB-01") => LabStatus::Pending,
        Some("LAB-02") => LabStatus::Approved,
        Some("LAB-03") => LabStatus::Rejected,
        Some("LAB-04") => LabStatus::Active,
        Some("LAB-05") => LabStatus::Suspended,
        _ => LabStatus::Pending,
    };

    Ok(TenantContext {
        tenant_id,
        user_id,
        role,
        lab_status,
        super_session_id: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tenant_context_builds_correctly() {
        let ctx = TenantContext {
            tenant_id: Uuid::nil(),
            user_id: Uuid::nil(),
            role: RoleCode::Admin,
            lab_status: LabStatus::Active,
            super_session_id: None,
        };
        assert_eq!(ctx.role, RoleCode::Admin);
        assert!(ctx.lab_status.allows_business_access());
    }
}
