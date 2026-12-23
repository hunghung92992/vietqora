//! Handler `POST /api/v1/assistant/chat` — xác thực Zero-PII, cấp quota nguyên tử, khởi tạo SSE.

use std::convert::Infallible;

use axum::Json;
use axum::extract::{Extension, State};
use axum::http::{HeaderName, HeaderValue, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use sqlx::Row;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ErrorCode, TenantContext};

use crate::routes::mod014_equipment::ensure_lab_read_access;
use crate::state::AppState;

use super::chat_stream::{StreamTurnParams, stream_assistant_turn};
use super::dto::{ChatRequest, LlmMessage, LlmRole};
use super::orchestrator::MAX_HISTORY_MESSAGES;
use super::pii_guard::validate_user_prompt;
use super::quota::{db_unavailable, reserve_daily_quota};

const MAX_ROUTE_CHARS: usize = 64;

pub async fn post_chat(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<ChatRequest>,
) -> Result<Response, ApiError> {
    ensure_lab_read_access(&ctx)?;
    // 1. Zero-PII Guard TRƯỚC khi chạm DB, quota hoặc LLM.
    let prompt = validate_user_prompt(&req.message)?;
    let clean_route = sanitize_route(req.current_route.as_deref())?;

    // 2. Xác minh hội thoại + cấp phát quota nguyên tử + lưu tin nhắn USER trong 1 TenantTx ngắn.
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let resolved = super::tenant_provider::resolve_tenant_ai(&state, &mut tx).await?;
    let provider = resolved.provider.ok_or_else(|| {
        ApiError::new(
            ErrorCode::DatabaseUnavailable,
            "Trợ lý AI chưa được bật cho Lab này.",
        )
    })?;
    let conv_id = match req.conversation_id {
        Some(cid) => {
            let exists: Option<Uuid> = sqlx::query_scalar(
                "SELECT id FROM public.ai_conversations WHERE id = $1 AND tenant_id = $2 AND user_id = $3",
            )
            .bind(cid)
            .bind(ctx.tenant_id)
            .bind(ctx.user_id)
            .fetch_optional(&mut **tx.tx_mut())
            .await
            .map_err(|e| db_unavailable("verify_conversation_owner", e))?;
            if exists.is_none() {
                return Err(ApiError::not_found("Không tìm thấy hội thoại Trợ lý AI."));
            }
            cid
        }
        None => Uuid::new_v4(),
    };

    let (daily_used, usage_date) = reserve_daily_quota(&mut tx, resolved.daily_quota).await?;

    if req.conversation_id.is_none() {
        let title = build_conversation_title(&prompt);
        sqlx::query(
            "INSERT INTO public.ai_conversations (id, tenant_id, user_id, title, last_route) VALUES ($1, $2, $3, $4, $5)",
        )
        .bind(conv_id)
        .bind(ctx.tenant_id)
        .bind(ctx.user_id)
        .bind(&title)
        .bind(clean_route.as_deref())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| db_unavailable("insert_conversation", e))?;
    } else {
        sqlx::query(
            "UPDATE public.ai_conversations SET last_route = COALESCE($4, last_route) WHERE id = $1 AND tenant_id = $2 AND user_id = $3",
        )
        .bind(conv_id)
        .bind(ctx.tenant_id)
        .bind(ctx.user_id)
        .bind(clean_route.as_deref())
        .execute(&mut **tx.tx_mut())
        .await
        .map_err(|e| db_unavailable("update_conversation_route", e))?;
    }

    let history_rows = sqlx::query(
        r#"
        SELECT role, content
        FROM public.ai_messages
        WHERE conversation_id = $1 AND tenant_id = $2 AND user_id = $3
        ORDER BY created_at DESC, id DESC
        LIMIT $4
        "#,
    )
    .bind(conv_id)
    .bind(ctx.tenant_id)
    .bind(ctx.user_id)
    .bind(MAX_HISTORY_MESSAGES)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("load_chat_history", e))?;

    sqlx::query(
        "INSERT INTO public.ai_messages (tenant_id, conversation_id, user_id, role, content) VALUES ($1, $2, $3, 'USER', $4)",
    )
    .bind(ctx.tenant_id)
    .bind(conv_id)
    .bind(ctx.user_id)
    .bind(&prompt)
    .execute(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("insert_user_message", e))?;

    tx.commit().await?;

    let mut llm_messages: Vec<LlmMessage> = history_rows
        .into_iter()
        .rev()
        .map(|r| {
            let role_str: String = r.try_get("role").unwrap_or_default();
            let role = if role_str == "ASSISTANT" {
                LlmRole::Assistant
            } else {
                LlmRole::User
            };
            LlmMessage {
                role,
                content: r.try_get("content").unwrap_or_default(),
                tool_call_id: None,
                tool_name: None,
                tool_calls: vec![],
            }
        })
        .collect();
    llm_messages.push(LlmMessage {
        role: LlmRole::User,
        content: prompt,
        tool_call_id: None,
        tool_name: None,
        tool_calls: vec![],
    });

    let (tx_ev, rx_ev) = mpsc::channel::<Result<Event, Infallible>>(32);
    let params = StreamTurnParams {
        tx_ev,
        db: state.db.clone(),
        provider,
        ctx,
        conv_id,
        current_route: clean_route,
        llm_messages,
        daily_used,
        daily_limit: resolved.daily_quota,
        usage_date,
    };
    tokio::spawn(async move {
        stream_assistant_turn(params).await;
    });

    let mut resp = Sse::new(ReceiverStream::new(rx_ev))
        .keep_alive(KeepAlive::default())
        .into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp.headers_mut().insert(
        HeaderName::from_static("x-accel-buffering"),
        HeaderValue::from_static("no"),
    );
    Ok(resp)
}

/// Kiểm soát chặt `current_route`: chỉ nhận đường dẫn ASCII `[a-zA-Z0-9/_-]`, không `..`/`//`, không PII.
pub(super) fn sanitize_route(raw: Option<&str>) -> Result<Option<String>, ApiError> {
    let Some(r) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if r.len() > MAX_ROUTE_CHARS
        || !r.starts_with('/')
        || r.contains("..")
        || r.contains("//")
        || !r
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '/' | '-' | '_'))
    {
        return Err(ApiError::validation(
            "Đường dẫn current_route không hợp lệ.",
        ));
    }
    validate_user_prompt(r)?;
    Ok(Some(r.to_owned()))
}

fn build_conversation_title(prompt: &str) -> String {
    let single_line: String = prompt
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .chars()
        .take(80)
        .collect();
    if single_line.is_empty() {
        "Hội thoại mới".to_owned()
    } else {
        single_line
    }
}
