#![forbid(unsafe_code)]

mod ack;
mod crud;
mod lifecycle;
mod list;
mod reindex;
mod support;

use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(list::router())
        .merge(crud::router())
        .merge(lifecycle::router())
        .merge(reindex::router())
        .merge(ack::router())
}
