//! Cấu hình tùy chọn cho Trợ lý AI VIETQORA (`MOD-AI`).
//!
//! Mặc định tắt (`None`) khi không khai báo biến `AI_*` nào để môi trường local/CI
//! khởi động bình thường. Luôn che `<redacted>` cho `api_key` và xác thực chặt `AI_BASE_URL`/`AI_MODEL`.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr};
use std::time::Duration;

use vietqora_domain::{ApiError, ErrorCode};

use crate::config::ConfigError;

pub const DEFAULT_AI_DAILY_QUOTA: i32 = 100;
const DEFAULT_GEMINI_MODEL: &str = "gemini-2.5-flash";
const DEFAULT_OPENAI_MODEL: &str = "gpt-4o-mini";
const MAX_AI_DAILY_QUOTA: i32 = 100_000;
const MAX_AI_MODEL_LEN: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiProviderKind {
    Gemini,
    OpenAiCompatible,
}

impl AiProviderKind {
    pub fn parse(raw: &str) -> Result<Self, ConfigError> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "gemini" => Ok(Self::Gemini),
            "openai_compatible" | "openai-compatible" | "openai" => Ok(Self::OpenAiCompatible),
            other => Err(ConfigError::Invalid {
                name: "AI_PROVIDER",
                reason: format!(
                    "giá trị '{other}' không được hỗ trợ (chỉ chấp nhận 'gemini' hoặc 'openai_compatible')"
                ),
            }),
        }
    }
}

#[derive(Clone, PartialEq, Eq)]
pub struct AiConfig {
    pub provider: AiProviderKind,
    pub base_url: Option<String>,
    pub api_key: String,
    pub model: String,
    pub daily_quota_per_tenant: i32,
}

impl std::fmt::Debug for AiConfig {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AiConfig")
            .field("provider", &self.provider)
            .field("base_url", &self.base_url)
            .field("api_key", &"<redacted>")
            .field("model", &self.model)
            .field("daily_quota_per_tenant", &self.daily_quota_per_tenant)
            .finish()
    }
}

/// Đọc cấu hình AI tùy chọn. Thiếu toàn bộ biến `AI_*` trả `Ok(None)`; thiếu một phần báo `ConfigError::Missing`.
pub(crate) fn parse_ai_config(
    var: &dyn Fn(&str) -> Option<String>,
    is_dev_or_test: bool,
) -> Result<Option<AiConfig>, ConfigError> {
    let provider_raw = var("AI_PROVIDER");
    let base_url_raw = var("AI_BASE_URL");
    let api_key_raw = var("AI_API_KEY");
    let model_raw = var("AI_MODEL");
    let quota_raw = var("AI_DAILY_QUOTA_PER_TENANT");

    if provider_raw.is_none()
        && base_url_raw.is_none()
        && api_key_raw.is_none()
        && model_raw.is_none()
        && quota_raw.is_none()
    {
        return Ok(None);
    }

    let api_key = api_key_raw
        .map(|s| s.trim().to_owned())
        .filter(|s| !s.is_empty())
        .ok_or(ConfigError::Missing("AI_API_KEY"))?;

    let provider = match provider_raw.as_deref() {
        Some(raw) => AiProviderKind::parse(raw)?,
        None => AiProviderKind::Gemini,
    };

    let base_url = match base_url_raw.as_deref() {
        Some(raw) => Some(validate_base_url(raw, is_dev_or_test)?),
        None => None,
    };

    let model = match model_raw {
        Some(raw) => validate_model(raw.trim(), provider)?,
        None => match provider {
            AiProviderKind::Gemini => DEFAULT_GEMINI_MODEL.to_owned(),
            AiProviderKind::OpenAiCompatible => DEFAULT_OPENAI_MODEL.to_owned(),
        },
    };

    let daily_quota_per_tenant = match quota_raw {
        Some(raw) => {
            let parsed: i32 =
                raw.trim()
                    .parse()
                    .map_err(|e: std::num::ParseIntError| ConfigError::Invalid {
                        name: "AI_DAILY_QUOTA_PER_TENANT",
                        reason: e.to_string(),
                    })?;
            if !(1..=MAX_AI_DAILY_QUOTA).contains(&parsed) {
                return Err(ConfigError::Invalid {
                    name: "AI_DAILY_QUOTA_PER_TENANT",
                    reason: format!("phải nằm trong khoảng 1..={MAX_AI_DAILY_QUOTA}"),
                });
            }
            parsed
        }
        None => DEFAULT_AI_DAILY_QUOTA,
    };

    Ok(Some(AiConfig {
        provider,
        base_url,
        api_key,
        model,
        daily_quota_per_tenant,
    }))
}

pub(crate) fn validate_base_url(raw: &str, allow_local: bool) -> Result<String, ConfigError> {
    let trimmed = raw.trim();
    let parsed = reqwest::Url::parse(trimmed).map_err(|e| ConfigError::Invalid {
        name: "AI_BASE_URL",
        reason: format!("URL không hợp lệ: {e}"),
    })?;
    let scheme = parsed.scheme();
    if scheme != "http" && scheme != "https" {
        return Err(ConfigError::Invalid {
            name: "AI_BASE_URL",
            reason: "chỉ chấp nhận giao thức http:// hoặc https://".to_owned(),
        });
    }
    if !parsed.username().is_empty()
        || parsed.password().is_some()
        || parsed.query().is_some()
        || parsed.fragment().is_some()
    {
        return Err(ConfigError::Invalid {
            name: "AI_BASE_URL",
            reason: "không được chứa thông tin đăng nhập, query hoặc fragment".to_owned(),
        });
    }
    let host = parsed.host_str().ok_or_else(|| ConfigError::Invalid {
        name: "AI_BASE_URL",
        reason: "thiếu tên máy chủ (host)".to_owned(),
    })?;
    if is_blocked_host(host, allow_local) {
        return Err(ConfigError::Invalid {
            name: "AI_BASE_URL",
            reason: "không được trỏ tới địa chỉ nội bộ, loopback hoặc metadata".to_owned(),
        });
    }
    if !allow_local && scheme != "https" {
        return Err(ConfigError::Invalid {
            name: "AI_BASE_URL",
            reason: "môi trường production bắt buộc https://".to_owned(),
        });
    }
    Ok(parsed.as_str().trim_end_matches('/').to_owned())
}

/// Kiểm tra địa chỉ IP có thuộc nhóm bị chặn SSRF hay không.
/// - Luôn chặn: link-local (`169.254/16`, `fe80::/10`), unspecified (`0.0.0.0/8`, `::`),
///   CGNAT (`100.64/10`), multicast, broadcast, documentation, reserved và IPv4-mapped tương ứng.
/// - Khi `!allow_local` (production): chặn thêm RFC1918 private (`10/8`, `172.16/12`, `192.168/16`),
///   loopback (`127/8`, `::1`) và IPv6 ULA (`fc00::/7`).
pub(crate) fn is_blocked_ip(ip: IpAddr, allow_local: bool) -> bool {
    match ip {
        IpAddr::V4(v4) => is_blocked_ipv4(v4, allow_local),
        IpAddr::V6(v6) => {
            if let Some(mapped) = v6.to_ipv4_mapped() {
                return is_blocked_ipv4(mapped, allow_local);
            }
            is_blocked_ipv6(v6, allow_local)
        }
    }
}

fn is_blocked_ipv4(ip: Ipv4Addr, allow_local: bool) -> bool {
    let [a, b, c, _] = ip.octets();
    let is_cgnat = a == 100 && (b & 0b1100_0000) == 64;
    let is_ietf_proto = a == 192 && b == 0 && c == 0;
    let is_benchmark = a == 198 && (b == 18 || b == 19);
    let always_blocked = a == 0
        || ip.is_unspecified()
        || ip.is_link_local()
        || ip.is_broadcast()
        || ip.is_multicast()
        || ip.is_documentation()
        || is_cgnat
        || is_ietf_proto
        || is_benchmark
        || a >= 240;
    if always_blocked {
        return true;
    }
    !allow_local && (ip.is_private() || ip.is_loopback())
}

fn is_blocked_ipv6(ip: Ipv6Addr, allow_local: bool) -> bool {
    let segs = ip.segments();
    let is_link_local = (segs[0] & 0xffc0) == 0xfe80;
    let is_site_local = (segs[0] & 0xffc0) == 0xfec0;
    let is_ula = (segs[0] & 0xfe00) == 0xfc00;
    let is_doc = segs[0] == 0x2001 && segs[1] == 0x0db8;
    if ip.is_unspecified() || ip.is_multicast() || is_link_local || is_site_local || is_doc {
        return true;
    }
    !allow_local && (ip.is_loopback() || is_ula)
}

fn is_blocked_host(host: &str, allow_local: bool) -> bool {
    let clean = host
        .trim_matches(|c| c == '[' || c == ']')
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if clean.is_empty() {
        return true;
    }
    if let Ok(ip) = clean.parse::<IpAddr>() {
        return is_blocked_ip(ip, allow_local);
    }
    // Luôn chặn hostname dịch vụ metadata đám mây dù ở môi trường nào
    if matches!(
        clean.as_str(),
        "metadata" | "metadata.google.internal" | "metadata.goog" | "instance-data"
    ) || clean.ends_with(".metadata.google.internal")
    {
        return true;
    }
    if allow_local {
        return false;
    }
    // Production: chặn localhost, tên miền nội bộ và tên dịch vụ đơn nhãn (vd: gotrue, minio, postgres)
    clean == "localhost"
        || !clean.contains('.')
        || clean.ends_with(".localhost")
        || clean.ends_with(".local")
        || clean.ends_with(".internal")
        || clean.ends_with(".localdomain")
        || clean.ends_with(".home.arpa")
        || clean == "host.docker.internal"
}

/// Kiểm định lại `base_url` + phân giải DNS tức thời và ghim IP công khai hợp lệ vào `reqwest::Client`
/// (tắt redirect) nhằm chống cả SSRF lẫn tấn công DNS rebinding ngay tại thời điểm gửi request.
pub(crate) async fn build_pinned_ai_client(
    base_url: &str,
    allow_local: bool,
    connect_timeout: Duration,
    timeout: Duration,
) -> Result<reqwest::Client, ApiError> {
    let canonical = validate_base_url(base_url, allow_local)
        .map_err(|_| ApiError::validation("Base URL AI không an toàn hoặc bị chặn SSRF."))?;
    let parsed = reqwest::Url::parse(&canonical)
        .map_err(|_| ApiError::validation("Base URL AI không hợp lệ."))?;
    let host = parsed
        .host_str()
        .ok_or_else(|| ApiError::validation("Base URL AI thiếu tên máy chủ."))?;
    let clean_host = host.trim_matches(|c| c == '[' || c == ']');
    let port = parsed
        .port_or_known_default()
        .ok_or_else(|| ApiError::validation("Base URL AI thiếu cổng kết nối."))?;

    let mut builder = reqwest::Client::builder()
        .connect_timeout(connect_timeout)
        .timeout(timeout)
        .redirect(reqwest::redirect::Policy::none());

    if let Ok(ip) = clean_host.parse::<IpAddr>() {
        if is_blocked_ip(ip, allow_local) {
            return Err(ApiError::validation(
                "Base URL AI không được trỏ tới địa chỉ IP nội bộ, loopback hoặc metadata.",
            ));
        }
    } else {
        let resolved: Vec<SocketAddr> = tokio::net::lookup_host((clean_host, port))
            .await
            .map_err(|err| {
                tracing::warn!(host = clean_host, error = %err, "Không thể phân giải DNS cho Base URL AI");
                ApiError::new(
                    ErrorCode::DatabaseUnavailable,
                    "Không thể phân giải tên miền của nhà cung cấp AI.",
                )
            })?
            .collect();
        if resolved.is_empty()
            || resolved
                .iter()
                .any(|addr| is_blocked_ip(addr.ip(), allow_local))
        {
            tracing::warn!(
                host = clean_host,
                "Chặn SSRF/DNS rebinding trên Base URL AI"
            );
            return Err(ApiError::validation(
                "Base URL AI phân giải về địa chỉ IP nội bộ không được phép.",
            ));
        }
        builder = builder.resolve_to_addrs(clean_host, &resolved);
    }

    builder.build().map_err(|_| ApiError::internal())
}

pub(crate) fn validate_model(raw: &str, provider: AiProviderKind) -> Result<String, ConfigError> {
    if raw.is_empty() || raw.len() > MAX_AI_MODEL_LEN || raw.contains("..") {
        return Err(ConfigError::Invalid {
            name: "AI_MODEL",
            reason: "tên model không hợp lệ".to_owned(),
        });
    }
    let valid = raw.chars().all(|c| match provider {
        AiProviderKind::Gemini => c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':'),
        AiProviderKind::OpenAiCompatible => {
            c.is_ascii_alphanumeric() || matches!(c, '-' | '_' | '.' | ':' | '/')
        }
    });
    if !valid {
        return Err(ConfigError::Invalid {
            name: "AI_MODEL",
            reason: "tên model chứa ký tự không được phép".to_owned(),
        });
    }
    Ok(raw.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::config::Config;
    use std::collections::HashMap;

    fn lookup(pairs: &[(&str, &str)]) -> impl Fn(&str) -> Option<String> {
        let m: HashMap<String, String> = pairs
            .iter()
            .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
            .collect();
        move |k| m.get(k).cloned()
    }

    #[test]
    fn ai_config_optional_and_redacted_in_debug() {
        let off = Config::from_lookup(lookup(&[("DATABASE_URL", "postgres://x")])).unwrap();
        assert_eq!(off.ai, None);

        let missing_key = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("AI_PROVIDER", "gemini"),
        ]));
        assert_eq!(missing_key.unwrap_err(), ConfigError::Missing("AI_API_KEY"));

        let on = Config::from_lookup(lookup(&[
            ("DATABASE_URL", "postgres://x"),
            ("AI_PROVIDER", "gemini"),
            ("AI_API_KEY", "  test-synthetic-ai-placeholder-key  "),
            ("AI_DAILY_QUOTA_PER_TENANT", " 250 "),
        ]))
        .unwrap();
        let ai = on.ai.as_ref().unwrap();
        assert_eq!(ai.api_key, "test-synthetic-ai-placeholder-key");
        assert_eq!(ai.daily_quota_per_tenant, 250);
        assert!(!format!("{on:?}").contains("test-synthetic-ai-placeholder-key"));
    }

    #[test]
    fn ai_config_blocks_ssrf_url_injection_and_bad_model() {
        let bad_cases = [
            ("AI_BASE_URL", "http://169.254.169.254/latest/meta-data"),
            ("AI_BASE_URL", "https://user:pass@api.example.com"),
            ("AI_BASE_URL", "https://api.example.com?key=1"),
            ("AI_BASE_URL", "https://api.example.com#frag"),
            ("AI_MODEL", "../admin"),
            ("AI_MODEL", "gemini-2.5/../../secret"),
        ];
        for (k, v) in bad_cases {
            let res = Config::from_lookup(lookup(&[
                ("DATABASE_URL", "postgres://x"),
                ("AI_API_KEY", "k"),
                (k, v),
            ]));
            assert!(res.is_err(), "phải chặn {k}={v}");
        }

        let prod_blocked_urls = [
            "http://llm.internal.example/v1",
            "https://10.0.0.5/v1",
            "https://172.16.0.10/v1",
            "https://192.168.1.10/v1",
            "https://100.64.0.1/v1",
            "http://127.0.0.1:11434/v1",
            "https://127.0.0.1:11434/v1",
            "https://[::1]:11434/v1",
            "https://[::ffff:127.0.0.1]/v1",
            "https://[::ffff:10.0.0.1]/v1",
            "https://[fd00::1]/v1",
            "https://metadata.google.internal/computeMetadata/v1",
            "https://gotrue:9999/v1",
            "https://minio:9000/v1",
            "https://ollama.local/v1",
            "https://host.docker.internal/v1",
        ];
        for url in prod_blocked_urls {
            let res = Config::from_lookup(lookup(&[
                ("APP_ENV", "production"),
                ("DATABASE_URL", "postgres://x"),
                ("TOTP_ENC_KEY", &"ab".repeat(32)),
                ("AI_PROVIDER", "openai_compatible"),
                ("AI_API_KEY", "k"),
                ("AI_BASE_URL", url),
            ]));
            assert!(res.is_err(), "production phải chặn SSRF URL: {url}");
        }

        // Môi trường development vẫn cho phép Ollama nội bộ nhưng vẫn chặn metadata cloud
        let dev_local = Config::from_lookup(lookup(&[
            ("APP_ENV", "development"),
            ("DATABASE_URL", "postgres://x"),
            ("AI_PROVIDER", "openai_compatible"),
            ("AI_API_KEY", "k"),
            ("AI_BASE_URL", "http://127.0.0.1:11434/v1"),
        ]));
        assert!(dev_local.is_ok());

        let dev_metadata = Config::from_lookup(lookup(&[
            ("APP_ENV", "development"),
            ("DATABASE_URL", "postgres://x"),
            ("AI_PROVIDER", "openai_compatible"),
            ("AI_API_KEY", "k"),
            ("AI_BASE_URL", "https://metadata.google.internal/v1"),
        ]));
        assert!(dev_metadata.is_err());

        // Public HTTPS hợp lệ ở production
        let prod_public = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", &"ab".repeat(32)),
            ("AI_PROVIDER", "openai_compatible"),
            ("AI_API_KEY", "k"),
            ("AI_BASE_URL", "https://openrouter.ai/api/v1"),
        ]));
        assert!(prod_public.is_ok());
    }

    #[tokio::test]
    async fn pinned_ai_client_blocks_private_loopback_and_metadata_in_prod() {
        for blocked in [
            "https://127.0.0.1/v1",
            "https://10.0.0.1/v1",
            "https://172.16.0.1/v1",
            "https://192.168.1.1/v1",
            "https://169.254.169.254/latest/meta-data",
            "https://[::ffff:127.0.0.1]/v1",
            "https://metadata.google.internal/v1",
            "https://gotrue:9999/v1",
        ] {
            let res = build_pinned_ai_client(
                blocked,
                false,
                Duration::from_secs(2),
                Duration::from_secs(2),
            )
            .await;
            assert!(res.is_err(), "build_pinned_ai_client phải chặn {blocked}");
        }
        assert!(
            build_pinned_ai_client(
                "http://127.0.0.1:11434/v1",
                true,
                Duration::from_secs(2),
                Duration::from_secs(2),
            )
            .await
            .is_ok()
        );
    }
}
