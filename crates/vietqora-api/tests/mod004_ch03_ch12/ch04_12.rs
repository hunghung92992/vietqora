use crate::{SHA_A, SHA_B, login, req, req_raw, setup};
use axum::http::{Method, StatusCode};
use serde_json::{Value, json};
use uuid::Uuid;

#[tokio::test]
async fn mod004_ch04_12_live_links_and_excel_zip_roundtrip() {
    let (app, state) = setup();
    let (admin, staff, viewer) = (
        login(&app, "LABA-ADM").await,
        login(&app, "LABA-KTV").await,
        login(&app, "LABA-VWR").await,
    );
    let max_y: Option<i32> = sqlx::query_scalar(
        "SELECT GREATEST(COALESCE((SELECT MAX(fiscal_year) FROM public.iso2429_cabinets WHERE fiscal_year>=2040),2039), COALESCE((SELECT MAX(fiscal_year) FROM public.satisfaction_surveys WHERE fiscal_year>=2040),2039))",
    )
    .fetch_one(&state.db)
    .await
    .expect("max year");
    let year = max_y.unwrap_or(2039) + 1;
    let uid_tag = &Uuid::new_v4().simple().to_string()[..6];

    // Create cabinet + patch 2.1 to D to test Excel score round-trip
    let (st_c, cab) = req(
        &app,
        Method::GET,
        &format!("/api/v1/iso2429/cabinets/{year}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st_c, StatusCode::OK, "cab: {cab}");
    let eval_2_1 = cab["data"]["evaluations"]
        .as_array()
        .expect("evals")
        .iter()
        .find(|e| e["criterion_code"] == "2.1")
        .expect("2.1")["id"]
        .as_str()
        .expect("id");
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("/api/v1/iso2429/evaluations/{eval_2_1}"),
            Some(&admin),
            Some(json!({"status":"D","sub_items_json":[]}))
        )
        .await
        .0,
        StatusCode::OK
    );

    // CH04 survey + Zero-PII + summary RBAC
    let (st_s, sv) = req(
        &app,
        Method::POST,
        "/api/v1/iso2429/surveys",
        Some(&admin),
        Some(json!({"fiscal_year": year, "token_hash": SHA_A})),
    )
    .await;
    assert_eq!(st_s, StatusCode::OK, "survey: {sv}");
    let sid = sv["data"]["id"].as_str().expect("sid");
    assert_eq!(
        req(
            &app,
            Method::POST,
            &format!("/api/v1/iso2429/surveys/{sid}/responses"),
            Some(&admin),
            Some(json!({"respondent_token": SHA_B, "answers_json": {"note": "PID|1234567890"}}))
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        req(
            &app,
            Method::POST,
            &format!("/api/v1/iso2429/surveys/{sid}/responses"),
            Some(&admin),
            Some(json!({"respondent_token": SHA_B, "answers_json": {"score": 5}}))
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        req(
            &app,
            Method::GET,
            &format!("/api/v1/iso2429/surveys/{sid}/summary"),
            Some(&staff),
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        req(
            &app,
            Method::GET,
            &format!("/api/v1/iso2429/surveys/{sid}/summary"),
            Some(&viewer),
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let (st_sum, sum) = req(
        &app,
        Method::GET,
        &format!("/api/v1/iso2429/surveys/{sid}/summary"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(
        (st_sum, sum["data"]["total_responses"].as_i64()),
        (StatusCode::OK, Some(1))
    );

    // CH08..CH12 CRUD + GET without ?year (regression test for bind param $2)
    assert_eq!(req(&app, Method::POST, "/api/v1/iso2429/sample-rejections", Some(&admin), Some(json!({"fiscal_year": year, "rejected_at": "2026-06-01T08:00:00Z", "reason_code": "HEMOLYSIS", "sample_code_hash": SHA_A}))).await.0, StatusCode::OK);
    assert_eq!(req(&app, Method::POST, "/api/v1/iso2429/critical-values", Some(&admin), Some(json!({"fiscal_year": year, "reported_at": "2026-06-01T08:15:00Z", "analyte_code": "K+", "result_band": ">6.5", "notification_channel": "PHONE"}))).await.0, StatusCode::OK);
    assert_eq!(req(&app, Method::POST, "/api/v1/iso2429/transmission-audits", Some(&admin), Some(json!({"fiscal_year": year, "source_system": "LIS", "target_system": "HIS", "checked_at": "2026-06-01T09:00:00Z", "outcome": "PASS"}))).await.0, StatusCode::OK);
    let (st_rk, rk) = req(&app, Method::POST, "/api/v1/iso2429/risks", Some(&admin), Some(json!({"risk_code": format!("RK-{uid_tag}"), "description": "Rui ro nhiet do tu lanh", "probability": 3, "severity": 4, "review_year": year}))).await;
    assert_eq!(
        (st_rk, rk["data"]["risk_score"].as_i64()),
        (StatusCode::OK, Some(12))
    );
    assert_eq!(
        req(
            &app,
            Method::GET,
            "/api/v1/iso2429/risks",
            Some(&viewer),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(req(&app, Method::POST, "/api/v1/iso2429/env-logs", Some(&admin), Some(json!({"fiscal_year": year, "location_code": "LAB-1", "measured_at": "2026-06-01T07:00:00Z", "temperature_c": 22.5, "humidity_pct": 55.0}))).await.0, StatusCode::OK);
    assert_eq!(
        req(
            &app,
            Method::GET,
            "/api/v1/iso2429/env-logs",
            Some(&viewer),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(req(&app, Method::POST, "/api/v1/iso2429/safety-checks", Some(&viewer), Some(json!({"fiscal_year": year, "equipment_type": "EYEWASH", "checked_at": "2026-06-01T07:00:00Z", "outcome": "PASS"}))).await.0, StatusCode::FORBIDDEN);

    // Live links: allowed for VIEWER and contains zero financial/VND keys
    let (st_ll, ll) = req(
        &app,
        Method::GET,
        &format!("/api/v1/iso2429/cabinets/{year}/live-links"),
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(st_ll, StatusCode::OK, "live-links: {ll}");
    let ll_str = ll.to_string().to_ascii_lowercase();
    assert!(!ll_str.contains("vnd") && !ll_str.contains("price") && !ll_str.contains("cost"));

    // Excel 16-sheet export -> import round-trip + invalid payload 422 + ZIP export for VIEWER
    let (st_x, xlsx) = req_raw(
        &app,
        Method::GET,
        &format!("/api/v1/iso2429/cabinets/{year}/export/xlsx"),
        Some(&viewer),
        None,
        Vec::new(),
    )
    .await;
    assert_eq!(st_x, StatusCode::OK);
    assert_eq!(&xlsx[..2], b"PK");
    assert_eq!(
        req_raw(
            &app,
            Method::POST,
            &format!("/api/v1/iso2429/cabinets/{year}/import/xlsx"),
            Some(&staff),
            Some("application/octet-stream"),
            xlsx.clone()
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        req_raw(
            &app,
            Method::POST,
            &format!("/api/v1/iso2429/cabinets/{year}/import/xlsx"),
            Some(&admin),
            Some("application/octet-stream"),
            b"not-a-zip".to_vec()
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (st_imp, imp_raw) = req_raw(
        &app,
        Method::POST,
        &format!("/api/v1/iso2429/cabinets/{year}/import/xlsx"),
        Some(&admin),
        Some("application/octet-stream"),
        xlsx,
    )
    .await;
    let imp: Value = serde_json::from_slice(&imp_raw).unwrap_or_default();
    assert_eq!(st_imp, StatusCode::OK, "import: {imp}");
    assert_eq!(imp["data"]["updated_count"], 169);
    assert!(imp["data"]["score"]["earned"].as_f64().unwrap_or(0.0) > 0.0);
    let (st_z, zip) = req_raw(
        &app,
        Method::GET,
        &format!("/api/v1/iso2429/cabinets/{year}/export/zip"),
        Some(&viewer),
        None,
        Vec::new(),
    )
    .await;
    assert_eq!(st_z, StatusCode::OK);
    assert_eq!(&zip[..2], b"PK");
}
