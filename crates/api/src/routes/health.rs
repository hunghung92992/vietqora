//! `GET /health` — kiểm tra sống + kết nối PostgreSQL (`SELECT 1`).

use std::time::Instant;

use axum::extract::State;
use axum::response::{IntoResponse, Response};
use axum::routing::get;
use axum::{Json, Router};
use serde::Serialize;
use vietqora_shared::ApiError;

use crate::state::AppState;

#[derive(Debug, Serialize)]
pub struct HealthBody {
    pub status: &'static str,
    pub service: &'static str,
    pub version: &'static str,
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
    let started = Instant::now();
    match sqlx::query_scalar::<_, i32>("SELECT 1")
        .fetch_one(&state.db)
        .await
    {
        Ok(1) => Json(HealthBody {
            status: "ok",
            service: "vietqora-api",
            version: env!("CARGO_PKG_VERSION"),
            database: DatabaseHealth {
                status: "ok",
                latency_ms: started.elapsed().as_millis(),
            },
        })
        .into_response(),
        Ok(other) => {
            tracing::error!(value = other, "SELECT 1 trả về giá trị bất thường");
            ApiError::database_unavailable().into_response()
        }
        Err(err) => {
            tracing::warn!(error = %err, "health check: không kết nối được PostgreSQL");
            ApiError::database_unavailable().into_response()
        }
    }
}
