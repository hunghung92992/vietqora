//! Xác thực Scoped Bot Token Read-Only cho cầu nối IM / MCP (`MOD-AI` — Gói 3.2D).
//!
//! Pattern `edge_auth.rs`: kiểm tra prefix 12 byte ASCII -> `SECURITY DEFINER` lookup ->
//! so khớp SHA-256 constant-time (`subtle::ConstantTimeEq`) -> xác minh lại trong
//! `TenantTx::begin_repeatable_read` (`NOBYPASSRLS`) dưới ngữ cảnh tối thiểu `RoleCode::Viewer`.

use axum::extract::FromRequestParts;
use axum::http::{header, request::Parts};
use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use chrono::{DateTime, Utc};
use ring::rand::{SecureRandom, SystemRandom};
use sha2::{Digest, Sha256};
use subtle::ConstantTimeEq;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ErrorCode, LabStatus, RoleCode, ScopedPermissions, TenantContext};

use crate::state::AppState;

use super::quota::db_unavailable;

pub const TOKEN_PREFIX_LITERAL: &str = "vqbot_";
pub const TOKEN_PREFIX_LEN: usize = 12;
const TOKEN_RANDOM_BYTES: usize = 24;
const MAX_TOKEN_BYTES: usize = 128;

/// Ngữ cảnh đã xác thực từ Scoped IM/MCP Bot Token (cứng `RoleCode::Viewer`, 0 cờ quyền).
#[derive(Debug, Clone)]
pub struct ImBotAuth {
    pub ctx: TenantContext,
    pub token_id: Uuid,
    pub label: String,
    pub channel_hint: String,
}

/// Bộ khóa token mới phát sinh (chỉ trả `raw_token` đúng 1 lần khi tạo, tự ẩn trong `Debug`).
pub struct GeneratedImBotToken {
    pub raw_token: String,
    pub token_prefix: String,
    pub token_hash: String,
}

impl std::fmt::Debug for GeneratedImBotToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GeneratedImBotToken")
            .field("token_prefix", &self.token_prefix)
            .field("raw_token", &"<redacted>")
            .field("token_hash", &"<redacted>")
            .finish()
    }
}

#[derive(sqlx::FromRow)]
struct ImTokenCandidate {
    token_id: Uuid,
    tenant_id: Uuid,
    token_hash: String,
    status: String,
    expires_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct TenantStatusRow {
    status: String,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(sqlx::FromRow)]
struct VerifiedTokenRow {
    label: String,
    channel_hint: String,
}

/// Sinh Scoped Bot Token bằng CSPRNG (`ring::rand::SystemRandom`): `vqbot_` + 32 ký tự base64url.
pub fn generate_im_bot_token() -> Result<GeneratedImBotToken, ApiError> {
    let mut bytes = [0u8; TOKEN_RANDOM_BYTES];
    SystemRandom::new()
        .fill(&mut bytes)
        .map_err(|_| ApiError::internal())?;
    let raw_token = format!("{TOKEN_PREFIX_LITERAL}{}", URL_SAFE_NO_PAD.encode(bytes));
    let token_prefix = raw_token
        .get(..TOKEN_PREFIX_LEN)
        .ok_or_else(ApiError::internal)?
        .to_owned();
    let token_hash = hex::encode(Sha256::digest(raw_token.as_bytes()));
    Ok(GeneratedImBotToken {
        raw_token,
        token_prefix,
        token_hash,
    })
}

/// Trích xuất prefix đúng 12 byte ASCII in được bắt đầu bằng `vqbot_`, tuyệt đối không panic trên UTF-8.
pub fn im_token_prefix(token: &str) -> Option<&str> {
    if token.len() < TOKEN_PREFIX_LEN
        || token.len() > MAX_TOKEN_BYTES
        || !token.is_ascii()
        || !token.starts_with(TOKEN_PREFIX_LITERAL)
        || !token.bytes().all(|b| (0x21..=0x7e).contains(&b))
    {
        return None;
    }
    token.get(..TOKEN_PREFIX_LEN)
}

/// Xác thực bearer token của sidecar IM/MCP, không bao giờ tin tenant do client truyền.
pub async fn verify_im_bot_token(
    state: &AppState,
    auth_header: &str,
) -> Result<ImBotAuth, ApiError> {
    let token = auth_header
        .split_once(' ')
        .filter(|(scheme, _)| scheme.eq_ignore_ascii_case("bearer"))
        .map(|(_, value)| value.trim())
        .filter(|v| !v.is_empty())
        .ok_or_else(ApiError::unauthorized)?;
    let prefix = im_token_prefix(token).ok_or_else(ApiError::unauthorized)?;
    let candidates: Vec<ImTokenCandidate> = sqlx::query_as(
        "SELECT token_id, tenant_id, token_hash, status, expires_at \
         FROM app.lookup_ai_im_bot_tokens_by_token_prefix($1)",
    )
    .bind(prefix)
    .fetch_all(&state.db)
    .await
    .map_err(|e| db_unavailable("lookup_im_bot_token_prefix", e))?;

    let digest = hex::encode(Sha256::digest(token.as_bytes()));
    let mut matched: Option<ImTokenCandidate> = None;
    for c in candidates {
        if digest.as_bytes().ct_eq(c.token_hash.as_bytes()).unwrap_u8() == 1 {
            matched = Some(c);
        }
    }
    let candidate = matched.ok_or_else(ApiError::unauthorized)?;
    if candidate.status != "ACTIVE" || candidate.expires_at.is_some_and(|exp| exp <= Utc::now()) {
        return Err(ApiError::unauthorized());
    }

    let ctx = TenantContext {
        tenant_id: candidate.tenant_id,
        user_id: Uuid::nil(),
        role: RoleCode::Viewer,
        lab_status: LabStatus::Active,
        is_active: true,
        permission_flags: Vec::new(),
        scoped_permissions: ScopedPermissions::default(),
        super_session_id: None,
    };

    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    let tenant: Option<TenantStatusRow> =
        sqlx::query_as("SELECT status, deleted_at FROM public.tenants WHERE id = $1")
            .bind(ctx.tenant_id)
            .fetch_optional(&mut **tx.tx_mut())
            .await
            .map_err(|e| db_unavailable("verify_im_bot_tenant", e))?;
    let tenant = tenant.ok_or_else(ApiError::unauthorized)?;
    if tenant.status != "ACTIVE" || tenant.deleted_at.is_some() {
        let _ = tx.rollback().await;
        return Err(ApiError::new(
            ErrorCode::LabNotActive,
            "Phòng xét nghiệm không ở trạng thái hoạt động.",
        ));
    }

    // Kiểm tra status = 'ACTIVE' và hạn sử dụng theo đồng hồ PostgreSQL now() để tránh clock-skew.
    let row: Option<VerifiedTokenRow> = sqlx::query_as(
        "SELECT label, channel_hint FROM public.ai_im_bot_tokens \
         WHERE id = $1 AND tenant_id = $2 AND status = 'ACTIVE' \
           AND (expires_at IS NULL OR expires_at > now())",
    )
    .bind(candidate.token_id)
    .bind(ctx.tenant_id)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("verify_im_bot_token_rls", e))?;
    let _ = tx.rollback().await;

    let row = row.ok_or_else(ApiError::unauthorized)?;
    Ok(ImBotAuth {
        ctx,
        token_id: candidate.token_id,
        label: row.label,
        channel_hint: row.channel_hint,
    })
}

/// Cập nhật `last_used_at` fail-closed trong `TenantTx`; trả `401` nếu token vừa bị thu hồi/hết hạn.
pub async fn touch_token_last_used(tx: &mut TenantTx<'_>, token_id: Uuid) -> Result<(), ApiError> {
    let tenant_id = tx.tenant_id();
    let updated: bool = sqlx::query_scalar("SELECT app.touch_ai_im_bot_token_last_used($1, $2)")
        .bind(token_id)
        .bind(tenant_id)
        .fetch_one(&mut **tx.tx_mut())
        .await
        .map_err(|e| db_unavailable("touch_im_bot_token_last_used", e))?;
    if !updated {
        return Err(ApiError::unauthorized());
    }
    Ok(())
}

impl FromRequestParts<AppState> for ImBotAuth {
    type Rejection = ApiError;

    async fn from_request_parts(parts: &mut Parts, state: &AppState) -> Result<Self, ApiError> {
        let auth_header = parts
            .headers
            .get(header::AUTHORIZATION)
            .and_then(|v| v.to_str().ok())
            .ok_or_else(ApiError::unauthorized)?;
        verify_im_bot_token(state, auth_header).await
    }
}

#[cfg(test)]
mod tests {
    use super::{TOKEN_PREFIX_LEN, generate_im_bot_token, im_token_prefix};

    #[test]
    fn generated_token_has_expected_format_and_entropy() {
        let a = generate_im_bot_token().expect("generate token a");
        let b = generate_im_bot_token().expect("generate token b");
        assert!(
            a.raw_token.starts_with("vqbot_") && a.raw_token.len() == 38 && a.raw_token.is_ascii()
        );
        assert_eq!(
            (a.token_prefix.len(), a.token_hash.len()),
            (TOKEN_PREFIX_LEN, 64)
        );
        assert_ne!(a.raw_token, b.raw_token);
        assert_eq!(im_token_prefix(&a.raw_token), Some(a.token_prefix.as_str()));
    }

    #[test]
    fn non_ascii_and_malformed_tokens_are_rejected_without_panicking() {
        assert_eq!(im_token_prefix("short"), None);
        assert_eq!(im_token_prefix("other_1234567890"), None);
        assert_eq!(im_token_prefix("vqbot_tiếngViệt🔥1234"), None);
        assert_eq!(im_token_prefix("vqbot_12345 "), None);
        assert_eq!(im_token_prefix("vqbot_123456"), Some("vqbot_123456"));
    }
}
