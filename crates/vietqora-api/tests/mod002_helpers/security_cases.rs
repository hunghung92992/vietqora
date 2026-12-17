//! Kịch bản chống IDOR chéo Lab, nhánh upload `MOD-002` trong `files.rs`, approve/reject & override verdict.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::helpers::{
    LAB_A_EQUIPMENT_ID, LAB_A_TEST_ID, create_dossier, ep26_fail_payload, ep26_pass_payload,
    login_token, presign_mod002, send_req, tag, test_env,
};

#[tokio::test]
async fn cross_tenant_idor_and_files_presign_guard() {
    let (app, _state) = test_env();
    let admin_a = login_token(&app, "LABA-ADM").await;
    let viewer_a = login_token(&app, "LABA-VWR").await;
    let admin_b = login_token(&app, "LABB-ADM").await;
    let suffix = tag();

    let dossier = create_dossier(
        &app,
        &admin_a,
        json!({
            "dossier_code": format!("VAL-IDOR-{suffix}"),
            "target_type": "METHOD",
            "title": "Hồ sơ Lab A bảo vệ IDOR",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    for (method, uri, body) in [
        (
            Method::GET,
            format!("/api/v1/validation/dossiers/{dossier_id}"),
            None,
        ),
        (
            Method::PATCH,
            format!("/api/v1/validation/dossiers/{dossier_id}"),
            Some(json!({ "title": "Cố sửa chéo Lab" })),
        ),
        (
            Method::POST,
            format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
            Some(json!({})),
        ),
        (
            Method::GET,
            format!("/api/v1/validation/dossiers/{dossier_id}/verify-hash"),
            None,
        ),
    ] {
        let (st, _) = send_req(&app, method, &uri, Some(&admin_b), body).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "Lab B phải nhận 404 tại {uri}");
    }

    let (st, ok_presign) = presign_mod002(&app, &admin_a, dossier_id, "EP26_RAW_DATA").await;
    assert_eq!(
        st,
        StatusCode::OK,
        "presign MOD-002 DRAFT lỗi: {ok_presign}"
    );

    let (st, _) = presign_mod002(&app, &viewer_a, dossier_id, "EP26_RAW_DATA").await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = presign_mod002(&app, &admin_b, dossier_id, "EP26_RAW_DATA").await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&admin_a),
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
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin_a),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, blocked) = presign_mod002(&app, &admin_a, dossier_id, "EP26_RAW_DATA").await;
    assert_eq!(
        st,
        StatusCode::CONFLICT,
        "presign khi LOCKED phải 409: {blocked}"
    );
    assert_eq!(blocked["code"], "RECORD_LOCKED");
}

#[tokio::test]
async fn approve_reject_and_verdict_override_guards() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();

    let d1 = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-APR-{suffix}"),
            "target_type": "METHOD",
            "title": "Hồ sơ kiểm thử Approve và Conditional",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID
        }),
    )
    .await;
    let d1_id = d1["id"].as_str().unwrap();

    let (st, s1) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{d1_id}/studies"),
        Some(&admin),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "is_sample_data": false,
            "input_payload": ep26_fail_payload(),
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let s1_id = s1["data"]["id"].as_str().unwrap();

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{d1_id}/approve"),
        Some(&admin),
        Some(json!({ "overall_verdict": "CONDITIONAL" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, apr) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{d1_id}/approve"),
        Some(&admin),
        Some(json!({
            "overall_verdict": "CONDITIONAL",
            "notes": "Chấp nhận có điều kiện kèm theo dõi IQC hàng ngày"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "approve lỗi: {apr}");
    assert_eq!(apr["data"]["status"], "APPROVED");

    let (st, _) = send_req(
        &app,
        Method::DELETE,
        &format!("/api/v1/validation/studies/{s1_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let d2 = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-REJ-{suffix}"),
            "target_type": "METHOD",
            "title": "Hồ sơ bị từ chối"
        }),
    )
    .await;
    let d2_id = d2["id"].as_str().unwrap();
    let (st, rej) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{d2_id}/reject"),
        Some(&admin),
        Some(json!({ "reason": "Hồ sơ lập nhầm thiết bị cần hủy bỏ" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "reject lỗi: {rej}");
    assert_eq!(rej["data"]["status"], "REJECTED");

    let (st, _) = presign_mod002(&app, &admin, d2_id, "GENERAL").await;
    assert_eq!(st, StatusCode::CONFLICT);
}
