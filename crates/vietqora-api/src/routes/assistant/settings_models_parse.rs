//! Pure JSON parsers & ranking helpers for discovered AI provider models.
#![forbid(unsafe_code)]

use std::cmp::Reverse;
use std::collections::HashSet;

use serde::Serialize;
use serde_json::Value;

use crate::config::AiProviderKind;

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct DiscoveredModel {
    pub id: String,
    pub label: String,
}

pub(super) fn normalize_model_for_kind(raw: &str, kind: AiProviderKind) -> &str {
    let trimmed = raw.trim();
    match kind {
        AiProviderKind::Gemini => trimmed.strip_prefix("models/").unwrap_or(trimmed),
        AiProviderKind::OpenAiCompatible => trimmed,
    }
}

fn is_chat_capable_gemini_model(id: &str) -> bool {
    let lower = id.to_ascii_lowercase();
    ![
        "-tts",
        "-image",
        "transcribe",
        "lyria-",
        "nano-banana",
        "robotics",
        "computer-use",
        "deep-research",
    ]
    .iter()
    .any(|kw| lower.contains(kw))
}

pub(super) fn parse_gemini_models_page(body: &Value) -> Vec<DiscoveredModel> {
    let Some(items) = body.get("models").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut out = Vec::new();
    for item in items {
        let supports_gen = item
            .get("supportedGenerationMethods")
            .and_then(Value::as_array)
            .is_some_and(|arr| arr.iter().any(|v| v.as_str() == Some("generateContent")));
        if !supports_gen {
            continue;
        }
        let Some(raw_name) = item.get("name").and_then(Value::as_str) else {
            continue;
        };
        let id = normalize_model_for_kind(raw_name, AiProviderKind::Gemini);
        if !is_chat_capable_gemini_model(id)
            || crate::config_ai::validate_model(id, AiProviderKind::Gemini).is_err()
        {
            continue;
        }
        let display = item
            .get("displayName")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|d| !d.is_empty() && !d.eq_ignore_ascii_case(id));
        let label = match display {
            Some(d) => format!("{d} ({id})"),
            None => id.to_owned(),
        };
        out.push(DiscoveredModel {
            id: id.to_owned(),
            label,
        });
    }
    out
}

fn parse_gemini_semver(lower: &str) -> Option<(u32, u32)> {
    let rest = lower.strip_prefix("gemini-")?;
    let token = rest.split('-').next()?;
    let mut parts = token.split('.');
    let major: u32 = parts.next()?.parse().ok()?;
    let minor: u32 = match parts.next() {
        Some(m) => m.parse().ok()?,
        None => 0,
    };
    Some((major, minor))
}

fn gemini_rank_key(id: &str) -> (u8, Reverse<u32>, Reverse<u32>, u8, String) {
    let lower = id.to_ascii_lowercase();
    if let Some((major, minor)) = parse_gemini_semver(&lower) {
        let variant_order = if lower.contains("pro") {
            0
        } else if lower.contains("flash-lite") {
            2
        } else if lower.contains("flash") {
            1
        } else {
            3
        };
        return (0, Reverse(major), Reverse(minor), variant_order, lower);
    }
    if lower.starts_with("gemini-") && lower.ends_with("-latest") {
        return (1, Reverse(0), Reverse(0), 0, lower);
    }
    if lower.starts_with("gemini-") {
        return (2, Reverse(0), Reverse(0), 0, lower);
    }
    if lower.starts_with("gemma-") {
        return (3, Reverse(0), Reverse(0), 0, lower);
    }
    (4, Reverse(0), Reverse(0), 0, lower)
}

pub(super) fn rank_and_dedup_gemini_models(items: Vec<DiscoveredModel>) -> Vec<DiscoveredModel> {
    let mut seen = HashSet::new();
    let mut unique: Vec<DiscoveredModel> = items
        .into_iter()
        .filter(|m| seen.insert(m.id.clone()))
        .collect();
    unique.sort_by_key(|a| gemini_rank_key(&a.id));
    unique
}

pub(super) fn parse_openai_models(body: &Value) -> Vec<DiscoveredModel> {
    let Some(items) = body.get("data").and_then(Value::as_array) else {
        return Vec::new();
    };
    let mut seen = HashSet::new();
    let mut out = Vec::new();
    for item in items {
        let Some(id) = item.get("id").and_then(Value::as_str).map(str::trim) else {
            continue;
        };
        if crate::config_ai::validate_model(id, AiProviderKind::OpenAiCompatible).is_err()
            || !seen.insert(id.to_owned())
        {
            continue;
        }
        let name = item
            .get("name")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|n| !n.is_empty() && !n.eq_ignore_ascii_case(id));
        let label = match name {
            Some(n) => format!("{n} ({id})"),
            None => id.to_owned(),
        };
        out.push(DiscoveredModel {
            id: id.to_owned(),
            label,
        });
    }
    out.sort_by(|a, b| a.id.cmp(&b.id));
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn gemini_model_parser_filters_generate_content_and_ranks_semver_descending() {
        let body = json!({
            "models": [
                {
                    "name": "models/text-embedding-004",
                    "displayName": "Text Embedding",
                    "supportedGenerationMethods": ["embedContent"]
                },
                {
                    "name": "models/gemini-2.5-flash",
                    "displayName": "Gemini 2.5 Flash",
                    "supportedGenerationMethods": ["generateContent"]
                },
                {
                    "name": "models/gemini-3.1-pro-preview",
                    "displayName": "Gemini 3.1 Pro Preview",
                    "supportedGenerationMethods": ["generateContent"]
                },
                {
                    "name": "models/gemini-3.8-flash",
                    "displayName": "Gemini 3.8 Flash",
                    "supportedGenerationMethods": ["generateContent"]
                },
                {
                    "name": "models/gemini-4-carbon",
                    "displayName": "Gemini 4 Carbon",
                    "supportedGenerationMethods": ["generateContent"]
                },
                {
                    "name": "models/gemini-flash-latest",
                    "displayName": "Gemini Flash Latest",
                    "supportedGenerationMethods": ["generateContent"]
                }
            ]
        });
        let parsed = rank_and_dedup_gemini_models(parse_gemini_models_page(&body));
        let ids: Vec<&str> = parsed.iter().map(|m| m.id.as_str()).collect();
        assert_eq!(
            ids,
            vec![
                "gemini-4-carbon",
                "gemini-3.8-flash",
                "gemini-3.1-pro-preview",
                "gemini-2.5-flash",
                "gemini-flash-latest"
            ]
        );
        assert_eq!(parsed[0].label, "Gemini 4 Carbon (gemini-4-carbon)");
    }

    #[test]
    fn openai_model_parser_deduplicates_and_strips_gemini_prefix() {
        assert_eq!(
            normalize_model_for_kind("models/gemini-3.8-flash", AiProviderKind::Gemini),
            "gemini-3.8-flash"
        );
        let body = json!({
            "data": [
                { "id": "llama-3.3-70b-versatile" },
                { "id": "llama-3.3-70b-versatile" },
                { "id": "google/gemini-2.5-flash", "name": "Google Gemini 2.5 Flash" },
                { "id": "../bad-model" }
            ]
        });
        let parsed = parse_openai_models(&body);
        assert_eq!(parsed.len(), 2);
        assert_eq!(parsed[0].id, "google/gemini-2.5-flash");
        assert_eq!(parsed[1].id, "llama-3.3-70b-versatile");
    }
}
