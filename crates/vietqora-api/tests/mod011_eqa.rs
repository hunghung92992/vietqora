//! Kiểm thử tích hợp `MOD-011` EQA (`/api/v1/eqa/*`) trên PostgreSQL thật:
//! - RBAC 3 vai trò (`LAB_ADMIN`, `LAB_STAFF`, `VIEWER`) + cờ `REOPEN_LOCKED_PERIOD`.
//! - Vòng đời đợt: `PHASE_A_SUBMIT` -> `PHASE_B_EVAL` -> `LOCKED` -> reopen -> `VOID`.
//! - Đa mẫu (`S1`/`S2`), đa tầng Peer Group, đơn vị chứa `/` (`mmol/L`, `U/L`).
//! - Chống IDOR chéo 2 Lab, chặn Zero-PII (`422`), loại `VOID` khỏi thống kê.
//! - Khép vòng `EQA FAIL -> CAPA` chống race (`tokio::join!`) chỉ sinh đúng 1 phiếu `SKPH`.
//! - Xác minh `POST /api/v1/audit-logs/verify-chain` trả `VALID`.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::{AppState, Config, build_router};

const SEED_PASSWORD: &str = "VietqoraDemo#2026";
const LAB_A_TEST_ID: &str = "11111111-0000-4000-8000-000000000102";
const LAB_A_EQUIPMENT_ID: &str = "11111111-0000-4000-8000-000000000101";
const LAB_B_TEST_ID: &str = "22222222-0000-4000-8000-000000000102";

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

fn tag() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_ascii_uppercase()
}

async fn presign_eqa_slot(
    app: &Router,
    token: &str,
    round_id: &str,
    slot: &str,
) -> (StatusCode, Value) {
    send_req(
        app,
        Method::POST,
        "/api/v1/files/presign",
        Some(token),
        Some(json!({
            "owner_module": "MOD-011",
            "owner_id": round_id,
            "slot_code": slot,
            "file_name": format!("eqa-{slot}-{}.pdf", tag()),
            "mime_type": "application/pdf",
            "file_size_bytes": 4,
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
        })),
    )
    .await
}

/// Tạo chương trình + đợt EQA mới cho Lab A, trả về `(program_id, round_id)`.
async fn seed_round(app: &Router, token: &str, suffix: &str) -> (String, String) {
    let (st, program) = send_req(
        app,
        Method::POST,
        "/api/v1/eqa/programs",
        Some(token),
        Some(json!({
            "provider_name": "VEQAS",
            "program_name": format!("Chương trình EQA {suffix}"),
            "department": "BIOCHEMISTRY",
            "stat_method": "ISO_13528",
            "program_code": format!("EQA-{suffix}"),
            "cycle_year": 2026,
            "plan_meta_json": {
                "participation_fee": 1200000,
                "items": [{
                    "name": "Glucose",
                    "standard": "VEQAS",
                    "reagent": "Hóa chất đối chứng",
                    "frequency": "2 lần/năm",
                    "annual_quantity": 4,
                    "unit_price": 850000
                }],
                "auto_reminder_days": [5, 1]
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo chương trình lỗi: {program}");
    let program_id = program["data"]["id"].as_str().unwrap().to_owned();

    let (st, round) = send_req(
        app,
        Method::POST,
        "/api/v1/eqa/rounds",
        Some(token),
        Some(json!({
            "program_id": program_id,
            "round_code": format!("R-{suffix}"),
            "due_date": "2026-12-31",
            "received_date": "2026-12-01",
            "analyzed_date": "2026-12-05",
            "report_received_date": "2026-12-10"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo đợt lỗi: {round}");
    let round_id = round["data"]["id"].as_str().unwrap().to_owned();
    (program_id, round_id)
}

#[tokio::test]
async fn eqa_docx_exports_have_safe_headers_for_reader_roles() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let viewer = login_token(&app, "LABA-VWR").await;
    let (_program_id, round_id) = seed_round(&app, &admin, &tag()).await;
    for token in [&admin, &staff, &viewer] {
        let req = Request::builder()
            .method(Method::GET)
            .uri(format!("/api/v1/eqa/rounds/{round_id}/export/review-docx"))
            .header(header::AUTHORIZATION, format!("Bearer {token}"))
            .body(Body::empty())
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert_eq!(
            res.headers()[header::CONTENT_TYPE],
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document"
        );
        assert_eq!(res.headers()["x-content-type-options"], "nosniff");
        assert_eq!(res.headers()["x-frame-options"], "DENY");
        assert_eq!(
            res.headers()["referrer-policy"],
            "strict-origin-when-cross-origin"
        );
        let disposition = res.headers()[header::CONTENT_DISPOSITION].to_str().unwrap();
        assert!(disposition.contains("filename*="));
        assert!(!disposition.contains('\n'));
        assert!(!disposition.contains('\r'));
        let bytes = axum::body::to_bytes(res.into_body(), 2 * 1024 * 1024)
            .await
            .unwrap();
        assert!(bytes.starts_with(b"PK\x03\x04"));
    }
    let (st, _) = send_req(
        &app,
        Method::GET,
        "/api/v1/eqa/plans/2026/export/docx",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let admin_req = Request::builder()
        .method(Method::GET)
        .uri("/api/v1/eqa/plans/2026/export/docx")
        .header(header::AUTHORIZATION, format!("Bearer {admin}"))
        .body(Body::empty())
        .unwrap();
    let admin_res = app.clone().oneshot(admin_req).await.unwrap();
    let admin_bytes = axum::body::to_bytes(admin_res.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let admin_docx = String::from_utf8_lossy(&admin_bytes);
    assert!(admin_docx.contains("850000.00"));

    let viewer_req = Request::builder()
        .method(Method::GET)
        .uri("/api/v1/eqa/plans/2026/export/docx")
        .header(header::AUTHORIZATION, format!("Bearer {viewer}"))
        .body(Body::empty())
        .unwrap();
    let viewer_res = app.clone().oneshot(viewer_req).await.unwrap();
    let viewer_bytes = axum::body::to_bytes(viewer_res.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    let viewer_docx = String::from_utf8_lossy(&viewer_bytes);
    assert!(!viewer_docx.contains("850000.00"));
    assert!(viewer_docx.contains("-") || viewer_docx.contains("2 lần/năm"));

    for invalid_year in [1999, 2101] {
        let (invalid_status, invalid_body) = send_req(
            &app,
            Method::GET,
            &format!("/api/v1/eqa/plans/{invalid_year}/export/docx"),
            Some(&viewer),
            None,
        )
        .await;
        assert_eq!(invalid_status, StatusCode::UNPROCESSABLE_ENTITY);
        assert_eq!(invalid_body["code"], "VALIDATION_FAILED");
    }
}

#[tokio::test]
async fn eqa_rbac_lifecycle_multisample_and_capa_race() {
    let (app, state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let viewer = login_token(&app, "LABA-VWR").await;
    let other_lab = login_token(&app, "LABB-ADM").await;
    let suffix = tag();
    let (_program_id, round_id) = seed_round(&app, &admin, &suffix).await;

    // 1. VIEWER bị chặn mọi thao tác ghi (403) nhưng vẫn đọc được dữ liệu Lab.
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/eqa/rounds",
        Some(&viewer),
        Some(json!({ "program_id": Uuid::new_v4(), "round_code": "R-VIEW", "due_date": "2026-12-31" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "VIEWER không được tạo đợt");

    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/eqa/rounds/{round_id}"),
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "VIEWER vẫn đọc được đợt EQA của Lab A");

    // 2. LAB_STAFF nhập liệu kết quả đa mẫu, đa tầng peer, đơn vị chứa `/`.
    let (st, s1) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/results"),
        Some(&staff),
        Some(json!({
            "test_id": LAB_A_TEST_ID,
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "sample_code": "S1",
            "assessment_type": "QUANT",
            "peer_tier": "SAME_INSTRUMENT",
            "lab_value": 5.85,
            "peer_mean": 5.5,
            "peer_sd": 0.1,
            "assigned_value": 5.5,
            "u_lab": 0.24,
            "u_ref": 0.18,
            "unit": "mmol/L"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "KTV nhập S1 lỗi: {s1}");
    let result_s1 = s1["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(s1["data"]["verdict"], "FAIL", "Z=3.5 phải là FAIL");
    assert_eq!(s1["data"]["unit"], "mmol/L");

    let (st, s2) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/results"),
        Some(&staff),
        Some(json!({
            "test_id": LAB_A_TEST_ID,
            "sample_code": "S2",
            "assessment_type": "QUANT",
            "peer_tier": "ALL_METHODS",
            "lab_value": 5.75,
            "peer_mean": 5.5,
            "peer_sd": 0.1,
            "unit": "U/L"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "KTV nhập S2 lỗi: {s2}");
    assert_eq!(s2["data"]["verdict"], "WARNING", "Z=2.5 phải là WARNING");

    // 3. Duplicate 5-key bị chặn (409).
    let (st, dup) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/results"),
        Some(&staff),
        Some(json!({
            "test_id": LAB_A_TEST_ID,
            "sample_code": "S1",
            "assessment_type": "QUANT",
            "peer_tier": "SAME_INSTRUMENT",
            "lab_value": 5.9,
            "peer_mean": 5.5,
            "peer_sd": 0.1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "duplicate 5-key phải 409: {dup}");

    // 4. Zero-PII bị chặn (422).
    let (st, pii) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/results"),
        Some(&staff),
        Some(json!({
            "test_id": LAB_A_TEST_ID,
            "sample_code": "P|1",
            "assessment_type": "QUANT",
            "lab_value": 5.9,
            "peer_mean": 5.5,
            "peer_sd": 0.1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "PII phải 422: {pii}");
    assert_eq!(pii["code"], "PII_REJECTED");

    // 5. IDOR: Lab B không đọc/không sửa được đợt của Lab A (404, không lộ tồn tại).
    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/eqa/rounds/{round_id}"),
        Some(&other_lab),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "Lab B không được đọc đợt Lab A");
    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/eqa/rounds/{round_id}/export/review-docx"),
        Some(&other_lab),
        None,
    )
    .await;
    assert_eq!(
        st,
        StatusCode::NOT_FOUND,
        "Lab B không được xuất phiếu Lab A"
    );
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/results/{result_s1}"),
        Some(&other_lab),
        Some(json!({ "lab_value": 1.0 })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::NOT_FOUND,
        "Lab B không được sửa kết quả Lab A"
    );

    // 6. Chuyển Giai đoạn B và khóa bất biến.
    let (st, phase_b) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/phase-b"),
        Some(&admin),
        Some(json!({ "review_form_json": { "form_code": "XN.QTQL.016-BM.01", "qa_note": "Da xem xet" } })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "chuyển phase B lỗi: {phase_b}");
    assert_eq!(phase_b["data"]["phase"], "PHASE_B_EVAL");

    let (st, locked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/lock"),
        Some(&admin),
        Some(json!({ "approval_note": "Da phe duyet ket qua EQA" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "khóa đợt lỗi: {locked}");
    assert_eq!(locked["data"]["phase"], "LOCKED");
    assert!(
        locked["data"]["integrity_hash"]
            .as_str()
            .is_some_and(|h| h.len() == 64)
    );

    // 7. Kết quả trong đợt LOCKED không sửa được (409).
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/results/{result_s1}"),
        Some(&staff),
        Some(json!({ "lab_value": 5.9 })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CONFLICT,
        "đợt LOCKED không được sửa kết quả"
    );

    // 8. Chỉ QA (không có cờ `REOPEN_LOCKED_PERIOD`) mới bị chặn khi reopen.
    let qa = login_token(&app, "LABA-QA").await;
    let (st, blocked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/reopen"),
        Some(&qa),
        Some(json!({ "reason": "Mo lai dot EQA de sua so lieu sai lech" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN, "QA thiếu cờ phải 403: {blocked}");

    let (st, reopened) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/reopen"),
        Some(&admin),
        Some(json!({ "reason": "Mo lai dot EQA de sua so lieu sai lech peer group" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "reopen bằng cờ phải 200: {reopened}");
    assert_eq!(reopened["data"]["phase"], "PHASE_B_EVAL");

    // 9. Khép vòng EQA FAIL -> CAPA chống race: hai request đồng thời chỉ sinh 1 phiếu.
    let reason = "Sai lech EQA Z-score vuot 3SD, can mo phieu SKPH de phan tich nguyen nhan";
    let capa_uri = format!("/api/v1/eqa/results/{result_s1}/capa");
    let (first, second) = tokio::join!(
        send_req(
            &app,
            Method::POST,
            &capa_uri,
            Some(&staff),
            Some(json!({ "reason": reason })),
        ),
        send_req(
            &app,
            Method::POST,
            &capa_uri,
            Some(&staff),
            Some(json!({ "reason": reason })),
        ),
    );
    let codes = [first.0, second.0];
    assert!(
        codes.contains(&StatusCode::CREATED)
            && codes
                .iter()
                .all(|c| *c == StatusCode::CREATED || *c == StatusCode::OK),
        "hai request CAPA phải cùng thành công: {codes:?} / {:?} {:?}",
        first.1,
        second.1
    );
    let ticket_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM public.capa_tickets WHERE tenant_id=(SELECT tenant_id FROM public.users WHERE employee_code='LABA-ADM') AND source_type='EQA' AND source_ref_id=$1",
    )
    .bind(Uuid::parse_str(&result_s1).unwrap())
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(
        ticket_count, 1,
        "chỉ được sinh đúng 1 phiếu CAPA cho 1 kết quả EQA"
    );
    let linked: Option<Uuid> =
        sqlx::query_scalar("SELECT capa_ticket_id FROM public.eqa_results WHERE id=$1")
            .bind(Uuid::parse_str(&result_s1).unwrap())
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert!(
        linked.is_some(),
        "kết quả EQA phải được liên kết phiếu CAPA"
    );

    // 10. Chuỗi băm kiểm toán vẫn hợp lệ sau các thao tác EQA.
    let (st, chain) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "verify-chain lỗi: {chain}");
    assert_eq!(
        chain["data"]["status"], "VALID",
        "chuỗi băm phải VALID: {chain}"
    );
}

#[tokio::test]
async fn eqa_void_round_excluded_from_statistics() {
    let (app, state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();
    let (_program_id, round_id) = seed_round(&app, &admin, &suffix).await;

    let (st, res) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/results"),
        Some(&admin),
        Some(json!({
            "test_id": LAB_A_TEST_ID,
            "sample_code": "S1",
            "assessment_type": "QUANT",
            "peer_tier": "SAME_INSTRUMENT",
            "lab_value": 5.85,
            "peer_mean": 5.5,
            "peer_sd": 0.1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo kết quả lỗi: {res}");

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/void"),
        Some(&admin),
        Some(json!({ "reason": "Huy dot EQA do sai muc do luong mau" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "VOID đợt lỗi");

    // Thống kê & biểu đồ phải loại đợt VOID.
    let (st, stats) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/eqa/rounds/{round_id}/statistics"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "thống kê lỗi: {stats}");
    assert_eq!(
        stats["data"]["fail_count"], 0,
        "đợt VOID không được tính FAIL"
    );

    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/eqa/rounds/{round_id}/export/review-docx"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "đợt VOID phải chặn xuất phiếu");

    let (st, charts) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/eqa/rounds/{round_id}/charts"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "biểu đồ lỗi: {charts}");
    assert_eq!(charts["data"]["series"].as_array().unwrap().len(), 0);

    // Không được mở CAPA từ kết quả thuộc đợt VOID.
    let result_id: Uuid = sqlx::query_scalar(
        "SELECT id FROM public.eqa_results WHERE round_id=$1 AND tenant_id=(SELECT tenant_id FROM public.users WHERE employee_code='LABA-ADM') LIMIT 1",
    )
    .bind(Uuid::parse_str(&round_id).unwrap())
    .fetch_one(&state.db)
    .await
    .unwrap();
    let (st, blocked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/results/{result_id}/capa"),
        Some(&admin),
        Some(json!({ "reason": "Khong duoc mo CAPA tren dot EQA da VOID" })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CONFLICT,
        "đợt VOID không được mở CAPA: {blocked}"
    );
}

#[tokio::test]
async fn eqa_program_round_rbac_and_result_metric_patch_regressions() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let suffix = tag();
    let (program_id, round_id) = seed_round(&app, &admin, &suffix).await;

    // LAB_STAFF can enter/revise results, but cannot administer programs/rounds.
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/eqa/programs",
        Some(&staff),
        Some(json!({
            "provider_name": "VEQAS",
            "program_name": format!("Không được tạo {suffix}"),
            "plan_meta_json": {}
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/programs/{program_id}"),
        Some(&staff),
        Some(json!({ "program_name": "Không được sửa" })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/eqa/rounds",
        Some(&staff),
        Some(json!({
            "program_id": program_id,
            "round_code": format!("R-STAFF-{suffix}"),
            "due_date": "2026-12-31"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, created) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/results"),
        Some(&staff),
        Some(json!({
            "test_id": LAB_A_TEST_ID,
            "sample_code": format!("PATCH-{suffix}"),
            "assessment_type": "QUANT",
            "peer_tier": "SAME_INSTRUMENT",
            "lab_value": 5.85,
            "peer_mean": 5.5,
            "peer_sd": 0.1,
            "assigned_value": 5.5,
            "u_lab": 0.24,
            "u_ref": 0.18
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo kết quả: {created}");
    let result_id = created["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["data"]["verdict"], "FAIL");

    // PHASE_A_SUBMIT: revise inputs and verify every derived metric is recomputed.
    let (st, phase_a) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/results/{result_id}"),
        Some(&staff),
        Some(json!({
            "peer_mean": 5.85,
            "peer_sd": 0.1,
            "assigned_value": 5.85,
            "u_lab": 0.01,
            "u_ref": 0.01
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "patch phase A: {phase_a}");
    assert_eq!(phase_a["data"]["z_score"], 0.0);
    assert_eq!(phase_a["data"]["sdi"], 0.0);
    assert_eq!(phase_a["data"]["bias_pct"], 0.0);
    assert_eq!(phase_a["data"]["en_score"], 0.0);
    assert_eq!(phase_a["data"]["verdict"], "PASS");

    // Notes retain the same Zero-PII protection as result creation.
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/results/{result_id}"),
        Some(&staff),
        Some(json!({ "note": "PID|patient-identifier" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/phase-b"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // PHASE_B_EVAL remains writable by LAB_STAFF and recomputes the metrics again.
    let (st, phase_b) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/results/{result_id}"),
        Some(&staff),
        Some(json!({
            "peer_mean": 5.5,
            "peer_sd": 0.2,
            "assigned_value": 5.5,
            "u_lab": 0.24,
            "u_ref": 0.18
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "patch phase B: {phase_b}");
    assert!((phase_b["data"]["z_score"].as_f64().unwrap() - 1.75).abs() < 1e-12);
    assert!((phase_b["data"]["sdi"].as_f64().unwrap() - 1.75).abs() < 1e-12);
    assert!((phase_b["data"]["bias_pct"].as_f64().unwrap() - 6.363636363636364).abs() < 1e-12);
    assert!((phase_b["data"]["en_score"].as_f64().unwrap() - 1.1666666666666667).abs() < 1e-12);
    assert_eq!(phase_b["data"]["verdict"], "FAIL");
}

#[tokio::test]
async fn eqa_cross_lab_fixture_is_isolated() {
    let (app, _state) = test_env();
    let other_lab = login_token(&app, "LABB-ADM").await;
    let (st, list) = send_req(
        &app,
        Method::GET,
        "/api/v1/eqa/rounds",
        Some(&other_lab),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "Lab B đọc danh sách đợt lỗi: {list}");
    let items = list["data"].as_array().unwrap();
    for item in items {
        assert_ne!(
            item["program_name"].as_str(),
            Some("Chương trình EQA"),
            "Lab B không được thấy dữ liệu Lab A"
        );
    }
    // Chỉ tiêu của Lab B không thể dùng cho đợt của Lab A.
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();
    let (_p, round_id) = seed_round(&app, &admin, &suffix).await;
    let (st, idor) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/results"),
        Some(&admin),
        Some(json!({
            "test_id": LAB_B_TEST_ID,
            "sample_code": "S1",
            "assessment_type": "QUANT",
            "peer_tier": "SAME_INSTRUMENT",
            "lab_value": 5.85,
            "peer_mean": 5.5,
            "peer_sd": 0.1
        })),
    )
    .await;
    assert!(
        st == StatusCode::NOT_FOUND || st == StatusCode::UNPROCESSABLE_ENTITY,
        "FK chéo tenant phải bị chặn, nhận {st}: {idor}"
    );
}

#[tokio::test]
async fn eqa_evidence_slots_follow_round_lifecycle_and_tenant_boundary() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let viewer = login_token(&app, "LABA-VWR").await;
    let other_lab = login_token(&app, "LABB-ADM").await;
    let slots = [
        "NOTICE_GUIDANCE",
        "PHASE_A_SUBMISSION",
        "PHASE_B_PEER_REPORT",
        "REVIEW_FORM_CORRECTION_EVIDENCE",
    ];
    let (_program_id, round_id) = seed_round(&app, &admin, &tag()).await;
    for slot in slots {
        let (status, body) = presign_eqa_slot(&app, &admin, &round_id, slot).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "presign slot {slot} phase A lỗi: {body}"
        );
    }

    let (status, phase_b) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/phase-b"),
        Some(&admin),
        Some(json!({ "review_form_json": { "form_code": "XN.QTQL.016-BM.01" } })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "chuyển phase B lỗi: {phase_b}");
    for slot in slots {
        let (status, body) = presign_eqa_slot(&app, &admin, &round_id, slot).await;
        assert_eq!(
            status,
            StatusCode::OK,
            "presign slot {slot} phase B lỗi: {body}"
        );
    }

    let (status, locked) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/lock"),
        Some(&admin),
        Some(json!({ "approval_note": "Đã phê duyệt" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "khóa đợt lỗi: {locked}");
    for slot in slots {
        let (status, _) = presign_eqa_slot(&app, &admin, &round_id, slot).await;
        assert_eq!(status, StatusCode::CONFLICT, "LOCKED phải chặn slot {slot}");
    }

    let (_void_program, void_round_id) = seed_round(&app, &admin, &tag()).await;
    let (status, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{void_round_id}/void"),
        Some(&admin),
        Some(json!({ "reason": "Hủy đợt kiểm thử" })),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = presign_eqa_slot(&app, &admin, &void_round_id, slots[0]).await;
    assert_eq!(status, StatusCode::CONFLICT, "VOID phải chặn evidence");

    let (status, _) = presign_eqa_slot(&app, &viewer, &round_id, slots[0]).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "VIEWER phải bị chặn presign");
    let (status, _) = presign_eqa_slot(&app, &staff, &round_id, slots[0]).await;
    assert_eq!(
        status,
        StatusCode::CONFLICT,
        "LAB_STAFF không thể tải vào đợt LOCKED"
    );
    let (status, _) = presign_eqa_slot(&app, &other_lab, &round_id, slots[0]).await;
    assert_eq!(status, StatusCode::NOT_FOUND, "cross-tenant phải trả 404");
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc = 0xFFFF_FFFFu32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = (crc >> 1) ^ (0xEDB8_8320 & 0u32.wrapping_sub(crc & 1));
        }
    }
    !crc
}

fn verify_docx_zip(bytes: &[u8]) -> std::collections::HashMap<String, String> {
    assert!(bytes.len() >= 22, "tệp DOCX quá ngắn");
    let eocd_off = bytes.len() - 22;
    assert_eq!(&bytes[eocd_off..eocd_off + 4], b"PK\x05\x06", "thiếu EOCD");
    let count = u16::from_le_bytes([bytes[eocd_off + 10], bytes[eocd_off + 11]]) as usize;
    let cd_size = u32::from_le_bytes([
        bytes[eocd_off + 12],
        bytes[eocd_off + 13],
        bytes[eocd_off + 14],
        bytes[eocd_off + 15],
    ]) as usize;
    let cd_off = u32::from_le_bytes([
        bytes[eocd_off + 16],
        bytes[eocd_off + 17],
        bytes[eocd_off + 18],
        bytes[eocd_off + 19],
    ]) as usize;
    assert_eq!(
        cd_off + cd_size,
        eocd_off,
        "Central Directory size/offset sai"
    );

    let mut pos = cd_off;
    let mut entries = std::collections::HashMap::new();
    for _ in 0..count {
        assert_eq!(
            &bytes[pos..pos + 4],
            b"PK\x01\x02",
            "Central Directory header hỏng tại {pos}"
        );
        let method = u16::from_le_bytes([bytes[pos + 10], bytes[pos + 11]]);
        let dos_date = u16::from_le_bytes([bytes[pos + 14], bytes[pos + 15]]);
        let crc = u32::from_le_bytes([
            bytes[pos + 16],
            bytes[pos + 17],
            bytes[pos + 18],
            bytes[pos + 19],
        ]);
        let comp = u32::from_le_bytes([
            bytes[pos + 20],
            bytes[pos + 21],
            bytes[pos + 22],
            bytes[pos + 23],
        ]) as usize;
        let uncomp = u32::from_le_bytes([
            bytes[pos + 24],
            bytes[pos + 25],
            bytes[pos + 26],
            bytes[pos + 27],
        ]) as usize;
        let name_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 30], bytes[pos + 31]]) as usize;
        let comment_len = u16::from_le_bytes([bytes[pos + 32], bytes[pos + 33]]) as usize;
        let lfh_off = u32::from_le_bytes([
            bytes[pos + 42],
            bytes[pos + 43],
            bytes[pos + 44],
            bytes[pos + 45],
        ]) as usize;
        assert_eq!(method, 0);
        assert_ne!(dos_date, 0);
        assert_eq!(comp, uncomp);
        let name = std::str::from_utf8(&bytes[pos + 46..pos + 46 + name_len])
            .expect("tên file UTF-8")
            .to_owned();
        pos += 46 + name_len + extra_len + comment_len;

        assert_eq!(&bytes[lfh_off..lfh_off + 4], b"PK\x03\x04");
        let lfh_name_len = u16::from_le_bytes([bytes[lfh_off + 26], bytes[lfh_off + 27]]) as usize;
        let lfh_extra_len = u16::from_le_bytes([bytes[lfh_off + 28], bytes[lfh_off + 29]]) as usize;
        assert_eq!(lfh_name_len, name_len);
        let data_start = lfh_off + 30 + lfh_name_len + lfh_extra_len;
        let data = &bytes[data_start..data_start + comp];
        assert_eq!(crc32_ieee(data), crc, "CRC-32 sai cho {name}");
        let xml = std::str::from_utf8(data).expect("XML UTF-8").to_owned();
        entries.insert(name, xml);
    }
    assert_eq!(pos, eocd_off);
    entries
}

async fn send_binary(
    app: &Router,
    uri: &str,
    bearer: &str,
) -> (StatusCode, Option<String>, Vec<u8>) {
    let req = Request::builder()
        .method(Method::GET)
        .uri(uri)
        .header(header::AUTHORIZATION, format!("Bearer {bearer}"))
        .body(Body::empty())
        .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let ct = res
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = axum::body::to_bytes(res.into_body(), 4 * 1024 * 1024)
        .await
        .unwrap()
        .to_vec();
    (status, ct, bytes)
}

#[tokio::test]
async fn eqa_docx_exports_produce_valid_zip_and_ooxml() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();
    let (_program_id, round_id) = seed_round(&app, &admin, &suffix).await;

    let (st, ct, plan_bytes) =
        send_binary(&app, "/api/v1/eqa/plans/2026/export/docx", &admin).await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        ct.as_deref(),
        Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document")
    );
    let plan_entries = verify_docx_zip(&plan_bytes);
    let plan_doc = plan_entries
        .get("word/document.xml")
        .expect("plan document.xml");
    assert!(plan_doc.contains("KẾ HOẠCH Thực hiện ngoại kiểm 2026"));
    assert!(
        plan_doc.find("<w:footerReference").unwrap() < plan_doc.find("<w:pgSz").unwrap(),
        "sectPr phải đặt footerReference trước pgSz"
    );

    let (st, ct, review_bytes) = send_binary(
        &app,
        &format!("/api/v1/eqa/rounds/{round_id}/export/review-docx"),
        &admin,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        ct.as_deref(),
        Some("application/vnd.openxmlformats-officedocument.wordprocessingml.document")
    );
    let review_entries = verify_docx_zip(&review_bytes);
    let review_doc = review_entries
        .get("word/document.xml")
        .expect("review document.xml");
    assert!(review_doc.contains("XN.QTQL.016-BM.01"));
    assert!(
        review_doc.find("<w:footerReference").unwrap() < review_doc.find("<w:pgSz").unwrap(),
        "sectPr phải đặt footerReference trước pgSz"
    );
}

#[tokio::test]
async fn eqa_round_assignee_rbac_multi_program_and_docx() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let tk = login_token(&app, "LABA-TK").await;
    let qa = login_token(&app, "LABA-QA").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let viewer = login_token(&app, "LABA-VWR").await;
    let lab_b_admin = login_token(&app, "LABB-ADM").await;

    // 1) GET /api/v1/eqa/assignees trả nhân sự hoạt động cùng Lab, loại VIEWER và Lab B.
    let (st, assignees_body) = send_req(
        &app,
        Method::GET,
        "/api/v1/eqa/assignees",
        Some(&staff),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "assignees lỗi: {assignees_body}");
    let assignees = assignees_body["data"].as_array().expect("assignees array");
    let ktv_id = assignees
        .iter()
        .find(|item| item["employee_code"].as_str() == Some("LABA-KTV"))
        .expect("phải có LABA-KTV")["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let qa_id = assignees
        .iter()
        .find(|item| item["employee_code"].as_str() == Some("LABA-QA"))
        .expect("phải có LABA-QA")["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        assignees
            .iter()
            .all(|item| item["role"].as_str() != Some("VIEWER"))
    );
    assert!(assignees.iter().all(|item| {
        !item["employee_code"]
            .as_str()
            .unwrap_or_default()
            .starts_with("LABB-")
    }));

    let (_, viewer_me) = send_req(&app, Method::GET, "/api/v1/me", Some(&viewer), None).await;
    let viewer_id = viewer_me["data"]["user"]["id"].as_str().unwrap().to_owned();
    let (_, lab_b_me) = send_req(&app, Method::GET, "/api/v1/me", Some(&lab_b_admin), None).await;
    let lab_b_user_id = lab_b_me["data"]["user"]["id"].as_str().unwrap().to_owned();

    // 2) Tạo 2 chương trình khác nhau và gán cùng 1 KTV (LABA-KTV) chạy cả 2 chương trình trong cùng 1 đợt.
    let suffix = tag();
    let shared_round_code = format!("D01-{suffix}");
    let mut program_ids = Vec::new();
    for (idx, dept) in [("BIO", "Hóa sinh"), ("HEM", "Huyết học")] {
        let (st_p, prog) = send_req(
            &app,
            Method::POST,
            "/api/v1/eqa/programs",
            Some(&tk),
            Some(json!({
                "provider_name": "VEQAS",
                "program_name": format!("EQA {dept} {suffix}"),
                "department": dept,
                "stat_method": "ISO_13528",
                "program_code": format!("{idx}-{suffix}"),
                "cycle_year": 2026,
                "plan_meta_json": {}
            })),
        )
        .await;
        assert_eq!(st_p, StatusCode::CREATED, "tạo program lỗi: {prog}");
        program_ids.push(prog["data"]["id"].as_str().unwrap().to_owned());
    }

    // Đợt 1 (chương trình 1): TRUONG_KHOA tạo và gán ngay LABA-KTV.
    let (st_r1, r1) = send_req(
        &app,
        Method::POST,
        "/api/v1/eqa/rounds",
        Some(&tk),
        Some(json!({
            "program_id": program_ids[0],
            "round_code": shared_round_code,
            "due_date": "2026-12-30",
            "received_date": "2026-12-01",
            "analyzed_date": "2026-12-05",
            "report_received_date": "2026-12-10",
            "assigned_to": ktv_id
        })),
    )
    .await;
    assert_eq!(st_r1, StatusCode::CREATED, "tạo đợt 1 lỗi: {r1}");
    let round1_id = r1["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(r1["data"]["assigned_to"].as_str(), Some(ktv_id.as_str()));
    assert_eq!(r1["data"]["assigned_to_code"].as_str(), Some("LABA-KTV"));
    assert!(r1["data"]["assigned_by"].as_str().is_some());
    assert!(r1["data"]["assigned_at"].as_str().is_some());

    // Đợt 2 (chương trình 2, cùng mã đợt): QA tạo chưa phân công rồi PATCH .../assignee sang cùng LABA-KTV.
    let (st_r2, r2) = send_req(
        &app,
        Method::POST,
        "/api/v1/eqa/rounds",
        Some(&qa),
        Some(json!({
            "program_id": program_ids[1],
            "round_code": shared_round_code,
            "due_date": "2026-12-30",
            "received_date": "2026-12-01",
            "analyzed_date": "2026-12-05",
            "report_received_date": "2026-12-10"
        })),
    )
    .await;
    assert_eq!(st_r2, StatusCode::CREATED, "tạo đợt 2 lỗi: {r2}");
    let round2_id = r2["data"]["id"].as_str().unwrap().to_owned();
    assert!(r2["data"]["assigned_to"].is_null());

    let (st_un, unassigned_list) = send_req(
        &app,
        Method::GET,
        &format!(
            "/api/v1/eqa/rounds?program_id={}&unassigned=true",
            program_ids[1]
        ),
        Some(&qa),
        None,
    )
    .await;
    assert_eq!(st_un, StatusCode::OK);
    assert!(
        unassigned_list["data"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"].as_str() == Some(round2_id.as_str()))
    );

    let (st_patch2, r2_assigned) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/rounds/{round2_id}/assignee"),
        Some(&qa),
        Some(json!({ "assigned_to": ktv_id })),
    )
    .await;
    assert_eq!(
        st_patch2,
        StatusCode::OK,
        "PATCH assignee đợt 2 lỗi: {r2_assigned}"
    );
    assert_eq!(
        r2_assigned["data"]["assigned_to"].as_str(),
        Some(ktv_id.as_str())
    );

    // Lọc assigned_to=<ktv_id> trả đủ cả 2 đợt thuộc 2 chương trình khác nhau.
    let (st_list, ktv_rounds) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/eqa/rounds?assigned_to={ktv_id}"),
        Some(&staff),
        None,
    )
    .await;
    assert_eq!(st_list, StatusCode::OK);
    let ids: Vec<&str> = ktv_rounds["data"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|r| r["id"].as_str())
        .collect();
    assert!(ids.contains(&round1_id.as_str()));
    assert!(ids.contains(&round2_id.as_str()));

    // 3) RBAC & bảo mật: LAB_STAFF & VIEWER bị chặn 403; gán VIEWER bị 422; gán user Lab B bị 404.
    for tok in [&staff, &viewer] {
        let (st_forb, _) = send_req(
            &app,
            Method::PATCH,
            &format!("/api/v1/eqa/rounds/{round1_id}/assignee"),
            Some(tok),
            Some(json!({ "assigned_to": qa_id })),
        )
        .await;
        assert_eq!(st_forb, StatusCode::FORBIDDEN);
    }
    let (st_vwr, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/rounds/{round1_id}/assignee"),
        Some(&admin),
        Some(json!({ "assigned_to": viewer_id })),
    )
    .await;
    assert_eq!(st_vwr, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_cross, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/rounds/{round1_id}/assignee"),
        Some(&admin),
        Some(json!({ "assigned_to": lab_b_user_id })),
    )
    .await;
    assert_eq!(st_cross, StatusCode::NOT_FOUND);

    // Chặn payload thiếu trường assigned_to (422) để không vô tình gỡ phân công.
    let (st_empty, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/rounds/{round1_id}/assignee"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st_empty, StatusCode::UNPROCESSABLE_ENTITY);

    // 4) Xuất phiếu xem xét .docx hợp lệ ZIP/OOXML và hiển thị tên người thực hiện.
    let (st_docx, _, review_bytes) = send_binary(
        &app,
        &format!("/api/v1/eqa/rounds/{round1_id}/export/review-docx"),
        &viewer,
    )
    .await;
    assert_eq!(st_docx, StatusCode::OK);
    let entries = verify_docx_zip(&review_bytes);
    let doc_xml = entries.get("word/document.xml").unwrap();
    assert!(
        doc_xml.contains("Người thực hiện:") && doc_xml.contains("LABA-KTV"),
        "review-docx phải chứa tên và mã người thực hiện LABA-KTV"
    );

    // 5) Gỡ phân công bằng null xóa sạch assigned_to, assigned_by, assigned_at.
    let (st_clear, cleared) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/rounds/{round2_id}/assignee"),
        Some(&admin),
        Some(json!({ "assigned_to": null })),
    )
    .await;
    assert_eq!(st_clear, StatusCode::OK);
    assert!(cleared["data"]["assigned_to"].is_null());
    assert!(cleared["data"]["assigned_by"].is_null());
    assert!(cleared["data"]["assigned_at"].is_null());

    // 6) Đợt LOCKED và VOID chặn đổi người thực hiện với 409 RECORD_LOCKED.
    let (st_pb, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round1_id}/phase-b"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st_pb, StatusCode::OK);
    let (st_lk, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round1_id}/lock"),
        Some(&admin),
        Some(json!({ "approval_note": "Khóa kiểm thử đổi phân công" })),
    )
    .await;
    assert_eq!(st_lk, StatusCode::OK);
    let (st_locked_assign, locked_body) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/rounds/{round1_id}/assignee"),
        Some(&admin),
        Some(json!({ "assigned_to": qa_id })),
    )
    .await;
    assert_eq!(st_locked_assign, StatusCode::CONFLICT);
    assert_eq!(locked_body["code"].as_str(), Some("RECORD_LOCKED"));

    let (st_void, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round2_id}/void"),
        Some(&admin),
        Some(json!({ "reason": "Hủy đợt kiểm thử phân công" })),
    )
    .await;
    assert_eq!(st_void, StatusCode::OK);
    let (st_void_assign, void_body) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/eqa/rounds/{round2_id}/assignee"),
        Some(&admin),
        Some(json!({ "assigned_to": qa_id })),
    )
    .await;
    assert_eq!(st_void_assign, StatusCode::CONFLICT);
    assert_eq!(void_body["code"].as_str(), Some("RECORD_LOCKED"));

    // 7) Audit Hash Chain hợp lệ sau toàn bộ thao tác phân công.
    let (st_v, verify) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st_v, StatusCode::OK);
    assert_eq!(verify["data"]["status"].as_str(), Some("VALID"));
}
