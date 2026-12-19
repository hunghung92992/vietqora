#![forbid(unsafe_code)]

pub mod backup_plan;
pub mod dedup;
pub mod digest;
pub mod escalation;
pub mod ics_export;
pub mod quiet_hours;
pub mod types;

use thiserror::Error;

#[derive(Debug, Error, Clone, PartialEq, Eq)]
pub enum WorkerError {
    #[error("invalid quiet-hours configuration")]
    InvalidQuietHours,
    #[error("invalid calendar interval")]
    InvalidCalendarInterval,
    #[error("PII rejected from worker output")]
    PiiRejected,
    #[error("invalid backup manifest: {0}")]
    InvalidManifest(String),
}

pub use backup_plan::{
    BackupManifest, BackupS3Entry, RestoreDimension, RestoreDrillChecks, RestoreDrillReport,
    compute_manifest_sha256, verify_restore_drill_5dim,
};
pub use dedup::{can_manually_dismiss, dedup_key, merge_alert_batch};
pub use digest::build_daily_digest;
pub use escalation::evaluate_escalation;
pub use ics_export::export_calendar_ics;
pub use quiet_hours::decide_delivery;
pub use types::*;
