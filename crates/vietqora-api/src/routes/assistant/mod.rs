//! Tầng nền Trợ lý AI VIETQORA (`MOD-AI` — Pha AI-1).
//!
//! Gói 3.2A cung cấp cấu hình, Zero-PII input guard, DTO và `LlmProvider` trait.

pub mod dto;
pub mod pii_guard;
pub mod provider;
mod provider_gemini;
mod provider_openai;
