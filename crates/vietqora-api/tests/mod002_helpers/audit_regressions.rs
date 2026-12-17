//! Bộ test hồi quy vĩnh viễn khóa 100% phát hiện từ kiểm toán độc lập 3 vai trò (`Gói 3.3B`).

use axum::http::{Method, StatusCode};
use serde_json::json;

use crate::helpers::{
    LAB_A_EQUIPMENT_ID, LAB_A_TEST_ID, create_dossier, create_pending_lot, ep26_fail_payload,
    ep26_pass_payload, login_token, presign_mod002, send_req, tag, test_env,
};

#[tokio::test]
async fn audit_zero_pii_parity_and_scientific_float_strings() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();

    // Chuỗi số thực khoa học trong notes/title KHÔNG bị dương tính giả Zero-PII
    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-FLT-{suffix}"),
            "target_type": "METHOD",
            "title": "XNGTSD slope=84.912345678 r=0.998765432",
            "notes": "Kết quả kiểm định 01-02-2026 1234 đạt r=0.998765432 và slope=84.912345678"
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    // Các mẫu PII tinh vi (bare \r, escaped \nP|, +840..., CCCD 3-3-3-3) PHẢI bị chặn 422 PII_REJECTED
    for pii_sample in [
        "H|\\^&|\r1P|1||BN001||NGUYEN^A",
        "MSH|^~\\&|LIS\rpid|1||BN001",
        "MSH|^~\\&|\\nP|1||BN001",
        "Liên hệ +840912345678 để nhận kết quả",
        "Hồ sơ bệnh nhân 079.095.001.234",
    ] {
        let (st, err) = send_req(
            &app,
            Method::POST,
            "/api/v1/validation/studies/compute",
            Some(&admin),
            Some(json!({
                "protocol_code": "EP26_ED2",
                "input_payload": { "note": pii_sample }
            })),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::UNPROCESSABLE_ENTITY,
            "PII lọt: {pii_sample} -> {err}"
        );
        assert_eq!(err["code"], "PII_REJECTED");
    }

    // Presign MOD-002 chứa CCCD phân tách trong tên tệp cũng bị chặn 422 PII_REJECTED
    let (st, err) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin),
        Some(json!({
            "owner_module": "MOD-002",
            "owner_id": dossier_id,
            "slot_code": "079-095-001-234",
            "file_name": "evidence.pdf",
            "mime_type": "application/pdf",
            "file_size_bytes": 4,
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{err}");
    assert_eq!(err["code"], "PII_REJECTED");
}

#[tokio::test]
async fn audit_pending_study_clear_payload_and_approved_to_lock_preserves_verdict() {
    let (app, _state) = test_env();
    let tk = login_token(&app, "LABA-TK").await;
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();
    let lot_id = create_pending_lot(&app, &admin, &suffix).await;

    let dossier = create_dossier(
        &app,
        &tk,
        json!({
            "dossier_code": format!("VAL-PND-{suffix}"),
            "target_type": "REAGENT_LOT",
            "title": "Kiểm thử PENDING và APPROVED -> LOCK",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID,
            "inventory_lot_id": lot_id
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    // Tạo study đạt PASS rồi xóa trắng input_payload: {} -> phải reset về PENDING
    let (st, s1) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&tk),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "is_sample_data": false,
            "input_payload": ep26_pass_payload(),
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let study_id = s1["data"]["id"].as_str().unwrap();
    assert_eq!(s1["data"]["verdict"], "PASS");

    let (st, cleared) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/validation/studies/{study_id}"),
        Some(&tk),
        Some(json!({ "input_payload": {}, "run_compute": false })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "{cleared}");
    assert_eq!(cleared["data"]["verdict"], "PENDING");

    // Chốt PASS khi còn study PENDING phải bị chặn 422
    let (st, err) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&tk),
        Some(json!({ "overall_verdict": "PASS" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{err}");

    // Nạp study FAIL -> Approve CONDITIONAL (có notes) -> Lock {} phải GIỮ CONDITIONAL & mở khóa lô sang ACCEPTED
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/validation/studies/{study_id}"),
        Some(&tk),
        Some(json!({ "input_payload": ep26_fail_payload(), "run_compute": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/approve"),
        Some(&tk),
        Some(json!({
            "overall_verdict": "CONDITIONAL",
            "notes": "Trưởng khoa phê duyệt có điều kiện kèm theo dõi IQC"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, locked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/lock"),
        Some(&tk),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "APPROVED -> LOCK lỗi: {locked}");
    assert_eq!(locked["data"]["overall_verdict"], "CONDITIONAL");
    assert_eq!(locked["data"]["inventory_lot"]["extra"], "ACCEPTED");
    assert!(locked["data"]["capa_ticket_id"].is_null());
}

#[tokio::test]
async fn audit_concurrent_upsert_and_double_lock_race() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();

    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-RACE-{suffix}"),
            "target_type": "METHOD",
            "title": "Kiểm thử race upsert và double lock"
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    // 2 request đồng thời tạo cùng 1 protocol_code -> cả 2 thành công (không văng 409)
    let uri_study = format!("/api/v1/validation/dossiers/{dossier_id}/studies");
    let body_study = json!({
        "protocol_code": "EP26_ED2",
        "is_sample_data": false,
        "input_payload": ep26_fail_payload(),
        "run_compute": true
    });
    let ((st1, b1), (st2, b2)) = tokio::join!(
        send_req(
            &app,
            Method::POST,
            &uri_study,
            Some(&admin),
            Some(body_study.clone())
        ),
        send_req(
            &app,
            Method::POST,
            &uri_study,
            Some(&admin),
            Some(body_study)
        )
    );
    assert!(
        matches!(st1, StatusCode::CREATED | StatusCode::OK)
            && matches!(st2, StatusCode::CREATED | StatusCode::OK),
        "race upsert lỗi: {st1} {b1} | {st2} {b2}"
    );

    // 2 request đồng thời lock hồ sơ FAIL -> đúng 1 OK + 1 CONFLICT, chỉ tạo 1 CAPA
    let uri_lock = format!("/api/v1/validation/dossiers/{dossier_id}/lock");
    let ((l1, _), (l2, _)) = tokio::join!(
        send_req(&app, Method::POST, &uri_lock, Some(&admin), Some(json!({}))),
        send_req(&app, Method::POST, &uri_lock, Some(&admin), Some(json!({})))
    );
    let statuses = [l1, l2];
    assert_eq!(statuses.iter().filter(|&&s| s == StatusCode::OK).count(), 1);
    assert_eq!(
        statuses
            .iter()
            .filter(|&&s| s == StatusCode::CONFLICT)
            .count(),
        1
    );
}

#[tokio::test]
async fn audit_mu_date_bounds_lot_hijack_and_verify_hash_negative() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();
    let lot_id = create_pending_lot(&app, &admin, &suffix).await;

    let d1 = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-LOT1-{suffix}"),
            "target_type": "REAGENT_LOT",
            "title": "Hồ sơ gắn lô 1",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID,
            "inventory_lot_id": lot_id
        }),
    )
    .await;
    let d1_id = d1["id"].as_str().unwrap();

    // verify-hash trên hồ sơ DRAFT trả valid = false
    let (st, vh) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/validation/dossiers/{d1_id}/verify-hash"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(vh["data"]["valid"], false);

    // Ngày cực biên +262142-12-31 trên mu/pull-iqc-eqa trả 422 (không panic)
    let (st, err) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{d1_id}/mu/pull-iqc-eqa"),
        Some(&admin),
        Some(json!({ "from_date": "+262142-12-30", "to_date": "+262142-12-31" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{err}");

    // Chốt FAIL D1 -> lô bị QUARANTINED và gắn D1
    let (st, _) = send_req(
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
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{d1_id}/lock"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Hồ sơ D2 KHÔNG được phép chiếm quyền mở khóa lô đã gắn D1 (409)
    let d2 = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-LOT2-{suffix}"),
            "target_type": "REAGENT_LOT",
            "title": "Hồ sơ cố vượt cách ly lô",
            "inventory_lot_id": lot_id
        }),
    )
    .await;
    let d2_id = d2["id"].as_str().unwrap();
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{d2_id}/studies"),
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
    let (st, hijack) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{d2_id}/lock"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CONFLICT,
        "không được chiếm lô của hồ sơ khác: {hijack}"
    );
    let _ = presign_mod002(&app, &admin, d2_id, "CHECK").await;
}
