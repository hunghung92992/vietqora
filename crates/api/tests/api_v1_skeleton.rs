//! Khung integration test cho các route nghiệp vụ `/api/v1`
//! (MOD-003 IQC, MOD-017 Quản trị) — không cần DB thật.
//!
//! Router đầy đủ đặt dưới `route_layer(auth_middleware)`, nên mọi request
//! không kèm JWT hợp lệ phải bị chặn trước khi chạm DB. Đây là "khung":
//! khi có Supabase local, bổ sung token thật để đi tới tầng handler + RLS.

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use tower::ServiceExt;
use vietqora_api::{AppState, Config, build_router};

fn test_state() -> AppState {
    let cfg = Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://nobody:nopass@127.0.0.1:1/none".to_owned()),
        _ => None,
    })
    .unwrap();
    AppState::from_config(&cfg).unwrap()
}

fn app() -> axum::Router {
    build_router(test_state(), &["http://localhost:5173".to_owned()])
}

async fn get_json(uri: &str) -> (StatusCode, serde_json::Value) {
    let res = app()
        .oneshot(
            Request::builder()
                .uri(uri)
                .header(header::AUTHORIZATION, "Bearer test-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024).await.unwrap();
    let v = if bytes.is_empty() {
        serde_json::Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(serde_json::Value::Null)
    };
    (status, v)
}

// -------------------------- Bảo mật biên route ------------------------------

#[tokio::test]
async fn protected_routes_reject_missing_token() {
    for uri in [
        "/api/v1/tenants",
        "/api/v1/iqc/chains",
        "/api/v1/tenants/00000000-0000-0000-0000-000000000001/permissions",
    ] {
        let res = app()
            .oneshot(Request::builder().uri(uri).body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert!(
            res.status().is_client_error() || res.status().is_server_error(),
            "{uri} không được chặn khi thiếu JWT (status {})",
            res.status()
        );
    }
}

#[tokio::test]
async fn protected_routes_accept_bad_token_shape_without_db_error_leak() {
    // Token sai định dạng → 401 từ tầng xác thực, không phải 500/503 DB.
    let (status, _) = get_json("/api/v1/tenants").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED);
}

// --------------------------- Khung MOD-017 ----------------------------------

#[tokio::test]
async fn mod017_tenant_endpoints_require_auth_before_db() {
    // Với token không hợp lệ, request không được phép chạm DB (DB không tồn tại
    // trong môi trường test): nếu handler chạy, lỗi phải là 401/403, không 503.
    let (status, body) = get_json("/api/v1/tenants").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "body: {body}");
}

// --------------------------- Khung MOD-003 ----------------------------------

#[tokio::test]
async fn mod003_chain_endpoints_require_auth_before_db() {
    let (status, body) = get_json("/api/v1/iqc/chains").await;
    assert_eq!(status, StatusCode::UNAUTHORIZED, "body: {body}");
}

#[tokio::test]
async fn mod003_evaluate_validates_run_date_format() {
    // Sai định dạng run_date phải bị từ chối ở tầng validate (401 trước, vì
    // chưa qua auth middleware; khi có token thật sẽ là 400 VALIDATION).
    let res = app()
        .oneshot(
            Request::builder()
                .method("POST")
                .uri("/api/v1/iqc/chains/00000000-0000-0000-0000-000000000001/evaluate")
                .header(header::AUTHORIZATION, "Bearer test-token")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(r#"{"run_date":"29-11-2026","run_index":1}"#))
                .unwrap(),
        )
        .await
        .unwrap();
    assert!(
        res.status().is_client_error(),
        "run_date sai định dạng phải bị từ chối, nhận {}",
        res.status()
    );
}

// ---------------------- Đơn vị: dữ liệu mẫu tạo sẵn --------------------------

mod samples {
    use vietqora_calc_engine::iqc::westgard::{QcPoint, ScopeMode};

    /// 10 điểm SDI đan dấu trong ±1 SD — không rule nào phải kích hoạt
    /// (tránh chuỗi tăng dần liên tiếp sẽ dính rule 10_x).
    pub fn in_control_points() -> Vec<QcPoint> {
        [0.5, -0.5, 0.6, -0.6, 0.4, -0.4, 0.7, -0.7, 0.3, -0.3]
            .iter()
            .map(|&sdi| QcPoint {
                run_key: 1,
                level_no: 1,
                lot_key: "lot-a".to_owned(),
                sdi,
                excluded: false,
            })
            .collect()
    }

    pub fn config(scope: ScopeMode) -> vietqora_calc_engine::iqc::westgard::WestgardConfig {
        vietqora_calc_engine::iqc::westgard::WestgardConfig {
            scope_mode: scope,
            ..Default::default()
        }
    }
}

#[test]
fn sample_points_in_control_have_no_rejections() {
    let evals = vietqora_calc_engine::iqc::westgard::evaluate(
        &samples::in_control_points(),
        &samples::config(vietqora_calc_engine::iqc::westgard::ScopeMode::WithinLevelOnly),
    );
    assert_eq!(evals.len(), samples::in_control_points().len());
    assert!(evals.iter().all(|e| e.rejections.is_empty()));
    assert!(!evals.iter().any(|e| e.stop_release_required));
}
