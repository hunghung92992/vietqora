//! Tenant AI settings handlers; secrets are encrypted with AES-256-GCM and never serialized.
#![forbid(unsafe_code)]

use super::provider::build_provider;
pub use super::settings_types::{
    LabAiSettingsDto, Preset, TestReply, TestRequest, UpdateRequest, mask_api_key,
};
use super::settings_types::{parse_kind, presets};
use super::tenant_provider::TENANT_AI_KEY_AAD;
use crate::config::{AiConfig, DEFAULT_AI_DAILY_QUOTA};
use crate::state::AppState;
use axum::Json;
use axum::extract::{Extension, State};
use chrono::Utc;
use sqlx::Row;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, RoleCode, TenantContext};

pub(super) fn admin(ctx: &TenantContext) -> Result<(), ApiError> {
    if ctx.role == RoleCode::LabAdmin
        || (ctx.role == RoleCode::SuperAdmin && ctx.super_session_id.is_some())
    {
        Ok(())
    } else {
        Err(ApiError::forbidden())
    }
}

pub async fn get_settings(
    State(s): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<LabAiSettingsDto>, ApiError> {
    admin(&ctx)?;
    let mut tx = TenantTx::begin(&s.db, &ctx).await?;
    let row = sqlx::query(
        "SELECT mode,provider_preset,provider_kind,base_url,model,api_key_hint,api_key_enc,\
         daily_quota,oauth_connected_at,last_tested_at,last_test_ok \
         FROM public.tenant_ai_settings WHERE tenant_id=$1",
    )
    .bind(ctx.tenant_id)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|_| ApiError::internal())?;
    let dto = if let Some(r) = row {
        LabAiSettingsDto {
            mode: r.try_get("mode").map_err(|_| ApiError::internal())?,
            provider_preset: r
                .try_get("provider_preset")
                .map_err(|_| ApiError::internal())?,
            provider_kind: r
                .try_get("provider_kind")
                .map_err(|_| ApiError::internal())?,
            base_url: r.try_get("base_url").map_err(|_| ApiError::internal())?,
            model: r.try_get("model").map_err(|_| ApiError::internal())?,
            api_key_hint: r
                .try_get("api_key_hint")
                .map_err(|_| ApiError::internal())?,
            has_api_key: r
                .try_get::<Option<String>, _>("api_key_enc")
                .map_err(|_| ApiError::internal())?
                .is_some(),
            daily_quota: r.try_get("daily_quota").map_err(|_| ApiError::internal())?,
            oauth_connected_at: r
                .try_get("oauth_connected_at")
                .map_err(|_| ApiError::internal())?,
            last_tested_at: r
                .try_get("last_tested_at")
                .map_err(|_| ApiError::internal())?,
            last_test_ok: r
                .try_get("last_test_ok")
                .map_err(|_| ApiError::internal())?,
            system_ai_available: s.ai_provider.is_some(),
            presets: presets(),
        }
    } else {
        LabAiSettingsDto {
            mode: "SYSTEM_DEFAULT".into(),
            provider_preset: "gemini".into(),
            provider_kind: "gemini".into(),
            base_url: None,
            model: "gemini-2.5-flash".into(),
            api_key_hint: None,
            has_api_key: false,
            daily_quota: DEFAULT_AI_DAILY_QUOTA,
            oauth_connected_at: None,
            last_tested_at: None,
            last_test_ok: None,
            system_ai_available: s.ai_provider.is_some(),
            presets: presets(),
        }
    };
    let _ = tx.rollback().await;
    Ok(ApiResponse::ok(dto))
}

pub async fn put_settings(
    State(s): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<UpdateRequest>,
) -> Result<ApiResponse<LabAiSettingsDto>, ApiError> {
    admin(&ctx)?;
    if !matches!(
        req.mode.as_str(),
        "SYSTEM_DEFAULT" | "DISABLED" | "LAB_API_KEY" | "OPENROUTER_OAUTH"
    ) || !matches!(
        req.provider_preset.as_str(),
        "gemini" | "openai" | "openrouter" | "deepseek" | "groq" | "custom_openai"
    ) || !(1..=100_000).contains(&req.daily_quota)
    {
        return Err(ApiError::validation("Cấu hình Trợ lý AI không hợp lệ."));
    }
    let is_oauth = req.mode == "OPENROUTER_OAUTH";
    let is_active_key_mode = matches!(req.mode.as_str(), "LAB_API_KEY" | "OPENROUTER_OAUTH");
    let provider_preset = if is_oauth {
        "openrouter"
    } else {
        req.provider_preset.as_str()
    };
    let provider_kind = if is_oauth {
        "openai_compatible"
    } else {
        req.provider_kind.as_str()
    };
    let base = if is_oauth {
        Some(super::settings_oauth::OPENROUTER_BASE_URL.to_owned())
    } else if is_active_key_mode {
        req.base_url
            .as_deref()
            .filter(|u| !u.trim().is_empty())
            .map(|u| {
                crate::config_ai::validate_base_url(u, s.ai_allow_local_base_url)
                    .map_err(|_| ApiError::validation("Base URL không an toàn."))
            })
            .transpose()?
    } else {
        None
    };
    let kind = parse_kind(provider_kind)?;
    let raw_model = if is_oauth {
        super::settings_oauth::normalize_openrouter_model(Some(&req.model))
    } else {
        req.model.trim()
    };
    let model = if is_active_key_mode || !raw_model.is_empty() {
        crate::config_ai::validate_model(raw_model, kind)
            .map_err(|_| ApiError::validation("Model AI không hợp lệ."))?
    } else {
        "gemini-2.5-flash".to_owned()
    };
    let mut tx = TenantTx::begin(&s.db, &ctx).await?;
    let old: Option<String> =
        sqlx::query_scalar("SELECT api_key_enc FROM public.tenant_ai_settings WHERE tenant_id=$1")
            .bind(ctx.tenant_id)
            .fetch_optional(&mut **tx.tx_mut())
            .await
            .map_err(|_| ApiError::internal())?
            .flatten();
    let new_key = req
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|x| !x.is_empty());
    let has_new_key = !req.clear_api_key && new_key.is_some();
    let final_has_key = !req.clear_api_key && (new_key.is_some() || old.is_some());
    if matches!(req.mode.as_str(), "LAB_API_KEY" | "OPENROUTER_OAUTH") && !final_has_key {
        return Err(ApiError::validation(
            "Cần cung cấp hoặc giữ API Key hợp lệ cho chế độ đã chọn.",
        ));
    }
    let encrypted = if req.clear_api_key {
        None
    } else if let Some(key) = new_key {
        Some(s.totp.encrypt_scoped_secret(TENANT_AI_KEY_AAD, key)?)
    } else {
        old
    };
    let hint = if req.clear_api_key {
        None
    } else {
        new_key.map(mask_api_key)
    };
    sqlx::query(
        "INSERT INTO public.tenant_ai_settings(tenant_id,mode,provider_preset,provider_kind,base_url,model,api_key_enc,api_key_hint,daily_quota,updated_by) \
         VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) ON CONFLICT(tenant_id) DO UPDATE SET \
         mode=EXCLUDED.mode,provider_preset=EXCLUDED.provider_preset,provider_kind=EXCLUDED.provider_kind,\
         base_url=EXCLUDED.base_url,model=EXCLUDED.model,\
         api_key_enc=CASE WHEN $11 THEN NULL WHEN $12 THEN EXCLUDED.api_key_enc ELSE tenant_ai_settings.api_key_enc END,\
         api_key_hint=CASE WHEN $11 THEN NULL WHEN $12 THEN EXCLUDED.api_key_hint ELSE tenant_ai_settings.api_key_hint END,\
         daily_quota=EXCLUDED.daily_quota,updated_by=EXCLUDED.updated_by",
    )
    .bind(ctx.tenant_id).bind(&req.mode).bind(provider_preset).bind(provider_kind)
    .bind(&base).bind(&model).bind(encrypted).bind(&hint).bind(req.daily_quota)
    .bind(ctx.user_id).bind(req.clear_api_key).bind(has_new_key)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|_| ApiError::internal())?;
    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-AI".into(),
            action: "UPDATE_LAB_AI_SETTINGS".into(),
            is_high_risk: true,
            before_json: None,
            reason: None,
            ip_addr: None,
            created_at: Utc::now(),
            after_json: Some(serde_json::json!({
                "mode": req.mode, "provider_preset": provider_preset, "model": model,
                "daily_quota": req.daily_quota, "has_api_key": final_has_key, "api_key_hint": hint,
            })),
        },
    )
    .await?;
    tx.commit().await?;
    get_settings(State(s), Extension(ctx)).await
}

pub async fn test_settings(
    State(s): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<TestRequest>,
) -> Result<ApiResponse<TestReply>, ApiError> {
    admin(&ctx)?;
    let mut tx = TenantTx::begin(&s.db, &ctx).await?;
    let provider = if let Some(raw_key) = req
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
    {
        let kind = parse_kind(req.provider_kind.as_deref().unwrap_or("gemini"))?;
        let base_url = req
            .base_url
            .as_deref()
            .filter(|u| !u.trim().is_empty())
            .map(|u| {
                crate::config_ai::validate_base_url(u, s.ai_allow_local_base_url)
                    .map_err(|_| ApiError::validation("Base URL không an toàn."))
            })
            .transpose()?;
        let model = crate::config_ai::validate_model(
            req.model.as_deref().unwrap_or("gemini-2.5-flash"),
            kind,
        )
        .map_err(|_| ApiError::validation("Model AI không hợp lệ."))?;
        build_provider(&AiConfig {
            provider: kind,
            base_url,
            api_key: raw_key.to_owned(),
            model,
            daily_quota_per_tenant: DEFAULT_AI_DAILY_QUOTA,
        })?
    } else {
        super::tenant_provider::resolve_tenant_ai(&s, &mut tx)
            .await?
            .provider
            .ok_or_else(|| ApiError::validation("Chưa cấu hình nhà cung cấp AI để kiểm tra."))?
    };
    let started = std::time::Instant::now();
    let outcome = provider
        .complete(super::dto::LlmRequest {
            system_prompt: "Trả lời ngắn gọn: OK".into(),
            messages: vec![super::dto::LlmMessage {
                role: super::dto::LlmRole::User,
                content: "ping".into(),
                tool_call_id: None,
                tool_name: None,
                tool_calls: vec![],
            }],
            tools: vec![],
            max_output_tokens: 16,
        })
        .await;
    let ok = outcome.is_ok();
    let detail = match outcome {
        Ok(_) => "Kết nối thành công.".into(),
        Err(err) => err.detail,
    };
    sqlx::query("UPDATE public.tenant_ai_settings SET last_tested_at=now(),last_test_ok=$2 WHERE tenant_id=$1")
        .bind(ctx.tenant_id).bind(ok).execute(&mut **tx.tx_mut()).await.map_err(|_| ApiError::internal())?;
    tx.commit().await?;
    Ok(ApiResponse::ok(TestReply {
        ok,
        latency_ms: started.elapsed().as_millis(),
        detail,
    }))
}
