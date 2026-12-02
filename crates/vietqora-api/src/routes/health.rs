//! `GET /health` — kiểm tra sống + kết nối PostgreSQL (`SELECT 1`).

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;

use vietqora_db::health_check;

use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct HealthBody {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
    pub calc_engine: &'static str,
    pub database: DatabaseHealth,
}

#[derive(Debug, Serialize)]
pub struct DatabaseHealth {
    pub status: &'static str,
    pub latency_ms: u128,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/health", get(health))
}

async fn health(State(state): State<AppState>) -> Response {
    match health_check(&state.db).await {
        Ok(latency_ms) => Json(HealthBody {
            status: "ok",
            service: "vietqora-api",
            version: env!("CARGO_PKG_VERSION"),
            calc_engine: vietqora_calc_engine::ENGINE_VERSION,
            database: DatabaseHealth {
                status: "ok",
                latency_ms,
            },
        })
        .into_response(),
        Err(err) => {
            tracing::warn!("health check: không kết nối được PostgreSQL");
            err.into_response()
        }
    }
}
