//! `CALC-017` — Xác nhận & Thiết lập (tham số + phi tham số) `LoB` và `LoD` (`CLSI EP17-A2`).

use serde::{Deserialize, Serialize};

use crate::validation::registry::ProtocolVerdict;
use crate::validation::stats::{binomial_cdf, mean_and_sample_sd, norm_inv};
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Ep17Mode {
    Verify,
    EstablishParametric,
    EstablishNonParametric,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LowSampleSeries {
    pub sample_id: String,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep17DetectionInput {
    pub mode: Ep17Mode,
    pub blank_values: Vec<f64>,
    pub low_samples: Vec<LowSampleSeries>,
    #[serde(default)]
    pub claimed_lob: Option<f64>,
    #[serde(default)]
    pub claimed_lod: Option<f64>,
    #[serde(default = "default_alpha_beta")]
    pub alpha: f64,
    #[serde(default = "default_alpha_beta")]
    pub beta: f64,
}

fn default_alpha_beta() -> f64 {
    0.05
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ep17DetectionResult {
    pub mode: Ep17Mode,
    pub lob: f64,
    pub lod: Option<f64>,
    pub sd_l: Option<f64>,
    pub df_f: Option<usize>,
    pub c_p: Option<f64>,
    pub blank_pass_rate: Option<f64>,
    pub low_pass_rate: Option<f64>,
    pub min_blank_rate_pct: Option<f64>,
    pub min_low_rate_pct: Option<f64>,
    pub min_required_rate_pct: Option<f64>,
    pub verdict: ProtocolVerdict,
    pub warnings: Vec<&'static str>,
}

fn min_binomial_pass_rate_pct(n: usize, alpha: f64) -> Result<f64, CalcError> {
    let p_target = 1.0 - alpha;
    let mut k_min = 0usize;
    for k in 1..=n {
        if binomial_cdf(k - 1, n, p_target)? <= alpha {
            k_min = k;
        } else {
            break;
        }
    }
    Ok((k_min as f64 / n as f64) * 100.0)
}

fn ep17_z(prob_tail: f64) -> Result<f64, CalcError> {
    if (prob_tail - 0.05).abs() < 1e-12 {
        Ok(1.645)
    } else {
        norm_inv(1.0 - prob_tail)
    }
}

/// Phân vị phi tham số `CLSI EP17-A2` cho `LoB`: `r = 0.5 + (1 - alpha) * N_B`.
fn ep17_nonparametric_lob(blanks: &[f64], alpha: f64) -> f64 {
    let mut sorted = blanks.to_vec();
    sorted.sort_by(f64::total_cmp);
    let n = sorted.len();
    let rank = (0.5 + (1.0 - alpha) * (n as f64)).clamp(1.0, n as f64);
    let k = rank.floor() as usize;
    let frac = rank - (k as f64);
    if k >= n {
        sorted[n - 1]
    } else {
        (1.0 - frac) * sorted[k - 1] + frac * sorted[k]
    }
}

/// `CALC-017`: Xác nhận (`VERIFY`) hoặc Thiết lập (`ESTABLISH_PARAMETRIC` / `ESTABLISH_NON_PARAMETRIC`).
pub fn evaluate_detection_capability(
    input: &Ep17DetectionInput,
) -> Result<Ep17DetectionResult, CalcError> {
    ensure_finite(&[input.alpha, input.beta])?;
    if !(0.001..0.5).contains(&input.alpha) || !(0.001..0.5).contains(&input.beta) {
        return Err(CalcError::InvalidParameter("alpha_or_beta"));
    }
    if input.blank_values.len() < 20 {
        return Err(CalcError::InvalidParameter("blank_values"));
    }
    ensure_finite(&input.blank_values)?;
    if input.low_samples.is_empty() {
        return Err(CalcError::MissingSampleValue);
    }
    for s in &input.low_samples {
        ensure_finite(&s.values)?;
        if s.values.is_empty() {
            return Err(CalcError::MissingSampleValue);
        }
    }

    match input.mode {
        Ep17Mode::Verify => evaluate_verify(input),
        Ep17Mode::EstablishParametric => evaluate_establish(input, false),
        Ep17Mode::EstablishNonParametric => evaluate_establish(input, true),
    }
}

fn evaluate_verify(input: &Ep17DetectionInput) -> Result<Ep17DetectionResult, CalcError> {
    let claimed_lob = input
        .claimed_lob
        .ok_or(CalcError::InvalidParameter("claimed_lob"))?;
    ensure_finite(&[claimed_lob])?;
    if let Some(lod) = input.claimed_lod {
        ensure_finite(&[lod])?;
    }

    let n_b = input.blank_values.len();
    let blank_ok = input
        .blank_values
        .iter()
        .filter(|&&v| v <= claimed_lob)
        .count();
    let blank_rate = (blank_ok as f64 / n_b as f64) * 100.0;
    let min_b = min_binomial_pass_rate_pct(n_b, input.alpha)?;

    let all_low: Vec<f64> = input
        .low_samples
        .iter()
        .flat_map(|s| s.values.iter().copied())
        .collect();
    if all_low.len() < 20 {
        return Err(CalcError::InvalidParameter("low_samples"));
    }
    let n_d = all_low.len();
    let low_ok = all_low.iter().filter(|&&v| v >= claimed_lob).count();
    let low_rate = (low_ok as f64 / n_d as f64) * 100.0;
    let min_d = min_binomial_pass_rate_pct(n_d, input.beta)?;

    let pass = blank_rate + 1e-12 >= min_b && low_rate + 1e-12 >= min_d;
    Ok(Ep17DetectionResult {
        mode: Ep17Mode::Verify,
        lob: claimed_lob,
        lod: input.claimed_lod,
        sd_l: None,
        df_f: None,
        c_p: None,
        blank_pass_rate: Some(blank_rate),
        low_pass_rate: Some(low_rate),
        min_blank_rate_pct: Some(min_b),
        min_low_rate_pct: Some(min_d),
        min_required_rate_pct: Some(min_b.max(min_d)),
        verdict: if pass {
            ProtocolVerdict::Pass
        } else {
            ProtocolVerdict::Fail
        },
        warnings: vec![],
    })
}

fn evaluate_establish(
    input: &Ep17DetectionInput,
    nonparametric_lob: bool,
) -> Result<Ep17DetectionResult, CalcError> {
    let mut warnings = Vec::new();
    if input.blank_values.len() < 60 {
        warnings.push("EP17_ESTABLISH_N_LT_60");
    }
    let lob = if nonparametric_lob {
        ep17_nonparametric_lob(&input.blank_values, input.alpha)
    } else {
        let (mean_b, sd_b) = mean_and_sample_sd(&input.blank_values)?;
        mean_b + ep17_z(input.alpha)? * sd_b
    };

    let j = input.low_samples.len();
    let mut sum_df_var = 0.0;
    let mut total_l = 0usize;
    for series in &input.low_samples {
        if series.values.len() < 2 {
            return Err(CalcError::InvalidParameter("low_sample_replicates"));
        }
        let (_, sd_j) = mean_and_sample_sd(&series.values)?;
        let df_j = series.values.len() - 1;
        sum_df_var += (df_j as f64) * sd_j * sd_j;
        total_l += series.values.len();
    }
    if total_l <= j + 1 {
        return Err(CalcError::InvalidParameter("df_f"));
    }
    let df_f = total_l - j;
    let sd_l = (sum_df_var / (df_f as f64)).sqrt();
    if !sd_l.is_finite() {
        return Err(CalcError::NonFiniteInput);
    }
    if sd_l <= 0.0 {
        return Err(CalcError::ZeroLowSampleVariance);
    }
    let c_p = ep17_z(input.beta)? / (1.0 - 1.0 / (4.0 * (df_f as f64)));
    let lod = (lob + c_p * sd_l).max(lob);
    ensure_finite(&[lob, sd_l, c_p, lod])?;

    Ok(Ep17DetectionResult {
        mode: input.mode,
        lob,
        lod: Some(lod),
        sd_l: Some(sd_l),
        df_f: Some(df_f),
        c_p: Some(c_p),
        blank_pass_rate: None,
        low_pass_rate: None,
        min_blank_rate_pct: None,
        min_low_rate_pct: None,
        min_required_rate_pct: None,
        verdict: ProtocolVerdict::Pass,
        warnings,
    })
}
