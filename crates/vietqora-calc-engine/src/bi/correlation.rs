//! CALC-033 — stable Pearson correlation across modules.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CorrelationStrength {
    Negligible,
    Weak,
    Moderate,
    Strong,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CorrelationResult {
    pub r: f64,
    pub strength: CorrelationStrength,
}

fn strength(abs_r: f64) -> CorrelationStrength {
    if abs_r < 0.3 {
        CorrelationStrength::Negligible
    } else if abs_r < 0.5 {
        CorrelationStrength::Weak
    } else if abs_r < 0.7 {
        CorrelationStrength::Moderate
    } else {
        CorrelationStrength::Strong
    }
}

pub fn pearson_correlation(pairs: &[(f64, f64)]) -> Result<Option<CorrelationResult>, CalcError> {
    if pairs.iter().any(|(x, y)| !x.is_finite() || !y.is_finite()) {
        return Err(CalcError::NonFiniteInput);
    }
    if pairs.len() < 3 {
        return Ok(None);
    }
    let n = pairs.len() as f64;
    let mean_x = pairs.iter().map(|(x, _)| *x).sum::<f64>() / n;
    let mean_y = pairs.iter().map(|(_, y)| *y).sum::<f64>() / n;
    ensure_finite(&[mean_x, mean_y])?;
    let (mut covariance, mut variance_x, mut variance_y) = (0.0, 0.0, 0.0);
    for &(x, y) in pairs {
        let dx = x - mean_x;
        let dy = y - mean_y;
        covariance += dx * dy;
        variance_x += dx * dx;
        variance_y += dy * dy;
    }
    ensure_finite(&[covariance, variance_x, variance_y])?;
    if variance_x <= 1e-12 || variance_y <= 1e-12 {
        return Ok(None);
    }
    let denominator = variance_x.sqrt() * variance_y.sqrt();
    if !denominator.is_finite() || denominator <= 0.0 {
        return Ok(None);
    }
    let raw_r = covariance / denominator;
    let r = if (1.0 - raw_r.abs()) <= 1e-12 {
        raw_r.signum()
    } else {
        raw_r.clamp(-1.0, 1.0)
    };
    Ok(Some(CorrelationResult {
        r,
        strength: strength(r.abs()),
    }))
}
