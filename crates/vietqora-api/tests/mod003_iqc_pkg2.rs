//! Kiểm thử tích hợp HTTP + PostgreSQL cho Gói 2A (`MOD-003 /iqc`):
//! - Tab 3: Six Sigma (`TEa = null`, `CV = 0`, `n < 20`), CUSUM, Youden Plot, OPSpecs.
//! - Chốt sổ tháng 3 bước (`preview`, `qa-check`, `lock`, `reopen`), bất biến sau chốt & `REOPEN_LOCKED_PERIOD`.
//! - Tab 4: CRUD lịch chạy IQC, tuân thủ lịch (`PASS/WARNING/REJECT/OVERDUE`), Hard-Lock
//!   (auto-reject, auto-overdue, manual), gỡ khóa chuẩn (`PASS_RERUN` / `CAPA_LINKED`) & khẩn cấp (`EMERGENCY_UNLOCK_HARDLOCK`).
//! - Tách chiết mẫu nội kiểm (`D1..Dn` / `A1..An`), tranh chấp tiêu thụ cùng 1 ống (`tokio::join!`),
//!   phiếu định tính Vạch C/T, duyệt, mở SKPH (`/capa`), RBAC 3 lớp (`403`), IDOR chéo tenant (`404`),
//!   Zero-PII & Audit Hash Chain (`VALID`).

use axum::Router;
use axum::body::{Body, to_bytes};
use axum::http::{Method, Request, StatusCode, header};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use vietqora_api::{AppState, Config, build_router};

const BASE: &str = "/api/v1/iqc";

fn test_env() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("cấu hình Supabase cục bộ");
    let state = AppState::from_config(&cfg).unwrap();
    let app = build_router(state.clone(), &cfg.cors_allowed_origins);
    (app, state)
}

async fn request(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let req = if body.is_null() {
        builder.body(Body::empty())
    } else {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
    }
    .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 2 * 1024 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn login(app: &Router, user: &str) -> String {
    let (status, body) = request(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        json!({ "identifier": user, "password": "VietqoraDemo#2026" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {user}: {body}");
    body["data"]["access_token"].as_str().unwrap().into()
}

fn vietnam_today() -> NaiveDate {
    (Utc::now() + Duration::hours(7)).date_naive()
}

fn local_midnight(day: NaiveDate) -> DateTime<Utc> {
    day.and_hms_opt(0, 0, 0).unwrap().and_utc() - Duration::hours(7)
}

fn prev_month_first_day() -> NaiveDate {
    vietnam_today()
        .with_day(1)
        .unwrap()
        .pred_opt()
        .unwrap()
        .with_day(1)
        .unwrap()
}

struct QuantFixture {
    tenant: Uuid,
    equipment: Uuid,
    test: Uuid,
    lots: [Uuid; 2],
    chains: [Uuid; 2],
    department: String,
}

async fn seed_quant_fixture(
    state: &AppState,
    employee_code: &str,
    tea_percent: Option<f64>,
    effective_from: NaiveDate,
    target_mean: f64,
    target_sd: f64,
) -> QuantFixture {
    let tenant: Uuid =
        sqlx::query_scalar("SELECT tenant_id FROM public.users WHERE employee_code = $1")
            .bind(employee_code)
            .fetch_one(&state.db)
            .await
            .unwrap();
    let equipment = Uuid::new_v4();
    let test = Uuid::new_v4();
    let tag = &test.simple().to_string()[..10];
    let department = format!("P2-{tag}");
    let code = format!("P2-{tag}");
    let expiry = vietnam_today() + Duration::days(180);

    let mut tx = state.db.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO public.equipment (id, tenant_id, code, name, department, group_type)
         VALUES ($1,$2,$3,'Máy IQC Gói 2A',$4,'MAIN_ANALYZER')",
    )
    .bind(equipment)
    .bind(tenant)
    .bind(&code)
    .bind(&department)
    .execute(&mut *tx)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO public.test_catalogs (id, tenant_id, code, name, department, data_type, unit, tea_percent)
         VALUES ($1,$2,$3,'Glucose IQC',$4,'QUANT','mmol/L',$5)",
    )
    .bind(test)
    .bind(tenant)
    .bind(&code)
    .bind(&department)
    .bind(tea_percent)
    .execute(&mut *tx)
    .await
    .unwrap();

    let mut lots = [Uuid::nil(); 2];
    let mut chains = [Uuid::nil(); 2];
    for idx in 0..2i16 {
        let lot: Uuid = sqlx::query_scalar(
            "INSERT INTO public.qc_lots (tenant_id, lot_number, name, department, level, closed_expiry_date)
             VALUES ($1,$2,'Lô QC Gói 2A',$3,$4,$5) RETURNING id",
        )
        .bind(tenant)
        .bind(format!("{code}-L{}", idx + 1))
        .bind(&department)
        .bind(format!("L{}", idx + 1))
        .bind(expiry)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        lots[idx as usize] = lot;

        let chain: Uuid = sqlx::query_scalar(
            "INSERT INTO public.iqc_chains (tenant_id, equipment_id, test_id, qc_lot_id, level_no)
             VALUES ($1,$2,$3,$4,$5) RETURNING id",
        )
        .bind(tenant)
        .bind(equipment)
        .bind(test)
        .bind(lot)
        .bind(idx + 1)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        chains[idx as usize] = chain;

        sqlx::query(
            "INSERT INTO public.iqc_control_limits (tenant_id, chain_id, target_mean, target_sd, effective_from)
             VALUES ($1,$2,$3,$4,$5)",
        )
        .bind(tenant)
        .bind(chain)
        .bind(target_mean)
        .bind(target_sd)
        .bind(effective_from)
        .execute(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();

    QuantFixture {
        tenant,
        equipment,
        test,
        lots,
        chains,
        department,
    }
}

async fn post_run(
    app: &Router,
    token: &str,
    when: DateTime<Utc>,
    points: Value,
) -> (StatusCode, Value) {
    request(
        app,
        Method::POST,
        &format!("{BASE}/runs"),
        Some(token),
        json!({
            "measured_at": when,
            "points": points,
            "across_level": true,
        }),
    )
    .await
}

async fn assert_audit_chain_valid(app: &Router, admin_token: &str) {
    let (st, body) = request(
        app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(admin_token),
        json!({}),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "verify-chain lỗi: {body}");
    assert_eq!(body["data"]["status"], "VALID", "hash chain: {body}");
}

// =============================================================================
// 1) Tab 3 Analytics: Six Sigma (TEa=null, CV=0, n<20), CUSUM, Youden, OPSpecs & IDOR
// =============================================================================

#[tokio::test]
async fn iqc_pkg2_analytics_six_sigma_cusum_youden_opspecs_and_idor() {
    let (app, state) = test_env();
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    let admin_b = login(&app, "LABB-ADM").await;

    let day = prev_month_first_day();
    let period_ym = format!("{:04}-{:02}", day.year(), day.month());
    let start = local_midnight(day) + Duration::hours(8);

    // 1. Chuỗi chuẩn (TEa = 10%, Mean = 100, SD = 2)
    let f_std = seed_quant_fixture(&state, "LABA-ADM", Some(10.0), day, 100.0, 2.0).await;
    // 2. Chuỗi thiếu TEa (TEa = NULL)
    let f_no_tea = seed_quant_fixture(&state, "LABA-ADM", None, day, 100.0, 2.0).await;
    // 3. Chuỗi CV = 0 (các điểm giống hệt nhau)
    let f_zero_cv = seed_quant_fixture(&state, "LABA-ADM", Some(10.0), day, 100.0, 2.0).await;
    // 4. Chuỗi Tenant B để kiểm chứng IDOR hỗn hợp
    let f_b = seed_quant_fixture(&state, "LABB-ADM", Some(10.0), day, 100.0, 2.0).await;

    // Ghi 6 lượt chuẩn (có cặp L1+L2 cùng batch cho Youden và drift dương cho CUSUM)
    let vals_l1 = [101.0, 102.0, 103.0, 103.0, 103.5, 103.5];
    let vals_l2 = [100.5, 101.5, 102.5, 102.0, 102.5, 103.0];
    let mut last_run_id = Uuid::nil();
    for (i, (&v1, &v2)) in vals_l1.iter().zip(&vals_l2).enumerate() {
        let (st, body) = post_run(
            &app,
            &staff,
            start + Duration::hours((i as i64) * 3),
            json!([
                { "chain_id": f_std.chains[0], "value": v1 },
                { "chain_id": f_std.chains[1], "value": v2 },
            ]),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "seed std run {i}: {body}");
        last_run_id = Uuid::parse_str(body["data"]["points"][0]["id"].as_str().unwrap()).unwrap();
    }

    // Thêm 1 điểm ngoại lai rồi đánh dấu is_excluded = true để chắc chắn analytics bỏ qua
    let (st, excl_body) = post_run(
        &app,
        &staff,
        start + Duration::hours(40),
        json!([{ "chain_id": f_std.chains[0], "value": 999.0 }]),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "seed excluded run: {excl_body}");
    let excl_id = Uuid::parse_str(excl_body["data"]["points"][0]["id"].as_str().unwrap()).unwrap();
    sqlx::query("UPDATE public.iqc_runs SET is_excluded = true WHERE tenant_id = $1 AND id = $2")
        .bind(f_std.tenant)
        .bind(excl_id)
        .execute(&state.db)
        .await
        .unwrap();
    assert_ne!(last_run_id, excl_id);

    // Ghi 3 điểm cho chuỗi thiếu TEa
    for (i, v) in [99.0, 100.5, 101.0].into_iter().enumerate() {
        let (st, body) = post_run(
            &app,
            &staff,
            start + Duration::hours(i as i64),
            json!([{ "chain_id": f_no_tea.chains[0], "value": v }]),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "seed no_tea: {body}");
    }

    // Ghi 3 điểm giống hệt nhau (100.0) cho chuỗi CV = 0
    for i in 0..3 {
        let (st, body) = post_run(
            &app,
            &staff,
            start + Duration::hours(i),
            json!([{ "chain_id": f_zero_cv.chains[0], "value": 100.0 }]),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "seed zero_cv: {body}");
    }

    // BH-8: period_ym chứa dấu '+' ("2026-+1") phải bị chặn 422
    let (st, _) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/six-sigma?period_ym=2026-%2B1&chain_id={}",
            f_std.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Six Sigma — VIEWER đọc được chuỗi chuẩn
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/six-sigma?period_ym={period_ym}&chain_id={}",
            f_std.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "six-sigma std: {body}");
    let item = &body["data"]["items"][0];
    assert_eq!(item["n"], 6);
    assert_eq!(item["n_excluded"], 1);
    assert_eq!(item["low_n_warning"], true);
    assert_eq!(item["recommendation"]["confidence"], "PROVISIONAL");
    let sigma = item["sigma"].as_f64().expect("sigma phải là số hữu hạn");
    assert!(sigma.is_finite());
    assert!(item["sigma_reason"].is_null());

    // Six Sigma — TEa = null -> sigma: null + sigma_reason = MISSING_TEA
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/six-sigma?period_ym={period_ym}&chain_id={}",
            f_no_tea.chains[0]
        ),
        Some(&staff),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "six-sigma missing tea: {body}");
    let item = &body["data"]["items"][0];
    assert!(item["sigma"].is_null());
    assert_eq!(item["sigma_reason"], "MISSING_TEA");
    assert_eq!(item["recommendation"]["missing_input"], true);

    // Six Sigma — CV = 0 -> sigma: null + sigma_reason = ZERO_CV
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/six-sigma?period_ym={period_ym}&chain_id={}",
            f_zero_cv.chains[0]
        ),
        Some(&staff),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "six-sigma zero cv: {body}");
    let item = &body["data"]["items"][0];
    assert_eq!(item["cv_percent"], 0.0);
    assert!(item["sigma"].is_null());
    assert_eq!(item["sigma_reason"], "ZERO_CV");

    // CUSUM — chuỗi có drift dương -> phát tín hiệu CUSUM_POS_SHIFT
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/cusum?chain_id={}&period_ym={period_ym}&k=0.5&h=2.7",
            f_std.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "cusum: {body}");
    assert_eq!(body["data"]["total_points"], 6);
    assert_eq!(body["data"]["has_signal"], true);
    assert!(body["data"]["pos_shift_count"].as_u64().unwrap() >= 1);

    // CUSUM với h <= 0 -> 422
    let (st, _) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/cusum?chain_id={}&period_ym={period_ym}&h=0",
            f_std.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Youden Plot — ghép cặp 6 lượt cùng batch
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/youden?chain_x_id={}&chain_y_id={}&period_ym={period_ym}&pairing=BATCH",
            f_std.chains[0], f_std.chains[1]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "youden: {body}");
    assert_eq!(body["data"]["summary"]["total_pairs"], 6);
    assert_eq!(body["data"]["points"][0]["pair_mode"], "BATCH");

    // Youden Plot — IDOR hỗn hợp (1 chuỗi Lab A + 1 chuỗi Lab B) -> 404
    let (st, _) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/youden?chain_x_id={}&chain_y_id={}&period_ym={period_ym}",
            f_std.chains[0], f_b.chains[0]
        ),
        Some(&staff),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND, "mixed IDOR Youden phải trả 404");

    // OPSpecs — chuỗi chuẩn có điểm vận hành + 4 đường sigma
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/opspecs?chain_id={}&period_ym={period_ym}",
            f_std.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "opspecs std: {body}");
    assert!(
        body["data"]["operating_point"]["sigma"]
            .as_f64()
            .unwrap()
            .is_finite()
    );
    assert_eq!(body["data"]["sigma_lines"].as_array().unwrap().len(), 4);
    assert_eq!(body["data"]["axis_cv_max"], 5.0);
    assert_eq!(body["data"]["axis_bias_max"], 10.0);

    // OPSpecs — chuỗi TEa = null không crash, operating_point = null
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/opspecs?chain_id={}&period_ym={period_ym}",
            f_no_tea.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "opspecs no_tea: {body}");
    assert!(body["data"]["operating_point"].is_null());
    assert_eq!(body["data"]["sigma_reason"], "MISSING_TEA");

    // Six Sigma — lọc theo equipment_id + test_id + qc_lot_id và chặn IDOR theo test_id/qc_lot_id
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/analytics/six-sigma?period_ym={period_ym}&equipment_id={}&test_id={}&qc_lot_id={}",
            f_std.equipment, f_std.test, f_std.lots[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "six-sigma filter: {body}");
    assert_eq!(body["data"]["items"].as_array().unwrap().len(), 1);

    // IDOR chéo tenant: Lab B gọi analytics cho chain/test/lot Lab A -> 404
    for uri in [
        format!("{BASE}/analytics/six-sigma?chain_id={}", f_std.chains[0]),
        format!("{BASE}/analytics/six-sigma?test_id={}", f_std.test),
        format!("{BASE}/analytics/six-sigma?qc_lot_id={}", f_std.lots[0]),
        format!("{BASE}/analytics/cusum?chain_id={}", f_std.chains[0]),
        format!("{BASE}/analytics/opspecs?chain_id={}", f_std.chains[0]),
    ] {
        let (st, _) = request(&app, Method::GET, &uri, Some(&admin_b), Value::Null).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "cross-tenant {uri} phải trả 404");
    }
}

// =============================================================================
// 2) Chốt sổ tháng 3 bước, chặn ghi đè sau chốt & mở lại kỳ (`REOPEN_LOCKED_PERIOD`)
// =============================================================================

#[tokio::test]
async fn iqc_pkg2_monthly_lock_reopen_rbac_and_immutability() {
    let (app, state) = test_env();
    let admin = login(&app, "LABA-ADM").await;
    let tk = login(&app, "LABA-TK").await;
    let qa = login(&app, "LABA-QA").await;
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    let admin_b = login(&app, "LABB-ADM").await;

    let day = prev_month_first_day();
    let period_ym = format!("{:04}-{:02}", day.year(), day.month());
    let start = local_midnight(day) + Duration::hours(9);

    let f = seed_quant_fixture(&state, "LABA-ADM", Some(10.0), day, 100.0, 2.0).await;

    let mut run_id = Uuid::nil();
    for (i, v) in [99.5, 100.5, 100.0].into_iter().enumerate() {
        let (st, body) = post_run(
            &app,
            &staff,
            start + Duration::hours((i as i64) * 2),
            json!([{ "chain_id": f.chains[0], "value": v }]),
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "seed run: {body}");
        run_id = Uuid::parse_str(body["data"]["points"][0]["id"].as_str().unwrap()).unwrap();
    }

    // Preview (VIEWER đọc được)
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/months/preview?department={}&period_ym={period_ym}",
            f.department
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "months preview: {body}");
    assert_eq!(body["data"]["lock_status"], "OPEN");
    assert_eq!(body["data"]["summary"]["total_runs"], 3);

    // RBAC: VIEWER & LAB_STAFF bị 403 trên qa-check / lock / reopen
    for token in [&viewer, &staff] {
        for ep in ["qa-check", "lock"] {
            let (st, _) = request(
                &app,
                Method::POST,
                &format!("{BASE}/months/{ep}"),
                Some(token),
                json!({ "department": f.department, "period_ym": period_ym }),
            )
            .await;
            assert_eq!(st, StatusCode::FORBIDDEN, "RBAC {ep}");
        }
        let (st, _) = request(
            &app,
            Method::POST,
            &format!("{BASE}/months/reopen"),
            Some(token),
            json!({
                "department": f.department,
                "period_ym": period_ym,
                "reason": "Khong co quyen mo lai"
            }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN, "RBAC reopen");
    }

    // Zero-PII: lock_note chứa PID| -> 422
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/months/lock"),
        Some(&qa),
        json!({
            "department": f.department,
            "period_ym": period_ym,
            "lock_note": "PID|123456|NGUYEN VAN A"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Bước 1: QA rà soát
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/months/qa-check"),
        Some(&qa),
        json!({
            "department": f.department,
            "period_ym": period_ym,
            "note": "QA da kiem tra du lieu thang"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "qa-check: {body}");
    assert_eq!(body["data"]["lock_record"]["status"], "OPEN");
    assert!(body["data"]["lock_record"]["qa_checked_at"].is_string());

    // Bước 2: Chốt sổ tháng nguyên tử
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/months/lock"),
        Some(&qa),
        json!({
            "department": f.department,
            "period_ym": period_ym,
            "lock_note": "Chot so cuoi thang dat chuan ISO 15189"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "lock month: {body}");
    assert_eq!(body["data"]["lock_record"]["status"], "LOCKED");
    let hash = body["data"]["lock_record"]["integrity_hash"]
        .as_str()
        .unwrap();
    assert_eq!(hash.len(), 64);
    assert_eq!(body["data"]["affected_runs_count"], 3);

    // Chốt sổ lần 2 -> 409 RECORD_LOCKED
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/months/lock"),
        Some(&qa),
        json!({ "department": f.department, "period_ym": period_ym }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Chặn ghi mới điểm IQC vào kỳ đã chốt sổ -> 409
    let (st, body) = post_run(
        &app,
        &staff,
        start + Duration::hours(24),
        json!([{ "chain_id": f.chains[0], "value": 100.2 }]),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "ghi run sau chot so: {body}");

    // Chặn sửa ghi chú điểm IQC đã chốt sổ -> 409
    let (st, body) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/runs/{run_id}"),
        Some(&qa),
        json!({ "corrective_note": "Co tinh sua sau chot so" }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT, "sua note sau chot so: {body}");

    // H5: Chặn tạo phiếu IQC định tính thuộc kỳ tháng đã chốt sổ -> 409 RECORD_LOCKED
    let (st, qual_locked_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative"),
        Some(&staff),
        json!({
            "performed_date": day,
            "department": f.department,
            "reagent_name": "Rapid Kit",
            "reagent_lot": "LOT-LK",
            "reagent_expiry_date": vietnam_today() + Duration::days(60),
            "control_source": "Mẫu chứng nội kiểm",
            "readings": [{
                "control_type": "POSITIVE",
                "control_line_c": "PRESENT",
                "test_line_t": "POSITIVE",
                "observed_result": "Dương tính",
                "is_pass": true
            }]
        }),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CONFLICT,
        "tạo phiếu định tính trong tháng đã chốt sổ phải bị chặn 409: {qual_locked_body}"
    );

    // Mở lại kỳ: LABA-QA không có cờ REOPEN_LOCKED_PERIOD -> 403
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/months/reopen"),
        Some(&qa),
        json!({
            "department": f.department,
            "period_ym": period_ym,
            "reason": "QA thu mo lai khi khong co co quyen"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Cross-tenant: Lab B không thấy hồ sơ chốt sổ của Lab A -> 404
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/months/reopen"),
        Some(&admin_b),
        json!({
            "department": f.department,
            "period_ym": period_ym,
            "reason": "Lab B co mo ky cua Lab A"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Mở lại kỳ bằng LABA-TK (có cờ REOPEN_LOCKED_PERIOD) -> 200
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/months/reopen"),
        Some(&tk),
        json!({
            "department": f.department,
            "period_ym": period_ym,
            "reason": "Bo sung giai trinh khac phuc theo bien ban hop chat luong"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "reopen: {body}");
    assert_eq!(body["data"]["lock_record"]["status"], "REOPENED");
    assert_eq!(body["data"]["affected_runs_count"], 3);

    // Sau khi mở lại, sửa ghi chú điểm IQC thành công
    let (st, body) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/runs/{run_id}"),
        Some(&qa),
        json!({ "corrective_note": "Da bo sung ghi chu sau khi mo lai ky" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "update note after reopen: {body}");

    // Tra cứu danh sách chốt sổ tháng
    let (st, body) = request(
        &app,
        Method::GET,
        &format!("{BASE}/months/locks?department={}", f.department),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "list locks: {body}");
    assert_eq!(body["data"]["items"].as_array().unwrap().len(), 1);

    assert_audit_chain_valid(&app, &admin).await;
}

// =============================================================================
// 3) Tab 4: Lịch chạy IQC, tuân thủ lịch & Hard-Lock (auto-reject, overdue, manual, unlock)
// =============================================================================

// Tuần tự hóa các test chạm vào chính sách Hard-Lock singleton của tenant LABA
static HARD_LOCK_POLICY_TEST_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

#[tokio::test]
async fn iqc_pkg2_schedules_compliance_and_hard_lock_lifecycle() {
    let _policy_guard = HARD_LOCK_POLICY_TEST_LOCK.lock().await;
    let (app, state) = test_env();
    let admin = login(&app, "LABA-ADM").await;
    // Đảm bảo chính sách Hard-Lock của LABA đang bật (no-op nếu đã bật)
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/hard-locks/policy"),
        Some(&admin),
        json!({ "enabled": true }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    let tk = login(&app, "LABA-TK").await;
    let qa = login(&app, "LABA-QA").await;
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    let admin_b = login(&app, "LABB-ADM").await;

    let today = vietnam_today();
    let effective_from = today - Duration::days(1);
    let f = seed_quant_fixture(&state, "LABA-ADM", Some(10.0), effective_from, 100.0, 2.0).await;
    let f_b = seed_quant_fixture(&state, "LABB-ADM", Some(10.0), effective_from, 100.0, 2.0).await;

    // RBAC: VIEWER & LAB_STAFF không được tạo lịch (403)
    for token in [&viewer, &staff] {
        let (st, _) = request(
            &app,
            Method::POST,
            &format!("{BASE}/schedules"),
            Some(token),
            json!({ "chain_id": f.chains[0] }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }

    // IDOR: Lab A không thể tạo lịch cho chain Lab B -> 404
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/schedules"),
        Some(&qa),
        json!({ "chain_id": f_b.chains[0] }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    // Tạo lịch chạy cho chains[0] bật auto_lock_on_reject & auto_lock_on_overdue
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/schedules"),
        Some(&qa),
        json!({
            "chain_id": f.chains[0],
            "frequency": "DAILY",
            "shift_rule": { "shifts": ["00:00"] },
            "grace_minutes": 0,
            "hard_lock_enabled": true,
            "auto_lock_on_reject": true,
            "auto_lock_on_overdue": true,
            "notes": "Lich chay IQC bat buoc dau ca"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create schedule: {body}");
    let schedule_id = Uuid::parse_str(body["data"]["id"].as_str().unwrap()).unwrap();

    // Tạo trùng lịch trên cùng chain -> 409
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/schedules"),
        Some(&qa),
        json!({ "chain_id": f.chains[0] }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Kiểm tra compliance -> OVERDUE vì chưa chạy hôm nay sau 00:01 (grace=0)
    let (st, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/schedules/compliance?on={today}&equipment_id={}",
            f.equipment
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "compliance: {body}");
    assert_eq!(body["data"]["items"][0]["compliance_status"], "OVERDUE");

    // Đánh giá quá hạn -> tự động Hard-Lock (LOCKED_AUTO_OVERDUE)
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-locks/evaluate-overdue"),
        Some(&qa),
        json!({ "on": today, "schedule_id": schedule_id }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "evaluate-overdue: {body}");
    assert_eq!(body["data"]["locked_count"], 1);
    assert_eq!(
        body["data"]["events"][0]["event_type"],
        "LOCKED_AUTO_OVERDUE"
    );

    // Đang Hard-Lock -> không được tắt lịch hoặc xóa lịch (409)
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/schedules/{schedule_id}"),
        Some(&qa),
        json!({ "is_active": false }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    let (st, _) = request(
        &app,
        Method::DELETE,
        &format!("{BASE}/schedules/{schedule_id}"),
        Some(&qa),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Gỡ khóa chuẩn khi chưa có PASS rerun hoặc CAPA -> 409
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "mode": "STANDARD",
            "reason": "Thu go khoa khi chua khac phuc"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Gỡ khẩn cấp bởi LABA-TK (không có EMERGENCY_UNLOCK_HARDLOCK) -> 403
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&tk),
        json!({
            "schedule_id": schedule_id,
            "mode": "EMERGENCY",
            "reason": "Truong khoa khong co co EMERGENCY_UNLOCK_HARDLOCK"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // Gỡ khẩn cấp bởi LABA-QA (có EMERGENCY_UNLOCK_HARDLOCK) -> 200
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "mode": "EMERGENCY",
            "reason": "Ca cap cuu can mo khoa khan cap co kiem soat QA"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "emergency unlock: {body}");
    assert_eq!(body["data"]["schedule"]["hard_lock_active"], false);
    assert_eq!(body["data"]["event"]["event_type"], "UNLOCKED_EMERGENCY");

    // Tự động Hard-Lock khi KTV nhập điểm vi phạm REJECT (1-3s: 108.0 -> Z = +4.0)
    let reject_time = Utc::now() - Duration::minutes(5);
    let (st, rej_body) = post_run(
        &app,
        &staff,
        reject_time,
        json!([{ "chain_id": f.chains[0], "value": 108.0 }]),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "reject run: {rej_body}");
    assert_eq!(rej_body["data"]["status"], "REJECT");
    let reject_run_id =
        Uuid::parse_str(rej_body["data"]["points"][0]["id"].as_str().unwrap()).unwrap();

    // Kiểm tra Hard-Lock đã tự kích hoạt
    let (st, hl_body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/hard-locks?chain_id={}&only_active=true",
            f.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "list hard-locks: {hl_body}");
    assert_eq!(hl_body["data"]["active_count"], 1);
    assert_eq!(hl_body["data"]["locks"][0]["hard_lock_trigger"], "REJECT");
    assert_eq!(
        hl_body["data"]["locks"][0]["hard_lock_run_id"],
        reject_run_id.to_string()
    );

    // Chạy lại lượt PASS sau thời điểm khóa (Utc::now() sau 15ms, không vượt thời điểm hiện tại)
    tokio::time::sleep(std::time::Duration::from_millis(15)).await;
    let pass_time = Utc::now();
    let (st, pass_body) = post_run(
        &app,
        &staff,
        pass_time,
        json!([{ "chain_id": f.chains[0], "value": 100.2 }]),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "pass rerun: {pass_body}");
    assert_eq!(pass_body["data"]["status"], "PASS");
    let pass_run_id =
        Uuid::parse_str(pass_body["data"]["points"][0]["id"].as_str().unwrap()).unwrap();

    // Gỡ Hard-Lock chuẩn với lượt chạy lại PASS -> 200
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&tk),
        json!({
            "schedule_id": schedule_id,
            "mode": "STANDARD",
            "resolution_run_id": pass_run_id,
            "reason": "Da hieu chuan lai may va chay lai IQC dat PASS"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "standard unlock PASS_RERUN: {body}");
    assert_eq!(body["data"]["schedule"]["hard_lock_active"], false);
    assert_eq!(body["data"]["schedule"]["last_unlock_mode"], "PASS_RERUN");
    assert_eq!(body["data"]["event"]["event_type"], "UNLOCKED_PASS_RERUN");

    // Khóa thủ công + kiểm tra H1 (chặn CAPA cũ tạo trước khóa) & gỡ bằng SKPH mới tạo sau khóa (CAPA_LINKED)
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-locks/lock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "reason": "Khoa thu cong de kiem tra bao tri sau vi pham"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "manual lock: {body}");
    assert_eq!(body["data"]["event"]["event_type"], "LOCKED_MANUAL");

    tokio::time::sleep(std::time::Duration::from_millis(15)).await;
    let (st, capa_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/{reject_run_id}/capa"),
        Some(&staff),
        Value::Null,
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "create capa from reject: {capa_body}"
    );
    let capa_id = Uuid::parse_str(capa_body["data"]["id"].as_str().unwrap()).unwrap();

    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "mode": "STANDARD",
            "capa_ticket_id": capa_id,
            "reason": "Da mo phieu SKPH va phe duyet phuong an khac phuc"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "unlock CAPA_LINKED: {body}");
    assert_eq!(body["data"]["schedule"]["last_unlock_mode"], "CAPA_LINKED");
    assert_eq!(body["data"]["event"]["event_type"], "UNLOCKED_CAPA");

    // H1 regression: Khóa thủ công lần nữa -> không được tái sử dụng phiếu CAPA đã tiêu thụ (409)
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-locks/lock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "reason": "Khoa lan 2 kiem chung chan tai su dung SKPH cu"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "mode": "STANDARD",
            "capa_ticket_id": capa_id,
            "reason": "Co dung lai SKPH cu da tieu thu"
        }),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CONFLICT,
        "không được tái sử dụng SKPH cũ để gỡ khóa"
    );

    // Gỡ khẩn cấp để kết thúc sạch trạng thái khóa
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "mode": "EMERGENCY",
            "reason": "Ket thuc kiem thu khoa thu cong lan 2"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Lịch đã có lịch sử Hard-Lock không thể xóa cứng (409)
    let (st, _) = request(
        &app,
        Method::DELETE,
        &format!("{BASE}/schedules/{schedule_id}"),
        Some(&admin),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Lịch mới chưa có lịch sử Hard-Lock thì xóa được (200)
    let (st, s2_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/schedules"),
        Some(&qa),
        json!({ "chain_id": f.chains[1], "frequency": "WEEKLY" }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let s2_id = s2_body["data"]["id"].as_str().unwrap();
    let (st, _) = request(
        &app,
        Method::DELETE,
        &format!("{BASE}/schedules/{s2_id}"),
        Some(&qa),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Cross-tenant IDOR: Lab B không thể đọc/sửa/gỡ khóa lịch Lab A -> 404
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/schedules/{schedule_id}"),
        Some(&admin_b),
        json!({ "grace_minutes": 15 }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&admin_b),
        json!({
            "schedule_id": schedule_id,
            "mode": "EMERGENCY",
            "reason": "Lab B co go khoa Lab A"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);

    assert_audit_chain_valid(&app, &admin).await;
}

// =============================================================================
// 4) Tách chiết mẫu nội kiểm (D1..Dn / A1..An), race condition tiêu thụ ống & Định tính Vạch C/T
// =============================================================================

#[tokio::test]
async fn iqc_pkg2_aliquoting_race_condition_and_qualitative_ct_capa() {
    let (app, _state) = test_env();
    let admin = login(&app, "LABA-ADM").await;
    let qa = login(&app, "LABA-QA").await;
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    let admin_b = login(&app, "LABB-ADM").await;

    let today = vietnam_today();
    let expiry = today + Duration::days(90);
    let tag = &Uuid::new_v4().simple().to_string()[..8];
    let pos_sample = format!("EQA26P-{tag}");
    let neg_sample = format!("EQA26N-{tag}");

    // VIEWER bị 403 khi tạo đợt tách chiết
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/aliquot-batches"),
        Some(&viewer),
        json!({
            "eqa_provider": "VEQAS",
            "eqa_round_code": "R1",
            "retest_reagent_name": "SD Bioline HBsAg",
            "aliquot_date": today
        }),
    )
    .await;
    assert_eq!(st, StatusCode::FORBIDDEN);

    // KTV tạo đợt tách chiết với bảng đối chiếu & thông số quy trình động
    let (st, body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/aliquot-batches"),
        Some(&staff),
        json!({
            "source_type": "EQA_SAMPLE",
            "eqa_provider": "Trung tâm Kiểm chuẩn TP.HCM",
            "eqa_round_code": format!("EQA-2026-{tag}"),
            "eqa_result_date": today,
            "retest_reagent_name": "SD Bioline HBsAg Rapid",
            "retest_reagent_lot": "HBS-LOT-26",
            "retest_reagent_expiry": expiry,
            "aliquot_date": today,
            "expiry_date": expiry,
            "department": "MIEN_DICH",
            "centrifuge_rpm": 3000,
            "centrifuge_minutes": 10.5,
            "aliquot_volume_ul": 250.0,
            "storage_temp_c": -20.0,
            "process_notes": "Ly tâm 3000 rpm, tách ống 250 uL",
            "comparisons": [
                {
                    "eqa_sample_code": pos_sample,
                    "sample_role": "POSITIVE",
                    "provider_result": "Dương tính",
                    "retest_result": "Dương tính",
                    "is_concordant": true,
                    "positive_tube_count": 2,
                    "negative_tube_count": 0
                },
                {
                    "eqa_sample_code": neg_sample,
                    "sample_role": "NEGATIVE",
                    "provider_result": "Âm tính",
                    "retest_result": "Âm tính",
                    "is_concordant": true,
                    "positive_tube_count": 0,
                    "negative_tube_count": 2
                }
            ]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create aliquot batch: {body}");
    let batch_id = Uuid::parse_str(body["data"]["batch"]["id"].as_str().unwrap()).unwrap();
    assert_eq!(body["data"]["comparisons"].as_array().unwrap().len(), 2);

    // Sinh mã ống lần 1 (tự lấy theo positive_tube_count/negative_tube_count -> D1..D2 & A1..A2)
    let (st, gen1) = request(
        &app,
        Method::POST,
        &format!("{BASE}/aliquot-batches/{batch_id}/generate-tubes"),
        Some(&staff),
        json!({}),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "generate tubes #1: {gen1}");
    assert_eq!(gen1["data"]["generated_count"], 4);
    let tubes1 = gen1["data"]["tubes"].as_array().unwrap();
    let codes1: Vec<&str> = tubes1
        .iter()
        .map(|t| t["tube_code"].as_str().unwrap())
        .collect();
    assert!(codes1.contains(&format!("{pos_sample}/D1").as_str()));
    assert!(codes1.contains(&format!("{pos_sample}/D2").as_str()));
    assert!(codes1.contains(&format!("{neg_sample}/A1").as_str()));
    assert!(codes1.contains(&format!("{neg_sample}/A2").as_str()));

    let pos_tube_1 = tubes1
        .iter()
        .find(|t| t["tube_code"] == format!("{pos_sample}/D1"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let neg_tube_1 = tubes1
        .iter()
        .find(|t| t["tube_code"] == format!("{neg_sample}/A1"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let pos_tube_2 = tubes1
        .iter()
        .find(|t| t["tube_code"] == format!("{pos_sample}/D2"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // Sinh tiếp ống cho pos_sample -> phải nối tiếp D3 không trùng D1/D2
    let (st, gen2) = request(
        &app,
        Method::POST,
        &format!("{BASE}/aliquot-batches/{batch_id}/generate-tubes"),
        Some(&staff),
        json!({
            "items": [{
                "eqa_sample_code": pos_sample,
                "positive_count": 1,
                "negative_count": 0,
                "storage_location": "Tủ -20C / Khay B2"
            }]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "generate tubes #2: {gen2}");
    assert_eq!(
        gen2["data"]["tubes"][0]["tube_code"],
        format!("{pos_sample}/D3")
    );

    // RACE CONDITION: 2 phiếu định tính đồng thời tiêu thụ CÙNG 1 ống pos_tube_1 (tokio::join!)
    let make_qual_payload = |note: &str| {
        json!({
            "performed_date": today,
            "department": "MIEN_DICH",
            "reagent_name": "SD Bioline HBsAg Rapid",
            "reagent_lot": "HBS-LOT-26",
            "reagent_expiry_date": expiry,
            "control_source": "Mẫu ngoại kiểm tách chiết nội bộ",
            "positive_aliquot_tube_id": pos_tube_1,
            "notes": note,
            "readings": [
                {
                    "line_order": 1,
                    "control_type": "POSITIVE",
                    "control_line_c": "PRESENT",
                    "test_line_t": "POSITIVE",
                    "observed_result": "Dương tính",
                    "expected_result": "Dương tính",
                    "is_pass": true
                }
            ]
        })
    };

    let qual_uri = format!("{BASE}/qualitative");
    let (r1, r2) = tokio::join!(
        request(
            &app,
            Method::POST,
            &qual_uri,
            Some(&staff),
            make_qual_payload("Race request 1"),
        ),
        request(
            &app,
            Method::POST,
            &qual_uri,
            Some(&staff),
            make_qual_payload("Race request 2"),
        )
    );

    let statuses = [r1.0, r2.0];
    assert!(
        statuses.contains(&StatusCode::CREATED) && statuses.contains(&StatusCode::CONFLICT),
        "Chính xác 1 thành công (201) và 1 xung đột (409), nhận: {:?} / {:?}",
        r1,
        r2
    );
    let winner_body = if r1.0 == StatusCode::CREATED {
        r1.1
    } else {
        r2.1
    };
    let pass_record_id = winner_body["data"]["record"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        winner_body["data"]["record"]["positive_control_code"],
        format!("{pos_sample}/D1")
    );

    // Ống đã USED không thể hoàn về AVAILABLE (409)
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/aliquot-tubes/{pos_tube_1}/status"),
        Some(&staff),
        json!({ "status": "AVAILABLE" }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Ống chưa dùng có thể đánh dấu DISCARDED, nhưng sau DISCARDED không thể khôi phục AVAILABLE
    let (st, disc_body) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/aliquot-tubes/{pos_tube_2}/status"),
        Some(&staff),
        json!({ "status": "DISCARDED", "status_note": "Vỡ ống trong quá trình rã đông" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "discard tube: {disc_body}");
    assert_eq!(disc_body["data"]["status"], "DISCARDED");

    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/aliquot-tubes/{pos_tube_2}/status"),
        Some(&staff),
        json!({ "status": "AVAILABLE" }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // BH-1 regression: Sinh vượt trần > 200 ống hoặc tràn số u16 -> bị chặn sạch (422/400), không panic/DoS
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/aliquot-batches/{batch_id}/generate-tubes"),
        Some(&staff),
        json!({
            "items": [{
                "eqa_sample_code": pos_sample,
                "positive_count": 201,
                "negative_count": 0
            }]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // M1 regression: Không cho sửa mã chứng dương lệch ống tách chiết đã gắn trên phiếu DRAFT
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/qualitative/{pass_record_id}"),
        Some(&staff),
        json!({ "positive_control_code": "FAKE/999" }),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // M4 regression: Vạch thử T = INVALID không thể đánh is_pass = true -> 422
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative"),
        Some(&staff),
        json!({
            "performed_date": today,
            "department": "MIEN_DICH",
            "reagent_name": "Test Kit",
            "reagent_lot": "L1",
            "reagent_expiry_date": expiry,
            "control_source": "Mẫu chứng",
            "readings": [{
                "control_type": "POSITIVE",
                "control_line_c": "PRESENT",
                "test_line_t": "INVALID",
                "observed_result": "Vạch T lỗi",
                "is_pass": true
            }]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Kiểm tra Vạch C vắng mặt không thể đánh is_pass = true -> 422
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative"),
        Some(&staff),
        json!({
            "performed_date": today,
            "department": "MIEN_DICH",
            "reagent_name": "Test Kit",
            "reagent_lot": "L1",
            "reagent_expiry_date": expiry,
            "control_source": "Mẫu chứng",
            "readings": [{
                "control_type": "POSITIVE",
                "control_line_c": "ABSENT",
                "test_line_t": "NEGATIVE",
                "observed_result": "Không hợp lệ",
                "is_pass": true
            }]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Kiểm tra Zero-PII chặn chuỗi HL7 PID| -> 422
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative"),
        Some(&staff),
        json!({
            "performed_date": today,
            "department": "MIEN_DICH",
            "reagent_name": "Test Kit",
            "reagent_lot": "L1",
            "reagent_expiry_date": expiry,
            "control_source": "PID|987654|TRAN VAN B",
            "readings": [{
                "control_type": "NEGATIVE",
                "control_line_c": "PRESENT",
                "test_line_t": "NEGATIVE",
                "observed_result": "Âm tính",
                "is_pass": true
            }]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Không được mở SKPH cho phiếu PASS -> 409
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative/{pass_record_id}/capa"),
        Some(&staff),
        json!({}),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Tạo phiếu định tính FAIL (Vạch C vắng mặt) gắn ống chứng âm neg_tube_1
    let (st, fail_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative"),
        Some(&staff),
        json!({
            "performed_date": today,
            "department": "MIEN_DICH",
            "reagent_name": "SD Bioline HBsAg Rapid",
            "reagent_lot": "HBS-LOT-26",
            "reagent_expiry_date": expiry,
            "control_source": "Mẫu ngoại kiểm tách chiết nội bộ",
            "negative_aliquot_tube_id": neg_tube_1,
            "readings": [
                {
                    "line_order": 1,
                    "control_type": "NEGATIVE",
                    "control_line_c": "ABSENT",
                    "test_line_t": "INVALID",
                    "observed_result": "Mất vạch chứng C",
                    "expected_result": "Âm tính (C hiện)",
                    "is_pass": false
                }
            ]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create FAIL qual: {fail_body}");
    let fail_record_id = fail_body["data"]["record"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(fail_body["data"]["record"]["conclusion"], "FAIL");
    assert_eq!(fail_body["data"]["record"]["approval_status"], "DRAFT");

    // KTV & VIEWER không được duyệt phiếu định tính -> 403
    for token in [&staff, &viewer] {
        let (st, _) = request(
            &app,
            Method::POST,
            &format!("{BASE}/qualitative/{fail_record_id}/approve"),
            Some(token),
            json!({ "review_note": "Khong co quyen duyet" }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }

    // QA ký duyệt phiếu định tính -> 200 APPROVED
    let (st, appr_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative/{fail_record_id}/approve"),
        Some(&qa),
        json!({ "review_note": "Xac nhan khay test loi vach C, yeu cau mo SKPH" }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "approve qual: {appr_body}");
    assert_eq!(appr_body["data"]["record"]["approval_status"], "APPROVED");

    // Phiếu đã APPROVED không thể chỉnh sửa -> 409 RECORD_LOCKED
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/qualitative/{fail_record_id}"),
        Some(&qa),
        json!({ "notes": "Co sua sau khi duyet" }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // Mở nhanh SKPH từ phiếu APPROVED FAIL -> 201 Created, lần 2 idempotent -> 200 OK
    let (st, capa1) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative/{fail_record_id}/capa"),
        Some(&staff),
        json!({}),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "qual capa #1: {capa1}");
    assert_eq!(capa1["data"]["created"], true);
    let ticket_code = capa1["data"]["ticket_code"].as_str().unwrap().to_owned();

    let (st, capa2) = request(
        &app,
        Method::POST,
        &format!("{BASE}/qualitative/{fail_record_id}/capa"),
        Some(&staff),
        json!({}),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "qual capa #2 idempotent: {capa2}");
    assert_eq!(capa2["data"]["created"], false);
    assert_eq!(capa2["data"]["ticket_code"], ticket_code);

    // VIEWER đọc được danh sách & chi tiết đợt tách chiết, ống và phiếu định tính
    for uri in [
        format!("{BASE}/aliquot-batches"),
        format!("{BASE}/aliquot-batches/{batch_id}"),
        format!("{BASE}/aliquot-tubes?batch_id={batch_id}&only_usable=true"),
        format!("{BASE}/qualitative"),
        format!("{BASE}/qualitative/{fail_record_id}"),
    ] {
        let (st, _) = request(&app, Method::GET, &uri, Some(&viewer), Value::Null).await;
        assert_eq!(st, StatusCode::OK, "VIEWER read {uri}");
    }

    // IDOR chéo tenant: Lab B gọi vào tài nguyên tách chiết & định tính của Lab A -> 404
    for (method, uri, payload) in [
        (
            Method::GET,
            format!("{BASE}/aliquot-batches/{batch_id}"),
            Value::Null,
        ),
        (
            Method::GET,
            format!("{BASE}/aliquot-tubes?batch_id={batch_id}"),
            Value::Null,
        ),
        (
            Method::PATCH,
            format!("{BASE}/aliquot-tubes/{pos_tube_1}/status"),
            json!({ "status": "DISCARDED" }),
        ),
        (
            Method::GET,
            format!("{BASE}/qualitative/{fail_record_id}"),
            Value::Null,
        ),
        (
            Method::POST,
            format!("{BASE}/qualitative/{fail_record_id}/approve"),
            json!({}),
        ),
        (
            Method::POST,
            format!("{BASE}/qualitative"),
            json!({
                "performed_date": today,
                "reagent_name": "Kit B",
                "reagent_lot": "LB1",
                "reagent_expiry_date": expiry,
                "control_source": "Lab B co chiem ong Lab A",
                "negative_aliquot_tube_id": neg_tube_1,
                "readings": [{
                    "control_type": "NEGATIVE",
                    "control_line_c": "PRESENT",
                    "test_line_t": "NEGATIVE",
                    "observed_result": "Âm tính",
                    "is_pass": true
                }]
            }),
        ),
    ] {
        let (st, _) = request(&app, method, &uri, Some(&admin_b), payload).await;
        assert_eq!(st, StatusCode::NOT_FOUND, "cross-tenant {uri} phải trả 404");
    }

    assert_audit_chain_valid(&app, &admin).await;
}

// =============================================================================
// 5) Chính sách Bật/Tắt Khóa cứng (Hard-Lock) cấp Lab, Audit Hash Chain & RBAC
// =============================================================================

#[tokio::test]
async fn iqc_pkg2_hard_lock_tenant_policy_toggle_and_rbac() {
    let _policy_guard = HARD_LOCK_POLICY_TEST_LOCK.lock().await;
    let (app, state) = test_env();
    let admin = login(&app, "LABA-ADM").await;
    let qa = login(&app, "LABA-QA").await;
    let tk = login(&app, "LABA-TK").await;
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    let admin_b = login(&app, "LABB-ADM").await;

    let today = vietnam_today();
    let effective_from = today - Duration::days(1);
    let f = seed_quant_fixture(&state, "LABA-ADM", Some(10.0), effective_from, 100.0, 2.0).await;

    // 1) Tất cả vai trò đọc được policy mặc định (enabled = true)
    for token in [&admin, &qa, &tk, &staff, &viewer] {
        let (st, body) = request(
            &app,
            Method::GET,
            &format!("{BASE}/hard-locks/policy"),
            Some(token),
            Value::Null,
        )
        .await;
        assert_eq!(st, StatusCode::OK, "get policy: {body}");
        assert_eq!(body["data"]["enabled"], true);
    }

    // 2) LAB_STAFF & VIEWER bị chặn 403 khi cố cập nhật policy
    for token in [&staff, &viewer] {
        let (st, _) = request(
            &app,
            Method::PATCH,
            &format!("{BASE}/hard-locks/policy"),
            Some(token),
            json!({ "enabled": false, "reason": "Khong co quyen tat khoa cung" }),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }

    // 3) Zero-PII chặn chuỗi HL7 PID| -> 422
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/hard-locks/policy"),
        Some(&admin),
        json!({ "enabled": false, "reason": "PID|12345|NGUYEN VAN A" }),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // Tạo lịch bật cả auto_lock_on_reject & auto_lock_on_overdue + khóa thủ công 1 lần khi đang BẬT
    let (st, sched_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/schedules"),
        Some(&qa),
        json!({
            "chain_id": f.chains[0],
            "frequency": "DAILY",
            "shift_rule": { "shifts": ["00:00"] },
            "grace_minutes": 0,
            "hard_lock_enabled": true,
            "auto_lock_on_reject": true,
            "auto_lock_on_overdue": true
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create schedule: {sched_body}");
    let schedule_id = Uuid::parse_str(sched_body["data"]["id"].as_str().unwrap()).unwrap();

    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-locks/lock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "reason": "Khoa truoc khi tat chinh sach Hard-Lock toan Lab"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // 4) QA tắt chế độ Hard-Lock toàn Lab A -> 200 OK
    let (st, off_body) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/hard-locks/policy"),
        Some(&qa),
        json!({
            "enabled": false,
            "reason": "Tam tat khoa cung trong dot hieu chuan he thong"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "disable policy: {off_body}");
    assert_eq!(off_body["data"]["enabled"], false);
    assert_eq!(
        off_body["data"]["reason"],
        "Tam tat khoa cung trong dot hieu chuan he thong"
    );
    assert!(off_body["data"]["updated_at"].is_string());

    // Cô lập tenant: Lab B vẫn đang bật enabled = true
    let (st, b_policy) = request(
        &app,
        Method::GET,
        &format!("{BASE}/hard-locks/policy"),
        Some(&admin_b),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(b_policy["data"]["enabled"], true);

    // 5) Khi đang TẮT: lịch sử khóa cũ vẫn còn & vẫn gỡ được kênh đang khóa từ trước
    let (st, hl_before) = request(
        &app,
        Method::GET,
        &format!("{BASE}/hard-locks?chain_id={}", f.chains[0]),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(hl_before["data"]["active_count"], 1);
    assert!(
        !hl_before["data"]["recent_events"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let (st, ul_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-lock/unlock"),
        Some(&qa),
        json!({
            "schedule_id": schedule_id,
            "mode": "EMERGENCY",
            "reason": "Go kenh dang khoa tu truoc khi Hard-Lock dang tat"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "unlock while disabled: {ul_body}");
    assert_eq!(ul_body["data"]["schedule"]["hard_lock_active"], false);

    // 6) Khi đang TẮT: khóa thủ công trả 409 Conflict
    let (st, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-locks/lock"),
        Some(&admin),
        json!({
            "schedule_id": schedule_id,
            "reason": "Thu khoa thu cong khi chinh sach dang tat"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CONFLICT);

    // 7) Khi đang TẮT: evaluate-overdue bỏ qua thao tác khóa (locked_count = 0)
    let (st, ovd_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/hard-locks/evaluate-overdue"),
        Some(&admin),
        json!({ "on": today, "schedule_id": schedule_id }),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::OK,
        "evaluate-overdue while disabled: {ovd_body}"
    );
    assert_eq!(ovd_body["data"]["locked_count"], 0);
    assert_eq!(ovd_body["data"]["events"].as_array().unwrap().len(), 0);

    // 8) Khi đang TẮT: điểm REJECT vẫn ghi nhận vi phạm bình thường nhưng KHÔNG tự động Hard-Lock
    let t1 = Utc::now() - Duration::minutes(10);
    let (st, rej1) = post_run(
        &app,
        &staff,
        t1,
        json!([{ "chain_id": f.chains[0], "value": 108.0 }]),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "reject run while disabled: {rej1}");
    assert_eq!(rej1["data"]["status"], "REJECT");
    assert!(
        !rej1["data"]["points"][0]["violations"]
            .as_array()
            .unwrap()
            .is_empty()
    );

    let (st, hl_after_rej1) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/hard-locks?chain_id={}&only_active=true",
            f.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(
        hl_after_rej1["data"]["active_count"], 0,
        "Không được tự động Hard-Lock khi policy đang tắt"
    );

    // 9) TRUONG_KHOA bật lại chế độ Hard-Lock -> 200 OK
    let (st, on_body) = request(
        &app,
        Method::PATCH,
        &format!("{BASE}/hard-locks/policy"),
        Some(&tk),
        json!({
            "enabled": true,
            "reason": "Bat lai che do Hard-Lock sau hieu chuan"
        }),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "re-enable policy: {on_body}");
    assert_eq!(on_body["data"]["enabled"], true);

    // 10) Sau khi bật lại: điểm REJECT mới tự động kích hoạt Hard-Lock trở lại
    let t2 = Utc::now() - Duration::minutes(2);
    let (st, rej2) = post_run(
        &app,
        &staff,
        t2,
        json!([{ "chain_id": f.chains[0], "value": 109.0 }]),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "reject run after re-enable: {rej2}"
    );
    assert_eq!(rej2["data"]["status"], "REJECT");

    let (st, hl_after_rej2) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/hard-locks?chain_id={}&only_active=true",
            f.chains[0]
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(hl_after_rej2["data"]["active_count"], 1);
    assert_eq!(
        hl_after_rej2["data"]["locks"][0]["hard_lock_trigger"],
        "REJECT"
    );

    // 11) Kiểm chứng Audit Hash Chain có ghi vết IQC_HARD_LOCK_POLICY_UPDATE và hợp lệ
    let (st, audit_body) = request(
        &app,
        Method::GET,
        "/api/v1/audit-logs?module_code=MOD-003&action=IQC_HARD_LOCK_POLICY_UPDATE",
        Some(&admin),
        Value::Null,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "audit logs policy: {audit_body}");
    assert!(
        audit_body["data"]["items"].as_array().unwrap().len() >= 2,
        "Phải ghi ít nhất 2 bản ghi Audit Hash Chain cho thao tác Tắt và Bật lại Hard-Lock"
    );

    assert_audit_chain_valid(&app, &admin).await;
}
