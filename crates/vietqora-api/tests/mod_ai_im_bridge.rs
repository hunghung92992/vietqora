#![forbid(unsafe_code)]

//! Kiểm thử tích hợp Postgres thật cho Cầu nối IM & MCP Read-Only (`MOD-AI` — Gói 3.2D).

#[allow(dead_code)]
#[path = "mod_ai_helpers/mod.rs"]
mod helpers;
#[path = "mod_ai_helpers/im.rs"]
mod im_helpers;

use std::sync::Arc;

use axum::http::{Method, StatusCode};
use serde_json::json;
use uuid::Uuid;

use vietqora_api::routes::assistant::dto::LlmRole;
use vietqora_api::routes::assistant::provider::LlmProvider;

use helpers::{
    LAB_A_ID, LAB_B_ID, build_app, cleanup_viewer_security_fixture, count_messages_and_quota,
    isolate_tenant_ai_default, login_token, make_mock, mock_text_resp,
    seed_viewer_security_fixture, send_json,
};
use im_helpers::{
    TOKENS_URL, assert_mcp_protocol_suite, assert_no_financial_or_hidden_leak,
    assert_non_admin_blocked, assert_token_audit_clean, create_im_token, expire_token_now,
    im_query, make_security_tool_mock, mcp_method, mcp_tool_call, query_three_mcp_tools,
    reset_today_quota, revoke_im_token, set_tenant_status_as_super,
};

#[tokio::test]
async fn rbac_token_lifecycle_admin_only_and_never_leaks_secret() {
    let (app, state) = build_app(None, 100);
    let adm_a = login_token(&app, "LABA-ADM").await;
    let ktv_a = login_token(&app, "LABA-KTV").await;
    let vwr_a = login_token(&app, "LABA-VWR").await;
    let adm_b = login_token(&app, "LABB-ADM").await;

    assert_non_admin_blocked(&app, &ktv_a).await;
    assert_non_admin_blocked(&app, &vwr_a).await;

    let (pii_st, pii_b) = send_json(
        &app,
        Method::POST,
        TOKENS_URL,
        Some(&adm_a),
        Some(json!({ "label": "Bot 0912345678" })),
    )
    .await;
    assert_eq!(pii_st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(pii_b["code"], "PII_REJECTED");

    let (tok_id, raw_tok) = create_im_token(&app, &adm_a, "Bot Telegram Ca Truc A").await;
    assert!(raw_tok.starts_with("vqbot_") && raw_tok.len() == 38 && raw_tok.is_ascii());

    let (list_st, list_b) = send_json(&app, Method::GET, TOKENS_URL, Some(&adm_a), None).await;
    let dump = list_b.to_string();
    assert_eq!(list_st, StatusCode::OK);
    assert!(dump.contains(&tok_id) && !dump.contains(&raw_tok) && !dump.contains("token_hash"));

    for (tok, expected) in [
        (&ktv_a, StatusCode::FORBIDDEN),
        (&vwr_a, StatusCode::FORBIDDEN),
        (&adm_b, StatusCode::NOT_FOUND),
        (&adm_a, StatusCode::OK),
        (&adm_a, StatusCode::NOT_FOUND),
    ] {
        assert_eq!(revoke_im_token(&app, tok, &tok_id).await, expected);
    }
    assert_token_audit_clean(
        &state.db,
        Uuid::parse_str(LAB_A_ID).unwrap(),
        &tok_id,
        &raw_tok,
    )
    .await;
}

#[tokio::test]
async fn invalid_utf8_revoked_and_suspended_lab_tokens_rejected_cleanly() {
    let mock = make_mock(vec![mock_text_resp("Không được gọi")]);
    let provider: Arc<dyn LlmProvider> = mock.clone();
    let (app, state) = build_app(Some(provider), 100);
    let adm_a = login_token(&app, "LABA-ADM").await;
    let (tok_id, raw_tok) = create_im_token(&app, &adm_a, "Bot Kiem Thu Auth").await;

    for bad in [
        None,
        Some("short"),
        Some("vqbot_tiếngViệt🔥12345678"),
        Some("vqbot_00000000000000000000000000000000"),
    ] {
        assert_eq!(
            im_query(&app, bad, "Tóm tắt").await.0,
            StatusCode::UNAUTHORIZED
        );
        assert_eq!(
            mcp_method(&app, bad, Some(1), "tools/list", None).await.0,
            StatusCode::UNAUTHORIZED
        );
    }

    let lab_a = Uuid::parse_str(LAB_A_ID).unwrap();
    set_tenant_status_as_super(&state.db, lab_a, "SUSPENDED").await;
    let susp_q = im_query(&app, Some(&raw_tok), "Tóm tắt").await.0;
    let susp_m = mcp_method(&app, Some(&raw_tok), Some(1), "tools/list", None)
        .await
        .0;
    set_tenant_status_as_super(&state.db, lab_a, "ACTIVE").await;
    assert_eq!(
        (susp_q, susp_m),
        (StatusCode::FORBIDDEN, StatusCode::FORBIDDEN)
    );

    assert_eq!(revoke_im_token(&app, &adm_a, &tok_id).await, StatusCode::OK);
    let rev_q = im_query(&app, Some(&raw_tok), "Tóm tắt").await.0;
    let rev_m = mcp_method(&app, Some(&raw_tok), Some(1), "tools/list", None)
        .await
        .0;
    assert_eq!(
        (rev_q, rev_m),
        (StatusCode::UNAUTHORIZED, StatusCode::UNAUTHORIZED)
    );
    let (exp_id, exp_raw) = create_im_token(&app, &adm_a, "Bot Het Han").await;
    expire_token_now(&state.db, &exp_id).await;
    assert_eq!(
        im_query(&app, Some(&exp_raw), "Tóm tắt").await.0,
        StatusCode::UNAUTHORIZED
    );
    let _ = revoke_im_token(&app, &adm_a, &exp_id).await;
    assert!(mock.recorded_requests().is_empty());
}

#[tokio::test]
async fn cross_tenant_isolation_on_im_query_and_mcp() {
    let tag = Uuid::new_v4().simple().to_string()[..6].to_ascii_uppercase();
    let mock = make_security_tool_mock(&tag, "Chỉ đọc dữ liệu của Lab A.");
    let provider: Arc<dyn LlmProvider> = mock.clone();
    let (app, state) = build_app(Some(provider), 100);
    let lab_a = Uuid::parse_str(LAB_A_ID).unwrap();
    let lab_b = Uuid::parse_str(LAB_B_ID).unwrap();
    let saved_ai = isolate_tenant_ai_default(&state.db, &[lab_a, lab_b]).await;
    let fixture_b = seed_viewer_security_fixture(&state.db, lab_b, &tag).await;
    let adm_a = login_token(&app, "LABA-ADM").await;
    let (tok_id, raw_tok_a) = create_im_token(&app, &adm_a, "Bot Cach Ly Lab A").await;

    let mcp_all = query_three_mcp_tools(&app, &raw_tok_a, &tag).await;
    let (st_q, q_body) = im_query(&app, Some(&raw_tok_a), "Kiểm tra kho và SOP").await;
    cleanup_viewer_security_fixture(&state.db, &fixture_b).await;
    let _ = revoke_im_token(&app, &adm_a, &tok_id).await;
    saved_ai.restore(&state.db).await;

    assert_eq!(st_q, StatusCode::OK);
    assert!(
        !mcp_all.contains(&fixture_b.lot_number) && !mcp_all.contains(&format!("SOP-AISEC-{tag}"))
    );
    assert!(!q_body.to_string().contains(&fixture_b.lot_number));
    assert!(
        !mock.recorded_requests()[1]
            .messages
            .iter()
            .any(|m| m.content.contains(&fixture_b.lot_number))
    );
}

#[tokio::test]
async fn zero_pii_input_blocked_before_quota_and_llm_on_query_and_mcp() {
    let mock = make_mock(vec![mock_text_resp("Không được gọi")]);
    let provider: Arc<dyn LlmProvider> = mock.clone();
    let (app, state) = build_app(Some(provider), 100);
    let adm_a = login_token(&app, "LABA-ADM").await;
    let (tok_id, raw_tok) = create_im_token(&app, &adm_a, "Bot Zero PII").await;
    let lab_a = Uuid::parse_str(LAB_A_ID).unwrap();
    let (_, quota_before) = count_messages_and_quota(&state.db, lab_a).await;

    for bad in [
        "CCCD 079095012345",
        "Gọi 0912\u{00A0}345–678 giúp bệnh nhân",
        "PID|1||BN001||NGUYEN^VAN^A",
    ] {
        let (q_st, q_b) = im_query(&app, Some(&raw_tok), bad).await;
        assert_eq!(
            (q_st, q_b["code"].as_str()),
            (StatusCode::UNPROCESSABLE_ENTITY, Some("PII_REJECTED"))
        );
        let (m_st, m_b) =
            mcp_tool_call(&app, &raw_tok, 9, "search_app_guide", json!({"query": bad})).await;
        assert_eq!(
            (
                m_st,
                m_b["error"]["code"].as_i64(),
                m_b["error"]["data"]["code"].as_str()
            ),
            (
                StatusCode::UNPROCESSABLE_ENTITY,
                Some(-32602),
                Some("PII_REJECTED")
            )
        );
    }
    let (num_st, _) = mcp_tool_call(
        &app,
        &raw_tok,
        10,
        "get_inventory_alerts",
        json!({"days_ahead": 790950123456i64}),
    )
    .await;
    assert_eq!(num_st, StatusCode::UNPROCESSABLE_ENTITY);

    let (_, quota_after) = count_messages_and_quota(&state.db, lab_a).await;
    let _ = revoke_im_token(&app, &adm_a, &tok_id).await;
    assert_eq!(quota_before, quota_after);
    assert!(mock.recorded_requests().is_empty());
}

#[tokio::test]
async fn hides_financial_draft_obsolete_sop_and_void_eqa_on_query_and_mcp() {
    let tag = Uuid::new_v4().simple().to_string()[..6].to_ascii_uppercase();
    let mock = make_security_tool_mock(&tag, "Tổng hợp chỉ đọc an toàn cho kênh IM.");
    let provider: Arc<dyn LlmProvider> = mock.clone();
    let (app, state) = build_app(Some(provider), 100);
    let lab_a = Uuid::parse_str(LAB_A_ID).unwrap();
    let saved_ai = isolate_tenant_ai_default(&state.db, &[lab_a]).await;
    let fixture = seed_viewer_security_fixture(&state.db, lab_a, &tag).await;
    let adm_a = login_token(&app, "LABA-ADM").await;
    let (tok_id, raw_tok) = create_im_token(&app, &adm_a, "Bot ReadOnly Guard").await;

    let mcp_all = query_three_mcp_tools(&app, &raw_tok, &tag).await;
    let (st_q, q_body) = im_query(&app, Some(&raw_tok), "Kiểm tra kho, SOP và EQA").await;
    cleanup_viewer_security_fixture(&state.db, &fixture).await;
    let _ = revoke_im_token(&app, &adm_a, &tok_id).await;
    saved_ai.restore(&state.db).await;

    assert_eq!(st_q, StatusCode::OK);
    assert!(
        mcp_all.contains(&fixture.lot_number) && mcp_all.contains(&format!("SOP-AISEC-{tag}-ACT"))
    );
    assert_no_financial_or_hidden_leak(&mcp_all, &tag);

    let tool_all: String = mock.recorded_requests()[1]
        .messages
        .iter()
        .filter(|m| m.role == LlmRole::Tool)
        .map(|m| m.content.as_str())
        .collect();
    assert!(
        tool_all.contains(&fixture.lot_number)
            && tool_all.contains(&format!("SOP-AISEC-{tag}-ACT"))
    );
    assert_no_financial_or_hidden_leak(&tool_all, &tag);
    assert!(!q_body["data"]["citations"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn atomic_daily_quota_enforced_across_im_query_and_mcp() {
    let mock = make_mock(vec![mock_text_resp("OK IM 1"), mock_text_resp("OK IM 2")]);
    let provider: Arc<dyn LlmProvider> = mock.clone();
    let (app, state) = build_app(Some(provider), 1);
    let lab_b = Uuid::parse_str(LAB_B_ID).unwrap();
    let saved_ai = isolate_tenant_ai_default(&state.db, &[lab_b]).await;
    let adm_b = login_token(&app, "LABB-ADM").await;
    let (tok_id, raw_tok_b) = create_im_token(&app, &adm_b, "Bot Quota B").await;
    reset_today_quota(&state.db, lab_b).await;

    let ((st1, _), (st2, _)) = tokio::join!(
        mcp_tool_call(
            &app,
            &raw_tok_b,
            1,
            "search_app_guide",
            json!({"query": "Westgard"})
        ),
        im_query(&app, Some(&raw_tok_b), "Giải thích Westgard"),
    );
    let _ = revoke_im_token(&app, &adm_b, &tok_id).await;
    saved_ai.restore(&state.db).await;

    let mut statuses = [st1, st2];
    statuses.sort();
    assert_eq!(statuses, [StatusCode::OK, StatusCode::TOO_MANY_REQUESTS]);
}

#[tokio::test]
async fn mcp_handshake_lists_9_tools_and_blocks_unknown_methods_and_write_tools() {
    let (app, state) = build_app(None, 100);
    let lab_a = Uuid::parse_str(LAB_A_ID).unwrap();
    let saved_ai = isolate_tenant_ai_default(&state.db, &[lab_a]).await;
    reset_today_quota(&state.db, lab_a).await;
    let adm_a = login_token(&app, "LABA-ADM").await;
    let (tok_id, raw_tok) = create_im_token(&app, &adm_a, "Bot MCP Handshake").await;

    let query_status = im_query(&app, Some(&raw_tok), "Xin chào").await.0;
    assert_mcp_protocol_suite(&app, &raw_tok).await;
    let _ = revoke_im_token(&app, &adm_a, &tok_id).await;
    saved_ai.restore(&state.db).await;
    assert_eq!(query_status, StatusCode::SERVICE_UNAVAILABLE);
}
