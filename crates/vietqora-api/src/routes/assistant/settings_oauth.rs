//! OpenRouter OAuth PKCE code exchange with bounded response and redirect disabled.
#![forbid(unsafe_code)]

use super::settings::{LabAiSettingsDto, admin, mask_api_key};
use super::tenant_provider::TENANT_AI_KEY_AAD;
use crate::config::AiProviderKind;
use crate::state::AppState;
use axum::Json;
use axum::extract::{Extension, State};
use chrono::Utc;
use serde::Deserialize;
use serde_json::Value;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

#[derive(Deserialize)]
pub struct ExchangeRequest {
    pub code: String,
    pub code_verifier: String,
    pub model: Option<String>,
    pub daily_quota: Option<i32>,
}

const MAX_BODY: usize = 64 * 1024;
pub(super) const OPENROUTER_BASE_URL: &str = "https://openrouter.ai/api/v1";
const DEFAULT_OPENROUTER_MODEL: &str = "google/gemini-2.5-flash";

pub(super) fn normalize_openrouter_model(raw: Option<&str>) -> &str {
    match raw.map(str::trim).filter(|m| !m.is_empty()) {
        Some(m) if m.contains('/') => m,
        _ => DEFAULT_OPENROUTER_MODEL,
    }
}

pub async fn exchange(
    State(s): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<ExchangeRequest>,
) -> Result<ApiResponse<LabAiSettingsDto>, ApiError> {
    admin(&ctx)?;
    let code = req.code.trim();
    let verifier = req.code_verifier.trim();
    if code.is_empty()
        || code.len() > 4096
        || !(43..=128).contains(&verifier.len())
        || !verifier
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~'))
    {
        return Err(ApiError::validation("Mã OAuth PKCE không hợp lệ."));
    }
    let raw_model = normalize_openrouter_model(req.model.as_deref());
    let model = crate::config_ai::validate_model(raw_model, AiProviderKind::OpenAiCompatible)
        .map_err(|_| ApiError::validation("Model OpenRouter không hợp lệ."))?;
    let quota = req.daily_quota.unwrap_or(100).clamp(1, 100_000);

    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(10))
        .redirect(reqwest::redirect::Policy::none())
        .build()
        .map_err(|_| ApiError::internal())?;
    let response = client
        .post("https://openrouter.ai/api/v1/auth/keys")
        .json(&serde_json::json!({
            "code": code,
            "code_verifier": verifier,
            "code_challenge_method": "S256",
        }))
        .send()
        .await
        .map_err(|_| {
            ApiError::new(
                vietqora_domain::ErrorCode::DatabaseUnavailable,
                "Không kết nối được OpenRouter.",
            )
        })?;
    if !response.status().is_success() {
        return Err(ApiError::validation(
            "OpenRouter từ chối đổi mã OAuth PKCE.",
        ));
    }
    if response
        .content_length()
        .is_some_and(|n| n > MAX_BODY as u64)
    {
        return Err(ApiError::internal());
    }
    let mut bytes = Vec::new();
    let mut stream = response;
    while let Some(chunk) = stream.chunk().await.map_err(|_| ApiError::internal())? {
        if bytes.len().saturating_add(chunk.len()) > MAX_BODY {
            return Err(ApiError::internal());
        }
        bytes.extend_from_slice(&chunk);
    }
    let value: Value = serde_json::from_slice(&bytes).map_err(|_| ApiError::internal())?;
    let key = value
        .get("key")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|v| !v.is_empty())
        .ok_or_else(ApiError::internal)?;
    let encrypted = s.totp.encrypt_scoped_secret(TENANT_AI_KEY_AAD, key)?;
    let hint = mask_api_key(key);

    let mut tx = TenantTx::begin(&s.db, &ctx).await?;
    sqlx::query(
        "INSERT INTO public.tenant_ai_settings(\
            tenant_id,mode,provider_preset,provider_kind,base_url,model,\
            api_key_enc,api_key_hint,daily_quota,oauth_connected_at,updated_by\
         ) VALUES($1,'OPENROUTER_OAUTH','openrouter','openai_compatible',$2,$3,$4,$5,$6,now(),$7) \
         ON CONFLICT(tenant_id) DO UPDATE SET \
            mode=EXCLUDED.mode,provider_preset=EXCLUDED.provider_preset,\
            provider_kind=EXCLUDED.provider_kind,base_url=EXCLUDED.base_url,\
            model=EXCLUDED.model,api_key_enc=EXCLUDED.api_key_enc,\
            api_key_hint=EXCLUDED.api_key_hint,daily_quota=EXCLUDED.daily_quota,\
            oauth_connected_at=now(),updated_by=EXCLUDED.updated_by",
    )
    .bind(ctx.tenant_id)
    .bind(OPENROUTER_BASE_URL)
    .bind(&model)
    .bind(encrypted)
    .bind(&hint)
    .bind(quota)
    .bind(ctx.user_id)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|_| ApiError::internal())?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-AI".into(),
            action: "CONNECT_LAB_AI_OAUTH".into(),
            is_high_risk: true,
            before_json: None,
            after_json: Some(serde_json::json!({
                "provider_preset": "openrouter",
                "mode": "OPENROUTER_OAUTH",
                "model": model,
                "api_key_hint": hint,
            })),
            reason: None,
            ip_addr: None,
            created_at: Utc::now(),
        },
    )
    .await?;
    tx.commit().await?;
    super::settings::get_settings(State(s), Extension(ctx)).await
}

#[cfg(test)]
mod tests {
    use super::normalize_openrouter_model;

    #[test]
    fn openrouter_model_requires_vendor_prefix_or_defaults() {
        assert_eq!(
            normalize_openrouter_model(Some("gemini-2.5-flash")),
            "google/gemini-2.5-flash"
        );
        assert_eq!(normalize_openrouter_model(None), "google/gemini-2.5-flash");
        assert_eq!(
            normalize_openrouter_model(Some("openrouter/free")),
            "openrouter/free"
        );
    }
}
