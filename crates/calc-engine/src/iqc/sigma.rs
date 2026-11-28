//! CALC-007 — Chỉ số Six Sigma `σ = (TEa% − |Bias%|)/CV%`.

use serde::Serialize;

use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum SigmaTier {
    /// `σ ≥ 6`
    WorldClass,
    /// `5 ≤ σ < 6`
    Excellent,
    /// `4 ≤ σ < 5`
    Good,
    /// `3 ≤ σ < 4`
    Marginal,
    /// `σ < 3`
    Unacceptable,
}

impl SigmaTier {
    /// Phân hạng trên giá trị chưa làm tròn.
    pub fn from_sigma(sigma: f64) -> Self {
        if sigma >= 6.0 {
            Self::WorldClass
        } else if sigma >= 5.0 {
            Self::Excellent
        } else if sigma >= 4.0 {
            Self::Good
        } else if sigma >= 3.0 {
            Self::Marginal
        } else {
            Self::Unacceptable
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct SigmaMetric {
    /// Có thể âm khi `|Bias%| > TEa%` (trả trung thực).
    pub sigma: f64,
    pub tier: SigmaTier,
}

pub fn sigma_metric(
    tea_pct: Option<f64>,
    bias_pct: f64,
    cv_pct: Option<f64>,
) -> Result<SigmaMetric, CalcError> {
    let cv = match cv_pct {
        Some(c) if c.is_finite() && c > 0.0 => c,
        _ => return Err(CalcError::ZeroOrMissingCv),
    };
    let tea = tea_pct.ok_or(CalcError::MissingTea)?;
    ensure_finite(&[tea, bias_pct])?;
    let sigma = (tea - bias_pct.abs()) / cv;
    Ok(SigmaMetric {
        sigma,
        tier: SigmaTier::from_sigma(sigma),
    })
}
