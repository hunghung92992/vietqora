use std::sync::Arc;

use axum::Router;
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sqlx::PgPool;
use uuid::Uuid;

use vietqora_api::routes::assistant::dto::ToolCall;
use vietqora_api::routes::assistant::provider::MockLlmProvider;

use super::helpers::{make_mock, mock_text_resp, mock_tool_resp, send_json};

pub const TOKENS_URL: &str = "/api/v1/assistant/im/tokens";

pub fn tc(id: &str, name: &str, arguments: Value) -> ToolCall {
    ToolCall {
        id: id.into(),
        name: name.into(),
        arguments,
    }
}

pub fn make_security_tool_mock(tag: &str, final_text: &str) -> Arc<MockLlmProvider> {
    make_mock(vec![
        mock_tool_resp(vec![
            tc(
                "t_inv",
                "get_inventory_alerts",
                json!({ "days_ahead": 365 }),
            ),
            tc(
                "t_sop",
                "search_sop_and_knowledge",
                json!({ "query": format!("AISEC-{tag}") }),
            ),
            tc("t_eqa", "get_eqa_overview", json!({ "days_ahead": 365 })),
        ]),
        mock_text_resp(final_text),
    ])
}

pub async fn create_im_token(app: &Router, admin_jwt: &str, label: &str) -> (String, String) {
    let (st, body) = send_json(
        app,
        Method::POST,
        TOKENS_URL,
        Some(admin_jwt),
        Some(json!({ "label": label, "channel_hint": "TELEGRAM", "expires_in_days": 30 })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo token lỗi: {body}");
    let id = body["data"]["token"]["id"].as_str().unwrap().to_owned();
    let raw = body["data"]["raw_token"].as_str().unwrap().to_owned();
    (id, raw)
}

pub async fn revoke_im_token(app: &Router, admin_jwt: &str, id: &str) -> StatusCode {
    send_json(
        app,
        Method::POST,
        &format!("{TOKENS_URL}/{id}/revoke"),
        Some(admin_jwt),
        None,
    )
    .await
    .0
}

pub async fn mcp_method(
    app: &Router,
    bot_tok: Option<&str>,
    id: Option<i32>,
    method: &str,
    params: Option<Value>,
) -> (StatusCode, Value) {
    let mut req = json!({ "jsonrpc": "2.0", "method": method });
    if let Some(i) = id {
        req["id"] = json!(i);
    }
    if let Some(p) = params {
        req["params"] = p;
    }
    send_json(
        app,
        Method::POST,
        "/api/v1/assistant/im/mcp",
        bot_tok,
        Some(req),
    )
    .await
}

pub async fn mcp_tool_call(
    app: &Router,
    bot_tok: &str,
    id: i32,
    name: &str,
    arguments: Value,
) -> (StatusCode, Value) {
    mcp_method(
        app,
        Some(bot_tok),
        Some(id),
        "tools/call",
        Some(json!({ "name": name, "arguments": arguments })),
    )
    .await
}

pub async fn im_query(app: &Router, bot_tok: Option<&str>, message: &str) -> (StatusCode, Value) {
    send_json(
        app,
        Method::POST,
        "/api/v1/assistant/im/query",
        bot_tok,
        Some(json!({ "message": message })),
    )
    .await
}

pub async fn assert_non_admin_blocked(app: &Router, tok: &str) {
    let g = send_json(app, Method::GET, TOKENS_URL, Some(tok), None)
        .await
        .0;
    let p = send_json(
        app,
        Method::POST,
        TOKENS_URL,
        Some(tok),
        Some(json!({ "label": "Denied" })),
    )
    .await
    .0;
    assert_eq!((g, p), (StatusCode::FORBIDDEN, StatusCode::FORBIDDEN));
}

pub async fn query_three_mcp_tools(app: &Router, bot_tok: &str, tag: &str) -> String {
    let (s1, m_inv) = mcp_tool_call(
        app,
        bot_tok,
        1,
        "get_inventory_alerts",
        json!({ "days_ahead": 365 }),
    )
    .await;
    let (s2, m_sop) = mcp_tool_call(
        app,
        bot_tok,
        2,
        "search_sop_and_knowledge",
        json!({ "query": format!("AISEC-{tag}") }),
    )
    .await;
    let (s3, m_eqa) = mcp_tool_call(
        app,
        bot_tok,
        3,
        "get_eqa_overview",
        json!({ "days_ahead": 365 }),
    )
    .await;
    assert_eq!(
        (s1, s2, s3),
        (StatusCode::OK, StatusCode::OK, StatusCode::OK)
    );
    format!("{m_inv}{m_sop}{m_eqa}")
}

pub async fn reset_today_quota(db: &PgPool, tenant_id: Uuid) {
    sqlx::query(
        "UPDATE public.ai_usage_daily SET request_count = 0, tokens_total = 0 \
         WHERE tenant_id = $1 AND usage_date = (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date",
    )
    .bind(tenant_id)
    .execute(db)
    .await
    .unwrap();
}

pub async fn set_tenant_status_as_super(db: &PgPool, tenant_id: Uuid, status: &str) {
    let mut tx = db.begin().await.unwrap();
    let super_id: Uuid =
        sqlx::query_scalar("SELECT id FROM public.users WHERE role = 'SUPER_ADMIN' LIMIT 1")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    sqlx::query(
        "SELECT set_config('app.is_super', 'true', true), set_config('app.current_user_id', $1, true)",
    )
    .bind(super_id.to_string())
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query("UPDATE public.tenants SET status = $1 WHERE id = $2")
        .bind(status)
        .bind(tenant_id)
        .execute(&mut *tx)
        .await
        .unwrap();
    tx.commit().await.unwrap();
}

pub fn assert_no_financial_or_hidden_leak(payload: &str, tag: &str) {
    for forbidden in [
        "unit_price",
        "estimated_value",
        "cost_amount",
        &format!("SOP-AISEC-{tag}-DRF"),
        &format!("SOP-AISEC-{tag}-OBS"),
        &format!("R-VOID-{tag}"),
    ] {
        assert!(!payload.contains(forbidden), "lộ dữ liệu cấm: {forbidden}");
    }
}

pub async fn assert_token_audit_clean(db: &PgPool, tenant_id: Uuid, tok_id: &str, raw_tok: &str) {
    let rows: Vec<(String, Option<Value>)> = sqlx::query_as(
        "SELECT action, after_json FROM public.audit_logs \
         WHERE tenant_id = $1 AND module_code = 'MOD-AI' \
           AND action IN ('CREATE_IM_BOT_TOKEN', 'REVOKE_IM_BOT_TOKEN') \
         ORDER BY created_at DESC LIMIT 10",
    )
    .bind(tenant_id)
    .fetch_all(db)
    .await
    .unwrap();
    let dump = serde_json::to_string(&rows).unwrap();
    assert!(dump.contains("CREATE_IM_BOT_TOKEN") && dump.contains("REVOKE_IM_BOT_TOKEN"));
    assert!(dump.contains(tok_id) && dump.contains(&raw_tok[..12]) && !dump.contains(raw_tok));
}

pub async fn expire_token_now(db: &PgPool, tok_id: &str) {
    let id = Uuid::parse_str(tok_id).unwrap();
    sqlx::query(
        "UPDATE public.ai_im_bot_tokens SET expires_at = now() - interval '1 minute' WHERE id = $1",
    )
    .bind(id)
    .execute(db)
    .await
    .unwrap();
}

pub async fn assert_mcp_protocol_suite(app: &Router, raw_tok: &str) {
    let init_p = Some(json!({"protocolVersion": "2025-03-26", "capabilities": {}}));
    let (st_i, b_i) = mcp_method(app, Some(raw_tok), Some(1), "initialize", init_p).await;
    assert_eq!(st_i, StatusCode::OK);
    assert_eq!(
        b_i["result"]["serverInfo"]["name"],
        "vietqora-assistant-mcp"
    );
    for notif in ["notifications/initialized", "notifications/cancelled"] {
        assert_eq!(
            mcp_method(app, Some(raw_tok), None, notif, None).await.0,
            StatusCode::ACCEPTED
        );
    }
    let (st_l, b_l) = mcp_method(app, Some(raw_tok), Some(2), "tools/list", None).await;
    assert_eq!(
        (st_l, b_l["result"]["tools"].as_array().unwrap().len()),
        (StatusCode::OK, 8)
    );
    let (st_c, b_c) = mcp_tool_call(
        app,
        raw_tok,
        3,
        "search_app_guide",
        json!({"query": "Hard-Lock"}),
    )
    .await;
    assert_eq!(st_c, StatusCode::OK);
    assert_eq!(b_c["result"]["content"][0]["type"], "text");
    assert!(!b_c["result"]["citations"].as_array().unwrap().is_empty());
    let null_args = Some(json!({"name": "get_lab_shift_summary", "arguments": null}));
    assert_eq!(
        mcp_method(app, Some(raw_tok), Some(6), "tools/call", null_args)
            .await
            .0,
        StatusCode::OK
    );
    let (_, bad_t) = mcp_tool_call(app, raw_tok, 4, "delete_all_users", json!({})).await;
    assert_eq!(bad_t["error"]["code"], -32602);
    let (_, bad_m) = mcp_method(
        app,
        Some(raw_tok),
        Some(5),
        "tools/register",
        Some(json!({})),
    )
    .await;
    assert_eq!(bad_m["error"]["code"], -32601);
}
