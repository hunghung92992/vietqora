//! Kiểm thử tích hợp Bước 2.1 — Phân hệ `MOD-014` (`/equipment-inventory`):
//! - Cụm Thiết bị 4 nhóm, quy tắc 1 dụng cụ đo = 1 dòng, kiểm định kết nối LIS (`TCP_IP`/`SERIAL`/`FILE`/`NONE`),
//!   Nhật ký Bảo trì / Hiệu chuẩn / Downtime, cách ly đa Lab (Lab A <-> Lab B).
//! - Cụm Kho FEFO 2429-BYT: danh mục vật tư, nhập lô `PENDING_ACCEPTANCE`, chặn xuất lô chưa nghiệm thu /
//!   hết hạn / cách ly / xuất âm, duyệt `ACCEPTED`, gợi ý thứ tự FEFO, mở nắp `OPEN_VIAL` tự tính hạn mở nắp,
//!   đẩy lô IQC sang `qc_lots`.
//! - Khóa Tài chính 2 lớp (`VIEW_INVENTORY_FINANCIAL`): lược bỏ hoàn toàn trường tiền khỏi JSON đối với
//!   `LAB_STAFF` / `VIEWER` và chặn `403` khi cố ghi đơn giá / chi phí trái phép.
//! - Khóa `VIEWER` 2 lớp (`403` mọi thao tác ghi) & xác minh chuỗi băm `audit_logs` đạt `VALID`.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{Duration, Utc};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::{AppState, Config, build_router};

const SEED_PASSWORD: &str = "VietqoraDemo#2026";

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
async fn qtql017_procurement_tenant_roles_and_financial_guard() {
    let (app, _) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let viewer = login_token(&app, "LABA-VWR").await;
    let other_lab = login_token(&app, "LABB-ADM").await;
    let tag = rand_tag();
    let suppliers = "/api/v1/inventory/procurement/suppliers";
    let estimates = "/api/v1/inventory/procurement/records/estimate";
    let (status, supplier) = send_req(
        &app,
        Method::POST,
        suppliers,
        Some(&admin),
        Some(json!({
            "name": format!("NCC {tag}"), "address": "", "phone": "", "supplied_categories": "VTTH",
            "support_engineer_name": "", "support_engineer_phone": "", "is_active": true,
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{supplier}");
    let supplier_id = &supplier["data"]["id"];
    let (status, item) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/items",
        Some(&admin),
        Some(json!({
            "sku_code": format!("MS-{tag}"), "name": "Vật tư thử mua sắm",
            "category": "CONSUMABLE", "unit": "Hộp", "warehouse_group": "VTTH",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{item}");
    let item_id = item["data"]["id"].as_str().unwrap();
    let item_path = format!("/api/v1/inventory/procurement/catalog/{item_id}");
    let bid = json!({
        "updated_at": item["data"]["updated_at"],
        "trade_name": "Hộp thử", "bid_decision": "QĐ thử", "lead_time_months": 1.5,
        "avg_monthly_usage": 20, "supplier_id": supplier_id, "warehouse_group": "VTTH",
    });
    let (status, result) = send_req(
        &app,
        Method::PUT,
        &item_path,
        Some(&admin),
        Some(bid.clone()),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{result}");
    let (status, _) = send_req(&app, Method::PUT, &item_path, Some(&admin), Some(bid)).await;
    assert_eq!(status, StatusCode::CONFLICT);
    let body = json!({
        "code": format!("DT-{tag}"), "record_date": "2026-12-06", "payload": {
            "plan_type": "MONTHLY", "period_month": 12, "period_year": 2026, "reason": "",
            "lines": [{ "item_id": item_id, "monthly_needed": 25, "qty": 55, "unit_price": 31712.5 }],
        },
    });
    for actor in [&viewer, &staff] {
        let (status, _) = send_req(
            &app,
            Method::POST,
            estimates,
            Some(actor),
            Some(body.clone()),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, created) = send_req(&app, Method::POST, estimates, Some(&admin), Some(body)).await;
    assert_eq!(status, StatusCode::OK, "{created}");
    let line = &created["data"]["payload"]["lines"][0];
    assert_eq!(line["minimum_stock"], 30.0);
    assert_eq!(line["suggested_qty"], 55.0);
    assert_eq!(line["total_amount"], "1744187.50");
    let (status, other_item) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/items",
        Some(&admin),
        Some(json!({
            "sku_code": format!("LEGACY-{tag}"), "name": "Hóa chất hồ sơ cũ",
            "category": "REAGENT", "unit": "Hộp",
        })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{other_item}");
    let (status, updated) = send_req(&app, Method::POST, estimates, Some(&admin), Some(json!({
        "id": created["data"]["id"], "version": created["data"]["version"],
        "code": format!("DT-{tag}"), "record_date": "2026-12-06", "payload": {
            "plan_type": "MONTHLY", "period_month": 12, "period_year": 2026, "reason": "",
            "lines": [{ "item_id": item_id, "monthly_needed": 0.5, "qty": 0.5, "unit_price": 1.15 },
                      { "item_id": other_item["data"]["id"], "monthly_needed": 1, "qty": 1 }],
        },
    }))).await;
    assert_eq!(status, StatusCode::OK, "{updated}");
    assert_eq!(
        updated["data"]["payload"]["lines"][0]["total_amount"],
        "0.58"
    );
    assert_eq!(
        updated["data"]["payload"]["lines"][1]["warehouse_group"],
        "HOA_CHAT_XN"
    );
    assert!(updated["data"]["payload"]["total_amount"].is_null());
    let (status, list) = send_req(&app, Method::GET, estimates, Some(&viewer), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        list["data"]["records"]
            .as_array()
            .unwrap()
            .iter()
            .any(|r| r["id"] == created["data"]["id"])
    );
    assert_no_financial_keys(&list, "bảng dự trù chỉ xem");
    let (status, _) = send_req(&app, Method::GET, suppliers, Some(&staff), None).await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let (status, list) = send_req(&app, Method::GET, suppliers, Some(&other_lab), None).await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        list["data"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| &r["id"] != supplier_id)
    );
}

fn assert_no_financial_keys(val: &Value, context: &str) {
    const FORBIDDEN_KEYS: [&str; 7] = [
        "unit_price",
        "total_amount",
        "line_total_value",
        "unit_price_snapshot",
        "tx_total_value",
        "total_stock_value",
        "cost_amount",
    ];
    match val {
        Value::Object(map) => {
            for k in FORBIDDEN_KEYS {
                assert!(
                    !map.contains_key(k),
                    "Rò rỉ khóa tài chính `{k}` trong {context}: {val}"
                );
            }
            for v in map.values() {
                assert_no_financial_keys(v, context);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                assert_no_financial_keys(item, context);
            }
        }
        _ => {}
    }
}

#[tokio::test]
async fn qtql020_warehouse_records_stock_and_financial_permissions() {
    let (app, _) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let viewer = login_token(&app, "LABA-VWR").await;
    let other_lab = login_token(&app, "LABB-ADM").await;
    let tag = rand_tag();
    let today = (Utc::now() + Duration::hours(7)).date_naive();
    let expiry = today + Duration::days(120);

    let (status, item) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/items",
        Some(&admin),
        Some(
            json!({ "sku_code": format!("WH-{tag}"), "name": "Vật tư thử kho",
            "category": "REAGENT", "unit": "Hộp", "warehouse_group": "HOA_CHAT_XN",
            "default_open_vial_days": 30 }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{item}");
    let item_id = item["data"]["id"].as_str().unwrap();
    let (status, lot) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&admin),
        Some(
            json!({ "item_id": item_id, "lot_number": format!("LOT-{tag}"),
            "expiry_date": expiry, "initial_qty": 10, "unit_price": 73210,
            "qc_status": "ACCEPTED" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{lot}");
    let lot_id = lot["data"]["id"].as_str().unwrap();
    let (status, equipment) = send_req(&app, Method::POST, "/api/v1/equipment", Some(&admin),
        Some(json!({ "code": format!("WH-QC-{tag}"), "name": "Máy thử kho", "group_type": "MAIN_ANALYZER",
            "protocol": "NONE" }))).await;
    assert_eq!(status, StatusCode::CREATED, "{equipment}");
    let (status, new_lot) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&admin),
        Some(
            json!({ "item_id": item_id, "lot_number": format!("QC-{tag}"), "expiry_date": expiry,
            "initial_qty": 0 }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{new_lot}");
    let measurements: Vec<_> = [80, 100, 120]
        .into_iter()
        .map(|value| {
            json!({
                "parameter_name": "Kiểm thử", "unit": "U/L", "old_lot_result": value,
                "new_lot_result": value, "tea_pct": 40
            })
        })
        .collect();
    let (status, comparison) = send_req(&app, Method::POST, "/api/v1/inventory/workflow/comparison", Some(&staff),
        Some(json!({ "record_date": today, "payload": { "new_lot_id": new_lot["data"]["id"], "old_lot_id": lot_id,
            "equipment_id": equipment["data"]["id"], "evaluator_name": "Người kiểm thử", "measurements": measurements } }))).await;
    assert_eq!(status, StatusCode::CREATED, "{comparison}");
    assert_eq!(comparison["data"]["payload"]["passed"], false);
    assert_eq!(
        comparison["data"]["payload"]["measurements"][0]["cv_lot_pct"],
        20.0
    );
    let (status, export) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&staff),
        Some(
            json!({ "lot_id": lot_id, "tx_type": "EXPORT", "qty_delta": -2,
            "reason": "Xuất ca kiểm thử" }),
        ),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{export}");
    assert_no_financial_keys(&export, "staff export");
    let (status, opened) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&staff),
        Some(json!({ "lot_id": lot_id, "tx_type": "OPEN_VIAL", "qty_delta": 0 })),
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{opened}");

    let workflows = [
        (
            "receipt",
            json!({ "request_code": format!("PL-{tag}"), "pharmacy_issue_code": "PX-01",
            "inspector_name": "Người kiểm tra", "deliverer_name": "Người giao", "overall_passed": true,
            "lines": [{ "item_id": item_id, "qty_requested": 5, "qty_issued": 5, "lot_number": format!("LOT-{tag}"),
                "expiry_date": expiry, "transport_temp_status": "AMBIENT", "integrity_passed": true, "expiry_passed": true }] }),
        ),
        (
            "preparation",
            json!({ "item_id": item_id, "reagent_name": "", "formula_guide": "Hướng dẫn kiểm thử",
            "volume_or_qty": "1 hộp", "prepared_by": "Người pha", "checked_by": "Người kiểm tra" }),
        ),
        (
            "incident",
            json!({ "time": "10:30:00", "incident_type": "BROKEN",
            "council": [{ "name": "Thành viên", "position": "Kỹ thuật viên" }],
            "resolution": "Ghi giảm kiểm thử", "lines": [{ "lot_id": lot_id, "qty": 1 }] }),
        ),
        (
            "return",
            json!({ "reason": "DAMAGED", "lines": [{ "lot_id": lot_id, "qty": 2 }] }),
        ),
    ];
    for (kind, payload) in workflows {
        let uri = format!("/api/v1/inventory/workflow/{kind}");
        let body = json!({ "record_date": today, "payload": payload });
        let (status, _) =
            send_req(&app, Method::POST, &uri, Some(&viewer), Some(body.clone())).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, record) = send_req(&app, Method::POST, &uri, Some(&staff), Some(body)).await;
        assert_eq!(status, StatusCode::CREATED, "{kind}: {record}");
        assert_no_financial_keys(&record, kind);
        let id = &record["data"]["id"];
        for token in [&admin, &staff, &viewer, &other_lab] {
            let (status, records) = send_req(&app, Method::GET, &uri, Some(token), None).await;
            assert_eq!(status, StatusCode::OK, "{records}");
            let found = records["data"]
                .as_array()
                .unwrap()
                .iter()
                .find(|row| row["id"] == *id);
            if token == &other_lab {
                assert!(found.is_none(), "Hồ sơ kho vượt phạm vi tenant");
            } else if token == &admin && matches!(kind, "incident" | "return") {
                assert_eq!(found.unwrap()["payload"]["lines"][0]["unit_price"], 73210.0);
            } else {
                assert_no_financial_keys(found.unwrap(), kind);
            }
        }
        if kind == "incident" {
            let approve = format!(
                "/api/v1/inventory/workflow/records/{}/approve",
                id.as_str().unwrap()
            );
            let body = json!({ "reduce_stock": true });
            let (status, _) = send_req(
                &app,
                Method::POST,
                &approve,
                Some(&staff),
                Some(body.clone()),
            )
            .await;
            assert_eq!(status, StatusCode::FORBIDDEN);
            for _ in 0..2 {
                let (status, updated) = send_req(
                    &app,
                    Method::POST,
                    &approve,
                    Some(&admin),
                    Some(body.clone()),
                )
                .await;
                assert_eq!(status, StatusCode::OK, "{updated}");
                assert_eq!(updated["data"]["payload"]["stock_reduced"], true);
            }
        }
    }
    let report = format!(
        "/api/v1/inventory/monthly-report?year={}&month={}",
        today.format("%Y"),
        today.format("%m")
    );
    let ledger = format!("/api/v1/inventory/warehouse-ledger?item_id={item_id}");
    for token in [&admin, &staff, &viewer] {
        let (status, monthly) = send_req(&app, Method::GET, &report, Some(token), None).await;
        assert_eq!(status, StatusCode::OK, "{monthly}");
        let row = monthly["data"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["item_id"] == item_id)
            .unwrap();
        for (key, qty) in [
            ("received", 10.0),
            ("used", 2.0),
            ("discarded", 1.0),
            ("closing", 7.0),
        ] {
            assert_eq!(row[key].as_f64(), Some(qty), "{row}");
        }
        let (status, entries) = send_req(&app, Method::GET, &ledger, Some(token), None).await;
        assert_eq!(status, StatusCode::OK, "{entries}");
        let entries_data = entries["data"].as_array().unwrap();
        let shipment = entries_data
            .iter()
            .find(|row| row["tx_type"] == "EXPORT")
            .unwrap();
        let opening = entries_data
            .iter()
            .find(|row| row["tx_type"] == "OPEN_VIAL")
            .unwrap();
        assert_eq!(shipment["opened_at_transaction"], false);
        assert_eq!(opening["opened_at_transaction"], true);
        assert_eq!(
            entries["data"].as_array().unwrap().last().unwrap()["item_balance"].as_f64(),
            Some(7.0)
        );
        if token == &admin {
            assert_eq!(row["total_amount"].as_f64(), Some(146420.0));
        } else {
            assert_no_financial_keys(&monthly, "monthly report");
            assert_no_financial_keys(&entries, "warehouse ledger");
        }
    }
}

// =============================================================================
// 1. Thiết bị 4 nhóm, Nhật ký BT/HC/Downtime, Quy tắc 1 dụng cụ = 1 dòng & Cách ly đa Lab
// =============================================================================

#[tokio::test]
async fn equipment_crud_maintenance_and_tenant_isolation() {
    let (app, _state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let ktv_a = login_token(&app, "LABA-KTV").await;
    let adm_b = login_token(&app, "LABB-ADM").await;
    let tag = rand_tag();

    // 1.1 MEASURING_TOOL thiếu serial_number bị chặn 422 (1 dụng cụ đo = 1 dòng định danh)
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/equipment",
        Some(&adm_a),
        Some(json!({
            "code": format!("PIP-{tag}"),
            "name": "Micropipette 100uL",
            "group_type": "MEASURING_TOOL",
            "model": "Eppendorf Research Plus"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 1.2 TCP_IP nhưng protocol = NONE bị chặn 422
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/equipment",
        Some(&adm_a),
        Some(json!({
            "code": format!("BADTCP-{tag}"),
            "name": "Máy cấu hình lỗi",
            "group_type": "MAIN_ANALYZER",
            "model": "Cobas Pro",
            "protocol": "NONE",
            "connection_config": { "type": "TCP_IP", "ip": "192.168.10.20", "port": 5000 }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 1.3 Tạo MAIN_ANALYZER hợp lệ với cấu hình TCP_IP + ASTM_1394
    let eq_code = format!("AU680-{tag}");
    let (st, created) = send_req(
        &app,
        Method::POST,
        "/api/v1/equipment",
        Some(&adm_a),
        Some(json!({
            "code": eq_code,
            "name": "Máy sinh hóa Beckman AU680",
            "department": "BIOCHEMISTRY",
            "group_type": "MAIN_ANALYZER",
            "model": "AU680",
            "serial_number": format!("SN-{tag}"),
            "protocol": "ASTM_1394",
            "connection_config": { "type": "TCP_IP", "ip": "10.20.1.50", "port": 5100 },
            "maintenance_interval_days": 90,
            "next_calibration_date": (Utc::now().date_naive() + Duration::days(15)).to_string()
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo thiết bị thất bại: {created}");
    let eq_id = created["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["data"]["calibration_status"], "DUE_SOON");

    // 1.4 Tạo MEASURING_TOOL có serial_number riêng biệt
    let (st, tool_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/equipment",
        Some(&adm_a),
        Some(json!({
            "code": format!("PIP-OK-{tag}"),
            "name": "Micropipette 10-100uL #01",
            "department": "HEMATOLOGY",
            "group_type": "MEASURING_TOOL",
            "model": "Eppendorf",
            "serial_number": format!("EPP-{tag}")
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo dụng cụ đo lỗi: {tool_res}");

    // 1.5 Lọc theo group_type = MAIN_ANALYZER & tìm kiếm q
    let (st, list_res) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment?group_type=MAIN_ANALYZER&q={eq_code}"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(list_res["data"]["items"].as_array().unwrap().len(), 1);

    // 1.6 LABA-ADM ghi nhận nhật ký hiệu chuẩn kèm chi phí + cập nhật next_calibration_date
    let reported = Utc::now() - Duration::minutes(95);
    let started = Utc::now() - Duration::minutes(80);
    let completed = Utc::now() - Duration::minutes(20);
    let next_cal = (Utc::now().date_naive() + Duration::days(180)).to_string();
    let (st, log_res) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&adm_a),
        Some(json!({
            "log_type": "CALIBRATION",
            "reported_at": reported.to_rfc3339(),
            "started_at": started.to_rfc3339(),
            "completed_at": completed.to_rfc3339(),
            "cost_amount": 3500000.0,
            "performed_by": "Trung tâm Kiểm định 3",
            "notes": "Hiệu chuẩn định kỳ 6 tháng đạt chuẩn ISO 15189",
            "update_equipment_status": "ACTIVE",
            "next_calibration_date": next_cal
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo nhật ký BT lỗi: {log_res}");
    assert_eq!(log_res["data"]["downtime_minutes"], 75);
    assert_eq!(log_res["data"]["cost_amount"], 3500000.0);

    // 1.7 LABA-KTV (không có VIEW_INVENTORY_FINANCIAL) xem nhật ký KHÔNG thấy cost_amount & bị 403 nếu cố gửi cost_amount
    let (st, ktv_logs) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&ktv_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_no_financial_keys(&ktv_logs, "GET maintenance-logs by LABA-KTV");

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&ktv_a),
        Some(json!({
            "log_type": "MAINTENANCE",
            "cost_amount": 500000.0,
            "notes": "Cố gắng nhập chi phí trái phép"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 1.8 Cách ly tuyệt đối Lab B không thấy & không sửa được thiết bị của Lab A
    let (st, lab_b_list) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment?q={eq_code}"),
        Some(&adm_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(lab_b_list["data"]["items"].as_array().unwrap().is_empty());

    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/equipment/{eq_id}"),
        Some(&adm_b),
        Some(json!({ "name": "Cố gắng sửa chéo Lab" })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&adm_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

// =============================================================================
// 2. Kho FEFO 2429-BYT, Nghiệm thu, OPEN_VIAL, Push-to-QC, Khóa Tài chính & VIEWER
// =============================================================================

#[tokio::test]
async fn inventory_fefo_acceptance_financial_guard_viewer_and_audit_chain() {
    let (app, _state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let ktv_a = login_token(&app, "LABA-KTV").await;
    let vwr_a = login_token(&app, "LABA-VWR").await;
    let adm_b = login_token(&app, "LABB-ADM").await;
    let tag = rand_tag();
    let today = (Utc::now() + Duration::hours(7)).date_naive();

    // 2.1 Tạo mặt hàng IQC Material
    let (st, item_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/items",
        Some(&adm_a),
        Some(json!({
            "sku_code": format!("IQC-{tag}"),
            "name": format!("Huyết thanh nội kiểm Sinh hóa {tag}"),
            "category": "IQC_MATERIAL",
            "unit": "Lọ",
            "min_stock_qty": 5.0,
            "expiry_warn_mode": "FIXED_DAYS",
            "expiry_warn_value": 45,
            "default_open_vial_days": 14,
            "is_iqc_material": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo item lỗi: {item_res}");
    let item_id = item_res["data"]["id"].as_str().unwrap().to_owned();

    // 2.2 Nhập lô #1 mặc định PENDING_ACCEPTANCE (có đơn giá 250_000, SL = 10, HSD +120 ngày)
    let exp_far = (today + Duration::days(120)).to_string();
    let (st, lot1_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&adm_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": format!("LOT1-{tag}"),
            "mfg_date": (today - Duration::days(30)).to_string(),
            "expiry_date": exp_far,
            "initial_qty": 10.0,
            "unit_price": 250000.0,
            "ref_code": format!("PNK-{tag}")
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "nhập lô 1 lỗi: {lot1_res}");
    let lot1_id = lot1_res["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(lot1_res["data"]["qc_status"], "PENDING_ACCEPTANCE");
    assert_eq!(lot1_res["data"]["qty_on_hand"], 10.0);
    assert_eq!(lot1_res["data"]["unit_price"], 250000.0);
    assert_eq!(lot1_res["data"]["line_total_value"], 2500000.0);

    // 2.3 Cố xuất kho & mở nắp lô PENDING_ACCEPTANCE -> bị chặn 422!
    let (st, exp_blocked) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_a),
        Some(json!({
            "lot_id": lot1_id,
            "tx_type": "EXPORT",
            "qty_delta": -2.0,
            "reason": "Thử xuất lô chưa nghiệm thu"
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::UNPROCESSABLE_ENTITY,
        "phải chặn xuất PENDING: {exp_blocked}"
    );

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_a),
        Some(json!({
            "lot_id": lot1_id,
            "tx_type": "OPEN_VIAL",
            "qty_delta": 0.0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 2.4 LABA-KTV (LAB_STAFF) không có quyền duyệt nghiệm thu -> 403
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/inventory/lots/{lot1_id}"),
        Some(&ktv_a),
        Some(json!({
            "qc_status": "ACCEPTED",
            "reason": "KTV tự duyệt trái phép"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 2.5 LABA-ADM duyệt nghiệm thu sang ACCEPTED (thiếu lý do -> 422, đủ lý do -> 200)
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/inventory/lots/{lot1_id}"),
        Some(&adm_a),
        Some(json!({ "qc_status": "ACCEPTED" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, acc_res) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/inventory/lots/{lot1_id}"),
        Some(&adm_a),
        Some(json!({
            "qc_status": "ACCEPTED",
            "reason": "Đạt kiểm nhập COA và thẩm định lô mới theo 2429-BYT"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "duyệt lô lỗi: {acc_res}");
    assert_eq!(acc_res["data"]["qc_status"], "ACCEPTED");
    assert_eq!(acc_res["data"]["can_export"], true);

    // 2.6 Nhập lô #2 (HSD gần hơn +30 ngày, ACCEPTED luôn bởi LABA-ADM) -> kiểm tra thứ tự gợi ý FEFO
    let exp_near = (today + Duration::days(30)).to_string();
    let (st, lot2_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&adm_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": format!("LOT2-NEAR-{tag}"),
            "expiry_date": exp_near,
            "initial_qty": 6.0,
            "unit_price": 240000.0,
            "qc_status": "ACCEPTED"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let lot2_id = lot2_res["data"]["id"].as_str().unwrap().to_owned();

    let (st, fefo_res) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/inventory/lots?item_id={item_id}&fefo_only=true"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let fefo_lots = fefo_res["data"].as_array().unwrap();
    assert_eq!(fefo_lots.len(), 2);
    assert_eq!(
        fefo_lots[0]["id"], lot2_id,
        "Lô HSD gần hơn phải đứng #1 FEFO"
    );
    assert_eq!(fefo_lots[0]["fefo_rank"], 1);
    assert_eq!(fefo_lots[1]["id"], lot1_id);
    assert_eq!(fefo_lots[1]["fefo_rank"], 2);

    // 2.7 Xuất kho FEFO thành công (-2) -> tồn còn 4.0; xuất âm (-50) bị chặn 422
    let (st, export_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_a),
        Some(json!({
            "lot_id": lot2_id,
            "tx_type": "EXPORT",
            "qty_delta": -2.0,
            "ref_code": format!("PXK-{tag}"),
            "reason": "Xuất chạy nội kiểm ca sáng"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "xuất kho FEFO lỗi: {export_res}");
    assert_eq!(export_res["data"]["lot_qty_on_hand"], 4.0);
    assert_eq!(export_res["data"]["transaction"]["balance_after"], 4.0);
    assert_eq!(
        export_res["data"]["transaction"]["unit_price_snapshot"],
        240000.0
    );

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_a),
        Some(json!({
            "lot_id": lot2_id,
            "tx_type": "EXPORT",
            "qty_delta": -50.0,
            "reason": "Thử xuất vượt tồn kho"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 2.8 Mở nắp OPEN_VIAL (-1, 14 ngày) -> tự tính open_date = today & open_expiry_date = today + 14
    let (st, open_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_a),
        Some(json!({
            "lot_id": lot2_id,
            "tx_type": "OPEN_VIAL",
            "qty_delta": -1.0,
            "reason": "Mở nắp lọ IQC mới trên máy AU680"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "mở nắp OPEN_VIAL lỗi: {open_res}");
    assert_eq!(open_res["data"]["lot_qty_on_hand"], 3.0);
    assert_eq!(open_res["data"]["lot_open_date"], today.to_string());
    assert_eq!(
        open_res["data"]["lot_open_expiry_date"],
        (today + Duration::days(14)).to_string()
    );

    // 2.9 Lô hết hạn & lô QUARANTINED đều bị chặn xuất 422
    let (st, exp_lot_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&adm_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": format!("LOT-EXPIRED-{tag}"),
            "expiry_date": (today - Duration::days(2)).to_string(),
            "initial_qty": 3.0,
            "qc_status": "ACCEPTED"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let exp_lot_id = exp_lot_res["data"]["id"].as_str().unwrap().to_owned();

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_a),
        Some(json!({
            "lot_id": exp_lot_id,
            "tx_type": "EXPORT",
            "qty_delta": -1.0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/inventory/lots/{lot1_id}"),
        Some(&adm_a),
        Some(json!({
            "qc_status": "QUARANTINED",
            "reason": "Phát hiện bao bì ẩm mốc, cách ly chờ nhà cung cấp đổi trả"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_a),
        Some(json!({
            "lot_id": lot1_id,
            "tx_type": "EXPORT",
            "qty_delta": -1.0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 2.10 Đẩy lô IQC đã nghiệm thu (lot2_id) sang Danh mục LOT QC (`qc_lots`)
    let (st, push_res) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/inventory/lots/{lot2_id}/push-to-qc-lot"),
        Some(&adm_a),
        Some(json!({
            "level": "L1",
            "department": "BIOCHEMISTRY",
            "manufacturer": "Bio-Rad"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "push-to-qc-lot lỗi: {push_res}");
    assert_eq!(push_res["data"]["level"], "L1");

    // Đẩy trùng mức L1 -> 409 Conflict
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/inventory/lots/{lot2_id}/push-to-qc-lot"),
        Some(&adm_a),
        Some(json!({ "level": "L1", "department": "BIOCHEMISTRY" })),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 2.11 Khóa Tài chính 2 lớp (`VIEW_INVENTORY_FINANCIAL`)
    // - LABA-ADM thấy đầy đủ total_stock_value / unit_price / unit_price_snapshot
    let (st, adm_sum) = send_req(
        &app,
        Method::GET,
        "/api/v1/inventory/summary",
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(adm_sum["data"]["financial_visible"], true);
    assert!(adm_sum["data"]["total_stock_value"].as_f64().unwrap() > 0.0);

    // - LABA-KTV và LABA-VWR KHÔNG thấy bất kỳ khóa tài chính nào trong summary, lots, transactions
    for (label, tok) in [("LABA-KTV", &ktv_a), ("LABA-VWR", &vwr_a)] {
        let (st, s) = send_req(
            &app,
            Method::GET,
            "/api/v1/inventory/summary",
            Some(tok),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_eq!(s["data"]["financial_visible"], false);
        assert_no_financial_keys(&s, &format!("summary ({label})"));

        let (st, l) = send_req(
            &app,
            Method::GET,
            &format!("/api/v1/inventory/lots?item_id={item_id}"),
            Some(tok),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_no_financial_keys(&l, &format!("lots ({label})"));

        let (st, t) = send_req(
            &app,
            Method::GET,
            &format!("/api/v1/inventory/transactions?item_id={item_id}"),
            Some(tok),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::OK);
        assert_no_financial_keys(&t, &format!("transactions ({label})"));
    }

    // - LABA-KTV cố gửi unit_price hoặc unit_price_snapshot -> 403 Forbidden
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&ktv_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": format!("LOT-KTV-PRICE-{tag}"),
            "expiry_date": exp_far,
            "initial_qty": 1.0,
            "unit_price": 100000.0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&ktv_a),
        Some(json!({
            "lot_id": lot2_id,
            "tx_type": "EXPORT",
            "qty_delta": -1.0,
            "unit_price_snapshot": 100000.0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // 2.12 Khóa VIEWER 2 lớp: LABA-VWR bị 403 trên mọi thao tác ghi MOD-014
    let viewer_writes = [
        (
            Method::POST,
            "/api/v1/equipment".to_string(),
            json!({ "code": "VWR-1", "name": "Test", "model": "M" }),
        ),
        (
            Method::POST,
            "/api/v1/inventory/items".to_string(),
            json!({ "sku_code": "VWR-SKU", "name": "Test", "unit": "Hộp" }),
        ),
        (
            Method::PATCH,
            format!("/api/v1/inventory/items/{item_id}"),
            json!({ "name": "Hack" }),
        ),
        (
            Method::POST,
            "/api/v1/inventory/lots".to_string(),
            json!({ "item_id": item_id, "lot_number": "VWR-L", "expiry_date": exp_far }),
        ),
        (
            Method::PATCH,
            format!("/api/v1/inventory/lots/{lot2_id}"),
            json!({ "reason": "Hack" }),
        ),
        (
            Method::POST,
            format!("/api/v1/inventory/lots/{lot2_id}/push-to-qc-lot"),
            json!({ "level": "L2" }),
        ),
        (
            Method::POST,
            "/api/v1/inventory/transactions".to_string(),
            json!({ "lot_id": lot2_id, "tx_type": "EXPORT", "qty_delta": -1.0 }),
        ),
    ];
    for (method, uri, body) in viewer_writes {
        let (st, resp) = send_req(&app, method.clone(), &uri, Some(&vwr_a), Some(body)).await;
        assert_eq!(
            st,
            StatusCode::FORBIDDEN,
            "VIEWER phải bị 403 tại {method} {uri}, nhận: {resp}"
        );
    }

    // 2.13 Cách ly đa Lab: Lab B không thấy item/lot/tx của Lab A
    let (st, b_lots) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/inventory/lots?item_id={item_id}"),
        Some(&adm_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(b_lots["data"].as_array().unwrap().is_empty());

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_b),
        Some(json!({ "lot_id": lot2_id, "tx_type": "EXPORT", "qty_delta": -1.0 })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 2.14 Audit Hash Chain của Lab A vẫn VALID 100% sau toàn bộ ghi nhận MOD-014
    let (st, chain) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "verify-chain lỗi: {chain}");
    assert_eq!(
        chain["data"]["status"], "VALID",
        "chuỗi audit bị đứt: {chain}"
    );
}

// =============================================================================
// 3. Bộ test ghim lỗ hổng bảo mật & chất lượng từ Claude-BugHunter + Astrys
// =============================================================================

#[tokio::test]
async fn mod014_security_hardening_regression_tests() {
    let (app, _state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let qa_a = login_token(&app, "LABA-QA").await;
    let ktv_a = login_token(&app, "LABA-KTV").await;
    let tag = rand_tag();
    let today = (Utc::now() + Duration::hours(7)).date_naive();

    // [H-2] LABA-KTV (thiếu MANAGE_LIS_BRIDGE_SANDBOX) tạo máy có cấu hình LIS TCP -> 403
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/equipment",
        Some(&ktv_a),
        Some(json!({
            "code": format!("KTV-TCP-{tag}"),
            "name": "Máy cấu hình LIS trái phép",
            "group_type": "MAIN_ANALYZER",
            "model": "AU680",
            "protocol": "ASTM_1394",
            "connection_config": { "type": "TCP_IP", "ip": "10.0.0.10", "port": 5000 }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // [H-2] Chặn UNC/SMB path, IP metadata 169.254.169.254 và cổng serial độc hại -> 422
    for bad_conn in [
        json!({ "type": "FILE", "path": "\\\\attacker.local\\share" }),
        json!({ "type": "TCP_IP", "ip": "169.254.169.254", "port": 80 }),
        json!({ "type": "SERIAL", "port_name": "../../../etc/passwd", "baud_rate": 9600, "data_bits": 8, "parity": "N" }),
    ] {
        let (st, body) = send_req(
            &app,
            Method::POST,
            "/api/v1/equipment",
            Some(&adm_a),
            Some(json!({
                "code": format!("BAD-CONN-{tag}"),
                "name": "Máy kiểm định bảo mật kết nối",
                "group_type": "MAIN_ANALYZER",
                "model": "Cobas",
                "protocol": "ASTM_1394",
                "connection_config": bad_conn
            })),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::UNPROCESSABLE_ENTITY,
            "phải chặn kết nối nguy hiểm: {body}"
        );
    }

    // [H-1] Upload MOD-014 cho owner_id không tồn tại -> 404
    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&adm_a),
        Some(json!({
            "owner_module": "MOD-014",
            "owner_id": Uuid::new_v4(),
            "file_name": "orphan.pdf",
            "mime_type": "application/pdf",
            "file_size_bytes": 1024,
            "client_sha256": "a".repeat(64)
        })),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Tạo item & 2 lô để kiểm chứng C-1, C-2, H-2(Astrys), H-3, H-4, H-5
    let (st, item_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/items",
        Some(&adm_a),
        Some(json!({
            "sku_code": format!("SEC-{tag}"),
            "name": format!("Hóa chất kiểm định bảo mật {tag}"),
            "category": "REAGENT",
            "unit": "Hộp",
            "default_open_vial_days": 14
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let item_id = item_res["data"]["id"].as_str().unwrap().to_owned();

    // [Astrys H-2] PATCH default_open_vial_days: null phải xóa hẳn về null
    let (st, cleared_item) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/inventory/items/{item_id}"),
        Some(&adm_a),
        Some(json!({ "default_open_vial_days": null })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::OK,
        "clear nullable item field lỗi: {cleared_item}"
    );
    assert!(cleared_item["data"]["default_open_vial_days"].is_null());

    // [C-2] Chặn Zero-PII (HL7 PID| và CCCD 12 số) -> 422 PII_REJECTED
    let (st, pii_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&adm_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": format!("PII-LOT-{tag}"),
            "expiry_date": (today + Duration::days(90)).to_string(),
            "initial_qty": 2.0,
            "reason": "PID|1||079091001234^NGUYEN VAN A"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        pii_res["code"], "PII_REJECTED",
        "phải trả mã PII_REJECTED: {pii_res}"
    );

    // Tạo 2 lô ACCEPTED (lô gần +20d, lô xa +120d) để kiểm C-1 và Astrys H-5
    let (st, lot_near_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&adm_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": format!("NEAR-{tag}"),
            "expiry_date": (today + Duration::days(20)).to_string(),
            "initial_qty": 5.0,
            "qc_status": "ACCEPTED"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let lot_near_id = lot_near_res["data"]["id"].as_str().unwrap().to_owned();

    let lot_far_num = format!("FAR-{tag}");
    let (st, lot_far_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&adm_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": lot_far_num,
            "expiry_date": (today + Duration::days(120)).to_string(),
            "initial_qty": 5.0,
            "qc_status": "ACCEPTED"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let lot_far_id = lot_far_res["data"]["id"].as_str().unwrap().to_owned();

    // [Astrys H-5] Lọc tìm riêng lô FAR không được gắn nhầm fefo_rank = 1 (vẫn phải là 2!)
    let (st, filtered_far) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/inventory/lots?item_id={item_id}&q={lot_far_num}"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        filtered_far["data"][0]["fefo_rank"], 2,
        "lô HSD xa không được nhận nhầm #1 FEFO"
    );

    // [C-1] LABA-KTV không được sửa expiry_date / open_vial_days / validation_dossier_id -> 403
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/inventory/lots/{lot_far_id}"),
        Some(&ktv_a),
        Some(json!({
            "expiry_date": (today + Duration::days(999)).to_string(),
            "reason": "KTV tự ý kéo dài HSD"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // [C-1] QA (không có REOPEN_LOCKED_PERIOD) không được sửa HSD trên lô đã ACCEPTED -> 403
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/inventory/lots/{lot_far_id}"),
        Some(&qa_a),
        Some(json!({
            "expiry_date": (today + Duration::days(300)).to_string(),
            "reason": "Thử sửa HSD lô đã duyệt"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // [H-3 / Astrys H-4] Sub-cent ADJUST 0.001 và tràn numeric 1e15 phải trả 422 (không 503)
    for bad_qty in [0.001_f64, 1e15_f64] {
        let (st, body) = send_req(
            &app,
            Method::POST,
            "/api/v1/inventory/transactions",
            Some(&adm_a),
            Some(json!({
                "lot_id": lot_near_id,
                "tx_type": "ADJUST",
                "qty_delta": bad_qty,
                "reason": "Kiểm tra biên số lượng"
            })),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::UNPROCESSABLE_ENTITY,
            "phải trả 422 cho qty {bad_qty}: {body}"
        );
    }

    // [H-3 / Astrys H-4] OPEN_VIAL trên lô tồn = 0 bị chặn 422
    let (st, empty_lot_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&adm_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": format!("EMPTY-{tag}"),
            "expiry_date": (today + Duration::days(60)).to_string(),
            "initial_qty": 0.0,
            "qc_status": "ACCEPTED"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let empty_lot_id = empty_lot_res["data"]["id"].as_str().unwrap().to_owned();

    let (st, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/transactions",
        Some(&adm_a),
        Some(json!({
            "lot_id": empty_lot_id,
            "tx_type": "OPEN_VIAL",
            "qty_delta": 0.0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // [H-1] GET /api/v1/files trả về đúng cấu trúc { items, total }
    let (st, files_res) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/files?owner_module=MOD-014&owner_id={lot_near_id}"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(files_res["data"]["items"].is_array());
    assert_eq!(files_res["data"]["total"], 0);
}

// =============================================================================
// 4. Đợt 1 — Quy trình Quản lý Trang Thiết Bị XN.QTQL.014 v2.0
//    (Hồ sơ mở rộng, BM.03 Usage Log, BM.08 Calibration Review, BM.11 Khử nhiễm,
//     BM.10 Đề nghị thanh lý, Lab-wide logs, RBAC 3 lớp, Zero-PII & Cách ly đa Lab)
// =============================================================================

#[tokio::test]
async fn qtql014_equipment_lifecycle_usage_decon_calibration_decommission_and_rbac() {
    let (app, _state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let ktv_a = login_token(&app, "LABA-KTV").await;
    let vwr_a = login_token(&app, "LABA-VWR").await;
    let adm_b = login_token(&app, "LABB-ADM").await;
    let tag = rand_tag();

    // 4.1 Tạo thiết bị đầy đủ hồ sơ XN.QTQL.014 v2.0
    let eq_code = format!("HH-QT14-{tag}");
    let (st, created) = send_req(
        &app,
        Method::POST,
        "/api/v1/equipment",
        Some(&adm_a),
        Some(json!({
            "code": eq_code,
            "name": "Máy huyết học Sysmex XN-1000",
            "department": "HEMATOLOGY",
            "group_type": "MAIN_ANALYZER",
            "model": "XN-1000",
            "serial_number": format!("SYX-{tag}"),
            "manufacturer": "Sysmex Corporation",
            "country_of_origin": "Nhật Bản",
            "commissioned_date": "2023-05-10",
            "operating_range": "18-30°C · 100 mẫu/giờ",
            "manager_name": "KS. Trần Minh Tâm",
            "manager_phone": "0909-123-456",
            "maintenance_interval_days": 90,
            "calibration_interval_months": 12,
            "requires_calibration": true,
            "qtql014_meta": {
                "managing_unit": "Khoa Xét nghiệm"
            }
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "tạo thiết bị QTQL.014 lỗi: {created}"
    );
    let eq_id = created["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(created["data"]["manufacturer"], "Sysmex Corporation");
    assert_eq!(created["data"]["country_of_origin"], "Nhật Bản");
    assert_eq!(created["data"]["commissioned_date"], "2023-05-10");
    assert_eq!(created["data"]["operating_range"], "18-30°C · 100 mẫu/giờ");
    assert_eq!(created["data"]["manager_name"], "KS. Trần Minh Tâm");
    assert_eq!(created["data"]["manager_phone"], "0909-123-456");
    assert_eq!(created["data"]["calibration_interval_months"], 12);
    assert_eq!(created["data"]["requires_calibration"], true);

    // 4.2 Chặn số điện thoại / chu kỳ hiệu chuẩn bất hợp lệ (422)
    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/equipment/{eq_id}"),
        Some(&adm_a),
        Some(json!({ "calibration_interval_months": 200 })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/equipment/{eq_id}"),
        Some(&adm_a),
        Some(json!({ "manager_phone": "invalid<script>" })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 4.3 BM.03 — Phiếu theo dõi sử dụng máy theo tháng (YYYY-MM)
    // VIEWER đọc được trạng thái trống (200) nhưng bị chặn ghi (403)
    let (st, empty_usage) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment/{eq_id}/usage-logs/2026-12"),
        Some(&vwr_a),
        None,
    )
    .await;
    assert_eq!(
        st,
        StatusCode::OK,
        "VIEWER GET usage-logs lỗi: {empty_usage}"
    );
    assert_eq!(empty_usage["data"]["exists"], false);

    let (st, _) = send_req(
        &app,
        Method::PUT,
        &format!("/api/v1/equipment/{eq_id}/usage-logs/2026-12"),
        Some(&vwr_a),
        Some(json!({ "daily": {}, "weekly": {}, "monthly": {} })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Tháng không hợp lệ hoặc ngày 30/02 -> 422
    let (st, _) = send_req(
        &app,
        Method::PUT,
        &format!("/api/v1/equipment/{eq_id}/usage-logs/2026-13"),
        Some(&ktv_a),
        Some(json!({ "daily": {}, "weekly": {}, "monthly": {} })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _) = send_req(
        &app,
        Method::PUT,
        &format!("/api/v1/equipment/{eq_id}/usage-logs/2026-02"),
        Some(&ktv_a),
        Some(json!({
            "daily": {
                "30": { "check_reagent": true, "clean_alcohol70": true, "run_blank": true, "run_qc": true, "empty_waste": true, "staff": "KTV" }
            },
            "weekly": {},
            "monthly": {}
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // LAB_STAFF (KTV) được phép lưu & cập nhật (upsert) BM.03 hằng ngày
    let (st, saved_usage) = send_req(
        &app,
        Method::PUT,
        &format!("/api/v1/equipment/{eq_id}/usage-logs/2026-12"),
        Some(&ktv_a),
        Some(json!({
            "daily": {
                "5": {
                    "check_reagent": true,
                    "clean_alcohol70": true,
                    "run_blank": true,
                    "run_qc": true,
                    "empty_waste": true,
                    "staff": "LABA-KTV"
                }
            },
            "weekly": {
                "1": { "wash_chamber": true, "staff": "LABA-KTV", "note": "Máy vận hành ổn định" }
            },
            "monthly": {
                "wash_aperture_date": "2026-12-05",
                "staff": "LABA-KTV"
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "KTV PUT usage-logs lỗi: {saved_usage}");
    assert_eq!(saved_usage["data"]["exists"], true);
    assert_eq!(saved_usage["data"]["data"]["daily"]["5"]["run_qc"], true);
    let first_usage_log_id = saved_usage["data"]["log_id"].as_str().unwrap().to_owned();

    let (st, _) = send_req(
        &app,
        Method::PUT,
        &format!("/api/v1/equipment/{eq_id}/usage-logs/2026-12"),
        Some(&ktv_a),
        Some(json!({"daily": {}, "weekly": {}, "monthly": {}})),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Upsert lần 2 giữ nguyên log_id (không trùng bản ghi tháng)
    let (st, updated_usage) = send_req(
        &app,
        Method::PUT,
        &format!("/api/v1/equipment/{eq_id}/usage-logs/2026-12"),
        Some(&ktv_a),
        Some(json!({
            "expected_updated_at": saved_usage["data"]["updated_at"],
            "daily": {
                "5": { "check_reagent": true, "clean_alcohol70": true, "run_blank": true, "run_qc": true, "empty_waste": true, "staff": "LABA-KTV" },
                "6": { "check_reagent": true, "clean_alcohol70": true, "run_blank": false, "run_qc": true, "empty_waste": false, "staff": "LABA-KTV" }
            },
            "weekly": {
                "1": { "wash_chamber": true, "staff": "LABA-KTV", "note": "Ổn định" }
            },
            "monthly": { "wash_aperture_date": "2026-12-05", "staff": "LABA-KTV" }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(updated_usage["data"]["log_id"], first_usage_log_id);
    assert_eq!(
        updated_usage["data"]["data"]["daily"]["6"]["check_reagent"],
        true
    );

    // Lab B không đọc/ghi được BM.03 thiết bị Lab A -> 404
    let (st, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment/{eq_id}/usage-logs/2026-12"),
        Some(&adm_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // 4.4 BM.08 — Hiệu chuẩn kèm bảng Xem xét kết quả hiệu chuẩn trong details_json
    let (st, cal_res) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&adm_a),
        Some(json!({
            "log_type": "CALIBRATION",
            "completed_at": Utc::now().to_rfc3339(),
            "cost_amount": 2500000.0,
            "performed_by": "Trung tâm Kỹ thuật Tiêu chuẩn Đo lường 3",
            "notes": "Hiệu chuẩn định kỳ đạt yêu cầu NSX",
            "next_calibration_date": (Utc::now().date_naive() + Duration::days(365)).to_string(),
            "details_json": {
                "certificate_no": format!("HC-2026-{tag}"),
                "manufacturer_spec": "±2.0%",
                "correction_factor": "Không cần áp dụng",
                "overall_result": "PASS",
                "reviewer_name": "Trưởng khoa XN Lab A",
                "reviewed_at": "2026-12-05",
                "points": [
                    { "standard_value": "10.00", "indicated_value": "10.05", "error_value": "+0.05", "passed": true, "note": "Đạt" },
                    { "standard_value": "50.00", "indicated_value": "49.90", "error_value": "-0.10", "passed": true, "note": "Đạt" }
                ]
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "BM.08 calibration lỗi: {cal_res}");
    assert_eq!(cal_res["data"]["details_json"]["overall_result"], "PASS");
    assert_eq!(
        cal_res["data"]["details_json"]["points"]
            .as_array()
            .unwrap()
            .len(),
        2
    );

    // 4.5 BM.11 — Phiếu theo dõi khử nhiễm TTB (KTV được ghi, VIEWER bị 403)
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&vwr_a),
        Some(json!({
            "log_type": "DECONTAMINATION",
            "details_json": {
                "decon_reason": "REPAIR",
                "decon_agent": "Cồn 70 độ",
                "post_status": "SENT_REPAIR"
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&ktv_a),
        Some(json!({
            "log_type": "DECONTAMINATION",
            "details_json": {
                "decon_reason": "INVALID_REASON",
                "decon_agent": "Cồn 70 độ",
                "post_status": "NORMAL"
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, decon_res) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&ktv_a),
        Some(json!({
            "log_type": "DECONTAMINATION",
            "completed_at": Utc::now().to_rfc3339(),
            "performed_by": "Kỹ thuật viên Lab A",
            "notes": "Khử nhiễm toàn bộ bề mặt & khoang hút trước thanh lý",
            "details_json": {
                "decon_reason": "LIQUIDATION",
                "decon_agent": "Javel 0.5% + Cồn 70°",
                "post_status": "LIQUIDATION"
            }
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "BM.11 decontamination lỗi: {decon_res}"
    );
    assert_eq!(decon_res["data"]["log_type"], "DECONTAMINATION");

    // Lab-wide GET /api/v1/equipment/logs?log_type=DECONTAMINATION trả về đúng thiết bị, ẩn tài chính với KTV và cách ly Lab B
    let (st, lab_logs) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment/logs?log_type=DECONTAMINATION&equipment_id={eq_id}"),
        Some(&ktv_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "GET /equipment/logs lỗi: {lab_logs}");
    assert_eq!(lab_logs["data"]["items"].as_array().unwrap().len(), 1);
    assert_eq!(lab_logs["data"]["items"][0]["equipment_code"], eq_code);
    assert_no_financial_keys(&lab_logs, "GET /equipment/logs by KTV");

    let (st, cal_logs_ktv) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment/logs?log_type=CALIBRATION&equipment_id={eq_id}"),
        Some(&ktv_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_no_financial_keys(&cal_logs_ktv, "GET /equipment/logs CALIBRATION by KTV");

    let (st, lab_b_logs) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment/logs?log_type=DECONTAMINATION&equipment_id={eq_id}"),
        Some(&adm_b),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert!(lab_b_logs["data"]["items"].as_array().unwrap().is_empty());

    // 4.6 BM.10 — Đề nghị thanh lý: KTV bị chặn 403, LAB_ADMIN tạo thành công & tự đồng bộ qtql014_meta + status RETIRED
    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&ktv_a),
        Some(json!({
            "log_type": "DECOMMISSION",
            "update_equipment_status": "RETIRED",
            "details_json": {
                "damage_status": "Hỏng bo mạch chính không có linh kiện thay thế"
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    let (st, decom_res) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/equipment/{eq_id}/maintenance-logs"),
        Some(&adm_a),
        Some(json!({
            "log_type": "DECOMMISSION",
            "completed_at": Utc::now().to_rfc3339(),
            "performed_by": "Trưởng khoa XN Lab A",
            "notes": "Đề nghị chuyển hội đồng thẩm định thanh lý",
            "update_equipment_status": "RETIRED",
            "details_json": {
                "damage_status": "Hỏng đầu đọc quang & bo mạch nguồn, chi phí sửa > 70% giá trị máy mới",
                "other_requests": "Đã hoàn tất khử nhiễm BM.11, chờ hội đồng kiểm kê",
                "director_decision": "APPROVED_TRANSFER",
                "director_transfer_targets": ["APPRAISAL"],
                "director_notes": ["Chuyển phòng VTTB thẩm định hồ sơ thanh lý"]
            }
        })),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "BM.10 decommission lỗi: {decom_res}"
    );

    // Xác minh thiết bị đã chuyển RETIRED, lưu đủ last_decontamination_at, decommission_reason và status_changed_date
    let (st, eq_after) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/equipment?q={eq_code}"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let eq_item = &eq_after["data"]["items"][0];
    assert_eq!(eq_item["status"], "RETIRED");
    assert!(eq_item["qtql014_meta"]["last_decontamination_at"].is_string());
    assert!(eq_item["qtql014_meta"]["status_changed_date"].is_string());
    assert_eq!(
        eq_item["qtql014_meta"]["director_decision"],
        "APPROVED_TRANSFER"
    );

    // 4.7 Xác minh chuỗi băm Audit Hash Chain vẫn toàn vẹn VALID
    let (st, verify_res) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(verify_res["data"]["status"], "VALID");
}
