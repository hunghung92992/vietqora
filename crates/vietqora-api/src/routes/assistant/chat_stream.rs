//! Luồng nền SSE và lưu trữ tin nhắn `ASSISTANT` cho `POST /api/v1/assistant/chat`.

use std::convert::Infallible;
use std::sync::Arc;

use axum::response::sse::Event;
use chrono::NaiveDate;
use tokio::sync::mpsc;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

use super::dto::{
    LlmMessage, SseCitationsPayload, SseDeltaPayload, SseDonePayload, SseErrorPayload,
    SseMetaPayload, SseToolPayload,
};
use super::orchestrator::{AgentOutcome, build_system_prompt, chunk_text_for_sse, run_agent_loop};
use super::pii_guard::sanitize_assistant_output;
use super::provider::LlmProvider;
use super::quota::{add_tokens_usage, db_unavailable};
use super::tools::{execute_tool, tool_definitions, tool_display_label};

pub(super) struct StreamTurnParams {
    pub tx_ev: mpsc::Sender<Result<Event, Infallible>>,
    pub db: sqlx::PgPool,
    pub provider: Arc<dyn LlmProvider>,
    pub ctx: TenantContext,
    pub conv_id: Uuid,
    pub current_route: Option<String>,
    pub llm_messages: Vec<LlmMessage>,
    pub daily_used: i32,
    pub daily_limit: i32,
    pub usage_date: NaiveDate,
}

pub(super) async fn stream_assistant_turn(params: StreamTurnParams) {
    let StreamTurnParams {
        tx_ev,
        db,
        provider,
        ctx,
        conv_id,
        current_route,
        llm_messages,
        daily_used,
        daily_limit,
        usage_date,
    } = params;

    send_sse(
        &tx_ev,
        "meta",
        &SseMetaPayload {
            conversation_id: conv_id,
            daily_used,
            daily_limit,
        },
    )
    .await;

    let system_prompt = build_system_prompt(&ctx, current_route.as_deref());
    let tools = tool_definitions(&ctx);
    let tx_tool = tx_ev.clone();
    let db_tool = db.clone();
    let ctx_tool = ctx.clone();
    let route_tool = current_route.clone();

    let loop_fut = run_agent_loop(
        provider.as_ref(),
        system_prompt,
        llm_messages,
        tools,
        |tool_name| {
            let tx_ref = tx_tool.clone();
            let payload = SseToolPayload {
                name: tool_name.to_owned(),
                label: tool_display_label(tool_name).to_owned(),
            };
            async move {
                send_sse(&tx_ref, "tool", &payload).await;
            }
        },
        |call| {
            let db_ref = db_tool.clone();
            let ctx_ref = ctx_tool.clone();
            let route_ref = route_tool.clone();
            async move { execute_tool(&db_ref, &ctx_ref, &call, route_ref.as_deref()).await }
        },
    );

    let outcome = tokio::select! {
        _ = tx_ev.closed() => return,
        res = loop_fut => res,
    };

    let mut outcome = match outcome {
        Ok(o) => o,
        Err(err) => {
            send_sse(
                &tx_ev,
                "error",
                &SseErrorPayload {
                    code: err.code.as_str().to_owned(),
                    detail: err.detail,
                },
            )
            .await;
            return;
        }
    };

    // Cưỡng chế Zero-PII chiều ra TRƯỚC khi phát delta và TRƯỚC khi lưu PostgreSQL.
    outcome.answer_text = sanitize_assistant_output(&outcome.answer_text);

    for chunk in chunk_text_for_sse(&outcome.answer_text, 120) {
        if !send_sse(&tx_ev, "delta", &SseDeltaPayload { text: chunk }).await {
            break;
        }
    }
    send_sse(
        &tx_ev,
        "citations",
        &SseCitationsPayload {
            citations: outcome.citations.clone(),
        },
    )
    .await;

    match persist_assistant_message(&db, &ctx, conv_id, usage_date, &outcome).await {
        Ok(message_id) => {
            send_sse(
                &tx_ev,
                "done",
                &SseDonePayload {
                    conversation_id: conv_id,
                    message_id,
                    tools_used: outcome.tools_used,
                },
            )
            .await;
        }
        Err(err) => {
            send_sse(
                &tx_ev,
                "error",
                &SseErrorPayload {
                    code: err.code.as_str().to_owned(),
                    detail: err.detail,
                },
            )
            .await;
        }
    }
}

async fn persist_assistant_message(
    db: &sqlx::PgPool,
    ctx: &TenantContext,
    conv_id: Uuid,
    usage_date: NaiveDate,
    outcome: &AgentOutcome,
) -> Result<Uuid, ApiError> {
    let total_tokens =
        i64::from(outcome.token_in.unwrap_or(0)) + i64::from(outcome.token_out.unwrap_or(0));
    let mut tx = TenantTx::begin(db, ctx).await?;
    let citations_json =
        serde_json::to_value(&outcome.citations).unwrap_or_else(|_| serde_json::json!([]));
    let insert_res = sqlx::query_scalar::<_, Uuid>(
        r#"
        INSERT INTO public.ai_messages
          (tenant_id, conversation_id, user_id, role, content, citations_json, tools_used, token_in, token_out)
        VALUES ($1, $2, $3, 'ASSISTANT', $4, $5, $6, $7, $8)
        RETURNING id
        "#,
    )
    .bind(ctx.tenant_id)
    .bind(conv_id)
    .bind(ctx.user_id)
    .bind(&outcome.answer_text)
    .bind(&citations_json)
    .bind(&outcome.tools_used)
    .bind(outcome.token_in)
    .bind(outcome.token_out)
    .fetch_one(&mut **tx.tx_mut())
    .await;

    match insert_res {
        Ok(msg_id) => {
            add_tokens_usage(&mut tx, usage_date, total_tokens).await?;
            tx.commit().await?;
            Ok(msg_id)
        }
        Err(err) => {
            let _ = tx.rollback().await;
            let is_fk_deleted = err
                .as_database_error()
                .and_then(|d| d.code())
                .is_some_and(|c| c == "23503");
            if is_fk_deleted {
                if let Ok(mut tok_tx) = TenantTx::begin(db, ctx).await {
                    let _ = add_tokens_usage(&mut tok_tx, usage_date, total_tokens).await;
                    let _ = tok_tx.commit().await;
                }
                return Err(ApiError::not_found(
                    "Hội thoại đã bị xóa trong lúc Trợ lý AI đang xử lý.",
                ));
            }
            Err(db_unavailable("persist_assistant_message", err))
        }
    }
}

async fn send_sse<T: serde::Serialize>(
    tx: &mpsc::Sender<Result<Event, Infallible>>,
    event_name: &str,
    payload: &T,
) -> bool {
    match Event::default().event(event_name).json_data(payload) {
        Ok(ev) => tx.send(Ok(ev)).await.is_ok(),
        Err(_) => false,
    }
}
