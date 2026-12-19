//! Kiểm thử router không cần DB thật: DB không truy cập được → `/health` trả 503
//! dạng Problem Details; CORS cho phép origin được cấu hình; route lạ trả 404.

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use tower::ServiceExt;
use vietqora_api::{AppState, Config, build_router};

fn unreachable_db_state() -> (AppState, Vec<String>) {
    let cfg = Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://nobody:nopass@127.0.0.1:1/none".to_owned()),
        _ => None,
    })
    .unwrap();
    (
        AppState::from_config(&cfg).unwrap(),
        cfg.cors_allowed_origins,
    )
}

#[tokio::test]
async fn health_returns_503_problem_json_when_db_unreachable() {
    let (state, origins) = unreachable_db_state();
    let app = build_router(state, &origins);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/health")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(res.headers()["x-content-type-options"], "nosniff");
    assert_eq!(res.headers()["x-frame-options"], "DENY");
    assert_eq!(
        res.headers()["referrer-policy"],
        "strict-origin-when-cross-origin"
    );
    assert_eq!(
        res.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024)
        .await
        .unwrap();
    let v: serde_json::Value = serde_json::from_slice(&bytes).unwrap();
    assert_eq!(v["code"], "DATABASE_UNAVAILABLE");
    assert_eq!(v["status"], 503);
}

#[tokio::test]
async fn cors_allows_configured_origin() {
    let (state, origins) = unreachable_db_state();
    let app = build_router(state, &origins);
    let res = app
        .oneshot(
            Request::builder()
                .method("OPTIONS")
                .uri("/health")
                .header(header::ORIGIN, "http://localhost:5173")
                .header(header::ACCESS_CONTROL_REQUEST_METHOD, "GET")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(
        res.headers()[header::ACCESS_CONTROL_ALLOW_ORIGIN],
        "http://localhost:5173"
    );
}

#[tokio::test]
async fn unknown_route_is_404() {
    let (state, origins) = unreachable_db_state();
    let res = build_router(state, &origins)
        .oneshot(
            Request::builder()
                .uri("/khong-ton-tai")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::NOT_FOUND);
}
