//! CALC-006 — Sai số toàn phần quan sát `TE% = |Bias%| + z·CV%`.

use serde::Serialize;

use crate::{CalcError, ensure_finite};

/// Hệ số z mặc định (1 phía, 95%).
pub const DEFAULT_Z: f64 = 1.65;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct TotalError {
    pub te_pct: f64,
    /// `te_pct <= tea_pct`; `None` khi không có TEa.
    pub meets_tea: Option<bool>,
}

pub fn total_error(
    bias_pct: f64,
    cv_pct: f64,
    z: f64,
    tea_pct: Option<f64>,
) -> Result<TotalError, CalcError> {
    ensure_finite(&[bias_pct, cv_pct, z])?;
    if cv_pct < 0.0 {
        return Err(CalcError::InvalidParameter("cv_pct"));
    }
    if z <= 0.0 {
        return Err(CalcError::InvalidParameter("z"));
    }
    let te_pct = bias_pct.abs() + z * cv_pct;
    let meets_tea = match tea_pct {
        Some(t) => {
            ensure_finite(&[t])?;
            Some(te_pct <= t)
        }
        None => None,
    };
    Ok(TotalError { te_pct, meets_tea })
}
