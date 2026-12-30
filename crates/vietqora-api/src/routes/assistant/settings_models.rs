//! Dynamic model discovery & provider resolution for tenant AI settings.
#![forbid(unsafe_code)]

use std::sync::Arc;
use std::time::Duration;

use axum::Json;
use axum::extract::{Extension, State};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, ErrorCode, TenantContext};

use crate::config::{AiConfig, AiProviderKind, DEFAULT_AI_DAILY_QUOTA};
use crate::state::AppState;

use super::provider::{
    DEFAULT_GEMINI_BASE_URL, DEFAULT_OPENAI_BASE_URL, LlmProvider, build_provider,
    map_upstream_error, read_json_bounded,
};
use super::settings::admin;
pub(super) use super::settings_models_parse::{DiscoveredModel, normalize_model_for_kind};
use super::settings_models_parse::{
    parse_gemini_models_page, parse_openai_models, rank_and_dedup_gemini_models,
};
use super::settings_types::{TestRequest, parse_kind};
use super::tenant_provider::TENANT_AI_KEY_AAD;

const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const LIST_TIMEOUT: Duration = Duration::from_secs(15);
const MAX_GEMINI_PAGES: usize = 3;

#[derive(Deserialize, Default)]
pub struct ListModelsRequest {
    pub provider_kind: Option<String>,
    pub base_url: Option<String>,
    pub api_key: Option<String>,
}

#[derive(Serialize)]
pub struct ListModelsReply {
    pub models: Vec<DiscoveredModel>,
    pub source: String,
}

pub(super) async fn resolve_test_provider(
    s: &AppState,
    tx: &mut TenantTx<'_>,
    req: &TestRequest,
) -> Result<Arc<dyn LlmProvider>, ApiError> {
    if let Some(raw_key) = req
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
    {
        let kind = parse_kind(req.provider_kind.as_deref().unwrap_or("gemini"))?;
        let base_url = validate_optional_url(req.base_url.as_deref(), s.ai_allow_local_base_url)?;
        let raw_model =
            normalize_model_for_kind(req.model.as_deref().unwrap_or("gemini-2.5-flash"), kind);
        let model = crate::config_ai::validate_model(raw_model, kind)
            .map_err(|_| ApiError::validation("Model AI không hợp lệ."))?;
        return build_provider(
            &AiConfig {
                provider: kind,
                base_url,
                api_key: raw_key.to_owned(),
                model,
                daily_quota_per_tenant: DEFAULT_AI_DAILY_QUOTA,
            },
            s.ai_allow_local_base_url,
        );
    }
    if req.model.as_deref().is_some_and(|m| !m.trim().is_empty())
        && let Some((kind, saved_url, saved_key)) =
            load_saved_credentials(s, tx, req.provider_kind.as_deref()).await?
    {
        let base_url =
            match validate_optional_url(req.base_url.as_deref(), s.ai_allow_local_base_url)? {
                Some(u) => Some(u),
                None => saved_url,
            };
        let raw_model = normalize_model_for_kind(req.model.as_deref().unwrap_or(""), kind);
        let model = crate::config_ai::validate_model(raw_model, kind)
            .map_err(|_| ApiError::validation("Model AI không hợp lệ."))?;
        return build_provider(
            &AiConfig {
                provider: kind,
                base_url,
                api_key: saved_key,
                model,
                daily_quota_per_tenant: DEFAULT_AI_DAILY_QUOTA,
            },
            s.ai_allow_local_base_url,
        );
    }
    super::tenant_provider::resolve_tenant_ai(s, tx)
        .await?
        .provider
        .ok_or_else(|| ApiError::validation("Chưa cấu hình nhà cung cấp AI để kiểm tra."))
}

pub async fn list_models(
    State(s): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<ListModelsRequest>,
) -> Result<ApiResponse<ListModelsReply>, ApiError> {
    admin(&ctx)?;
    let mut tx = TenantTx::begin(&s.db, &ctx).await?;
    let (kind, base_url, api_key) = resolve_credentials(&s, &mut tx, &req).await?;
    let _ = tx.rollback().await;

    let (models, source) = match kind {
        AiProviderKind::Gemini => {
            let root = base_url.unwrap_or_else(|| DEFAULT_GEMINI_BASE_URL.to_owned());
            let client = crate::config_ai::build_pinned_ai_client(
                &root,
                s.ai_allow_local_base_url,
                CONNECT_TIMEOUT,
                LIST_TIMEOUT,
            )
            .await?;
            (
                fetch_gemini_models(&client, &root, &api_key).await?,
                "gemini",
            )
        }
        AiProviderKind::OpenAiCompatible => {
            let root = base_url.unwrap_or_else(|| DEFAULT_OPENAI_BASE_URL.to_owned());
            let client = crate::config_ai::build_pinned_ai_client(
                &root,
                s.ai_allow_local_base_url,
                CONNECT_TIMEOUT,
                LIST_TIMEOUT,
            )
            .await?;
            (
                fetch_openai_models(&client, &root, &api_key).await?,
                "openai_compatible",
            )
        }
    };
    Ok(ApiResponse::ok(ListModelsReply {
        models,
        source: source.to_owned(),
    }))
}

fn validate_optional_url(raw: Option<&str>, allow_local: bool) -> Result<Option<String>, ApiError> {
    raw.map(str::trim)
        .filter(|u| !u.is_empty())
        .map(|u| {
            crate::config_ai::validate_base_url(u, allow_local)
                .map_err(|_| ApiError::validation("Base URL không an toàn."))
        })
        .transpose()
}

async fn load_saved_credentials(
    s: &AppState,
    tx: &mut TenantTx<'_>,
    expected_kind: Option<&str>,
) -> Result<Option<(AiProviderKind, Option<String>, String)>, ApiError> {
    let row = sqlx::query(
        "SELECT provider_kind, base_url, api_key_enc FROM public.tenant_ai_settings \
         WHERE tenant_id = app.current_tenant_id()",
    )
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|_| ApiError::internal())?;
    let Some(row) = row else {
        return Ok(None);
    };
    let enc: Option<String> = row
        .try_get("api_key_enc")
        .map_err(|_| ApiError::internal())?;
    let Some(enc) = enc else {
        return Ok(None);
    };
    let saved_kind: String = row
        .try_get("provider_kind")
        .map_err(|_| ApiError::internal())?;
    if let Some(exp) = expected_kind
        && exp != saved_kind
    {
        return Ok(None);
    }
    let kind = parse_kind(&saved_kind)?;
    let raw_url: Option<String> = row.try_get("base_url").map_err(|_| ApiError::internal())?;
    let base_url = validate_optional_url(raw_url.as_deref(), s.ai_allow_local_base_url)?;
    let api_key = s.totp.decrypt_scoped_secret(TENANT_AI_KEY_AAD, &enc)?;
    Ok(Some((kind, base_url, api_key)))
}

async fn resolve_credentials(
    s: &AppState,
    tx: &mut TenantTx<'_>,
    req: &ListModelsRequest,
) -> Result<(AiProviderKind, Option<String>, String), ApiError> {
    if let Some(raw_key) = req
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|k| !k.is_empty())
    {
        let kind = parse_kind(req.provider_kind.as_deref().unwrap_or("gemini"))?;
        let base_url = validate_optional_url(req.base_url.as_deref(), s.ai_allow_local_base_url)?;
        return Ok((kind, base_url, raw_key.to_owned()));
    }
    if let Some((kind, saved_url, saved_key)) =
        load_saved_credentials(s, tx, req.provider_kind.as_deref()).await?
    {
        let base_url =
            match validate_optional_url(req.base_url.as_deref(), s.ai_allow_local_base_url)? {
                Some(u) => Some(u),
                None => saved_url,
            };
        return Ok((kind, base_url, saved_key));
    }
    Err(ApiError::validation(
        "Vui lòng dán API Key của nhà cung cấp này trước khi tải danh sách model.",
    ))
}

async fn fetch_gemini_models(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
) -> Result<Vec<DiscoveredModel>, ApiError> {
    let mut all = Vec::new();
    let mut page_token: Option<String> = None;
    for _ in 0..MAX_GEMINI_PAGES {
        let mut url = reqwest::Url::parse(&format!("{base_url}/models"))
            .map_err(|_| ApiError::validation("Base URL không hợp lệ."))?;
        {
            let mut pairs = url.query_pairs_mut();
            pairs.append_pair("pageSize", "200");
            if let Some(token) = page_token.as_deref() {
                pairs.append_pair("pageToken", token);
            }
        }
        let resp = client
            .get(url)
            .header("x-goog-api-key", api_key)
            .send()
            .await
            .map_err(|err| {
                tracing::warn!(error = %err.without_url(), "Lỗi tải danh sách model Gemini");
                ApiError::new(
                    ErrorCode::DatabaseUnavailable,
                    "Không kết nối được máy chủ Google Gemini để tải danh sách model.",
                )
            })?;
        let status = resp.status();
        if !status.is_success() {
            tracing::warn!(status = %status, "Gemini list models trả về mã lỗi");
            return Err(map_upstream_error(AiProviderKind::Gemini, status));
        }
        let body = read_json_bounded(resp).await?;
        all.extend(parse_gemini_models_page(&body));
        page_token = body
            .get("nextPageToken")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|t| !t.is_empty())
            .map(ToOwned::to_owned);
        if page_token.is_none() {
            break;
        }
    }
    Ok(rank_and_dedup_gemini_models(all))
}

async fn fetch_openai_models(
    client: &reqwest::Client,
    base_url: &str,
    api_key: &str,
) -> Result<Vec<DiscoveredModel>, ApiError> {
    let resp = client
        .get(format!("{base_url}/models"))
        .bearer_auth(api_key)
        .send()
        .await
        .map_err(|err| {
            tracing::warn!(error = %err.without_url(), "Lỗi tải danh sách model OpenAI-compatible");
            ApiError::new(
                ErrorCode::DatabaseUnavailable,
                "Không kết nối được nhà cung cấp AI để tải danh sách model.",
            )
        })?;
    let status = resp.status();
    if !status.is_success() {
        tracing::warn!(status = %status, "OpenAI-compatible list models trả về mã lỗi");
        return Err(map_upstream_error(AiProviderKind::OpenAiCompatible, status));
    }
    let body = read_json_bounded(resp).await?;
    Ok(parse_openai_models(&body))
}
