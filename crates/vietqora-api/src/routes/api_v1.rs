//! Khung phân nhóm `/api/v1` cho toàn bộ phân hệ VIETQORA `v3.0-RS`.
//!
//! Đặt dưới `auth_middleware`, mọi handler đều nhận [`vietqora_domain::TenantContext`].
//! Các sub-router sẽ được gắn lũy tiến từ Bước 1.3–1.4 trở đi:
//! - Bước 1.3: `/api/v1/auth/*`, `/api/v1/super/*`, `/api/v1/system-admin/*`, `/api/v1/me`
//! - Bước 1.4: `/api/v1/files/{presign,commit,...}`, `/api/v1/audit-logs/*`
//! - Giai đoạn 2+: `/api/v1/equipment`, `/api/v1/inventory`, `/api/v1/catalogs`, `/api/v1/iqc`, ...

use axum::Router;
use axum::routing::get;

use vietqora_domain::{ApiError, ApiResponse};

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ping", get(ping))
        .fallback(|| async { ApiError::not_found("VIETQORA API v1 endpoint not found") })
}

async fn ping() -> ApiResponse<&'static str> {
    ApiResponse::ok("ok")
}
