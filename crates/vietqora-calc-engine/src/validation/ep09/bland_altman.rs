//! `CALC-020` — Phân tích sai khác `Bland-Altman` (`CLSI EP09c`).

use serde::{Deserialize, Serialize};

use crate::validation::stats::mean_and_sample_sd;
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BlandAltmanPoint {
    pub x: f64,
    pub y: f64,
    pub mean_xy: f64,
    pub diff: f64,
    pub pct_diff_ref_x: Option<f64>,
    pub pct_diff_mean: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct BlandAltmanResult {
    pub n: usize,
    pub mean_diff: f64,
    pub sd_diff: f64,
    pub loa_lower: f64,
    pub loa_upper: f64,
    pub mean_pct_diff: Option<f64>,
    pub sd_pct_diff: Option<f64>,
    pub points: Vec<BlandAltmanPoint>,
    pub warnings: Vec<&'static str>,
}

/// `CALC-020`: Phân tích sai khác tuyệt đối & tương đối (`Mean Bias`, `SD_d`, `95% LoA`).
pub fn bland_altman(x: &[f64], y: &[f64]) -> Result<BlandAltmanResult, CalcError> {
    if x.len() != y.len() {
        return Err(CalcError::PairLengthMismatch);
    }
    if x.len() < 3 {
        return Err(CalcError::InsufficientPairs);
    }
    ensure_finite(x)?;
    ensure_finite(y)?;

    let mut warnings = Vec::new();
    if x.len() < 40 {
        warnings.push("LOW_N_EP09_LT_40");
    }

    let mut diffs = Vec::with_capacity(x.len());
    let mut pct_diffs = Vec::with_capacity(x.len());
    let mut points = Vec::with_capacity(x.len());
    let mut skipped_zero_ref = false;

    for (&xi, &yi) in x.iter().zip(y) {
        let diff = yi - xi;
        let mean_xy = 0.5 * xi + 0.5 * yi;
        ensure_finite(&[diff, mean_xy])?;
        let pct_ref_x = if xi != 0.0 {
            let p = (diff / xi) * 100.0;
            ensure_finite(&[p])?;
            pct_diffs.push(p);
            Some(p)
        } else {
            skipped_zero_ref = true;
            None
        };
        let pct_mean = if mean_xy != 0.0 {
            let pm = (diff / mean_xy) * 100.0;
            ensure_finite(&[pm])?;
            Some(pm)
        } else {
            None
        };
        diffs.push(diff);
        points.push(BlandAltmanPoint {
            x: xi,
            y: yi,
            mean_xy,
            diff,
            pct_diff_ref_x: pct_ref_x,
            pct_diff_mean: pct_mean,
        });
    }

    if skipped_zero_ref {
        warnings.push("ZERO_REF_VALUE_SKIPPED_PCT");
    }

    let (mean_diff, sd_diff) = mean_and_sample_sd(&diffs)?;
    let loa_lower = mean_diff - 1.96 * sd_diff;
    let loa_upper = mean_diff + 1.96 * sd_diff;
    ensure_finite(&[loa_lower, loa_upper])?;

    let (mean_pct_diff, sd_pct_diff) = if pct_diffs.len() >= 2 {
        let (mp, sp) = mean_and_sample_sd(&pct_diffs)?;
        (Some(mp), Some(sp))
    } else if pct_diffs.len() == 1 {
        ensure_finite(&[pct_diffs[0]])?;
        (Some(pct_diffs[0]), None)
    } else {
        (None, None)
    };

    Ok(BlandAltmanResult {
        n: x.len(),
        mean_diff,
        sd_diff,
        loa_lower,
        loa_upper,
        mean_pct_diff,
        sd_pct_diff,
        points,
        warnings,
    })
}
