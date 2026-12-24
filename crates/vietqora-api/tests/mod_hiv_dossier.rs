#![forbid(unsafe_code)]

use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tower::ServiceExt;
use vietqora_api::{AppState, Config, build_router};

const PASSWORD: &str = "VietqoraDemo#2026";

fn setup() -> Router {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("local test config");
    let state = AppState::from_config(&cfg).expect("local test state");
    build_router(state, &cfg.cors_allowed_origins)
}

async fn req_bytes(
    app: &Router,
    m: Method,
    uri: &str,
    tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Vec<u8>) {
    let mut b = Request::builder().method(m).uri(uri);
    if let Some(t) = tok {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let r = match body {
        Some(v) => b
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .expect("req"),
        None => b.body(Body::empty()).expect("req"),
    };
    let resp = app.clone().oneshot(r).await.expect("resp");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .expect("body");
    (status, bytes.to_vec())
}

async fn req(
    app: &Router,
    m: Method,
    uri: &str,
    tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (s, bytes) = req_bytes(app, m, uri, tok, body).await;
    (
        s,
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({})),
    )
}

async fn login(app: &Router, code: &str) -> String {
    let (s, body) = req(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"identifier": code, "password": PASSWORD})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "login {code}: {body}");
    body["data"]["access_token"]
        .as_str()
        .expect("token")
        .to_owned()
}

#[tokio::test]
async fn hiv_dossier_end_to_end_strategy3_storage_lock_exports_and_isolation() {
    let app = setup();
    let (adm_a, vwr_a, adm_b) = (
        login(&app, "LABA-ADM").await,
        login(&app, "LABA-VWR").await,
        login(&app, "LABB-ADM").await,
    );
    let year = 2029;
    let tag = uuid::Uuid::new_v4().simple().to_string();
    let short_tag = &tag[..8];

    // 1. Cabinet read: 8 drawers, 32 items, 13 templates.
    let (s, cab) = req(
        &app,
        Method::GET,
        &format!("/api/v1/hiv-dossier/cabinets/{year}"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(cab["data"]["drawers"].as_array().map(Vec::len), Some(8));
    assert_eq!(
        cab["data"]["evaluations"].as_array().map(Vec::len),
        Some(32)
    );
    assert_eq!(cab["data"]["templates"].as_array().map(Vec::len), Some(13));

    // 2. Evaluation PATCH + Zero-PII reject + VIEWER forbidden.
    let eval_url = format!("/api/v1/hiv-dossier/cabinets/{year}/evaluations/4.1");
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &eval_url,
            Some(&vwr_a),
            Some(json!({"status": "D"}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &eval_url,
            Some(&adm_a),
            Some(json!({"status": "D", "comment": "SDT 0912345678"}))
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    let (s, ev_ok) = req(
        &app,
        Method::PATCH,
        &eval_url,
        Some(&adm_a),
        Some(json!({"status": "D", "comment": "Đạt QĐ 2674/QĐ-BYT"})),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert!(ev_ok["data"]["passed_items"].as_i64().unwrap_or(0) >= 1);

    // 3. Strategy III SP1/SP2/SP3 panel CRUD + cross-tenant isolation.
    let (s, panel) = req(
        &app,
        Method::POST,
        "/api/v1/hiv-dossier/strategy-panels",
        Some(&adm_a),
        Some(json!({
            "panel_code": format!("CL3-{short_tag}"), "effective_from": "2026-01-01",
            "sp1_name": "Determine HIV-1/2", "sp1_principle": "Sắc ký miễn dịch",
            "sp2_name": "SD Bioline HIV-1/2 3.0", "sp2_principle": "Miễn dịch nhanh",
            "sp3_name": "Vikía HIV 1/2", "sp3_principle": "Miễn dịch nhanh khác kháng nguyên",
            "algorithm_note": "SP1+ SP2+ SP3+ => Dương tính"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let pid = panel["data"]["id"].as_str().expect("panel id");
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("/api/v1/hiv-dossier/strategy-panels/{pid}"),
            Some(&adm_b),
            Some(json!({"status": "RETIRED"}))
        )
        .await
        .0,
        StatusCode::NOT_FOUND
    );

    // 4. HIVBM005 -20C storage box + Zero-PII guard + anonymous IQC log.
    let (s, bx) = req(&app, Method::POST, "/api/v1/hiv-dossier/storage-boxes", Some(&adm_a), Some(json!({
        "freezer_code": "TU-AM20-A", "rack_code": "GIA-1", "box_code": format!("HIVBM005-{short_tag}"),
        "temperature_c": -20.0, "rows_count": 7, "cols_count": 10,
        "slots_json": [{"slot": 1, "code": "HIV-26-001", "status": "POS"}]
    }))).await;
    assert_eq!(s, StatusCode::OK);
    let bid = bx["data"]["id"].as_str().expect("box id");
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("/api/v1/hiv-dossier/storage-boxes/{bid}"),
            Some(&adm_a),
            Some(json!({"slots_json": [{"slot": 2, "code": "012345678901"}]}))
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        req(
            &app,
            Method::POST,
            "/api/v1/hiv-dossier/specimen-logs",
            Some(&adm_a),
            Some(json!({
                "log_type": "IQC_CT", "anonymous_code": format!("IQC-{short_tag}"),
                "reagent_or_unit": "Determine Lot A1", "result_summary": "Âm C+/T-, Dương C+/T+ Đạt"
            }))
        )
        .await
        .0,
        StatusCode::OK
    );

    // 5. Evidence CRUD + multi-item link + bidirectional toggle + inherit (0 S3 dup).
    let (s, ev) = req(
        &app,
        Method::POST,
        "/api/v1/hiv-dossier/evidence",
        Some(&adm_a),
        Some(json!({
            "item_code": "1.1", "related_item_codes": ["1.2"], "evidence_scope": "MULTI_YEAR",
            "valid_from_year": 2026, "source_kind": "LIVE_LINK",
            "live_link_json": {"url": "https://moh.gov.vn/hiv-qd-2674"},
            "file_name_snapshot": format!("QD_ThamDinh_HIV_{short_tag}"),
            "description": "Quyết định công nhận cơ sở XN khẳng định HIV"
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    let eid = ev["data"]["id"].as_str().expect("ev id");
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("/api/v1/hiv-dossier/evidence/{eid}"),
            Some(&adm_a),
            Some(json!({"status": "SUPERSEDED"}))
        )
        .await
        .1["data"]["status"],
        "SUPERSEDED"
    );
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("/api/v1/hiv-dossier/evidence/{eid}"),
            Some(&adm_a),
            Some(json!({"status": "ACTIVE"}))
        )
        .await
        .1["data"]["status"],
        "ACTIVE"
    );
    let (s, inh) = req(
        &app,
        Method::POST,
        &format!("/api/v1/hiv-dossier/cabinets/{year}/inherit-multi-year"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(inh["data"]["duplicated_s3_objects"], 0);

    // 6. Lock SHA-256 -> verify -> blocked write -> reopen.
    let (s, locked) = req(
        &app,
        Method::POST,
        &format!("/api/v1/hiv-dossier/cabinets/{year}/lock"),
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(
        locked["data"]["integrity_hash"].as_str().map(str::len),
        Some(64)
    );
    assert_eq!(
        req(
            &app,
            Method::GET,
            &format!("/api/v1/hiv-dossier/cabinets/{year}/verify"),
            Some(&vwr_a),
            None
        )
        .await
        .1["data"]["verified"],
        true
    );
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &eval_url,
            Some(&adm_a),
            Some(json!({"status": "K"}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        req(
            &app,
            Method::POST,
            &format!("/api/v1/hiv-dossier/cabinets/{year}/reopen"),
            Some(&adm_a),
            Some(json!({"reason": "Bổ sung minh chứng theo biên bản đoàn thẩm định"}))
        )
        .await
        .1["data"]["status"],
        "OPEN"
    );

    // 7. Binary exports (XLSX, ZIP, DOCX template) for both ADMIN and VIEWER.
    for tok in [&adm_a, &vwr_a] {
        for url in [
            format!("/api/v1/hiv-dossier/cabinets/{year}/export/xlsx"),
            format!("/api/v1/hiv-dossier/cabinets/{year}/export/zip"),
            "/api/v1/hiv-dossier/templates/HIVBM005/docx".to_owned(),
        ] {
            let (s, bytes) = req_bytes(&app, Method::GET, &url, Some(tok), None).await;
            assert_eq!(s, StatusCode::OK, "export {url}");
            assert!(bytes.starts_with(b"PK\x03\x04"));
        }
    }

    // 8. Scoped HIV drawer permissions (hiv_drawers: [4]) for LAB_STAFF.
    let ktv_a = login(&app, "LABA-KTV").await;
    let (_, users_body) = req(
        &app,
        Method::GET,
        "/api/v1/system-admin/users",
        Some(&adm_a),
        None,
    )
    .await;
    let ktv_user = users_body["data"]["users"]
        .as_array()
        .expect("users")
        .iter()
        .find(|u| u["employee_code"] == "LABA-KTV")
        .expect("LABA-KTV");
    let ktv_id = ktv_user["id"].as_str().expect("ktv id");
    let orig_scoped = ktv_user["scoped_permissions"].clone();

    let mut grant_scoped = orig_scoped.clone();
    grant_scoped["hiv_drawers"] = json!([4]);
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("/api/v1/system-admin/users/{ktv_id}"),
            Some(&adm_a),
            Some(json!({"scoped_permissions": grant_scoped}))
        )
        .await
        .0,
        StatusCode::OK
    );

    // KTV can edit Drawer 4 (item 4.1) but is forbidden on Drawer 1 (item 1.1) and cabinet lock.
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &eval_url,
            Some(&ktv_a),
            Some(json!({"status": "D", "comment": "KTV phân quyền Ngăn 4"}))
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("/api/v1/hiv-dossier/cabinets/{year}/evaluations/1.1"),
            Some(&ktv_a),
            Some(json!({"status": "D"}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        req(
            &app,
            Method::POST,
            &format!("/api/v1/hiv-dossier/cabinets/{year}/lock"),
            Some(&ktv_a),
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    // Restore original LABA-KTV scoped permissions.
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("/api/v1/system-admin/users/{ktv_id}"),
            Some(&adm_a),
            Some(json!({"scoped_permissions": orig_scoped}))
        )
        .await
        .0,
        StatusCode::OK
    );
}
