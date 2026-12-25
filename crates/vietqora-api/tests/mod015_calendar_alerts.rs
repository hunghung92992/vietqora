use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tokio_stream::StreamExt;
use tower::ServiceExt;
use uuid::Uuid;
use vietqora_api::{AppState, Config, build_router};

const PASSWORD: &str = "VietqoraDemo#2026";

fn setup() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("local test config");
    let state = AppState::from_config(&cfg).expect("local test state");
    let router = build_router(state.clone(), &cfg.cors_allowed_origins);
    (router, state)
}

async fn req(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let r = if let Some(v) = body {
        b.header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .expect("req")
    } else {
        b.body(Body::empty()).expect("req")
    };
    let resp = app.clone().oneshot(r).await.expect("resp");
    let st = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 2 * 1024 * 1024)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(json!({})))
}

async fn login(app: &Router, code: &str) -> String {
    let (st, body) = req(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"identifier": code, "password": PASSWORD})),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "login {code}: {body}");
    body["data"]["access_token"]
        .as_str()
        .expect("token")
        .to_owned()
}

#[tokio::test]
async fn mod015_sync_dedup_non_dismissible_auto_resolve_and_digest() {
    let (app, state) = setup();
    let admin = login(&app, "LABA-ADM").await;
    let lab_a = Uuid::parse_str("11111111-0000-4000-8000-000000000001").expect("lab a");
    let eq_id = Uuid::new_v4();
    let code = format!("EQ-M31-{}", &eq_id.simple().to_string()[..6]);
    sqlx::query(
        "insert into public.equipment(id,tenant_id,code,name,group_type,status) values($1,$2,$3,'May test M31','MAIN_ANALYZER','BROKEN')",
    )
    .bind(eq_id).bind(lab_a).bind(&code).execute(&state.db).await.expect("seed eq");

    // 1st sync creates alert; 2nd sync deduplicates (occurrence_count >= 2)
    let (st1, s1) = req(
        &app,
        Method::POST,
        "/api/v1/alerts/sync",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st1, StatusCode::OK, "sync1: {s1}");
    let (st2, s2) = req(
        &app,
        Method::POST,
        "/api/v1/alerts/sync",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st2, StatusCode::OK, "sync2: {s2}");

    let (st_l, list) = req(
        &app,
        Method::GET,
        "/api/v1/alerts?source_module=EQUIPMENT&open_only=true",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st_l, StatusCode::OK, "list: {list}");
    let found = list["data"]["alerts"]
        .as_array()
        .expect("alerts")
        .iter()
        .find(|a| a["payload_json"]["entity_id"] == eq_id.to_string())
        .expect("equipment alert found");
    assert!(found["occurrence_count"].as_i64().unwrap_or(0) >= 2);
    let alert_id = found["id"].as_str().expect("alert id");

    // Acknowledge + Digest preview
    let (st_ack, _) = req(
        &app,
        Method::POST,
        &format!("/api/v1/alerts/{alert_id}/acknowledge"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st_ack, StatusCode::OK);
    let (st_d, dig) = req(
        &app,
        Method::GET,
        "/api/v1/alerts/digest-preview",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st_d, StatusCode::OK, "digest: {dig}");
    assert_eq!(
        dig["data"]["source_counts"]
            .as_array()
            .expect("6 sources")
            .len(),
        6
    );

    // Fix equipment & sync again -> auto-resolved
    sqlx::query("update public.equipment set status='ACTIVE' where id=$1")
        .bind(eq_id)
        .execute(&state.db)
        .await
        .expect("fix eq");
    let (st3, s3) = req(
        &app,
        Method::POST,
        "/api/v1/alerts/sync",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st3, StatusCode::OK, "sync3: {s3}");
    assert!(s3["data"]["auto_resolved"].as_u64().unwrap_or(0) >= 1);

    // Seed non-dismissible alert and verify manual resolve is blocked
    let locked_id = Uuid::new_v4();
    sqlx::query(
        "insert into public.alerts(id,tenant_id,source_module,severity,is_non_dismissible,dedup_key) values($1,$2,'IQC','CRITICAL',true,$3)",
    )
    .bind(locked_id).bind(lab_a).bind(format!("iqc:test:{locked_id}"))
    .execute(&state.db).await.expect("seed locked alert");
    let (st_res, _) = req(
        &app,
        Method::POST,
        &format!("/api/v1/alerts/{locked_id}/resolve"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st_res, StatusCode::LOCKED);
    let _ = sqlx::query("delete from public.equipment where id=$1")
        .bind(eq_id)
        .execute(&state.db)
        .await;
}

#[tokio::test]
async fn mod015_cross_lab_viewer_rbac_handover_plan_ics_and_zero_pii() {
    let (app, _) = setup();
    let admin = login(&app, "LABA-ADM").await;
    let qa = login(&app, "LABA-QA").await;
    let viewer = login(&app, "LABA-VWR").await;
    let lab_b = login(&app, "LABB-ADM").await;

    // VIEWER read-only: blocked on mutations & admin settings
    for (m, p, b) in [
        (Method::POST, "/api/v1/alerts/sync", None),
        (Method::GET, "/api/v1/alerts/settings", None),
        (
            Method::POST,
            "/api/v1/calendar/events",
            Some(json!({"title":"Test","event_type":"AUDIT","start_at":"2026-04-01T08:00:00Z"})),
        ),
        (
            Method::POST,
            "/api/v1/shift-handovers",
            Some(json!({"department":"HS","shift_code":"CA1","handover_date":"2026-04-01"})),
        ),
    ] {
        let (st, _) = req(&app, m, p, Some(&viewer), b).await;
        assert_eq!(st, StatusCode::FORBIDDEN, "viewer must be 403 on {p}");
    }

    // Zero-PII blocks VN phone & PID|
    let (st_pii1, _) = req(&app, Method::POST, "/api/v1/calendar/events", Some(&admin), Some(json!({"title":"Goi 0912345678","event_type":"AUDIT","start_at":"2026-04-01T08:00:00Z"}))).await;
    assert_eq!(st_pii1, StatusCode::UNPROCESSABLE_ENTITY);
    let (st_pii2, _) = req(&app, Method::POST, "/api/v1/shift-handovers", Some(&admin), Some(json!({"department":"HS","shift_code":"CA1","handover_date":"2026-04-01","notes":"PID|999"}))).await;
    assert_eq!(st_pii2, StatusCode::UNPROCESSABLE_ENTITY);

    // Calendar create + Cross-Lab 404 + ICS CRLF/nosniff
    let (st_ev, ev) = req(&app, Method::POST, "/api/v1/calendar/events", Some(&admin), Some(json!({"title":"Hieu chuan dinh ky","event_type":"CALIBRATION","start_at":"2026-04-10T08:00:00Z","end_at":"2026-04-10T09:00:00Z"}))).await;
    assert_eq!(st_ev, StatusCode::OK, "create ev: {ev}");
    let ev_id = ev["data"]["id"].as_str().expect("ev id");
    let (st_x, _) = req(
        &app,
        Method::PATCH,
        &format!("/api/v1/calendar/events/{ev_id}"),
        Some(&lab_b),
        Some(
            json!({"title":"Tamper","event_type":"CALIBRATION","start_at":"2026-04-10T08:00:00Z"}),
        ),
    )
    .await;
    assert_eq!(st_x, StatusCode::NOT_FOUND);
    let ics_resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/calendar/events.ics")
                .header(header::AUTHORIZATION, format!("Bearer {viewer}"))
                .body(Body::empty())
                .expect("ics req"),
        )
        .await
        .expect("ics");
    assert_eq!(ics_resp.status(), StatusCode::OK);
    assert_eq!(
        ics_resp
            .headers()
            .get("x-content-type-options")
            .and_then(|v| v.to_str().ok()),
        Some("nosniff")
    );
    let ics_text = String::from_utf8(
        axum::body::to_bytes(ics_resp.into_body(), 1024 * 1024)
            .await
            .expect("bytes")
            .to_vec(),
    )
    .expect("utf8");
    assert!(ics_text.contains("BEGIN:VCALENDAR\r\n") && ics_text.contains("Hieu chuan dinh ky"));
    let _ = req(
        &app,
        Method::DELETE,
        &format!("/api/v1/calendar/events/{ev_id}"),
        Some(&admin),
        None,
    )
    .await;

    // Shift handover create + confirm + double-confirm 409
    let (st_h, h) = req(&app, Method::POST, "/api/v1/shift-handovers", Some(&admin), Some(json!({"department":"HOA_SINH","shift_code":"CA_SANG","handover_date":"2026-04-10","notes":"Ban giao binh thuong"}))).await;
    assert_eq!(st_h, StatusCode::OK, "handover: {h}");
    let h_id = h["data"]["id"].as_str().expect("h id");
    assert_eq!(
        req(
            &app,
            Method::POST,
            &format!("/api/v1/shift-handovers/{h_id}/confirm"),
            Some(&qa),
            None
        )
        .await
        .0,
        StatusCode::OK
    );
    assert_eq!(
        req(
            &app,
            Method::POST,
            &format!("/api/v1/shift-handovers/{h_id}/confirm"),
            Some(&qa),
            None
        )
        .await
        .0,
        StatusCode::CONFLICT
    );

    // Annual plan LOCKED SHA-256 + block edit after lock
    let (_, existing_plans) = req(
        &app,
        Method::GET,
        "/api/v1/calendar/annual-plans",
        Some(&admin),
        None,
    )
    .await;
    let used_years: std::collections::HashSet<i16> = existing_plans["data"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|p| p["plan_year"].as_i64().and_then(|y| i16::try_from(y).ok()))
        .collect();
    let year = (2032..=2200)
        .find(|y| !used_years.contains(y))
        .expect("available annual plan test year in 2032..=2200");
    assert_eq!(req(&app, Method::PUT, &format!("/api/v1/calendar/annual-plans/{year}"), Some(&admin), Some(json!({"title":"Ke hoach chat luong 2031","items_json":[{"name":"IQC","months":[1,4,7,10]}]}))).await.0, StatusCode::OK);
    let (st_ap, ap) = req(
        &app,
        Method::POST,
        &format!("/api/v1/calendar/annual-plans/{year}/approve"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st_ap, StatusCode::OK, "approve: {ap}");
    assert_eq!(ap["data"]["sha256"].as_str().expect("sha").len(), 64);
    assert_eq!(
        req(
            &app,
            Method::PUT,
            &format!("/api/v1/calendar/annual-plans/{year}"),
            Some(&admin),
            Some(json!({"title":"Sua sau khoa","items_json":[]}))
        )
        .await
        .0,
        StatusCode::CONFLICT
    );
}

#[tokio::test]
async fn mod015_sse_events_stream_is_tenant_isolated() {
    let (app, state) = setup();
    let admin = login(&app, "LABA-ADM").await;
    let lab_a = Uuid::parse_str("11111111-0000-4000-8000-000000000001").expect("lab a");
    let lab_b = Uuid::parse_str("22222222-0000-4000-8000-000000000002").expect("lab b");

    let resp = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::GET)
                .uri("/api/v1/events/stream")
                .header(header::AUTHORIZATION, format!("Bearer {admin}"))
                .body(Body::empty())
                .expect("sse req"),
        )
        .await
        .expect("sse resp");
    assert_eq!(resp.status(), StatusCode::OK);
    assert!(
        resp.headers()
            .get(header::CONTENT_TYPE)
            .and_then(|v| v.to_str().ok())
            .unwrap_or("")
            .starts_with("text/event-stream")
    );
    assert_eq!(
        resp.headers()
            .get(header::CACHE_CONTROL)
            .and_then(|v| v.to_str().ok()),
        Some("no-store")
    );

    state.alert_events.publish(vietqora_api::state::AlertEvent {
        tenant_id: lab_b,
        event_type: "LAB_B_SECRET".to_owned(),
        payload: json!({"secret": "must_not_leak"}),
    });
    state.alert_events.publish(vietqora_api::state::AlertEvent {
        tenant_id: lab_a,
        event_type: "ALERT_UPDATED".to_owned(),
        payload: json!({"marker": "lab_a_ok"}),
    });

    let mut stream = resp.into_body().into_data_stream();
    let chunk = tokio::time::timeout(std::time::Duration::from_secs(3), stream.next())
        .await
        .expect("sse chunk timeout")
        .expect("sse stream item")
        .expect("sse frame bytes");
    let text = String::from_utf8(chunk.to_vec()).expect("utf8");
    assert!(
        text.contains("ALERT_UPDATED") && text.contains("lab_a_ok"),
        "got: {text}"
    );
    assert!(!text.contains("LAB_B_SECRET") && !text.contains("must_not_leak"));
}
