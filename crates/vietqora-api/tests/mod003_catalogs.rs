//! Kiểm thử tích hợp Bước 2.2 — Phân hệ `MOD-003-CAT` (`/catalogs`):
//! - Danh mục Xét nghiệm (`test_catalogs`: `QUANT`/`SEMI_QUANT`/`QUAL`, TEa%, nguồn TEa, chữ số thập phân).
//! - Lô QC (`qc_lots`: liên kết `[Từ Kho]` từ `MOD-014` không rò rỉ tài chính, Clone Lô `%Bias EP26-A` + lọc ngoại lai 3SD).
//! - Chuỗi Nội kiểm (`iqc_chains`), Mốc `CLSI C24` Bất biến (`409 Conflict` khi đã có `iqc_runs`, gợi ý >= 20 điểm PASS, tạo phiên bản hiệu lực mới) & Luật Westgard (`12 luật + 7T + Across-Level + Auto-Sigma`).
//! - Mapping LIS (`lis_device_test_maps` yêu cầu cờ `MANAGE_LIS_BRIDGE_SANDBOX`), Hộp thư `Unmapped Inbox` (`lis_device_messages`), và Chạy thử `Dry-Run` (chỉ đọc, chuyển đổi đơn vị, kiểm khớp pattern & chuỗi IQC).
//! - Cách ly đa Lab (Lab A <-> Lab B), Zero-PII (`422`), Khóa `VIEWER` (`403`) & chuỗi băm kiểm toán (`VALID`).

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::{Duration, NaiveDate, Utc};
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

fn assert_no_financial_keys(val: &Value, context: &str) {
    const FORBIDDEN_KEYS: [&str; 4] = [
        "unit_price",
        "line_total_value",
        "unit_price_snapshot",
        "tx_total_value",
    ];
    match val {
        Value::Object(map) => {
            for k in FORBIDDEN_KEYS {
                assert!(
                    !map.contains_key(k),
                    "Rò rỉ trường tài chính `{k}` trong {context}: {val}"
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

// =============================================================================
// 1. Danh mục Xét nghiệm (QUANT / SEMI_QUANT / QUAL), Zero-PII & Cách ly đa Lab
// =============================================================================

#[tokio::test]
async fn test_catalogs_crud_zero_pii_and_isolation() {
    let (app, _state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let adm_b = login_token(&app, "LABB-ADM").await;
    let tag = rand_tag();

    // 1.1 Tạo xét nghiệm định lượng QUANT kèm TEa% + nguồn CLIA + 2 số thập phân
    let quant_code = format!("AST-{tag}");
    let (st, quant_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&adm_a),
        Some(json!({
            "code": quant_code,
            "name": "AST (GOT) Huyết thanh",
            "department": "BIOCHEMISTRY",
            "data_type": "QUANT",
            "unit": "U/L",
            "tea_percent": 15.0,
            "tea_source": "CLIA",
            "decimal_places": 1
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo QUANT lỗi: {quant_body}");
    let quant_id = quant_body["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(quant_body["data"]["data_type"], "QUANT");
    assert_eq!(quant_body["data"]["tea_percent"], 15.0);
    assert_eq!(quant_body["data"]["tea_source"], "CLIA");
    assert_eq!(quant_body["data"]["decimal_places"], 1);

    // 1.2 Tạo xét nghiệm bán định lượng SEMI_QUANT kèm thang đo bậc
    let semi_code = format!("UPRO-{tag}");
    let (st, semi_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&adm_a),
        Some(json!({
            "code": semi_code,
            "name": "Protein nước tiểu (Que thử)",
            "department": "URINALYSIS",
            "data_type": "SEMI_QUANT",
            "semi_quant_scale_json": {
                "levels": ["NEG", "TRACE", "1+", "2+", "3+"],
                "tolerance_steps": 1
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo SEMI_QUANT lỗi: {semi_body}");
    assert_eq!(semi_body["data"]["data_type"], "SEMI_QUANT");

    // 1.3 Tạo xét nghiệm định tính QUAL
    let qual_code = format!("HBSAG-{tag}");
    let (st, qual_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&adm_a),
        Some(json!({
            "code": qual_code,
            "name": "HBsAg Test nhanh",
            "department": "IMMUNOLOGY",
            "data_type": "QUAL"
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo QUAL lỗi: {qual_body}");
    assert_eq!(qual_body["data"]["data_type"], "QUAL");

    // 1.4 PATCH xóa trắng trường nullable (tea_percent: null) qua deserialize_double_option
    let (st, patched) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/tests/{quant_id}"),
        Some(&adm_a),
        Some(json!({
            "tea_percent": null,
            "decimal_places": 2
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "patch QUANT lỗi: {patched}");
    assert!(patched["data"]["tea_percent"].is_null());
    assert_eq!(patched["data"]["decimal_places"], 2);

    // 1.5 Chặn Zero-PII (422) khi chèn số CCCD 12 số hoặc phân đoạn PID|
    let (st_pii, body_pii) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&adm_a),
        Some(json!({
            "code": format!("PII-{tag}"),
            "name": "PID|1||NGUYEN VAN A 012345678901",
            "data_type": "QUANT"
        })),
    )
    .await;
    assert_eq!(
        st_pii,
        StatusCode::UNPROCESSABLE_ENTITY,
        "Zero-PII phải chặn 422: {body_pii}"
    );

    // 1.6 Cách ly đa Lab: Lab B không thấy và không sửa được xét nghiệm của Lab A
    let (st_list_b, list_b) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/catalogs/tests?q={quant_code}"),
        Some(&adm_b),
        None,
    )
    .await;
    assert_eq!(st_list_b, StatusCode::OK);
    assert_eq!(list_b["data"].as_array().unwrap().len(), 0);

    let (st_patch_b, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/tests/{quant_id}"),
        Some(&adm_b),
        Some(json!({ "name": "Hacked from Lab B" })),
    )
    .await;
    assert_eq!(st_patch_b, StatusCode::NOT_FOUND);
}

// =============================================================================
// 2. Lô QC [Từ Kho], Chuỗi IQC, Mốc CLSI C24 Bất biến, Westgard & Clone EP26-A
// =============================================================================

#[tokio::test]
async fn qc_lots_inventory_link_clsi_c24_immutability_westgard_and_clone() {
    let (app, state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let ktv_a = login_token(&app, "LABA-KTV").await;
    let tag = rand_tag();
    let today = (Utc::now() + Duration::hours(7)).date_naive();
    let exp_far = (today + Duration::days(300)).format("%Y-%m-%d").to_string();
    let exp_clone = (today + Duration::days(365)).format("%Y-%m-%d").to_string();

    // 2.1 Lấy thiết bị C503-A01 và tạo xét nghiệm CHOL mới cho Lab A
    let (st_eq, eq_list) =
        send_req(&app, Method::GET, "/api/v1/equipment", Some(&adm_a), None).await;
    assert_eq!(st_eq, StatusCode::OK);
    let eq_id = eq_list["data"]["items"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let (st_t, test_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&adm_a),
        Some(json!({
            "code": format!("CHOL-{tag}"),
            "name": "Cholesterol Toàn phần",
            "department": "BIOCHEMISTRY",
            "data_type": "QUANT",
            "unit": "mmol/L",
            "tea_percent": 10.0,
            "tea_source": "CLIA",
            "decimal_places": 2
        })),
    )
    .await;
    assert_eq!(st_t, StatusCode::CREATED, "tạo test lỗi: {test_body}");
    let test_id = test_body["data"]["id"].as_str().unwrap().to_owned();

    // 2.2 Nối liền luồng MOD-014 -> MOD-003-CAT: tạo vật tư IQC, nhập lô, nghiệm thu, đẩy sang qc_lots
    let (st_item, item_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/items",
        Some(&adm_a),
        Some(json!({
            "sku_code": format!("IQC-ITEM-{tag}"),
            "name": "Huyết thanh Nội kiểm Sinh hóa L1",
            "category": "IQC_MATERIAL",
            "unit": "Lọ",
            "min_stock_qty": 2.0,
            "expiry_warn_mode": "FIXED_DAYS",
            "expiry_warn_value": 30,
            "is_iqc_material": true
        })),
    )
    .await;
    assert_eq!(st_item, StatusCode::CREATED, "tạo item lỗi: {item_body}");
    let item_id = item_body["data"]["id"].as_str().unwrap().to_owned();

    let inv_lot_num = format!("INV-QC-{tag}");
    let (st_lot, lot_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/inventory/lots",
        Some(&adm_a),
        Some(json!({
            "item_id": item_id,
            "lot_number": inv_lot_num,
            "expiry_date": exp_far,
            "initial_qty": 10.0,
            "unit_price": 850000.0
        })),
    )
    .await;
    assert_eq!(st_lot, StatusCode::CREATED, "nhập lô kho lỗi: {lot_body}");
    let inv_lot_id = lot_body["data"]["id"].as_str().unwrap().to_owned();

    let (st_acc, acc_body) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/inventory/lots/{inv_lot_id}"),
        Some(&adm_a),
        Some(json!({ "qc_status": "ACCEPTED", "reason": "Đạt kiểm nhập COA 2429" })),
    )
    .await;
    assert_eq!(st_acc, StatusCode::OK, "nghiệm thu lỗi: {acc_body}");

    let (st_push, push_body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/inventory/lots/{inv_lot_id}/push-to-qc-lot"),
        Some(&adm_a),
        Some(json!({ "level": "L1", "department": "BIOCHEMISTRY" })),
    )
    .await;
    assert_eq!(st_push, StatusCode::CREATED, "push-to-qc-lot lỗi: {push_body}");
    let qc_lot_id = push_body["data"]["qc_lot_id"].as_str().unwrap().to_owned();

    // Xác minh GET /catalogs/qc-lots?from_inventory=true hiển thị [Từ Kho] & KHÔNG rò rỉ unit_price
    let (st_ql, ql_body) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/catalogs/qc-lots?from_inventory=true&q={inv_lot_num}"),
        Some(&ktv_a),
        None,
    )
    .await;
    assert_eq!(st_ql, StatusCode::OK, "list qc-lots lỗi: {ql_body}");
    assert_no_financial_keys(&ql_body, "GET /catalogs/qc-lots");
    let lots_arr = ql_body["data"].as_array().unwrap();
    assert_eq!(lots_arr.len(), 1);
    assert_eq!(lots_arr[0]["id"], qc_lot_id);
    assert_eq!(lots_arr[0]["from_inventory"], true);
    assert_eq!(lots_arr[0]["inventory_qty_on_hand"], 10.0);

    // 2.3 Tạo Chuỗi IQC & Mốc CLSI C24 ban đầu
    let (st_ch, ch_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/chains",
        Some(&adm_a),
        Some(json!({
            "equipment_id": eq_id,
            "test_id": test_id,
            "qc_lot_id": qc_lot_id,
            "level_no": 1,
            "method_name": "Enzymatic CHOD-PAP"
        })),
    )
    .await;
    assert_eq!(st_ch, StatusCode::CREATED, "tạo chain lỗi: {ch_body}");
    let chain_id = ch_body["data"]["id"].as_str().unwrap().to_owned();

    let run_day = NaiveDate::from_ymd_opt(2025, 6, 15).unwrap();
    let eff_old = (run_day - Duration::days(30)).to_string();
    let eff_new = run_day.succ_opt().unwrap().to_string();

    let (st_lim, lim_body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/chains/{chain_id}/control-limits"),
        Some(&adm_a),
        Some(json!({
            "effective_from": eff_old,
            "target_mean": 5.20,
            "target_sd": 0.15,
            "source_type": "MANUFACTURER"
        })),
    )
    .await;
    assert_eq!(st_lim, StatusCode::CREATED, "tạo mốc CLSI C24 lỗi: {lim_body}");
    let limit_id = lim_body["data"]["id"].as_str().unwrap().to_owned();
    assert_eq!(lim_body["data"]["is_locked_by_runs"], false);
    assert!((lim_body["data"]["upper_2sd"].as_f64().unwrap() - 5.50).abs() < 1e-6);

    // 2.4 Chèn 20 điểm iqc_runs PASS gắn với control_limit_id để kiểm chứng:
    //     (a) CLSI C24 suggestion (>= 20 điểm)
    //     (b) Bất biến 409 Conflict khi cố sửa Mean/SD của mốc đang được dùng
    //     (c) Tạo phiên bản mốc hiệu lực mới thành công và tự chốt superseded_by_id
    let chain_uuid = Uuid::parse_str(&chain_id).unwrap();
    let limit_uuid = Uuid::parse_str(&limit_id).unwrap();
    let eq_uuid = Uuid::parse_str(&eq_id).unwrap();
    let test_uuid = Uuid::parse_str(&test_id).unwrap();
    let qc_lot_uuid = Uuid::parse_str(&qc_lot_id).unwrap();
    let tenant_uuid: Uuid =
        sqlx::query_scalar("SELECT tenant_id FROM public.iqc_chains WHERE id = $1")
            .bind(chain_uuid)
            .fetch_one(&state.db)
            .await
            .unwrap();

    for i in 0..20 {
        let val = 5.20 + ((i % 5) as f64 - 2.0) * 0.04; // 5.12..5.28 -> Mean = 5.20
        let z = (val - 5.20) / 0.15;
        sqlx::query(
            r#"
            INSERT INTO public.iqc_runs (
                tenant_id, equipment_id, test_id, qc_lot_id,
                chain_id, control_limit_id, level_no,
                value, z_score, status, source, measured_at
            )
            VALUES ($1, $2, $3, $4, $5, $6, 1, $7, $8, 'PASS', 'MANUAL',
                    $9::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh')
            "#,
        )
        .bind(tenant_uuid)
        .bind(eq_uuid)
        .bind(test_uuid)
        .bind(qc_lot_uuid)
        .bind(chain_uuid)
        .bind(limit_uuid)
        .bind(val)
        .bind(z)
        .bind(run_day.and_hms_opt(i, 0, 0).unwrap())
        .execute(&state.db)
        .await
        .expect("chèn điểm iqc_runs kiểm thử");
    }

    let (st_cl, cl_body) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/catalogs/chains/{chain_id}/control-limits"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st_cl, StatusCode::OK, "list control-limits lỗi: {cl_body}");
    assert_eq!(cl_body["data"]["items"][0]["is_locked_by_runs"], true);
    assert_eq!(cl_body["data"]["items"][0]["in_use_runs_count"], 20);
    assert_eq!(cl_body["data"]["clsi_c24_suggestion"]["ready"], true);
    assert_eq!(cl_body["data"]["clsi_c24_suggestion"]["n_points"], 20);
    let suggested_mean = cl_body["data"]["clsi_c24_suggestion"]["suggested_mean"]
        .as_f64()
        .unwrap();
    assert!((suggested_mean - 5.20).abs() < 1e-3);

    // Bất biến CLSI C24: PATCH sửa target_mean trên mốc đã có điểm chạy -> 409 Conflict
    let (st_immut, immut_body) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/chains/{chain_id}/control-limits/{limit_id}"),
        Some(&adm_a),
        Some(json!({ "target_mean": 5.99 })),
    )
    .await;
    assert_eq!(
        st_immut,
        StatusCode::CONFLICT,
        "Mốc CLSI C24 đã có iqc_runs phải chặn sửa 409: {immut_body}"
    );

    // Mốc mới cùng ngày chạy IQC phải bị từ chối. Ngày kế tiếp là biên hợp lệ.
    let (st_overlap, overlap_body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/chains/{chain_id}/control-limits"),
        Some(&adm_a),
        Some(json!({
            "effective_from": run_day.to_string(),
            "target_mean": 5.22,
            "target_sd": 0.12,
            "source_type": "CLSI_C24_SUGGESTED"
        })),
    )
    .await;
    assert_eq!(st_overlap, StatusCode::CONFLICT, "mốc trùng ngày IQC: {overlap_body}");

    // Tạo phiên bản mốc hiệu lực mới thay thế mốc cũ
    let (st_lim2, lim2_body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/chains/{chain_id}/control-limits"),
        Some(&adm_a),
        Some(json!({
            "effective_from": eff_new,
            "target_mean": 5.22,
            "target_sd": 0.12,
            "source_type": "CLSI_C24_SUGGESTED"
        })),
    )
    .await;
    assert_eq!(st_lim2, StatusCode::CREATED, "tạo mốc mới lỗi: {lim2_body}");
    let limit2_id = lim2_body["data"]["id"].as_str().unwrap().to_owned();

    let (st_cl2, cl2_body) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/catalogs/chains/{chain_id}/control-limits"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st_cl2, StatusCode::OK);
    let items = cl2_body["data"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 2);
    let old_limit_item = items
        .iter()
        .find(|x| x["id"].as_str() == Some(limit_id.as_str()))
        .unwrap();
    assert_eq!(old_limit_item["superseded_by_id"], limit2_id);
    assert_eq!(old_limit_item["effective_to"], run_day.to_string());

    // 2.5 Cấu hình Westgard (12 luật + 7T + Across-Level + Auto-Sigma)
    let (st_wg, wg_body) = send_req(
        &app,
        Method::PUT,
        &format!("/api/v1/catalogs/chains/{chain_id}/westgard-config"),
        Some(&adm_a),
        Some(json!({
            "enabled_rules": ["1_2s", "1_3s", "2_2s", "R_4s", "4_1s", "10_x", "7T"],
            "across_level_enabled": true,
            "reset_on_lot_change": true,
            "auto_sigma_mode": true
        })),
    )
    .await;
    assert_eq!(st_wg, StatusCode::OK, "lưu westgard lỗi: {wg_body}");
    assert_eq!(wg_body["data"]["enabled_rules"].as_array().unwrap().len(), 7);
    assert_eq!(wg_body["data"]["auto_sigma_mode"], true);

    // 2.6 Clone Lô QC sang Lô mới kèm chạy thử EP26-A có điểm ngoại lai >3SD
    let clone_lot_num = format!("QC-CLONE-{tag}");
    let (st_clone, clone_body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/qc-lots/{qc_lot_id}/clone"),
        Some(&adm_a),
        Some(json!({
            "new_lot_number": clone_lot_num,
            "closed_expiry_date": exp_clone,
            "copy_chains": true,
            "copy_westgard_configs": true,
            "trial_runs": [
                {
                    "source_chain_id": chain_id,
                    "values": [5.30, 5.32, 5.29, 5.31, 5.33, 5.30, 5.31, 5.32, 5.30, 5.31, 5.32, 5.29, 5.31, 5.30, 5.33, 18.50],
                    "filter_outliers_3sd": true,
                    "create_draft_limit": true
                }
            ]
        })),
    )
    .await;
    assert_eq!(st_clone, StatusCode::CREATED, "clone lô lỗi: {clone_body}");
    assert_eq!(clone_body["data"]["cloned_chains_count"], 1);
    assert_eq!(clone_body["data"]["cloned_westgard_count"], 1);
    let summary = &clone_body["data"]["ep26a_summaries"][0];
    assert_eq!(summary["n_input"], 16);
    assert_eq!(summary["outliers_removed"], 1);
    assert_eq!(summary["n_used"], 15);
    assert!(summary["created_limit_id"].is_string());
    let bias_pct = summary["bias_pct"].as_f64().unwrap();
    // old_mean = 5.22, new_mean ~ 5.3093 -> bias_pct ~ +1.71%
    assert!(
        bias_pct > 1.0 && bias_pct < 3.0,
        "bias_pct phải nằm khoảng +1.7%: {summary}"
    );
}

// =============================================================================
// 3. Mapping LIS, Unmapped Inbox, Dry-Run, RBAC 2 lớp & Audit Hash Chain
// =============================================================================

#[tokio::test]
async fn lis_maps_unmapped_dry_run_permissions_and_audit_chain() {
    let (app, state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let ktv_a = login_token(&app, "LABA-KTV").await;
    let vwr_a = login_token(&app, "LABA-VWR").await;
    let tag = rand_tag();

    // Lấy thiết bị C503-A01 và xét nghiệm GLU có sẵn của Lab A
    let (_, eq_list) = send_req(
        &app,
        Method::GET,
        "/api/v1/equipment?q=C503-A01",
        Some(&adm_a),
        None,
    )
    .await;
    let eq_id = eq_list["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"].as_str() == Some("C503-A01"))
        .expect("thiết bị seed C503-A01 phải tồn tại")["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (_, test_list) = send_req(
        &app,
        Method::GET,
        "/api/v1/catalogs/tests?q=GLU",
        Some(&adm_a),
        None,
    )
    .await;
    let glu_id = test_list["data"][0]["id"].as_str().unwrap().to_owned();

    // 3.1 VIEWER bị chặn 403 trên mọi thao tác ghi MOD-003-CAT
    let (st_vwr_test, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&vwr_a),
        Some(json!({ "code": format!("VWR-{tag}"), "name": "Blocked" })),
    )
    .await;
    assert_eq!(st_vwr_test, StatusCode::FORBIDDEN);

    let (st_vwr_map, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/lis-maps",
        Some(&vwr_a),
        Some(json!({
            "equipment_id": eq_id,
            "lis_test_code": format!("VWR-{tag}"),
            "test_id": glu_id
        })),
    )
    .await;
    assert_eq!(st_vwr_map, StatusCode::FORBIDDEN);

    // 3.2 LAB_STAFF không có cờ MANAGE_LIS_BRIDGE_SANDBOX bị chặn 403 khi tạo Mapping LIS
    let (st_ktv_map, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/lis-maps",
        Some(&ktv_a),
        Some(json!({
            "equipment_id": eq_id,
            "lis_test_code": format!("KTV-{tag}"),
            "test_id": glu_id
        })),
    )
    .await;
    assert_eq!(st_ktv_map, StatusCode::FORBIDDEN);

    // 3.3 Chèn 1 bản tin UNMAPPED (Zero-PII) vào lis_device_messages để kiểm chứng Unmapped Inbox
    let unmapped_code = format!("GLUC_HOST_{tag}");
    let eq_uuid = Uuid::parse_str(&eq_id).unwrap();
    let tenant_uuid: Uuid =
        sqlx::query_scalar("SELECT tenant_id FROM public.equipment WHERE id = $1")
            .bind(eq_uuid)
            .fetch_one(&state.db)
            .await
            .unwrap();

    sqlx::query(
        r#"
        INSERT INTO public.lis_device_messages (
            tenant_id, equipment_id, raw_payload, parse_status, unmapped_code
        )
        VALUES ($1, $2, $3, 'UNMAPPED', $4)
        "#,
    )
    .bind(tenant_uuid)
    .bind(eq_uuid)
    .bind(format!("R|1|^^^{unmapped_code}|100.0|mg/dL||N||F"))
    .bind(&unmapped_code)
    .execute(&state.db)
    .await
    .expect("chèn bản tin UNMAPPED");

    let (st_unm, unm_body) = send_req(
        &app,
        Method::GET,
        "/api/v1/catalogs/lis-unmapped",
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st_unm, StatusCode::OK, "list unmapped lỗi: {unm_body}");
    let found_unm = unm_body["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["unmapped_code"].as_str() == Some(unmapped_code.as_str()))
        .expect("phải thấy mã chưa ánh xạ trong Unmapped Inbox");
    assert_eq!(found_unm["already_mapped"], false);

    // 3.4 LAB_ADMIN tạo ánh xạ mg/dL -> mmol/L (factor = 0.0555) với mẫu QC*
    let (st_cm, cm_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/lis-maps",
        Some(&adm_a),
        Some(json!({
            "equipment_id": eq_id,
            "lis_test_code": unmapped_code,
            "test_id": glu_id,
            "qc_sample_pattern": "QC*",
            "conversion_factor": 0.0555
        })),
    )
    .await;
    assert_eq!(st_cm, StatusCode::CREATED, "tạo lis-map lỗi: {cm_body}");
    let map_id = cm_body["data"]["id"].as_str().unwrap().to_owned();

    // Sau khi tạo ánh xạ, Unmapped Inbox đánh dấu already_mapped = true
    let (_, unm_after) = send_req(
        &app,
        Method::GET,
        "/api/v1/catalogs/lis-unmapped",
        Some(&adm_a),
        None,
    )
    .await;
    let found_after = unm_after["data"]
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["unmapped_code"].as_str() == Some(unmapped_code.as_str()))
        .unwrap();
    assert_eq!(found_after["already_mapped"], true);

    // 3.5 Chạy thử Dry-Run (100 mg/dL * 0.0555 = 5.55 mmol/L) + khớp chuỗi IQC & tính preview Z-score
    let (st_dr, dr_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/lis-maps/dry-run",
        Some(&ktv_a),
        Some(json!({
            "equipment_id": eq_id,
            "lis_test_code": unmapped_code,
            "raw_value": "100",
            "sample_id": "QC-L1-SANG"
        })),
    )
    .await;
    assert_eq!(st_dr, StatusCode::OK, "dry-run lỗi: {dr_body}");
    assert_eq!(dr_body["data"]["matched"], true);
    assert_eq!(dr_body["data"]["converted_numeric"], 5.55);
    assert_eq!(dr_body["data"]["sample_pattern_matched"], true);
    let chains = dr_body["data"]["matched_chains"].as_array().unwrap();
    assert!(
        !chains.is_empty(),
        "dry-run phải khớp tối thiểu 1 chuỗi IQC GLU trên C503-A01: {dr_body}"
    );
    assert!(chains[0]["preview_z_score"].is_number());

    // Dry-run với mã chưa map -> matched = false
    let (st_dr_miss, dr_miss) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/lis-maps/dry-run",
        Some(&adm_a),
        Some(json!({
            "equipment_id": eq_id,
            "lis_test_code": "UNKNOWN_CODE_999",
            "raw_value": "42.0"
        })),
    )
    .await;
    assert_eq!(st_dr_miss, StatusCode::OK);
    assert_eq!(dr_miss["data"]["matched"], false);

    // Dry-run với PII -> 422
    let (st_dr_pii, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/lis-maps/dry-run",
        Some(&adm_a),
        Some(json!({
            "equipment_id": eq_id,
            "lis_test_code": unmapped_code,
            "raw_value": "PID|1||NGUYEN VAN B"
        })),
    )
    .await;
    assert_eq!(st_dr_pii, StatusCode::UNPROCESSABLE_ENTITY);

    // 3.6 Cập nhật & Xóa Mapping LIS
    let (st_um, um_body) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/lis-maps/{map_id}"),
        Some(&adm_a),
        Some(json!({
            "conversion_factor": 1.0,
            "qc_sample_pattern": null
        })),
    )
    .await;
    assert_eq!(st_um, StatusCode::OK, "patch lis-map lỗi: {um_body}");
    assert_eq!(um_body["data"]["conversion_factor"], 1.0);
    assert!(um_body["data"]["qc_sample_pattern"].is_null());

    let (st_dm, dm_body) = send_req(
        &app,
        Method::DELETE,
        &format!("/api/v1/catalogs/lis-maps/{map_id}"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(st_dm, StatusCode::OK, "delete lis-map lỗi: {dm_body}");
    assert_eq!(dm_body["data"]["deleted"], true);

    // 3.7 Xác minh chuỗi băm Audit Hash Chain toàn vẹn VALID
    let (st_verify, verify_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&adm_a),
        Some(json!({})),
    )
    .await;
    assert_eq!(st_verify, StatusCode::OK, "verify-chain lỗi: {verify_body}");
    assert_eq!(verify_body["data"]["status"], "VALID");
}

// =============================================================================
// 4. Regression Tests ghim toàn bộ phát hiện Critical/High (BugHunter & Astrys)
// =============================================================================

#[tokio::test]
async fn mod003_security_hardening_regression_tests() {
    let (app, state) = test_env();
    let adm_a = login_token(&app, "LABA-ADM").await;
    let tag = rand_tag();
    let today = (Utc::now() + Duration::hours(7)).date_naive();
    let exp_far = (today + Duration::days(300)).format("%Y-%m-%d").to_string();

    // Lấy thiết bị C503-A01
    let (_, eq_list) = send_req(
        &app,
        Method::GET,
        "/api/v1/equipment?q=C503-A01",
        Some(&adm_a),
        None,
    )
    .await;
    let eq_id = eq_list["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["code"].as_str() == Some("C503-A01"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // H2: Chặn smuggling ref_range_json.decimal_places = 999
    let (st_t, quant_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&adm_a),
        Some(json!({
            "code": format!("REGQ-{tag}"),
            "name": "Xét nghiệm Regression QUANT",
            "data_type": "QUANT",
            "unit": "mmol/L"
        })),
    )
    .await;
    assert_eq!(st_t, StatusCode::CREATED);
    let quant_id = quant_body["data"]["id"].as_str().unwrap().to_owned();

    let (st_smuggle, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/tests/{quant_id}"),
        Some(&adm_a),
        Some(json!({ "ref_range_json": { "decimal_places": 999 } })),
    )
    .await;
    assert_eq!(
        st_smuggle,
        StatusCode::UNPROCESSABLE_ENTITY,
        "Phải chặn smuggling decimal_places=999 trong ref_range_json"
    );

    // Tạo xét nghiệm QUAL + Lô QC + Chuỗi QUAL
    let (_, qual_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&adm_a),
        Some(json!({
            "code": format!("REGQL-{tag}"),
            "name": "Xét nghiệm Regression QUAL",
            "data_type": "QUAL"
        })),
    )
    .await;
    let qual_id = qual_body["data"]["id"].as_str().unwrap().to_owned();

    let (_, lot_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/qc-lots",
        Some(&adm_a),
        Some(json!({
            "lot_number": format!("LOT-REG-{tag}"),
            "name": "Lô QC Regression",
            "level": "L1",
            "closed_expiry_date": exp_far
        })),
    )
    .await;
    let lot_id = lot_body["data"]["id"].as_str().unwrap().to_owned();

    let (_, qual_chain_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/chains",
        Some(&adm_a),
        Some(json!({
            "equipment_id": eq_id,
            "test_id": qual_id,
            "qc_lot_id": lot_id
        })),
    )
    .await;
    let qual_chain_id = qual_chain_body["data"]["id"].as_str().unwrap().to_owned();

    // C2: Chặn tạo mốc CLSI C24 (Mean/SD) trên chuỗi QUAL
    let (st_qual_lim, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/chains/{qual_chain_id}/control-limits"),
        Some(&adm_a),
        Some(json!({
            "effective_from": today.format("%Y-%m-%d").to_string(),
            "target_mean": 1.0,
            "target_sd": 0.1
        })),
    )
    .await;
    assert_eq!(st_qual_lim, StatusCode::UNPROCESSABLE_ENTITY);

    // Tạo chuỗi QUANT + Mốc L1 (cách đây 20 ngày) + 1 điểm iqc_runs
    let (_, q_chain_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/chains",
        Some(&adm_a),
        Some(json!({
            "equipment_id": eq_id,
            "test_id": quant_id,
            "qc_lot_id": lot_id
        })),
    )
    .await;
    let q_chain_id = q_chain_body["data"]["id"].as_str().unwrap().to_owned();

    let d_20 = (today - Duration::days(20)).format("%Y-%m-%d").to_string();
    let d_25 = (today - Duration::days(25)).format("%Y-%m-%d").to_string();
    let d_today = today.format("%Y-%m-%d").to_string();

    let (st_l1, l1_body) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/chains/{q_chain_id}/control-limits"),
        Some(&adm_a),
        Some(json!({
            "effective_from": d_20,
            "target_mean": 10.0,
            "target_sd": 0.5,
            "source_type": "MANUFACTURER"
        })),
    )
    .await;
    assert_eq!(st_l1, StatusCode::CREATED);
    let l1_id = l1_body["data"]["id"].as_str().unwrap().to_owned();

    // C2: Chặn tạo mốc mở lùi ngày (d_25 < d_20) gây 2 mốc mở song song
    let (st_backdate, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/chains/{q_chain_id}/control-limits"),
        Some(&adm_a),
        Some(json!({
            "effective_from": d_25,
            "target_mean": 9.8,
            "target_sd": 0.4
        })),
    )
    .await;
    assert_eq!(st_backdate, StatusCode::CONFLICT);

    // Chèn 1 điểm iqc_runs hôm qua vào L1
    let chain_uuid = Uuid::parse_str(&q_chain_id).unwrap();
    let l1_uuid = Uuid::parse_str(&l1_id).unwrap();
    let eq_uuid = Uuid::parse_str(&eq_id).unwrap();
    let test_uuid = Uuid::parse_str(&quant_id).unwrap();
    let lot_uuid = Uuid::parse_str(&lot_id).unwrap();
    let tenant_uuid: Uuid =
        sqlx::query_scalar("SELECT tenant_id FROM public.iqc_chains WHERE id = $1")
            .bind(chain_uuid)
            .fetch_one(&state.db)
            .await
            .unwrap();

    sqlx::query(
        r#"
        INSERT INTO public.iqc_runs (
            tenant_id, equipment_id, test_id, qc_lot_id,
            chain_id, control_limit_id, level_no,
            value, z_score, status, source, measured_at
        )
        VALUES ($1, $2, $3, $4, $5, $6, 1, 10.1, 0.2, 'PASS', 'MANUAL', now() - interval '2 days')
        "#,
    )
    .bind(tenant_uuid)
    .bind(eq_uuid)
    .bind(test_uuid)
    .bind(lot_uuid)
    .bind(chain_uuid)
    .bind(l1_uuid)
    .execute(&state.db)
    .await
    .unwrap();

    // C1: Chặn đổi source_type trên mốc đã có điểm chạy -> 409 Conflict
    let (st_src_tamper, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/chains/{q_chain_id}/control-limits/{l1_id}"),
        Some(&adm_a),
        Some(json!({ "source_type": "CLSI_C24_SUGGESTED" })),
    )
    .await;
    assert_eq!(st_src_tamper, StatusCode::CONFLICT);

    // Tạo mốc L2 mới thay thế L1 (hiệu lực từ hôm nay) -> L1 bị superseded
    let (st_l2, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/chains/{q_chain_id}/control-limits"),
        Some(&adm_a),
        Some(json!({
            "effective_from": d_today,
            "target_mean": 10.2,
            "target_sd": 0.45,
            "source_type": "LAB_ESTABLISHED"
        })),
    )
    .await;
    assert_eq!(st_l2, StatusCode::CREATED);

    // C1: Chặn mở lại mốc L1 đã bị thay thế (effective_to: null) -> 409 Conflict
    let (st_reopen, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/chains/{q_chain_id}/control-limits/{l1_id}"),
        Some(&adm_a),
        Some(json!({ "effective_to": null })),
    )
    .await;
    assert_eq!(st_reopen, StatusCode::CONFLICT);

    // H5: Chặn tắt toàn bộ luật Westgard (enabled_rules: []) -> 422
    let (st_empty_wg, _) = send_req(
        &app,
        Method::PUT,
        &format!("/api/v1/catalogs/chains/{q_chain_id}/westgard-config"),
        Some(&adm_a),
        Some(json!({
            "enabled_rules": [],
            "across_level_enabled": true,
            "reset_on_lot_change": true,
            "auto_sigma_mode": false
        })),
    )
    .await;
    assert_eq!(st_empty_wg, StatusCode::UNPROCESSABLE_ENTITY);

    // Astrys H1: PATCH /catalogs/chains/{id} phải giữ nguyên active_limit thật
    let (st_upd_ch, upd_ch_body) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/chains/{q_chain_id}"),
        Some(&adm_a),
        Some(json!({ "method_name": "Updated Method" })),
    )
    .await;
    assert_eq!(st_upd_ch, StatusCode::OK);
    assert!(
        upd_ch_body["data"]["active_limit"].is_object(),
        "PATCH chain không được xóa active_limit: {upd_ch_body}"
    );
    assert_eq!(upd_ch_body["data"]["active_limit"]["target_mean"], 10.2);

    // C3 & H1: Clone với giá trị tràn số (1e200) và source_chain_id giả mạo -> 422
    let (st_overflow, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/qc-lots/{lot_id}/clone"),
        Some(&adm_a),
        Some(json!({
            "new_lot_number": format!("LOT-OVF-{tag}"),
            "closed_expiry_date": exp_far,
            "trial_runs": [{
                "source_chain_id": q_chain_id,
                "values": [1e200, -1e200, 1e200, -1e200]
            }]
        })),
    )
    .await;
    assert_eq!(st_overflow, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_spoof, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/catalogs/qc-lots/{lot_id}/clone"),
        Some(&adm_a),
        Some(json!({
            "new_lot_number": format!("LOT-SPF-{tag}"),
            "closed_expiry_date": exp_far,
            "trial_runs": [{
                "source_chain_id": Uuid::new_v4(),
                "values": [10.0, 10.2]
            }]
        })),
    )
    .await;
    assert_eq!(st_spoof, StatusCode::UNPROCESSABLE_ENTITY);
}
