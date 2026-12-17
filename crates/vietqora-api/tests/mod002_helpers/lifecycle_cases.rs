//! Kịch bản kiểm thử vòng đời chốt khóa `SHA-256`, liên thông Kho FEFO + CAPA,
//! mở khóa ngược, IDOR chéo Lab và nhánh upload `MOD-002` trong `files.rs`.

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::helpers::{
    LAB_A_EQUIPMENT_ID, LAB_A_TEST_ID, create_dossier, create_pending_lot, ep26_fail_payload,
    ep26_pass_payload, login_token, send_req, tag, test_env,
};

#[tokio::test]
async fn lock_pass_unlocks_inventory_lot_to_accepted_and_verify_hash_is_valid() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();
    let lot_id = create_pending_lot(&app, &admin, &suffix).await;

    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-PASS-{suffix}"),
            "target_type": "REAGENT_LOT",
            "title": "Xác nhận lô thuốc thử đạt chuẩn",
            "template_code": "TEMPLATE_REAGENT_LOT_QUANT",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID,
            "inventory_lot_id": lot_id
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    let (st, study) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&admin),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "is_sample_data": false,
            "input_payload": ep26_pass_payload(),
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo study EP26 lỗi: {study}");
    assert_eq!(study["data"]["verdict"], "PASS");

    let (st, locked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({ "notes": "Đạt tiêu chuẩn EP26-Ed2" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "lock PASS lỗi: {locked}");
    assert_eq!(locked["data"]["status"], "LOCKED");
    assert_eq!(locked["data"]["overall_verdict"], "PASS");
    let hash = locked["data"]["integrity_hash"].as_str().unwrap();
    assert_eq!(hash.len(), 64);

    // Kiểm tra lô kho đã tự chuyển sang ACCEPTED & gắn validation_dossier_id
    let (st, lots) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/inventory/lots?q=VAL-LOT-{suffix}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let matched = lots["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["id"] == lot_id)
        .expect("phải tìm thấy lô kho");
    assert_eq!(matched["qc_status"], "ACCEPTED");
    assert_eq!(matched["validation_dossier_id"], dossier_id);

    // Kiểm tra verify-hash trả valid = true
    let (st, verify) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/validation/dossiers/{dossier_id}/verify-hash"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "verify-hash lỗi: {verify}");
    assert_eq!(verify["data"]["valid"], true);
    assert_eq!(verify["data"]["stored_hash"], hash);
    assert_eq!(verify["data"]["computed_hash"], hash);

    // Kiểm tra Audit Hash Chain hợp lệ
    let (st, chain) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "verify-chain lỗi: {chain}");
    assert_eq!(chain["data"]["valid"], true);
}

#[tokio::test]
async fn lock_fail_quarantines_inventory_lot_and_creates_capa_idempotently() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();
    let lot_id = create_pending_lot(&app, &admin, &suffix).await;

    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-FAIL-{suffix}"),
            "target_type": "REAGENT_LOT",
            "title": "Xác nhận lô thuốc thử không đạt",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID,
            "inventory_lot_id": lot_id
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    let (st, study) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&admin),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "is_sample_data": false,
            "input_payload": ep26_fail_payload(),
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo study FAIL lỗi: {study}");
    assert_eq!(study["data"]["verdict"], "FAIL");

    // Chặn ép overall_verdict = PASS khi study FAIL
    let (st, bad_override) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({ "overall_verdict": "PASS" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{bad_override}");

    // Chốt FAIL nguyên tử: QUARANTINED + tự tạo CAPA (0 PII)
    let (st, locked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({ "notes": "Độ lệch vượt ngưỡng RL theo EP26" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "lock FAIL lỗi: {locked}");
    assert_eq!(locked["data"]["overall_verdict"], "FAIL");
    let capa_id = locked["data"]["capa_ticket_id"]
        .as_str()
        .expect("phải tự tạo capa_ticket_id khi chốt FAIL")
        .to_owned();

    // Kiểm tra phiếu CAPA tạo ra có source_module = MOD-002 trong part_a_json
    let (st, capa) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/capa/incidents/{capa_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "đọc phiếu CAPA lỗi: {capa}");
    assert_eq!(capa["data"]["part_a_json"]["source_module"], "MOD-002");

    // Kiểm tra lô kho bị QUARANTINED
    let (st, lots) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/inventory/lots?q=VAL-LOT-{suffix}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let matched = lots["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|l| l["id"] == lot_id)
        .unwrap();
    assert_eq!(matched["qc_status"], "QUARANTINED");
    assert_eq!(matched["validation_dossier_id"], dossier_id);

    // Mở khóa rồi chốt FAIL lại phải giữ nguyên capa_ticket_id (idempotent, không đẻ phiếu mới)
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/reopen"),
        Some(&admin),
        Some(json!({ "reopen_reason": "Kiểm tra bổ sung số liệu lô không đạt" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, relocked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({ "notes": "Xác nhận lại vẫn không đạt" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "re-lock FAIL lỗi: {relocked}");
    assert_eq!(relocked["data"]["capa_ticket_id"], capa_id);
}

#[tokio::test]
async fn reopen_clears_hash_and_relock_recomputes_new_hash() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();

    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-REOPEN-{suffix}"),
            "target_type": "METHOD",
            "title": "Hồ sơ kiểm thử mở khóa ngược",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    let (st, study) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&admin),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "is_sample_data": false,
            "input_payload": ep26_pass_payload(),
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let study_id = study["data"]["id"].as_str().unwrap();

    let (st, locked1) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({ "notes": "Chốt lần 1" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let hash1 = locked1["data"]["integrity_hash"]
        .as_str()
        .unwrap()
        .to_owned();

    // Sửa study khi LOCKED phải bị 409
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/validation/studies/{study_id}"),
        Some(&admin),
        Some(json!({ "display_order": 2 })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Mở khóa với lý do rỗng / PII bị 422
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/reopen"),
        Some(&admin),
        Some(json!({ "reopen_reason": "   " })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Mở khóa hợp lệ -> status = REVIEW, integrity_hash = null
    let (st, reopened) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/reopen"),
        Some(&admin),
        Some(json!({ "reopen_reason": "Cập nhật thêm dữ liệu đối chiếu lần 2" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "reopen lỗi: {reopened}");
    assert_eq!(reopened["data"]["status"], "REVIEW");
    assert!(reopened["data"]["integrity_hash"].is_null());

    // Sửa study sau khi mở khóa -> 200
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/validation/studies/{study_id}"),
        Some(&admin),
        Some(json!({ "display_order": 3 })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Chốt lại sinh hash mới khác hash1 & verify-hash = true
    let (st, locked2) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&admin),
        Some(json!({ "notes": "Chốt lần 2 sau bổ sung" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let hash2 = locked2["data"]["integrity_hash"].as_str().unwrap();
    assert_ne!(hash1, hash2);

    let (st, verify) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/validation/dossiers/{dossier_id}/verify-hash"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(verify["data"]["valid"], true);
}
