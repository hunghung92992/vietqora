//! Kiểm định đầu vào JSON-RPC 2.0 & Zero-PII đệ quy cho MCP Endpoint (`im_mcp.rs`).

use axum::http::StatusCode;
use serde_json::{Value, json};

use super::pii_guard::{MAX_PROMPT_CHARS, contains_any_pii};
use super::tools::ALLOWED_TOOLS;

const MAX_JSON_DEPTH: usize = 8;
const MAX_ID_CHARS: usize = 128;

pub(super) type ParamErr = (StatusCode, &'static str, &'static str);

pub(super) fn validate_rpc_id(raw: &Value) -> Result<Value, ParamErr> {
    match raw {
        Value::Null => Ok(Value::Null),
        Value::Number(n) => {
            check_text_zero_pii(&n.to_string())?;
            Ok(raw.clone())
        }
        Value::String(s) => {
            if s.chars().count() > MAX_ID_CHARS || s.chars().any(char::is_control) {
                return Err((
                    StatusCode::BAD_REQUEST,
                    "id JSON-RPC không hợp lệ.",
                    "VALIDATION_FAILED",
                ));
            }
            check_text_zero_pii(s)?;
            Ok(raw.clone())
        }
        _ => Err((
            StatusCode::BAD_REQUEST,
            "id JSON-RPC phải là string, number hoặc null.",
            "VALIDATION_FAILED",
        )),
    }
}

pub(super) fn parse_tool_call_params(params: &Value) -> Result<(String, Value), ParamErr> {
    let obj = params.as_object().ok_or((
        StatusCode::BAD_REQUEST,
        "params phải là JSON object.",
        "VALIDATION_FAILED",
    ))?;
    let name = obj.get("name").and_then(Value::as_str).ok_or((
        StatusCode::BAD_REQUEST,
        "Thiếu tên công cụ (params.name).",
        "VALIDATION_FAILED",
    ))?;
    if !ALLOWED_TOOLS.contains(&name) {
        return Err((
            StatusCode::OK,
            "Công cụ không nằm trong 10 công cụ đọc-chỉ được phép.",
            "VALIDATION_FAILED",
        ));
    }
    let args = obj
        .get("arguments")
        .filter(|v| !v.is_null())
        .cloned()
        .unwrap_or_else(|| json!({}));
    if !args.is_object() {
        return Err((
            StatusCode::BAD_REQUEST,
            "params.arguments phải là JSON object.",
            "VALIDATION_FAILED",
        ));
    }
    validate_mcp_args_zero_pii(&args, 0)?;
    Ok((name.to_owned(), args))
}

fn validate_mcp_args_zero_pii(val: &Value, depth: usize) -> Result<(), ParamErr> {
    if depth > MAX_JSON_DEPTH {
        return Err((
            StatusCode::BAD_REQUEST,
            "Đối số JSON vượt quá độ sâu cho phép.",
            "VALIDATION_FAILED",
        ));
    }
    match val {
        Value::String(s) => check_text_zero_pii(s),
        Value::Number(n) => check_text_zero_pii(&n.to_string()),
        Value::Array(items) => items
            .iter()
            .try_for_each(|i| validate_mcp_args_zero_pii(i, depth + 1)),
        Value::Object(map) => map.iter().try_for_each(|(k, v)| {
            check_text_zero_pii(k)?;
            validate_mcp_args_zero_pii(v, depth + 1)
        }),
        _ => Ok(()),
    }
}

pub(super) fn check_text_zero_pii(text: &str) -> Result<(), ParamErr> {
    let trimmed = text.trim();
    if trimmed.is_empty() {
        return Ok(());
    }
    if trimmed.chars().count() > MAX_PROMPT_CHARS {
        return Err((
            StatusCode::BAD_REQUEST,
            "Chuỗi đối số vượt quá 2000 ký tự.",
            "VALIDATION_FAILED",
        ));
    }
    if contains_any_pii(trimmed) {
        return Err((
            StatusCode::UNPROCESSABLE_ENTITY,
            "Từ chối đối số nghi ngờ chứa thông tin định danh bệnh nhân (Zero-PII).",
            "PII_REJECTED",
        ));
    }
    Ok(())
}
