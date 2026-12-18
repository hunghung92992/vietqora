//! CALC-027..029: chấm điểm 2429-BYT và bảo vệ Excel.
mod excel_guard;
mod excel_validator;
mod inheritance;
mod manifest;
mod scorer;
mod snapshot;
mod types;

pub use excel_guard::{
    canonical_evaluation_json, escape_excel_text_cell, validate_excel_text_cell,
};
pub use excel_validator::{
    ExcelImportRow, LabMetadataImport, validate_excel_import, verify_roundtrip_canonical,
};
pub use inheritance::{
    AnnualSlotKey, EvidenceLifecycleStatus, EvidenceRecord, EvidenceScope, EvidenceSourceKind,
    YearTransitionPlan, plan_year_transition,
};
pub use manifest::{criterion_by_code, load_manifest};
pub use scorer::{quality_level_by_percentage, score_cabinet};
pub use snapshot::{
    CabinetSnapshotPayload, PinnedEvidenceEntry, SnapshotVerifyStatus, build_pinned_snapshot,
    is_valid_sha256_hex, verify_cabinet_snapshot,
};
pub use types::*;
