//! Shared test setup and request helpers for MOD-016 integration tests.
use axum::{
    Router,
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use tower::ServiceExt;
use vietqora_api::{AppState, Config, build_router};

pub const PASSWORD: &str = "VietqoraDemo#2026";

pub fn setup() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let config = Config::from_env().expect("local test config");
    let state = AppState::from_config(&config).expect("local test state");
    (
        build_router(state.clone(), &config.cors_allowed_origins),
        state,
    )
}

pub async fn send(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, axum::http::HeaderMap, Vec<u8>) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(value) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {value}"));
    }
    let request = if let Some(value) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(value.to_string()))
            .expect("request")
    } else {
        builder.body(Body::empty()).expect("request")
    };
    let response = app.clone().oneshot(request).await.expect("response");
    let status = response.status();
    let headers = response.headers().clone();
    let bytes = axum::body::to_bytes(response.into_body(), 8 * 1024 * 1024)
        .await
        .expect("body")
        .to_vec();
    (status, headers, bytes)
}

pub async fn login(app: &Router, code: &str) -> String {
    let (status, _, bytes) = send(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"identifier":code,"password":PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {code}");
    serde_json::from_slice::<Value>(&bytes).expect("login JSON")["data"]["access_token"]
        .as_str()
        .expect("access token")
        .to_owned()
}

pub fn json_body(bytes: &[u8]) -> Value {
    serde_json::from_slice(bytes).unwrap_or_else(|_| json!({}))
}
