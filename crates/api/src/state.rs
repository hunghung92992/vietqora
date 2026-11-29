//! Trạng thái dùng chung giữa các handler.

use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::auth::JwksVerifier;
use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub jwks: JwksVerifier,
}

impl AppState {
    /// Tạo pool kết nối lười (lazy): máy chủ vẫn khởi động khi DB tạm thời
    /// chưa sẵn sàng; `/health` sẽ báo `503` thay vì làm sập tiến trình.
    pub fn from_config(config: &Config) -> Result<Self, sqlx::Error> {
        let db = PgPoolOptions::new()
            .max_connections(config.database_max_connections)
            .acquire_timeout(Duration::from_secs(5))
            .connect_lazy(&config.database_url)?;
        let jwks_url = config
            .supabase_jwks_url
            .clone()
            .unwrap_or_else(|| "http://127.0.0.1:54321/auth/v1/.well-known/jwks.json".to_owned());
        Ok(Self {
            db,
            jwks: JwksVerifier::new(jwks_url, Duration::from_secs(3600)),
        })
    }
}
