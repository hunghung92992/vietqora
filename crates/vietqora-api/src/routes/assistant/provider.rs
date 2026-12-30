//! Adapter nhà cung cấp LLM (`Gemini`, `OpenAI-compatible` và `MockLlmProvider`).
//!
//! Toàn bộ lời gọi HTTP dùng `reqwest` + `rustls`, timeout `30s`, connect timeout `5s`,
//! tắt tự động redirect (chống SSRF / rò rỉ header `x-goog-api-key`), giới hạn kích thước
//! phản hồi tối đa `2 MiB` và tuyệt đối không `.unwrap()`.

use std::collections::VecDeque;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use serde_json::Value;
use vietqora_domain::{ApiError, ErrorCode};

use crate::config::{AiConfig, AiProviderKind};

use super::dto::{LlmRequest, LlmResponse};
use super::provider_gemini::{build_gemini_payload, parse_gemini_response};
use super::provider_openai::{build_openai_payload, parse_openai_response};

const HTTP_TIMEOUT: Duration = Duration::from_secs(30);
const CONNECT_TIMEOUT: Duration = Duration::from_secs(5);
const MAX_RESPONSE_BYTES: usize = 2 * 1024 * 1024;
pub(super) const DEFAULT_GEMINI_BASE_URL: &str = "https://generativelanguage.googleapis.com/v1beta";
pub(super) const DEFAULT_OPENAI_BASE_URL: &str = "https://api.openai.com/v1";

pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// Trait trừu tượng hóa nhà cung cấp LLM (Cloud hoặc Ollama/vLLM nội bộ).
pub trait LlmProvider: Send + Sync {
    fn complete<'a>(&'a self, req: LlmRequest) -> BoxFuture<'a, Result<LlmResponse, ApiError>>;
}

/// Khởi tạo `LlmProvider` tương ứng từ [`AiConfig`].
/// Mỗi lời gọi đi ra ngoài sẽ phân giải DNS tức thời và ghim IP công khai qua
/// `build_pinned_ai_client` để chống SSRF và DNS rebinding.
pub fn build_provider(cfg: &AiConfig, allow_local: bool) -> Result<Arc<dyn LlmProvider>, ApiError> {
    match cfg.provider {
        AiProviderKind::Gemini => Ok(Arc::new(GeminiProvider {
            base_url: cfg
                .base_url
                .clone()
                .unwrap_or_else(|| DEFAULT_GEMINI_BASE_URL.to_owned()),
            api_key: cfg.api_key.clone(),
            model: cfg.model.clone(),
            allow_local,
        })),
        AiProviderKind::OpenAiCompatible => Ok(Arc::new(OpenAiCompatProvider {
            base_url: cfg
                .base_url
                .clone()
                .unwrap_or_else(|| DEFAULT_OPENAI_BASE_URL.to_owned()),
            api_key: cfg.api_key.clone(),
            model: cfg.model.clone(),
            allow_local,
        })),
    }
}

pub(super) async fn read_json_bounded(mut resp: reqwest::Response) -> Result<Value, ApiError> {
    if let Some(len) = resp.content_length()
        && len > MAX_RESPONSE_BYTES as u64
    {
        return Err(ApiError::new(
            ErrorCode::Internal,
            "Phản hồi từ dịch vụ AI vượt quá giới hạn kích thước cho phép.",
        ));
    }
    let mut buf = Vec::new();
    while let Some(chunk) = resp.chunk().await.map_err(|err| {
        tracing::warn!(error = %err.without_url(), "Lỗi đọc luồng phản hồi từ dịch vụ AI");
        ApiError::new(
            ErrorCode::DatabaseUnavailable,
            "Dịch vụ Trợ lý AI tạm thời gián đoạn.",
        )
    })? {
        if buf.len().saturating_add(chunk.len()) > MAX_RESPONSE_BYTES {
            return Err(ApiError::new(
                ErrorCode::Internal,
                "Phản hồi từ dịch vụ AI vượt quá giới hạn kích thước cho phép.",
            ));
        }
        buf.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&buf)
        .map_err(|_| ApiError::new(ErrorCode::Internal, "Phản hồi từ dịch vụ AI không hợp lệ."))
}

pub(super) fn map_upstream_error(kind: AiProviderKind, status: reqwest::StatusCode) -> ApiError {
    let msg = match (kind, status.as_u16()) {
        (_, 401 | 403) => {
            "Khóa API Trợ lý AI không hợp lệ hoặc đã hết hiệu lực. Vui lòng kiểm tra trong Quản trị Hệ thống → Trợ lý AI."
        }
        (_, 402) => {
            "Tài khoản nhà cung cấp AI đã hết số dư (credit). Vui lòng nạp thêm hoặc chọn model miễn phí."
        }
        (AiProviderKind::Gemini, 400 | 404) => {
            "Mã model hoặc địa chỉ Google Gemini API không hợp lệ. Hãy bấm 'Tải danh sách model mới nhất' để chọn đúng mã model đang khả dụng."
        }
        (AiProviderKind::OpenAiCompatible, 400 | 404) => {
            "Mã model hoặc địa chỉ API AI không hợp lệ. Hãy bấm 'Tải danh sách model mới nhất' để chọn model khả dụng (với OpenRouter dùng dạng vendor/model như google/gemini-2.5-flash hoặc openrouter/free)."
        }
        (AiProviderKind::Gemini, 429) => {
            "Model Google Gemini này đang vượt giới hạn tốc độ hoặc hết hạn mức miễn phí (429). Hãy bấm 'Tải danh sách model mới nhất' để chuyển sang model Gemini khác hoặc thử lại sau."
        }
        (AiProviderKind::OpenAiCompatible, 429) => {
            "Nhà cung cấp AI đang quá tải hoặc vượt giới hạn tốc độ (429). Vui lòng đổi model khác hoặc thử lại sau."
        }
        _ => "Dịch vụ Trợ lý AI tạm thời gián đoạn.",
    };
    ApiError::new(ErrorCode::DatabaseUnavailable, msg)
}

pub struct GeminiProvider {
    base_url: String,
    api_key: String,
    model: String,
    allow_local: bool,
}

impl LlmProvider for GeminiProvider {
    fn complete<'a>(&'a self, req: LlmRequest) -> BoxFuture<'a, Result<LlmResponse, ApiError>> {
        Box::pin(async move {
            let client = crate::config_ai::build_pinned_ai_client(
                &self.base_url,
                self.allow_local,
                CONNECT_TIMEOUT,
                HTTP_TIMEOUT,
            )
            .await?;
            let url = format!("{}/models/{}:generateContent", self.base_url, self.model);
            let payload = build_gemini_payload(&req);
            let resp = client
                .post(url)
                .header("x-goog-api-key", &self.api_key)
                .json(&payload)
                .send()
                .await
                .map_err(|err| {
                    tracing::warn!(error = %err.without_url(), "Lỗi kết nối tới Gemini API");
                    ApiError::new(
                        ErrorCode::DatabaseUnavailable,
                        "Không kết nối được dịch vụ Trợ lý AI. Vui lòng thử lại sau.",
                    )
                })?;

            let status = resp.status();
            if !status.is_success() {
                tracing::warn!(status = %status, "Gemini API trả về mã lỗi");
                return Err(map_upstream_error(AiProviderKind::Gemini, status));
            }
            let body = read_json_bounded(resp).await?;
            parse_gemini_response(&body)
        })
    }
}

pub struct OpenAiCompatProvider {
    base_url: String,
    api_key: String,
    model: String,
    allow_local: bool,
}

impl LlmProvider for OpenAiCompatProvider {
    fn complete<'a>(&'a self, req: LlmRequest) -> BoxFuture<'a, Result<LlmResponse, ApiError>> {
        Box::pin(async move {
            let client = crate::config_ai::build_pinned_ai_client(
                &self.base_url,
                self.allow_local,
                CONNECT_TIMEOUT,
                HTTP_TIMEOUT,
            )
            .await?;
            let url = format!("{}/chat/completions", self.base_url);
            let payload = build_openai_payload(&self.model, &req);
            let resp = client
                .post(url)
                .bearer_auth(&self.api_key)
                .json(&payload)
                .send()
                .await
                .map_err(|err| {
                    tracing::warn!(error = %err.without_url(), "Lỗi kết nối tới OpenAI-compatible API");
                    ApiError::new(
                        ErrorCode::DatabaseUnavailable,
                        "Không kết nối được dịch vụ Trợ lý AI. Vui lòng thử lại sau.",
                    )
                })?;

            let status = resp.status();
            if !status.is_success() {
                tracing::warn!(status = %status, "OpenAI-compatible API trả về mã lỗi");
                return Err(map_upstream_error(AiProviderKind::OpenAiCompatible, status));
            }
            let body = read_json_bounded(resp).await?;
            parse_openai_response(&body)
        })
    }
}

/// Nhà cung cấp giả lập chạy 100% offline cho unit/integration test.
#[derive(Default)]
pub struct MockLlmProvider {
    responses: Mutex<VecDeque<Result<LlmResponse, ApiError>>>,
    recorded: Mutex<Vec<LlmRequest>>,
}

impl MockLlmProvider {
    pub fn new(responses: Vec<Result<LlmResponse, ApiError>>) -> Self {
        Self {
            responses: Mutex::new(VecDeque::from(responses)),
            recorded: Mutex::new(Vec::new()),
        }
    }

    pub fn recorded_requests(&self) -> Vec<LlmRequest> {
        self.recorded
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }
}

impl LlmProvider for MockLlmProvider {
    fn complete<'a>(&'a self, req: LlmRequest) -> BoxFuture<'a, Result<LlmResponse, ApiError>> {
        Box::pin(async move {
            self.recorded
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(req);
            let next = self
                .responses
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .pop_front();
            next.unwrap_or_else(|| {
                Err(ApiError::new(
                    ErrorCode::Internal,
                    "MockLlmProvider hết phản hồi mẫu.",
                ))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::assistant::dto::LlmUsage;

    #[tokio::test]
    async fn mock_provider_records_requests_and_returns_scripted_responses() {
        let mock = MockLlmProvider::new(vec![Ok(LlmResponse {
            text: Some("Xin chào".to_owned()),
            tool_calls: vec![],
            usage: LlmUsage::default(),
        })]);
        let req = LlmRequest {
            system_prompt: "sys".to_owned(),
            messages: vec![],
            tools: vec![],
            max_output_tokens: 256,
        };
        let res = mock.complete(req.clone()).await.unwrap();
        assert_eq!(res.text.as_deref(), Some("Xin chào"));
        assert_eq!(mock.recorded_requests().len(), 1);
        assert!(mock.complete(req).await.is_err());
    }
}
