#![forbid(unsafe_code)]
//! REST API cho tủ hồ sơ 2429-BYT (`MOD-004`).

mod cabinets;
mod evaluations;
mod evidence;
mod inherit;
mod lifecycle;
mod support;

use crate::state::AppState;
use axum::Router;

pub(crate) const MODULE: &str = "MOD-004";

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(cabinets::router())
        .merge(evidence::router())
        .merge(evaluations::router())
        .merge(inherit::router())
        .merge(lifecycle::router())
}
