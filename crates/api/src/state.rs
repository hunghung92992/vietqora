//! Trạng thái dùng chung giữa các handler.

use std::time::Duration;

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;

use crate::config::Config;

#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
}

impl AppState {
    /// Tạo pool kết nối lười (lazy): máy chủ vẫn khởi động khi DB tạm thời
    /// chưa sẵn sàng; `/health` sẽ báo `503` thay vì làm sập tiến trình.
    pub fn from_config(config: &Config) -> Result<Self, sqlx::Error> {
        let db = PgPoolOptions::new()
            .max_connections(config.database_max_connections)
            .acquire_timeout(Duration::from_secs(5))
            .connect_lazy(&config.database_url)?;
        Ok(Self { db })
    }
}
