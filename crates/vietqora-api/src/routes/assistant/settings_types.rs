//! DTOs, presets, and helpers for tenant AI settings; secrets are never serialized.
#![forbid(unsafe_code)]

use crate::config::AiProviderKind;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use vietqora_domain::ApiError;

#[derive(Serialize)]
pub struct LabAiSettingsDto {
    pub mode: String,
    pub provider_preset: String,
    pub provider_kind: String,
    pub base_url: Option<String>,
    pub model: String,
    pub api_key_hint: Option<String>,
    pub has_api_key: bool,
    pub daily_quota: i32,
    pub oauth_connected_at: Option<DateTime<Utc>>,
    pub last_tested_at: Option<DateTime<Utc>>,
    pub last_test_ok: Option<bool>,
    pub system_ai_available: bool,
    pub presets: Vec<Preset>,
}

#[derive(Serialize)]
pub struct Preset {
    pub id: &'static str,
    pub base_url: &'static str,
    pub model: &'static str,
    pub provider_kind: &'static str,
    pub docs_url: &'static str,
}

#[derive(Deserialize, Default)]
pub struct TestRequest {
    pub provider_kind: Option<String>,
    pub base_url: Option<String>,
    pub model: Option<String>,
    pub api_key: Option<String>,
}

#[derive(Serialize)]
pub struct TestReply {
    pub ok: bool,
    pub latency_ms: u128,
    pub detail: String,
}

#[derive(Deserialize)]
pub struct UpdateRequest {
    pub mode: String,
    pub provider_preset: String,
    pub provider_kind: String,
    pub base_url: Option<String>,
    pub model: String,
    pub api_key: Option<String>,
    #[serde(default)]
    pub clear_api_key: bool,
    pub daily_quota: i32,
}

pub(super) fn presets() -> Vec<Preset> {
    vec![
        Preset {
            id: "gemini",
            base_url: "https://generativelanguage.googleapis.com/v1beta",
            model: "gemini-2.5-flash",
            provider_kind: "gemini",
            docs_url: "https://aistudio.google.com/app/apikey",
        },
        Preset {
            id: "openai",
            base_url: "https://api.openai.com/v1",
            model: "gpt-4o-mini",
            provider_kind: "openai_compatible",
            docs_url: "https://platform.openai.com/api-keys",
        },
        Preset {
            id: "openrouter",
            base_url: "https://openrouter.ai/api/v1",
            model: "google/gemini-2.5-flash",
            provider_kind: "openai_compatible",
            docs_url: "https://openrouter.ai/keys",
        },
        Preset {
            id: "deepseek",
            base_url: "https://api.deepseek.com/v1",
            model: "deepseek-chat",
            provider_kind: "openai_compatible",
            docs_url: "https://platform.deepseek.com/api_keys",
        },
        Preset {
            id: "groq",
            base_url: "https://api.groq.com/openai/v1",
            model: "llama-3.3-70b-versatile",
            provider_kind: "openai_compatible",
            docs_url: "https://console.groq.com/keys",
        },
        Preset {
            id: "custom_openai",
            base_url: "",
            model: "",
            provider_kind: "openai_compatible",
            docs_url: "",
        },
    ]
}

pub(super) fn parse_kind(raw: &str) -> Result<AiProviderKind, ApiError> {
    match raw {
        "gemini" => Ok(AiProviderKind::Gemini),
        "openai_compatible" => Ok(AiProviderKind::OpenAiCompatible),
        _ => Err(ApiError::validation("Loại nhà cung cấp AI không hợp lệ.")),
    }
}

pub fn mask_api_key(raw: &str) -> String {
    let chars: Vec<char> = raw.chars().collect();
    if chars.len() <= 8 {
        return "••••".into();
    }
    format!(
        "{}…{}",
        chars.iter().take(4).collect::<String>(),
        chars.iter().skip(chars.len() - 4).collect::<String>()
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::TotpCrypto;
    use crate::routes::assistant::tenant_provider::TENANT_AI_KEY_AAD;

    #[test]
    fn scoped_aes_gcm_roundtrip_and_aad_isolation() {
        let crypto = TotpCrypto::dev_fallback();
        let enc = crypto
            .encrypt_scoped_secret(TENANT_AI_KEY_AAD, "sk-test-secret-9999")
            .expect("enc");
        assert!(!enc.contains("sk-test-secret"));
        assert_eq!(
            crypto
                .decrypt_scoped_secret(TENANT_AI_KEY_AAD, &enc)
                .expect("dec"),
            "sk-test-secret-9999"
        );
        assert!(crypto.decrypt_scoped_secret(b"wrong:aad", &enc).is_err());
    }

    #[test]
    fn mask_and_ssrf_guard_work() {
        assert_eq!(mask_api_key("short"), "••••");
        assert_eq!(mask_api_key("sk-or-v1-abcd1234"), "sk-o…1234");
        assert!(
            crate::config_ai::validate_base_url("http://169.254.169.254/latest/meta-data", false)
                .is_err()
        );
        assert!(crate::config_ai::validate_base_url("http://10.0.0.1/v1", false).is_err());
        assert!(crate::config_ai::validate_base_url("https://openrouter.ai/api/v1", false).is_ok());
    }
}
