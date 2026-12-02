//! Khởi tạo pool SQLx PostgreSQL và kiểm tra sống (`SELECT 1`).

use std::time::{Duration, Instant};

use sqlx::PgPool;
use sqlx::postgres::PgPoolOptions;
use vietqora_domain::ApiError;

/// Tạo pool kết nối lười (lazy): máy chủ vẫn khởi động khi DB tạm thời chưa sẵn sàng;
/// endpoint `/health` sẽ trả `503 DATABASE_UNAVAILABLE` thay vì sập tiến trình.
pub fn create_lazy_pool(database_url: &str, max_connections: u32) -> Result<PgPool, sqlx::Error> {
    PgPoolOptions::new()
        .max_connections(max_connections)
        .acquire_timeout(Duration::from_secs(5))
        .connect_lazy(database_url)
}

/// Thực thi `SELECT 1` và trả về độ trễ (ms).
pub async fn health_check(db: &PgPool) -> Result<u128, ApiError> {
    let started = Instant::now();
    let val = sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(db)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    if val != 1 {
        return Err(ApiError::database_unavailable());
    }
    Ok(started.elapsed().as_millis())
}
