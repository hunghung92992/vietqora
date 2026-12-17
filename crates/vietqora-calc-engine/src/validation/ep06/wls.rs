//! `CALC-014` — Hồi quy Tuyến tính có Trọng số `WLS` & Độ lệch Tuyến tính (`CLSI EP06-Ed2`).

use serde::{Deserialize, Serialize};

use crate::validation::registry::ProtocolVerdict;
use crate::validation::stats::{mean_and_sample_sd, student_t_quantile};
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LinearityLevel {
    pub x: f64,
    pub replicates: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AdlSpec {
    pub adl_pct: f64,
    #[serde(default)]
    pub adl_abs: Option<f64>,
    #[serde(default)]
    pub adl_cutoff: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep06Input {
    pub levels: Vec<LinearityLevel>,
    pub adl: AdlSpec,
    #[serde(default = "default_confidence")]
    pub confidence_level: f64,
}

fn default_confidence() -> f64 {
    0.90
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep06LevelResult {
    pub x: f64,
    pub n_replicates: usize,
    pub mean_y: f64,
    pub sd_y: f64,
    pub cv_pct: Option<f64>,
    pub weight: f64,
    pub pred_y: f64,
    pub dl_abs: f64,
    pub dl_pct: Option<f64>,
    pub dl_ci_lower: f64,
    pub dl_ci_upper: f64,
    pub pass: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ep06Result {
    pub slope: f64,
    pub intercept: f64,
    pub level_results: Vec<Ep06LevelResult>,
    pub verified_range: Option<(f64, f64)>,
    pub verdict: ProtocolVerdict,
    pub warnings: Vec<&'static str>,
}

/// `CALC-014`: Hồi quy tuyến tính có trọng số `WLS` & đánh giá độ lệch tuyến tính `DL / %DL`.
pub fn evaluate_linearity(input: &Ep06Input) -> Result<Ep06Result, CalcError> {
    if input.levels.len() < 5 {
        return Err(CalcError::InsufficientLevelsEp06);
    }
    ensure_finite(&[input.adl.adl_pct, input.confidence_level])?;
    if input.adl.adl_pct <= 0.0 {
        return Err(CalcError::InvalidParameter("adl_pct"));
    }
    if !(0.5..1.0).contains(&input.confidence_level) {
        return Err(CalcError::InvalidParameter("confidence_level"));
    }
    if let Some(a) = input.adl.adl_abs {
        ensure_finite(&[a])?;
        if a <= 0.0 {
            return Err(CalcError::InvalidParameter("adl_abs"));
        }
    }
    if let Some(c) = input.adl.adl_cutoff {
        ensure_finite(&[c])?;
        if input.adl.adl_abs.is_none() {
            return Err(CalcError::InvalidParameter("adl_abs"));
        }
    }

    let mut sorted_levels = input.levels.clone();
    for lvl in &sorted_levels {
        ensure_finite(&[lvl.x])?;
        ensure_finite(&lvl.replicates)?;
        if lvl.replicates.len() < 2 {
            return Err(CalcError::InsufficientLevelsEp06);
        }
    }
    sorted_levels.sort_by(|a, b| a.x.total_cmp(&b.x));
    if sorted_levels
        .windows(2)
        .any(|w| (w[1].x - w[0].x).abs() == 0.0)
    {
        return Err(CalcError::InvalidParameter("duplicate_x_levels"));
    }

    let mut means = Vec::with_capacity(sorted_levels.len());
    let mut sds = Vec::with_capacity(sorted_levels.len());
    let mut variances = Vec::with_capacity(sorted_levels.len());
    for lvl in &sorted_levels {
        let (mean, sd) = mean_and_sample_sd(&lvl.replicates)?;
        means.push(mean);
        sds.push(sd);
        variances.push(sd * sd);
    }

    let mut warnings = Vec::new();
    let max_var = variances.iter().copied().fold(0.0_f64, f64::max);
    let min_pos_var = variances
        .iter()
        .copied()
        .filter(|&v| v > 0.0)
        .reduce(f64::min);
    let var_floor = min_pos_var.map(|mv| mv.max(max_var * 1e-12));
    let needs_smoothing =
        variances.contains(&0.0) || var_floor.is_some_and(|fl| variances.iter().any(|&v| v < fl));
    let weights: Vec<f64> = if needs_smoothing {
        warnings.push("ZERO_LEVEL_VARIANCE_SMOOTHED");
        match var_floor {
            Some(fl) if fl > 0.0 => sorted_levels
                .iter()
                .zip(&variances)
                .map(|(lvl, &v)| (lvl.replicates.len() as f64) / v.max(fl))
                .collect(),
            _ => sorted_levels
                .iter()
                .map(|lvl| lvl.replicates.len() as f64)
                .collect(),
        }
    } else {
        sorted_levels
            .iter()
            .zip(&variances)
            .map(|(lvl, &v)| (lvl.replicates.len() as f64) / v)
            .collect()
    };

    let sum_w: f64 = weights.iter().sum();
    if sum_w <= 0.0 || !sum_w.is_finite() {
        return Err(CalcError::DegenerateRegressionInput);
    }
    let x_bar_w: f64 = sorted_levels
        .iter()
        .zip(&weights)
        .map(|(lvl, &w)| w * lvl.x)
        .sum::<f64>()
        / sum_w;
    let y_bar_w: f64 = means
        .iter()
        .zip(&weights)
        .map(|(&y, &w)| w * y)
        .sum::<f64>()
        / sum_w;

    let sxx: f64 = sorted_levels
        .iter()
        .zip(&weights)
        .map(|(lvl, &w)| w * (lvl.x - x_bar_w).powi(2))
        .sum();
    if !sxx.is_finite() || sxx <= 0.0 {
        return Err(CalcError::DegenerateRegressionInput);
    }
    let sxy: f64 = sorted_levels
        .iter()
        .zip(&means)
        .zip(&weights)
        .map(|((lvl, &y), &w)| w * (lvl.x - x_bar_w) * (y - y_bar_w))
        .sum();

    let slope = sxy / sxx;
    let intercept = y_bar_w - slope * x_bar_w;
    ensure_finite(&[sxy, slope, intercept])?;

    let total_df: usize = sorted_levels.iter().map(|l| l.replicates.len() - 1).sum();
    let alpha = 1.0 - input.confidence_level;
    let t_crit = student_t_quantile(1.0 - alpha / 2.0, total_df as f64)?;

    let mut level_results = Vec::with_capacity(sorted_levels.len());
    for i in 0..sorted_levels.len() {
        let lvl = &sorted_levels[i];
        let mean_y = means[i];
        let sd_y = sds[i];
        let pred_y = intercept + slope * lvl.x;
        let dl_abs = mean_y - pred_y;
        let dl_pct = if pred_y.abs() > 0.0 {
            Some((dl_abs / pred_y) * 100.0)
        } else {
            None
        };
        let cv_pct = if mean_y.abs() > 0.0 {
            Some((sd_y / mean_y.abs()) * 100.0)
        } else {
            None
        };

        let h_ii = weights[i] * (1.0 / sum_w + (lvl.x - x_bar_w).powi(2) / sxx);
        let se_dl = ((1.0 - h_ii).max(0.0) / weights[i]).sqrt();
        let half_ci = t_crit * se_dl;
        ensure_finite(&[pred_y, dl_abs, se_dl, half_ci])?;
        if let Some(p) = dl_pct {
            ensure_finite(&[p])?;
        }
        if let Some(c) = cv_pct {
            ensure_finite(&[c])?;
        }
        let pass = match (input.adl.adl_abs, input.adl.adl_cutoff) {
            (Some(adl_abs), Some(cut)) if lvl.x < cut => dl_abs.abs() <= adl_abs,
            (Some(adl_abs), None) => dl_abs.abs() <= adl_abs,
            _ => dl_pct.is_some_and(|pct| pct.abs() <= input.adl.adl_pct),
        };

        level_results.push(Ep06LevelResult {
            x: lvl.x,
            n_replicates: lvl.replicates.len(),
            mean_y,
            sd_y,
            cv_pct,
            weight: weights[i],
            pred_y,
            dl_abs,
            dl_pct,
            dl_ci_lower: dl_abs - half_ci,
            dl_ci_upper: dl_abs + half_ci,
            pass,
        });
    }

    let (verified_range, verdict) = resolve_verified_range(&level_results);
    Ok(Ep06Result {
        slope,
        intercept,
        level_results,
        verified_range,
        verdict,
        warnings,
    })
}

fn resolve_verified_range(results: &[Ep06LevelResult]) -> (Option<(f64, f64)>, ProtocolVerdict) {
    if results.iter().all(|r| r.pass) {
        return (
            Some((results[0].x, results[results.len() - 1].x)),
            ProtocolVerdict::Pass,
        );
    }
    let mut best: Option<(usize, usize)> = None;
    let mut start: Option<usize> = None;
    for (idx, r) in results.iter().enumerate() {
        if r.pass {
            let s = *start.get_or_insert(idx);
            let len = idx - s + 1;
            let best_len = best.map_or(0, |(bs, be)| be - bs + 1);
            if len >= 5 && len > best_len {
                best = Some((s, idx));
            }
        } else {
            start = None;
        }
    }
    match best {
        Some((s, e)) => (
            Some((results[s].x, results[e].x)),
            ProtocolVerdict::Conditional,
        ),
        None => (None, ProtocolVerdict::Fail),
    }
}
