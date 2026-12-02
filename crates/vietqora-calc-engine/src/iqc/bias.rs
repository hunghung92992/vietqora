//! CALC-005 — Độ chệch quan sát `Bias` & `Bias%`.

use serde::Serialize;

use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Bias {
    /// `x̄_obs − TV` (giữ dấu).
    pub bias_abs: f64,
    /// `(x̄_obs − TV)/TV·100`; `None` khi `TV == 0` (`ZERO_TARGET_VALUE`).
    pub bias_pct: Option<f64>,
}

pub fn bias(mean_obs: f64, target_value: Option<f64>) -> Result<Bias, CalcError> {
    let tv = target_value.ok_or(CalcError::MissingTargetValue)?;
    ensure_finite(&[mean_obs, tv])?;
    let bias_abs = mean_obs - tv;
    let bias_pct = (tv != 0.0).then(|| bias_abs / tv * 100.0);
    Ok(Bias { bias_abs, bias_pct })
}
