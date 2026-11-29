//! # vietqora-api
//!
//! Máy chủ REST API VIETQORA (Axum + Tokio + Tower + SQLx).

pub mod auth;
pub mod config;
pub mod routes;
pub mod state;

use axum::Router;
use axum::http::{HeaderName, HeaderValue, Method, header};
use axum::middleware;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::trace::TraceLayer;

pub use config::Config;
pub use state::AppState;

/// Dựng router đầy đủ (routes + middleware TraceLayer, CorsLayer, Auth).
///
/// `/health` là route công khai; mọi route nghiệp vụ đi qua `auth_middleware`
/// để xác minh JWT và dựng `TenantContext`.
pub fn build_router(state: AppState, cors_allowed_origins: &[String]) -> Router {
    let public = routes::health::router();

    let protected = routes::api_v1::router()
        .route_layer(middleware::from_fn_with_state(
            state.clone(),
            auth::auth_middleware,
        ))
        .with_state(state.clone());

    Router::new()
        .merge(public)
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
        ])
        .allow_credentials(true)
}
