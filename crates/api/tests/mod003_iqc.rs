//! Integration test MOD-003 (Nội kiểm IQC) trên Supabase local.
//!
//! Phủ: CRUD danh mục, cấu hình Westgard, khoảng kiểm soát phiên bản hóa,
//! nhập điểm QC (SDI = CALC-002), đánh giá Westgard (CALC-003), danh sách
//! vi phạm, ghi chú khắc phục và CAPA — cùng cô lập dữ liệu Tenant A/B
//! (RLS qua `TenantTx` + role `vietqora_api`).
//!
//! Toàn bộ test bỏ qua khi Supabase local (127.0.0.1:54322) không chạy.

mod common;

use serde_json::{json, Value};
use uuid::Uuid;
use vietqora_api::AppState;

use common::{app_with, call, purge_tenant, seed_lab, spawn_jwks_server, try_connect_db, TestLab};

const TENANT_A: Uuid = Uuid::from_u128(0x0000_0000_0000_0000_0000_0000_000a_0001);
const USER_A: Uuid = Uuid::from_u128(0x0000_0000_0000_0000_0000_0000_000a_0002);
const TENANT_B: Uuid = Uuid::from_u128(0x0000_0000_0000_0000_0000_0000_000b_0001);
const USER_B: Uuid = Uuid::from_u128(0x0000_0000_0000_0000_0000_0000_000b_0002);

async fn data(res: (axum::http::StatusCode, Value)) -> Value {
    let (status, body) = res;
    assert!(
        status.is_success(),
        "mong đợi 2xx, nhận {status}: {body}"
    );
    body.get("data").cloned().unwrap_or(Value::Null)
}

/// Tạo đủ danh mục + chuỗi + control limits; trả `(chain_id, lot_id)`.
async fn seed_chain(
    app: &axum::Router,
    lab: &TestLab,
    base: f64,
    sd: f64,
) -> (Uuid, Uuid) {
    let token = Some(lab.token.as_str());
    let lab_id = lab.iqc_lab_id;

    let analyte = data(
        call(
            app,
            "POST",
            "/api/v1/iqc/analytes",
            token,
            Some(json!({
                "lab_id": lab_id, "code": "GLU", "name": "Glucose", "unit": "mmol/L",
                "tea_pct": 10.0, "allowable_cv_pct": 2.5
            })),
        )
        .await,
    )
    .await;
    let instrument = data(
        call(
            app,
            "POST",
            "/api/v1/iqc/instruments",
            token,
            Some(json!({"lab_id": lab_id, "code": "C503", "name": "Cobas c503"})),
        )
        .await,
    )
    .await;
    let method = data(
        call(
            app,
            "POST",
            "/api/v1/iqc/methods",
            token,
            Some(json!({"lab_id": lab_id, "name": "Hexokinase", "principle": "UV"})),
        )
        .await,
    )
    .await;
    let material = data(
        call(
            app,
            "POST",
            "/api/v1/iqc/materials",
            token,
            Some(json!({"lab_id": lab_id, "name": "QC Glucose L1", "levels_count": 1})),
        )
        .await,
    )
    .await;
    let lot = data(
        call(
            app,
            "POST",
            "/api/v1/iqc/lots",
            token,
            Some(json!({
                "qc_material_id": material["id"],
                "lot_code": "LOT-26A",
                "closed_expiry_date": "2027-12-31"
            })),
        )
        .await,
    )
    .await;

    let chain = data(
        call(
            app,
            "POST",
            "/api/v1/iqc/chains",
            token,
            Some(json!({
                "lab_id": lab_id,
                "analyte_id": analyte["id"],
                "instrument_id": instrument["id"],
                "method_id": method["id"],
                "qc_material_id": material["id"],
                "display_color": "#0f4c81"
            })),
        )
        .await,
    )
    .await;

    let chain_id = Uuid::parse_str(chain["id"].as_str().unwrap()).unwrap();
    let lot_id = Uuid::parse_str(lot["id"].as_str().unwrap()).unwrap();

    data(
        call(
            app,
            "POST",
            &format!("/api/v1/iqc/chains/{chain_id}/control-limits"),
            token,
            Some(json!({
                "lot_id": lot_id, "level_no": 1, "mean": base, "sd": sd,
                "effective_from": "2026-01-01", "mfg_mean": base
            })),
        )
        .await,
    )
    .await;

    (chain_id, lot_id)
}

/// Nhập một điểm QC rồi đánh giá lượt chạy; trả response đánh giá.
async fn insert_and_evaluate(
    app: &axum::Router,
    lab: &TestLab,
    chain_id: Uuid,
    lot_id: Uuid,
    run_date: &str,
    value: f64,
) -> Value {
    let token = Some(lab.token.as_str());
    let measurement = data(
        call(
            app,
            "POST",
            &format!("/api/v1/iqc/chains/{chain_id}/measurements"),
            token,
            Some(json!({
                "run_date": run_date, "run_index": 1, "lot_id": lot_id,
                "level_no": 1, "measured_value": value
            })),
        )
        .await,
    )
    .await;
    assert!(
        measurement["sdi"].as_f64().is_some(),
        "điểm đo phải có SDI: {measurement}"
    );

    data(
        call(
            app,
            "POST",
            &format!("/api/v1/iqc/chains/{chain_id}/evaluate"),
            token,
            Some(json!({"run_date": run_date, "run_index": 1})),
        )
        .await,
    )
    .await
}

#[tokio::test]
async fn full_iqc_flow_and_westgard_evaluation() {
    let Some(db) = try_connect_db().await else {
        eprintln!("SKIP: Supabase local không khả dụng.");
        return;
    };
    let _guard = common::db_lock().await;
    let lab = seed_lab(&db, "flow-a", TENANT_A, USER_A, "LAB_STAFF", true).await;
    let jwks = spawn_jwks_server().await;
    let app = app_with(jwks);
    let token = Some(lab.token.as_str());

    // Mean 5.5, SD 0.11 (vector chuẩn IQC_MVP §D).
    let (chain_id, lot_id) = seed_chain(&app, &lab, 5.5, 0.11).await;

    // Danh sách danh mục đọc lại qua RLS.
    let analytes = data(call(&app, "GET", "/api/v1/iqc/analytes", token, None).await).await;
    assert_eq!(analytes.as_array().unwrap().len(), 1, "analyte RLS: {analytes}");

    let chains = data(call(&app, "GET", "/api/v1/iqc/chains", token, None).await).await;
    assert_eq!(chains.as_array().unwrap().len(), 1);

    // Cấu hình Westgard: chỉ bật 1_2s + 1_3s.
    let cfg = data(
        call(
            &app,
            "PUT",
            &format!("/api/v1/iqc/chains/{chain_id}/westgard-config"),
            token,
            Some(json!({"enabled_rules": ["1_2s", "1_3s"], "westgard_scope_mode": "WITHIN_LEVEL"})),
        )
        .await,
    )
    .await;
    assert_eq!(cfg["enabled_rules"], json!(["1_2s", "1_3s"]));

    // Điểm trong kiểm soát → PASS.
    let ok = insert_and_evaluate(&app, &lab, chain_id, lot_id, "2026-11-01", 5.52).await;
    assert_eq!(ok["evaluated"], 1);
    assert_eq!(ok["evaluations"][0]["eval_status"], "PASS");

    // |SDI| > 2 → WARNING (1_2s).
    let warn = insert_and_evaluate(&app, &lab, chain_id, lot_id, "2026-11-02", 5.5 + 2.5 * 0.11).await;
    assert_eq!(warn["evaluations"][0]["eval_status"], "WARNING");
    assert_eq!(warn["evaluations"][0]["warnings"], json!(["1_2s"]));

    // |SDI| > 3 → REJECTION (1_3s), chặn trả kết quả.
    let reject = insert_and_evaluate(&app, &lab, chain_id, lot_id, "2026-11-03", 5.5 + 3.5 * 0.11).await;
    assert_eq!(reject["evaluations"][0]["eval_status"], "REJECTION");
    assert_eq!(reject["evaluations"][0]["stop_release_required"], true);

    // SDI khớp CALC-002: (5.5 + 3.5*0.11 − 5.5)/0.11 = 3.5.
    let sdi = reject["evaluations"][0]["sdi"].as_f64().unwrap();
    assert!((sdi - 3.5).abs() < 1e-9, "SDI mong đợi 3.5, nhận {sdi}");

    // Danh sách vi phạm lọc theo chuỗi.
    let violations = data(
        call(
            &app,
            "GET",
            &format!("/api/v1/iqc/violations?chain_id={chain_id}"),
            token,
            None,
        )
        .await,
    )
    .await;
    let arr = violations.as_array().unwrap();
    assert!(arr.len() >= 2, "phải có vi phạm WARNING + REJECTION: {violations}");
    assert!(arr.iter().any(|v| v["rule_code"] == "1_3s" && v["severity"] == "REJECTION"));
    assert!(arr.iter().any(|v| v["rule_code"] == "1_2s" && v["severity"] == "WARNING"));

    // Ghi chú khắc phục nhanh trên điểm đo vi phạm.
    let measurement_id = reject["evaluations"][0]["measurement_id"]
        .as_str()
        .unwrap();
    let noted = data(
        call(
            &app,
            "PUT",
            &format!("/api/v1/iqc/chains/{chain_id}/measurements/{measurement_id}/corrective-note"),
            token,
            Some(json!({"corrective_note": "Hiệu chuẩn lại, chạy lô QC mới."})),
        )
        .await,
    )
    .await;
    assert_eq!(noted["corrective_note"], "Hiệu chuẩn lại, chạy lô QC mới.");

    // Ghi chú hiển thị lại trong danh sách vi phạm.
    let after = data(
        call(&app, "GET", &format!("/api/v1/iqc/violations?chain_id={chain_id}&severity=REJECTION"), token, None).await,
    )
    .await;
    assert!(after
        .as_array()
        .unwrap()
        .iter()
        .all(|v| v["severity"] == "REJECTION"));
    assert!(after
        .as_array()
        .unwrap()
        .iter()
        .any(|v| v["corrective_note"] == "Hiệu chuẩn lại, chạy lô QC mới."));

    purge_tenant(&db, TENANT_A).await;
    db.close().await;
}

#[tokio::test]
async fn westgard_rules_span_multiple_runs() {
    let Some(db) = try_connect_db().await else {
        eprintln!("SKIP: Supabase local không khả dụng.");
        return;
    };
    let _guard = common::db_lock().await;
    let lab = seed_lab(&db, "multi-run", TENANT_A, USER_A, "LAB_STAFF", true).await;
    let app = app_with(spawn_jwks_server().await);

    // Cấu hình mặc định (đủ 12 quy tắc). Mean 100, SD 10.
    let (chain_id, lot_id) = seed_chain(&app, &lab, 100.0, 10.0).await;

    // Lượt 1: SDI +2.5 → chỉ 1_2s (cảnh báo).
    let first = insert_and_evaluate(&app, &lab, chain_id, lot_id, "2026-11-01", 125.0).await;
    assert_eq!(first["evaluations"][0]["eval_status"], "WARNING", "{first}");

    // Lượt 2: SDI +2.5 tiếp → 2_2s liên lượt (từ chối).
    let second = insert_and_evaluate(&app, &lab, chain_id, lot_id, "2026-11-02", 125.0).await;
    let eval = &second["evaluations"][0];
    assert_eq!(eval["eval_status"], "REJECTION", "{second}");
    assert!(
        eval["rejections"].as_array().unwrap().iter().any(|r| r == "2_2s"),
        "phải có 2_2s liên lượt: {second}"
    );
    // Chỉ trả kết quả cho lượt đích.
    assert_eq!(second["evaluated"], 1);

    purge_tenant(&db, TENANT_A).await;
    db.close().await;
}

#[tokio::test]
async fn violation_capa_role_gating() {
    let Some(db) = try_connect_db().await else {
        eprintln!("SKIP: Supabase local không khả dụng.");
        return;
    };
    let _guard = common::db_lock().await;
    // LAB_STAFF (có quyền ghi MOD-003 nhưng không may_approve) → 403 khi tạo CAPA.
    let staff = seed_lab(&db, "capa-staff", TENANT_A, USER_A, "LAB_STAFF", true).await;
    let jwks = spawn_jwks_server().await;
    let app = app_with(jwks.clone());
    let token = Some(staff.token.as_str());

    let (chain_id, lot_id) = seed_chain(&app, &staff, 5.5, 0.11).await;
    insert_and_evaluate(&app, &staff, chain_id, lot_id, "2026-11-01", 5.9).await;

    let violations = data(call(&app, "GET", "/api/v1/iqc/violations", token, None).await).await;
    let violation_id = violations.as_array().unwrap()[0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let (status, body) = call(
        &app,
        "POST",
        &format!("/api/v1/iqc/violations/{violation_id}/capa"),
        token,
        Some(json!({"summary": "Điểm 1_3s: hiệu chuẩn lại thiết bị."})),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::FORBIDDEN, "body: {body}");

    // Nâng cùng user lên ADMIN (may_approve) → 201 và mã CAPA IQC-YYYYMMDD-nn.
    sqlx::query("update public.iam_users set role_code = 'ADMIN' where id = $1")
        .bind(USER_A)
        .execute(&db)
        .await
        .unwrap();
    let (status, capa) = call(
        &app,
        "POST",
        &format!("/api/v1/iqc/violations/{violation_id}/capa"),
        token,
        Some(json!({"summary": "Điểm 1_3s: hiệu chuẩn lại thiết bị.", "risk_level": "HIGH"})),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::CREATED, "body: {capa}");
    assert!(
        capa["data"]["incident_code"].as_str().unwrap().starts_with("IQC-"),
        "mã CAPA: {capa}"
    );

    purge_tenant(&db, TENANT_A).await;
    db.close().await;
}

#[tokio::test]
async fn tenant_isolation_blocks_cross_tenant_reads_and_writes() {
    let Some(db) = try_connect_db().await else {
        eprintln!("SKIP: Supabase local không khả dụng.");
        return;
    };
    let _guard = common::db_lock().await;
    let lab_a = seed_lab(&db, "iso-a", TENANT_A, USER_A, "LAB_STAFF", true).await;
    let lab_b = seed_lab(&db, "iso-b", TENANT_B, USER_B, "LAB_STAFF", true).await;
    let jwks = spawn_jwks_server().await;

    let (chain_a, lot_a) = seed_chain(&app_with(jwks.clone()), &lab_a, 5.5, 0.11).await;
    insert_and_evaluate(&app_with(jwks.clone()), &lab_a, chain_a, lot_a, "2026-11-01", 5.51).await;

    // Tenant B: không thấy dữ liệu của A.
    let app_b = app_with(jwks.clone());
    let tok_b = Some(lab_b.token.as_str());
    let analytes_b = data(call(&app_b, "GET", "/api/v1/iqc/analytes", tok_b, None).await).await;
    assert_eq!(
        analytes_b.as_array().unwrap().len(),
        0,
        "RLS rò rỉ analyte chéo tenant: {analytes_b}"
    );
    let chains_b = data(call(&app_b, "GET", "/api/v1/iqc/chains", tok_b, None).await).await;
    assert_eq!(chains_b.as_array().unwrap().len(), 0);
    let violations_b = data(call(&app_b, "GET", "/api/v1/iqc/violations", tok_b, None).await).await;
    assert_eq!(violations_b.as_array().unwrap().len(), 0);

    // Tenant B không ghi được điểm vào chuỗi của A (404 hoặc bị RLS chặn).
    let (status, body) = call(
        &app_b,
        "POST",
        &format!("/api/v1/iqc/chains/{chain_a}/measurements"),
        tok_b,
        Some(json!({
            "run_date": "2026-11-02", "run_index": 1, "lot_id": lot_a,
            "level_no": 1, "measured_value": 5.5
        })),
    )
    .await;
    assert!(
        status.is_client_error(),
        "ghi chéo tenant phải bị chặn, nhận {status}: {body}"
    );

    // Tenant A vẫn thấy dữ liệu của mình.
    let app_a = app_with(jwks);
    let chains_a = data(call(&app_a, "GET", "/api/v1/iqc/chains", Some(lab_a.token.as_str()), None).await).await;
    assert_eq!(chains_a.as_array().unwrap().len(), 1);

    purge_tenant(&db, TENANT_A).await;
    purge_tenant(&db, TENANT_B).await;
    db.close().await;
}

#[tokio::test]
async fn measurement_rejects_missing_control_limits() {
    let Some(db) = try_connect_db().await else {
        eprintln!("SKIP: Supabase local không khả dụng.");
        return;
    };
    let _guard = common::db_lock().await;
    let lab = seed_lab(&db, "nolimit", TENANT_A, USER_A, "LAB_STAFF", true).await;
    let jwks = spawn_jwks_server().await;
    let app = app_with(jwks);
    let token = Some(lab.token.as_str());

    // Tạo chuỗi nhưng KHÔNG tạo control limits.
    let lab_id = lab.iqc_lab_id;
    let analyte = data(
        call(&app, "POST", "/api/v1/iqc/analytes", token,
            Some(json!({"lab_id": lab_id, "code": "X", "name": "X"}))).await).await;
    let instrument = data(
        call(&app, "POST", "/api/v1/iqc/instruments", token,
            Some(json!({"lab_id": lab_id, "code": "I", "name": "I"}))).await).await;
    let method = data(
        call(&app, "POST", "/api/v1/iqc/methods", token,
            Some(json!({"lab_id": lab_id, "name": "M"}))).await).await;
    let material = data(
        call(&app, "POST", "/api/v1/iqc/materials", token,
            Some(json!({"lab_id": lab_id, "name": "Mat"}))).await).await;
    let lot = data(
        call(&app, "POST", "/api/v1/iqc/lots", token,
            Some(json!({"qc_material_id": material["id"], "lot_code": "L1",
                        "closed_expiry_date": "2027-01-01"}))).await).await;
    let chain = data(
        call(&app, "POST", "/api/v1/iqc/chains", token,
            Some(json!({"lab_id": lab_id, "analyte_id": analyte["id"],
                        "instrument_id": instrument["id"], "method_id": method["id"],
                        "qc_material_id": material["id"]}))).await).await;
    let chain_id = chain["id"].as_str().unwrap();

    let (status, body) = call(
        &app,
        "POST",
        &format!("/api/v1/iqc/chains/{chain_id}/measurements"),
        token,
        Some(json!({"run_date": "2026-11-05", "run_index": 1, "lot_id": lot["id"],
                    "level_no": 1, "measured_value": 5.5})),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::UNPROCESSABLE_ENTITY, "body: {body}");
    assert_eq!(body["code"], "VALIDATION_FAILED");

    purge_tenant(&db, TENANT_A).await;
    db.close().await;
}

#[tokio::test]
async fn write_requires_module_permission_and_active_lab() {
    let Some(db) = try_connect_db().await else {
        eprintln!("SKIP: Supabase local không khả dụng.");
        return;
    };
    let _guard = common::db_lock().await;
    // LAB_STAFF không có dòng `iam_member_permissions` → 403 khi ghi.
    let lab = seed_lab(&db, "noperm", TENANT_A, USER_A, "LAB_STAFF", false).await;
    let jwks = spawn_jwks_server().await;
    let app = app_with(jwks);
    let token = Some(lab.token.as_str());

    let (status, body) = call(
        &app,
        "POST",
        "/api/v1/iqc/analytes",
        token,
        Some(json!({"lab_id": lab.iqc_lab_id, "code": "GLU", "name": "Glucose"})),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::FORBIDDEN, "body: {body}");
    assert_eq!(body["code"], "FORBIDDEN");

    // Đọc vẫn được phép.
    let (status, _) = call(&app, "GET", "/api/v1/iqc/chains", token, None).await;
    assert_eq!(status, axum::http::StatusCode::OK);

    // Lab chuyển sang LAB-05 (Suspended) → ghi bị chặn. Trigger chỉ cho
    // SUPERADMIN đổi trạng thái Lab, nên bỏ qua trigger trong phiên seed.
    let mut seed_tx = db.begin().await.unwrap();
    sqlx::query("set local session_replication_role = replica")
        .execute(&mut *seed_tx)
        .await
        .unwrap();
    sqlx::query("update public.saas_tenants set status = 'LAB-05' where id = $1")
        .bind(TENANT_A)
        .execute(&mut *seed_tx)
        .await
        .unwrap();
    seed_tx.commit().await.unwrap();
    let (status, body) = call(
        &app,
        "POST",
        "/api/v1/iqc/analytes",
        token,
        Some(json!({"lab_id": lab.iqc_lab_id, "code": "GLU2", "name": "Glucose 2"})),
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::FORBIDDEN, "body: {body}");
    assert_eq!(body["code"], "LAB_NOT_ACTIVE");

    purge_tenant(&db, TENANT_A).await;
    db.close().await;
}

#[tokio::test]
async fn unknown_token_and_missing_token_are_rejected() {
    // Không cần DB: auth middleware chặn trước khi chạm DB.
    let cfg = vietqora_api::Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://nobody:nopass@127.0.0.1:1/none".to_owned()),
        _ => None,
    })
    .unwrap();
    let state = AppState::from_config(&cfg).unwrap();
    let app = vietqora_api::build_router(state, &[]);

    for uri in [
        "/api/v1/iqc/analytes",
        "/api/v1/iqc/chains",
        "/api/v1/iqc/violations",
    ] {
        let (status, _) = call(&app, "GET", uri, None, None).await;
        assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED, "{uri}");
        let (status, _) = call(&app, "GET", uri, Some("bad-token"), None).await;
        assert_eq!(status, axum::http::StatusCode::UNAUTHORIZED, "{uri}");
    }
}

