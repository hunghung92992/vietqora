//! Cấu hình runtime đọc từ biến môi trường (nạp `.env` bằng `dotenvy` lúc chạy).
//!
//! Chỉ đọc theo tên biến chuẩn trong `.env.example`, tuyệt đối không hardcode bí mật.

use std::net::SocketAddr;

use vietqora_storage::StorageConfig;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ConfigError {
    #[error("thiếu biến môi trường bắt buộc `{0}`")]
    Missing(&'static str),
    #[error("biến môi trường `{name}` không hợp lệ: {reason}")]
    Invalid { name: &'static str, reason: String },
}

#[derive(Clone, PartialEq, Eq)]
pub struct Config {
    pub app_env: String,
    pub database_url: String,
    pub bind_addr: SocketAddr,
    pub supabase_url: Option<String>,
    pub supabase_jwks_url: Option<String>,
    pub storage: Option<StorageConfig>,
    pub cors_allowed_origins: Vec<String>,
    pub database_max_connections: u32,
    pub rust_log: String,
}

// Không in `database_url` hoặc khóa S3 ra log.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("app_env", &self.app_env)
            .field("database_url", &"<redacted>")
            .field("bind_addr", &self.bind_addr)
            .field("supabase_url", &self.supabase_url)
            .field("supabase_jwks_url", &self.supabase_jwks_url)
            .field("storage", &self.storage)
            .field("cors_allowed_origins", &self.cors_allowed_origins)
            .field("database_max_connections", &self.database_max_connections)
            .field("rust_log", &self.rust_log)
            .finish()
    }
}

const DEFAULT_ENV: &str = "development";
const DEFAULT_HOST: &str = "127.0.0.1";
const DEFAULT_PORT: u16 = 3000;
const DEFAULT_CORS: &str = "http://localhost:5173,http://127.0.0.1:5173";
const DEFAULT_MAX_CONNECTIONS: u32 = 10;
const DEFAULT_RUST_LOG: &str = "info,tower_http=info,sqlx=warn";
const DEFAULT_S3_REGION: &str = "local";

impl Config {
    /// Nạp `.env` (nếu có, không ghi đè biến đã đặt sẵn) rồi đọc cấu hình.
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Đọc cấu hình từ hàm tra cứu tùy ý (tiện cho unit test).
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        let var = |name: &str| get(name).filter(|s| !s.trim().is_empty());

        let database_url = var("DATABASE_URL").ok_or(ConfigError::Missing("DATABASE_URL"))?;
        let app_env = var("APP_ENV").unwrap_or_else(|| DEFAULT_ENV.to_owned());

        let host = var("APP_HOST").unwrap_or_else(|| DEFAULT_HOST.to_owned());
        let port: u16 = match var("APP_PORT") {
            Some(p) => p
                .parse()
                .map_err(|e: std::num::ParseIntError| ConfigError::Invalid {
                    name: "APP_PORT",
                    reason: e.to_string(),
                })?,
            None => DEFAULT_PORT,
        };
        let bind_addr: SocketAddr =
            format!("{host}:{port}")
                .parse()
                .map_err(|e: std::net::AddrParseError| ConfigError::Invalid {
                    name: "APP_HOST",
                    reason: e.to_string(),
                })?;

        let supabase_url = var("SUPABASE_URL");
        let supabase_jwks_url = var("SUPABASE_JWKS_URL");

        let storage = match (
            var("S3_ENDPOINT"),
            var("S3_ACCESS_KEY"),
            var("S3_SECRET_KEY"),
        ) {
            (Some(endpoint), Some(access_key), Some(secret_key)) => {
                let region = var("S3_REGION").unwrap_or_else(|| DEFAULT_S3_REGION.to_owned());
                let mut cfg = StorageConfig::new(endpoint, region, access_key, secret_key);
                if let Some(bucket) = var("S3_BUCKET") {
                    cfg.bucket = bucket;
                }
                Some(cfg)
            }
            _ => None,
        };

        let cors_allowed_origins = var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|| DEFAULT_CORS.to_owned())
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();

        let database_max_connections = match var("DATABASE_MAX_CONNECTIONS") {
            Some(v) => v
                .parse()
                .map_err(|e: std::num::ParseIntError| ConfigError::Invalid {
                    name: "DATABASE_MAX_CONNECTIONS",
                    reason: e.to_string(),
                })?,
            None => DEFAULT_MAX_CONNECTIONS,
        };

        let rust_log = var("RUST_LOG").unwrap_or_else(|| DEFAULT_RUST_LOG.to_owned());

        Ok(Self {
            app_env,
            database_url,
            bind_addr,
            supabase_url,
            supabase_jwks_url,
            storage,
            cors_allowed_origins,
            database_max_connections,
            rust_log,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |k| m.get(k).cloned()
    }

    #[test]
    fn requires_database_url() {
        assert_eq!(
            Config::from_lookup(lookup(&[])).unwrap_err(),
            ConfigError::Missing("DATABASE_URL")
        );
        assert_eq!(
            Config::from_lookup(lookup(&[("DATABASE_URL", "   ")])).unwrap_err(),
            ConfigError::Missing("DATABASE_URL")
        );
    }

    #[test]
    fn defaults_and_optional_s3_config() {
        let c = Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://x")])).unwrap();
        assert_eq!(c.app_env, "development");
        assert_eq!(c.bind_addr.to_string(), "127.0.0.1:3000");
        assert_eq!(c.storage, None);

        let with_s3 = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("S3_ENDPOINT", "http://127.0.0.1:54321/storage/v1/s3"),
            ("S3_ACCESS_KEY", "ak"),
            ("S3_SECRET_KEY", "sk"),
            ("S3_REGION", "local"),
        ]))
        .unwrap();
        assert!(with_s3.storage.is_some());
    }

    #[test]
    fn debug_redacts_secrets() {
        let c = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://u:db_secret@h/db"),
            ("S3_ENDPOINT", "http://127.0.0.1:54321/storage/v1/s3"),
            ("S3_ACCESS_KEY", "ak_hidden"),
            ("S3_SECRET_KEY", "sk_hidden"),
        ]))
        .unwrap();
        let dbg = format!("{c:?}");
        assert!(!dbg.contains("db_secret"));
        assert!(!dbg.contains("ak_hidden"));
        assert!(!dbg.contains("sk_hidden"));
    }
}
