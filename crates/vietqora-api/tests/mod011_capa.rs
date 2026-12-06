//! Kiểm thử tích hợp Phân hệ `MOD-011` — Quản lý Sự cố, SKPH & CAPA (`/api/v1/capa/*`):
//! - `LAB_STAFF` báo sự cố mới thành công (`201`), cập nhật hoàn thành đầu việc được giao,
//!   nhưng bị chặn `403` khi cố phê duyệt / đánh giá hiệu quả / đóng phiếu.
//! - `QA` / `LAB_ADMIN` chạy đủ vòng đời 5 trạng thái (`NEW` -> `ANALYZING` -> `IN_PROGRESS`
//!   -> `VERIFYING` -> `CLOSED`), đính kèm minh chứng 2 bước `SHA-256` (`MOD-011`), khóa cứng
//!   phiếu + tệp bằng chứng, chặn nhảy cóc trạng thái (`409`) và mở lại phiếu đã đóng bắt buộc
//!   cờ `REOPEN_LOCKED_PERIOD` + lý do + audit.
//! - Cưỡng chế Zero-PII (`422 PII_REJECTED`) cho CCCD 12 số, SĐT Việt Nam và HL7 `PID|`.
//! - Cách ly tuyệt đối Lab A <-> Lab B, khóa `VIEWER` (`403` mọi thao tác ghi) & xác minh
//!   chuỗi băm kiểm toán (`POST /api/v1/audit-logs/verify-chain` trả `VALID`).

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::{AppState, Config, build_router};

const SEED_PASSWORD: &str = "VietqoraDemo#2026";
const LAB_A_EQ_ID: &str = "11111111-0000-4000-8000-000000000101";
const LAB_B_EQ_ID: &str = "22222222-0000-4000-8000-000000000101";
const LAB_A_STAFF_ID: &str = "11111111-0000-4000-8000-000000000014";

/// 1x1 PNG hợp lệ (đủ magic bytes `89 50 4E 47 0D 0A 1A 0A`).
const SAMPLE_PNG_BYTES: &[u8] = &[
    0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44, 0x52,
    0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F, 0x15, 0xC4,
    0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00, 0x01, 0x00, 0x00,
    0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49, 0x45, 0x4E, 0x44, 0xAE,
    0x42, 0x60, 0x82,
];

fn test_env() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("cấu hình .env cục bộ phải đầy đủ");
    let state = AppState::from_config(&cfg).expect("khởi tạo AppState");
    let app = build_router(state.clone(), &cfg.cors_allowed_origins);
    (app, state)
}

async fn send_req(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, parsed)
}

async fn login_token(app: &Router, identifier: &str) -> String {
    let (st, body) = send_req(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": identifier, "password": SEED_PASSWORD })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "login {identifier} lỗi: {body}");
    body["data"]["access_token"].as_str().unwrap().to_owned()
}

fn rand_tag() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_ascii_uppercase()
}

#[tokio::test]
async fn test_capa_full_lifecycle_rbac_evidence_reopen_and_audit() {
    let (app, _state) = test_env();
    let ktv_a = login_token(&app, "LABA-KTV").await;
    let qa_a = login_token(&app, "LABA-QA").await;
    let adm_a = login_token(&app, "LABA-ADM").await;
    let tag = rand_tag();

    // 1. LAB_STAFF báo sự cố nhanh thành công (liên kết thiết bị Lab A)
    let (st, created) = send_req(
        &app,
        Method::POST,
        "/api/v1/capa/incidents",
        Some(&ktv_a),
        Some(json!({
            "title": format!("Sụ cố mẫu vỡ khi ly tâm {tag}"),
            "source_type": "ANALYTICAL",
            "sub_source": "PRE_ANALYTICAL",
            "department": "BIOCHEMISTRY",
            "risk_level": "HIGH",
            "equipment_id": LAB_A_EQ_ID,
            "description": format!("Ống mẫu bị nứt trong quá trình ly tâm ca sáng {tag}, không có định danh BN."),
            "immediate_action": "Cô lập khoang ly tâm, khử khuẩn theo SOP an toàn sinh học và yêu cầu lấy mẫu lại."
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "KTV tạo phiếu sự cố lỗi: {created}");
    let ticket_id = created["data"]["id"].as_str().unwrap().to_owned();
    let ticket_code = created["data"]["ticket_code"].as_str().unwrap().to_owned();
    assert!(
        ticket_code.starts_with("SKPH-"),
        "ticket_code phải có tiền tố SKPH-: {ticket_code}"
    );
    assert_eq!(created["data"]["status"], "NEW");
    assert_eq!(created["data"]["equipment_id"], LAB_A_EQ_ID);

    // 2. LAB_STAFF bị chặn 403 khi cố chuyển trạng thái / phê duyệt / đóng phiếu hoặc cập nhật RCA
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&ktv_a),
        Some(json!({ "target_status": "ANALYZING" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&ktv_a),
        Some(json!({
            "part_b_root_cause_json": { "root_cause_summary": "KTV không được phép tự chốt RCA" }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 3. Chặn nhảy cóc trạng thái NEW -> CLOSED (409 Conflict)
    let (st, jump_body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&qa_a),
        Some(json!({
            "target_status": "CLOSED",
            "effectiveness_status": "EFFECTIVE",
            "effectiveness_note": "Nhảy cóc không hợp lệ"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "nhảy cóc phải trả 409: {jump_body}");

    // 4. QA chuyển NEW -> ANALYZING
    let (st, body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&qa_a),
        Some(json!({ "target_status": "ANALYZING" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "NEW -> ANALYZING lỗi: {body}");
    assert_eq!(body["data"]["status"], "ANALYZING");

    // 5. ANALYZING -> IN_PROGRESS bị chặn 422 nếu chưa điền RCA 5-Why / tóm tắt
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&qa_a),
        Some(json!({ "target_status": "IN_PROGRESS" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 6. QA cập nhật RCA (5-Why + 5M) + phân công + hạn xử lý
    let (st, updated) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&qa_a),
        Some(json!({
            "assignee_id": LAB_A_STAFF_ID,
            "due_date": "2027-01-15",
            "part_b_root_cause_json": {
                "five_why": [
                    "Ống mẫu nứt trong rotor ly tâm",
                    "Đối trọng đặt lệch khay đối diện",
                    "KTV chưa kiểm tra bảng cân bằng trước khi đóng nắp"
                ],
                "fishbone_5m": {
                    "man": "Thao tác vội đầu ca",
                    "machine": "Rotor ly tâm hoạt động bình thường",
                    "method": "Thiếu bảng nhắc cân đối trọng dán cạnh máy"
                },
                "root_cause_summary": "Thiếu bước kiểm tra đối trọng trước khi khởi động máy ly tâm."
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "QA cập nhật RCA lỗi: {updated}");

    // 7. ANALYZING -> IN_PROGRESS thành công sau khi có RCA
    let (st, body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&qa_a),
        Some(json!({ "target_status": "IN_PROGRESS" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "ANALYZING -> IN_PROGRESS lỗi: {body}");
    assert_eq!(body["data"]["status"], "IN_PROGRESS");

    // 8. IN_PROGRESS -> VERIFYING bị chặn 422 nếu chưa có hành động khắc phục nào
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&qa_a),
        Some(json!({ "target_status": "VERIFYING" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 9. QA tạo đầu việc khắc phục giao cho LABA-KTV; KTV hoàn thành đầu việc được giao
    let (st, act_res) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/actions"),
        Some(&qa_a),
        Some(json!({
            "action_type": "CORRECTIVE",
            "description": "Dán checklist cân đối trọng tại máy ly tâm và tập huấn lại toàn ca.",
            "assignee_id": LAB_A_STAFF_ID,
            "due_date": "2027-01-10"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo action lỗi: {act_res}");
    let action_id = act_res["data"]["id"].as_str().unwrap().to_owned();

    let (st, done_res) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{ticket_id}/actions/{action_id}"),
        Some(&ktv_a),
        Some(json!({ "completed": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "KTV hoàn thành action được giao lỗi: {done_res}");
    assert!(done_res["data"]["completed_at"].is_string());

    // 10. Đính kèm minh chứng 2 bước SHA-256 cho MOD-011
    let png_sha256 = hex::encode(Sha256::digest(SAMPLE_PNG_BYTES));
    let (st, presign_bad) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&qa_a),
        Some(json!({
            "owner_module": "MOD-011",
            "owner_id": Uuid::new_v4(),
            "slot_code": "PART_A_INCIDENT",
            "file_name": "khong_ton_tai.png",
            "mime_type": "image/png",
            "file_size_bytes": SAMPLE_PNG_BYTES.len(),
            "sha256": png_sha256
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::NOT_FOUND,
        "owner_id không tồn tại phải trả 404: {presign_bad}"
    );

    let (st, presign_ok) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&qa_a),
        Some(json!({
            "owner_module": "MOD-011",
            "owner_id": ticket_id,
            "slot_code": "PART_A_INCIDENT",
            "file_name": format!("minh_chung_{tag}.png"),
            "mime_type": "image/png",
            "file_size_bytes": SAMPLE_PNG_BYTES.len(),
            "sha256": png_sha256
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "presign MOD-011 lỗi: {presign_ok}");
    let file_id = presign_ok["data"]["file_id"].as_str().unwrap().to_owned();
    let upload_url = presign_ok["data"]["upload_url"].as_str().unwrap().to_owned();

    let put_res = reqwest::Client::new()
        .put(&upload_url)
        .header("Content-Type", "image/png")
        .body(SAMPLE_PNG_BYTES.to_vec())
        .send()
        .await
        .expect("PUT lên S3 staging phải thành công");
    assert!(put_res.status().is_success(), "PUT S3 lỗi: {}", put_res.status());

    let (st, commit_ok) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&qa_a),
        Some(json!({ "file_id": file_id, "sha256": png_sha256 })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "commit MOD-011 lỗi: {commit_ok}");

    // 11. IN_PROGRESS -> VERIFYING -> CLOSED (KTV bị chặn 403 khi đóng, QA đóng thành công)
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&qa_a),
        Some(json!({ "target_status": "VERIFYING" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&ktv_a),
        Some(json!({
            "target_status": "CLOSED",
            "effectiveness_status": "EFFECTIVE",
            "effectiveness_note": "KTV cố tự đóng phiếu"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, closed) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&qa_a),
        Some(json!({
            "target_status": "CLOSED",
            "effectiveness_status": "EFFECTIVE",
            "effectiveness_note": "Đã kiểm tra lại 2 tuần liên tiếp không phát sinh lặp lại sự cố ly tâm.",
            "recurrence_check": "Không tái diễn trong 14 ngày theo dõi."
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "QA đóng phiếu CAPA lỗi: {closed}");
    assert_eq!(closed["data"]["status"], "CLOSED");
    assert_eq!(closed["data"]["effectiveness_status"], "EFFECTIVE");
    assert!(closed["data"]["closed_at"].is_string());
    assert_eq!(
        closed["data"]["integrity_hash"].as_str().unwrap().len(),
        64
    );
    assert_eq!(closed["data"]["evidence_files"][0]["is_locked"], true);

    // 12. Phiếu đã đóng bị khóa bất biến (PATCH, thêm action, presign mới đều trả 409 RECORD_LOCKED)
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&adm_a),
        Some(json!({ "risk_level": "LOW" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&adm_a),
        Some(json!({
            "owner_module": "MOD-011",
            "owner_id": ticket_id,
            "slot_code": "SIGNED_SCAN",
            "file_name": "sau_khi_dong.png",
            "mime_type": "image/png",
            "file_size_bytes": SAMPLE_PNG_BYTES.len(),
            "sha256": png_sha256
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 13. Mở lại phiếu đã đóng: QA (không có cờ REOPEN_LOCKED_PERIOD) bị 403;
    //     LAB_ADMIN thiếu lý do bị 422; LAB_ADMIN có lý do hợp lệ thành công & ghi audit!
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&qa_a),
        Some(json!({
            "target_status": "ANALYZING",
            "reopen_reason": "QA không có cờ REOPEN_LOCKED_PERIOD nên phải bị chặn."
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&adm_a),
        Some(json!({ "target_status": "ANALYZING", "reopen_reason": "ngan" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, reopened) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&adm_a),
        Some(json!({
            "target_status": "ANALYZING",
            "reopen_reason": "Bổ sung biên bản hiệu chuẩn lại tốc độ vòng quay rotor theo khuyến nghị đánh giá nội bộ."
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "LAB_ADMIN mở lại phiếu lỗi: {reopened}");
    assert_eq!(reopened["data"]["status"], "ANALYZING");
    assert!(reopened["data"]["closed_at"].is_null());
    assert!(reopened["data"]["integrity_hash"].is_null());

    // 14. Xác minh chuỗi băm kiểm toán toàn vẹn VALID
    let (st, chain) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&adm_a),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "verify-chain lỗi: {chain}");
    assert_eq!(chain["data"]["valid"], true, "audit chain không hợp lệ: {chain}");
}

#[tokio::test]
async fn test_capa_zero_pii_isolation_and_viewer_lock() {
    let (app, _state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let adm_b = login_token(&app, "LABB-ADM").await;
    let vwr_a = login_token(&app, "LABA-VWR").await;
    let tag = rand_tag();

    // 1. Chặn Zero-PII: CCCD 12 số, SĐT VN, HL7 PID|
    for bad_desc in [
        "Mẫu bệnh nhân có CCCD 079095012345 bị đông cục",
        "Đã gọi SĐT 0912.345.678 để lấy lại mẫu",
        "Khung tin lỗi PID|1||BN001^NGUYEN^VAN^A",
    ] {
        let (st, body) = send_req(
            &app,
            Method::POST,
            "/api/v1/capa/incidents",
            Some(&adm_a),
            Some(json!({
                "title": format!("Kiểm thử PII {tag}"),
                "source_type": "ANALYTICAL",
                "description": bad_desc
            })),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::UNPROCESSABLE_ENTITY,
            "PII phải trả 422 cho `{bad_desc}`: {body}"
        );
        assert_eq!(body["code"], "PII_REJECTED");
    }

    // 2. Không được liên kết thiết bị thuộc Lab B vào phiếu Lab A (404)
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/capa/incidents",
        Some(&adm_a),
        Some(json!({
            "title": format!("Thử liên kết chéo Lab {tag}"),
            "source_type": "EQUIPMENT",
            "equipment_id": LAB_B_EQ_ID,
            "description": "Kiểm tra khóa chéo thiết bị giữa Lab A và Lab B."
        })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 3. Tạo phiếu hợp lệ tại Lab A, thử chèn HL7 PID vào RCA (422 PII_REJECTED)
    let (st, created) = send_req(
        &app,
        Method::POST,
        "/api/v1/capa/incidents",
        Some(&adm_a),
        Some(json!({
            "title": format!("Sự cố hiệu chuẩn pipet {tag}"),
            "source_type": "EQUIPMENT",
            "risk_level": "MEDIUM",
            "description": "Sai số thể tích pipet vượt ngưỡng cho phép khi kiểm tra định kỳ."
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let ticket_id = created["data"]["id"].as_str().unwrap().to_owned();

    let (st, rca_pii) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&adm_a),
        Some(json!({
            "part_b_root_cause_json": {
                "five_why": ["Nhầm thông tin PID|1||BN999"],
                "root_cause_summary": "Thử lưu dữ liệu bệnh nhân"
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(rca_pii["code"], "PII_REJECTED");

    // 4. Cách ly tuyệt đối Lab A <-> Lab B (LABB-ADM không đọc/sửa được phiếu Lab A)
    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&adm_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&adm_b),
        Some(json!({ "risk_level": "LOW" })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 5. Khóa VIEWER 2 lớp: đọc được summary/list/detail (200), mọi thao tác ghi trả 403
    let (st, _) = send_req(&app, Method::GET, "/api/v1/capa/summary", Some(&vwr_a), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = send_req(&app, Method::GET, "/api/v1/capa/incidents", Some(&vwr_a), None).await;
    assert_eq!(st, StatusCode::OK);
    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&vwr_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    for (method, uri, payload) in [
        (
            Method::POST,
            "/api/v1/capa/incidents".to_owned(),
            json!({ "title": "Viewer tao", "source_type": "IQC", "description": "Khong duoc phep" }),
        ),
        (
            Method::PATCH,
            format!("/api/v1/capa/incidents/{ticket_id}"),
            json!({ "risk_level": "LOW" }),
        ),
        (
            Method::POST,
            format!("/api/v1/capa/incidents/{ticket_id}/transition"),
            json!({ "target_status": "ANALYZING" }),
        ),
        (
            Method::POST,
            format!("/api/v1/capa/incidents/{ticket_id}/actions"),
            json!({ "action_type": "CORRECTIVE", "description": "Khong duoc phep" }),
        ),
    ] {
        let (st, _) = send_req(&app, method, &uri, Some(&vwr_a), Some(payload)).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "VIEWER phải bị chặn 403 tại {uri}");
    }

    // 6. Ghim các lỗ hổng bảo mật từ BugHunter (CRIT-01, HIGH-01, HIGH-02, HIGH-03, HIGH-04)
    let ktv_a = login_token(&app, "LABA-KTV").await;

    // 6a. CRIT-01: Truyền reopen_reason (kể cả chứa PII) ở bước chuyển trạng thái không phải mở lại -> 422
    let (st, crit_res) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&adm_a),
        Some(json!({
            "target_status": "ANALYZING",
            "reopen_reason": "BN Nguyen Van A CCCD 079095012345 SDT 0912345678"
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::UNPROCESSABLE_ENTITY,
        "CRIT-01: reopen_reason ngoài bước mở lại phải bị chặn 422: {crit_res}"
    );

    // Chuyển hợp lệ sang ANALYZING
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&adm_a),
        Some(json!({ "target_status": "ANALYZING" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 6b. HIGH-01: Số 12 chữ số (CCCD dạng JSON number) trong part_b_root_cause_json -> 422 PII_REJECTED
    let (st, high1_res) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&adm_a),
        Some(json!({
            "part_b_root_cause_json": {
                "root_cause_summary": "OK",
                "cccd": 790950123456_i64
            }
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::UNPROCESSABLE_ENTITY,
        "HIGH-01: JSON number chứa 12 chữ số CCCD phải trả 422: {high1_res}"
    );

    // 6c. HIGH-02: file_name chứa CCCD / SĐT khi presign -> 422 PII_REJECTED
    let png_sha256 = hex::encode(Sha256::digest(SAMPLE_PNG_BYTES));
    let (st, high2_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&adm_a),
        Some(json!({
            "owner_module": "MOD-011",
            "owner_id": ticket_id,
            "slot_code": "PART_A_INCIDENT",
            "file_name": "BN_079095012345_0912345678.png",
            "mime_type": "image/png",
            "file_size_bytes": SAMPLE_PNG_BYTES.len(),
            "sha256": png_sha256
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::UNPROCESSABLE_ENTITY,
        "HIGH-02: file_name chứa PII phải trả 422: {high2_res}"
    );

    // 6d. HIGH-03: KTV không liên quan tới phiếu bị chặn 403 khi tải minh chứng hoặc dùng khe QA (PART_B_RCA)
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&ktv_a),
        Some(json!({
            "owner_module": "MOD-011",
            "owner_id": ticket_id,
            "slot_code": "PART_B_RCA",
            "file_name": "ktv_slot_qa.png",
            "mime_type": "image/png",
            "file_size_bytes": SAMPLE_PNG_BYTES.len(),
            "sha256": png_sha256
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "HIGH-03: KTV không được tải tệp vào khe PART_B_RCA");

    // 6e. HIGH-04: Giả mạo reopen_history/approved_by trong PATCH bị loại bỏ & đóng phiếu EFFECTIVE với action chưa hoàn thành bị chặn 422
    let (st, patched) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{ticket_id}"),
        Some(&adm_a),
        Some(json!({
            "part_b_root_cause_json": {
                "root_cause_summary": "Lỗi hiệu chuẩn đầu dò",
                "reopen_history": [{ "reason": "Gia mao" }],
                "approved_by": "forged-user"
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "PATCH RCA hợp lệ lỗi: {patched}");
    assert!(
        patched["data"]["part_b_root_cause_json"]["reopen_history"].is_null(),
        "HIGH-04: reopen_history giả mạo phải bị tước bỏ"
    );
    assert!(
        patched["data"]["part_b_root_cause_json"]["approved_by"].is_null(),
        "HIGH-04: approved_by giả mạo phải bị tước bỏ"
    );

    // Chuyển ANALYZING -> IN_PROGRESS, thêm 1 hành động CHƯA hoàn thành, chuyển sang VERIFYING rồi thử đóng EFFECTIVE -> 422
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&adm_a),
        Some(json!({ "target_status": "IN_PROGRESS" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/actions"),
        Some(&adm_a),
        Some(json!({
            "action_type": "CORRECTIVE",
            "description": "Chưa hoàn thành hành động này"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&adm_a),
        Some(json!({ "target_status": "VERIFYING" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, close_err) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/capa/incidents/{ticket_id}/transition"),
        Some(&adm_a),
        Some(json!({
            "target_status": "CLOSED",
            "effectiveness_status": "EFFECTIVE",
            "effectiveness_note": "Cố đóng khi còn đầu việc chưa hoàn thành"
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::UNPROCESSABLE_ENTITY,
        "HIGH-04: Đóng EFFECTIVE khi còn action chưa hoàn thành phải trả 422: {close_err}"
    );
}
