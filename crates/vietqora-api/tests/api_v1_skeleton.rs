//! Kiểm thử khung router `/api/v1` và tích hợp `vietqora-calc-engine` (không cần DB thật).

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use tower::ServiceExt;
use vietqora_api::{AppState, Config, build_router};
use vietqora_calc_engine::iqc::westgard::{QcPoint, ScopeMode, WestgardConfig, evaluate};

fn app() -> axum::Router {
    let cfg = Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://nobody:nopass@127.0.0.1:1/none".to_owned()),
        _ => None,
    })
    .unwrap();
    let state = AppState::from_config(&cfg).unwrap();
    build_router(state, &cfg.cors_allowed_origins)
}

#[tokio::test]
async fn protected_v1_routes_reject_missing_and_malformed_jwt_before_db() {
    let res_missing = app()
        .oneshot(
            Request::builder()
                .uri("/api/v1/ping")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_missing.status(), StatusCode::UNAUTHORIZED);

    let res_bad = app()
        .oneshot(
            Request::builder()
                .uri("/api/v1/ping")
                .header(header::AUTHORIZATION, "Bearer invalid-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res_bad.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(
        res_bad.headers()[header::CONTENT_TYPE],
        "application/problem+json"
    );
}

#[test]
fn api_workspace_integrates_calc_engine_smoke() {
    let points: Vec<QcPoint> = [0.5, -0.5, 0.6, -0.6, 0.4, -0.4]
        .iter()
        .map(|&sdi| QcPoint {
            run_key: 1,
            level_no: 1,
            lot_key: "lot-v3".to_owned(),
            sdi,
            excluded: false,
        })
        .collect();
    let cfg = WestgardConfig {
        scope_mode: ScopeMode::WithinLevelOnly,
        ..Default::default()
    };
    let evals = evaluate(&points, &cfg);
    assert_eq!(evals.len(), 6);
    assert!(evals.iter().all(|e| e.rejections.is_empty()));
}
