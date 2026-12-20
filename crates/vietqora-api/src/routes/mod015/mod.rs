use crate::state::AppState;
use axum::Router;

pub mod alerts;
pub mod calendar;
pub mod export;
pub mod handovers;
pub mod plans;
pub mod scanner;
pub mod settings;
pub mod stream;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(alerts::router())
        .merge(settings::router())
        .merge(calendar::router())
        .merge(export::router())
        .merge(handovers::router())
        .merge(plans::router())
        .merge(stream::router())
}
