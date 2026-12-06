//! Khung phân nhóm `/api/v1` cho toàn bộ phân hệ VIETQORA `v3.0-RS`.
//!
//! Đặt dưới `auth_middleware`, mọi handler đều nhận [`vietqora_domain::TenantContext`].
//! - Bước 1.3: `/api/v1/auth/{2fa/setup,lock,unlock,logout}`, `/api/v1/me`,
//!   `/api/v1/super/*`, `/api/v1/system-admin/*`
//! - Bước 1.4: `/api/v1/files/{presign,commit,...}`, `/api/v1/audit-logs/*`
//! - Giai đoạn 2+: `/api/v1/equipment`, `/api/v1/inventory`, `/api/v1/catalogs`, `/api/v1/iqc`, ...

use axum::Router;
use axum::routing::get;

use vietqora_domain::{ApiError, ApiResponse};

use crate::routes::{
    auth, files, iqc, mod003_catalogs, mod003_lis_maps, mod011_capa, mod014_equipment,
    mod014_inventory, mod017_admin, mod018_audit, super_labs,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ping", get(ping))
        .merge(auth::protected_router())
        .merge(super_labs::router())
        .merge(mod003_catalogs::router())
        .merge(iqc::router())
        .merge(mod003_lis_maps::router())
        .merge(mod011_capa::router())
        .merge(mod014_equipment::router())
        .merge(mod014_inventory::router())
        .merge(mod017_admin::router())
        .merge(files::router())
        .merge(mod018_audit::router())
        .fallback(|| async { ApiError::not_found("VIETQORA API v1 endpoint not found") })
}

async fn ping() -> ApiResponse<&'static str> {
    ApiResponse::ok("ok")
}
