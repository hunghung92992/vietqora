use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use vietqora_api::{AppState, Config, build_router};

const PASSWORD: &str = "VietqoraDemo#2026";
fn app() -> Router {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("local test configuration");
    let state = AppState::from_config(&cfg).expect("local test state");
    build_router(state, &cfg.cors_allowed_origins)
}
async fn request(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let req = if let Some(body) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("request")
    } else {
        builder.body(Body::empty()).expect("request")
    };
    let response = app.clone().oneshot(req).await.expect("router response");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .expect("body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({})),
    )
}
async fn login(app: &Router, code: &str) -> String {
    let (status, body) = request(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"identifier":code,"password":PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {code}: {body}");
    body["data"]["access_token"]
        .as_str()
        .expect("access token")
        .to_owned()
}
fn tag() -> String {
    Uuid::new_v4().simple().to_string()[..10].to_owned()
}

#[tokio::test]
async fn knowledge_scopes_search_permissions_viewer_practice_and_zero_pii() {
    let app = app();
    let admin = login(&app, "LABA-ADM").await;
    let qa = login(&app, "LABA-QA").await;
    let viewer = login(&app, "LABA-VWR").await;
    let lab_b = login(&app, "LABB-ADM").await;
    let staff = login(&app, "LABA-KTV").await;
    let marker = tag();
    let (status,created)=request(&app,Method::POST,"/api/v1/knowledge/items",Some(&qa),Some(json!({"module_code":"MOD-005","scope":"LAB","title":format!("Tieu ban khong dau {marker}"),"slug":format!("tieu-ban-{marker}"),"content_json":{"body":"Bai hoc vi du","quiz":[{"answer":"A"}]}}))).await;
    assert_eq!(status, StatusCode::OK, "create: {created}");
    let id = created["data"]["id"].as_str().expect("item id");
    let (status, body) = request(&app, Method::POST, "/api/v1/files/presign", Some(&staff), Some(json!({"owner_module":"MOD-005","owner_id":id,"file_name":"slide.jpg","mime_type":"image/jpeg","file_size_bytes":100,"client_sha256":"0000000000000000000000000000000000000000000000000000000000000000"}))).await;
    assert_eq!(
        status,
        StatusCode::FORBIDDEN,
        "staff upload without scoped module: {body}"
    );
    let (status, _) = request(
        &app,
        Method::POST,
        &format!("/api/v1/knowledge/items/{id}/publish"),
        Some(&qa),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, found) = request(
        &app,
        Method::GET,
        &format!(
            "/api/v1/knowledge/items?module_code=MOD-005&q=tieu%20ban%20khong%20dau%20{marker}"
        ),
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "search: {found}");
    assert!(
        found["data"]
            .as_array()
            .is_some_and(|rows| !rows.is_empty())
    );
    let (status, body) = request(
        &app,
        Method::GET,
        &format!("/api/v1/knowledge/items/{id}"),
        Some(&lab_b),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND, "cross Lab: {body}");
    let (status, body) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/knowledge/items/{id}"),
        Some(&viewer),
        Some(json!({"title":"tamper"})),
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN, "viewer edit: {body}");
    let (status, body) = request(
        &app,
        Method::POST,
        &format!("/api/v1/knowledge/items/{id}/practice"),
        Some(&viewer),
        Some(json!({"answers_json":{"answers":["A"]}})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "viewer practice: {body}");
    assert_eq!(body["data"]["score_pct"], 100.0);
    let (status, _) = request(
        &app,
        Method::GET,
        "/api/v1/knowledge/practice/me",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status,body)=request(&app,Method::POST,"/api/v1/knowledge/items",Some(&qa),Some(json!({"module_code":"MOD-005","scope":"LAB","title":"Phone 0912345678","slug":format!("bad-{marker}"),"content_json":{}}))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "PII: {body}");
    let (status,body)=request(&app,Method::POST,"/api/v1/knowledge/items",Some(&qa),Some(json!({"module_code":"MOD-007","scope":"LAB","title":"Wrong module edit","slug":format!("wrong-{marker}"),"content_json":{}}))).await;
    assert_eq!(status, StatusCode::FORBIDDEN, "scoped module: {body}");
    let (status, _) = request(
        &app,
        Method::POST,
        &format!("/api/v1/knowledge/items/{id}/archive"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = request(
        &app,
        Method::DELETE,
        &format!("/api/v1/knowledge/items/{id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::CONFLICT);
}

#[tokio::test]
#[ignore = "chờ M29 vá trigger knowledge_items_global_guard (M20 chèn NULL audit_logs và chặn mọi DELETE)"]
async fn global_update_and_draft_delete_wait_for_m29_trigger_fix() {
    let app = app();
    let super_admin = login(&app, "SUP001").await;
    let qa = login(&app, "LABA-QA").await;
    let marker = tag();
    let (status, body)=request(&app,Method::POST,"/api/v1/knowledge/items",Some(&super_admin),Some(json!({"module_code":"MOD-005","scope":"GLOBAL","title":format!("Global {marker}"),"slug":format!("global-{marker}"),"content_json":{}}))).await;
    assert_eq!(status, StatusCode::OK, "{body}");
    let (status, draft) = request(&app, Method::POST, "/api/v1/knowledge/items", Some(&qa), Some(json!({"module_code":"MOD-005","scope":"LAB","title":format!("Draft {marker}"),"slug":format!("draft-{marker}"),"content_json":{}}))).await;
    assert_eq!(status, StatusCode::OK, "{draft}");
    let draft_id = draft["data"]["id"].as_str().expect("draft id");
    let (status, _) = request(
        &app,
        Method::DELETE,
        &format!("/api/v1/knowledge/items/{draft_id}"),
        Some(&qa),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
}
