//! `CALC-021` — Điều phối hồi quy (`Passing-Bablok` / `Deming` / `Weighted Deming`) & MDL Bias.

use serde::{Deserialize, Serialize};

use super::deming::{fit_deming_core, jackknife_ci};
use super::passing_bablok::fit_passing_bablok;
use crate::validation::registry::ProtocolVerdict;
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RegressionMethod {
    PassingBablok,
    Deming,
    WeightedDeming,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep09RegressionInput {
    pub x: Vec<f64>,
    pub y: Vec<f64>,
    #[serde(default)]
    pub mdl_levels: Vec<f64>,
    #[serde(default)]
    pub allowable_bias_pct: Option<f64>,
    #[serde(default)]
    pub allowable_bias_abs: Option<f64>,
    #[serde(default = "default_method")]
    pub method: RegressionMethod,
    #[serde(default = "default_lambda")]
    pub lambda_ratio: f64,
}

fn default_method() -> RegressionMethod {
    RegressionMethod::PassingBablok
}
fn default_lambda() -> f64 {
    1.0
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MdlBiasEval {
    pub x_c: f64,
    pub predicted_y: f64,
    pub bias_abs: f64,
    pub bias_pct: f64,
    pub bias_ci95: (f64, f64),
    pub pass: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ep09RegressionResult {
    pub method: RegressionMethod,
    pub n: usize,
    pub slope: f64,
    pub slope_ci95: (f64, f64),
    pub intercept: f64,
    pub intercept_ci95: (f64, f64),
    pub pearson_r: f64,
    pub cusum_p: Option<f64>,
    pub mdl_bias: Vec<MdlBiasEval>,
    pub verdict: ProtocolVerdict,
    pub warnings: Vec<&'static str>,
}

fn pearson_r(x: &[f64], y: &[f64]) -> Result<f64, CalcError> {
    let n = x.len() as f64;
    let mx = x.iter().map(|&v| v / n).sum::<f64>();
    let my = y.iter().map(|&v| v / n).sum::<f64>();
    let max_dx = x.iter().map(|&v| (v - mx).abs()).fold(0.0_f64, f64::max);
    let max_dy = y.iter().map(|&v| (v - my).abs()).fold(0.0_f64, f64::max);
    if !max_dx.is_finite() || !max_dy.is_finite() || max_dx <= 0.0 || max_dy <= 0.0 {
        return Err(CalcError::DegenerateRegressionInput);
    }
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for (&xi, &yi) in x.iter().zip(y) {
        let (dx, dy) = ((xi - mx) / max_dx, (yi - my) / max_dy);
        sxx += dx * dx;
        syy += dy * dy;
        sxy += dx * dy;
    }
    if !sxx.is_finite() || !syy.is_finite() || sxx <= 0.0 || syy <= 0.0 {
        return Err(CalcError::DegenerateRegressionInput);
    }
    let r = (sxy / (sxx * syy).sqrt()).clamp(-1.0, 1.0);
    ensure_finite(&[r])?;
    Ok(r)
}

/// `CALC-021`: Hồi quy `Passing-Bablok` / `Deming` / `Weighted Deming` và đánh giá `Bias(X_c)`.
pub fn evaluate_regression(input: &Ep09RegressionInput) -> Result<Ep09RegressionResult, CalcError> {
    if input.x.len() != input.y.len() {
        return Err(CalcError::PairLengthMismatch);
    }
    if input.x.len() < 5 {
        return Err(CalcError::InsufficientPairs);
    }
    ensure_finite(&input.x)?;
    ensure_finite(&input.y)?;
    ensure_finite(&input.mdl_levels)?;
    ensure_finite(&[input.lambda_ratio])?;
    if input.lambda_ratio <= 0.0 {
        return Err(CalcError::InvalidParameter("lambda_ratio"));
    }
    if let Some(p) = input.allowable_bias_pct {
        ensure_finite(&[p])?;
        if p <= 0.0 {
            return Err(CalcError::InvalidParameter("allowable_bias_pct"));
        }
    }
    if let Some(a) = input.allowable_bias_abs {
        ensure_finite(&[a])?;
        if a <= 0.0 {
            return Err(CalcError::InvalidParameter("allowable_bias_abs"));
        }
    }
    if input.mdl_levels.iter().any(|&xc| xc <= 0.0) {
        return Err(CalcError::InvalidParameter("mdl_levels"));
    }

    let r = pearson_r(&input.x, &input.y)?;
    let mut warnings = Vec::new();
    if input.x.len() < 40 {
        warnings.push("LOW_N_EP09_LT_40");
    }
    if r < 0.975 {
        warnings.push("NARROW_RANGE_R_LT_0975");
    }

    let (slope, slope_ci95, intercept, intercept_ci95, cusum_p, bias_cis) = match input.method {
        RegressionMethod::PassingBablok => {
            let pb = fit_passing_bablok(&input.x, &input.y)?;
            if pb.skipped_ties {
                warnings.push("TIES_REDUCED_EFFECTIVE_PAIRS");
            }
            if pb.unbounded_ci {
                warnings.push("UNBOUNDED_SLOPE_CI");
            }
            let ((a0, b0), (a1, b1)) = pb.paired_lines;
            let cis: Vec<(f64, f64)> = input
                .mdl_levels
                .iter()
                .map(|&xc| {
                    let e0 = (a0 + b0 * xc) - xc;
                    let e1 = (a1 + b1 * xc) - xc;
                    (e0.min(e1), e0.max(e1))
                })
                .collect();
            (
                pb.slope,
                pb.slope_ci95,
                pb.intercept,
                pb.intercept_ci95,
                Some(pb.cusum_p),
                cis,
            )
        }
        RegressionMethod::Deming => {
            let (s, a) = fit_deming_core(&input.x, &input.y, input.lambda_ratio, false)?;
            let ci = jackknife_ci(
                &input.x,
                &input.y,
                &input.mdl_levels,
                input.lambda_ratio,
                false,
                s,
                a,
            )?;
            (
                s,
                ci.slope_ci95,
                a,
                ci.intercept_ci95,
                None,
                ci.mdl_bias_cis,
            )
        }
        RegressionMethod::WeightedDeming => {
            let (s, a) = fit_deming_core(&input.x, &input.y, input.lambda_ratio, true)?;
            let ci = jackknife_ci(
                &input.x,
                &input.y,
                &input.mdl_levels,
                input.lambda_ratio,
                true,
                s,
                a,
            )?;
            (
                s,
                ci.slope_ci95,
                a,
                ci.intercept_ci95,
                None,
                ci.mdl_bias_cis,
            )
        }
    };

    let has_threshold = input.allowable_bias_pct.is_some() || input.allowable_bias_abs.is_some();
    let mut mdl_bias = Vec::with_capacity(input.mdl_levels.len());
    for (&xc, bias_ci95) in input.mdl_levels.iter().zip(bias_cis) {
        let predicted_y = intercept + slope * xc;
        let bias_abs = predicted_y - xc;
        let bias_pct = (bias_abs / xc) * 100.0;
        ensure_finite(&[predicted_y, bias_abs, bias_pct, bias_ci95.0, bias_ci95.1])?;
        let pass = match (input.allowable_bias_pct, input.allowable_bias_abs) {
            (Some(pct_lim), _) => bias_pct.abs() <= pct_lim,
            (None, Some(abs_lim)) => bias_abs.abs() <= abs_lim,
            (None, None) => false,
        };
        mdl_bias.push(MdlBiasEval {
            x_c: xc,
            predicted_y,
            bias_abs,
            bias_pct,
            bias_ci95,
            pass,
        });
    }

    let verdict = if mdl_bias.is_empty() || !has_threshold {
        ProtocolVerdict::Conditional
    } else if mdl_bias.iter().all(|m| m.pass) {
        ProtocolVerdict::Pass
    } else {
        ProtocolVerdict::Fail
    };

    Ok(Ep09RegressionResult {
        method: input.method,
        n: input.x.len(),
        slope,
        slope_ci95,
        intercept,
        intercept_ci95,
        pearson_r: r,
        cusum_p,
        mdl_bias,
        verdict,
        warnings,
    })
}
