//! Integration test module wiring for MOD-001, MOD-016 and MOD-015.
#[path = "mod016_reports_dashboard/dashboard_qis.rs"]
mod dashboard_qis;
#[path = "mod016_reports_dashboard/management_review.rs"]
mod management_review;
#[path = "mod016_reports_dashboard/mod015_exports.rs"]
mod mod015_exports;
mod mod016_helpers;
#[path = "mod016_reports_dashboard/raw_multi_lab.rs"]
mod raw_multi_lab;
