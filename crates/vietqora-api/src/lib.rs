//! # vietqora-api
//!
//! Máy chủ REST API VIETQORA (`v3.0-RS` — Axum + Tokio + Tower + SQLx).

pub mod auth;
pub mod config;
pub mod config_ai;
pub mod routes;
pub mod state;

use axum::Router;
use axum::http::{HeaderName, HeaderValue, Method, header};
use axum::middleware;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

pub use config::Config;
pub use state::AppState;

/// Dựng router đầy đủ (public routes + protected `/api/v1` + middleware CORS & Tracing).
///
/// - `/health` và các route xác thực công khai (`POST /api/v1/auth/login`,
///   `POST /api/v1/auth/2fa/verify`, `POST /api/v1/auth/register-lab`,
///   `GET /api/v1/auth/lab-status`) không đi qua `auth_middleware`.
/// - Toàn bộ `/api/v1/*` còn lại đi qua `auth_middleware` để xác minh JWT Supabase JWKS
///   và dựng [`vietqora_domain::TenantContext`].
pub fn build_router(state: AppState, cors_allowed_origins: &[String]) -> Router {
    let public = routes::health::router().merge(routes::auth::public_router());

    let edge = routes::api_v1::edge_router().with_state(state.clone());
    let im_bridge = routes::api_v1::im_bridge_router().with_state(state.clone());
    let protected = routes::api_v1::router()
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::auth_middleware,
        ))
        .with_state(state.clone());

    Router::new()
        .merge(public)
        .merge(edge)
        .merge(im_bridge)
        .merge(protected)
        .with_state(state)
        .layer(cors_layer(cors_allowed_origins))
        .layer(TraceLayer::new_for_http())
}

fn cors_layer(origins: &[String]) -> CorsLayer {
    let origins: Vec<HeaderValue> = origins
        .iter()
        .filter_map(|o| HeaderValue::from_str(o).ok())
        .collect();
    CorsLayer::new()
        .allow_origin(AllowOrigin::list(origins))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::AUTHORIZATION,
            header::CONTENT_TYPE,
            HeaderName::from_static("x-trace-id"),
            HeaderName::from_static("x-super-session-id"),
        ])
        .allow_credentials(true)
}
