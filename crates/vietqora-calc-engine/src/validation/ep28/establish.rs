//! `CALC-016` — Thiết lập Khoảng Tham chiếu Phi tham số `n >= 120` & 90% CI (`CLSI EP28-A3c`).

use serde::Serialize;

use crate::validation::registry::ProtocolVerdict;
use crate::validation::stats::binomial_cdf;
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ep28EstablishResult {
    pub n: usize,
    pub lower_limit: f64,
    pub lower_ci_90: (f64, f64),
    pub lower_ci_ranks: (usize, usize),
    pub upper_limit: f64,
    pub upper_ci_90: (f64, f64),
    pub upper_ci_ranks: (usize, usize),
    pub ci_to_ri_ratio_low: Option<f64>,
    pub ci_to_ri_ratio_high: Option<f64>,
    pub verdict: ProtocolVerdict,
    pub warnings: Vec<&'static str>,
}

fn order_stat_interpolate(sorted: &[f64], rank_1based: f64) -> f64 {
    let n = sorted.len();
    let clamped = rank_1based.clamp(1.0, n as f64);
    let k = clamped.floor() as usize;
    let frac = clamped - (k as f64);
    if k >= n {
        sorted[n - 1]
    } else {
        (1.0 - frac) * sorted[k - 1] + frac * sorted[k]
    }
}

fn nonparametric_90ci_lower_ranks(n: usize) -> Result<(usize, usize), CalcError> {
    let p = 0.025;
    let mut l1 = 1usize;
    for cand in 1..=n {
        if binomial_cdf(cand - 1, n, p)? <= 0.05 {
            l1 = cand;
        } else {
            break;
        }
    }
    let cdf_l1_minus_1 = binomial_cdf(l1 - 1, n, p)?;
    let mut l2 = n;
    for cand in (l1 + 1)..=n {
        if binomial_cdf(cand - 1, n, p)? - cdf_l1_minus_1 >= 0.90 {
            l2 = cand;
            break;
        }
    }
    Ok((l1, l2))
}

/// `CALC-016`: Thiết lập khoảng tham chiếu phi tham số `2.5%` – `97.5%` và 90% CI nhị thức.
pub fn establish_nonparametric(values: &[f64]) -> Result<Ep28EstablishResult, CalcError> {
    let n = values.len();
    if n < 120 {
        return Err(CalcError::InsufficientNonParametricN);
    }
    ensure_finite(values)?;

    let mut sorted = values.to_vec();
    sorted.sort_by(f64::total_cmp);

    let lower_limit = order_stat_interpolate(&sorted, 0.025 * ((n + 1) as f64));
    let upper_limit = order_stat_interpolate(&sorted, 0.975 * ((n + 1) as f64));

    let (l1, l2) = nonparametric_90ci_lower_ranks(n)?;
    let (u1, u2) = (n + 1 - l2, n + 1 - l1);
    let lower_ci_90 = (sorted[l1 - 1], sorted[l2 - 1]);
    let upper_ci_90 = (sorted[u1 - 1], sorted[u2 - 1]);

    let ri_width = upper_limit - lower_limit;
    let mut warnings = Vec::new();
    let (ci_to_ri_ratio_low, ci_to_ri_ratio_high) = if ri_width.is_finite() && ri_width > 0.0 {
        let rl = (lower_ci_90.1 - lower_ci_90.0) / ri_width;
        let rh = (upper_ci_90.1 - upper_ci_90.0) / ri_width;
        ensure_finite(&[rl, rh])?;
        if rl >= 0.20 || rh >= 0.20 {
            warnings.push("WIDE_CI_TO_RI_RATIO");
        }
        (Some(rl), Some(rh))
    } else {
        (None, None)
    };

    Ok(Ep28EstablishResult {
        n,
        lower_limit,
        lower_ci_90,
        lower_ci_ranks: (l1, l2),
        upper_limit,
        upper_ci_90,
        upper_ci_ranks: (u1, u2),
        ci_to_ri_ratio_low,
        ci_to_ri_ratio_high,
        verdict: ProtocolVerdict::Pass,
        warnings,
    })
}
