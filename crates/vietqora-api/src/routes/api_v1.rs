//! Khung phân nhóm `/api/v1` cho toàn bộ phân hệ VIETQORA `v3.0-RS`.
//!
//! Đặt dưới `auth_middleware`, mọi handler đều nhận [`vietqora_domain::TenantContext`].
//! - Bước 1.3: `/api/v1/auth/{2fa/setup,lock,unlock,logout}`, `/api/v1/me`,
//!   `/api/v1/super/*`, `/api/v1/system-admin/*`
//! - Bước 1.4: `/api/v1/files/{presign,commit,...}`, `/api/v1/audit-logs/*`
//! - Giai đoạn 2+: `/api/v1/equipment`, `/api/v1/inventory`, `/api/v1/catalogs`, `/api/v1/iqc`, ...

use axum::Router;
use axum::routing::get;

use crate::routes::lis_bridge;

use vietqora_domain::{ApiError, ApiResponse};

use crate::routes::{
    assistant, auth, dashboard, documents, eqa, files, hiv_dossier, iqc, iso2429, knowledge,
    mod003_catalogs, mod003_lis_maps, mod011_capa, mod014_equipment, mod014_inventory, mod015,
    mod017_admin, mod018_audit, reports, site_settings, super_labs, validation,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/ping", get(ping))
        .merge(auth::protected_router())
        .merge(dashboard::router())
        .merge(documents::router())
        .merge(reports::router())
        .merge(site_settings::super_router())
        .merge(super_labs::router())
        .merge(mod003_catalogs::router())
        .merge(iqc::router())
        .merge(iso2429::router())
        .merge(hiv_dossier::router())
        .merge(mod003_lis_maps::router())
        .merge(mod011_capa::router())
        .merge(eqa::router())
        .merge(validation::router())
        .merge(mod014_equipment::router())
        .merge(mod014_inventory::router())
        .merge(mod017_admin::router())
        .merge(files::router())
        .merge(mod018_audit::router())
        .merge(lis_bridge::admin_router())
        .merge(assistant::router())
        .merge(knowledge::router())
        .merge(mod015::router())
        .fallback(|| async { ApiError::not_found("VIETQORA API v1 endpoint not found") })
}

/// Edge daemon routes are mounted outside the JWT middleware. Each handler uses
/// [`crate::auth::edge_auth::EdgeAuth`] and therefore authenticates the device
/// token before opening its tenant-scoped transaction.
pub fn edge_router() -> Router<AppState> {
    lis_bridge::edge_router()
}

/// Read-only IM & MCP bridge routes for isolated sidecars (e.g. LangBot).
/// Mounted outside `auth_middleware`; each handler authenticates via [`assistant::im_auth::ImBotAuth`].
pub fn im_bridge_router() -> Router<AppState> {
    assistant::im_bridge_router()
}

async fn ping() -> ApiResponse<&'static str> {
    ApiResponse::ok("ok")
}
