//! CALC-002 — Chỉ số độ lệch chuẩn `SDI` / Z-score.

use serde::Serialize;

use crate::{CalcError, ensure_finite};

/// Biên kẹp hiển thị trên trục biểu đồ `-4..+4`.
pub const PLOT_CLAMP: f64 = 4.0;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Sdi {
    /// Giá trị chưa làm tròn — dùng cho Westgard.
    pub sdi: f64,
    /// Giá trị kẹp `[-4, 4]` cho biểu đồ.
    pub plot_sdi: f64,
    pub is_clamped: bool,
}

/// `SDI = (x − x̄)/s`.
pub fn sdi(x: f64, mean: f64, sd: f64) -> Result<Sdi, CalcError> {
    ensure_finite(&[x, mean, sd])?;
    if sd <= 0.0 {
        return Err(CalcError::InvalidSd);
    }
    let z = (x - mean) / sd;
    let plot = z.clamp(-PLOT_CLAMP, PLOT_CLAMP);
    Ok(Sdi {
        sdi: z,
        plot_sdi: plot,
        is_clamped: z.abs() > PLOT_CLAMP,
    })
}
