//! Mã hóa request và giải mã response JSON cho Google Gemini API.

use serde_json::{Value, json};
use vietqora_domain::{ApiError, ErrorCode};

use super::dto::{LlmRequest, LlmResponse, LlmRole, LlmUsage, ToolCall};

const INVALID_AI_RESPONSE: &str = "Phản hồi từ dịch vụ AI không hợp lệ.";

pub(crate) fn build_gemini_payload(req: &LlmRequest) -> Value {
    let mut contents: Vec<Value> = Vec::with_capacity(req.messages.len());
    let mut pending_tool_parts: Vec<Value> = Vec::new();

    for m in &req.messages {
        if m.role == LlmRole::Tool {
            pending_tool_parts.push(json!({
                "functionResponse": {
                    "name": m.tool_name.as_deref().unwrap_or("tool"),
                    "response": { "result": m.content }
                }
            }));
            continue;
        }
        if !pending_tool_parts.is_empty() {
            contents.push(json!({
                "role": "user",
                "parts": std::mem::take(&mut pending_tool_parts)
            }));
        }
        match m.role {
            LlmRole::Assistant => {
                let mut parts = Vec::new();
                if !m.content.is_empty() {
                    parts.push(json!({ "text": m.content }));
                }
                for tc in &m.tool_calls {
                    let mut fc_part = json!({
                        "functionCall": { "name": tc.name, "args": tc.arguments }
                    });
                    if let Some(sig) = tc.thought_signature.as_deref() {
                        fc_part["thoughtSignature"] = Value::String(sig.to_owned());
                    }
                    parts.push(fc_part);
                }
                contents.push(json!({ "role": "model", "parts": parts }));
            }
            LlmRole::User | LlmRole::System => {
                contents.push(json!({ "role": "user", "parts": [{ "text": m.content }] }));
            }
            LlmRole::Tool => {}
        }
    }
    if !pending_tool_parts.is_empty() {
        contents.push(json!({ "role": "user", "parts": pending_tool_parts }));
    }

    let mut body = json!({
        "systemInstruction": { "parts": [{ "text": req.system_prompt }] },
        "contents": contents,
        "generationConfig": { "maxOutputTokens": req.max_output_tokens }
    });
    if !req.tools.is_empty() {
        let decls: Vec<Value> = req
            .tools
            .iter()
            .map(|t| {
                json!({
                    "name": t.name,
                    "description": t.description,
                    "parameters": t.parameters_schema
                })
            })
            .collect();
        body["tools"] = json!([{ "functionDeclarations": decls }]);
    }
    body
}

pub(crate) fn parse_gemini_response(body: &Value) -> Result<LlmResponse, ApiError> {
    let parts = body
        .get("candidates")
        .and_then(Value::as_array)
        .and_then(|arr| arr.first())
        .and_then(|c| c.get("content"))
        .and_then(|c| c.get("parts"))
        .and_then(Value::as_array)
        .ok_or_else(|| {
            tracing::warn!("Gemini response thiếu candidates[0].content.parts");
            ApiError::new(ErrorCode::Internal, INVALID_AI_RESPONSE)
        })?;

    let mut texts = Vec::new();
    let mut tool_calls = Vec::new();
    for (idx, part) in parts.iter().enumerate() {
        // Bỏ qua phần suy luận nội bộ (`thought: true`) của dòng Gemini 2.5 Thinking.
        if part.get("thought").and_then(Value::as_bool) == Some(true) {
            continue;
        }
        if let Some(t) = part.get("text").and_then(Value::as_str)
            && !t.is_empty()
        {
            texts.push(t.to_owned());
        }
        if let Some(fc) = part.get("functionCall") {
            let name = fc.get("name").and_then(Value::as_str).ok_or_else(|| {
                tracing::warn!("Gemini functionCall thiếu trường name");
                ApiError::new(ErrorCode::Internal, INVALID_AI_RESPONSE)
            })?;
            let args = fc.get("args").cloned().unwrap_or_else(|| json!({}));
            let thought_signature = part
                .get("thoughtSignature")
                .or_else(|| part.get("thought_signature"))
                .and_then(Value::as_str)
                .map(ToOwned::to_owned);
            tool_calls.push(ToolCall {
                id: format!("gemini_call_{idx}"),
                name: name.to_owned(),
                arguments: args,
                thought_signature,
            });
        }
    }

    let usage = LlmUsage {
        input_tokens: body
            .pointer("/usageMetadata/promptTokenCount")
            .and_then(Value::as_i64)
            .filter(|&n| n >= 0)
            .and_then(|n| i32::try_from(n).ok()),
        output_tokens: body
            .pointer("/usageMetadata/candidatesTokenCount")
            .and_then(Value::as_i64)
            .filter(|&n| n >= 0)
            .and_then(|n| i32::try_from(n).ok()),
    };

    let text = (!texts.is_empty()).then(|| texts.join(""));
    Ok(LlmResponse {
        text,
        tool_calls,
        usage,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::routes::assistant::dto::LlmMessage;

    #[test]
    fn gemini_parses_text_tool_call_and_filters_thought_parts() {
        let body = json!({
            "candidates": [{
                "content": {
                    "parts": [
                        { "text": "suy luận nội bộ ẩn", "thought": true },
                        { "text": "Máy AU480 đang bị Hard-Lock do lỗi 1-3s." }
                    ]
                }
            }],
            "usageMetadata": { "promptTokenCount": 120, "candidatesTokenCount": 35 }
        });
        let res = parse_gemini_response(&body).unwrap();
        assert_eq!(
            res.text.as_deref(),
            Some("Máy AU480 đang bị Hard-Lock do lỗi 1-3s.")
        );
        assert_eq!(res.usage.input_tokens, Some(120));
        assert_eq!(res.usage.output_tokens, Some(35));

        let tool_body = json!({
            "candidates": [{
                "content": {
                    "parts": [{
                        "functionCall": {
                            "name": "get_hard_locks_and_iqc_alerts",
                            "args": { "department": "SINH_HOA" }
                        },
                        "thoughtSignature": "sig-gemini4-abc123"
                    }]
                }
            }]
        });
        let tool_res = parse_gemini_response(&tool_body).unwrap();
        assert_eq!(tool_res.tool_calls.len(), 1);
        assert_eq!(tool_res.tool_calls[0].name, "get_hard_locks_and_iqc_alerts");
        assert_eq!(
            tool_res.tool_calls[0].thought_signature.as_deref(),
            Some("sig-gemini4-abc123")
        );
        let follow_up = build_gemini_payload(&LlmRequest {
            system_prompt: "sys".to_owned(),
            messages: vec![LlmMessage {
                role: LlmRole::Assistant,
                content: String::new(),
                tool_call_id: None,
                tool_name: None,
                tool_calls: tool_res.tool_calls,
            }],
            tools: vec![],
            max_output_tokens: 256,
        });
        assert_eq!(
            follow_up["contents"][0]["parts"][0]["thoughtSignature"],
            "sig-gemini4-abc123"
        );
        assert!(parse_gemini_response(&json!({ "unexpected": true })).is_err());
    }

    #[test]
    fn gemini_payload_merges_parallel_tool_responses_into_single_user_turn() {
        let req = LlmRequest {
            system_prompt: "sys".to_owned(),
            messages: vec![
                LlmMessage {
                    role: LlmRole::Tool,
                    content: "{\"a\":1}".to_owned(),
                    tool_call_id: None,
                    tool_name: Some("t1".to_owned()),
                    tool_calls: vec![],
                },
                LlmMessage {
                    role: LlmRole::Tool,
                    content: "{\"b\":2}".to_owned(),
                    tool_call_id: None,
                    tool_name: Some("t2".to_owned()),
                    tool_calls: vec![],
                },
            ],
            tools: vec![],
            max_output_tokens: 512,
        };
        let payload = build_gemini_payload(&req);
        let contents = payload["contents"].as_array().unwrap();
        assert_eq!(contents.len(), 1);
        assert_eq!(contents[0]["parts"].as_array().unwrap().len(), 2);
    }
}
