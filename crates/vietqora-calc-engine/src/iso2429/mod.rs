//! CALC-027..029: chấm điểm 2429-BYT và bảo vệ Excel.
mod excel_guard;
mod manifest;
mod scorer;
mod types;

pub use excel_guard::{
    canonical_evaluation_json, escape_excel_text_cell, validate_excel_text_cell,
};
pub use manifest::{criterion_by_code, load_manifest};
pub use scorer::{quality_level_by_percentage, score_cabinet};
pub use types::*;
