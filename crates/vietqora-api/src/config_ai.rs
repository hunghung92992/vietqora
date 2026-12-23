//! Cấu hình tùy chọn cho Trợ lý AI VIETQORA (`MOD-AI`).
//!
//! Mặc định tắt (`None`) khi không khai báo biến `AI_*` nào để môi trường local/CI
//! khởi động bình thường. Luôn che `<redacted>` cho `api_key` và xác thực chặt `AI_BASE_URL`/`AI_MODEL`.

use std::net::IpAddr;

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

pub(crate) fn validate_base_url(raw: &str, is_dev_or_test: bool) -> Result<String, ConfigError> {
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
    if is_blocked_metadata_host(host) {
        return Err(ConfigError::Invalid {
            name: "AI_BASE_URL",
            reason: "không được trỏ tới địa chỉ link-local/metadata".to_owned(),
        });
    }
    if !is_dev_or_test && scheme != "https" && !is_loopback_host(host) {
        return Err(ConfigError::Invalid {
            name: "AI_BASE_URL",
            reason: "môi trường production yêu cầu https:// (trừ localhost/127.0.0.1)".to_owned(),
        });
    }
    Ok(parsed.as_str().trim_end_matches('/').to_owned())
}

fn is_blocked_metadata_host(host: &str) -> bool {
    let clean = host.trim_matches(|c| c == '[' || c == ']');
    match clean.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => ip.is_link_local() || ip.is_unspecified(),
        Ok(IpAddr::V6(ip)) => {
            let seg0 = ip.segments()[0];
            (seg0 & 0xffc0) == 0xfe80 || ip.is_unspecified()
        }
        Err(_) => false,
    }
}

fn is_loopback_host(host: &str) -> bool {
    let clean = host.trim_matches(|c| c == '[' || c == ']');
    if clean.eq_ignore_ascii_case("localhost") {
        return true;
    }
    clean.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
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

        let prod_http = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", &"ab".repeat(32)),
            ("AI_API_KEY", "k"),
            ("AI_BASE_URL", "http://llm.internal.example/v1"),
        ]));
        assert!(prod_http.is_err());

        let prod_local = Config::from_lookup(lookup(&[
            ("APP_ENV", "production"),
            ("DATABASE_URL", "postgres://x"),
            ("TOTP_ENC_KEY", &"ab".repeat(32)),
            ("AI_PROVIDER", "openai_compatible"),
            ("AI_API_KEY", "k"),
            ("AI_BASE_URL", "http://127.0.0.1:11434/v1"),
        ]));
        assert!(prod_local.is_ok());
    }
}
