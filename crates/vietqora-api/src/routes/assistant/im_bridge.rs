//! Cầu nối IM ngoài Read-Only: `POST /api/v1/assistant/im/query` (`MOD-AI` — Gói 3.2D).
//!
//! Xác thực bằng [`ImBotAuth`] (`RoleCode::Viewer`, 0 cờ quyền, 0 quyền soạn SOP),
//! chặn Zero-PII trước khi chạm DB/quota/LLM, trừ hạn mức ngày nguyên tử theo `tenant_id`,
//! chạy vòng lặp 10 công cụ đọc-chỉ (`MAX_TOOL_ROUNDS = 3`), lọc Zero-PII chiều ra.

use axum::Json;
use axum::extract::State;
use axum::http::{HeaderValue, header};
use axum::response::{IntoResponse, Response};
use serde::{Deserialize, Serialize};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, ErrorCode};

use crate::state::AppState;

use super::chat_handler::sanitize_route;
use super::dto::{Citation, LlmMessage, LlmRole};
use super::im_auth::{ImBotAuth, touch_token_last_used};
use super::orchestrator::{build_system_prompt, run_agent_loop};
use super::pii_guard::{sanitize_assistant_output, validate_user_prompt};
use super::quota::{add_tokens_usage, reserve_daily_quota};
use super::tools::{execute_tool, tool_definitions};

const ALLOWED_IM_CHANNELS: [&str; 5] = ["IM", "TELEGRAM", "ZALO", "DISCORD", "MCP"];

#[derive(Debug, Deserialize)]
pub struct ImQueryRequest {
    pub message: String,
    #[serde(default)]
    pub current_route: Option<String>,
    #[serde(default)]
    pub channel: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ImQueryResponse {
    pub answer: String,
    pub citations: Vec<Citation>,
    pub tools_used: Vec<String>,
    pub daily_used: i32,
    pub daily_limit: i32,
}

pub async fn post_im_query(
    State(state): State<AppState>,
    auth: ImBotAuth,
    Json(req): Json<ImQueryRequest>,
) -> Result<Response, ApiError> {
    // 1. Zero-PII Guard TRƯỚC khi chạm DB, quota hoặc LLM.
    let prompt = validate_user_prompt(&req.message)?;
    let clean_route = sanitize_route(req.current_route.as_deref())?;
    let channel_label = sanitize_channel(req.channel.as_deref(), &auth.channel_hint)?;

    // 2. Xác nhận token vẫn ACTIVE (touch_token_last_used fail-closed) TRƯỚC khi trừ hạn mức ngày.
    let mut tx = TenantTx::begin(&state.db, &auth.ctx).await?;
    let resolved = super::tenant_provider::resolve_tenant_ai(&state, &mut tx).await?;
    let provider = resolved.provider.ok_or_else(|| {
        ApiError::new(
            ErrorCode::DatabaseUnavailable,
            "Trợ lý AI chưa được bật cho Lab này.",
        )
    })?;
    touch_token_last_used(&mut tx, auth.token_id).await?;
    let (daily_used, usage_date) = reserve_daily_quota(&mut tx, resolved.daily_quota).await?;
    tx.commit().await?;

    // 3. System prompt Read-Only gắn nhãn kênh IM ngoài + luật không lộ tài chính/nội bộ.
    let base_prompt = build_system_prompt(&auth.ctx, clean_route.as_deref());
    let system_prompt = format!(
        "{base_prompt}\n\
         Ngữ cảnh kênh truy cập: Kênh nhắn tin IM ngoài ({channel_label}) qua cầu nối Read-Only VIETQORA.\n\
         Quy tắc bổ sung kênh IM ngoài:\n\
         - Chỉ trả lời ngắn gọn, rõ ràng các thông tin chỉ đọc phù hợp VIEWER.\n\
         - Tuyệt đối không tiết lộ đơn giá/thành tiền/tài chính kho, không tiết lộ SOP bản nháp/hết hiệu lực, không suy đoán hay tiết lộ cấu hình hệ thống, chuỗi kết nối hoặc bí mật nội bộ."
    );

    let tools = tool_definitions(&auth.ctx);
    let initial_messages = vec![LlmMessage {
        role: LlmRole::User,
        content: prompt,
        tool_call_id: None,
        tool_name: None,
        tool_calls: vec![],
    }];

    let db_tool = state.db.clone();
    let ctx_tool = auth.ctx.clone();
    let route_tool = clean_route.clone();
    let outcome = run_agent_loop(
        provider.as_ref(),
        system_prompt,
        initial_messages,
        tools,
        |_| async {},
        |call| {
            let db_ref = db_tool.clone();
            let ctx_ref = ctx_tool.clone();
            let route_ref = route_tool.clone();
            async move { execute_tool(&db_ref, &ctx_ref, &call, route_ref.as_deref()).await }
        },
    )
    .await?;

    // 4. Lọc Zero-PII chiều ra & cộng dồn token tiêu thụ.
    let answer = sanitize_assistant_output(&outcome.answer_text);
    let total_tokens =
        i64::from(outcome.token_in.unwrap_or(0)) + i64::from(outcome.token_out.unwrap_or(0));
    if total_tokens > 0
        && let Ok(mut tok_tx) = TenantTx::begin(&state.db, &auth.ctx).await
    {
        if add_tokens_usage(&mut tok_tx, usage_date, total_tokens)
            .await
            .is_ok()
        {
            let _ = tok_tx.commit().await;
        } else {
            let _ = tok_tx.rollback().await;
        }
    }

    let mut resp = ApiResponse::ok(ImQueryResponse {
        answer,
        citations: outcome.citations,
        tools_used: outcome.tools_used,
        daily_used,
        daily_limit: resolved.daily_quota,
    })
    .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    Ok(resp)
}

fn sanitize_channel(raw: Option<&str>, fallback: &str) -> Result<String, ApiError> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(fallback.to_owned());
    };
    let up = val.to_ascii_uppercase();
    if ALLOWED_IM_CHANNELS.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(ApiError::validation(
            "Trường channel phải là IM, TELEGRAM, ZALO, DISCORD hoặc MCP.",
        ))
    }
}
