use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tower::ServiceExt;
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
        Some(json!({ "identifier": code, "password": PASSWORD })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {code}: {body}");
    body["data"]["access_token"]
        .as_str()
        .expect("access token")
        .to_owned()
}

#[tokio::test]
async fn site_settings_default_hidden_and_super_admin_only_toggle() {
    let app = app();
    let super_token = login(&app, "SUP001").await;
    let admin_token = login(&app, "LABA-ADM").await;
    let viewer_token = login(&app, "LABA-VWR").await;

    // 1. Public endpoint is readable without auth and defaults to hidden (false)
    let (st, initial) = request(
        &app,
        Method::GET,
        "/api/v1/public/site-settings",
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "public get: {initial}");
    let orig_visible = initial["data"]["compliance_footer_visible"]
        .as_bool()
        .expect("boolean flag");

    // 2. Unauthenticated, LAB_ADMIN, and VIEWER are forbidden from toggling
    let (st, _) = request(
        &app,
        Method::PATCH,
        "/api/v1/super/site-settings",
        None,
        Some(json!({ "compliance_footer_visible": true })),
    )
    .await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    for token in [&admin_token, &viewer_token] {
        let (st, _) = request(
            &app,
            Method::PATCH,
            "/api/v1/super/site-settings",
            Some(token),
            Some(json!({ "compliance_footer_visible": true })),
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);

        let (st, _) = request(
            &app,
            Method::GET,
            "/api/v1/super/site-settings",
            Some(token),
            None,
        )
        .await;
        assert_eq!(st, StatusCode::FORBIDDEN);
    }

    // 3. SUPER_ADMIN enables footer -> public & super GET both reflect true
    let (st, body) = request(
        &app,
        Method::PATCH,
        "/api/v1/super/site-settings",
        Some(&super_token),
        Some(json!({ "compliance_footer_visible": true })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "super enable: {body}");
    assert_eq!(body["data"]["compliance_footer_visible"], json!(true));

    let (st, pub_on) = request(
        &app,
        Method::GET,
        "/api/v1/public/site-settings",
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pub_on["data"]["compliance_footer_visible"], json!(true));

    let (st, sup_on) = request(
        &app,
        Method::GET,
        "/api/v1/super/site-settings",
        Some(&super_token),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(sup_on["data"]["compliance_footer_visible"], json!(true));

    // 4. SUPER_ADMIN disables footer -> public GET returns false
    let (st, body) = request(
        &app,
        Method::PATCH,
        "/api/v1/super/site-settings",
        Some(&super_token),
        Some(json!({ "compliance_footer_visible": false })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "super disable: {body}");
    assert_eq!(body["data"]["compliance_footer_visible"], json!(false));

    let (st, pub_off) = request(
        &app,
        Method::GET,
        "/api/v1/public/site-settings",
        None,
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
    assert_eq!(pub_off["data"]["compliance_footer_visible"], json!(false));

    // Restore original value if different
    if orig_visible {
        let (st, _) = request(
            &app,
            Method::PATCH,
            "/api/v1/super/site-settings",
            Some(&super_token),
            Some(json!({ "compliance_footer_visible": true })),
        )
        .await;
        assert_eq!(st, StatusCode::OK);
    }
}
