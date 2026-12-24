use super::*;
use serde_json::json;
use uuid::Uuid;
use vietqora_domain::{LabStatus, ScopedPermissions};

use crate::routes::assistant::dto::{LlmResponse, LlmUsage};
use crate::routes::assistant::provider::MockLlmProvider;

fn sample_ctx(role: RoleCode) -> TenantContext {
    TenantContext {
        tenant_id: Uuid::new_v4(),
        user_id: Uuid::new_v4(),
        role,
        lab_status: LabStatus::Active,
        is_active: true,
        permission_flags: vec![],
        scoped_permissions: ScopedPermissions::default(),
        super_session_id: None,
    }
}

#[test]
fn orchestrator_injects_role_and_route_into_system_prompt() {
    let prompt = build_system_prompt(&sample_ctx(RoleCode::Viewer), Some("/iqc"));
    assert!(prompt.contains("VIEWER"));
    assert!(prompt.contains("/iqc"));
    assert!(prompt.contains("KHÔNG bịa số liệu"));
    assert!(prompt.contains("dẫn nguồn"));
}

#[tokio::test]
async fn orchestrator_caps_tool_rounds_at_three() {
    let infinite_tool_resp = || {
        Ok(LlmResponse {
            text: None,
            tool_calls: vec![ToolCall {
                id: "call_loop".to_owned(),
                name: "get_lab_shift_summary".to_owned(),
                arguments: json!({}),
                thought_signature: None,
            }],
            usage: LlmUsage {
                input_tokens: Some(10),
                output_tokens: Some(5),
            },
        })
    };
    let mock = MockLlmProvider::new(vec![
        infinite_tool_resp(),
        infinite_tool_resp(),
        infinite_tool_resp(),
        infinite_tool_resp(),
        infinite_tool_resp(),
    ]);

    let mut executed = 0usize;
    let outcome = run_agent_loop(
        &mock,
        "sys".to_owned(),
        vec![LlmMessage {
            role: LlmRole::User,
            content: "Tóm tắt ca trực".to_owned(),
            tool_call_id: None,
            tool_name: None,
            tool_calls: vec![],
        }],
        vec![],
        |_| async {},
        |_call| {
            executed += 1;
            async {
                Ok(ToolExecution {
                    tool_name: "get_lab_shift_summary",
                    summary_json: json!({ "hard_lock_count": 0 }),
                    citation: Citation {
                        source_type: "LIVE_DB".to_owned(),
                        label: "Tổng hợp ca trực".to_owned(),
                        reference: None,
                        queried_at: Some("2026-12-17T00:00:00Z".to_owned()),
                    },
                })
            }
        },
    )
    .await
    .unwrap();

    assert_eq!(outcome.tool_rounds_executed, MAX_TOOL_ROUNDS);
    assert_eq!(executed, 3);
    assert!(!outcome.answer_text.is_empty());
    assert_eq!(outcome.citations.len(), 3);
}
