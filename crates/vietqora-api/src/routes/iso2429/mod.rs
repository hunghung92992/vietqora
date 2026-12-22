#![forbid(unsafe_code)]
//! REST API cho tủ hồ sơ 2429-BYT (`MOD-004`).

mod cabinets;
mod evaluations;
mod evidence;
mod evidence_links;
mod evidence_manage;
mod evidence_validate;
mod export_import;
mod inherit;
mod lifecycle;
mod live_links;
mod personnel;
mod personnel_dossiers;
mod personnel_matrix;
mod records_ch04_07;
mod records_ch04_ref_ch07;
mod records_ch08_09;
mod records_ch10;
mod records_ch10_qi_imp;
mod records_ch12;
mod support;

use crate::state::AppState;
use axum::Router;

pub(crate) const MODULE: &str = "MOD-004";

pub fn router() -> Router<AppState> {
    Router::new()
        .merge(cabinets::router())
        .merge(evidence::router())
        .merge(evidence_manage::router())
        .merge(evaluations::router())
        .merge(inherit::router())
        .merge(lifecycle::router())
        .merge(personnel::router())
        .merge(personnel_dossiers::router())
        .merge(personnel_matrix::router())
        .merge(records_ch04_07::router())
        .merge(records_ch04_ref_ch07::router())
        .merge(records_ch08_09::router())
        .merge(records_ch10::router())
        .merge(records_ch10_qi_imp::router())
        .merge(records_ch12::router())
        .merge(live_links::router())
        .merge(export_import::router())
}
