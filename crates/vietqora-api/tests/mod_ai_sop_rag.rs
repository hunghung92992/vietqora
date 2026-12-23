#![forbid(unsafe_code)]

//! End-to-end real-DB + S3 integration guards for M34 pgvector AI SOP RAG.

#[allow(dead_code)]
#[path = "mod_ai_helpers/mod.rs"]
mod helpers;
#[allow(dead_code, unused_imports)]
#[path = "mod_ai_helpers/im.rs"]
mod im_helpers;

use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use uuid::Uuid;

use helpers::{LAB_A_ID, build_app, login_token, send_json};
use im_helpers::{create_im_token, mcp_method, mcp_tool_call, revoke_im_token};

fn build_sample_pdf(body_text: &str) -> Vec<u8> {
    let s = format!("BT ({body_text}) Tj ET");
    format!(
        "%PDF-1.4\n1 0 obj << /Length {} >>\nstream\n{s}\nendstream\nendobj\n%%EOF\n",
        s.len()
    )
    .into_bytes()
}

async fn upload_pdf(app: &axum::Router, tok: &str, name: &str, pdf: &[u8]) -> (String, String) {
    let sha = hex::encode(Sha256::digest(pdf));
    let (st_p, pre) = send_json(
        app,
        Method::POST,
        "/api/v1/files/presign",
        Some(tok),
        Some(json!({
            "owner_module": "DOCUMENTS", "owner_id": LAB_A_ID, "file_name": name,
            "mime_type": "application/pdf", "file_size_bytes": pdf.len(), "client_sha256": sha,
        })),
    )
    .await;
    assert_eq!(st_p, StatusCode::OK, "presign failed: {pre}");
    let file_id = pre["data"]["file_id"].as_str().expect("id").to_owned();
    let url = pre["data"]["upload_url"].as_str().expect("url");
    let put = reqwest::Client::new()
        .put(url)
        .header("content-type", "application/pdf")
        .body(pdf.to_vec())
        .send()
        .await
        .expect("PUT PDF");
    assert!(put.status().is_success(), "PUT status: {}", put.status());
    let (st_c, com) = send_json(
        app,
        Method::POST,
        "/api/v1/files/commit",
        Some(tok),
        Some(json!({ "file_id": file_id })),
    )
    .await;
    assert!(st_c.is_success(), "commit PDF failed ({st_c}): {com}");
    (file_id, sha)
}

async fn post_st(app: &axum::Router, uri: &str, tok: &str) -> StatusCode {
    send_json(app, Method::POST, uri, Some(tok), None).await.0
}

#[tokio::test]
async fn m34_reindex_route_returns_not_found_for_unknown_document() {
    let (app, _state) = build_app(None, 100);
    let tok = login_token(&app, "LABA-ADM").await;
    let uri = format!("/api/v1/documents/{}/reindex", Uuid::new_v4());
    assert_eq!(post_st(&app, &uri, &tok).await, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn m34_full_rag_lifecycle_rbac_cross_tenant_zero_pii_and_obsolete_lock() {
    let (app, state) = build_app(None, 100);
    let admin_a = login_token(&app, "LABA-ADM").await;
    let viewer_a = login_token(&app, "LABA-VWR").await;
    let admin_b = login_token(&app, "LABB-ADM").await;

    let tag = &Uuid::new_v4().simple().to_string()[..8];
    let marker = format!("WESTGARDM34TAG{tag}");
    let doc_code = format!("SOP-M34-{tag}");
    let pdf = build_sample_pdf(&format!(
        "1. Quy trinh kiem soat noi kiem {marker} theo CLSI C24 va quy tac 1-3s."
    ));

    let (doc_id, expected_sha, real_pdf) = if state.storage.is_some() {
        let (fid, sha) = upload_pdf(&app, &admin_a, &format!("sop_{tag}.pdf"), &pdf).await;
        let payload = json!({
            "doc_code": doc_code, "title": format!("Quy trinh SOP RAG {marker}"),
            "category": "SOP", "version": "1.0", "iso2429_criteria": ["2.1"],
            "evidence_file_id": fid,
        });
        let (st, c) = send_json(
            &app,
            Method::POST,
            "/api/v1/documents",
            Some(&admin_a),
            Some(payload),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "create SOP: {c}");
        (c["data"]["id"].as_str().expect("id").to_owned(), sha, true)
    } else {
        let sha = hex::encode(Sha256::digest(&pdf));
        let payload = json!({
            "doc_code": doc_code, "title": format!("Quy trinh SOP RAG {marker}"),
            "category": "SOP", "version": "1.0",
            "s3_key": format!("{LAB_A_ID}/DOCUMENTS/{LAB_A_ID}/sop_{tag}.pdf"), "sha256": sha,
        });
        let (st, c) = send_json(
            &app,
            Method::POST,
            "/api/v1/documents",
            Some(&admin_a),
            Some(payload),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "create fallback SOP: {c}");
        (c["data"]["id"].as_str().expect("id").to_owned(), sha, false)
    };

    let reindex_uri = format!("/api/v1/documents/{doc_id}/reindex");
    assert_eq!(
        post_st(&app, &reindex_uri, &admin_a).await,
        StatusCode::CONFLICT
    );
    assert_eq!(
        post_st(
            &app,
            &format!("/api/v1/documents/{doc_id}/submit"),
            &admin_a
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(
        post_st(
            &app,
            &format!("/api/v1/documents/{doc_id}/publish"),
            &admin_a
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(
        post_st(&app, &reindex_uri, &viewer_a).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        post_st(&app, &reindex_uri, &admin_b).await,
        StatusCode::NOT_FOUND
    );

    let (st_idx, b_idx) = send_json(&app, Method::POST, &reindex_uri, Some(&admin_a), None).await;
    assert_eq!(st_idx, StatusCode::OK, "ACTIVE reindex failed: {b_idx}");
    assert!(b_idx["data"]["indexed_chunks"].as_u64().unwrap_or(0) >= 1);
    if real_pdf {
        assert_eq!(b_idx["data"]["fallback_metadata"], json!(false));
        assert_eq!(b_idx["data"]["source_sha256"], json!(expected_sha));
    }

    let (tok_a_id, raw_a) = create_im_token(&app, &admin_a, &format!("M34-A-{tag}")).await;
    let (tok_b_id, raw_b) = create_im_token(&app, &admin_b, &format!("M34-B-{tag}")).await;
    let (st_list, list) = mcp_method(&app, Some(&raw_a), Some(1), "tools/list", None).await;
    let tools = list["result"]["tools"].as_array().expect("tools");
    assert_eq!((st_list, tools.len()), (StatusCode::OK, 10));
    assert!(tools.iter().any(|t| t["name"] == "search_sop_documents"));

    let q_args = json!({ "query": marker, "doc_code": doc_code, "limit": 5 });
    let (st_a, q_a) = mcp_tool_call(&app, &raw_a, 2, "search_sop_documents", q_args.clone()).await;
    assert_eq!(st_a, StatusCode::OK, "Lab A search: {q_a}");
    assert!(!q_a.to_string().contains("s3_key"), "s3_key leaked: {q_a}");
    assert_eq!(
        q_a["result"]["citations"][0]["source_type"],
        json!("SOP_RAG")
    );
    let res_a = q_a["result"]["structuredContent"]["data"]["results"]
        .as_array()
        .expect("results");
    assert!(!res_a.is_empty(), "Lab A expected >=1 chunk: {q_a}");
    assert_eq!(
        (
            &res_a[0]["doc_code"],
            &res_a[0]["doc_version"],
            &res_a[0]["page_no"]
        ),
        (&json!(doc_code), &json!("1.0"), &json!(1))
    );
    assert!(
        res_a[0]["snippet"]
            .as_str()
            .unwrap_or_default()
            .contains(&marker)
    );

    // Zero-PII guard & Cross-tenant isolation
    let pii_args = json!({ "query": "PID|1|BN001|Nguyen Van A" });
    assert_eq!(
        mcp_tool_call(&app, &raw_a, 3, "search_sop_documents", pii_args)
            .await
            .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (st_b, q_b) = mcp_tool_call(&app, &raw_b, 4, "search_sop_documents", q_args.clone()).await;
    assert_eq!(st_b, StatusCode::OK, "Lab B search: {q_b}");
    let res_b: Vec<Value> = q_b["result"]["structuredContent"]["data"]["results"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(res_b.is_empty(), "Cross-tenant leak: {q_b}");

    // Immediate Obsolete Lock
    assert_eq!(
        post_st(
            &app,
            &format!("/api/v1/documents/{doc_id}/obsolete"),
            &admin_a
        )
        .await,
        StatusCode::OK
    );
    let (st_obs, q_obs) = mcp_tool_call(&app, &raw_a, 5, "search_sop_documents", q_args).await;
    assert_eq!(st_obs, StatusCode::OK, "Obsolete search: {q_obs}");
    let res_obs: Vec<Value> = q_obs["result"]["structuredContent"]["data"]["results"]
        .as_array()
        .cloned()
        .unwrap_or_default();
    assert!(res_obs.is_empty(), "Obsolete SOP still visible: {q_obs}");

    let _ = revoke_im_token(&app, &admin_a, &tok_a_id).await;
    let _ = revoke_im_token(&app, &admin_b, &tok_b_id).await;
}
