//! `CALC-015` — Kiểm định ngoại lai Dixon-Reed (`D/R`) & Xác nhận chuyển giao `n = 20` (`CLSI EP28-A3c`).

use serde::{Deserialize, Serialize};

use crate::validation::registry::ProtocolVerdict;
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TransferenceDecision {
    AcceptTransference,
    CollectSecond20,
    RejectTransference,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep28VerifyInput {
    pub values: Vec<f64>,
    #[serde(default)]
    pub claimed_lower: Option<f64>,
    #[serde(default)]
    pub claimed_upper: Option<f64>,
    #[serde(default = "default_round_no")]
    pub round_no: u8,
}

fn default_round_no() -> u8 {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ep28VerifyResult {
    pub n: usize,
    pub range: f64,
    pub dr_low: Option<f64>,
    pub dr_high: Option<f64>,
    pub outlier_values: Vec<f64>,
    pub outside_count: usize,
    pub outside_pct: f64,
    pub decision: TransferenceDecision,
    pub verdict: ProtocolVerdict,
    pub warnings: Vec<&'static str>,
}

/// `CALC-015`: Dixon-Reed (`D/R >= 1/3`) & quy tắc nhị thức `n = 20` (`<=2` đạt, `3–4` vòng 2, `>=5` loại).
pub fn verify_transference(input: &Ep28VerifyInput) -> Result<Ep28VerifyResult, CalcError> {
    if input.values.len() != 20 {
        return Err(CalcError::InvalidVerificationSampleSize);
    }
    if input.round_no != 1 && input.round_no != 2 {
        return Err(CalcError::InvalidParameter("round_no"));
    }
    ensure_finite(&input.values)?;

    match (input.claimed_lower, input.claimed_upper) {
        (None, None) => return Err(CalcError::InvalidInterval),
        (Some(l), Some(u)) => {
            ensure_finite(&[l, u])?;
            if l >= u {
                return Err(CalcError::InvalidInterval);
            }
        }
        (Some(l), None) => ensure_finite(&[l])?,
        (None, Some(u)) => ensure_finite(&[u])?,
    }

    let mut sorted = input.values.clone();
    sorted.sort_by(f64::total_cmp);

    let (min_v, second_v, prev_max_v, max_v) = (sorted[0], sorted[1], sorted[18], sorted[19]);
    let range = max_v - min_v;
    if !range.is_finite() {
        return Err(CalcError::NonFiniteInput);
    }

    let mut warnings = Vec::new();
    let mut outlier_values = Vec::new();
    let (dr_low, dr_high) = if range == 0.0 {
        warnings.push("R_ZERO_SKIP_DIXON");
        (None, None)
    } else {
        let dl = (second_v - min_v) / range;
        let dh = (max_v - prev_max_v) / range;
        if 3.0 * (second_v - min_v) >= range * (1.0 - 1e-12) {
            outlier_values.push(min_v);
        }
        if 3.0 * (max_v - prev_max_v) >= range * (1.0 - 1e-12) {
            outlier_values.push(max_v);
        }
        if !outlier_values.is_empty() {
            warnings.push("OUTLIER_FLAGGED");
        }
        (Some(dl), Some(dh))
    };

    let outside_count = sorted
        .iter()
        .filter(|&&v| {
            input.claimed_lower.is_some_and(|l| v < l) || input.claimed_upper.is_some_and(|u| v > u)
        })
        .count();
    let outside_pct = (outside_count as f64 / 20.0) * 100.0;

    let (decision, verdict) = match (input.round_no, outside_count) {
        (_, 0..=2) => (
            TransferenceDecision::AcceptTransference,
            ProtocolVerdict::Pass,
        ),
        (1, 3..=4) => (
            TransferenceDecision::CollectSecond20,
            ProtocolVerdict::Conditional,
        ),
        _ => (
            TransferenceDecision::RejectTransference,
            ProtocolVerdict::Fail,
        ),
    };

    Ok(Ep28VerifyResult {
        n: 20,
        range,
        dr_low,
        dr_high,
        outlier_values,
        outside_count,
        outside_pct,
        decision,
        verdict,
        warnings,
    })
}
