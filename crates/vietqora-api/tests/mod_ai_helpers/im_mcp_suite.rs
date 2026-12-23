#![forbid(unsafe_code)]

use axum::{Router, http::StatusCode};
use serde_json::{Value, json};

use super::{mcp_method, mcp_tool_call};

pub async fn assert_mcp_protocol_suite(app: &Router, raw_tok: &str) {
    let init = json!({"protocolVersion": "2025-03-26", "capabilities": {}});
    let (status, body) = mcp_method(app, Some(raw_tok), Some(1), "initialize", Some(init)).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(
        body["result"]["serverInfo"]["name"],
        "vietqora-assistant-mcp"
    );
    for notification in ["notifications/initialized", "notifications/cancelled"] {
        assert_eq!(
            mcp_method(app, Some(raw_tok), None, notification, None)
                .await
                .0,
            StatusCode::ACCEPTED
        );
    }
    let (status, list) = mcp_method(app, Some(raw_tok), Some(2), "tools/list", None).await;
    let tools = list["result"]["tools"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert_eq!((status, tools.len()), (StatusCode::OK, 10));
    assert!(
        tools
            .iter()
            .any(|tool| tool["name"] == "get_validation_summary")
    );
    assert!(
        tools
            .iter()
            .any(|tool| tool["name"] == "search_sop_documents")
    );
    let (status, summary) =
        mcp_tool_call(app, raw_tok, 7, "get_validation_summary", json!({})).await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(summary["result"]["content"][0]["type"], "text");
    let (status, guide) = mcp_tool_call(
        app,
        raw_tok,
        3,
        "search_app_guide",
        json!({"query": "Hard-Lock"}),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(guide["result"]["content"][0]["type"], "text");
    assert!(
        !guide["result"]["citations"]
            .as_array()
            .is_none_or(Vec::is_empty)
    );
    let null_args = Some(json!({"name": "get_lab_shift_summary", "arguments": null}));
    assert_eq!(
        mcp_method(app, Some(raw_tok), Some(6), "tools/call", null_args)
            .await
            .0,
        StatusCode::OK
    );
    let (_, unknown) = mcp_tool_call(app, raw_tok, 4, "delete_all_users", Value::Null).await;
    assert_eq!(unknown["error"]["code"], -32602);
    let (_, method) = mcp_method(
        app,
        Some(raw_tok),
        Some(5),
        "tools/register",
        Some(json!({})),
    )
    .await;
    assert_eq!(method["error"]["code"], -32601);
}
