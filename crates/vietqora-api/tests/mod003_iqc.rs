//! Kiểm thử HTTP và PostgreSQL cho lõi MOD-003 với tài khoản seed Supabase.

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

fn prev_month_first_day() -> NaiveDate {
    vietnam_today()
        .with_day(1)
        .unwrap()
        .pred_opt()
        .unwrap()
        .with_day(1)
        .unwrap()
}

fn local_midnight(day: NaiveDate) -> DateTime<Utc> {
    day.and_hms_opt(0, 0, 0).unwrap().and_utc() - Duration::hours(7)
}

struct Fixture {
    tenant: Uuid,
    equipment: Uuid,
    test: Uuid,
    lots: [Uuid; 3],
    chain: [Uuid; 3],
    department: String,
}

async fn fixture(state: &AppState, data_type: &str) -> Fixture {
    let tenant: Uuid =
        sqlx::query_scalar("SELECT tenant_id FROM public.users WHERE employee_code = 'LABA-ADM'")
            .fetch_one(&state.db)
            .await
            .unwrap();
    let equipment = Uuid::new_v4();
    let test = Uuid::new_v4();
    let tag = &test.simple().to_string()[..10];
    let department = format!("IQC-{tag}");
    let code = format!("IQC-{tag}");
    let expiry = vietnam_today() + Duration::days(60);
    let mut tx = state.db.begin().await.unwrap();
    sqlx::query(
        "INSERT INTO public.equipment(id, tenant_id, code, name, department, group_type)
         VALUES ($1,$2,$3,'Máy nội kiểm',$4,'MAIN_ANALYZER')",
    )
    .bind(equipment)
    .bind(tenant)
    .bind(&code)
    .bind(&department)
    .execute(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO public.test_catalogs(id,tenant_id,code,name,department,data_type,tea_percent)
         VALUES ($1,$2,$3,'XN nội kiểm',$4,$5,10)",
    )
    .bind(test)
    .bind(tenant)
    .bind(&code)
    .bind(&department)
    .bind(data_type)
    .execute(&mut *tx)
    .await
    .unwrap();

    let mut lots = [Uuid::nil(); 3];
    let mut chain = [Uuid::nil(); 3];
    for index in 0..3i16 {
        let lot: Uuid = sqlx::query_scalar(
            "INSERT INTO public.qc_lots (tenant_id,lot_number,name,department,level,closed_expiry_date)
             VALUES ($1,$2,'Lô nội kiểm',$3,$4,$5) RETURNING id",
        )
        .bind(tenant)
        .bind(format!("{code}-{index}"))
        .bind(&department)
        .bind(format!("L{}", index + 1))
        .bind(expiry)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
        lots[index as usize] = lot;
        chain[index as usize] = sqlx::query_scalar(
            "INSERT INTO public.iqc_chains (tenant_id,equipment_id,test_id,qc_lot_id,level_no)
             VALUES ($1,$2,$3,$4,$5) RETURNING id",
        )
        .bind(tenant)
        .bind(equipment)
        .bind(test)
        .bind(lot)
        .bind(index + 1)
        .fetch_one(&mut *tx)
        .await
        .unwrap();
    }
    tx.commit().await.unwrap();
    Fixture {
        tenant,
        equipment,
        test,
        lots,
        department,
        chain,
    }
}

async fn run(
    app: &Router,
    token: &str,
    when: DateTime<Utc>,
    points: Value,
    cross: bool,
) -> (StatusCode, Value) {
    request(
        app,
        Method::POST,
        &format!("{BASE}/runs"),
        Some(token),
        json!({
            "measured_at": when, "points": points, "across_level": cross,
        }),
    )
    .await
}

#[tokio::test]
async fn iqc_entry_chart_capa_and_period_invariants() {
    let (app, state) = test_env();
    let staff = login(&app, "LABA-KTV").await;
    let admin = login(&app, "LABA-ADM").await;
    let viewer = login(&app, "LABA-VWR").await;
    let other = login(&app, "LABB-ADM").await;
    let f = fixture(&state, "QUANT").await;
    let [one, two, three] = f.chain;
    let day = prev_month_first_day();
    let start = local_midnight(day);

    for id in f.chain {
        sqlx::query(
            "INSERT INTO public.iqc_control_limits
              (tenant_id,chain_id,effective_from,effective_to,target_mean,target_sd)
             VALUES ($1,$2,$3,$3,100,2)",
        )
        .bind(f.tenant)
        .bind(id)
        .bind(day.pred_opt().unwrap())
        .execute(&state.db)
        .await
        .unwrap();
    }
    sqlx::query(
        "UPDATE public.test_catalogs SET tea_percent = 15 WHERE tenant_id = $1 AND id = $2",
    )
    .bind(f.tenant)
    .bind(f.test)
    .execute(&state.db)
    .await
    .unwrap();
    for id in f.chain {
        sqlx::query(
            "INSERT INTO public.iqc_control_limits
              (tenant_id,chain_id,effective_from,target_mean,target_sd) VALUES ($1,$2,$3,120,2)",
        )
        .bind(f.tenant)
        .bind(id)
        .bind(day)
        .execute(&state.db)
        .await
        .unwrap();
    }
    sqlx::query(
        "UPDATE public.test_catalogs SET tea_percent = 20 WHERE tenant_id = $1 AND id = $2",
    )
    .bind(f.tenant)
    .bind(f.test)
    .execute(&state.db)
    .await
    .unwrap();

    let (status, body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chains?equipment_id={}&test_id={}&on={day}",
            f.equipment, f.test
        ),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["items"].as_array().unwrap().len(), 3);
    assert_eq!(body["data"]["items"][0]["target"]["tea_percent"], 15.0);

    let former = json!([{ "chain_id": one, "value": 100.0 }]);
    let (status, pass_body) = run(
        &app,
        &staff,
        start - Duration::microseconds(1),
        former.clone(),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{pass_body}");
    assert_eq!(pass_body["data"]["status"], "PASS");
    assert_eq!(
        pass_body["data"]["points"][0]["target"]["target_mean"],
        100.0
    );
    let pass_point_id =
        Uuid::parse_str(pass_body["data"]["points"][0]["id"].as_str().unwrap()).unwrap();

    let (status, body) = run(
        &app,
        &staff,
        start,
        json!([
            { "chain_id": one, "value": 124.0 }, { "chain_id": two, "value": 120.0 },
        ]),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["status"], "PASS"); // |z| == 2 ở đúng ngưỡng 1-2s.
    assert_eq!(body["data"]["points"][0]["z_score"], 2.0);

    let attempt_at = start + Duration::seconds(1);
    let levels = json!([
        { "chain_id": one, "value": 126.4 }, { "chain_id": two, "value": 115.6 },
        { "chain_id": three, "value": 120.0 },
    ]);
    assert_eq!(
        run(&app, &viewer, attempt_at, levels.clone(), true).await.0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        run(&app, &other, attempt_at, levels.clone(), true).await.0,
        StatusCode::NOT_FOUND
    );
    let invalid =
        json!([{ "chain_id": one, "value": 126.4 }, { "chain_id": two, "qual_value": "+" }]);
    assert_eq!(
        run(&app, &staff, attempt_at, invalid, true).await.0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (status, body) = run(&app, &staff, attempt_at, levels, true).await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    let data = &body["data"];
    let points = data["points"].as_array().unwrap();
    assert_eq!(points.len(), 3);
    assert_eq!(data["status"], "REJECT");
    for point in &points[..2] {
        assert!(
            point["violations"].as_array().unwrap().iter().any(|v| {
                v["rule_code"] == "R-4s"
                    && v["scope"] == "ACROSS_LEVEL"
                    && v["severity"] == "REJECT"
            }),
            "{point}"
        );
    }
    assert!(
        points[0]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["rule_code"] == "1-3s")
    );
    assert_eq!(points[2]["status"], "PASS");

    let (status, body) = run(
        &app,
        &staff,
        attempt_at + Duration::seconds(1),
        json!([
            { "chain_id": one, "value": 124.4 }, { "chain_id": two, "value": 115.6 },
        ]),
        false,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert!(
        body["data"]["points"][0]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| { v["rule_code"] == "2-2s" && v["scope"] == "WITHIN_LEVEL" })
    );
    assert!(
        !body["data"]["points"][0]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["scope"] == "ACROSS_LEVEL")
    );
    assert_eq!(
        run(
            &app,
            &staff,
            start - Duration::microseconds(1),
            former,
            true
        )
        .await
        .0,
        StatusCode::CONFLICT
    );

    let chart = format!(
        "{BASE}/chart?chain_id={one}&level_no=1&from={}&to={day}",
        day.pred_opt().unwrap()
    );
    let (status, chart_body) = request(&app, Method::GET, &chart, Some(&viewer), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{chart_body}");
    let chart_data = &chart_body["data"];
    assert_eq!(chart_data["points"].as_array().unwrap().len(), 4);
    assert!(
        chart_data["points"][0]["measured_at"]
            .as_str()
            .unwrap()
            .ends_with('Z'),
        "measured_at phải chuẩn RFC 3339 UTC (Z): {}",
        chart_data["points"][0]["measured_at"]
    );
    assert_eq!(chart_data["targets"][0]["tea_percent"], 10.0);
    assert_eq!(chart_data["targets"][1]["tea_percent"], 15.0);
    assert_eq!(
        chart_data["points"][0]["control_limit_id"],
        chart_data["targets"][0]["id"]
    );
    assert_eq!(
        chart_data["points"][1]["control_limit_id"],
        chart_data["targets"][1]["id"]
    );
    assert_eq!(chart_data["targets"][1]["target_sd"], 2.0);
    let (_, page) = request(
        &app,
        Method::GET,
        &format!("{chart}&limit=1"),
        Some(&viewer),
        Value::Null,
    )
    .await;
    let cursor = &page["data"]["next_cursor"];
    let at = cursor["after_at"].as_str().unwrap();
    assert!(
        at.ends_with('Z'),
        "next_cursor.after_at phải chuẩn UTC Z: {at}"
    );
    let id = cursor["after_id"].as_str().unwrap();
    let (status, page2) = request(
        &app,
        Method::GET,
        &format!("{chart}&limit=1&after_at={at}&after_id={id}"),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{page2}");
    assert_eq!(
        page2["data"]["points"][0]["id"],
        chart_data["points"][1]["id"]
    );

    let point_id = points[0]["id"].as_str().unwrap();
    let run_capa = format!("{BASE}/runs/{point_id}/capa");
    let violation_id = points[1]["violations"][0]["id"].as_str().unwrap();
    let violation_capa = format!("{BASE}/violations/{violation_id}/capa");
    assert_eq!(
        request(&app, Method::POST, &run_capa, Some(&viewer), Value::Null)
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let ((a_status, a), (b_status, b)) = tokio::join!(
        request(&app, Method::POST, &run_capa, Some(&staff), Value::Null),
        request(
            &app,
            Method::POST,
            &violation_capa,
            Some(&staff),
            Value::Null
        ),
    );
    assert!(
        (a_status == StatusCode::CREATED && b_status == StatusCode::OK)
            || (b_status == StatusCode::CREATED && a_status == StatusCode::OK),
        "{a_status}: {a}; {b_status}: {b}"
    );
    assert_eq!(a["data"]["id"], b["data"]["id"]);
    let capa_id = a["data"]["id"].as_str().unwrap();
    let (status, capa) = request(
        &app,
        Method::GET,
        &format!("/api/v1/capa/incidents/{capa_id}"),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{capa}");
    assert_eq!(capa["data"]["source_type"], "IQC", "{capa}");
    let linked: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM public.iqc_violations WHERE tenant_id = $1 AND capa_ticket_id = $2",
    )
    .bind(f.tenant)
    .bind(Uuid::parse_str(capa_id).unwrap())
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(linked, 5);
    let ticket_code = a["data"]["ticket_code"].as_str().unwrap();
    let (status, chart_after_capa) =
        request(&app, Method::GET, &chart, Some(&viewer), Value::Null).await;
    assert_eq!(status, StatusCode::OK, "{chart_after_capa}");
    let chart_pts = chart_after_capa["data"]["points"].as_array().unwrap();
    assert_eq!(chart_pts[0]["actor_name"], "Ky thuat vien Lab A");
    let linked_pt = chart_pts
        .iter()
        .find(|p| p["id"] == point_id)
        .expect("violating point in chart");
    assert!(
        linked_pt["violations"]
            .as_array()
            .unwrap()
            .iter()
            .all(|v| v["capa_ticket_id"] == capa_id && v["capa_ticket_code"] == ticket_code),
        "{linked_pt}"
    );

    let note_path = format!("{BASE}/runs/{point_id}");
    let note = json!({ "corrective_note": "Kiểm tra thuốc thử" });
    assert_eq!(
        request(&app, Method::PATCH, &note_path, Some(&viewer), note.clone())
            .await
            .0,
        StatusCode::FORBIDDEN
    );
    let (status, note_reply) =
        request(&app, Method::PATCH, &note_path, Some(&admin), note.clone()).await;
    assert_eq!(status, StatusCode::OK, "{note_reply}");
    assert_eq!(note_reply["data"]["corrective_note"], "Kiểm tra thuốc thử");
    sqlx::query("INSERT INTO public.iqc_month_locks(tenant_id,department,period_ym,status) VALUES ($1,$2,$3,'LOCKED')")
        .bind(f.tenant).bind(&f.department).bind(day.format("%Y-%m").to_string()).execute(&state.db).await.unwrap();
    let (st_locked_note, body_locked_note) =
        request(&app, Method::PATCH, &note_path, Some(&admin), note).await;
    assert_eq!(st_locked_note, StatusCode::CONFLICT, "{body_locked_note}");
    assert_eq!(body_locked_note["code"], "RECORD_LOCKED");

    let (st_locked_run, body_locked_run) = run(
        &app,
        &staff,
        attempt_at + Duration::seconds(2),
        json!([{ "chain_id": one, "value": 120.0 }]),
        true,
    )
    .await;
    assert_eq!(st_locked_run, StatusCode::CONFLICT, "{body_locked_run}");
    assert_eq!(body_locked_run["code"], "RECORD_LOCKED");

    // Kiểm tra xóa cứng trên điểm PASS (0 violation) phải bị trigger M17 chặn với SQLSTATE 42501 (không dựa vào FK 23503).
    let delete_err = sqlx::query("DELETE FROM public.iqc_runs WHERE tenant_id = $1 AND id = $2")
        .bind(f.tenant)
        .bind(pass_point_id)
        .execute(&state.db)
        .await
        .expect_err("PostgreSQL phải chặn xóa điểm IQC PASS không có violation");
    let db_err = delete_err
        .as_database_error()
        .expect("lỗi PostgreSQL từ trigger");
    assert_eq!(db_err.code().as_deref(), Some("42501"), "{db_err}");

    for (kind, tolerance, expected_status) in [("SEMI_QUANT", 1, "PASS"), ("QUAL", 0, "REJECT")] {
        let step = fixture(&state, kind).await;
        let cid = step.chain[0];
        let target_uri = format!("{BASE}/chains/{cid}/step-targets");
        let input = json!({ "effective_from": day, "target": {
            "levels": ["-", "Tr", "1+"], "expected": "Tr", "tolerance_steps": tolerance,
        }});
        assert_eq!(
            request(&app, Method::POST, &target_uri, Some(&staff), input.clone())
                .await
                .0,
            StatusCode::FORBIDDEN
        );
        let (status, body) = request(&app, Method::POST, &target_uri, Some(&admin), input).await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let (status, body) = run(
            &app,
            &staff,
            start,
            json!([{ "chain_id": cid, "qual_value": "1+" }]),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        assert_eq!(body["data"]["status"], expected_status);
        let (status, body) = request(
            &app,
            Method::GET,
            &format!("{BASE}/chart?chain_id={cid}&from={day}&to={day}"),
            Some(&viewer),
            Value::Null,
        )
        .await;
        assert_eq!(status, StatusCode::OK, "{body}");
        assert_eq!(body["data"]["points"][0]["value"], 2.0);
        assert_eq!(body["data"]["points"][0]["qual_value"], "1+");
        assert_eq!(body["data"]["targets"][0]["step_target"]["expected"], "Tr");
    }

    check_trend_and_sigma(&state, &app, &staff, day).await;

    // Xác minh audit_logs thật sự ghi đủ 4 hành động MOD-003 và chuỗi băm toàn vẹn VALID.
    let audit_actions: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT action FROM public.audit_logs
         WHERE tenant_id = $1 AND module_code = 'MOD-003'",
    )
    .bind(f.tenant)
    .fetch_all(&state.db)
    .await
    .unwrap();
    for expected in [
        "IQC_RECORD_RUN",
        "IQC_CREATE_STEP_TARGET",
        "IQC_UPDATE_NOTE",
        "IQC_CREATE_CAPA",
    ] {
        assert!(
            audit_actions.iter().any(|a| a == expected),
            "Thiếu bản ghi audit {expected}: {audit_actions:?}"
        );
    }

    let (status, body) = request(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&admin),
        Value::Null,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "{body}");
    assert_eq!(body["data"]["status"], "VALID");
}

async fn check_trend_and_sigma(state: &AppState, app: &Router, staff: &str, day: NaiveDate) {
    let f = fixture(state, "QUANT").await;
    let [trend, dynamic, cross] = f.chain;
    let start = local_midnight(day);
    for chain in f.chain {
        sqlx::query(
            "INSERT INTO public.iqc_control_limits
              (tenant_id,chain_id,effective_from,target_mean,target_sd)
             VALUES ($1,$2,$3,100,2)",
        )
        .bind(f.tenant)
        .bind(chain)
        .bind(day)
        .execute(&state.db)
        .await
        .unwrap();
    }
    for (second, value) in [98.5, 99.0, 99.5, 100.0, 100.5, 101.0, 101.5]
        .into_iter()
        .enumerate()
    {
        if second == 6 {
            let before = iqc_write_snapshot(state, f.tenant).await;
            let (status, preview) = request(
                app,
                Method::POST,
                &format!("{BASE}/runs/preview"),
                Some(staff),
                json!({
                    "measured_at": start + Duration::seconds(second as i64),
                    "points": [{"chain_id": trend, "value": value}],
                }),
            )
            .await;
            assert_eq!(status, StatusCode::OK, "{preview}");
            assert!(
                preview["data"]["points"][0]["violations"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|finding| finding["rule_code"] == "7T"
                        && finding["scope"] == "WITHIN_LEVEL"),
                "{preview}"
            );
            assert_eq!(iqc_write_snapshot(state, f.tenant).await, before);
        }
        let (status, body) = run(
            app,
            staff,
            start + Duration::seconds(second as i64),
            json!([{ "chain_id": trend, "value": value }]),
            true,
        )
        .await;
        assert_eq!(status, StatusCode::CREATED, "{body}");
        let hits = body["data"]["points"][0]["violations"].as_array().unwrap();
        assert_eq!(
            hits.iter().any(|hit| hit["rule_code"] == "7T"),
            second == 6,
            "{body}"
        );
    }

    sqlx::query(
        "INSERT INTO public.iqc_westgard_configs (tenant_id,chain_id,auto_sigma_mode) VALUES ($1,$2,true)",
    )
    .bind(f.tenant)
    .bind(dynamic)
    .execute(&state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO public.iqc_sigma_snapshots
           (tenant_id,chain_id,period_ym,sigma_val,approval_status,locked_at)
         VALUES ($1,$2,$3,6.5,'LOCKED',$4)",
    )
    .bind(f.tenant)
    .bind(dynamic)
    .bind(day.pred_opt().unwrap().format("%Y-%m").to_string())
    .bind(start - Duration::seconds(1))
    .execute(&state.db)
    .await
    .unwrap();
    let (status, body) = run(
        app,
        staff,
        start,
        json!([{ "chain_id": dynamic, "value": 104.4 }]),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["status"], "PASS", "{body}");
    let (status, body) = run(
        app,
        staff,
        start,
        json!([{ "chain_id": cross, "value": 104.4 }]),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert_eq!(body["data"]["status"], "WARNING", "{body}");
    let (status, body) = run(
        app,
        staff,
        start + Duration::seconds(7),
        json!([
            { "chain_id": trend, "value": 104.0 }, { "chain_id": cross, "value": 96.0 },
        ]),
        true,
    )
    .await;
    assert_eq!(status, StatusCode::CREATED, "{body}");
    assert!(
        body["data"]["points"][1]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| { v["rule_code"] == "R-4s" && v["scope"] == "ACROSS_LEVEL" }),
        "{body}"
    );
}

/// Kiểm thử hồi quy Critical #1 & High #6:
/// - Tạo 2 phiếu SKPH từ 2 lượt vi phạm khác nhau trên CÙNG thiết bị, sau đó `PATCH` RCA ở MOD-011
///   phải thành công 200 cho cả 2 phiếu và giữ nguyên `source_ref_id = iqc_batch_id`.
/// - Gọi `POST /runs/{L1_PASS}/capa` phải gắn `qc_lot_id` và `iqc_run_id` theo mức vi phạm (L2), không lấy lô PASS.
/// - Chặn chuyển CAPA từ lượt PASS (409), gán `MEDIUM` cho lượt chỉ WARNING, và khóa tạo CAPA mới trong kỳ đã chốt sổ.
#[tokio::test]
async fn iqc_capa_two_batches_same_equipment_patch_and_dedup() {
    let (app, state) = test_env();
    let staff = login(&app, "LABA-KTV").await;
    let qa = login(&app, "LABA-QA").await;
    let f = fixture(&state, "QUANT").await;
    let [one, two, _] = f.chain;
    let day = prev_month_first_day();
    let start = local_midnight(day);

    for id in f.chain {
        sqlx::query(
            "INSERT INTO public.iqc_control_limits
              (tenant_id,chain_id,effective_from,target_mean,target_sd)
             VALUES ($1,$2,$3,100,2)",
        )
        .bind(f.tenant)
        .bind(id)
        .bind(day)
        .execute(&state.db)
        .await
        .unwrap();
    }

    // Lượt 0: PASS hoàn toàn -> chuyển CAPA phải trả 409
    let (st0, b0) = run(
        &app,
        &staff,
        start,
        json!([{ "chain_id": one, "value": 100.0 }]),
        true,
    )
    .await;
    assert_eq!(st0, StatusCode::CREATED, "{b0}");
    let pass_id = b0["data"]["points"][0]["id"].as_str().unwrap();
    assert_eq!(
        request(
            &app,
            Method::POST,
            &format!("{BASE}/runs/{pass_id}/capa"),
            Some(&staff),
            Value::Null
        )
        .await
        .0,
        StatusCode::CONFLICT
    );

    // Lượt 1: L1 PASS + L2 REJECT (1-3s)
    let (st1, b1) = run(
        &app,
        &staff,
        start + Duration::seconds(10),
        json!([
            { "chain_id": one, "value": 100.0 },
            { "chain_id": two, "value": 107.0 },
        ]),
        true,
    )
    .await;
    assert_eq!(st1, StatusCode::CREATED, "{b1}");
    let batch1 = b1["data"]["batch_id"].as_str().unwrap();
    let l1_pass_run = b1["data"]["points"][0]["id"].as_str().unwrap();
    let l2_fail_run = b1["data"]["points"][1]["id"].as_str().unwrap();

    // Tạo CAPA từ điểm L1 (PASS) cùng batch -> phải lấy qc_lot_id & iqc_run_id của L2 (REJECT)
    let (st_c1, c1) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/{l1_pass_run}/capa"),
        Some(&staff),
        Value::Null,
    )
    .await;
    assert_eq!(st_c1, StatusCode::CREATED, "{c1}");
    let capa1_id = c1["data"]["id"].as_str().unwrap();

    let (st_g1, g1) = request(
        &app,
        Method::GET,
        &format!("/api/v1/capa/incidents/{capa1_id}"),
        Some(&qa),
        Value::Null,
    )
    .await;
    assert_eq!(st_g1, StatusCode::OK, "{g1}");
    assert_eq!(g1["data"]["source_ref_id"], batch1);
    assert_eq!(g1["data"]["part_a_json"]["iqc_run_id"], l2_fail_run);
    assert_eq!(
        g1["data"]["part_a_json"]["qc_lot_id"],
        f.lots[1].to_string()
    );

    // QA cập nhật RCA ở MOD-011: không được ghi đè source_ref_id sang equipment_id!
    let (st_p1, p1) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{capa1_id}"),
        Some(&qa),
        json!({
            "part_b_root_cause_json": { "root_cause_summary": "Hao hụt thuốc thử mức 2" }
        }),
    )
    .await;
    assert_eq!(st_p1, StatusCode::OK, "{p1}");
    assert_eq!(p1["data"]["source_ref_id"], batch1);

    // Chặn đổi source_type rời khỏi IQC đối với phiếu liên kết từ lượt IQC
    assert_eq!(
        request(
            &app,
            Method::PATCH,
            &format!("/api/v1/capa/incidents/{capa1_id}"),
            Some(&qa),
            json!({ "source_type": "EQUIPMENT" })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );

    // Lượt 2 trên CÙNG thiết bị (chỉ WARNING 1-2s -> risk_level = MEDIUM)
    let (st2, b2) = run(
        &app,
        &staff,
        start + Duration::seconds(20),
        json!([{ "chain_id": one, "value": 104.4 }]),
        true,
    )
    .await;
    assert_eq!(st2, StatusCode::CREATED, "{b2}");
    let batch2 = b2["data"]["batch_id"].as_str().unwrap();
    let run2 = b2["data"]["points"][0]["id"].as_str().unwrap();

    let (st_c2, c2) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/{run2}/capa"),
        Some(&staff),
        Value::Null,
    )
    .await;
    assert_eq!(st_c2, StatusCode::CREATED, "{c2}");
    let capa2_id = c2["data"]["id"].as_str().unwrap();

    // PATCH phiếu SKPH thứ 2 trên CÙNG thiết bị phải thành công 200 (trước đây nổ 503!)
    let (st_p2, p2) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/capa/incidents/{capa2_id}"),
        Some(&qa),
        json!({
            "part_b_root_cause_json": { "root_cause_summary": "Nhiệt độ buồng phản ứng dao động" }
        }),
    )
    .await;
    assert_eq!(st_p2, StatusCode::OK, "{p2}");
    assert_eq!(p2["data"]["risk_level"], "MEDIUM");
    assert_eq!(p2["data"]["source_ref_id"], batch2);

    // Tạo thêm lượt 3 vi phạm nhưng chưa chuyển CAPA, sau đó khóa tháng:
    let (st3, b3) = run(
        &app,
        &staff,
        start + Duration::seconds(30),
        json!([{ "chain_id": one, "value": 107.0 }]),
        true,
    )
    .await;
    assert_eq!(st3, StatusCode::CREATED, "{b3}");
    let run3 = b3["data"]["points"][0]["id"].as_str().unwrap();

    sqlx::query(
        "INSERT INTO public.iqc_month_locks(tenant_id,department,period_ym,status) VALUES ($1,$2,$3,'LOCKED')",
    )
    .bind(f.tenant)
    .bind(&f.department)
    .bind(day.format("%Y-%m").to_string())
    .execute(&state.db)
    .await
    .unwrap();

    // Tạo CAPA mới trong kỳ đã khóa -> 409 RECORD_LOCKED; gọi lại CAPA đã liên kết -> 200 OK
    let (st_locked_capa, body_locked_capa) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/{run3}/capa"),
        Some(&staff),
        Value::Null,
    )
    .await;
    assert_eq!(st_locked_capa, StatusCode::CONFLICT, "{body_locked_capa}");
    assert_eq!(body_locked_capa["code"], "RECORD_LOCKED");

    let (st_replay, replay) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/{run2}/capa"),
        Some(&staff),
        Value::Null,
    )
    .await;
    assert_eq!(st_replay, StatusCode::OK, "{replay}");
    assert_eq!(replay["data"]["id"], capa2_id);
}

/// Kiểm thử hồi quy Critical #2 & High #7 & Medium #10:
/// - Giá trị `1e16` bị chặn 422 (không phá vỡ Audit Hash Chain), `1e12` được phép và giữ chuỗi `VALID`.
/// - Zero-PII (SĐT Việt Nam, từ khóa bệnh nhân) & ký tự NUL `\0` trên `update_note` & `step-targets`.
/// - Phân quyền `LAB_STAFF` -> 403 trên `update_note`, `QA` -> 200; biên ngày lâm sàng (422 thay vì 503).
#[tokio::test]
async fn iqc_audit_chain_bounded_quant_and_zero_pii_validation() {
    let (app, state) = test_env();
    let staff = login(&app, "LABA-KTV").await;
    let qa = login(&app, "LABA-QA").await;
    let admin = login(&app, "LABA-ADM").await;
    let f = fixture(&state, "QUANT").await;
    let chain = f.chain[0];
    let day = prev_month_first_day();
    let start = local_midnight(day);

    sqlx::query(
        "INSERT INTO public.iqc_control_limits
          (tenant_id,chain_id,effective_from,target_mean,target_sd)
         VALUES ($1,$2,$3,100,2)",
    )
    .bind(f.tenant)
    .bind(chain)
    .bind(day)
    .execute(&state.db)
    .await
    .unwrap();

    // 1e16 phải bị từ chối 422 để bảo vệ Audit Hash Chain
    assert_eq!(
        run(
            &app,
            &staff,
            start,
            json!([{ "chain_id": chain, "value": 1e16 }]),
            true
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // 1e12 trong biên được chấp nhận (z = ~5e11 <= 1e12) và không làm hỏng verify-chain
    let (st_ok, ok_body) = run(
        &app,
        &staff,
        start,
        json!([{ "chain_id": chain, "value": 1e12 }]),
        true,
    )
    .await;
    assert_eq!(st_ok, StatusCode::CREATED, "{ok_body}");
    let run_id = ok_body["data"]["points"][0]["id"].as_str().unwrap();

    // update_note: LAB_STAFF -> 403, SĐT VN / bệnh nhân -> 422 PII_REJECTED, NUL -> 422, QA hợp lệ -> 200
    let note_uri = format!("{BASE}/runs/{run_id}");
    assert_eq!(
        request(
            &app,
            Method::PATCH,
            &note_uri,
            Some(&staff),
            json!({ "corrective_note": "KTV ghi thử" })
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    for pii_note in [
        "Gọi hỗ trợ kỹ thuật 0912.345.678",
        "Bệnh nhân: Nguyễn Văn A",
        "  pid|1||BN001",
    ] {
        let (st, body) = request(
            &app,
            Method::PATCH,
            &note_uri,
            Some(&qa),
            json!({ "corrective_note": pii_note }),
        )
        .await;
        assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY, "{pii_note}: {body}");
        assert_eq!(body["code"], "PII_REJECTED", "{body}");
    }
    assert_eq!(
        request(
            &app,
            Method::PATCH,
            &note_uri,
            Some(&qa),
            json!({ "corrective_note": "Ghi chu\u{0000}loi" })
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (st_qa, qa_body) = request(
        &app,
        Method::PATCH,
        &note_uri,
        Some(&qa),
        json!({ "corrective_note": "  Đã chạy lại hóa chất mới  " }),
    )
    .await;
    assert_eq!(st_qa, StatusCode::OK, "{qa_body}");
    assert_eq!(
        qa_body["data"]["corrective_note"],
        "Đã chạy lại hóa chất mới"
    );

    // Step target validation: QUANT chain -> 422, PII / control char -> 422, supersede + overlap + past-run guard
    assert_eq!(
        request(
            &app,
            Method::POST,
            &format!("{BASE}/chains/{chain}/step-targets"),
            Some(&qa),
            json!({
                "effective_from": day,
                "target": { "levels": ["-", "+"], "expected": "-", "tolerance_steps": 0 }
            })
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let step = fixture(&state, "SEMI_QUANT").await;
    let step_chain = step.chain[0];
    let step_uri = format!("{BASE}/chains/{step_chain}/step-targets");
    let (st_pii, pii_body) = request(
        &app,
        Method::POST,
        &step_uri,
        Some(&qa),
        json!({
            "effective_from": day,
            "target": { "levels": ["-", "0912345678"], "expected": "-", "tolerance_steps": 0 }
        }),
    )
    .await;
    assert_eq!(st_pii, StatusCode::UNPROCESSABLE_ENTITY, "{pii_body}");
    assert_eq!(pii_body["code"], "PII_REJECTED");

    let (st_t1, t1_body) = request(
        &app,
        Method::POST,
        &step_uri,
        Some(&qa),
        json!({
            "effective_from": day,
            "target": { "levels": ["-", "Tr", "1+"], "expected": "Tr", "tolerance_steps": 1 }
        }),
    )
    .await;
    assert_eq!(st_t1, StatusCode::CREATED, "{t1_body}");
    assert_eq!(
        run(
            &app,
            &staff,
            start + Duration::hours(1),
            json!([{ "chain_id": step_chain, "qual_value": "Tr" }]),
            true
        )
        .await
        .0,
        StatusCode::CREATED
    );
    // Chồng lấn chính ngày day -> 409
    assert_eq!(
        request(
            &app,
            Method::POST,
            &step_uri,
            Some(&qa),
            json!({
                "effective_from": day,
                "target": { "levels": ["-", "Tr", "1+"], "expected": "1+", "tolerance_steps": 1 }
            })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    // Tạo mốc nối tiếp ở day + 1 -> 201 và tự đóng mốc cũ tại day
    let next_day = day.succ_opt().unwrap();
    let (st_t2, t2_body) = request(
        &app,
        Method::POST,
        &step_uri,
        Some(&qa),
        json!({
            "effective_from": next_day,
            "target": { "levels": ["-", "Tr", "1+"], "expected": "1+", "tolerance_steps": 1 }
        }),
    )
    .await;
    assert_eq!(st_t2, StatusCode::CREATED, "{t2_body}");

    // Ngày ngoài biên lâm sàng (1900) hoặc tương lai -> 422 (không trả 503)
    assert_eq!(
        request(
            &app,
            Method::GET,
            &format!("{BASE}/chart?chain_id={chain}&from=1900-01-01&to={day}"),
            Some(&qa),
            Value::Null
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        run(
            &app,
            &staff,
            Utc::now() + Duration::minutes(5),
            json!([{ "chain_id": chain, "value": 100.0 }]),
            true
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    let (st_verify, verify_body) = request(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&admin),
        Value::Null,
    )
    .await;
    assert_eq!(st_verify, StatusCode::OK, "{verify_body}");
    assert_eq!(verify_body["data"]["status"], "VALID", "{verify_body}");
}

/// Kiểm thử hồi quy Critical #4, High #5, Medium #9 & H4/H5/H6:
/// - `reset_on_lot_change = false` không bị "hố thời gian" khi đổi mốc Mean/SD trên lô hiện tại.
/// - `Trend7T` không báo giả khi đổi mốc Mean (`100 -> 120`) với `reset_on_lot_change = true`.
/// - Điểm `is_excluded = true` bị bỏ qua khi chấm Westgard nhưng vẫn hiện trong `/iqc/chart`.
/// - `2-2s` liên mức (`ACROSS_LEVEL`) kích hoạt trên cả 2 mức cùng phía > +2SD.
/// - Auto-Sigma với bản ghi khóa mới nhất có `sigma_val = NULL` quay về `rules_json` thay vì lấy tháng cũ hơn;
///   `iqc_sigma_snapshots = LOCKED` khóa kỳ nhập liệu và đánh dấu `is_locked = true` trên chart.
#[tokio::test]
async fn iqc_westgard_lot_continuity_trend7t_excluded_and_across_2_2s() {
    let (app, state) = test_env();
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    let f = fixture(&state, "QUANT").await;
    let [c1, c2, c3] = f.chain;
    let day = prev_month_first_day();
    let day_prev = day.pred_opt().unwrap();
    let day_next = day.succ_opt().unwrap();
    let start_prev = local_midnight(day_prev);
    let start = local_midnight(day);
    let start_next = local_midnight(day_next);

    // 1) Tạo thêm chuỗi lô 2 cùng mức 1 (cùng máy/XN/phương pháp) với reset_on_lot_change = false
    let lot2_l1: Uuid = sqlx::query_scalar(
        "INSERT INTO public.qc_lots (tenant_id,lot_number,name,department,level,closed_expiry_date)
         VALUES ($1,$2,'Lô kế tiếp L1',$3,'L1',$4) RETURNING id",
    )
    .bind(f.tenant)
    .bind(format!("LOT2-{}", &f.test.simple().to_string()[..8]))
    .bind(&f.department)
    .bind(vietnam_today() + Duration::days(60))
    .fetch_one(&state.db)
    .await
    .unwrap();
    let c1_lot2: Uuid = sqlx::query_scalar(
        "INSERT INTO public.iqc_chains (tenant_id,equipment_id,test_id,qc_lot_id,level_no)
         VALUES ($1,$2,$3,$4,1) RETURNING id",
    )
    .bind(f.tenant)
    .bind(f.equipment)
    .bind(f.test)
    .bind(lot2_l1)
    .fetch_one(&state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO public.iqc_westgard_configs (tenant_id,chain_id,reset_on_lot_change)
         VALUES ($1,$2,false)",
    )
    .bind(f.tenant)
    .bind(c1_lot2)
    .execute(&state.db)
    .await
    .unwrap();

    // Lô 1 có 1 mốc Mean=100, SD=2; Lô 2 có 2 mốc liên tiếp (day -> Mean=200 SD=4; day_next -> Mean=220 SD=4)
    sqlx::query(
        "INSERT INTO public.iqc_control_limits (tenant_id,chain_id,effective_from,target_mean,target_sd)
         VALUES ($1,$2,$3,100,2)",
    )
    .bind(f.tenant)
    .bind(c1)
    .bind(day_prev)
    .execute(&state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO public.iqc_control_limits (tenant_id,chain_id,effective_from,effective_to,target_mean,target_sd)
         VALUES ($1,$2,$3,$3,200,4)",
    )
    .bind(f.tenant)
    .bind(c1_lot2)
    .bind(day)
    .execute(&state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO public.iqc_control_limits (tenant_id,chain_id,effective_from,target_mean,target_sd)
         VALUES ($1,$2,$3,220,4)",
    )
    .bind(f.tenant)
    .bind(c1_lot2)
    .bind(day_next)
    .execute(&state.db)
    .await
    .unwrap();

    // Ghi 6 điểm z = +0.5 trên Lô 1 (ngày day_prev)
    for sec in 0..6 {
        let (st, b) = run(
            &app,
            &staff,
            start_prev + Duration::seconds(sec),
            json!([{ "chain_id": c1, "value": 101.0 }]),
            true,
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{b}");
    }
    // Trên Lô 2 mốc A (ngày day): ghi 1 điểm z = -0.5 để ngắt chuỗi dương
    let (st, b) = run(
        &app,
        &staff,
        start + Duration::seconds(10),
        json!([{ "chain_id": c1_lot2, "value": 198.0 }]),
        true,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{b}");
    assert_eq!(b["data"]["status"], "PASS");

    // Trên Lô 2 mốc B (ngày day_next): ghi 1 điểm z = +0.5 -> KHÔNG được báo giả 6x/7x (vì đã có -0.5 ở mốc A!)
    let (st, b) = run(
        &app,
        &staff,
        start_next + Duration::seconds(10),
        json!([{ "chain_id": c1_lot2, "value": 222.0 }]),
        true,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{b}");
    assert_eq!(
        b["data"]["status"], "PASS",
        "Không được bỏ qua mốc A của Lô 2 gây báo giả 6x: {b}"
    );

    // 2) Kiểm tra Trend7T không báo giả khi đổi mốc Mean (100 -> 120) trên c2 (reset_on_lot_change = true)
    sqlx::query(
        "INSERT INTO public.iqc_control_limits (tenant_id,chain_id,effective_from,effective_to,target_mean,target_sd)
         VALUES ($1,$2,$3,$3,100,2)",
    )
    .bind(f.tenant)
    .bind(c2)
    .bind(day_prev)
    .execute(&state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO public.iqc_control_limits (tenant_id,chain_id,effective_from,target_mean,target_sd)
         VALUES ($1,$2,$3,120,2)",
    )
    .bind(f.tenant)
    .bind(c2)
    .bind(day)
    .execute(&state.db)
    .await
    .unwrap();
    for (idx, val) in [98.5, 99.0, 99.5, 100.0, 100.5, 101.0]
        .into_iter()
        .enumerate()
    {
        let (st, b) = run(
            &app,
            &staff,
            start_prev + Duration::seconds(100 + idx as i64),
            json!([{ "chain_id": c2, "value": val }]),
            true,
        )
        .await;
        assert_eq!(st, StatusCode::CREATED, "{b}");
    }
    // Điểm đầu tiên ở mốc mới (120.0, z=0.0): lớn hơn 101.0 nhưng là mốc mới -> KHÔNG báo 7T!
    let (st, b) = run(
        &app,
        &staff,
        start + Duration::seconds(100),
        json!([{ "chain_id": c2, "value": 120.0 }]),
        true,
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "{b}");
    assert_eq!(
        b["data"]["status"], "PASS",
        "Đổi mốc Mean không được báo giả 7T: {b}"
    );

    // 3) Điểm is_excluded = true bị bỏ qua bởi Westgard 2-2s nhưng vẫn có mặt trong /iqc/chart
    let (st_ex, b_ex) = run(
        &app,
        &staff,
        start + Duration::seconds(200),
        json!([{ "chain_id": c2, "value": 125.0 }]), // z = +2.5 (1-2s)
        true,
    )
    .await;
    assert_eq!(st_ex, StatusCode::CREATED, "{b_ex}");
    let excluded_id = Uuid::parse_str(b_ex["data"]["points"][0]["id"].as_str().unwrap()).unwrap();
    sqlx::query(
        "UPDATE public.iqc_runs SET is_excluded = true, exclude_reason = 'Lỗi pha loãng'
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(f.tenant)
    .bind(excluded_id)
    .execute(&state.db)
    .await
    .unwrap();

    // Điểm kế tiếp z = +2.2 -> chỉ cảnh báo 1-2s, KHÔNG kích hoạt 2-2s!
    let (st_after_ex, b_after_ex) = run(
        &app,
        &staff,
        start + Duration::seconds(210),
        json!([{ "chain_id": c2, "value": 124.4 }]),
        true,
    )
    .await;
    assert_eq!(st_after_ex, StatusCode::CREATED, "{b_after_ex}");
    assert_eq!(b_after_ex["data"]["status"], "WARNING", "{b_after_ex}");
    assert!(
        !b_after_ex["data"]["points"][0]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["rule_code"] == "2-2s")
    );
    let (st_ch, ch_body) = request(
        &app,
        Method::GET,
        &format!("{BASE}/chart?chain_id={c2}&from={day}&to={day}"),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st_ch, StatusCode::OK, "{ch_body}");
    assert!(
        ch_body["data"]["points"]
            .as_array()
            .unwrap()
            .iter()
            .any(|p| p["id"] == excluded_id.to_string()
                && p["is_excluded"] == true
                && p["exclude_reason"] == "Lỗi pha loãng"),
        "Điểm bị loại phải còn trong payload chart: {ch_body}"
    );

    // 4) 2-2s liên mức (ACROSS_LEVEL) + Auto-Sigma NULL fallback + iqc_sigma_snapshots khóa kỳ trên c3
    sqlx::query(
        "INSERT INTO public.iqc_control_limits (tenant_id,chain_id,effective_from,target_mean,target_sd)
         VALUES ($1,$2,$3,100,2)",
    )
    .bind(f.tenant)
    .bind(c3)
    .bind(day)
    .execute(&state.db)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO public.iqc_westgard_configs (tenant_id,chain_id,auto_sigma_mode)
         VALUES ($1,$2,true)",
    )
    .bind(f.tenant)
    .bind(c3)
    .execute(&state.db)
    .await
    .unwrap();
    let two_months_ago = day_prev
        .with_day(1)
        .unwrap()
        .pred_opt()
        .unwrap()
        .format("%Y-%m")
        .to_string();
    let one_month_ago = day_prev.format("%Y-%m").to_string();
    // Tháng cũ hơn có sigma=6.5, nhưng tháng gần nhất đã khóa lại có sigma_val=NULL -> phải quay về rules_json!
    sqlx::query(
        "INSERT INTO public.iqc_sigma_snapshots
           (tenant_id,chain_id,period_ym,sigma_val,approval_status,locked_at)
         VALUES ($1,$2,$3,6.5,'LOCKED',$5), ($1,$2,$4,NULL,'LOCKED',$5)",
    )
    .bind(f.tenant)
    .bind(c3)
    .bind(&two_months_ago)
    .bind(&one_month_ago)
    .bind(start - Duration::seconds(10))
    .execute(&state.db)
    .await
    .unwrap();

    // Chạy đồng thời c2 (z = +2.2) và c3 (z = +2.3) -> c3 dùng rules_json (không nhảy về 6.5 cũ) -> cả 2 bị 2-2s ACROSS_LEVEL!
    let (st_22s, b_22s) = run(
        &app,
        &staff,
        start + Duration::seconds(300),
        json!([
            { "chain_id": c2, "value": 124.4 },
            { "chain_id": c3, "value": 104.6 },
        ]),
        true,
    )
    .await;
    assert_eq!(st_22s, StatusCode::CREATED, "{b_22s}");
    assert_eq!(b_22s["data"]["status"], "REJECT", "{b_22s}");
    for pt in b_22s["data"]["points"].as_array().unwrap() {
        assert!(
            pt["violations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|v| v["rule_code"] == "2-2s" && v["scope"] == "ACROSS_LEVEL"),
            "Cả 2 mức phải ghi nhận 2-2s ACROSS_LEVEL: {pt}"
        );
    }

    // Khóa tháng bằng iqc_sigma_snapshots (approval_status = 'LOCKED') cho c3 -> chặn ghi 409 RECORD_LOCKED & chart is_locked = true
    sqlx::query(
        "INSERT INTO public.iqc_sigma_snapshots
           (tenant_id,chain_id,period_ym,sigma_val,approval_status,locked_at)
         VALUES ($1,$2,$3,5.2,'LOCKED',now())",
    )
    .bind(f.tenant)
    .bind(c3)
    .bind(day.format("%Y-%m").to_string())
    .execute(&state.db)
    .await
    .unwrap();
    let (st_sig_lock, sig_lock_body) = run(
        &app,
        &staff,
        start + Duration::seconds(400),
        json!([{ "chain_id": c3, "value": 100.0 }]),
        true,
    )
    .await;
    assert_eq!(st_sig_lock, StatusCode::CONFLICT, "{sig_lock_body}");
    assert_eq!(sig_lock_body["code"], "RECORD_LOCKED");

    let (st_ch3, ch3) = request(
        &app,
        Method::GET,
        &format!("{BASE}/chart?chain_id={c3}&from={day}&to={day}"),
        Some(&viewer),
        Value::Null,
    )
    .await;
    assert_eq!(st_ch3, StatusCode::OK, "{ch3}");
    assert_eq!(ch3["data"]["points"][0]["is_locked"], true, "{ch3}");
}

/// Kiểm thử hồi quy cách ly đa Lab trên đủ 7 endpoint + tương tác `MOD-003-CAT` & `step_target` & khóa đổi `department`.
#[tokio::test]
async fn iqc_cross_tenant_idor_and_catalogs_interop() {
    let (app, state) = test_env();
    let staff_a = login(&app, "LABA-KTV").await;
    let admin_a = login(&app, "LABA-ADM").await;
    let admin_b = login(&app, "LABB-ADM").await;
    let step = fixture(&state, "SEMI_QUANT").await;
    let cid = step.chain[0];
    let day = prev_month_first_day();
    let start = local_midnight(day);

    let (st_t, t_body) = request(
        &app,
        Method::POST,
        &format!("{BASE}/chains/{cid}/step-targets"),
        Some(&admin_a),
        json!({
            "effective_from": day,
            "target": { "levels": ["-", "Tr", "1+"], "expected": "-", "tolerance_steps": 0 }
        }),
    )
    .await;
    assert_eq!(st_t, StatusCode::CREATED, "{t_body}");
    let step_limit_id = t_body["data"]["id"].as_str().unwrap();

    let (st_r, r_body) = run(
        &app,
        &staff_a,
        start + Duration::hours(2),
        json!([{ "chain_id": cid, "qual_value": "1+" }]),
        true,
    )
    .await;
    assert_eq!(st_r, StatusCode::CREATED, "{r_body}");
    let run_id = r_body["data"]["points"][0]["id"].as_str().unwrap();
    let viol_id = r_body["data"]["points"][0]["violations"][0]["id"]
        .as_str()
        .unwrap();

    // 1) Cross-tenant IDOR trên ĐỦ 7 endpoint của /api/v1/iqc/*
    let (st_b_chains, b_chains) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chains?equipment_id={}&test_id={}&on={day}",
            step.equipment, step.test
        ),
        Some(&admin_b),
        Value::Null,
    )
    .await;
    assert_eq!(st_b_chains, StatusCode::OK, "{b_chains}");
    assert_eq!(b_chains["data"]["items"].as_array().unwrap().len(), 0);
    assert_eq!(
        request(
            &app,
            Method::GET,
            &format!("{BASE}/chart?chain_id={cid}&from={day}&to={day}"),
            Some(&admin_b),
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request(
            &app,
            Method::POST,
            &format!("{BASE}/chains/{cid}/step-targets"),
            Some(&admin_b),
            json!({
                "effective_from": day.succ_opt().unwrap(),
                "target": { "levels": ["-", "+"], "expected": "-", "tolerance_steps": 0 }
            })
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        run(
            &app,
            &admin_b,
            start + Duration::hours(3),
            json!([{ "chain_id": cid, "qual_value": "-" }]),
            true
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request(
            &app,
            Method::PATCH,
            &format!("{BASE}/runs/{run_id}"),
            Some(&admin_b),
            json!({ "corrective_note": "Truy cập trái phép" })
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request(
            &app,
            Method::POST,
            &format!("{BASE}/runs/{run_id}/capa"),
            Some(&admin_b),
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        request(
            &app,
            Method::POST,
            &format!("{BASE}/violations/{viol_id}/capa"),
            Some(&admin_b),
            Value::Null
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    // 2) Tương tác MOD-003-CAT với step_target & chặn đổi data_type / level_no / department khi đã có dữ liệu/khóa
    let (st_cat_chains, cat_chains) = request(
        &app,
        Method::GET,
        &format!("/api/v1/catalogs/chains?equipment_id={}", step.equipment),
        Some(&admin_a),
        Value::Null,
    )
    .await;
    assert_eq!(st_cat_chains, StatusCode::OK, "{cat_chains}");
    let (st_cat_lim, cat_lim) = request(
        &app,
        Method::GET,
        &format!("/api/v1/catalogs/chains/{cid}/control-limits"),
        Some(&admin_a),
        Value::Null,
    )
    .await;
    assert_eq!(st_cat_lim, StatusCode::OK, "{cat_lim}");
    assert_eq!(cat_lim["data"]["items"].as_array().unwrap().len(), 0);
    assert_eq!(cat_lim["data"]["clsi_c24_suggestion"]["n_points"], 0);
    assert_eq!(
        request(
            &app,
            Method::PATCH,
            &format!("/api/v1/catalogs/chains/{cid}/control-limits/{step_limit_id}"),
            Some(&admin_a),
            json!({ "target_mean": 10.0 })
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    // Chặn đổi data_type sau khi đã có step_target/run -> 409
    assert_eq!(
        request(
            &app,
            Method::PATCH,
            &format!("/api/v1/catalogs/tests/{}", step.test),
            Some(&admin_a),
            json!({ "data_type": "QUANT" })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    // Chặn đổi level_no sau khi đã có run -> 409
    assert_eq!(
        request(
            &app,
            Method::PATCH,
            &format!("/api/v1/catalogs/chains/{cid}"),
            Some(&admin_a),
            json!({ "level_no": 2 })
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
    // Khóa tháng -> chặn đổi department ở MOD-003-CAT (409 RECORD_LOCKED)
    sqlx::query(
        "INSERT INTO public.iqc_month_locks(tenant_id,department,period_ym,status) VALUES ($1,$2,$3,'LOCKED')",
    )
    .bind(step.tenant)
    .bind(&step.department)
    .bind(day.format("%Y-%m").to_string())
    .execute(&state.db)
    .await
    .unwrap();
    let (st_dept, dept_body) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/catalogs/tests/{}", step.test),
        Some(&admin_a),
        json!({ "department": "BYPASS_DEPT" }),
    )
    .await;
    assert_eq!(st_dept, StatusCode::CONFLICT, "{dept_body}");
    assert_eq!(dept_body["code"], "RECORD_LOCKED");
}

#[tokio::test]
async fn iqc_previews_atomic_worklist_and_reviews_real_sources() {
    let (app, state) = test_env();
    let staff = login(&app, "LABA-KTV").await;
    let admin = login(&app, "LABA-ADM").await;
    let viewer = login(&app, "LABA-VWR").await;
    let other = login(&app, "LABB-ADM").await;
    let day = prev_month_first_day();
    let measured = local_midnight(day) + Duration::hours(8);
    let fixtures = [
        fixture(&state, "QUANT").await,
        fixture(&state, "QUANT").await,
        fixture(&state, "QUANT").await,
    ];
    let tenant = fixtures[0].tenant;
    for sample in &fixtures {
        for id in sample.chain {
            sqlx::query(
                "INSERT INTO public.iqc_control_limits
                  (tenant_id, chain_id, effective_from, target_mean, target_sd)
                 VALUES ($1, $2, $3, 100, 2)",
            )
            .bind(tenant)
            .bind(id)
            .bind(day)
            .execute(&state.db)
            .await
            .unwrap();
        }
    }

    let runs = vec![
        json!({"measured_at": measured, "source": "MANUAL", "points": [
            {"chain_id": fixtures[0].chain[0], "value": 100.0}
        ]}),
        json!({"measured_at": measured, "source": "EXCEL", "points": [
            {"chain_id": fixtures[1].chain[0], "value": 104.5},
            {"chain_id": fixtures[1].chain[1], "value": 105.0}
        ]}),
        json!({"measured_at": measured, "source": "MANUAL", "points": [
            {"chain_id": fixtures[2].chain[0], "value": 107.0},
            {"chain_id": fixtures[2].chain[1], "value": 93.0},
            {"chain_id": fixtures[2].chain[2], "value": 100.0}
        ]}),
    ];
    let before = iqc_write_snapshot(&state, tenant).await;
    let (code, single) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/preview"),
        Some(&staff),
        runs[0].clone(),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{single}");
    assert_eq!(single["data"]["status"], "PASS");
    let (code, preview) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/batch/preview"),
        Some(&staff),
        json!({"runs": runs}),
    )
    .await;
    assert_eq!(code, StatusCode::OK, "{preview}");
    let graded = preview["data"].as_array().unwrap();
    assert_eq!(graded.len(), 3);
    assert_eq!(
        graded[0]["result"]["review_key"],
        single["data"]["review_key"]
    );
    for (index, rule) in [(1, "2-2s"), (2, "R-4s")] {
        let point = &graded[index]["result"]["points"][0];
        assert_eq!(point["status"], "REJECT", "{point}");
        assert!(
            point["violations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|finding| finding["rule_code"] == rule && finding["scope"] == "ACROSS_LEVEL"),
            "{point}"
        );
    }
    assert_eq!(iqc_write_snapshot(&state, tenant).await, before);

    for (path, body) in [
        ("runs/preview", runs[0].clone()),
        ("runs/batch/preview", json!({"runs": runs})),
        ("runs/batch", json!({"runs": runs})),
    ] {
        let (code, _) = request(
            &app,
            Method::POST,
            &format!("{BASE}/{path}"),
            Some(&viewer),
            body,
        )
        .await;
        assert_eq!(code, StatusCode::FORBIDDEN, "{path}");
    }
    let (code, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/preview"),
        Some(&other),
        runs[0].clone(),
    )
    .await;
    assert_eq!(code, StatusCode::NOT_FOUND);

    let mut reviewed = runs.clone();
    for (run, grade) in reviewed.iter_mut().zip(graded) {
        run["review_key"] = grade["result"]["review_key"].clone();
    }
    let mut invalid = reviewed.clone();
    invalid[2]["points"][0]["value"] = json!(100.0);
    let (code, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/batch"),
        Some(&staff),
        json!({"runs": invalid}),
    )
    .await;
    assert_eq!(code, StatusCode::CONFLICT);
    assert_eq!(iqc_write_snapshot(&state, tenant).await, before);
    let (code, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/batch"),
        Some(&staff),
        json!({"runs": runs}),
    )
    .await;
    assert_eq!(code, StatusCode::CONFLICT);
    sqlx::query(
        "UPDATE public.iqc_chains SET method_name = 'Phương pháp mới' WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tenant)
    .bind(fixtures[0].chain[0])
    .execute(&state.db)
    .await
    .unwrap();
    let (code, _) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/batch"),
        Some(&staff),
        json!({"runs": reviewed}),
    )
    .await;
    assert_eq!(code, StatusCode::CONFLICT);
    assert_eq!(iqc_write_snapshot(&state, tenant).await, before);
    sqlx::query("UPDATE public.iqc_chains SET method_name = NULL WHERE tenant_id=$1 AND id=$2")
        .bind(tenant)
        .bind(fixtures[0].chain[0])
        .execute(&state.db)
        .await
        .unwrap();
    let (code, saved) = request(
        &app,
        Method::POST,
        &format!("{BASE}/runs/batch"),
        Some(&staff),
        json!({"runs": reviewed}),
    )
    .await;
    assert_eq!(code, StatusCode::CREATED, "{saved}");
    for (index, expected) in graded.iter().enumerate() {
        let actual = &saved["data"][index];
        assert_eq!(actual["review_key"], expected["result"]["review_key"]);
        assert_eq!(actual["status"], expected["result"]["status"]);
        assert_eq!(actual["points"].as_array().unwrap().len(), index + 1);
    }

    let history_path = format!(
        "{BASE}/runs?from={day}&to={day}&equipment_id={}&test_id={}&qc_lot_id={}&source=EXCEL&status=REJECT",
        fixtures[1].equipment, fixtures[1].test, fixtures[1].lots[1],
    );
    let (code, history) =
        request(&app, Method::GET, &history_path, Some(&viewer), Value::Null).await;
    assert_eq!(code, StatusCode::OK, "{history}");
    let items = history["data"]["items"].as_array().unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(items[0]["batch_id"], saved["data"][1]["batch_id"]);
    assert_eq!(items[0]["points"].as_array().unwrap().len(), 2);
    assert_eq!(items[0]["points"][0]["z_score"], 2.25);
    assert!(items[0]["created_at"].is_string());
    assert!(items[0]["actor_name"].is_string());
    assert_eq!(items[0]["points"][0]["is_excluded"], false);
    assert_eq!(items[0]["points"][0]["is_locked"], false);
    let (code, cross) = request(&app, Method::GET, &history_path, Some(&other), Value::Null).await;
    assert_eq!(code, StatusCode::OK, "{cross}");
    assert_eq!(cross["data"]["items"], json!([]));

    verify_staging(
        &app,
        &state,
        &fixtures[0],
        [&staff, &admin, &viewer, &other],
        measured,
    )
    .await;
}

async fn iqc_write_snapshot(state: &AppState, tenant: Uuid) -> (i64, i64, i64, Option<String>) {
    sqlx::query_as(
        "SELECT (SELECT count(*) FROM public.iqc_runs WHERE tenant_id = $1),
                (SELECT count(*) FROM public.iqc_violations WHERE tenant_id = $1),
                (SELECT count(*) FROM public.audit_logs WHERE tenant_id = $1),
                (SELECT current_hash::text FROM public.audit_logs WHERE tenant_id = $1 ORDER BY id DESC LIMIT 1)",
    )
    .bind(tenant).fetch_one(&state.db).await.unwrap()
}

async fn verify_staging(
    app: &Router,
    state: &AppState,
    fixture: &Fixture,
    tokens: [&str; 4],
    measured: DateTime<Utc>,
) {
    let [staff, admin, viewer, other] = tokens;
    for (index, source, stored) in [(1, "LIS_AUTO", "LIS"), (2, "ANALYZER_AUTO", "EDGE")] {
        let stage = Uuid::new_v4();
        let message: Uuid = sqlx::query_scalar(
            "INSERT INTO public.lis_device_messages (tenant_id,equipment_id,raw_payload)
             VALUES ($1,$2,'QC integration') RETURNING id",
        )
        .bind(fixture.tenant)
        .bind(fixture.equipment)
        .fetch_one(&state.db)
        .await
        .unwrap();
        sqlx::query(
            "INSERT INTO public.iqc_staged_points
              (tenant_id,batch_id,chain_id,source,source_message_id,measured_at,value)
              VALUES ($1,$2,$3,$4,$5,$6,100)",
        )
        .bind(fixture.tenant)
        .bind(stage)
        .bind(fixture.chain[index])
        .bind(source)
        .bind(message)
        .bind(measured)
        .execute(&state.db)
        .await
        .unwrap();
        let list = format!(
            "{BASE}/staging?source={source}&equipment_id={}",
            fixture.equipment
        );
        let preview_path = format!("{BASE}/staging/{stage}/preview");
        let approve_path = format!("{BASE}/staging/{stage}/approve");
        let (code, inbox) = request(app, Method::GET, &list, Some(staff), Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{inbox}");
        assert_eq!(inbox["data"]["items"][0]["id"], stage.to_string());
        assert_eq!(inbox["data"]["items"][0]["source"], source);
        let (code, _) = request(app, Method::GET, &list, Some(viewer), Value::Null).await;
        assert_eq!(code, StatusCode::FORBIDDEN);
        for (token, expected) in [
            (viewer, StatusCode::FORBIDDEN),
            (other, StatusCode::NOT_FOUND),
        ] {
            let (code, _) =
                request(app, Method::POST, &preview_path, Some(token), Value::Null).await;
            assert_eq!(code, expected);
            let (code, _) = request(
                app,
                Method::POST,
                &approve_path,
                Some(token),
                json!({"review_key": "unreviewed"}),
            )
            .await;
            assert_eq!(code, expected);
        }
        let before = iqc_write_snapshot(state, fixture.tenant).await;
        let (code, preview) =
            request(app, Method::POST, &preview_path, Some(staff), Value::Null).await;
        assert_eq!(code, StatusCode::OK, "{preview}");
        assert_eq!(iqc_write_snapshot(state, fixture.tenant).await, before);
        let approval = json!({"review_key": preview["data"]["review_key"]});
        let (code, _) = request(
            app,
            Method::POST,
            &approve_path,
            Some(staff),
            approval.clone(),
        )
        .await;
        assert_eq!(code, StatusCode::FORBIDDEN);
        let (code, saved) = request(
            app,
            Method::POST,
            &approve_path,
            Some(admin),
            approval.clone(),
        )
        .await;
        assert_eq!(code, StatusCode::CREATED, "{saved}");
        let (code, _) = request(app, Method::POST, &approve_path, Some(admin), approval).await;
        assert_eq!(code, StatusCode::CONFLICT);
        let db_source: String = sqlx::query_scalar(
            "SELECT r.source FROM public.iqc_staged_points s
             JOIN public.iqc_runs r ON (r.tenant_id,r.id)=(s.tenant_id,s.approved_run_id)
             WHERE s.tenant_id=$1 AND s.batch_id=$2",
        )
        .bind(fixture.tenant)
        .bind(stage)
        .fetch_one(&state.db)
        .await
        .unwrap();
        assert_eq!(db_source, stored);
        let audited_message: String = sqlx::query_scalar(
            "SELECT after_json #>> '{staging_origin,source_message_id}'
             FROM public.audit_logs WHERE tenant_id=$1 AND action='IQC_RECORD_RUN'
               AND after_json #>> '{staging_origin,batch_id}' = $2",
        )
        .bind(fixture.tenant)
        .bind(stage.to_string())
        .fetch_one(&state.db)
        .await
        .unwrap();
        assert_eq!(audited_message, message.to_string());
        let day = (measured + Duration::hours(7)).date_naive();
        let (code, history) = request(
            app,
            Method::GET,
            &format!(
                "{BASE}/runs?from={day}&to={day}&source={source}&equipment_id={}",
                fixture.equipment
            ),
            Some(viewer),
            Value::Null,
        )
        .await;
        assert_eq!(code, StatusCode::OK, "{history}");
        assert_eq!(
            history["data"]["items"][0]["batch_id"],
            saved["data"]["batch_id"]
        );
    }
}

/// Kiểm thử Gói mở rộng Tab 2: đọc biểu đồ đa Mức + đa Lô trong 1 request,
/// quyền chỉ đọc VIEWER, phát hiện lô lịch sử theo khoảng ngày và chặn IDOR chéo tenant (gồm hỗn hợp ID).
#[tokio::test]
async fn iqc_multi_series_chart_viewer_and_cross_tenant_idor() {
    let (app, state) = test_env();
    let staff_a = login(&app, "LABA-KTV").await;
    let viewer_a = login(&app, "LABA-VWR").await;
    let admin_b = login(&app, "LABB-ADM").await;
    let fx = fixture(&state, "QUANT").await;

    let day = vietnam_today() - Duration::days(1);
    let from = day - Duration::days(10);
    let start = local_midnight(day);

    // Tạo thêm lô thứ 2 đang hoạt động (reset_on_lot_change = false) và lô lịch sử đã hết hạn cho Mức 1
    let mut tx = state.db.begin().await.unwrap();
    let lot1_b: Uuid = sqlx::query_scalar(
        "INSERT INTO public.qc_lots (tenant_id,lot_number,name,department,level,closed_expiry_date)
         VALUES ($1,$2,'Lô 2 Mức 1',$3,'L1',$4) RETURNING id",
    )
    .bind(fx.tenant)
    .bind(format!("LOT-1B-{}", &fx.test.simple().to_string()[..6]))
    .bind(&fx.department)
    .bind(day + Duration::days(60))
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let chain1_b: Uuid = sqlx::query_scalar(
        "INSERT INTO public.iqc_chains (tenant_id,equipment_id,test_id,qc_lot_id,level_no)
         VALUES ($1,$2,$3,$4,1) RETURNING id",
    )
    .bind(fx.tenant)
    .bind(fx.equipment)
    .bind(fx.test)
    .bind(lot1_b)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    sqlx::query(
        "INSERT INTO public.iqc_westgard_configs
         (tenant_id,chain_id,rules_json,across_level_enabled,reset_on_lot_change,auto_sigma_mode)
         VALUES ($1,$2,'{\"1-2s\":true,\"1-3s\":true,\"2-2s\":true,\"R-4s\":true}'::jsonb,true,false,false)",
    )
    .bind(fx.tenant)
    .bind(chain1_b)
    .execute(&mut *tx)
    .await
    .unwrap();

    let lot1_old: Uuid = sqlx::query_scalar(
        "INSERT INTO public.qc_lots (tenant_id,lot_number,name,department,level,closed_expiry_date)
         VALUES ($1,$2,'Lô cũ Mức 1',$3,'L1',$4) RETURNING id",
    )
    .bind(fx.tenant)
    .bind(format!("LOT-1OLD-{}", &fx.test.simple().to_string()[..6]))
    .bind(&fx.department)
    .bind(day - Duration::days(1))
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let chain1_old: Uuid = sqlx::query_scalar(
        "INSERT INTO public.iqc_chains (tenant_id,equipment_id,test_id,qc_lot_id,level_no)
         VALUES ($1,$2,$3,$4,1) RETURNING id",
    )
    .bind(fx.tenant)
    .bind(fx.equipment)
    .bind(fx.test)
    .bind(lot1_old)
    .fetch_one(&mut *tx)
    .await
    .unwrap();

    // Thiết lập mục tiêu cho 3 mức gốc + lô 2 + lô cũ
    for (cid, mean, sd) in [
        (fx.chain[0], 5.0_f64, 0.2_f64),
        (fx.chain[1], 10.0_f64, 0.5_f64),
        (fx.chain[2], 20.0_f64, 1.0_f64),
        (chain1_b, 5.4_f64, 0.25_f64),
        (chain1_old, 4.9_f64, 0.2_f64),
    ] {
        sqlx::query(
            "INSERT INTO public.iqc_control_limits
             (tenant_id,chain_id,effective_from,target_mean,target_sd,tea_percent,source_type)
             VALUES ($1,$2,$3,$4,$5,10,'LAB_ESTABLISHED')",
        )
        .bind(fx.tenant)
        .bind(cid)
        .bind(from - Duration::days(30))
        .bind(mean)
        .bind(sd)
        .execute(&mut *tx)
        .await
        .unwrap();
    }

    // Tạo 1 chuỗi thật ở Lab B để thử tấn công hỗn hợp chain_ids (1 của Lab B + 1 của Lab A)
    let tenant_b: Uuid =
        sqlx::query_scalar("SELECT tenant_id FROM public.users WHERE employee_code = 'LABB-ADM'")
            .fetch_one(&mut *tx)
            .await
            .unwrap();
    let eq_b: Uuid = sqlx::query_scalar(
        "SELECT id FROM public.equipment WHERE tenant_id = $1 AND NOT is_deleted LIMIT 1",
    )
    .bind(tenant_b)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let test_b: Uuid = sqlx::query_scalar(
        "SELECT id FROM public.test_catalogs WHERE tenant_id = $1 AND is_active LIMIT 1",
    )
    .bind(tenant_b)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let lot_b: Uuid = sqlx::query_scalar(
        "INSERT INTO public.qc_lots (tenant_id,lot_number,name,department,level,closed_expiry_date)
         VALUES ($1,$2,'Lô Lab B','BIOCHEMISTRY','L1',$3) RETURNING id",
    )
    .bind(tenant_b)
    .bind(format!("LOT-B-{}", &fx.test.simple().to_string()[..6]))
    .bind(day + Duration::days(60))
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    let chain_b: Uuid = sqlx::query_scalar(
        "INSERT INTO public.iqc_chains (tenant_id,equipment_id,test_id,qc_lot_id,level_no)
         VALUES ($1,$2,$3,$4,1) RETURNING id",
    )
    .bind(tenant_b)
    .bind(eq_b)
    .bind(test_b)
    .bind(lot_b)
    .fetch_one(&mut *tx)
    .await
    .unwrap();
    tx.commit().await.unwrap();

    // Ghi 1 lượt lịch sử cho lô cũ vào day - 5 (còn hạn tại ngày chạy)
    let (st_old, old_body) = run(
        &app,
        &staff_a,
        local_midnight(day - Duration::days(5)) + Duration::hours(8),
        json!([{ "chain_id": chain1_old, "value": 4.95 }]),
        false,
    )
    .await;
    assert_eq!(st_old, StatusCode::CREATED, "{old_body}");

    // Ghi 1 lượt đa mức (L1 +2.5SD, L2 -2.2SD -> R-4s ACROSS_LEVEL, L3 +0.2SD)
    let (st_multi, multi_body) = run(
        &app,
        &staff_a,
        start + Duration::hours(8),
        json!([
            { "chain_id": fx.chain[0], "value": 5.50 },
            { "chain_id": fx.chain[1], "value": 8.90 },
            { "chain_id": fx.chain[2], "value": 20.20 }
        ]),
        true,
    )
    .await;
    assert_eq!(st_multi, StatusCode::CREATED, "{multi_body}");
    let shared_batch_id = multi_body["data"]["batch_id"].as_str().unwrap().to_string();

    // Ghi 1 lượt trên lô thứ 2 của Mức 1
    let (st_b2, b2_body) = run(
        &app,
        &staff_a,
        start + Duration::hours(10),
        json!([{ "chain_id": chain1_b, "value": 5.45 }]),
        false,
    )
    .await;
    assert_eq!(st_b2, StatusCode::CREATED, "{b2_body}");

    // 1) GET /chains không có `from` (Tab 1) KHÔNG trả lô hết hạn; có `from` (Tab 2) CÓ trả lô hết hạn có điểm trong khoảng ngày
    let (st_no_from, no_from) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chains?equipment_id={}&test_id={}&on={day}",
            fx.equipment, fx.test
        ),
        Some(&viewer_a),
        Value::Null,
    )
    .await;
    assert_eq!(st_no_from, StatusCode::OK, "{no_from}");
    let ids_no_from: Vec<&str> = no_from["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c["id"].as_str())
        .collect();
    assert!(!ids_no_from.contains(&chain1_old.to_string().as_str()));

    let (st_with_from, with_from) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chains?equipment_id={}&test_id={}&on={day}&from={from}",
            fx.equipment, fx.test
        ),
        Some(&viewer_a),
        Value::Null,
    )
    .await;
    assert_eq!(st_with_from, StatusCode::OK, "{with_from}");
    let old_chain_entry = with_from["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["id"].as_str() == Some(&chain1_old.to_string()))
        .expect("Lô cũ có điểm trong [from, on] phải xuất hiện cho Tab 2");
    assert_eq!(old_chain_entry["is_active_on_day"], false);

    // 2) VIEWER đọc đa chuỗi trong 1 lần gọi bằng `chain_ids`
    let chain_ids_param = format!(
        "{},{},{},{}",
        fx.chain[0], fx.chain[1], fx.chain[2], chain1_b
    );
    let (st_chart, chart_body) = request(
        &app,
        Method::GET,
        &format!("{BASE}/chart?chain_ids={chain_ids_param}&from={from}&to={day}"),
        Some(&viewer_a),
        Value::Null,
    )
    .await;
    assert_eq!(st_chart, StatusCode::OK, "{chart_body}");
    let series = chart_body["data"]["series"]
        .as_array()
        .expect("series phải là mảng");
    assert_eq!(series.len(), 4);
    let s_l1 = series
        .iter()
        .find(|s| s["chain_id"].as_str() == Some(&fx.chain[0].to_string()))
        .unwrap();
    let s_l2 = series
        .iter()
        .find(|s| s["chain_id"].as_str() == Some(&fx.chain[1].to_string()))
        .unwrap();
    let s_l1_b = series
        .iter()
        .find(|s| s["chain_id"].as_str() == Some(&chain1_b.to_string()))
        .unwrap();
    assert_eq!(s_l1["level_no"], 1);
    assert_eq!(s_l1["reset_on_lot_change"], true);
    assert_eq!(s_l1_b["reset_on_lot_change"], false);
    assert_eq!(s_l1["points"][0]["batch_id"], shared_batch_id);
    assert_eq!(s_l2["points"][0]["batch_id"], shared_batch_id);
    assert!(
        s_l1["points"][0]["violations"]
            .as_array()
            .unwrap()
            .iter()
            .any(|v| v["rule_code"] == "R-4s" && v["scope"] == "ACROSS_LEVEL"),
        "Phải trả về luật liên mức R-4s trong chuỗi L1: {s_l1}"
    );
    assert_eq!(
        s_l1["points"][0]["actor_name"].as_str(),
        Some("Ky thuat vien Lab A")
    );

    // 3) VIEWER lọc theo equipment_id + test_id + levels + qc_lot_ids trong 1 request
    let (st_filter, filter_body) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chart?equipment_id={}&test_id={}&levels=1,2&qc_lot_ids={},{}&from={from}&to={day}",
            fx.equipment, fx.test, fx.lots[0], fx.lots[1]
        ),
        Some(&viewer_a),
        Value::Null,
    )
    .await;
    assert_eq!(st_filter, StatusCode::OK, "{filter_body}");
    let filtered = filter_body["data"]["series"].as_array().unwrap();
    assert_eq!(filtered.len(), 2);

    // 4) Chặn IDOR chéo tenant (toàn bộ foreign, hỗn hợp own + foreign, và chế độ lọc)
    let (st_idor_all, _) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chart?chain_ids={},{}&from={from}&to={day}",
            fx.chain[0], fx.chain[1]
        ),
        Some(&admin_b),
        Value::Null,
    )
    .await;
    assert_eq!(st_idor_all, StatusCode::NOT_FOUND);

    let (st_idor_mixed_b, _) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chart?chain_ids={chain_b},{}&from={from}&to={day}",
            fx.chain[0]
        ),
        Some(&admin_b),
        Value::Null,
    )
    .await;
    assert_eq!(st_idor_mixed_b, StatusCode::NOT_FOUND);

    let (st_idor_mixed_a, _) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chart?chain_ids={},{chain_b}&from={from}&to={day}",
            fx.chain[0]
        ),
        Some(&viewer_a),
        Value::Null,
    )
    .await;
    assert_eq!(st_idor_mixed_a, StatusCode::NOT_FOUND);

    let (st_idor_filter, idor_filter) = request(
        &app,
        Method::GET,
        &format!(
            "{BASE}/chart?equipment_id={}&test_id={}&levels=1,2&from={from}&to={day}",
            fx.equipment, fx.test
        ),
        Some(&admin_b),
        Value::Null,
    )
    .await;
    assert_eq!(st_idor_filter, StatusCode::OK, "{idor_filter}");
    assert_eq!(idor_filter["data"]["series"].as_array().unwrap().len(), 0);

    // 5) Kiểm tra tham số sai bị chặn 422
    for bad_uri in [
        format!(
            "{BASE}/chart?chain_id={}&chain_ids={}&from={from}&to={day}",
            fx.chain[0], fx.chain[1]
        ),
        format!("{BASE}/chart?chain_ids=not-a-uuid&from={from}&to={day}"),
        format!("{BASE}/chart?chain_ids=&from={from}&to={day}"),
        format!(
            "{BASE}/chart?equipment_id={}&test_id={}&levels=1,4&from={from}&to={day}",
            fx.equipment, fx.test
        ),
        format!("{BASE}/chart?from={from}&to={day}"),
    ] {
        let (code, body) = request(&app, Method::GET, &bad_uri, Some(&viewer_a), Value::Null).await;
        assert_eq!(
            code,
            StatusCode::UNPROCESSABLE_ENTITY,
            "uri={bad_uri} body={body}"
        );
    }
}
