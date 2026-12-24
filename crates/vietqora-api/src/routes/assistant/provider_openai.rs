//! Mã hóa request và giải mã response JSON cho OpenAI-compatible API (OpenAI / Ollama / vLLM).

use serde_json::{Value, json};
use vietqora_domain::{ApiError, ErrorCode};

use super::dto::{LlmRequest, LlmResponse, LlmRole, LlmUsage, ToolCall};

const INVALID_AI_RESPONSE: &str = "Phản hồi từ dịch vụ AI không hợp lệ.";

pub(crate) fn build_openai_payload(model: &str, req: &LlmRequest) -> Value {
    let mut messages = vec![json!({ "role": "system", "content": req.system_prompt })];
    for m in &req.messages {
        match m.role {
            LlmRole::Tool => messages.push(json!({
                "role": "tool",
                "tool_call_id": m.tool_call_id.as_deref().unwrap_or("call_0"),
                "content": m.content
            })),
            LlmRole::Assistant if !m.tool_calls.is_empty() => {
                let calls: Vec<Value> = m
                    .tool_calls
                    .iter()
                    .map(|tc| {
                        json!({
                            "id": tc.id,
                            "type": "function",
                            "function": { "name": tc.name, "arguments": tc.arguments.to_string() }
                        })
                    })
                    .collect();
                let content_val = if m.content.is_empty() {
                    Value::Null
                } else {
                    Value::String(m.content.clone())
                };
                messages.push(json!({
                    "role": "assistant",
                    "content": content_val,
                    "tool_calls": calls
                }));
            }
            LlmRole::Assistant => {
                messages.push(json!({ "role": "assistant", "content": m.content }))
            }
            LlmRole::User => messages.push(json!({ "role": "user", "content": m.content })),
            LlmRole::System => messages.push(json!({ "role": "system", "content": m.content })),
        }
    }

    let mut body = json!({
        "model": model,
        "messages": messages,
        "max_tokens": req.max_output_tokens
    });
    if !req.tools.is_empty() {
        let tools: Vec<Value> = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "type": "function",
                    "function": {
                        "name": t.name,
                        "description": t.description,
                        "parameters": t.parameters_schema
                    }
                })
            })
            .collect();
        body["tools"] = Value::Array(tools);
    }
    body
}

pub(crate) fn parse_openai_response(body: &Value) -> Result<LlmResponse, ApiError> {
    let msg = body
        .get("choices")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("message"))
        .ok_or_else(|| {
            tracing::warn!("OpenAI-compatible response thiếu choices[0].message");
            ApiError::new(ErrorCode::Internal, INVALID_AI_RESPONSE)
        })?;

    let text = msg
        .get("content")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned);

    let mut tool_calls = Vec::new();
    if let Some(calls) = msg.get("tool_calls").and_then(Value::as_array) {
        for (idx, tc) in calls.iter().enumerate() {
            let id = tc
                .get("id")
                .and_then(Value::as_str)
                .map(ToOwned::to_owned)
                .unwrap_or_else(|| format!("openai_call_{idx}"));
            let func = tc.get("function").ok_or_else(|| {
                tracing::warn!("OpenAI tool_call thiếu trường function");
                ApiError::new(ErrorCode::Internal, INVALID_AI_RESPONSE)
            })?;
            let name = func.get("name").and_then(Value::as_str).ok_or_else(|| {
                tracing::warn!("OpenAI tool_call thiếu trường name");
                ApiError::new(ErrorCode::Internal, INVALID_AI_RESPONSE)
            })?;
            let arguments = parse_tool_arguments(func.get("arguments"))?;
            tool_calls.push(ToolCall {
                id,
                name: name.to_owned(),
                arguments,
                thought_signature: None,
            });
        }
    }

    let usage = LlmUsage {
        input_tokens: body
            .pointer("/usage/prompt_tokens")
            .and_then(Value::as_i64)
            .filter(|&n| n >= 0)
            .and_then(|n| i32::try_from(n).ok()),
        output_tokens: body
            .pointer("/usage/completion_tokens")
            .and_then(Value::as_i64)
            .filter(|&n| n >= 0)
            .and_then(|n| i32::try_from(n).ok()),
    };

    Ok(LlmResponse {
        text,
        tool_calls,
        usage,
    })
}

fn parse_tool_arguments(raw: Option<&Value>) -> Result<Value, ApiError> {
    match raw {
        None | Some(Value::Null) => Ok(json!({})),
        Some(Value::Object(map)) => Ok(Value::Object(map.clone())),
        Some(Value::String(s)) if s.trim().is_empty() => Ok(json!({})),
        Some(Value::String(s)) => serde_json::from_str(s).map_err(|_| {
            tracing::warn!("OpenAI tool_call.function.arguments không phải JSON hợp lệ");
            ApiError::new(ErrorCode::Internal, INVALID_AI_RESPONSE)
        }),
        Some(_) => Err(ApiError::new(ErrorCode::Internal, INVALID_AI_RESPONSE)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn openai_parses_text_string_object_and_empty_tool_args() {
        let text_body = json!({
            "choices": [{
                "message": { "role": "assistant", "content": "Z-score > 3 là không đạt." }
            }],
            "usage": { "prompt_tokens": 80, "completion_tokens": -5 }
        });
        let res = parse_openai_response(&text_body).unwrap();
        assert_eq!(res.text.as_deref(), Some("Z-score > 3 là không đạt."));
        assert_eq!(res.usage.input_tokens, Some(80));
        assert_eq!(res.usage.output_tokens, None);

        let tool_body = json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [
                        {
                            "id": "call_1",
                            "type": "function",
                            "function": { "name": "get_inventory_alerts", "arguments": "{\"days_ahead\":30}" }
                        },
                        {
                            "id": "call_2",
                            "type": "function",
                            "function": { "name": "get_lab_shift_summary", "arguments": "" }
                        },
                        {
                            "id": "call_3",
                            "type": "function",
                            "function": { "name": "get_equipment_status", "arguments": { "status": "BROKEN" } }
                        }
                    ]
                }
            }]
        });
        let tool_res = parse_openai_response(&tool_body).unwrap();
        assert_eq!(tool_res.tool_calls.len(), 3);
        assert_eq!(tool_res.tool_calls[0].arguments["days_ahead"], 30);
        assert_eq!(tool_res.tool_calls[1].arguments, json!({}));
        assert_eq!(tool_res.tool_calls[2].arguments["status"], "BROKEN");

        let bad_args = json!({
            "choices": [{
                "message": {
                    "tool_calls": [{
                        "id": "call_bad",
                        "function": { "name": "x", "arguments": "{not-json" }
                    }]
                }
            }]
        });
        assert!(parse_openai_response(&bad_args).is_err());
    }
}
