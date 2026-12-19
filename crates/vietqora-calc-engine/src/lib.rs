//! # vietqora-calc-engine
//!
//! Động cơ tính toán phòng xét nghiệm thuần Rust (`IEEE 754 f64`, 0 I/O,
//! không gọi script ngoài). Mỗi hàm gắn mã `CALC-xxx` theo
//! `docs/reference/Requirements/` và được kiểm chứng bằng test vector gốc
//! (`tests/iqc_test_vectors.rs`).
//!
//! Quy ước: tính toán trên `f64` chưa làm tròn; chỉ làm tròn ở tầng hiển thị
//! bằng [`rounding::round_half_up`].
//!
//! | Mã | Module |
//! | --- | --- |
//! | CALC-001 | [`iqc::limits`] |
//! | CALC-002 | [`iqc::sdi`] |
//! | CALC-003 | [`iqc::westgard`] |
//! | CALC-004 | [`iqc::descriptive`] |
//! | CALC-005 | [`iqc::bias`] |
//! | CALC-006 | [`iqc::total_error`] |
//! | CALC-007 | [`iqc::sigma`] |
//! | CALC-008 | [`iqc::sigma_rules`] |
//! | CALC-009..012 | [`validation::ep15`] |
//! | CALC-013 | [`validation::mu_iso20914`] |
//! | CALC-014 | [`validation::ep06`] |
//! | CALC-015..016 | [`validation::ep28`] |
//! | CALC-017..018 | [`validation::ep17`] |
//! | CALC-019 | [`validation::ep12`] |
//! | CALC-020..021 | [`validation::ep09`] |
//! | CALC-022 | [`validation::ep26`] |
//! | CALC-023 | [`iqc::westgard_ext`] |
//! | CALC-024 | [`iqc::sigma_selection`] |
//! | CALC-025 | [`iqc::cusum`] |
//! | CALC-026 | [`iqc::charts`] |
//! | CALC-027..029 | [`iso2429`] |
//! | CALC-030..034 | [`bi`] |

#![forbid(unsafe_code)]

pub mod bi;
pub mod eqa;
pub mod error;
pub mod iqc;
pub mod iso2429;
pub mod rounding;
pub mod validation;

pub use error::CalcError;

/// Phiên bản động cơ, lưu vào `engine_version` của kết quả tính.
pub const ENGINE_VERSION: &str = concat!("vietqora-calc-engine/", env!("CARGO_PKG_VERSION"));

/// Kiểm tra mọi đầu vào là số hữu hạn.
pub(crate) fn ensure_finite(values: &[f64]) -> Result<(), CalcError> {
    if values.iter().all(|v| v.is_finite()) {
        Ok(())
    } else {
        Err(CalcError::NonFiniteInput)
    }
}
