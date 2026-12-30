//! Các route xác thực Supabase Auth Hybrid (`Trang 00`) và hồ sơ phiên hiện tại (`/api/v1/me`).
//!
//! - Nhóm công khai (`public_router`):
//!   * `POST /api/v1/auth/login`
//!   * `POST /api/v1/auth/2fa/verify`
//!   * `POST /api/v1/auth/register-lab`
//!   * `GET  /api/v1/auth/lab-status`
//! - Nhóm cần xác thực (`protected_router` — chạy sau `auth_middleware`):
//!   * `POST /api/v1/auth/2fa/setup`
//!   * `POST /api/v1/auth/lock`
//!   * `POST /api/v1/auth/unlock`
//!   * `POST /api/v1/auth/logout`
//!   * `GET  /api/v1/me`

use std::net::IpAddr;
use std::time::{Duration, Instant};

use axum::extract::{Query, State};
use axum::http::StatusCode;
use axum::http::header::{self, HeaderMap, HeaderValue};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{
    AccountTier, ApiError, ApiResponse, AuditRecordInput, ErrorCode, LabStatus, PermissionFlag,
    RoleCode, ScopedPermissions, TenantContext,
};

use crate::auth::middleware::{
    AUTH_COOKIE_NAME_DEV, AUTH_COOKIE_NAME_HOST, extract_bearer_token, verify_active_bearer_jwt,
};
use crate::auth::pre_auth;
pub use crate::auth::pre_auth::{LabStatusSummary, PublicLabStatusSummary};
use crate::auth::{
    GoTrueError, MfaChallengePayload, RequestAuthMeta, base32_encode, build_otpauth_uri,
    generate_secret, hash_totp_secret_enc, verify_totp_code,
};
use crate::routes::mod017_admin::{
    build_safe_logo_url, resolve_logo_s3_key, resolve_organization_name,
};
use crate::state::AppState;

const MFA_CHALLENGE_TTL_SECS: u64 = 300;
const UNKNOWN_USER_TIMING_FLOOR_MS: u64 = 120;
pub(crate) const SYSTEM_TENANT_ID: Uuid = Uuid::from_u128(0x00000000_0000_4000_8000_000000000001);

/// Các route xác thực công khai (không đi qua `auth_middleware`).
pub fn public_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/login", post(login))
        .route("/api/v1/auth/2fa/verify", post(verify_2fa))
        .route("/api/v1/auth/register-lab", post(register_lab))
        .route("/api/v1/auth/lab-status", get(get_lab_status))
}

/// Các route xác thực & hồ sơ phiên đặt dưới `auth_middleware`.
pub fn protected_router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/auth/2fa/setup", post(setup_2fa))
        .route("/api/v1/auth/lock", post(lock_session))
        .route("/api/v1/auth/unlock", post(unlock_session))
        .route("/api/v1/auth/logout", post(logout))
        .route("/api/v1/me", get(get_me))
}

// =============================================================================
// DTOs (ẩn toàn bộ mật khẩu / token / TOTP secret khỏi `Debug`)
// =============================================================================

#[derive(Deserialize)]
pub struct LoginRequest {
    pub identifier: String,
    pub password: String,
    #[serde(default)]
    pub tenant_code: Option<String>,
}

impl std::fmt::Debug for LoginRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginRequest")
            .field("identifier", &self.identifier)
            .field("password", &"<redacted>")
            .field("tenant_code", &self.tenant_code)
            .finish()
    }
}

#[derive(Serialize)]
#[serde(untagged)]
pub enum LoginResponseData {
    MfaRequired {
        status: &'static str,
        mfa_challenge_token: String,
        expires_in: u64,
    },
    Authenticated(Box<AuthenticatedLoginData>),
}

impl std::fmt::Debug for LoginResponseData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::MfaRequired {
                status, expires_in, ..
            } => f
                .debug_struct("MfaRequired")
                .field("status", status)
                .field("mfa_challenge_token", &"<redacted>")
                .field("expires_in", expires_in)
                .finish(),
            Self::Authenticated(data) => f.debug_tuple("Authenticated").field(data).finish(),
        }
    }
}

#[derive(Serialize)]
pub struct AuthenticatedLoginData {
    pub status: &'static str,
    pub access_token: String,
    pub refresh_token: String,
    pub token_type: String,
    pub expires_in: u64,
    pub user: AuthUserSummary,
    pub tenant: AuthTenantSummary,
    pub permission_flags: Vec<PermissionFlag>,
    pub scoped_permissions: ScopedPermissions,
}

impl std::fmt::Debug for AuthenticatedLoginData {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AuthenticatedLoginData")
            .field("status", &self.status)
            .field("access_token", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("expires_in", &self.expires_in)
            .field("user", &self.user)
            .field("tenant", &self.tenant)
            .finish()
    }
}

#[derive(Debug, Serialize)]
pub struct AuthUserSummary {
    pub id: Uuid,
    pub email: String,
    pub employee_code: Option<String>,
    pub full_name: String,
    pub role: RoleCode,
    pub account_tier: AccountTier,
    pub is_active: bool,
    pub totp_enabled: bool,
}

#[derive(Debug, Serialize)]
pub struct AuthTenantSummary {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub status: LabStatus,
    pub lab_code: &'static str,
    pub plan_code: String,
    pub expires_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
pub struct Verify2faRequest {
    #[serde(default)]
    pub mfa_challenge_token: Option<String>,
    pub totp_code: String,
}

impl std::fmt::Debug for Verify2faRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Verify2faRequest")
            .field(
                "mfa_challenge_token",
                &self.mfa_challenge_token.as_ref().map(|_| "<redacted>"),
            )
            .field("totp_code", &"<redacted>")
            .finish()
    }
}

#[derive(Serialize)]
pub struct Setup2faResponse {
    pub secret_base32: String,
    pub otpauth_uri: String,
    pub totp_enabled: bool,
}

impl std::fmt::Debug for Setup2faResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Setup2faResponse")
            .field("secret_base32", &"<redacted>")
            .field("otpauth_uri", &"<redacted>")
            .field("totp_enabled", &self.totp_enabled)
            .finish()
    }
}

#[derive(Debug, Serialize)]
pub struct Activate2faResponse {
    pub totp_enabled: bool,
}

#[derive(Deserialize)]
pub struct UnlockRequest {
    pub password: String,
}

impl std::fmt::Debug for UnlockRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UnlockRequest")
            .field("password", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Serialize)]
pub struct LockStateResponse {
    pub locked: bool,
    pub updated_at: DateTime<Utc>,
}

#[derive(Deserialize)]
pub struct RegisterLabRequest {
    pub code: String,
    pub name: String,
    pub admin_email: String,
    pub admin_full_name: String,
    pub admin_password: String,
    #[serde(default)]
    pub admin_employee_code: Option<String>,
}

impl std::fmt::Debug for RegisterLabRequest {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("RegisterLabRequest")
            .field("code", &self.code)
            .field("name", &self.name)
            .field("admin_email", &self.admin_email)
            .field("admin_password", &"<redacted>")
            .finish()
    }
}

#[derive(Debug, Serialize)]
pub struct RegisterLabResponse {
    pub tenant: LabStatusSummary,
    pub owner: RegisteredOwnerSummary,
}

#[derive(Debug, Serialize)]
pub struct RegisteredOwnerSummary {
    pub id: Uuid,
    pub email: String,
    pub full_name: String,
    pub employee_code: Option<String>,
    pub role: RoleCode,
}

#[derive(Debug, Deserialize)]
pub struct LabStatusQuery {
    #[serde(default)]
    pub code: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct SuperContextInfo {
    pub session_id: Uuid,
    pub target_tenant_id: Uuid,
    pub target_tenant_code: String,
    pub target_tenant_name: String,
    pub reason: String,
    pub started_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct MeTenantDetail {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub organization_name: Option<String>,
    pub logo_s3_key: Option<String>,
    pub logo_url: Option<String>,
    pub status: LabStatus,
    pub lab_code: &'static str,
    pub plan_code: String,
    pub expires_at: Option<DateTime<Utc>>,
    pub enabled_modules: Vec<String>,
    pub settings_json: serde_json::Value,
}

#[derive(Debug, Serialize)]
pub struct MeResponse {
    pub user: AuthUserSummary,
    pub tenant: MeTenantDetail,
    pub role: RoleCode,
    pub account_tier: AccountTier,
    pub permission_flags: Vec<PermissionFlag>,
    pub scoped_permissions: ScopedPermissions,
    pub session_locked: bool,
    pub super_context: Option<SuperContextInfo>,
}

// =============================================================================
// Handlers
// =============================================================================

/// `POST /api/v1/auth/login` — Đăng nhập kép (Email hoặc Mã NV) + khóa 5 lần/1p & 11 lần/30p.
async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<LoginRequest>,
) -> Result<Response, ApiError> {
    let started = Instant::now();
    let identifier = req.identifier.trim();
    if identifier.is_empty() || req.password.is_empty() || req.password.len() > 128 {
        return Err(ApiError::validation(
            "Vui lòng nhập đầy đủ định danh (Email/Mã NV) và mật khẩu hợp lệ.",
        ));
    }

    let ip_addr = extract_client_ip(&headers);
    let user_agent = extract_user_agent(&headers);

    let candidates =
        pre_auth::find_login_candidates(&state.db, identifier, req.tenant_code.as_deref()).await?;

    if candidates.len() > 1 {
        return Err(ApiError::tenant_code_required());
    }

    let Some(user) = candidates.into_iter().next() else {
        log_auth_event(
            &state,
            None,
            None,
            identifier,
            "LOGIN_FAIL",
            ip_addr.as_deref(),
            user_agent.as_deref(),
        )
        .await;
        // Cân bằng thời gian phản hồi tối thiểu nhằm giảm kênh phụ dò tài khoản tồn tại
        equalize_failure_latency(started).await;
        return Err(ApiError::invalid_credentials());
    };

    // Khóa tuần tự theo `user_id` chống TOCTOU burst song song vượt ngưỡng 5/11 lần
    let user_lock = state.auth_security.user_lock(user.user_id).await;
    let _lock_guard = user_lock.lock().await;

    // Đọc lại trạng thái khóa mới nhất ngay trong khóa tuần tự
    let (fresh_attempts, fresh_locked_until) =
        pre_auth::get_user_lock_state(&state.db, user.user_id).await?;
    let now_dt = Utc::now();
    if let Some(until) = fresh_locked_until
        && until > now_dt
    {
        let retry_after = (until - now_dt).num_seconds().max(1) as u64;
        let event = if fresh_attempts >= 11 {
            "LOCKOUT_30M"
        } else {
            "LOCKOUT_1M"
        };
        log_auth_event(
            &state,
            Some(user.tenant_id),
            Some(user.user_id),
            identifier,
            event,
            ip_addr.as_deref(),
            user_agent.as_deref(),
        )
        .await;
        return Err(ApiError::account_locked(retry_after));
    }

    // Ủy nhiệm xác thực mật khẩu cho Supabase Auth (GoTrue)
    let session = match state
        .gotrue
        .sign_in_with_password(&user.email, &req.password)
        .await
    {
        Ok(s) => s,
        Err(GoTrueError::InvalidCredentials) => {
            let log_tid = if user.role == RoleCode::SuperAdmin {
                None
            } else {
                Some(user.tenant_id)
            };
            let api_err = handle_failed_credential_attempt(
                &state,
                log_tid,
                user.user_id,
                identifier,
                "LOGIN_FAIL",
                ip_addr.as_deref(),
                user_agent.as_deref(),
            )
            .await?;
            // Cân bằng thời gian phản hồi tối thiểu nhằm giảm kênh phụ dò tài khoản tồn tại
            equalize_failure_latency(started).await;
            return Err(api_err);
        }
        Err(other) => return Err(other.to_api_error()),
    };

    // Bảo toàn bất biến 1-1 giữa `auth.users(id)` và `public.users(id)`
    if session.user_id != user.user_id {
        tracing::error!(
            public_user_id = %user.user_id,
            gotrue_user_id = %session.user_id,
            "Phát hiện lệch user_id giữa public.users và auth.users"
        );
        return Err(ApiError::unauthorized());
    }

    // Kiểm tra Soft Lock (`is_active = false`) — chỉ sau khi mật khẩu đúng
    if !user.is_active {
        log_auth_event(
            &state,
            Some(user.tenant_id),
            Some(user.user_id),
            identifier,
            "FORBIDDEN",
            ip_addr.as_deref(),
            user_agent.as_deref(),
        )
        .await;
        return Err(ApiError::account_disabled());
    }

    // Kiểm tra trạng thái Lab (`tenants.status != 'ACTIVE'`, trừ `SUPER_ADMIN`)
    if user.role != RoleCode::SuperAdmin && !user.tenant_status.allows_business_access() {
        log_auth_event(
            &state,
            Some(user.tenant_id),
            Some(user.user_id),
            identifier,
            "FORBIDDEN",
            ip_addr.as_deref(),
            user_agent.as_deref(),
        )
        .await;
        return Err(build_lab_not_active_error(
            user.tenant_status,
            &user.tenant_code,
            &user.tenant_name,
            user.tenant_rejection_reason.as_deref(),
        ));
    }

    // Nếu tài khoản đã bật 2FA → cấp `mfa_challenge_token` đơn lần (`jti`, TTL 5p, ràng buộc `user_id` + `secret_hash`)
    if user.totp_enabled
        && let Some(ref secret_enc) = user.totp_secret_enc
    {
        let now_unix = unix_now();
        let jti = Uuid::new_v4();
        let exp = now_unix + MFA_CHALLENGE_TTL_SECS;
        let challenge = MfaChallengePayload {
            jti,
            user_id: user.user_id,
            tenant_id: user.tenant_id,
            secret_hash: hash_totp_secret_enc(secret_enc),
            access_token: session.access_token,
            refresh_token: session.refresh_token,
            expires_in: session.expires_in,
            exp,
        };
        let mfa_challenge_token = state.totp.seal_mfa_challenge(&challenge)?;
        pre_auth::register_mfa_challenge(
            &state.db,
            jti,
            user.user_id,
            user.tenant_id,
            &challenge.secret_hash,
            DateTime::<Utc>::from_timestamp(exp as i64, 0).ok_or_else(ApiError::internal)?,
        )
        .await?;

        let data = LoginResponseData::MfaRequired {
            status: "MFA_REQUIRED",
            mfa_challenge_token,
            expires_in: MFA_CHALLENGE_TTL_SECS,
        };
        return Ok(ApiResponse::ok(data).into_response());
    }

    // Đăng nhập thành công → reset bộ đếm sai, mở khóa màn hình và ghi `LOGIN_OK`
    pre_auth::reset_failed_login(&state.db, user.user_id).await?;
    pre_auth::set_screen_locked(&state.db, user.user_id, false).await?;
    pre_auth::insert_auth_log(
        &state.db,
        Some(user.tenant_id),
        Some(user.user_id),
        identifier,
        "LOGIN_OK",
        ip_addr.as_deref(),
        user_agent.as_deref(),
    )
    .await?;

    Ok(build_authenticated_response(
        &state,
        session.access_token,
        session.refresh_token,
        session.token_type,
        session.expires_in,
        AuthUserSummary {
            id: user.user_id,
            email: user.email,
            employee_code: user.employee_code,
            full_name: user.full_name,
            role: user.role,
            account_tier: user.role.account_tier(),
            is_active: user.is_active,
            totp_enabled: user.totp_enabled,
        },
        AuthTenantSummary {
            id: user.tenant_id,
            code: user.tenant_code,
            name: user.tenant_name,
            status: user.tenant_status,
            lab_code: user.tenant_status.lab_code(),
            plan_code: user.tenant_plan_code,
            expires_at: user.tenant_expires_at,
        },
        user.permission_flags,
        user.scoped_permissions,
    ))
}

/// `POST /api/v1/auth/2fa/setup` — Sinh TOTP secret ngẫu nhiên 160-bit, mã hóa AES-256-GCM trước khi lưu.
/// Nếu tài khoản đã bật 2FA (`totp_enabled = true`), từ chối `409 Conflict` để tránh hạ cấp 2FA không xác thực lại.
async fn setup_2fa(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Extension(meta): Extension<RequestAuthMeta>,
    headers: HeaderMap,
) -> Result<ApiResponse<Setup2faResponse>, ApiError> {
    let raw_secret = generate_secret()?;
    let secret_base32 = base32_encode(&raw_secret);
    let otpauth_uri = build_otpauth_uri(&meta.email, &secret_base32);
    let secret_enc = state.totp.encrypt_secret(&raw_secret)?;

    let user_tenant_id = if ctx.actor_is_super() {
        SYSTEM_TENANT_ID
    } else {
        ctx.tenant_id
    };
    let updated =
        pre_auth::save_totp_secret_if_disabled(&state.db, ctx.user_id, user_tenant_id, &secret_enc)
            .await?;
    if !updated {
        return Err(ApiError::conflict(
            "Xác thực 2 lớp (2FA) đã được kích hoạt trên tài khoản này.",
        ));
    }

    pre_auth::revoke_user_mfa_challenges(&state.db, ctx.user_id).await?;

    let ip_addr = extract_client_ip(&headers);
    record_auth_audit(
        &state.db,
        &ctx,
        "AUTH_2FA_SETUP",
        true,
        None,
        Some(serde_json::json!({
            "user_id": ctx.user_id,
            "totp_enabled": false,
        })),
        ip_addr,
    )
    .await?;

    Ok(ApiResponse::ok(Setup2faResponse {
        secret_base32,
        otpauth_uri,
        totp_enabled: false,
    }))
}

/// `POST /api/v1/auth/2fa/verify` — Xác thực mã TOTP 6 số (±1 bước 30s):
/// - Có `mfa_challenge_token`: hoàn tất bước 2 của đăng nhập (đơn lần `jti`, khóa chặt `user_id`/`tenant_id`/`secret_hash`,
///   chống replay bước TOTP RFC 6238 §5.2 và chịu chung cơ chế chống brute-force 5/11 lần).
/// - Không có `mfa_challenge_token` (kèm Bearer JWT): kích hoạt `totp_enabled = true` sau `2fa/setup`.
async fn verify_2fa(
    State(state): State<AppState>,
    headers: HeaderMap,
    Json(req): Json<Verify2faRequest>,
) -> Result<Response, ApiError> {
    let ip_addr = extract_client_ip(&headers);
    let user_agent = extract_user_agent(&headers);
    let now_unix = unix_now();

    if let Some(challenge_token) = req
        .mfa_challenge_token
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        // Chế độ hoàn tất đăng nhập bước 2
        let payload = state.totp.open_mfa_challenge(challenge_token, now_unix)?;

        let user_lock = state.auth_security.user_lock(payload.user_id).await;
        let _lock_guard = user_lock.lock().await;
        let started = Instant::now();

        if !pre_auth::verify_mfa_challenge_active(
            &state.db,
            payload.jti,
            payload.user_id,
            Utc::now(),
        )
        .await?
        {
            return Err(ApiError::unauthorized());
        }

        let user = pre_auth::load_user_totp(&state.db, payload.user_id)
            .await?
            .ok_or_else(ApiError::unauthorized)?;

        if !user.is_active {
            return Err(ApiError::account_disabled());
        }
        if user.tenant_id != payload.tenant_id || !user.totp_enabled {
            return Err(ApiError::unauthorized());
        }
        if user.role != RoleCode::SuperAdmin && !user.tenant_status.allows_business_access() {
            return Err(build_lab_not_active_error(
                user.tenant_status,
                &user.tenant_code,
                &user.tenant_name,
                user.tenant_rejection_reason.as_deref(),
            ));
        }

        // Kiểm tra khóa tài khoản đang hiệu lực (chung với /auth/login)
        let now_dt = Utc::now();
        if let Some(until) = user.locked_until
            && until > now_dt
        {
            let retry_after = (until - now_dt).num_seconds().max(1) as u64;
            let event = if user.failed_login_attempts >= 11 {
                "LOCKOUT_30M"
            } else {
                "LOCKOUT_1M"
            };
            log_auth_event(
                &state,
                Some(user.tenant_id),
                Some(user.user_id),
                &user.email,
                event,
                ip_addr.as_deref(),
                user_agent.as_deref(),
            )
            .await;
            return Err(ApiError::account_locked(retry_after));
        }

        let secret_enc = user
            .totp_secret_enc
            .as_deref()
            .ok_or_else(ApiError::unauthorized)?;
        if hash_totp_secret_enc(secret_enc) != payload.secret_hash {
            return Err(ApiError::unauthorized());
        }
        let raw_secret = state.totp.decrypt_secret(secret_enc)?;

        let Some(matched_step) = verify_totp_code(&raw_secret, &req.totp_code, now_unix) else {
            pre_auth::record_mfa_challenge_failure(&state.db, payload.jti, Utc::now()).await?;
            let log_tid = if user.role == RoleCode::SuperAdmin {
                None
            } else {
                Some(user.tenant_id)
            };
            let api_err = handle_failed_credential_attempt(
                &state,
                log_tid,
                user.user_id,
                &user.email,
                "2FA_FAIL",
                ip_addr.as_deref(),
                user_agent.as_deref(),
            )
            .await?;
            equalize_failure_latency(started).await;
            return Err(api_err);
        };

        // Tiêu thụ nguyên tử `jti` (single-use) + ghi bước TOTP chống replay (RFC 6238 §5.2)
        if !pre_auth::consume_mfa_challenge_and_totp_step(
            &state.db,
            payload.jti,
            user.user_id,
            matched_step,
            Utc::now(),
        )
        .await?
        {
            return Err(ApiError::new(
                ErrorCode::InvalidCredentials,
                "Phiên xác thực 2FA hoặc mã OTP đã được sử dụng.",
            ));
        }

        pre_auth::reset_failed_login(&state.db, user.user_id).await?;
        pre_auth::set_screen_locked(&state.db, user.user_id, false).await?;
        pre_auth::insert_auth_log(
            &state.db,
            Some(user.tenant_id),
            Some(user.user_id),
            &user.email,
            "LOGIN_OK",
            ip_addr.as_deref(),
            user_agent.as_deref(),
        )
        .await?;

        let login_ctx = TenantContext {
            tenant_id: user.tenant_id,
            user_id: user.user_id,
            role: user.role,
            lab_status: user.tenant_status,
            is_active: user.is_active,
            permission_flags: user.permission_flags.clone(),
            scoped_permissions: user.scoped_permissions.clone(),
            super_session_id: None,
        };
        record_auth_audit(
            &state.db,
            &login_ctx,
            "AUTH_2FA_VERIFY",
            false,
            None,
            Some(serde_json::json!({
                "user_id": user.user_id,
                "mfa_verified": true,
            })),
            ip_addr,
        )
        .await?;

        return Ok(build_authenticated_response(
            &state,
            payload.access_token,
            payload.refresh_token,
            "bearer".to_owned(),
            payload.expires_in,
            AuthUserSummary {
                id: user.user_id,
                email: user.email,
                employee_code: user.employee_code,
                full_name: user.full_name,
                role: user.role,
                account_tier: user.role.account_tier(),
                is_active: user.is_active,
                totp_enabled: user.totp_enabled,
            },
            AuthTenantSummary {
                id: user.tenant_id,
                code: user.tenant_code,
                name: user.tenant_name,
                status: user.tenant_status,
                lab_code: user.tenant_status.lab_code(),
                plan_code: user.tenant_plan_code,
                expires_at: user.tenant_expires_at,
            },
            user.permission_flags,
            user.scoped_permissions,
        ));
    }

    // Chế độ kích hoạt 2FA sau `2fa/setup` (kiểm tra đủ JWT + revocation, is_active, lab_status và Auto-Lock)
    let token =
        extract_bearer_token(&headers, state.cookie_secure).ok_or_else(ApiError::unauthorized)?;
    let (user_id, _claims) = verify_active_bearer_jwt(&state, token, now_unix).await?;

    let loaded = pre_auth::load_auth_context(&state.db, user_id, None).await?;
    if loaded.ctx.role != RoleCode::SuperAdmin && !loaded.ctx.lab_status.allows_business_access() {
        return Err(build_lab_not_active_error(
            loaded.ctx.lab_status,
            &loaded.tenant_code,
            &loaded.tenant_name,
            loaded.rejection_reason.as_deref(),
        ));
    }
    if loaded.session_locked {
        return Err(ApiError::session_locked());
    }

    let user_lock = state.auth_security.user_lock(user_id).await;
    let _lock_guard = user_lock.lock().await;

    let user = pre_auth::load_user_totp(&state.db, user_id)
        .await?
        .ok_or_else(ApiError::unauthorized)?;

    let secret_enc = user.totp_secret_enc.as_deref().ok_or_else(|| {
        ApiError::validation("Tài khoản chưa khởi tạo thiết lập 2FA (/api/v1/auth/2fa/setup).")
    })?;
    let raw_secret = state.totp.decrypt_secret(secret_enc)?;

    let Some(matched_step) = verify_totp_code(&raw_secret, &req.totp_code, now_unix) else {
        let api_err = handle_failed_credential_attempt(
            &state,
            Some(user.tenant_id),
            user.user_id,
            &user.email,
            "2FA_FAIL",
            ip_addr.as_deref(),
            user_agent.as_deref(),
        )
        .await?;
        return Err(api_err);
    };

    if !pre_auth::claim_totp_step(&state.db, user.user_id, matched_step, Utc::now()).await? {
        return Err(ApiError::new(
            ErrorCode::InvalidCredentials,
            "Mã xác thực 2FA đã được sử dụng, vui lòng đợi mã mới.",
        ));
    }

    pre_auth::enable_totp(&state.db, user.user_id, user.tenant_id).await?;
    pre_auth::revoke_user_mfa_challenges(&state.db, user.user_id).await?;

    record_auth_audit(
        &state.db,
        &loaded.ctx,
        "AUTH_2FA_ENABLE",
        true,
        Some(serde_json::json!({
            "user_id": user.user_id,
            "totp_enabled": false,
        })),
        Some(serde_json::json!({
            "user_id": user.user_id,
            "totp_enabled": true,
        })),
        ip_addr,
    )
    .await?;

    Ok(ApiResponse::ok(Activate2faResponse { totp_enabled: true }).into_response())
}

/// `POST /api/v1/auth/lock` — Đánh dấu phiên bị khóa Auto-Lock 30 phút (ghi `AUTO_LOCK`).
async fn lock_session(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Extension(meta): Extension<RequestAuthMeta>,
    headers: HeaderMap,
) -> Result<ApiResponse<LockStateResponse>, ApiError> {
    let ip_addr = extract_client_ip(&headers);
    let user_agent = extract_user_agent(&headers);
    // Không rò rỉ nhật ký phiên cá nhân của SUPER_ADMIN vào phân vùng Lab khách hàng
    let log_tenant_id = if ctx.actor_is_super() {
        None
    } else {
        Some(ctx.tenant_id)
    };

    let user_lock = state.auth_security.user_lock(ctx.user_id).await;
    let _lock_guard = user_lock.lock().await;

    pre_auth::set_screen_locked(&state.db, ctx.user_id, true).await?;
    pre_auth::insert_auth_log(
        &state.db,
        log_tenant_id,
        Some(ctx.user_id),
        &meta.email,
        "AUTO_LOCK",
        ip_addr.as_deref(),
        user_agent.as_deref(),
    )
    .await?;

    record_auth_audit(
        &state.db,
        &ctx,
        "AUTH_SESSION_LOCK",
        false,
        Some(serde_json::json!({ "user_id": ctx.user_id, "locked": false })),
        Some(serde_json::json!({ "user_id": ctx.user_id, "locked": true })),
        ip_addr,
    )
    .await?;

    Ok(ApiResponse::ok(LockStateResponse {
        locked: true,
        updated_at: Utc::now(),
    }))
}

/// `POST /api/v1/auth/unlock` — Xác thực lại mật khẩu qua GoTrue để mở khóa màn hình Auto-Lock.
/// Chịu chung cơ chế chống brute-force & khóa 5 lần (1 phút) / 11 lần (30 phút) như `/auth/login`.
async fn unlock_session(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Extension(meta): Extension<RequestAuthMeta>,
    headers: HeaderMap,
    Json(req): Json<UnlockRequest>,
) -> Result<ApiResponse<LockStateResponse>, ApiError> {
    if req.password.is_empty() || req.password.len() > 128 {
        return Err(ApiError::validation(
            "Vui lòng nhập mật khẩu hợp lệ để mở khóa phiên.",
        ));
    }
    let ip_addr = extract_client_ip(&headers);
    let user_agent = extract_user_agent(&headers);
    let log_tenant_id = if ctx.actor_is_super() {
        None
    } else {
        Some(ctx.tenant_id)
    };

    let user_lock = state.auth_security.user_lock(ctx.user_id).await;
    let _lock_guard = user_lock.lock().await;

    // Kiểm tra khóa tài khoản đang hiệu lực trước khi gọi GoTrue
    let (attempts, locked_until) = pre_auth::get_user_lock_state(&state.db, ctx.user_id).await?;
    let now_dt = Utc::now();
    if let Some(until) = locked_until
        && until > now_dt
    {
        let retry_after = (until - now_dt).num_seconds().max(1) as u64;
        let event = if attempts >= 11 {
            "LOCKOUT_30M"
        } else {
            "LOCKOUT_1M"
        };
        log_auth_event(
            &state,
            log_tenant_id,
            Some(ctx.user_id),
            &meta.email,
            event,
            ip_addr.as_deref(),
            user_agent.as_deref(),
        )
        .await;
        return Err(ApiError::account_locked(retry_after));
    }

    let session = {
        let started = Instant::now();
        match state
            .gotrue
            .sign_in_with_password(&meta.email, &req.password)
            .await
        {
            Ok(s) => s,
            Err(GoTrueError::InvalidCredentials) => {
                let api_err = handle_failed_credential_attempt(
                    &state,
                    log_tenant_id,
                    ctx.user_id,
                    &meta.email,
                    "LOGIN_FAIL",
                    ip_addr.as_deref(),
                    user_agent.as_deref(),
                )
                .await?;
                equalize_failure_latency(started).await;
                return Err(api_err);
            }
            Err(other) => return Err(other.to_api_error()),
        }
    };

    if session.user_id != ctx.user_id {
        return Err(ApiError::unauthorized());
    }

    pre_auth::reset_failed_login(&state.db, ctx.user_id).await?;
    pre_auth::set_screen_locked(&state.db, ctx.user_id, false).await?;
    pre_auth::insert_auth_log(
        &state.db,
        log_tenant_id,
        Some(ctx.user_id),
        &meta.email,
        "UNLOCK",
        ip_addr.as_deref(),
        user_agent.as_deref(),
    )
    .await?;

    record_auth_audit(
        &state.db,
        &ctx,
        "AUTH_SESSION_UNLOCK",
        false,
        Some(serde_json::json!({ "user_id": ctx.user_id, "locked": true })),
        Some(serde_json::json!({ "user_id": ctx.user_id, "locked": false })),
        ip_addr,
    )
    .await?;

    Ok(ApiResponse::ok(LockStateResponse {
        locked: false,
        updated_at: Utc::now(),
    }))
}

/// `POST /api/v1/auth/logout` — Thu hồi JWT hiện tại (fail-closed), gọi GoTrue logout, xóa cookie phiên và đóng `super_lab_sessions`.
async fn logout(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Extension(meta): Extension<RequestAuthMeta>,
    headers: HeaderMap,
) -> Result<Response, ApiError> {
    if let Some(token) = extract_bearer_token(&headers, state.cookie_secure) {
        let expires_at = i64::try_from(meta.token_exp)
            .ok()
            .and_then(|ts| DateTime::<Utc>::from_timestamp(ts, 0))
            .unwrap_or_else(|| Utc::now() + chrono::Duration::hours(24));
        pre_auth::revoke_bearer_token(&state.db, ctx.user_id, token, expires_at).await?;
        if let Err(err) = state.gotrue.logout(token).await {
            tracing::warn!(
                user_id = %ctx.user_id,
                error = %err,
                "GoTrue upstream logout lỗi; token đã được thu hồi cục bộ trong DB"
            );
        }
    }

    if ctx.role == RoleCode::SuperAdmin {
        let mut sys_ctx = ctx.clone();
        sys_ctx.tenant_id = SYSTEM_TENANT_ID;
        sys_ctx.lab_status = LabStatus::Active;
        if let Ok(mut tx) = TenantTx::begin(&state.db, &sys_ctx).await {
            if let Ok(res) = sqlx::query(
                "UPDATE public.super_lab_sessions SET ended_at = now() WHERE super_user_id = $1 AND ended_at IS NULL",
            )
            .bind(ctx.user_id)
            .execute(tx.tx_mut().as_mut())
            .await
                && res.rows_affected() > 0
            {
                let entry = AuditRecordInput {
                    module_code: "MOD-017".to_owned(),
                    action: "SUPER_EXIT_LAB".to_owned(),
                    is_high_risk: true,
                    before_json: Some(serde_json::json!({
                        "active_tenant_id": ctx.tenant_id,
                        "trigger": "LOGOUT",
                    })),
                    after_json: Some(serde_json::json!({
                        "exited": true,
                        "closed_sessions": res.rows_affected(),
                    })),
                    reason: None,
                    ip_addr: extract_client_ip(&headers),
                    created_at: Utc::now(),
                };
                let _ = append_audit_log(&mut tx, &entry).await;
            }
            let _ = tx.commit().await;
        }
    }

    let mut resp = ApiResponse::ok(serde_json::json!({ "logged_out": true })).into_response();
    let clear_primary = build_auth_cookie("", 0, state.cookie_secure);
    if let Ok(hv) = HeaderValue::from_str(&clear_primary) {
        resp.headers_mut().append(header::SET_COOKIE, hv);
    }
    if state.cookie_secure {
        let clear_legacy = format!(
            "{AUTH_COOKIE_NAME_DEV}=; Path=/; Max-Age=0; HttpOnly; SameSite=Strict; Secure"
        );
        if let Ok(hv) = HeaderValue::from_str(&clear_legacy) {
            resp.headers_mut().append(header::SET_COOKIE, hv);
        }
    }
    Ok(resp)
}

/// `POST /api/v1/auth/register-lab` — Đăng ký Lab mới ở trạng thái `PENDING (LAB-01)` chờ Super duyệt.
async fn register_lab(
    State(state): State<AppState>,
    Json(req): Json<RegisterLabRequest>,
) -> Result<(StatusCode, ApiResponse<RegisterLabResponse>), ApiError> {
    let code = normalize_lab_code(&req.code)?;
    let name = validate_human_name(&req.name, "Tên phòng xét nghiệm", 2, 200)?;
    let admin_email = normalize_and_validate_email(&req.admin_email)?;
    let admin_full_name = validate_human_name(&req.admin_full_name, "Họ tên quản trị Lab", 2, 120)?;
    validate_password_bounds(&req.admin_password)?;

    if pre_auth::tenant_code_exists(&state.db, &code).await? {
        return Err(ApiError::conflict("Mã phòng xét nghiệm đã tồn tại."));
    }

    let emp_code = match req.admin_employee_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(normalize_employee_code(raw)?),
        _ => Some(format!("{code}-ADM")),
    };

    let owner_user_id = state
        .gotrue
        .admin_create_user(
            &admin_email,
            &req.admin_password,
            &admin_full_name,
            emp_code.as_deref(),
        )
        .await
        .map_err(|e| e.to_api_error())?;

    let tenant_id = Uuid::new_v4();
    let tenant = match pre_auth::register_pending_lab(
        &state.db,
        tenant_id,
        &code,
        &name,
        owner_user_id,
        &admin_email,
        &admin_full_name,
        emp_code.as_deref(),
    )
    .await
    {
        Ok(t) => t,
        Err(err) => {
            if let Err(del_err) = state.gotrue.admin_delete_user(owner_user_id).await {
                tracing::error!(
                    user_id = %owner_user_id,
                    error = %del_err,
                    "Không thể rollback tài khoản GoTrue mồ côi sau khi register-lab thất bại"
                );
            }
            return Err(err);
        }
    };

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(RegisterLabResponse {
            tenant,
            owner: RegisteredOwnerSummary {
                id: owner_user_id,
                email: admin_email,
                full_name: admin_full_name,
                employee_code: emp_code,
                role: RoleCode::LabAdmin,
            },
        }),
    ))
}

/// `GET /api/v1/auth/lab-status` — Kiểm tra trạng thái Lab (theo `?code=...` tối giản hoặc Bearer JWT).
async fn get_lab_status(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(query): Query<LabStatusQuery>,
) -> Result<Response, ApiError> {
    if let Some(code) = query
        .code
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        let summary = pre_auth::lookup_public_lab_status_by_code(&state.db, code)
            .await?
            .ok_or_else(|| ApiError::not_found("Không tìm thấy phòng xét nghiệm với mã này."))?;
        return Ok(ApiResponse::ok(summary).into_response());
    }

    if let Some(token) = extract_bearer_token(&headers, state.cookie_secure) {
        let (user_id, _claims) = verify_active_bearer_jwt(&state, token, unix_now()).await?;
        let loaded = pre_auth::load_auth_context(&state.db, user_id, None).await?;
        let summary = pre_auth::lookup_lab_status_by_id(&state.db, loaded.ctx.tenant_id)
            .await?
            .ok_or_else(|| ApiError::not_found("Không tìm thấy thông tin phòng xét nghiệm."))?;
        return Ok(ApiResponse::ok(summary).into_response());
    }

    Err(ApiError::bad_request(
        "Vui lòng truyền tham số `code` hoặc kèm Bearer token để tra cứu trạng thái Lab.",
    ))
}

/// `GET /api/v1/me` — Trả ngữ cảnh người dùng hiện tại (100% truy vấn qua `TenantTx` RLS).
async fn get_me(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Extension(meta): Extension<RequestAuthMeta>,
) -> Result<ApiResponse<MeResponse>, ApiError> {
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;

    type UserRow = (Uuid, String, Option<String>, String, bool, bool);
    let u_row: UserRow = sqlx::query_as(
        r#"
        SELECT id, email::text, employee_code, full_name, is_active, totp_enabled
        FROM public.users
        WHERE id = $1
        "#,
    )
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "get_me: lỗi đọc public.users");
        ApiError::database_unavailable()
    })?;

    type TenantRow = (
        Uuid,
        String,
        String,
        Option<String>,
        Option<String>,
        String,
        String,
        Option<DateTime<Utc>>,
        Vec<String>,
        serde_json::Value,
    );
    let t_row: TenantRow = sqlx::query_as(
        r#"
        SELECT id, code, name, organization_name, logo_s3_key, status, plan_code, expires_at,
               enabled_modules, settings_json
        FROM public.tenants
        WHERE id = $1
        "#,
    )
    .bind(tx.tenant_id())
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, "get_me: lỗi đọc public.tenants");
        ApiError::database_unavailable()
    })?;

    let super_context = if let Some(sid) = ctx.super_session_id {
        type SessRow = (Uuid, Uuid, String, DateTime<Utc>);
        let s_row: Option<SessRow> = sqlx::query_as(
            r#"
            SELECT id, target_tenant_id, reason, started_at
            FROM public.super_lab_sessions
            WHERE id = $1 AND ended_at IS NULL
            "#,
        )
        .bind(sid)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, "get_me: lỗi đọc super_lab_sessions");
            ApiError::database_unavailable()
        })?;

        s_row.map(
            |(session_id, target_tenant_id, reason, started_at)| SuperContextInfo {
                session_id,
                target_tenant_id,
                target_tenant_code: t_row.1.clone(),
                target_tenant_name: t_row.2.clone(),
                reason,
                started_at,
            },
        )
    } else {
        None
    };

    tx.commit().await?;

    let tenant_status = LabStatus::from_code(&t_row.5).unwrap_or(LabStatus::Pending);
    let organization_name = resolve_organization_name(t_row.3, &t_row.9);
    let logo_s3_key = resolve_logo_s3_key(t_row.4, &t_row.9);
    let logo_url = build_safe_logo_url(&state, t_row.0, logo_s3_key.as_deref());

    Ok(ApiResponse::ok(MeResponse {
        user: AuthUserSummary {
            id: u_row.0,
            email: u_row.1,
            employee_code: u_row.2,
            full_name: u_row.3,
            role: ctx.role,
            account_tier: ctx.account_tier(),
            is_active: u_row.4,
            totp_enabled: u_row.5,
        },
        tenant: MeTenantDetail {
            id: t_row.0,
            code: t_row.1,
            name: t_row.2,
            organization_name,
            logo_s3_key,
            logo_url,
            status: tenant_status,
            lab_code: tenant_status.lab_code(),
            plan_code: t_row.6,
            expires_at: t_row.7,
            enabled_modules: t_row.8,
            settings_json: t_row.9,
        },
        role: ctx.role,
        account_tier: ctx.account_tier(),
        permission_flags: ctx.permission_flags,
        scoped_permissions: ctx.scoped_permissions,
        session_locked: meta.session_locked,
        super_context,
    }))
}

// =============================================================================
// Shared Validation & Security Helpers
// =============================================================================

async fn handle_failed_credential_attempt(
    state: &AppState,
    tenant_id: Option<Uuid>,
    user_id: Uuid,
    identifier: &str,
    default_event: &str,
    ip_addr: Option<&str>,
    user_agent: Option<&str>,
) -> Result<ApiError, ApiError> {
    let (attempts, new_locked_until) = pre_auth::record_failed_login(&state.db, user_id).await?;
    let now_after = Utc::now();
    if let Some(until) = new_locked_until
        && until > now_after
    {
        let retry_after = (until - now_after).num_seconds().max(1) as u64;
        let event = if attempts >= 11 {
            "LOCKOUT_30M"
        } else {
            "LOCKOUT_1M"
        };
        log_auth_event(
            state,
            tenant_id,
            Some(user_id),
            identifier,
            event,
            ip_addr,
            user_agent,
        )
        .await;
        return Ok(ApiError::account_locked(retry_after));
    }
    log_auth_event(
        state,
        tenant_id,
        Some(user_id),
        identifier,
        default_event,
        ip_addr,
        user_agent,
    )
    .await;
    Ok(ApiError::invalid_credentials())
}

async fn log_auth_event(
    state: &AppState,
    tenant_id: Option<Uuid>,
    user_id: Option<Uuid>,
    identifier_tried: &str,
    event_type: &str,
    ip_addr: Option<&str>,
    user_agent: Option<&str>,
) {
    if let Err(err) = pre_auth::insert_auth_log(
        &state.db,
        tenant_id,
        user_id,
        identifier_tried,
        event_type,
        ip_addr,
        user_agent,
    )
    .await
    {
        tracing::warn!(
            event_type,
            error = %err,
            "Không thể ghi nhật ký auth_sessions_log"
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn build_authenticated_response(
    state: &AppState,
    access_token: String,
    refresh_token: String,
    token_type: String,
    expires_in: u64,
    user: AuthUserSummary,
    tenant: AuthTenantSummary,
    permission_flags: Vec<PermissionFlag>,
    scoped_permissions: ScopedPermissions,
) -> Response {
    let cookie_val = build_auth_cookie(&access_token, expires_in, state.cookie_secure);
    let data = LoginResponseData::Authenticated(Box::new(AuthenticatedLoginData {
        status: "OK",
        access_token,
        refresh_token,
        token_type,
        expires_in,
        user,
        tenant,
        permission_flags,
        scoped_permissions,
    }));
    let mut resp = ApiResponse::ok(data).into_response();
    if let Ok(hv) = HeaderValue::from_str(&cookie_val) {
        resp.headers_mut().insert(header::SET_COOKIE, hv);
    }
    resp
}

fn build_lab_not_active_error(
    status: LabStatus,
    tenant_code: &str,
    tenant_name: &str,
    rejection_reason: Option<&str>,
) -> ApiError {
    ApiError::lab_not_active().with_errors(serde_json::json!({
        "lab_status": status,
        "lab_code": status.lab_code(),
        "tenant_code": tenant_code,
        "tenant_name": tenant_name,
        "rejection_reason": rejection_reason,
    }))
}

async fn equalize_failure_latency(started: Instant) {
    let target = Duration::from_millis(UNKNOWN_USER_TIMING_FLOOR_MS);
    let elapsed = started.elapsed();
    if elapsed < target {
        tokio::time::sleep(target - elapsed).await;
    }
}

pub(crate) fn normalize_lab_code(raw: &str) -> Result<String, ApiError> {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() < 3
        || code.len() > 32
        || code == "SYSTEM"
        || !code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'-' || b == b'_')
    {
        return Err(ApiError::validation(
            "Mã Lab phải dài 3–32 ký tự, chỉ gồm chữ in hoa, số, dấu `-` hoặc `_` (không dùng `SYSTEM`).",
        ));
    }
    Ok(code)
}

pub(crate) fn validate_human_name(
    raw: &str,
    label: &str,
    min_chars: usize,
    max_chars: usize,
) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(ApiError::validation(format!(
            "{label} không được chứa ký tự điều khiển."
        )));
    }
    let count = trimmed.chars().count();
    if count < min_chars || count > max_chars {
        return Err(ApiError::validation(format!(
            "{label} phải dài từ {min_chars} đến {max_chars} ký tự."
        )));
    }
    Ok(trimmed.to_owned())
}

pub(crate) fn normalize_and_validate_email(raw: &str) -> Result<String, ApiError> {
    let email = raw.trim().to_ascii_lowercase();
    if email.len() > 255
        || email
            .bytes()
            .any(|b| b.is_ascii_whitespace() || b.is_ascii_control())
    {
        return Err(ApiError::validation("Email không hợp lệ."));
    }
    let Some((local, domain)) = email.split_once('@') else {
        return Err(ApiError::validation("Email không hợp lệ."));
    };
    if local.is_empty()
        || domain.is_empty()
        || domain.contains('@')
        || !domain.contains('.')
        || domain.starts_with('.')
        || domain.ends_with('.')
    {
        return Err(ApiError::validation("Email không hợp lệ."));
    }
    Ok(email)
}

pub(crate) fn normalize_employee_code(raw: &str) -> Result<String, ApiError> {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() < 2
        || code.len() > 64
        || !code.bytes().all(|b| {
            b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.')
        })
    {
        return Err(ApiError::validation(
            "Mã nhân viên phải dài 2–64 ký tự, chỉ gồm chữ, số, `.`, `-`, `_` (không chứa `@` hoặc khoảng trắng).",
        ));
    }
    Ok(code)
}

pub(crate) fn validate_password_bounds(password: &str) -> Result<(), ApiError> {
    if password.len() < 8 || password.len() > 128 {
        return Err(ApiError::validation(
            "Mật khẩu phải có độ dài từ 8 đến 128 ký tự.",
        ));
    }
    Ok(())
}

fn unix_now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn build_auth_cookie(access_token: &str, max_age_secs: u64, secure: bool) -> String {
    let cookie_name = if secure {
        AUTH_COOKIE_NAME_HOST
    } else {
        AUTH_COOKIE_NAME_DEV
    };
    let mut s = format!(
        "{cookie_name}={access_token}; Path=/; Max-Age={max_age_secs}; HttpOnly; SameSite=Strict"
    );
    if secure {
        s.push_str("; Secure");
    }
    s
}

/// Ghi nhật ký kiểm toán bất biến cho thao tác bảo mật cá nhân (`auth/2fa`, `auth/lock`/`unlock`)
/// qua [`TenantTx`].
/// - `VIEWER`: bỏ qua `audit_logs` vì chính sách RLS `audit_logs_tenant_insert` khóa ghi đối với `VIEWER`
///   (sự kiện phiên của `VIEWER` đã được ghi nhận vào `auth_sessions_log`).
/// - `SUPER_ADMIN`: luôn ghi về `SYSTEM_TENANT_ID` để tránh rò rỉ nhật ký phiên cá nhân vào Lab khách hàng.
async fn record_auth_audit(
    db: &sqlx::PgPool,
    ctx: &TenantContext,
    action: &str,
    is_high_risk: bool,
    before_json: Option<serde_json::Value>,
    after_json: Option<serde_json::Value>,
    ip_addr: Option<String>,
) -> Result<(), ApiError> {
    if ctx.is_viewer() {
        return Ok(());
    }
    let audit_ctx = if ctx.actor_is_super() {
        let mut c = ctx.clone();
        c.tenant_id = SYSTEM_TENANT_ID;
        c.lab_status = LabStatus::Active;
        c
    } else {
        if !ctx.lab_status.allows_business_access() {
            return Ok(());
        }
        ctx.clone()
    };

    let mut tx = TenantTx::begin(db, &audit_ctx).await?;
    let entry = AuditRecordInput {
        module_code: "AUTH".to_owned(),
        action: action.to_owned(),
        is_high_risk,
        before_json,
        after_json,
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &entry).await?;
    tx.commit().await?;
    Ok(())
}

/// Resolves the client address only when the direct peer is a configured trusted proxy.
/// Without a trusted peer, forwarded headers are untrusted and ignored.
pub fn extract_client_ip_with_trust(
    headers: &HeaderMap,
    peer_ip: Option<IpAddr>,
    trusted_proxies: &[crate::trusted_proxy::TrustedProxyNet],
) -> Option<String> {
    let peer = peer_ip?;
    if crate::trusted_proxy::is_trusted_proxy(trusted_proxies, peer) {
        if let Some(xff) = headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()) {
            if let Some(client) = xff
                .split(',')
                .map(str::trim)
                .find_map(|value| value.parse::<IpAddr>().ok())
            {
                return Some(client.to_string());
            }
        }
        if let Some(real_ip) = headers
            .get("x-real-ip")
            .and_then(|v| v.to_str().ok())
            .and_then(|value| value.trim().parse::<IpAddr>().ok())
        {
            return Some(real_ip.to_string());
        }
    }
    Some(peer.to_string())
}

/// Backwards-compatible helper for handlers without a connection-info extractor.
/// It deliberately returns `None` instead of trusting spoofable forwarded headers.
pub(crate) fn extract_client_ip(_headers: &HeaderMap) -> Option<String> {
    None
}

fn extract_user_agent(headers: &HeaderMap) -> Option<String> {
    headers
        .get(header::USER_AGENT)
        .and_then(|v| v.to_str().ok())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(512).collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn credential_dtos_redact_secrets_in_debug() {
        let req = LoginRequest {
            identifier: "u@lab.vn".to_owned(),
            password: "SuperSecretPassword!".to_owned(),
            tenant_code: None,
        };
        assert!(!format!("{req:?}").contains("SuperSecretPassword!"));

        let setup = Setup2faResponse {
            secret_base32: "JBSWY3DPEHPK3PXP".to_owned(),
            otpauth_uri: "otpauth://totp/VIETQORA:u?secret=JBSWY3DPEHPK3PXP".to_owned(),
            totp_enabled: false,
        };
        assert!(!format!("{setup:?}").contains("JBSWY3DPEHPK3PXP"));
    }

    #[test]
    fn employee_code_and_email_validation() {
        assert_eq!(normalize_employee_code(" laba-ktv ").unwrap(), "LABA-KTV");
        assert!(normalize_employee_code("NV@01").is_err());
        assert!(normalize_employee_code("NV 01").is_err());
        assert!(normalize_and_validate_email("qa.a@vietqora.local").is_ok());
        assert!(normalize_and_validate_email("@.").is_err());
        assert!(normalize_and_validate_email("a@b@c.com").is_err());
    }

    #[test]
    fn auth_cookie_uses_host_prefix_in_production_and_plain_in_dev() {
        let prod = build_auth_cookie("jwt123", 3600, true);
        assert!(prod.starts_with("__Host-vietqora_access_token=jwt123; Path=/;"));
        assert!(prod.contains("; HttpOnly; SameSite=Strict; Secure"));
        assert!(!prod.contains("Domain="));

        let dev = build_auth_cookie("jwt123", 3600, false);
        assert!(dev.starts_with("vietqora_access_token=jwt123; Path=/;"));
        assert!(!dev.contains("; Secure"));
    }
}
