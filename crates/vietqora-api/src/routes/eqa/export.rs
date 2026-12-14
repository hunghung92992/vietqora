//! Các endpoint xuất `.docx` A4 cho MOD-011 EQA.
mod docx;
mod plan;
mod review;

use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new().merge(review::router()).merge(plan::router())
}
