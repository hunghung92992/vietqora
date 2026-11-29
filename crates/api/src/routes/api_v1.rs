//! Phân nhóm `/api/v1` cho tất cả route nghiệp vụ.
//!
//! Dưới middleware xác thực, nơi tất cả handler đều nhận `TenantContext` từ extension.
//! Route CRUD (MOD-003, MOD-017, ...) sẽ nested ở đây khi agy dựng boilerplate.

use axum::http::StatusCode;
use axum::routing::get;
use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    // `.route()` giữ chỗ (ping) để `route_layer` không panic trên router rỗng
    // (Axum 0.8 coi `.fallback()` không phải route thật). Route CRUD thật
    // (MOD-003, MOD-017, ...) sẽ `.merge()` vào đây khi dựng boilerplate.
    Router::new()
        .route("/api/v1/ping", get(ping))
        .merge(super::mod003_iqc::router())
        .merge(super::mod017_admin::router())
        .fallback(|| async {
            (StatusCode::NOT_FOUND, "VIETQORA API v1 endpoint not found")
        })
}

async fn ping() -> &'static str {
    "ok"
}
