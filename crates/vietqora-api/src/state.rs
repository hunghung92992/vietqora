//! Trạng thái dùng chung giữa các handler Axum.

use std::sync::Arc;
use std::time::Duration;

use sqlx::PgPool;
use tokio::sync::broadcast;
use uuid::Uuid;
use vietqora_db::create_lazy_pool;
use vietqora_storage::StorageClient;

use crate::auth::{AuthSecurityStore, GoTrueClient, JwksVerifier, TotpCrypto};
use crate::config::{Config, DEFAULT_AI_DAILY_QUOTA};
use crate::routes::assistant::provider::{LlmProvider, build_provider};
use crate::security_mw::RateLimiter;
use crate::trusted_proxy::TrustedProxyNet;

#[derive(Debug, Clone, serde::Serialize)]
pub struct AlertEvent {
    pub tenant_id: Uuid,
    pub event_type: String,
    pub payload: serde_json::Value,
}

#[derive(Clone)]
pub struct AlertEventHub {
    sender: broadcast::Sender<AlertEvent>,
}

impl AlertEventHub {
    pub fn new(capacity: usize) -> Self {
        let (sender, _) = broadcast::channel(capacity.max(16));
        Self { sender }
    }

    pub fn subscribe(&self) -> broadcast::Receiver<AlertEvent> {
        self.sender.subscribe()
    }

    pub fn publish(&self, event: AlertEvent) {
        let _ = self.sender.send(event);
    }
}

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwks: JwksVerifier,
    pub gotrue: GoTrueClient,
    pub totp: TotpCrypto,
    pub auth_security: AuthSecurityStore,
    pub storage: Option<StorageClient>,
    pub ai_provider: Option<Arc<dyn LlmProvider>>,
    pub ai_daily_quota: i32,
    pub ai_allow_local_base_url: bool,
    pub cookie_secure: bool,
    pub trusted_proxy_ips: Arc<Vec<TrustedProxyNet>>,
    pub rate_limiter: Arc<RateLimiter>,
    pub alert_events: AlertEventHub,
}

impl AppState {
    /// Tạo `AppState` với pool kết nối lười (lazy): máy chủ vẫn khởi động khi DB
    /// tạm chưa sẵn sàng; `/health` trả `503` thay vì làm sập tiến trình.
    pub fn from_config(config: &Config) -> Result<Self, sqlx::Error> {
        let db = create_lazy_pool(&config.database_url, config.database_max_connections)?;
        let supabase_url = config
            .supabase_url
            .clone()
            .unwrap_or_else(|| "http://127.0.0.1:54321".to_owned());
        let jwks_url = config.supabase_jwks_url.clone().unwrap_or_else(|| {
            format!(
                "{}/auth/v1/.well-known/jwks.json",
                supabase_url.trim_end_matches('/')
            )
        });
        let gotrue = GoTrueClient::new(
            supabase_url.clone(),
            config.supabase_publishable_key.clone(),
            config.supabase_secret_key.clone(),
        );
        let totp = match config.totp_enc_key.as_deref() {
            Some(raw) => TotpCrypto::from_raw_key(raw),
            None => TotpCrypto::dev_fallback(),
        };
        let storage = config
            .storage
            .clone()
            .and_then(|cfg| match StorageClient::new(cfg) {
                Ok(client) => Some(client),
                Err(err) => {
                    tracing::warn!(error = %err, "Không khởi tạo được StorageClient S3");
                    None
                }
            });
        let (ai_provider, ai_daily_quota) = match config.ai.as_ref() {
            Some(ai_cfg) => match build_provider(ai_cfg) {
                Ok(provider) => (Some(provider), ai_cfg.daily_quota_per_tenant),
                Err(err) => {
                    tracing::warn!(error = %err, "Không khởi tạo được LlmProvider");
                    (None, ai_cfg.daily_quota_per_tenant)
                }
            },
            None => (None, DEFAULT_AI_DAILY_QUOTA),
        };
        let cookie_secure = !config.app_env.eq_ignore_ascii_case("development")
            && !config.app_env.eq_ignore_ascii_case("test");

        let expected_issuer = Some(format!("{}/auth/v1", supabase_url.trim_end_matches('/')));
        let jwks =
            JwksVerifier::new_with_issuer(jwks_url, Duration::from_secs(3600), expected_issuer)
                .map_err(|e| {
                    sqlx::Error::Configuration(Box::new(std::io::Error::other(format!(
                        "JWKS verifier init: {e}"
                    ))))
                })?;

        Ok(Self {
            db,
            jwks,
            gotrue,
            totp,
            auth_security: AuthSecurityStore::new(),
            storage,
            ai_provider,
            ai_daily_quota,
            ai_allow_local_base_url: config.app_env.eq_ignore_ascii_case("development")
                || config.app_env.eq_ignore_ascii_case("test"),
            cookie_secure,
            trusted_proxy_ips: Arc::new(config.trusted_proxy_ips.clone()),
            rate_limiter: Arc::new(RateLimiter::from_override(config.rate_limit_max_per_min)),
            alert_events: AlertEventHub::new(256),
        })
    }

    /// Ghi đè `LlmProvider` và hạn mức ngày cho kiểm thử tự động offline.
    pub fn with_ai_provider(
        mut self,
        provider: Option<Arc<dyn LlmProvider>>,
        daily_quota: i32,
    ) -> Self {
        self.ai_provider = provider;
        self.ai_daily_quota = daily_quota;
        self
    }
}
