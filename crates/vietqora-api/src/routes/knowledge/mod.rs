#![forbid(unsafe_code)]

mod guard;
mod portal;
mod practice;
mod studio;

use crate::state::AppState;
use axum::Router;

pub fn router() -> Router<AppState> {
    portal::router()
        .merge(studio::router())
        .merge(practice::router())
}
