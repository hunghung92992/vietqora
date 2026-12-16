//! Kiểu dữ liệu truyền tải và mô hình gọi LLM cho Trợ lý AI (`MOD-AI`).

use std::borrow::Cow;

use serde::{Deserialize, Serialize};
use uuid::Uuid;

/// Trạng thái bật/tắt và hạn mức ngày của Trợ lý AI theo Lab.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantStatusResponse {
    pub enabled: bool,
    pub daily_used: i32,
    pub daily_limit: i32,
    pub phase: Cow<'static, str>,
}

/// Yêu cầu gửi tin nhắn chat tới Trợ lý AI.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct ChatRequest {
    pub conversation_id: Option<Uuid>,
    pub message: String,
    pub current_route: Option<String>,
}

/// Nguồn trích dẫn gắn kèm câu trả lời của AI (tool DB, SOP hoặc HDSD).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Citation {
    pub source_type: String,
    pub label: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub queried_at: Option<String>,
}

/// Vai trò thông điệp trao đổi với nhà cung cấp LLM.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LlmRole {
    System,
    User,
    Assistant,
    Tool,
}

/// Đặc tả một công cụ đọc-chỉ được phép gọi bởi LLM.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ToolSpec {
    pub name: &'static str,
    pub description: &'static str,
    pub parameters_schema: serde_json::Value,
}

/// Yêu cầu gọi công cụ trả về từ LLM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    pub name: String,
    pub arguments: serde_json::Value,
}

/// Một lượt thông điệp gửi tới LLM.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LlmMessage {
    pub role: LlmRole,
    pub content: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_name: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub tool_calls: Vec<ToolCall>,
}

/// Yêu cầu hoàn tất hội thoại gửi tới [`super::provider::LlmProvider`].
#[derive(Debug, Clone, PartialEq)]
pub struct LlmRequest {
    pub system_prompt: String,
    pub messages: Vec<LlmMessage>,
    pub tools: Vec<ToolSpec>,
    pub max_output_tokens: u32,
}

/// Thống kê token trả về từ LLM (nếu nhà cung cấp có báo cáo).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LlmUsage {
    pub input_tokens: Option<i32>,
    pub output_tokens: Option<i32>,
}

/// Kết quả chuẩn hóa trả về từ [`super::provider::LlmProvider`].
#[derive(Debug, Clone, PartialEq)]
pub struct LlmResponse {
    pub text: Option<String>,
    pub tool_calls: Vec<ToolCall>,
    pub usage: LlmUsage,
}
