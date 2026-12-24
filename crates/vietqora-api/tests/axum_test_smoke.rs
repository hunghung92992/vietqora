use axum::http::StatusCode;
use axum_test::TestServer;
use vietqora_api::{AppState, Config, build_router};

fn unreachable_db_server() -> TestServer {
    let config = Config::from_lookup(|key| match key {
        "DATABASE_URL" => Some("postgres://nobody:nopass@127.0.0.1:1/none".to_owned()),
        _ => None,
    })
    .expect("test configuration is valid");
    let app = build_router(
        AppState::from_config(&config).expect("test state is valid"),
        &config.cors_allowed_origins,
    );
    TestServer::new(app).expect("axum-test server initializes")
}

#[tokio::test]
async fn health_security_headers_and_not_found_smoke() {
    let server = unreachable_db_server();

    let health = server.get("/health").await;
    health.assert_status(StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(health.header("x-content-type-options"), "nosniff");
    assert_eq!(health.header("x-frame-options"), "DENY");
    assert_eq!(
        health.header("referrer-policy"),
        "strict-origin-when-cross-origin"
    );

    server
        .get("/route-that-does-not-exist")
        .await
        .assert_status(StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn protected_routes_reject_unauthenticated_and_oversized_payloads() {
    let server = unreachable_db_server();

    for path in [
        "/api/v1/dashboard/summary",
        "/api/v1/assistant/settings",
        "/api/v1/hiv-dossier/cabinets/2026",
        "/api/v1/iso2429/cabinets/2026",
    ] {
        server
            .get(path)
            .await
            .assert_status(StatusCode::UNAUTHORIZED);
    }

    let oversized = vec![b'x'; 2 * 1024 * 1024 + 64];
    server
        .post("/api/v1/auth/login")
        .bytes(oversized.into())
        .content_type("application/json")
        .await
        .assert_status(StatusCode::PAYLOAD_TOO_LARGE);
}
