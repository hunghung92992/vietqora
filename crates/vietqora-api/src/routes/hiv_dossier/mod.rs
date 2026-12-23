#![forbid(unsafe_code)]

//! Router Tủ Hồ sơ Cơ sở Xét nghiệm Khẳng định HIV — Chiến lược III (`/api/v1/hiv-dossier/*`).

mod cabinet;
mod catalog;
mod catalog_items;
mod evidence;
mod evidence_patch;
mod export;
mod lifecycle;
mod specimen_logs;
mod storage_boxes;
mod strategy;
mod support;

use axum::Router;

use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(cabinet::router())
        .merge(lifecycle::router())
        .merge(evidence::router())
        .merge(evidence_patch::router())
        .merge(strategy::router())
        .merge(storage_boxes::router())
        .merge(specimen_logs::router())
        .merge(export::router())
}
