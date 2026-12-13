//! CALC-027/028 — ISO 13528 metrics.

use crate::CalcError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EqaVerdict {
    Pass,
    Warning,
    Fail,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuantMetrics {
    pub z_score: f64,
    pub sdi: f64,
    pub bias_pct: Option<f64>,
    pub en_score: Option<f64>,
    pub verdict: EqaVerdict,
    pub en_verdict: Option<EqaVerdict>,
}

fn finite(values: &[f64]) -> Result<(), CalcError> {
    if values.iter().all(|value| value.is_finite()) {
        Ok(())
    } else {
        Err(CalcError::NonFiniteInput)
    }
}

/// Evaluates z/SDI and percent bias against a peer group.
pub fn z_score_and_bias(
    lab_value: f64,
    peer_mean: f64,
    peer_sd: f64,
) -> Result<(f64, f64, Option<f64>, EqaVerdict), CalcError> {
    finite(&[lab_value, peer_mean, peer_sd])?;
    if peer_sd <= 0.0 {
        return Err(CalcError::ZeroPeerSd);
    }
    let z_score = (lab_value - peer_mean) / peer_sd;
    let bias_pct = (peer_mean != 0.0).then(|| (lab_value - peer_mean) / peer_mean * 100.0);
    let verdict = match z_score.abs() {
        value if value < 2.0 => EqaVerdict::Pass,
        value if value < 3.0 => EqaVerdict::Warning,
        _ => EqaVerdict::Fail,
    };
    Ok((z_score, z_score, bias_pct, verdict))
}

/// Evaluates the ISO 13528 En number using standard uncertainties.
pub fn en_score(
    lab_value: f64,
    assigned_value: f64,
    u_lab: f64,
    u_ref: f64,
) -> Result<(f64, EqaVerdict), CalcError> {
    finite(&[lab_value, assigned_value, u_lab, u_ref])?;
    if u_lab < 0.0 || u_ref < 0.0 {
        return Err(CalcError::InvalidUncertainty);
    }
    let denominator = u_lab.hypot(u_ref);
    if denominator <= 0.0 {
        return Err(CalcError::MissingUncertainty);
    }
    let score = (lab_value - assigned_value) / denominator;
    let verdict = if score.abs() <= 1.0 {
        EqaVerdict::Pass
    } else {
        EqaVerdict::Fail
    };
    Ok((score, verdict))
}

pub fn quant_metrics(
    lab_value: f64,
    peer_mean: f64,
    peer_sd: f64,
    assigned_value: Option<f64>,
    u_lab: Option<f64>,
    u_ref: Option<f64>,
) -> Result<QuantMetrics, CalcError> {
    let (z_score, sdi, bias_pct, verdict) = z_score_and_bias(lab_value, peer_mean, peer_sd)?;
    let (en_score, en_verdict) = match (assigned_value, u_lab, u_ref) {
        (Some(assigned), Some(lab), Some(reference)) => {
            let (score, en_verdict) = en_score(lab_value, assigned, lab, reference)?;
            (Some(score), Some(en_verdict))
        }
        (None, None, None) => (None, None),
        _ => return Err(CalcError::MissingUncertainty),
    };
    Ok(QuantMetrics {
        z_score,
        sdi,
        bias_pct,
        en_score,
        verdict,
        en_verdict,
    })
}
