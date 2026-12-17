//! Tiện ích dùng chung cho bộ kiểm thử tích hợp `MOD-002` (`/api/v1/validation/*`).

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::{AppState, Config, build_router};

pub const SEED_PASSWORD: &str = "VietqoraDemo#2026";
pub const LAB_A_TENANT_ID: &str = "11111111-0000-4000-8000-000000000001";
pub const LAB_A_EQUIPMENT_ID: &str = "11111111-0000-4000-8000-000000000101";
pub const LAB_A_TEST_ID: &str = "11111111-0000-4000-8000-000000000102";
pub const LAB_A_QC_LOT_ID: &str = "11111111-0000-4000-8000-000000000103";

pub fn test_env() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("cấu hình .env cục bộ phải đầy đủ");
    let state = AppState::from_config(&cfg).expect("khởi tạo AppState");
    let app = build_router(state.clone(), &cfg.cors_allowed_origins);
    (app, state)
}

pub async fn send_req(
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

pub async fn login_token(app: &Router, identifier: &str) -> String {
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

pub fn tag() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_ascii_uppercase()
}

/// Tạo mặt hàng + lô kho FEFO ở trạng thái `PENDING_ACCEPTANCE` để kiểm thử liên thông MOD-002.
pub async fn create_pending_lot(app: &Router, admin_token: &str, suffix: &str) -> String {
    let (st, item) = send_req(
        app,
        Method::POST,
        "/api/v1/inventory/items",
        Some(admin_token),
        Some(json!({
            "sku_code": format!("VAL-SKU-{suffix}"),
            "name": format!("Hóa chất thử XNGTSD {suffix}"),
            "category": "REAGENT",
            "unit": "Hộp",
            "warehouse_group": "HOA_CHAT_XN"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo item kho lỗi: {item}");
    let item_id = item["data"]["id"].as_str().unwrap().to_owned();

    let (st, lot) = send_req(
        app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(admin_token),
        Some(json!({
            "item_id": item_id,
            "lot_number": format!("VAL-LOT-{suffix}"),
            "expiry_date": "2028-12-31",
            "initial_qty": 10,
            "qc_status": "PENDING_ACCEPTANCE"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo lô kho lỗi: {lot}");
    assert_eq!(lot["data"]["qc_status"], "PENDING_ACCEPTANCE");
    lot["data"]["id"].as_str().unwrap().to_owned()
}

pub async fn create_dossier(app: &Router, token: &str, payload: Value) -> Value {
    let (st, body) = send_req(
        app,
        Method::POST,
        "/api/v1/validation/dossiers",
        Some(token),
        Some(payload),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo hồ sơ XNGTSD lỗi: {body}");
    body["data"].clone()
}

pub fn ep26_pass_payload() -> Value {
    json!({
        "mode": "ABSOLUTE",
        "cd": 4.0,
        "rl": 2.6,
        "x_current": [98.0, 100.0, 102.0, 99.0, 101.0, 100.0],
        "y_candidate": [98.4, 100.5, 102.3, 99.2, 101.4, 100.3],
        "prior_lot_drifts": [0.2],
        "designed_n": 6
    })
}

pub fn ep26_fail_payload() -> Value {
    json!({
        "mode": "ABSOLUTE",
        "cd": 4.0,
        "rl": 2.0,
        "x_current": [100.0, 100.0, 100.0, 100.0, 100.0, 100.0],
        "y_candidate": [105.0, 105.5, 104.8, 105.2, 105.1, 104.9],
        "prior_lot_drifts": [],
        "designed_n": 6
    })
}

pub async fn presign_mod002(
    app: &Router,
    token: &str,
    dossier_id: &str,
    slot: &str,
) -> (StatusCode, Value) {
    send_req(
        app,
        Method::POST,
        "/api/v1/files/presign",
        Some(token),
        Some(json!({
            "owner_module": "MOD-002",
            "owner_id": dossier_id,
            "slot_code": slot,
            "file_name": format!("val-{slot}-{}.pdf", tag()),
            "mime_type": "application/pdf",
            "file_size_bytes": 4,
            "sha256": "0000000000000000000000000000000000000000000000000000000000000000"
        })),
    )
    .await
}
