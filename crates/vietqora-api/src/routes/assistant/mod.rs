//! Router & HTTP handlers cho Trợ lý AI VIETQORA (`MOD-AI` — Pha AI-1).
//!
//! 5 endpoint đọc-chỉ nghiệp vụ + lưu lịch sử chính chủ:
//! - `GET /api/v1/assistant/status`
//! - `GET /api/v1/assistant/conversations`
//! - `GET /api/v1/assistant/conversations/{id}/messages`
//! - `DELETE /api/v1/assistant/conversations/{id}`
//! - `POST /api/v1/assistant/chat` (`text/event-stream` SSE)

mod chat_handler;
mod chat_stream;
pub mod dto;
pub mod im_auth;
pub mod im_bridge;
pub mod im_mcp;
mod im_mcp_validate;
pub mod im_tokens;
pub mod knowledge;
pub mod knowledge_guide;
mod knowledge_guide_validation;
pub mod knowledge_handbook;
pub mod orchestrator;
pub mod pii_guard;
pub mod provider;
mod provider_gemini;
mod provider_openai;
pub mod quota;
pub mod settings;
mod settings_models;
mod settings_models_parse;
mod settings_oauth;
mod settings_types;
pub mod sop_rag;
mod tenant_provider;
pub mod tools;
pub mod tools_ops;
pub mod tools_ops_equipment;
pub mod tools_ops_extra;
pub mod tools_ops_inventory;
pub mod tools_ops_validation;
mod tools_schema;
mod validation_sanitizer;

use std::borrow::Cow;

use axum::Router;
use axum::extract::{DefaultBodyLimit, Extension, Path, State};
use axum::routing::{delete, get, post};
use chrono::{DateTime, Utc};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::routes::mod014_equipment::ensure_lab_read_access;
use crate::state::AppState;

use self::chat_handler::post_chat;
use self::dto::{AssistantMessageItem, AssistantStatusResponse, Citation, ConversationSummary};
use self::quota::{db_unavailable, get_daily_used};

const MAX_CONVERSATIONS_LIST: i64 = 30;
const MAX_MESSAGES_LIST: i64 = 100;
const MAX_CHAT_BODY_BYTES: usize = 16 * 1024;
const MAX_IM_BRIDGE_BODY_BYTES: usize = 8 * 1024;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/assistant/settings",
            get(settings::get_settings).put(settings::put_settings),
        )
        .route(
            "/api/v1/assistant/settings/test",
            post(settings::test_settings),
        )
        .route(
            "/api/v1/assistant/settings/models",
            post(settings_models::list_models),
        )
        .route(
            "/api/v1/assistant/settings/openrouter/exchange",
            post(settings_oauth::exchange),
        )
        .route("/api/v1/assistant/status", get(get_status))
        .route("/api/v1/assistant/conversations", get(list_conversations))
        .route(
            "/api/v1/assistant/conversations/{id}/messages",
            get(list_messages),
        )
        .route(
            "/api/v1/assistant/conversations/{id}",
            delete(delete_conversation),
        )
        .route(
            "/api/v1/assistant/chat",
            post(post_chat).layer(DefaultBodyLimit::max(MAX_CHAT_BODY_BYTES)),
        )
        .merge(im_tokens::router())
}

/// Router cầu nối IM & MCP Read-Only gắn ngoài `auth_middleware` (xác thực qua `ImBotAuth`).
pub fn im_bridge_router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/assistant/im/query",
            post(im_bridge::post_im_query).layer(DefaultBodyLimit::max(MAX_IM_BRIDGE_BODY_BYTES)),
        )
        .route(
            "/api/v1/assistant/im/mcp",
            post(im_mcp::post_im_mcp).layer(DefaultBodyLimit::max(MAX_IM_BRIDGE_BODY_BYTES)),
        )
}

async fn get_status(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<AssistantStatusResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    let resolved = tenant_provider::resolve_tenant_ai(&state, &mut tx).await?;
    let daily_used = get_daily_used(&mut tx).await?;
    let _ = tx.rollback().await;

    Ok(ApiResponse::ok(AssistantStatusResponse {
        enabled: resolved.provider.is_some(),
        daily_used,
        daily_limit: resolved.daily_quota,
        phase: Cow::Borrowed("AI-1"),
    }))
}

async fn list_conversations(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<ConversationSummary>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    let rows = sqlx::query(
        r#"
        SELECT id, title, last_route, created_at, updated_at
        FROM public.ai_conversations
        WHERE tenant_id = $1 AND user_id = $2
        ORDER BY updated_at DESC
        LIMIT $3
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(ctx.user_id)
    .bind(MAX_CONVERSATIONS_LIST)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("list_conversations", e))?;
    let _ = tx.rollback().await;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows {
        let created_at: DateTime<Utc> =
            r.try_get("created_at").map_err(|_| ApiError::internal())?;
        let updated_at: DateTime<Utc> =
            r.try_get("updated_at").map_err(|_| ApiError::internal())?;
        out.push(ConversationSummary {
            id: r.try_get("id").map_err(|_| ApiError::internal())?,
            title: r.try_get("title").map_err(|_| ApiError::internal())?,
            last_route: r.try_get("last_route").map_err(|_| ApiError::internal())?,
            created_at: created_at.to_rfc3339(),
            updated_at: updated_at.to_rfc3339(),
        });
    }
    Ok(ApiResponse::ok(out))
}

async fn list_messages(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(conversation_id): Path<Uuid>,
) -> Result<ApiResponse<Vec<AssistantMessageItem>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;

    let exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.ai_conversations WHERE id = $1 AND tenant_id = $2 AND user_id = $3",
    )
    .bind(conversation_id)
    .bind(ctx.tenant_id)
    .bind(ctx.user_id)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("list_messages_verify_owner", e))?;

    if exists.is_none() {
        return Err(ApiError::not_found("Không tìm thấy hội thoại Trợ lý AI."));
    }

    let rows = sqlx::query(
        r#"
        SELECT id, role, content, citations_json, tools_used, token_in, token_out, created_at
        FROM public.ai_messages
        WHERE conversation_id = $1 AND tenant_id = $2 AND user_id = $3
        ORDER BY created_at DESC, id DESC
        LIMIT $4
        "#,
    )
    .bind(conversation_id)
    .bind(ctx.tenant_id)
    .bind(ctx.user_id)
    .bind(MAX_MESSAGES_LIST)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("list_messages", e))?;
    let _ = tx.rollback().await;

    let mut out = Vec::with_capacity(rows.len());
    for r in rows.into_iter().rev() {
        let citations_val: serde_json::Value = r
            .try_get("citations_json")
            .unwrap_or_else(|_| serde_json::json!([]));
        let citations: Vec<Citation> = serde_json::from_value(citations_val).unwrap_or_default();
        let created_at: DateTime<Utc> =
            r.try_get("created_at").map_err(|_| ApiError::internal())?;
        out.push(AssistantMessageItem {
            id: r.try_get("id").map_err(|_| ApiError::internal())?,
            role: r.try_get("role").map_err(|_| ApiError::internal())?,
            content: r.try_get("content").map_err(|_| ApiError::internal())?,
            citations,
            tools_used: r.try_get("tools_used").map_err(|_| ApiError::internal())?,
            token_in: r.try_get("token_in").map_err(|_| ApiError::internal())?,
            token_out: r.try_get("token_out").map_err(|_| ApiError::internal())?,
            created_at: created_at.to_rfc3339(),
        });
    }
    Ok(ApiResponse::ok(out))
}

async fn delete_conversation(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(conversation_id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let deleted: Option<Uuid> = sqlx::query_scalar(
        "DELETE FROM public.ai_conversations WHERE id = $1 AND tenant_id = $2 AND user_id = $3 RETURNING id",
    )
    .bind(conversation_id)
    .bind(ctx.tenant_id)
    .bind(ctx.user_id)
    .fetch_optional(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("delete_conversation", e))?;

    if deleted.is_none() {
        return Err(ApiError::not_found("Không tìm thấy hội thoại Trợ lý AI."));
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({ "deleted": true, "id": conversation_id }),
    ))
}
