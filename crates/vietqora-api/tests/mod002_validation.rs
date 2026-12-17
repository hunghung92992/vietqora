//! Kiểm thử tích hợp `MOD-002` (`/api/v1/validation/*`) trên PostgreSQL thật.

#[path = "mod002_helpers/audit_regressions.rs"]
mod audit_regressions;
#[path = "mod002_helpers/mod.rs"]
mod helpers;
#[path = "mod002_helpers/lifecycle_cases.rs"]
mod lifecycle_cases;
#[path = "mod002_helpers/mu_cases.rs"]
mod mu_cases;
#[path = "mod002_helpers/security_cases.rs"]
mod security_cases;

use axum::http::{Method, StatusCode};
use serde_json::json;

use helpers::{
    LAB_A_EQUIPMENT_ID, LAB_A_TEST_ID, create_dossier, create_pending_lot, ep26_pass_payload,
    login_token, send_req, tag, test_env,
};

#[tokio::test]
async fn protocols_catalog_and_stateless_compute_work_for_all_core_a() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let viewer = login_token(&app, "LABA-VWR").await;

    let (st, catalog) = send_req(
        &app,
        Method::GET,
        "/api/v1/validation/protocols",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "GET /protocols lỗi: {catalog}");
    let protocols = catalog["data"]["protocols"].as_array().unwrap();
    let templates = catalog["data"]["templates"].as_array().unwrap();
    assert_eq!(protocols.len(), 8, "phải có đủ 8 chuẩn lõi Nhóm A");
    assert_eq!(templates.len(), 7, "phải có đủ 7 mẫu hồ sơ chuẩn");

    for proto in protocols {
        let code = proto["code"].as_str().unwrap();
        let sample = proto["sample_payload"].clone();
        let (st, res) = send_req(
            &app,
            Method::POST,
            "/api/v1/validation/studies/compute",
            Some(&admin),
            Some(json!({ "protocol_code": code, "input_payload": sample })),
        )
        .await;
        assert_eq!(st, StatusCode::OK, "compute {code} lỗi: {res}");
        assert!(res["data"]["verdict"].as_str().is_some());
        assert!(res["data"]["engine_version"].as_str().is_some());
        assert!(res["data"]["result_payload"].is_object());
    }

    let (st, pii_err) = send_req(
        &app,
        Method::POST,
        "/api/v1/validation/studies/compute",
        Some(&admin),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "input_payload": { "note": "PID|1||079095012345||NGUYEN^A" }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{pii_err}");
    assert_eq!(pii_err["code"], "PII_REJECTED");
}

#[tokio::test]
async fn rbac_blocks_viewer_and_requires_approve_and_reopen_flags() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let qa = login_token(&app, "LABA-QA").await;
    let viewer = login_token(&app, "LABA-VWR").await;
    let suffix = tag();

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/validation/dossiers",
        Some(&viewer),
        Some(json!({
            "dossier_code": format!("VAL-VWR-{suffix}"),
            "target_type": "METHOD",
            "title": "Viewer cố tạo"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/validation/studies/compute",
        Some(&viewer),
        Some(json!({ "protocol_code": "EP26_ED2", "input_payload": ep26_pass_payload() })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let dossier = create_dossier(
        &app,
        &staff,
        json!({
            "dossier_code": format!("VAL-RBAC-{suffix}"),
            "target_type": "METHOD",
            "title": "Hồ sơ KTV lập",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&staff),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "is_sample_data": false,
            "input_payload": ep26_pass_payload(),
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/validation/dossiers/{dossier_id}"),
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    for actor in [&staff, &qa] {
        for action in ["approve", "reject", "lock"] {
            let (st, _) = send_req(
                &app,
                Method::POST,
                &format!("/api/v1/validation/dossiers/{dossier_id}/{action}"),
                Some(actor),
                Some(json!({ "reason": "Thử vượt quyền" })),
            )
            .await;
            assert_eq!(st, StatusCode::FORBIDDEN, "{action} phải bị 403");
        }
    }

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    for actor in [&staff, &qa] {
        let (st, _) = send_req(
            &app,
            Method::POST,
            &format!("/api/v1/validation/dossiers/{dossier_id}/reopen"),
            Some(actor),
            Some(json!({ "reopen_reason": "Thử mở khóa không có cờ" })),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }
}

#[tokio::test]
async fn lock_blocks_sample_data_with_422_and_zero_studies() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();
    let lot_id = create_pending_lot(&app, &admin, &suffix).await;

    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-SMP-{suffix}"),
            "target_type": "REAGENT_LOT",
            "title": "Hồ sơ kiểm thử chặn dữ liệu mẫu",
            "inventory_lot_id": lot_id
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    let (st, err0) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{err0}");

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&admin),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "is_sample_data": true,
            "input_payload": ep26_pass_payload(),
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, err_sample) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{err_sample}");
    assert_eq!(err_sample["code"], "SAMPLE_DATA_LOCK_BLOCKED");

    let (st, lots) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/inventory/lots?q=VAL-LOT-{suffix}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let lot = lots["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["id"] == lot_id)
        .unwrap();
    assert_eq!(lot["qc_status"], "PENDING_ACCEPTANCE");
}
