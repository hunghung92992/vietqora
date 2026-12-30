//! Resolve the effective AI provider for the active tenant.
#![forbid(unsafe_code)]

use std::sync::Arc;

use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;

use crate::config::{AiConfig, AiProviderKind};
use crate::routes::assistant::provider::{LlmProvider, build_provider};
use crate::state::AppState;

pub const TENANT_AI_KEY_AAD: &[u8] = b"vietqora:tenant_ai_key:v1";

pub struct ResolvedTenantAi {
    pub provider: Option<Arc<dyn LlmProvider>>,
    pub daily_quota: i32,
    #[allow(dead_code)]
    pub mode: String,
}

pub async fn resolve_tenant_ai(
    state: &AppState,
    tx: &mut TenantTx<'_>,
) -> Result<ResolvedTenantAi, ApiError> {
    let row = sqlx::query(
        "SELECT mode, provider_kind, base_url, model, api_key_enc, daily_quota \
         FROM public.tenant_ai_settings WHERE tenant_id = app.current_tenant_id()",
    )
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|_| ApiError::internal())?;
    let Some(row) = row else {
        return Ok(ResolvedTenantAi {
            provider: state.ai_provider.clone(),
            daily_quota: state.ai_daily_quota,
            mode: "SYSTEM_DEFAULT".into(),
        });
    };
    let mode: String = row.try_get("mode").map_err(|_| ApiError::internal())?;
    let quota: i32 = row
        .try_get("daily_quota")
        .map_err(|_| ApiError::internal())?;
    if mode == "DISABLED" {
        return Ok(ResolvedTenantAi {
            provider: None,
            daily_quota: 0,
            mode,
        });
    }
    if mode == "SYSTEM_DEFAULT" {
        return Ok(ResolvedTenantAi {
            provider: state.ai_provider.clone(),
            daily_quota: state.ai_daily_quota,
            mode,
        });
    }
    let encrypted: Option<String> = row
        .try_get("api_key_enc")
        .map_err(|_| ApiError::internal())?;
    let Some(encrypted) = encrypted else {
        return Ok(ResolvedTenantAi {
            provider: None,
            daily_quota: quota,
            mode,
        });
    };
    let api_key = state
        .totp
        .decrypt_scoped_secret(TENANT_AI_KEY_AAD, &encrypted)?;
    let kind: String = row
        .try_get("provider_kind")
        .map_err(|_| ApiError::internal())?;
    let provider = match kind.as_str() {
        "gemini" => AiProviderKind::Gemini,
        "openai_compatible" => AiProviderKind::OpenAiCompatible,
        _ => return Err(ApiError::internal()),
    };
    let raw_url: Option<String> = row.try_get("base_url").map_err(|_| ApiError::internal())?;
    let base_url = raw_url
        .as_deref()
        .filter(|u| !u.trim().is_empty())
        .map(|u| {
            crate::config_ai::validate_base_url(u, state.ai_allow_local_base_url)
                .map_err(|_| ApiError::validation("Base URL không an toàn."))
        })
        .transpose()?;
    let raw_model: String = row.try_get("model").map_err(|_| ApiError::internal())?;
    let model = crate::config_ai::validate_model(&raw_model, provider)
        .map_err(|_| ApiError::validation("Model AI không hợp lệ."))?;
    let config = AiConfig {
        provider,
        base_url,
        api_key,
        model,
        daily_quota_per_tenant: quota,
    };
    Ok(ResolvedTenantAi {
        provider: Some(build_provider(&config, state.ai_allow_local_base_url)?),
        daily_quota: quota,
        mode,
    })
}
