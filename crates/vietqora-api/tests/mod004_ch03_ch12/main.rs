mod ch03;
mod ch04_12;

use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tower::ServiceExt;
use vietqora_api::{AppState, Config, build_router};

pub(crate) const PASSWORD: &str = "VietqoraDemo#2026";
pub(crate) const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
pub(crate) const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

pub(crate) fn setup() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("config");
    let state = AppState::from_config(&cfg).expect("state");
    (
        build_router(state.clone(), &cfg.cors_allowed_origins),
        state,
    )
}

pub(crate) async fn req_raw(
    app: &Router,
    m: Method,
    uri: &str,
    tok: Option<&str>,
    ct: Option<&str>,
    body: Vec<u8>,
) -> (StatusCode, Vec<u8>) {
    let mut b = Request::builder().method(m).uri(uri);
    if let Some(t) = tok {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    if let Some(c) = ct {
        b = b.header(header::CONTENT_TYPE, c);
    }
    let resp = app
        .clone()
        .oneshot(b.body(Body::from(body)).expect("req"))
        .await
        .expect("resp");
    let st = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 12 * 1024 * 1024)
        .await
        .expect("body");
    (st, bytes.to_vec())
}

pub(crate) async fn req(
    app: &Router,
    m: Method,
    uri: &str,
    tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let (ct, raw) = match body {
        Some(v) => (Some("application/json"), v.to_string().into_bytes()),
        None => (None, Vec::new()),
    };
    let (st, bytes) = req_raw(app, m, uri, tok, ct, raw).await;
    (
        st,
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({})),
    )
}

pub(crate) async fn login(app: &Router, code: &str) -> String {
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
        .expect("tok")
        .to_owned()
}
