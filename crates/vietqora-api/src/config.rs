//! Cấu hình runtime đọc từ biến môi trường (nạp `.env` bằng `dotenvy` lúc chạy).
//!
//! Chỉ đọc theo tên biến chuẩn trong `.env.example`, tuyệt đối không hardcode bí mật.

use std::net::SocketAddr;

use vietqora_storage::StorageConfig;

pub use crate::config_ai::{AiConfig, AiProviderKind, DEFAULT_AI_DAILY_QUOTA};
use crate::trusted_proxy::TrustedProxyNet;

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
    pub supabase_publishable_key: Option<String>,
    pub supabase_secret_key: Option<String>,
    pub supabase_jwks_url: Option<String>,
    pub totp_enc_key: Option<String>,
    pub storage: Option<StorageConfig>,
    pub ai: Option<AiConfig>,
    pub cors_allowed_origins: Vec<String>,
    pub trusted_proxy_ips: Vec<TrustedProxyNet>,
    pub rate_limit_max_per_min: Option<usize>,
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
            .field(
                "supabase_publishable_key",
                &self.supabase_publishable_key.as_ref().map(|_| "<redacted>"),
            )
            .field(
                "supabase_secret_key",
                &self.supabase_secret_key.as_ref().map(|_| "<redacted>"),
            )
            .field("supabase_jwks_url", &self.supabase_jwks_url)
            .field(
                "totp_enc_key",
                &self.totp_enc_key.as_ref().map(|_| "<redacted>"),
            )
            .field("storage", &self.storage)
            .field("ai", &self.ai)
            .field("cors_allowed_origins", &self.cors_allowed_origins)
            .field("trusted_proxy_ips", &self.trusted_proxy_ips)
            .field("rate_limit_max_per_min", &self.rate_limit_max_per_min)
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
        let supabase_publishable_key =
            var("SUPABASE_PUBLISHABLE_KEY").or_else(|| var("SUPABASE_ANON_KEY"));
        let supabase_secret_key =
            var("SUPABASE_SECRET_KEY").or_else(|| var("SUPABASE_SERVICE_ROLE_KEY"));
        let supabase_jwks_url = var("SUPABASE_JWKS_URL");
        let totp_enc_key = var("TOTP_ENC_KEY");

        let is_dev_or_test =
            app_env.eq_ignore_ascii_case("development") || app_env.eq_ignore_ascii_case("test");
        if !is_dev_or_test {
            let key = totp_enc_key
                .as_deref()
                .ok_or(ConfigError::Missing("TOTP_ENC_KEY"))?;
            if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(ConfigError::Invalid {
                    name: "TOTP_ENC_KEY",
                    reason: "môi trường production bắt buộc đúng 64 ký tự hex (256-bit, ví dụ: openssl rand -hex 32)"
                        .to_owned(),
                });
            }
        }

        let s3_endpoint = var("S3_ENDPOINT");
        let s3_access_key = var("S3_ACCESS_KEY");
        let s3_secret_key = var("S3_SECRET_KEY");
        let storage = match (s3_endpoint, s3_access_key, s3_secret_key) {
            (None, None, None) => None,
            (Some(endpoint), Some(access_key), Some(secret_key)) => {
                let region = var("S3_REGION").unwrap_or_else(|| DEFAULT_S3_REGION.to_owned());
                let mut cfg = StorageConfig::new(endpoint, region, access_key, secret_key);
                if let Some(bucket) = var("S3_BUCKET") {
                    cfg.bucket = bucket;
                }
                if let Some(public_endpoint) = var("S3_PUBLIC_ENDPOINT") {
                    let trimmed = public_endpoint.trim();
                    let valid_scheme = if is_dev_or_test {
                        trimmed.starts_with("https://") || trimmed.starts_with("http://")
                    } else {
                        trimmed.starts_with("https://")
                    };
                    if !valid_scheme {
                        return Err(ConfigError::Invalid {
                            name: "S3_PUBLIC_ENDPOINT",
                            reason: if is_dev_or_test {
                                "phải bắt đầu bằng http:// hoặc https://".to_owned()
                            } else {
                                "ở môi trường production bắt buộc phải dùng https://".to_owned()
                            },
                        });
                    }
                    cfg = cfg.with_public_endpoint(trimmed);
                }
                Some(cfg)
            }
            (None, _, _) => return Err(ConfigError::Missing("S3_ENDPOINT")),
            (_, None, _) => return Err(ConfigError::Missing("S3_ACCESS_KEY")),
            (_, _, None) => return Err(ConfigError::Missing("S3_SECRET_KEY")),
        };

        let ai = crate::config_ai::parse_ai_config(&var, is_dev_or_test)?;

        let cors_allowed_origins = var("CORS_ALLOWED_ORIGINS")
            .unwrap_or_else(|| DEFAULT_CORS.to_owned())
            .split(',')
            .map(|s| s.trim().to_owned())
            .filter(|s| !s.is_empty())
            .collect();

        let trusted_proxy_ips = match var("TRUSTED_PROXY_IPS") {
            None => Vec::new(),
            Some(raw) => raw
                .split(',')
                .map(str::trim)
                .filter(|value| !value.is_empty())
                .map(|value| {
                    TrustedProxyNet::parse(value).map_err(|reason| ConfigError::Invalid {
                        name: "TRUSTED_PROXY_IPS",
                        reason,
                    })
                })
                .collect::<Result<Vec<_>, _>>()?,
        };
        let rate_limit_max_per_min = match var("RATE_LIMIT_MAX_PER_MIN") {
            None => None,
            Some(value) => Some(
                value
                    .parse::<usize>()
                    .map_err(|error| ConfigError::Invalid {
                        name: "RATE_LIMIT_MAX_PER_MIN",
                        reason: error.to_string(),
                    })?,
            ),
        };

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
            supabase_publishable_key,
            supabase_secret_key,
            supabase_jwks_url,
            totp_enc_key,
            storage,
            ai,
            cors_allowed_origins,
            trusted_proxy_ips,
            rate_limit_max_per_min,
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

        // Cấu hình S3 thiếu một phần phải báo lỗi rõ ràng thay vì im lặng trả None
        let partial_s3 = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("S3_ENDPOINT", "http://127.0.0.1:54321/storage/v1/s3"),
            ("S3_ACCESS_KEY", "ak"),
        ]));
        assert_eq!(
            partial_s3.unwrap_err(),
            ConfigError::Missing("S3_SECRET_KEY")
        );
    }

    #[test]
    fn debug_redacts_secrets() {
        let c = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://u:db_secret@h/db"),
            ("S3_ENDPOINT", "http://127.0.0.1:54321/storage/v1/s3"),
            ("S3_ACCESS_KEY", "ak_hidden"),
            ("S3_SECRET_KEY", "sk_hidden"),
            ("SUPABASE_PUBLISHABLE_KEY", "pub_hidden"),
            ("SUPABASE_SECRET_KEY", "sec_hidden"),
            ("TOTP_ENC_KEY", "totp_hidden"),
        ]))
        .unwrap();
        let dbg = format!("{c:?}");
        assert!(!dbg.contains("db_secret"));
        assert!(!dbg.contains("ak_hidden"));
        assert!(!dbg.contains("sk_hidden"));
        assert!(!dbg.contains("pub_hidden"));
        assert!(!dbg.contains("sec_hidden"));
        assert!(!dbg.contains("totp_hidden"));
    }

    #[test]
    fn production_requires_strong_totp_enc_key() {
        let missing = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
        ]));
        assert_eq!(missing.unwrap_err(), ConfigError::Missing("TOTP_ENC_KEY"));

        let weak = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", "too-short"),
        ]));
        assert!(matches!(
            weak.unwrap_err(),
            ConfigError::Invalid {
                name: "TOTP_ENC_KEY",
                ..
            }
        ));

        let weak_passphrase = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", "a-weak-passphrase-of-32-chars!!!"),
        ]));
        assert!(matches!(
            weak_passphrase.unwrap_err(),
            ConfigError::Invalid {
                name: "TOTP_ENC_KEY",
                ..
            }
        ));

        let non_hex_64 = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", &"zz".repeat(32)),
        ]));
        assert!(matches!(
            non_hex_64.unwrap_err(),
            ConfigError::Invalid {
                name: "TOTP_ENC_KEY",
                ..
            }
        ));

        let ok = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", &"ab".repeat(32)),
        ]));
        assert!(ok.is_ok());
    }

    #[test]
    fn trusted_proxy_ips_accepts_cidr_and_s3_public_endpoint_requires_https_in_prod() {
        let cfg = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", &"ab".repeat(32)),
            ("TRUSTED_PROXY_IPS", "172.16.0.0/12, 127.0.0.1, fd00::/8"),
            ("S3_ENDPOINT", "http://minio:9000"),
            ("S3_PUBLIC_ENDPOINT", "https://s3.vietqora.example.vn"),
            ("S3_ACCESS_KEY", "ak"),
            ("S3_SECRET_KEY", "sk"),
        ]))
        .unwrap();
        assert_eq!(cfg.trusted_proxy_ips.len(), 3);
        assert_eq!(
            cfg.storage.as_ref().unwrap().presign_endpoint(),
            "https://s3.vietqora.example.vn"
        );
        assert_eq!(cfg.storage.as_ref().unwrap().endpoint, "http://minio:9000");

        let bad_pub = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", &"ab".repeat(32)),
            ("S3_ENDPOINT", "http://minio:9000"),
            ("S3_PUBLIC_ENDPOINT", "http://insecure.example.vn"),
            ("S3_ACCESS_KEY", "ak"),
            ("S3_SECRET_KEY", "sk"),
        ]));
        assert!(matches!(
            bad_pub,
            Err(ConfigError::Invalid {
                name: "S3_PUBLIC_ENDPOINT",
                ..
            })
        ));
    }
}
