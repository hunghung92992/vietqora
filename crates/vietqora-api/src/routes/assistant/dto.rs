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
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thought_signature: Option<String>,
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

/// Tóm tắt một hội thoại AI thuộc chính người dùng hiện tại.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationSummary {
    pub id: Uuid,
    pub title: String,
    pub last_route: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

/// Một tin nhắn đã lưu trong hội thoại AI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AssistantMessageItem {
    pub id: Uuid,
    pub role: String,
    pub content: String,
    pub citations: Vec<Citation>,
    pub tools_used: Vec<String>,
    pub token_in: Option<i32>,
    pub token_out: Option<i32>,
    pub created_at: String,
}

/// Sự kiện SSE `meta` mở đầu luồng trả lời.
#[derive(Debug, Clone, Serialize)]
pub struct SseMetaPayload {
    pub conversation_id: Uuid,
    pub daily_used: i32,
    pub daily_limit: i32,
}

/// Sự kiện SSE `tool` báo tên công cụ đọc-chỉ đang tra cứu.
#[derive(Debug, Clone, Serialize)]
pub struct SseToolPayload {
    pub name: String,
    pub label: String,
}

/// Sự kiện SSE `delta` truyền từng đoạn văn bản câu trả lời.
#[derive(Debug, Clone, Serialize)]
pub struct SseDeltaPayload {
    pub text: String,
}

/// Sự kiện SSE `citations` đính kèm danh sách nguồn trích dẫn.
#[derive(Debug, Clone, Serialize)]
pub struct SseCitationsPayload {
    pub citations: Vec<Citation>,
}

/// Sự kiện SSE `done` kết thúc luồng sau khi đã lưu tin nhắn `ASSISTANT`.
#[derive(Debug, Clone, Serialize)]
pub struct SseDonePayload {
    pub conversation_id: Uuid,
    pub message_id: Uuid,
    pub tools_used: Vec<String>,
}

/// Sự kiện SSE `error` khi phát sinh lỗi trong quá trình xử lý.
#[derive(Debug, Clone, Serialize)]
pub struct SseErrorPayload {
    pub code: String,
    pub detail: String,
}

/// Metadata của một Scoped IM/MCP Bot Token (tuyệt đối không chứa `raw_token` hay `token_hash`).
#[derive(Debug, Clone, Serialize)]
pub struct ImBotTokenItem {
    pub id: Uuid,
    pub label: String,
    pub channel_hint: String,
    pub token_prefix: String,
    pub status: String,
    pub expires_at: Option<String>,
    pub last_used_at: Option<String>,
    pub revoked_at: Option<String>,
    pub created_at: String,
}

#[derive(sqlx::FromRow)]
pub(super) struct ImBotTokenRow {
    pub id: Uuid,
    pub label: String,
    pub channel_hint: String,
    pub token_prefix: String,
    pub status: String,
    pub expires_at: Option<chrono::DateTime<chrono::Utc>>,
    pub last_used_at: Option<chrono::DateTime<chrono::Utc>>,
    pub revoked_at: Option<chrono::DateTime<chrono::Utc>>,
    pub created_at: chrono::DateTime<chrono::Utc>,
}

impl From<ImBotTokenRow> for ImBotTokenItem {
    fn from(r: ImBotTokenRow) -> Self {
        Self {
            id: r.id,
            label: r.label,
            channel_hint: r.channel_hint,
            token_prefix: r.token_prefix,
            status: r.status,
            expires_at: r.expires_at.map(|ts| ts.to_rfc3339()),
            last_used_at: r.last_used_at.map(|ts| ts.to_rfc3339()),
            revoked_at: r.revoked_at.map(|ts| ts.to_rfc3339()),
            created_at: r.created_at.to_rfc3339(),
        }
    }
}

/// Yêu cầu tạo Scoped Bot Token mới cho kênh IM ngoài / MCP.
#[derive(Debug, Deserialize)]
pub struct CreateImBotTokenRequest {
    pub label: String,
    #[serde(default)]
    pub channel_hint: Option<String>,
    #[serde(default)]
    pub expires_in_days: Option<i64>,
}

/// Phản hồi tạo Scoped Bot Token (trả `raw_token` ĐÚNG 1 LẦN DUY NHẤT; che trong `Debug`).
#[derive(Serialize)]
pub struct CreateImBotTokenResponse {
    pub token: ImBotTokenItem,
    pub raw_token: String,
}

impl std::fmt::Debug for CreateImBotTokenResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("CreateImBotTokenResponse")
            .field("token", &self.token)
            .field("raw_token", &"<redacted>")
            .finish()
    }
}
