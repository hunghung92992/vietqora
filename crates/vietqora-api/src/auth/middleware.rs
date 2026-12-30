//! Auth middleware (`v3.0-RS` — Supabase Auth Hybrid):
//! 1. Trích JWT từ `Authorization: Bearer <token>` (hoặc cookie `vietqora_access_token`).
//! 2. Xác minh chữ ký & hạn dùng qua `JwksVerifier` (RS256/ES256).
//! 3. Nạp trạng thái sống từ DB qua tầng `pre_auth` cô lập:
//!    - Nếu `users.is_active = false` (Soft Lock) → thu hồi tức thời `403 ACCOUNT_DISABLED`.
//!    - Nếu `SUPER_ADMIN` có phiên `super_lab_sessions` đang hoạt động (hoặc header `X-Super-Session-Id`)
//!      → gắn `tenant_id = target_tenant_id` và `super_session_id`.
//!    - Nếu `tenants.status != 'ACTIVE'` (trừ `SUPER_ADMIN` và route xem trạng thái `/api/v1/me`)
//!      → chặn `403 LAB_NOT_ACTIVE` kèm trạng thái Lab.
//!    - Nếu phiên đang Auto-Lock (`AUTO_LOCK`) → chặn `423 SESSION_LOCKED` (trừ `/auth/unlock`, `/auth/lock`, `/auth/logout`, `/me`).
//!    - Khóa cứng 2 lớp cho `VIEWER`: chặn `403 FORBIDDEN` mọi `POST/PUT/PATCH/DELETE` trừ danh sách cho phép.
//! 4. Inject [`TenantContext`] và [`RequestAuthMeta`] vào request extension.

use axum::extract::{Request, State};
use axum::http::Method;
use axum::http::header::{self, HeaderMap};
use axum::middleware::Next;
use axum::response::{IntoResponse, Response};
use uuid::Uuid;

use vietqora_domain::{ApiError, RoleCode};

use crate::auth::jwks::VerifiedClaims;
use crate::auth::pre_auth;
use crate::state::AppState;

/// Metadata xác thực phụ trợ gắn kèm [`vietqora_domain::TenantContext`] trong request extensions.
#[derive(Debug, Clone)]
pub struct RequestAuthMeta {
    pub email: String,
    pub session_locked: bool,
    pub token_exp: u64,
}

const VIEWER_ALLOWED_MUTATION_PATHS: &[&str] = &[
    "/api/v1/auth/lock",
    "/api/v1/auth/unlock",
    "/api/v1/auth/logout",
    "/api/v1/auth/2fa/setup",
];
const DOCUMENT_ACK_PREFIX: &str = "/api/v1/documents/";
const KNOWLEDGE_PRACTICE_PREFIX: &str = "/api/v1/knowledge/items/";

const SESSION_LOCK_EXEMPT_PATHS: &[&str] = &[
    "/api/v1/auth/lock",
    "/api/v1/auth/unlock",
    "/api/v1/auth/logout",
    "/api/v1/me",
];

const INACTIVE_LAB_EXEMPT_PATHS: &[&str] = &["/api/v1/me", "/api/v1/auth/logout"];

pub async fn auth_middleware(
    State(state): State<AppState>,
    headers: HeaderMap,
    mut req: Request,
    next: Next,
) -> Response {
    let method = req.method().clone();
    let path = req.uri().path().to_owned();

    match authenticate_and_authorize(&state, &headers, &method, &path).await {
        Ok((ctx, meta)) => {
            req.extensions_mut().insert(ctx);
            req.extensions_mut().insert(meta);
            next.run(req).await
        }
        Err(err) => err.into_response(),
    }
}

pub(crate) const AUTH_COOKIE_NAME_HOST: &str = "__Host-vietqora_access_token";
pub(crate) const AUTH_COOKIE_NAME_DEV: &str = "vietqora_access_token";

/// Trích Bearer token từ `Authorization` hoặc cookie phiên (`__Host-vietqora_access_token`
/// trên production HTTPS; `vietqora_access_token` trên dev/test HTTP).
pub(crate) fn extract_bearer_token(headers: &HeaderMap, cookie_secure: bool) -> Option<&str> {
    if let Some(auth) = headers
        .get(header::AUTHORIZATION)
        .and_then(|v| v.to_str().ok())
        && let Some((scheme, tok)) = auth.split_once(' ')
        && scheme.eq_ignore_ascii_case("bearer")
        && !tok.trim().is_empty()
    {
        return Some(tok.trim());
    }

    let expected_prefix = if cookie_secure {
        concat!("__Host-vietqora_access_token", "=")
    } else {
        concat!("vietqora_access_token", "=")
    };

    if let Some(cookie_hdr) = headers.get(header::COOKIE).and_then(|v| v.to_str().ok()) {
        for part in cookie_hdr.split(';') {
            let trimmed = part.trim();
            if let Some(val) = trimmed.strip_prefix(expected_prefix)
                && !val.trim().is_empty()
            {
                return Some(val.trim());
            }
        }
    }
    None
}

/// Xác minh JWT bằng JWKS và kiểm tra thu hồi phiên (`auth_revoked_tokens` + `tokens_revoked_before`).
/// Dùng chung tại `auth_middleware`, `POST /api/v1/auth/2fa/verify` và `GET /api/v1/auth/lab-status`.
pub(crate) async fn verify_active_bearer_jwt(
    state: &AppState,
    token: &str,
    now: u64,
) -> Result<(Uuid, VerifiedClaims), ApiError> {
    let claims = state
        .jwks
        .verify(token, now)
        .await
        .map_err(|_| ApiError::unauthorized())?;
    let user_id: Uuid = claims.sub.parse().map_err(|_| ApiError::unauthorized())?;
    if pre_auth::is_token_revoked(&state.db, user_id, token, claims.iat).await? {
        return Err(ApiError::unauthorized());
    }
    Ok((user_id, claims))
}

async fn authenticate_and_authorize(
    state: &AppState,
    headers: &HeaderMap,
    method: &Method,
    path: &str,
) -> Result<(vietqora_domain::TenantContext, RequestAuthMeta), ApiError> {
    let token =
        extract_bearer_token(headers, state.cookie_secure).ok_or_else(ApiError::unauthorized)?;

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs();
    let (user_id, claims) = verify_active_bearer_jwt(state, token, now).await?;

    let super_session_header = match headers.get("x-super-session-id") {
        Some(v) => {
            let s = v
                .to_str()
                .map_err(|_| ApiError::bad_request("Header X-Super-Session-Id không hợp lệ."))?;
            if s.trim().is_empty() {
                None
            } else {
                Some(Uuid::parse_str(s.trim()).map_err(|_| {
                    ApiError::bad_request("Header X-Super-Session-Id phải là UUID hợp lệ.")
                })?)
            }
        }
        None => None,
    };

    // Pre-auth lookup: nạp trạng thái sống của user, Lab, Auto-Lock và Super Lab Switcher
    let loaded = pre_auth::load_auth_context(&state.db, user_id, super_session_header).await?;

    // Chặn Lab không ở trạng thái ACTIVE (trừ SUPER_ADMIN và route xem trạng thái)
    if loaded.ctx.role != RoleCode::SuperAdmin
        && !loaded.ctx.lab_status.allows_business_access()
        && !INACTIVE_LAB_EXEMPT_PATHS.contains(&path)
    {
        return Err(ApiError::lab_not_active().with_errors(serde_json::json!({
            "lab_status": loaded.ctx.lab_status,
            "lab_code": loaded.ctx.lab_status.lab_code(),
            "tenant_code": loaded.tenant_code,
            "tenant_name": loaded.tenant_name,
            "rejection_reason": loaded.rejection_reason,
        })));
    }

    // Chặn phiên đang bị Auto-Lock (trừ unlock/lock/logout/me)
    if loaded.session_locked && !SESSION_LOCK_EXEMPT_PATHS.contains(&path) {
        return Err(ApiError::session_locked());
    }

    // Khóa cứng 2 lớp cho VIEWER: chặn 403 mọi mutation trừ các endpoint cho phép
    if loaded.ctx.is_viewer()
        && is_mutation_method(method)
        && !is_viewer_allowed_mutation(method, path)
    {
        return Err(ApiError::forbidden());
    }

    // Cưỡng chế ma trận phân quyền chi tiết theo từng trang con (NONE / VIEW)
    crate::auth::page_access::enforce_page_permission(&loaded.ctx, method, path)?;

    let meta = RequestAuthMeta {
        email: loaded.email,
        session_locked: loaded.session_locked,
        token_exp: claims.exp,
    };
    Ok((loaded.ctx, meta))
}

fn is_mutation_method(method: &Method) -> bool {
    matches!(
        *method,
        Method::POST | Method::PUT | Method::PATCH | Method::DELETE
    )
}

fn is_viewer_allowed_mutation(method: &Method, path: &str) -> bool {
    if *method == Method::POST && VIEWER_ALLOWED_MUTATION_PATHS.contains(&path) {
        return true;
    }
    if *method == Method::POST && path == "/api/v1/assistant/chat" {
        return true;
    }
    if *method == Method::POST
        && let Some(id) = path.strip_prefix(DOCUMENT_ACK_PREFIX)
        && let Some(id) = id.strip_suffix("/ack")
        && !id.contains('/')
        && Uuid::parse_str(id).is_ok()
    {
        return true;
    }
    if *method == Method::POST
        && let Some(item_id) = path
            .strip_prefix(KNOWLEDGE_PRACTICE_PREFIX)
            .and_then(|tail| tail.strip_suffix("/practice"))
        && !item_id.contains('/')
        && Uuid::parse_str(item_id).is_ok()
    {
        return true;
    }
    if *method == Method::DELETE
        && let Some(id_part) = path.strip_prefix("/api/v1/assistant/conversations/")
        && !id_part.contains('/')
        && Uuid::parse_str(id_part).is_ok()
    {
        return true;
    }
    false
}

#[cfg(test)]
mod viewer_mutation_tests {
    use super::*;

    #[test]
    fn viewer_mutation_allowlist_permits_only_assistant_chat_and_own_conv_delete() {
        let valid_id = Uuid::new_v4();
        assert!(is_viewer_allowed_mutation(
            &Method::POST,
            "/api/v1/assistant/chat"
        ));
        assert!(is_viewer_allowed_mutation(
            &Method::DELETE,
            &format!("/api/v1/assistant/conversations/{valid_id}")
        ));
        assert!(!is_viewer_allowed_mutation(
            &Method::PUT,
            "/api/v1/assistant/chat"
        ));
        assert!(!is_viewer_allowed_mutation(
            &Method::DELETE,
            "/api/v1/assistant/conversations/not-a-uuid"
        ));
        assert!(!is_viewer_allowed_mutation(
            &Method::DELETE,
            &format!("/api/v1/assistant/conversations/{valid_id}/messages")
        ));
        assert!(!is_viewer_allowed_mutation(
            &Method::POST,
            "/api/v1/capa/incidents"
        ));
        assert!(is_viewer_allowed_mutation(
            &Method::POST,
            &format!("/api/v1/knowledge/items/{valid_id}/practice")
        ));
        assert!(is_viewer_allowed_mutation(
            &Method::POST,
            &format!("/api/v1/documents/{valid_id}/ack")
        ));
        assert!(!is_viewer_allowed_mutation(
            &Method::POST,
            &format!("/api/v1/documents/{valid_id}/publish")
        ));
        assert!(!is_viewer_allowed_mutation(
            &Method::POST,
            "/api/v1/knowledge/items/not-a-uuid/practice"
        ));
        assert!(!is_viewer_allowed_mutation(
            &Method::POST,
            &format!("/api/v1/knowledge/items/{valid_id}/practice/extra")
        ));
        assert!(!is_viewer_allowed_mutation(
            &Method::PATCH,
            &format!("/api/v1/knowledge/items/{valid_id}/practice")
        ));
    }

    #[test]
    fn extract_bearer_token_enforces_host_cookie_prefix_in_production() {
        let mut prod_headers = HeaderMap::new();
        prod_headers.insert(
            header::COOKIE,
            "vietqora_access_token=legacy_sub; __Host-vietqora_access_token=prod_tok"
                .parse()
                .unwrap(),
        );
        assert_eq!(extract_bearer_token(&prod_headers, true), Some("prod_tok"));
        assert_eq!(
            extract_bearer_token(&prod_headers, false),
            Some("legacy_sub")
        );

        // Production không chấp nhận cookie không có tiền tố `__Host-` (chống cookie fixation từ subdomain)
        let mut legacy_only = HeaderMap::new();
        legacy_only.insert(
            header::COOKIE,
            "vietqora_access_token=spoofed_subdomain".parse().unwrap(),
        );
        assert_eq!(extract_bearer_token(&legacy_only, true), None);
        assert_eq!(
            extract_bearer_token(&legacy_only, false),
            Some("spoofed_subdomain")
        );
    }
}
