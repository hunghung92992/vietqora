//! MCP Streamable-HTTP Read-Only Endpoint: `POST /api/v1/assistant/im/mcp` (`MOD-AI` — Gói 3.2D).
//!
//! Giao thức JSON-RPC 2.0 tối giản cho sidecar `langbot-app/langbot`:
//! `initialize`, `notifications/*`, `ping`, `tools/list` (10 Read-Only Tools), `tools/call`.

use axum::Json;
use axum::body::Bytes;
use axum::extract::State;
use axum::http::{HeaderValue, StatusCode, header};
use axum::response::{IntoResponse, Response};
use serde_json::{Value, json};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ErrorCode};

use crate::state::AppState;

use super::dto::ToolCall;
use super::im_auth::{ImBotAuth, touch_token_last_used};
use super::im_mcp_validate::{parse_tool_call_params, validate_rpc_id};
use super::pii_guard::{contains_any_pii, sanitize_assistant_output};
use super::quota::reserve_daily_quota;
use super::tools::{execute_tool, tool_definitions};

const SUPPORTED_PROTOCOLS: [&str; 2] = ["2025-03-26", "2024-11-05"];
const DEFAULT_PROTOCOL: &str = "2025-03-26";

pub async fn post_im_mcp(State(state): State<AppState>, auth: ImBotAuth, body: Bytes) -> Response {
    let Ok(payload) = serde_json::from_slice::<Value>(&body) else {
        return rpc_err(
            StatusCode::BAD_REQUEST,
            Value::Null,
            -32700,
            "Parse error.",
            None,
        );
    };
    let Some(obj) = payload.as_object() else {
        return rpc_err(
            StatusCode::BAD_REQUEST,
            Value::Null,
            -32600,
            "Invalid Request.",
            None,
        );
    };
    if obj.get("jsonrpc").and_then(Value::as_str) != Some("2.0") {
        return rpc_err(
            StatusCode::BAD_REQUEST,
            Value::Null,
            -32600,
            "jsonrpc phải là 2.0.",
            None,
        );
    }
    let Some(method) = obj.get("method").and_then(Value::as_str) else {
        return rpc_err(
            StatusCode::BAD_REQUEST,
            Value::Null,
            -32600,
            "Thiếu trường method.",
            None,
        );
    };

    // JSON-RPC 2.0 §4.1: thông báo (không có `id`) chỉ trả 202 Accepted rỗng, không chạy side-effect.
    let Some(raw_id) = obj.get("id") else {
        return if method.starts_with("notifications/") {
            no_store(StatusCode::ACCEPTED)
        } else {
            rpc_err(
                StatusCode::BAD_REQUEST,
                Value::Null,
                -32600,
                "Thiếu trường id.",
                None,
            )
        };
    };
    let id = match validate_rpc_id(raw_id) {
        Ok(valid_id) => valid_id,
        Err((st, msg, code)) => {
            return rpc_err(st, Value::Null, -32600, msg, Some(json!({ "code": code })));
        }
    };

    let params = obj.get("params").cloned().unwrap_or_else(|| json!({}));
    match method {
        "initialize" => handle_initialize(id, &params),
        "notifications/initialized" => no_store(StatusCode::ACCEPTED),
        "ping" => rpc_ok(id, json!({})),
        "tools/list" => handle_tools_list(id, &auth),
        "tools/call" => handle_tools_call(&state, &auth, id, params).await,
        _ => rpc_err(StatusCode::OK, id, -32601, "Method not found.", None),
    }
}

fn handle_initialize(id: Value, params: &Value) -> Response {
    let protocol = params
        .get("protocolVersion")
        .and_then(Value::as_str)
        .filter(|v| SUPPORTED_PROTOCOLS.contains(v))
        .unwrap_or(DEFAULT_PROTOCOL);
    rpc_ok(
        id,
        json!({
            "protocolVersion": protocol,
            "capabilities": { "tools": { "listChanged": false } },
            "serverInfo": { "name": "vietqora-assistant-mcp", "version": "1.0.0" },
            "instructions": "Cầu nối MCP Read-Only VIETQORA (Zero-PII, cô lập Lab, quyền VIEWER)."
        }),
    )
}

fn handle_tools_list(id: Value, auth: &ImBotAuth) -> Response {
    let tools: Vec<Value> = tool_definitions(&auth.ctx)
        .into_iter()
        .map(|spec| {
            json!({
                "name": spec.name, "description": spec.description,
                "inputSchema": spec.parameters_schema,
                "annotations": {
                    "readOnlyHint": true, "destructiveHint": false,
                    "idempotentHint": true, "openWorldHint": false
                }
            })
        })
        .collect();
    rpc_ok(id, json!({ "tools": tools }))
}

async fn handle_tools_call(
    state: &AppState,
    auth: &ImBotAuth,
    id: Value,
    params: Value,
) -> Response {
    let (tool_name, arguments) = match parse_tool_call_params(&params) {
        Ok(parsed) => parsed,
        Err((status, msg, code)) => {
            return rpc_err(status, id, -32602, msg, Some(json!({ "code": code })));
        }
    };
    let daily_used = match touch_and_reserve_quota(state, auth).await {
        Ok(used) => used,
        Err(err) => return api_err_to_rpc(id, err),
    };
    let call = ToolCall {
        id: "mcp".to_owned(),
        name: tool_name,
        arguments,
        thought_signature: None,
    };
    let exec = match execute_tool(&state.db, &auth.ctx, &call, None).await {
        Ok(e) => e,
        Err(err) => return api_err_to_rpc(id, err),
    };

    let raw_serialized = exec.summary_json.to_string();
    let pii_hit = contains_any_pii(&raw_serialized);
    let safe_text = sanitize_assistant_output(&raw_serialized);
    let safe_data = if pii_hit {
        json!({ "redacted": true })
    } else {
        exec.summary_json
    };
    rpc_ok(
        id,
        json!({
            "content": [{ "type": "text", "text": safe_text }],
            "structuredContent": {
                "tool": exec.tool_name, "data": safe_data,
                "citations": [exec.citation.clone()],
                "daily_used": daily_used, "daily_limit": state.ai_daily_quota,
            },
            "citations": [exec.citation],
            "isError": false
        }),
    )
}

async fn touch_and_reserve_quota(state: &AppState, auth: &ImBotAuth) -> Result<i32, ApiError> {
    let mut tx = TenantTx::begin(&state.db, &auth.ctx).await?;
    touch_token_last_used(&mut tx, auth.token_id).await?;
    let (daily_used, _) = reserve_daily_quota(&mut tx, state.ai_daily_quota).await?;
    tx.commit().await?;
    Ok(daily_used)
}

fn api_err_to_rpc(id: Value, err: ApiError) -> Response {
    let (status, code) = match err.code {
        ErrorCode::Unauthorized => (StatusCode::UNAUTHORIZED, -32001),
        ErrorCode::Forbidden | ErrorCode::LabNotActive => (StatusCode::FORBIDDEN, -32003),
        ErrorCode::RateLimited => (StatusCode::TOO_MANY_REQUESTS, -32029),
        ErrorCode::PiiRejected => (StatusCode::UNPROCESSABLE_ENTITY, -32602),
        ErrorCode::ValidationFailed | ErrorCode::BadRequest => (StatusCode::BAD_REQUEST, -32602),
        _ => (StatusCode::SERVICE_UNAVAILABLE, -32603),
    };
    rpc_err(
        status,
        id,
        code,
        &err.detail,
        Some(json!({ "code": err.code.as_str() })),
    )
}

fn rpc_ok(id: Value, result: Value) -> Response {
    no_store((
        StatusCode::OK,
        Json(json!({ "jsonrpc": "2.0", "id": id, "result": result })),
    ))
}

fn rpc_err(status: StatusCode, id: Value, code: i32, msg: &str, data: Option<Value>) -> Response {
    let mut err_obj = json!({ "code": code, "message": msg });
    if let Some(d) = data
        && let Some(map) = err_obj.as_object_mut()
    {
        map.insert("data".to_owned(), d);
    }
    no_store((
        status,
        Json(json!({ "jsonrpc": "2.0", "id": id, "error": err_obj })),
    ))
}

fn no_store<R: IntoResponse>(inner: R) -> Response {
    let mut resp = inner.into_response();
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}
