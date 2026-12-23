#![forbid(unsafe_code)]

use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tower::ServiceExt;
use vietqora_api::{AppState, Config, build_router};

const PASSWORD: &str = "VietqoraDemo#2026";
const SECRET_KEY: &str = "sk-live-secret-lab-a-9876543210";

fn setup() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("local test config");
    let state = AppState::from_config(&cfg).expect("local test state");
    (
        build_router(state.clone(), &cfg.cors_allowed_origins),
        state,
    )
}

async fn req(
    app: &Router,
    m: Method,
    uri: &str,
    tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value, String) {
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
    let bytes = axum::body::to_bytes(resp.into_body(), 2 * 1024 * 1024)
        .await
        .expect("body");
    let raw = String::from_utf8_lossy(&bytes).into_owned();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({})),
        raw,
    )
}

async fn login(app: &Router, code: &str) -> String {
    let (s, body, _) = req(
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
async fn lab_ai_settings_rbac_encryption_disabled_and_tenant_isolation() {
    let (app, state) = setup();
    let adm_a = login(&app, "LABA-ADM").await;
    let ktv_a = login(&app, "LABA-KTV").await;
    let vwr_a = login(&app, "LABA-VWR").await;
    let adm_b = login(&app, "LABB-ADM").await;

    // 1. Non-admin roles strictly forbidden (403).
    for tok in [&ktv_a, &vwr_a] {
        assert_eq!(
            req(
                &app,
                Method::GET,
                "/api/v1/assistant/settings",
                Some(tok),
                None
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
        assert_eq!(req(&app, Method::PUT, "/api/v1/assistant/settings", Some(tok), Some(json!({"mode":"DISABLED","provider_preset":"gemini","provider_kind":"gemini","model":"gemini-2.5-flash","clear_api_key":false,"daily_quota":100}))).await.0, StatusCode::FORBIDDEN);
        assert_eq!(
            req(
                &app,
                Method::POST,
                "/api/v1/assistant/settings/test",
                Some(tok),
                Some(json!({}))
            )
            .await
            .0,
            StatusCode::FORBIDDEN
        );
    }

    // 2. LABA-ADM saves BYOK OpenRouter key; raw secret NEVER appears in response or audit_logs.
    let (s, saved, raw) = req(
        &app,
        Method::PUT,
        "/api/v1/assistant/settings",
        Some(&adm_a),
        Some(json!({
            "mode": "LAB_API_KEY",
            "provider_preset": "openrouter",
            "provider_kind": "openai_compatible",
            "base_url": "https://openrouter.ai/api/v1",
            "model": "google/gemini-2.5-flash",
            "api_key": SECRET_KEY,
            "clear_api_key": false,
            "daily_quota": 250
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "put settings: {saved}");
    assert!(
        !raw.contains(SECRET_KEY),
        "raw API key must never be serialized"
    );
    assert_eq!(saved["data"]["has_api_key"], true);
    assert_eq!(saved["data"]["api_key_hint"], "sk-l…3210");
    assert_eq!(saved["data"]["daily_quota"], 250);

    let leaked_audit: i64 = sqlx::query_scalar(
        "SELECT count(*) FROM public.audit_logs WHERE after_json::text LIKE '%sk-live-secret%'",
    )
    .fetch_one(&state.db)
    .await
    .expect("audit scan");
    assert_eq!(leaked_audit, 0, "API key must never appear in audit_logs");

    // 3. /status immediately reflects enabled = true & Lab A quota.
    let (s, st_on, _) = req(
        &app,
        Method::GET,
        "/api/v1/assistant/status",
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(st_on["data"]["enabled"], true);
    assert_eq!(st_on["data"]["daily_limit"], 250);

    // 4. SSRF private metadata URL rejected 422; clearing key while keeping LAB_API_KEY rejected 422.
    assert_eq!(req(&app, Method::PUT, "/api/v1/assistant/settings", Some(&adm_a), Some(json!({
        "mode": "LAB_API_KEY", "provider_preset": "custom_openai", "provider_kind": "openai_compatible",
        "base_url": "http://169.254.169.254/latest/meta-data", "model": "gpt-4o-mini",
        "clear_api_key": false, "daily_quota": 100
    }))).await.0, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(
        req(
            &app,
            Method::PUT,
            "/api/v1/assistant/settings",
            Some(&adm_a),
            Some(json!({
                "mode": "LAB_API_KEY", "provider_preset": "gemini", "provider_kind": "gemini",
                "model": "gemini-2.5-flash", "clear_api_key": true, "daily_quota": 100
            }))
        )
        .await
        .0,
        StatusCode::UNPROCESSABLE_ENTITY
    );

    // 5. Cross-tenant isolation: LABB-ADM does NOT see Lab A's key/mode.
    let (s, b_cfg, _) = req(
        &app,
        Method::GET,
        "/api/v1/assistant/settings",
        Some(&adm_b),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_ne!(b_cfg["data"]["api_key_hint"], "sk-l…3210");

    // 6. DISABLED mode disables /status and rejects /chat even when Lab has saved key.
    let (s, dis, _) = req(&app, Method::PUT, "/api/v1/assistant/settings", Some(&adm_a), Some(json!({
        "mode": "DISABLED", "provider_preset": "openrouter", "provider_kind": "openai_compatible",
        "base_url": "https://openrouter.ai/api/v1", "model": "google/gemini-2.5-flash",
        "clear_api_key": false, "daily_quota": 250
    }))).await;
    assert_eq!(s, StatusCode::OK, "disable: {dis}");
    let (s, st_off, _) = req(
        &app,
        Method::GET,
        "/api/v1/assistant/status",
        Some(&adm_a),
        None,
    )
    .await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(st_off["data"]["enabled"], false);
    assert_eq!(
        req(
            &app,
            Method::POST,
            "/api/v1/assistant/chat",
            Some(&adm_a),
            Some(json!({"message": "Xin chào"}))
        )
        .await
        .0,
        StatusCode::SERVICE_UNAVAILABLE
    );

    // 7. Restore clean SYSTEM_DEFAULT + clear key so seeded Lab A stays clean.
    let (s, restored, _) = req(
        &app,
        Method::PUT,
        "/api/v1/assistant/settings",
        Some(&adm_a),
        Some(json!({
            "mode": "SYSTEM_DEFAULT", "provider_preset": "gemini", "provider_kind": "gemini",
            "model": "gemini-2.5-flash", "clear_api_key": true, "daily_quota": 100
        })),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "restore: {restored}");
    assert_eq!(restored["data"]["has_api_key"], false);
}
