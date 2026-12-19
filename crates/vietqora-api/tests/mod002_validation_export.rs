//! Integration coverage for MOD-002 DOCX, XLSX and ZIP exports.
#![allow(dead_code)]

use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use serde_json::json;
use tower::ServiceExt;
use vietqora_reports::read_zip_map;

#[path = "mod002_helpers/mod.rs"]
mod helpers;

use helpers::{create_dossier, ep26_pass_payload, login_token, send_req, tag, test_env};

async fn download(
    app: &Router,
    token: &str,
    dossier_id: &str,
    format: &str,
) -> (StatusCode, String, String, Vec<u8>) {
    let request = Request::builder()
        .method(Method::GET)
        .uri(format!(
            "/api/v1/validation/dossiers/{dossier_id}/export/{format}"
        ))
        .header(header::AUTHORIZATION, format!("Bearer {token}"))
        .body(Body::empty())
        .unwrap();
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let content_type = response
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let disposition = response
        .headers()
        .get(header::CONTENT_DISPOSITION)
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned();
    let bytes = axum::body::to_bytes(response.into_body(), 8 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    (status, content_type, disposition, bytes)
}

#[tokio::test]
async fn draft_exports_are_valid_and_viewer_is_read_only_download_capable() {
    let (app, _state) = test_env();
    let admin_a = login_token(&app, "LABA-ADM").await;
    let viewer_a = login_token(&app, "LABA-VWR").await;
    let admin_b = login_token(&app, "LABB-ADM").await;
    let dossier = create_dossier(
        &app,
        &admin_a,
        json!({
            "dossier_code": format!("VAL-EXPORT-{}", tag()),
            "target_type": "METHOD",
            "title": "Hồ sơ xuất báo cáo bản nháp"
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    for format in ["docx", "xlsx", "zip"] {
        let (status, content_type, disposition, bytes) =
            download(&app, &admin_a, dossier_id, format).await;
        assert_eq!(status, StatusCode::OK, "{format} export failed");
        assert!(content_type.starts_with("application/"));
        assert!(disposition.starts_with("attachment; filename=\"MOD002_"));
        assert_eq!(&bytes[..4], b"PK\x03\x04");
    }
    let (_, _, _, docx) = download(&app, &admin_a, dossier_id, "docx").await;
    let docx_map = read_zip_map(&docx).unwrap();
    let document = String::from_utf8_lossy(docx_map.get("word/document.xml").unwrap());
    assert!(document.contains("BẢN NHÁP — CHƯA CHỐT"));

    let (_, _, _, bundle) = download(&app, &admin_a, dossier_id, "zip").await;
    let bundle_map = read_zip_map(&bundle).unwrap();
    assert!(bundle_map.contains_key("mod002_dossier.docx"));
    assert!(bundle_map.contains_key("mod002_dossier.xlsx"));
    assert!(bundle_map.contains_key("manifest_sha256.txt"));

    let (viewer_status, _, _, _) = download(&app, &viewer_a, dossier_id, "docx").await;
    assert_eq!(viewer_status, StatusCode::OK);
    let (cross_status, _, _, _) = download(&app, &admin_b, dossier_id, "docx").await;
    assert_eq!(cross_status, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn locked_docx_contains_immutable_banner_and_integrity_hash() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-LOCKED-{}", tag()),
            "target_type": "METHOD",
            "title": "Hồ sơ xuất báo cáo đã chốt"
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();
    let (status, study) = send_req(&app, Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"), Some(&admin),
        Some(json!({ "protocol_code": "EP26_ED2", "input_payload": ep26_pass_payload(), "run_compute": true }))).await;
    assert_eq!(status, StatusCode::CREATED, "study failed: {study}");
    let (status, locked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "lock failed: {locked}");
    let hash = locked["data"]["integrity_hash"].as_str().unwrap();
    assert_eq!(hash.len(), 64);
    assert!(hash.chars().all(|c| c.is_ascii_hexdigit()));

    let (status, _, _, bytes) = download(&app, &admin, dossier_id, "docx").await;
    assert_eq!(status, StatusCode::OK);
    let map = read_zip_map(&bytes).unwrap();
    let document = String::from_utf8_lossy(map.get("word/document.xml").unwrap());
    assert!(document.contains("ĐÃ CHỐT BẤT BIẾN"));
    assert!(document.contains(hash));
}
