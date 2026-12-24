//! Lớp truy vấn **Pre-auth DB Lookup** cô lập chặt chẽ (`v3.0-RS`).
//!
//! **NGUYÊN TẮC BẮT BUỘC:**
//! - Module này CHỈ được dùng trong luồng xác thực trước khi có `TenantContext`
//!   (`login`, `register-lab`, `lab-status`, `2fa/verify`, `lock`/`unlock`) và trong
//!   `auth_middleware` để nạp ngữ cảnh người dùng sống từ DB.
//! - 100% truy vấn nghiệp vụ sau xác thực (`/super/labs`, `/system-admin/*`, `/me`,
//!   và mọi phân hệ MOD-001..018) **tuyệt đối không gọi module này**, mà phải đi qua
//!   [`vietqora_db::TenantTx`] với `SET LOCAL ROLE vietqora_api` (`NOBYPASSRLS`).

use chrono::{DateTime, Utc};
use serde::Serialize;
use sha2::{Digest, Sha256};
use sqlx::{PgPool, Row};
use uuid::Uuid;

use vietqora_domain::{
    ApiError, LabStatus, PermissionFlag, RoleCode, ScopedPermissions, TenantContext,
};

/// Hồ sơ tài khoản + Lab phục vụ xác thực đăng nhập (`POST /api/v1/auth/login`).
#[derive(Clone)]
pub(crate) struct LoginUserRecord {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub employee_code: Option<String>,
    pub full_name: String,
    pub role: RoleCode,
    pub permission_flags: Vec<PermissionFlag>,
    pub scoped_permissions: ScopedPermissions,
    pub is_active: bool,
    pub totp_secret_enc: Option<String>,
    pub totp_enabled: bool,
    pub tenant_code: String,
    pub tenant_name: String,
    pub tenant_status: LabStatus,
    pub tenant_plan_code: String,
    pub tenant_expires_at: Option<DateTime<Utc>>,
    pub tenant_rejection_reason: Option<String>,
}

impl std::fmt::Debug for LoginUserRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LoginUserRecord")
            .field("user_id", &self.user_id)
            .field("tenant_id", &self.tenant_id)
            .field("email", &self.email)
            .field("role", &self.role)
            .field("is_active", &self.is_active)
            .field(
                "totp_secret_enc",
                &self.totp_secret_enc.as_ref().map(|_| "<redacted>"),
            )
            .field("totp_enabled", &self.totp_enabled)
            .field("tenant_status", &self.tenant_status)
            .finish()
    }
}

/// Ngữ cảnh đầy đủ mà `auth_middleware` nạp cho request đã xác minh JWT.
#[derive(Debug, Clone)]
pub(crate) struct LoadedAuthContext {
    pub ctx: TenantContext,
    pub email: String,
    pub session_locked: bool,
    pub tenant_code: String,
    pub tenant_name: String,
    pub rejection_reason: Option<String>,
}

/// Thông tin trạng thái Lab công khai (không chứa PII).
#[derive(Debug, Clone, Serialize)]
pub struct LabStatusSummary {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    pub status: LabStatus,
    pub lab_code: &'static str,
    pub plan_code: String,
    pub rejection_reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

/// Thông tin trạng thái Lab công khai tối giản cho màn hình `/lab-status` (không lộ UUID nội bộ hay gói cước).
#[derive(Debug, Clone, Serialize)]
pub struct PublicLabStatusSummary {
    pub code: String,
    pub name: String,
    pub status: LabStatus,
    pub lab_code: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub rejection_reason: Option<String>,
}

#[derive(Clone)]
pub(crate) struct UserTotpRecord {
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    pub email: String,
    pub employee_code: Option<String>,
    pub full_name: String,
    pub role: RoleCode,
    pub permission_flags: Vec<PermissionFlag>,
    pub scoped_permissions: ScopedPermissions,
    pub is_active: bool,
    pub totp_secret_enc: Option<String>,
    pub totp_enabled: bool,
    pub failed_login_attempts: i32,
    pub locked_until: Option<DateTime<Utc>>,
    pub tenant_code: String,
    pub tenant_name: String,
    pub tenant_status: LabStatus,
    pub tenant_plan_code: String,
    pub tenant_expires_at: Option<DateTime<Utc>>,
    pub tenant_rejection_reason: Option<String>,
}

impl std::fmt::Debug for UserTotpRecord {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("UserTotpRecord")
            .field("user_id", &self.user_id)
            .field("tenant_id", &self.tenant_id)
            .field("role", &self.role)
            .field("is_active", &self.is_active)
            .field(
                "totp_secret_enc",
                &self.totp_secret_enc.as_ref().map(|_| "<redacted>"),
            )
            .field("totp_enabled", &self.totp_enabled)
            .field("tenant_status", &self.tenant_status)
            .finish()
    }
}

fn map_login_row(r: &sqlx::postgres::PgRow) -> Result<LoginUserRecord, ApiError> {
    let role_str: String = r
        .try_get("role")
        .map_err(|_| ApiError::database_unavailable())?;
    let role = RoleCode::from_code(&role_str).ok_or_else(ApiError::unauthorized)?;
    let status_str: String = r
        .try_get("tenant_status")
        .map_err(|_| ApiError::database_unavailable())?;
    let tenant_status = LabStatus::from_code(&status_str).unwrap_or(LabStatus::Pending);
    let raw_flags: Vec<String> = r
        .try_get("permission_flags")
        .map_err(|_| ApiError::database_unavailable())?;
    let permission_flags = raw_flags
        .iter()
        .filter_map(|s| PermissionFlag::from_code(s))
        .collect();
    let raw_scoped: serde_json::Value = r
        .try_get("scoped_permissions")
        .map_err(|_| ApiError::database_unavailable())?;
    let scoped_permissions = serde_json::from_value(raw_scoped).unwrap_or_default();

    Ok(LoginUserRecord {
        user_id: r
            .try_get("id")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_id: r
            .try_get("tenant_id")
            .map_err(|_| ApiError::database_unavailable())?,
        email: r
            .try_get("email")
            .map_err(|_| ApiError::database_unavailable())?,
        employee_code: r
            .try_get("employee_code")
            .map_err(|_| ApiError::database_unavailable())?,
        full_name: r
            .try_get("full_name")
            .map_err(|_| ApiError::database_unavailable())?,
        role,
        permission_flags,
        scoped_permissions,
        is_active: r
            .try_get("is_active")
            .map_err(|_| ApiError::database_unavailable())?,
        totp_secret_enc: r
            .try_get("totp_secret_enc")
            .map_err(|_| ApiError::database_unavailable())?,
        totp_enabled: r
            .try_get("totp_enabled")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_code: r
            .try_get("tenant_code")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_name: r
            .try_get("tenant_name")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_status,
        tenant_plan_code: r
            .try_get("plan_code")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_expires_at: r
            .try_get("expires_at")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_rejection_reason: r
            .try_get("rejection_reason")
            .map_err(|_| ApiError::database_unavailable())?,
    })
}

/// Tra cứu ứng viên đăng nhập theo Email (nếu chứa `@`) hoặc Mã NV (`employee_code`),
/// có thể lọc thêm theo `tenant_code`.
pub(crate) async fn find_login_candidates(
    db: &PgPool,
    identifier: &str,
    tenant_code: Option<&str>,
) -> Result<Vec<LoginUserRecord>, ApiError> {
    let id_trimmed = identifier.trim();
    let tenant_code_opt = tenant_code
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);

    let rows = if id_trimmed.contains('@') {
        sqlx::query(
            r#"
            SELECT
                u.id, u.tenant_id, u.email::text AS email, u.employee_code, u.full_name,
                u.role, u.permission_flags, u.scoped_permissions, u.is_active,
                u.totp_secret_enc, u.totp_enabled, u.failed_login_attempts, u.locked_until,
                t.code AS tenant_code, t.name AS tenant_name, t.status AS tenant_status,
                t.plan_code, t.expires_at, t.rejection_reason
            FROM public.users u
            JOIN public.tenants t ON t.id = u.tenant_id
            WHERE lower(u.email::text) = lower($1)
              AND t.deleted_at IS NULL
              AND ($2::text IS NULL OR upper(t.code) = $2)
            "#,
        )
        .bind(id_trimmed)
        .bind(tenant_code_opt)
        .fetch_all(db)
        .await
        .map_err(|_| ApiError::database_unavailable())?
    } else {
        sqlx::query(
            r#"
            SELECT
                u.id, u.tenant_id, u.email::text AS email, u.employee_code, u.full_name,
                u.role, u.permission_flags, u.scoped_permissions, u.is_active,
                u.totp_secret_enc, u.totp_enabled, u.failed_login_attempts, u.locked_until,
                t.code AS tenant_code, t.name AS tenant_name, t.status AS tenant_status,
                t.plan_code, t.expires_at, t.rejection_reason
            FROM public.users u
            JOIN public.tenants t ON t.id = u.tenant_id
            WHERE upper(u.employee_code) = upper($1)
              AND t.deleted_at IS NULL
              AND ($2::text IS NULL OR upper(t.code) = $2)
            "#,
        )
        .bind(id_trimmed)
        .bind(tenant_code_opt)
        .fetch_all(db)
        .await
        .map_err(|_| ApiError::database_unavailable())?
    };

    rows.iter().map(map_login_row).collect()
}

/// Ghi nhận 1 lần đăng nhập/mở khóa/2FA sai một cách nguyên tử (atomic UPDATE):
/// - Sai lần 5 → khóa tạm 1 phút (`clock_timestamp() + 1 minute`)
/// - Sai từ lần 11 trở đi → khóa 30 phút (`clock_timestamp() + 30 minutes`)
/// - Tuyệt đối không xóa `locked_until` nếu khóa hiện tại vẫn đang còn hiệu lực (chống race).
pub(crate) async fn record_failed_login(
    db: &PgPool,
    user_id: Uuid,
) -> Result<(i32, Option<DateTime<Utc>>), ApiError> {
    let row: (i32, Option<DateTime<Utc>>) = sqlx::query_as(
        r#"
        UPDATE public.users
        SET
            failed_login_attempts = failed_login_attempts + 1,
            locked_until = CASE
                WHEN failed_login_attempts + 1 >= 11
                    THEN GREATEST(COALESCE(locked_until, clock_timestamp()), clock_timestamp() + interval '30 minutes')
                WHEN failed_login_attempts + 1 = 5
                    THEN GREATEST(COALESCE(locked_until, clock_timestamp()), clock_timestamp() + interval '1 minute')
                WHEN locked_until IS NOT NULL AND locked_until > clock_timestamp()
                    THEN locked_until
                ELSE NULL
            END
        WHERE id = $1
        RETURNING failed_login_attempts, locked_until
        "#,
    )
    .bind(user_id)
    .fetch_one(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    Ok(row)
}

/// Đọc trạng thái khóa hiện tại của tài khoản (`failed_login_attempts`, `locked_until`).
pub(crate) async fn get_user_lock_state(
    db: &PgPool,
    user_id: Uuid,
) -> Result<(i32, Option<DateTime<Utc>>), ApiError> {
    let row: (i32, Option<DateTime<Utc>>) = sqlx::query_as(
        "SELECT failed_login_attempts, locked_until FROM public.users WHERE id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(ApiError::unauthorized)?;
    Ok(row)
}

/// Reset bộ đếm sai mật khẩu sau khi đăng nhập thành công.
pub(crate) async fn reset_failed_login(db: &PgPool, user_id: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE public.users SET failed_login_attempts = 0, locked_until = NULL WHERE id = $1",
    )
    .bind(user_id)
    .execute(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(())
}

/// Ghi sự kiện xác thực vào `public.auth_sessions_log` (INSERT-only, `clock_timestamp()`).
pub(crate) async fn insert_auth_log(
    db: &PgPool,
    tenant_id: Option<Uuid>,
    user_id: Option<Uuid>,
    identifier_tried: &str,
    event_type: &str,
    ip_addr: Option<&str>,
    user_agent: Option<&str>,
) -> Result<(), ApiError> {
    // Chuẩn hóa IP hợp lệ cho kiểu `inet` (nếu không hợp lệ thì lưu NULL).
    let valid_ip = ip_addr
        .map(str::trim)
        .filter(|s| s.parse::<std::net::IpAddr>().is_ok());

    sqlx::query(
        r#"
        INSERT INTO public.auth_sessions_log (
            tenant_id, user_id, identifier_tried, event_type, ip_addr, user_agent, created_at
        )
        VALUES ($1, $2, $3, $4, $5::inet, $6, clock_timestamp())
        "#,
    )
    .bind(tenant_id)
    .bind(user_id)
    .bind(identifier_tried)
    .bind(event_type)
    .bind(valid_ip)
    .bind(user_agent)
    .execute(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    Ok(())
}

/// Lưu challenge MFA đã mã hóa vào PostgreSQL và dọn bản ghi đã hết hạn của người dùng.
pub(crate) async fn register_mfa_challenge(
    db: &PgPool,
    jti: Uuid,
    user_id: Uuid,
    tenant_id: Uuid,
    secret_hash: &str,
    expires_at: DateTime<Utc>,
) -> Result<(), ApiError> {
    let mut tx = db
        .begin()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    sqlx::query(
        "DELETE FROM public.auth_mfa_challenges WHERE user_id = $1 AND expires_at <= clock_timestamp()",
    )
    .bind(user_id)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    sqlx::query(
        "INSERT INTO public.auth_mfa_challenges (jti, user_id, tenant_id, secret_hash, expires_at) VALUES ($1, $2, $3, $4, $5)",
    )
    .bind(jti)
    .bind(user_id)
    .bind(tenant_id)
    .bind(secret_hash)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    Ok(())
}

pub(crate) async fn verify_mfa_challenge_active(
    db: &PgPool,
    jti: Uuid,
    user_id: Uuid,
    now: DateTime<Utc>,
) -> Result<bool, ApiError> {
    let active: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM public.auth_mfa_challenges WHERE jti = $1 AND user_id = $2 AND consumed_at IS NULL AND expires_at > $3 AND attempts < 5)",
    )
    .bind(jti)
    .bind(user_id)
    .bind(now)
    .fetch_one(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(active)
}

pub(crate) async fn record_mfa_challenge_failure(
    db: &PgPool,
    jti: Uuid,
    now: DateTime<Utc>,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE public.auth_mfa_challenges SET attempts = attempts + 1, consumed_at = CASE WHEN attempts + 1 >= 5 THEN $2 ELSE consumed_at END WHERE jti = $1 AND consumed_at IS NULL AND expires_at > $2",
    )
    .bind(jti)
    .bind(now)
    .execute(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(())
}

pub(crate) async fn consume_mfa_challenge_and_totp_step(
    db: &PgPool,
    jti: Uuid,
    user_id: Uuid,
    totp_step: u64,
    now: DateTime<Utc>,
) -> Result<bool, ApiError> {
    let consumed: bool = sqlx::query_scalar("SELECT app.consume_mfa_challenge($1, $2, $3, $4)")
        .bind(jti)
        .bind(user_id)
        .bind(now)
        .bind(i64::try_from(totp_step).map_err(|_| ApiError::unauthorized())?)
        .fetch_one(db)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    Ok(consumed)
}

pub(crate) async fn claim_totp_step(
    db: &PgPool,
    user_id: Uuid,
    totp_step: u64,
    now: DateTime<Utc>,
) -> Result<bool, ApiError> {
    let step = i64::try_from(totp_step).map_err(|_| ApiError::unauthorized())?;
    let mut tx = db
        .begin()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended('auth_totp:' || $1::text, 0))")
        .bind(user_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    let result = sqlx::query(
        "INSERT INTO public.auth_totp_replay (user_id, last_step, updated_at) VALUES ($1, $2, $3) ON CONFLICT (user_id) DO UPDATE SET last_step = EXCLUDED.last_step, updated_at = EXCLUDED.updated_at WHERE public.auth_totp_replay.last_step < EXCLUDED.last_step",
    )
    .bind(user_id)
    .bind(step)
    .bind(now)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    Ok(result.rows_affected() == 1)
}

pub(crate) async fn revoke_user_mfa_challenges(db: &PgPool, user_id: Uuid) -> Result<(), ApiError> {
    sqlx::query(
        "DELETE FROM public.auth_mfa_challenges WHERE user_id = $1 AND consumed_at IS NULL",
    )
    .bind(user_id)
    .execute(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(())
}

pub(crate) async fn set_screen_locked(
    db: &PgPool,
    user_id: Uuid,
    locked: bool,
) -> Result<(), ApiError> {
    sqlx::query(
        r#"
        INSERT INTO public.auth_session_security (user_id, screen_locked_at, screen_lock_updated_at, updated_at)
        VALUES ($1, CASE WHEN $2 THEN clock_timestamp() ELSE NULL END, clock_timestamp(), clock_timestamp())
        ON CONFLICT (user_id) DO UPDATE
          SET screen_locked_at = CASE WHEN $2 THEN clock_timestamp() ELSE NULL END,
              screen_lock_updated_at = clock_timestamp(),
              updated_at = clock_timestamp()
        WHERE public.auth_session_security.screen_lock_updated_at IS NULL
           OR public.auth_session_security.screen_lock_updated_at <= clock_timestamp()
        "#,
    )
    .bind(user_id)
    .bind(locked)
    .execute(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(())
}

pub(crate) fn hash_bearer_token(token: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(token.as_bytes());
    hex::encode(hasher.finalize())
}

pub(crate) async fn revoke_bearer_token(
    db: &PgPool,
    user_id: Uuid,
    token: &str,
    expires_at: DateTime<Utc>,
) -> Result<(), ApiError> {
    let token_hash = hash_bearer_token(token);
    let mut tx = db
        .begin()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    sqlx::query("DELETE FROM public.auth_revoked_tokens WHERE expires_at <= clock_timestamp()")
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    sqlx::query(
        "INSERT INTO public.auth_revoked_tokens (token_hash, user_id, expires_at, revoked_at) VALUES ($1, $2, $3, clock_timestamp()) ON CONFLICT (token_hash) DO NOTHING",
    )
    .bind(token_hash)
    .bind(user_id)
    .bind(expires_at)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit()
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    Ok(())
}

pub(crate) async fn is_token_revoked(
    db: &PgPool,
    user_id: Uuid,
    token: &str,
    iat: u64,
) -> Result<bool, ApiError> {
    let token_hash = hash_bearer_token(token);
    let iat_i64 = i64::try_from(iat).map_err(|_| ApiError::unauthorized())?;
    let revoked: bool = sqlx::query_scalar(
        r#"
        SELECT
            EXISTS (
                SELECT 1
                FROM public.auth_revoked_tokens
                WHERE token_hash = $1 AND user_id = $2
            )
            OR COALESCE(
                (SELECT tokens_revoked_before >= to_timestamp($3)
                 FROM public.auth_session_security
                 WHERE user_id = $2),
                false
            )
        "#,
    )
    .bind(token_hash)
    .bind(user_id)
    .bind(iat_i64)
    .fetch_one(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(revoked)
}

/// Nạp ngữ cảnh sống của người dùng cho `auth_middleware`:
/// - Kiểm tra `users.is_active` (Soft Lock)
/// - Kiểm tra `tenants.status`
/// - Kiểm tra trạng thái Auto-Lock bền vững (`auth_session_security`)
/// - Nếu là `SUPER_ADMIN`: phân giải phiên `super_lab_sessions` (qua header `X-Super-Session-Id`
///   hoặc phiên đang mở gần nhất).
pub(crate) async fn load_auth_context(
    db: &PgPool,
    user_id: Uuid,
    super_session_header: Option<Uuid>,
) -> Result<LoadedAuthContext, ApiError> {
    type UserRow = (
        Uuid,
        String,
        String,
        bool,
        Vec<String>,
        serde_json::Value,
        String,
        String,
        String,
        Option<String>,
        Option<DateTime<Utc>>,
    );

    let row: UserRow = sqlx::query_as(
        r#"
        SELECT
            u.tenant_id, u.email::text, u.role, u.is_active,
            u.permission_flags, u.scoped_permissions,
            t.code, t.name, t.status, t.rejection_reason, t.deleted_at
        FROM public.users u
        JOIN public.tenants t ON t.id = u.tenant_id
        WHERE u.id = $1
        "#,
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(ApiError::unauthorized)?;

    let (
        mut tenant_id,
        email,
        role_str,
        is_active,
        raw_flags,
        raw_scoped,
        mut tenant_code,
        mut tenant_name,
        lab_status_str,
        mut rejection_reason,
        deleted_at,
    ) = row;

    if !is_active {
        return Err(ApiError::account_disabled());
    }

    let role = RoleCode::from_code(&role_str).ok_or_else(ApiError::unauthorized)?;
    let mut lab_status = if deleted_at.is_some() {
        LabStatus::Suspended
    } else {
        LabStatus::from_code(&lab_status_str).unwrap_or(LabStatus::Pending)
    };
    let permission_flags = raw_flags
        .iter()
        .filter_map(|s| PermissionFlag::from_code(s))
        .collect();
    let scoped_permissions: ScopedPermissions =
        serde_json::from_value(raw_scoped).unwrap_or_default();

    // Trạng thái khóa màn hình được cập nhật nguyên tử trong M24, không suy luận từ audit ordering.
    let session_locked: bool = sqlx::query_scalar(
        "SELECT screen_locked_at IS NOT NULL FROM public.auth_session_security WHERE user_id = $1",
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .unwrap_or(false);

    // Phân giải Super Lab Switcher cho SUPER_ADMIN
    let mut super_session_id = None;
    if role == RoleCode::SuperAdmin {
        type SuperSessRow = (Uuid, Uuid, String, String, String, Option<String>);
        let sess_opt: Option<SuperSessRow> = if let Some(req_sid) = super_session_header {
            let found = sqlx::query_as(
                r#"
                SELECT s.id, s.target_tenant_id, t.code, t.name, t.status, t.rejection_reason
                FROM public.super_lab_sessions s
                JOIN public.tenants t ON t.id = s.target_tenant_id
                WHERE s.id = $1
                  AND s.super_user_id = $2
                  AND s.ended_at IS NULL
                  AND t.deleted_at IS NULL
                "#,
            )
            .bind(req_sid)
            .bind(user_id)
            .fetch_optional(db)
            .await
            .map_err(|_| ApiError::database_unavailable())?;

            if found.is_none() {
                return Err(ApiError::new(
                    vietqora_domain::ErrorCode::Forbidden,
                    "Phiên Super Lab Switcher không hợp lệ hoặc đã kết thúc.",
                ));
            }
            found
        } else {
            sqlx::query_as(
                r#"
                SELECT s.id, s.target_tenant_id, t.code, t.name, t.status, t.rejection_reason
                FROM public.super_lab_sessions s
                JOIN public.tenants t ON t.id = s.target_tenant_id
                WHERE s.super_user_id = $1
                  AND s.ended_at IS NULL
                  AND t.deleted_at IS NULL
                ORDER BY s.started_at DESC
                LIMIT 1
                "#,
            )
            .bind(user_id)
            .fetch_optional(db)
            .await
            .map_err(|_| ApiError::database_unavailable())?
        };

        if let Some((sid, target_tid, t_code, t_name, t_status, t_rej)) = sess_opt {
            super_session_id = Some(sid);
            tenant_id = target_tid;
            tenant_code = t_code;
            tenant_name = t_name;
            lab_status = LabStatus::from_code(&t_status).unwrap_or(LabStatus::Pending);
            rejection_reason = t_rej;
        }
    }

    Ok(LoadedAuthContext {
        ctx: TenantContext {
            tenant_id,
            user_id,
            role,
            lab_status,
            is_active,
            permission_flags,
            scoped_permissions,
            super_session_id,
        },
        email,
        session_locked,
        tenant_code,
        tenant_name,
        rejection_reason,
    })
}

/// Lưu `totp_secret_enc` đã mã hóa AES-256-GCM CHỈ khi tài khoản chưa kích hoạt 2FA (`totp_enabled = false`).
/// Ngăn tuyệt đối việc gọi `/2fa/setup` để hạ cấp / tắt 2FA đang bật mà không xác thực lại.
pub(crate) async fn save_totp_secret_if_disabled(
    db: &PgPool,
    user_id: Uuid,
    tenant_id: Uuid,
    secret_enc: &str,
) -> Result<bool, ApiError> {
    let res = sqlx::query(
        r#"
        UPDATE public.users
        SET totp_secret_enc = $3, totp_enabled = false
        WHERE id = $1 AND tenant_id = $2 AND totp_enabled = false
        "#,
    )
    .bind(user_id)
    .bind(tenant_id)
    .bind(secret_enc)
    .execute(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(res.rows_affected() == 1)
}

/// Kích hoạt cờ `totp_enabled = true` sau khi người dùng xác nhận mã 6 số hợp lệ.
pub(crate) async fn enable_totp(
    db: &PgPool,
    user_id: Uuid,
    tenant_id: Uuid,
) -> Result<(), ApiError> {
    sqlx::query("UPDATE public.users SET totp_enabled = true WHERE id = $1 AND tenant_id = $2")
        .bind(user_id)
        .bind(tenant_id)
        .execute(db)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    Ok(())
}

/// Đọc thông tin TOTP + tài khoản để xác thực bước 2 hoặc kích hoạt 2FA.
pub(crate) async fn load_user_totp(
    db: &PgPool,
    user_id: Uuid,
) -> Result<Option<UserTotpRecord>, ApiError> {
    let row = sqlx::query(
        r#"
        SELECT
            u.id, u.tenant_id, u.email::text AS email, u.employee_code, u.full_name,
            u.role, u.permission_flags, u.scoped_permissions, u.is_active,
            u.totp_secret_enc, u.totp_enabled, u.failed_login_attempts, u.locked_until,
            t.code AS tenant_code, t.name AS tenant_name, t.status AS tenant_status,
            t.plan_code, t.expires_at, t.rejection_reason
        FROM public.users u
        JOIN public.tenants t ON t.id = u.tenant_id
        WHERE u.id = $1 AND t.deleted_at IS NULL
        "#,
    )
    .bind(user_id)
    .fetch_optional(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let Some(r) = row else {
        return Ok(None);
    };
    let role_str: String = r
        .try_get("role")
        .map_err(|_| ApiError::database_unavailable())?;
    let role = RoleCode::from_code(&role_str).ok_or_else(ApiError::unauthorized)?;
    let status_str: String = r
        .try_get("tenant_status")
        .map_err(|_| ApiError::database_unavailable())?;
    let tenant_status = LabStatus::from_code(&status_str).unwrap_or(LabStatus::Pending);
    let raw_flags: Vec<String> = r
        .try_get("permission_flags")
        .map_err(|_| ApiError::database_unavailable())?;
    let permission_flags = raw_flags
        .iter()
        .filter_map(|s| PermissionFlag::from_code(s))
        .collect();
    let raw_scoped: serde_json::Value = r
        .try_get("scoped_permissions")
        .map_err(|_| ApiError::database_unavailable())?;
    let scoped_permissions = serde_json::from_value(raw_scoped).unwrap_or_default();

    Ok(Some(UserTotpRecord {
        user_id: r
            .try_get("id")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_id: r
            .try_get("tenant_id")
            .map_err(|_| ApiError::database_unavailable())?,
        email: r
            .try_get("email")
            .map_err(|_| ApiError::database_unavailable())?,
        employee_code: r
            .try_get("employee_code")
            .map_err(|_| ApiError::database_unavailable())?,
        full_name: r
            .try_get("full_name")
            .map_err(|_| ApiError::database_unavailable())?,
        role,
        permission_flags,
        scoped_permissions,
        is_active: r
            .try_get("is_active")
            .map_err(|_| ApiError::database_unavailable())?,
        totp_secret_enc: r
            .try_get("totp_secret_enc")
            .map_err(|_| ApiError::database_unavailable())?,
        totp_enabled: r
            .try_get("totp_enabled")
            .map_err(|_| ApiError::database_unavailable())?,
        failed_login_attempts: r
            .try_get("failed_login_attempts")
            .map_err(|_| ApiError::database_unavailable())?,
        locked_until: r
            .try_get("locked_until")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_code: r
            .try_get("tenant_code")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_name: r
            .try_get("tenant_name")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_status,
        tenant_plan_code: r
            .try_get("plan_code")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_expires_at: r
            .try_get("expires_at")
            .map_err(|_| ApiError::database_unavailable())?,
        tenant_rejection_reason: r
            .try_get("rejection_reason")
            .map_err(|_| ApiError::database_unavailable())?,
    }))
}

/// Kiểm tra mã Lab đã tồn tại chưa (trước khi tạo user GoTrue trong `register-lab`).
pub(crate) async fn tenant_code_exists(db: &PgPool, code: &str) -> Result<bool, ApiError> {
    let row: (bool,) = sqlx::query_as(
        "SELECT EXISTS (SELECT 1 FROM public.tenants WHERE upper(code) = upper($1))",
    )
    .bind(code)
    .fetch_one(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(row.0)
}

/// Đăng ký Lab mới ở trạng thái `PENDING (LAB-01)` cùng chủ sở hữu `LAB_ADMIN`.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn register_pending_lab(
    db: &PgPool,
    tenant_id: Uuid,
    code: &str,
    name: &str,
    owner_user_id: Uuid,
    admin_email: &str,
    admin_full_name: &str,
    admin_employee_code: Option<&str>,
) -> Result<LabStatusSummary, ApiError> {
    let mut tx = db
        .begin()
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    let created_at: (DateTime<Utc>,) = sqlx::query_as(
        r#"
        INSERT INTO public.tenants (
            id, code, name, status, plan_code, owner_user_id, settings_json
        )
        VALUES ($1, $2, $3, 'PENDING', 'TRIAL_6M', $4, '{"auto_lock_minutes":30,"require_2fa":false}'::jsonb)
        RETURNING created_at
        "#,
    )
    .bind(tenant_id)
    .bind(code)
    .bind(name)
    .bind(owner_user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique_or_db_err)?;

    let all_flags: Vec<&str> = PermissionFlag::ALL.iter().map(|f| f.as_str()).collect();
    let full_scoped = serde_json::json!({
        "iso2429_chapters": [1,2,3,4,5,6,7,8,9,10,11,12],
        "hiv_drawers": [1,2,3,4,5,6,7,8],
        "knowledge_mods": ["MOD-005","MOD-006","MOD-007","MOD-008","MOD-009","MOD-010"],
        "documents_editor": true
    });

    sqlx::query(
        r#"
        INSERT INTO public.users (
            id, tenant_id, email, employee_code, full_name, role,
            permission_flags, scoped_permissions, is_active
        )
        VALUES ($1, $2, $3, $4, $5, 'LAB_ADMIN', $6, $7, true)
        "#,
    )
    .bind(owner_user_id)
    .bind(tenant_id)
    .bind(admin_email)
    .bind(admin_employee_code)
    .bind(admin_full_name)
    .bind(&all_flags)
    .bind(&full_scoped)
    .execute(&mut *tx)
    .await
    .map_err(map_unique_or_db_err)?;

    tx.commit()
        .await
        .map_err(|_| ApiError::database_unavailable())?;

    Ok(LabStatusSummary {
        id: tenant_id,
        code: code.to_owned(),
        name: name.to_owned(),
        status: LabStatus::Pending,
        lab_code: LabStatus::Pending.lab_code(),
        plan_code: "TRIAL_6M".to_owned(),
        rejection_reason: None,
        created_at: created_at.0,
    })
}

/// Tra cứu trạng thái Lab tối giản theo `code` (công khai cho `/lab-status`, không lộ `SYSTEM`, UUID, gói cước).
pub(crate) async fn lookup_public_lab_status_by_code(
    db: &PgPool,
    code: &str,
) -> Result<Option<PublicLabStatusSummary>, ApiError> {
    type Row = (String, String, String, Option<String>);
    let row: Option<Row> = sqlx::query_as(
        r#"
        SELECT code, name, status, rejection_reason
        FROM public.tenants
        WHERE upper(code) = upper($1)
          AND upper(code) <> 'SYSTEM'
          AND deleted_at IS NULL
        "#,
    )
    .bind(code.trim())
    .fetch_optional(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    Ok(row.map(|r| {
        let status = LabStatus::from_code(&r.2).unwrap_or(LabStatus::Pending);
        PublicLabStatusSummary {
            code: r.0,
            name: r.1,
            status,
            lab_code: status.lab_code(),
            rejection_reason: if status == LabStatus::Rejected {
                r.3
            } else {
                None
            },
        }
    }))
}

/// Tra cứu trạng thái Lab theo `tenant_id` (khi gọi `/api/v1/auth/lab-status` kèm Bearer JWT).
pub(crate) async fn lookup_lab_status_by_id(
    db: &PgPool,
    tenant_id: Uuid,
) -> Result<Option<LabStatusSummary>, ApiError> {
    type Row = (
        Uuid,
        String,
        String,
        String,
        String,
        Option<String>,
        DateTime<Utc>,
    );
    let row: Option<Row> = sqlx::query_as(
        r#"
        SELECT id, code, name, status, plan_code, rejection_reason, created_at
        FROM public.tenants
        WHERE id = $1 AND deleted_at IS NULL
        "#,
    )
    .bind(tenant_id)
    .fetch_optional(db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    Ok(row.map(|r| {
        let status = LabStatus::from_code(&r.3).unwrap_or(LabStatus::Pending);
        LabStatusSummary {
            id: r.0,
            code: r.1,
            name: r.2,
            status,
            lab_code: status.lab_code(),
            plan_code: r.4,
            rejection_reason: r.5,
            created_at: r.6,
        }
    }))
}

fn map_unique_or_db_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err
        && db_err.code().as_deref() == Some("23505")
    {
        return ApiError::conflict("Dữ liệu bị trùng lặp (mã Lab, email hoặc mã nhân viên).");
    }
    ApiError::database_unavailable()
}
