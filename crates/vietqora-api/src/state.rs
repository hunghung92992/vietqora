//! Trạng thái dùng chung giữa các handler Axum.

use std::time::Duration;

use sqlx::PgPool;
use vietqora_db::create_lazy_pool;
use vietqora_storage::StorageClient;

use crate::auth::JwksVerifier;
use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwks: JwksVerifier,
    pub storage: Option<StorageClient>,
}

impl AppState {
    /// Tạo `AppState` với pool kết nối lười (lazy): máy chủ vẫn khởi động khi DB
    /// tạm chưa sẵn sàng; `/health` trả `503` thay vì làm sập tiến trình.
    pub fn from_config(config: &Config) -> Result<Self, sqlx::Error> {
        let db = create_lazy_pool(&config.database_url, config.database_max_connections)?;
        let jwks_url = config
            .supabase_jwks_url
            .clone()
            .unwrap_or_else(|| "http://127.0.0.1:54321/auth/v1/.well-known/jwks.json".to_owned());
        let storage = config
            .storage
            .clone()
            .and_then(|cfg| StorageClient::new(cfg).ok());

        Ok(Self {
            db,
            jwks: JwksVerifier::new(jwks_url, Duration::from_secs(3600)),
            storage,
        })
    }
}
