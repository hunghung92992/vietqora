//! CALC-001 — Giới hạn khoảng kiểm soát `TB ± k·SD` & `CV%` (`CLSI C24-Ed4`).

use serde::Serialize;

use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct ControlLimits {
    pub mean: f64,
    pub sd: f64,
    /// `None` khi `mean == 0` (`ZERO_MEAN_CV_UNDEFINED`).
    pub cv_pct: Option<f64>,
    pub zero_mean_cv_undefined: bool,
    pub lower_1sd: f64,
    pub upper_1sd: f64,
    pub lower_2sd: f64,
    pub upper_2sd: f64,
    pub lower_3sd: f64,
    pub upper_3sd: f64,
}

/// `CV% = s/|x̄|·100`, `Limit±k = x̄ ± k·s` (k = 1, 2, 3).
pub fn control_limits(mean: f64, sd: f64) -> Result<ControlLimits, CalcError> {
    ensure_finite(&[mean, sd])?;
    if sd <= 0.0 {
        return Err(CalcError::InvalidSd);
    }
    let cv_pct = (mean != 0.0).then(|| sd / mean.abs() * 100.0);
    Ok(ControlLimits {
        mean,
        sd,
        cv_pct,
        zero_mean_cv_undefined: cv_pct.is_none(),
        lower_1sd: mean - sd,
        upper_1sd: mean + sd,
        lower_2sd: mean - 2.0 * sd,
        upper_2sd: mean + 2.0 * sd,
        lower_3sd: mean - 3.0 * sd,
        upper_3sd: mean + 3.0 * sd,
    })
}
