//! Cấu hình runtime đọc từ biến môi trường (nạp `.env` bằng `dotenvy` lúc chạy).
//!
//! Biến sử dụng (không có bí mật nào được hardcode):
//! - `APP_ENV` (mặc định `development`) — môi trường chạy.
//! - `APP_HOST` (mặc định `127.0.0.1`), `APP_PORT` (mặc định `3000`).
//! - `DATABASE_URL` (bắt buộc) — chuỗi kết nối PostgreSQL.
//! - `SUPABASE_URL`, `SUPABASE_JWKS_URL` — tùy chọn, dùng ở bước xác thực JWT.
//! - `CORS_ALLOWED_ORIGINS` — danh sách origin, phân tách bằng dấu phẩy
//!   (mặc định `http://localhost:5173,http://127.0.0.1:5173` cho Vite dev).
//! - `DATABASE_MAX_CONNECTIONS` (mặc định `10`).
//! - `RUST_LOG` — bộ lọc log của `tracing-subscriber`
//!   (mặc định `info,tower_http=info,sqlx=warn`).

use std::net::SocketAddr;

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
    pub cors_allowed_origins: Vec<String>,
    pub database_max_connections: u32,
    pub rust_log: String,
}

// Không in `database_url` (có thể chứa mật khẩu) ra log.
impl std::fmt::Debug for Config {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Config")
            .field("app_env", &self.app_env)
            .field("database_url", &"<redacted>")
            .field("bind_addr", &self.bind_addr)
            .field("supabase_url", &self.supabase_url)
            .field("supabase_jwks_url", &self.supabase_jwks_url)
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

impl Config {
    /// Nạp `.env` (nếu có, không ghi đè biến đã đặt sẵn) rồi đọc cấu hình.
    pub fn from_env() -> Result<Self, ConfigError> {
        let _ = dotenvy::dotenv();
        Self::from_lookup(|k| std::env::var(k).ok())
    }

    /// Đọc cấu hình từ hàm tra cứu tùy ý (tiện cho unit test).
    pub fn from_lookup(get: impl Fn(&str) -> Option<String>) -> Result<Self, ConfigError> {
        // Giá trị rỗng được coi như không đặt (tránh `APP_HOST=` làm hỏng bind addr).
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
    fn defaults() {
        let c = Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://x")])).unwrap();
        assert_eq!(c.app_env, "development");
        assert_eq!(c.bind_addr.to_string(), "127.0.0.1:3000");
        assert_eq!(c.supabase_url, None);
        assert_eq!(c.supabase_jwks_url, None);
        assert_eq!(c.cors_allowed_origins.len(), 2);
        assert_eq!(c.database_max_connections, 10);
        assert_eq!(c.rust_log, DEFAULT_RUST_LOG);
    }

    #[test]
    fn reads_all_project_env_names() {
        let c = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("APP_HOST", "0.0.0.0"),
            ("APP_PORT", "8080"),
            ("DATABASE_URL", "postgres://x"),
            ("SUPABASE_URL", "http://127.0.0.1:54321"),
            ("SUPABASE_JWKS_URL", "http://127.0.0.1:54321/auth/v1/.well-known/jwks.json"),
            ("CORS_ALLOWED_ORIGINS", "https://a.vn, https://b.vn"),
            ("DATABASE_MAX_CONNECTIONS", "25"),
            ("RUST_LOG", "debug"),
        ]))
        .unwrap();
        assert_eq!(c.app_env, "production");
        assert_eq!(c.bind_addr.to_string(), "0.0.0.0:8080");
        assert_eq!(
            c.supabase_url.as_deref(),
            Some("http://127.0.0.1:54321")
        );
        assert_eq!(
            c.supabase_jwks_url.as_deref(),
            Some("http://127.0.0.1:54321/auth/v1/.well-known/jwks.json")
        );
        assert_eq!(
            c.cors_allowed_origins,
            vec!["https://a.vn".to_owned(), "https://b.vn".to_owned()]
        );
        assert_eq!(c.database_max_connections, 25);
        assert_eq!(c.rust_log, "debug");
    }

    #[test]
    fn empty_optional_values_fall_back_or_none() {
        let c = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("APP_ENV", ""),
            ("SUPABASE_URL", "  "),
            ("RUST_LOG", ""),
        ]))
        .unwrap();
        assert_eq!(c.app_env, "development");
        assert_eq!(c.supabase_url, None);
        assert_eq!(c.rust_log, DEFAULT_RUST_LOG);
    }

    #[test]
    fn invalid_port() {
        let e = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("APP_PORT", "abc"),
        ]))
        .unwrap_err();
        assert!(matches!(
            e,
            ConfigError::Invalid {
                name: "APP_PORT",
                ..
            }
        ));
    }

    #[test]
    fn debug_redacts_database_url() {
        let c =
            Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://u:secret@h/db")])).unwrap();
        assert!(!format!("{c:?}").contains("secret"));
    }
}
