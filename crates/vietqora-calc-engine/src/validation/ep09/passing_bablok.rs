//! Hồi quy phi tham số Passing-Bablok (1983) và kiểm định tuyến tính Cusum (`CLSI EP09c`).

use crate::CalcError;
use crate::validation::stats::{ks_survival_p_value, median_sorted};

pub(super) struct PassingBablokFit {
    pub slope: f64,
    pub slope_ci95: (f64, f64),
    pub intercept: f64,
    pub intercept_ci95: (f64, f64),
    /// Hai đường biên ghép cặp `(intercept_at_slope_lo, slope_lo)` & `(intercept_at_slope_hi, slope_hi)`
    /// để tính CI `Bias(X_c)` bảo toàn tương quan âm giữa `a` và `b`.
    pub paired_lines: ((f64, f64), (f64, f64)),
    pub cusum_p: f64,
    pub skipped_ties: bool,
    pub unbounded_ci: bool,
}

fn median_vec(mut v: Vec<f64>) -> Result<f64, CalcError> {
    v.sort_by(f64::total_cmp);
    median_sorted(&v).ok_or(CalcError::DegenerateRegressionInput)
}

pub(super) fn fit_passing_bablok(x: &[f64], y: &[f64]) -> Result<PassingBablokFit, CalcError> {
    let n = x.len();
    let mut slopes = Vec::with_capacity(n * (n - 1) / 2);
    let mut k_neg = 0usize;
    let mut skipped_ties = false;

    for i in 0..n {
        for j in (i + 1)..n {
            let dx = x[j] - x[i];
            let dy = y[j] - y[i];
            if dx == 0.0 && dy == 0.0 {
                skipped_ties = true;
                continue;
            }
            let s = if dx == 0.0 {
                if dy > 0.0 {
                    f64::INFINITY
                } else {
                    f64::NEG_INFINITY
                }
            } else {
                dy / dx
            };
            if (s + 1.0).abs() <= 1e-12 {
                continue;
            }
            if s < -1.0 {
                k_neg += 1;
            }
            slopes.push(s);
        }
    }

    let m = slopes.len();
    if m == 0 {
        return Err(CalcError::DegenerateRegressionInput);
    }
    slopes.sort_by(f64::total_cmp);

    let slope = if m % 2 == 1 {
        let idx = (m - 1) / 2 + k_neg;
        if idx >= m {
            return Err(CalcError::DegenerateRegressionInput);
        }
        slopes[idx]
    } else {
        let idx1 = m / 2 - 1 + k_neg;
        let idx2 = m / 2 + k_neg;
        if idx2 >= m {
            return Err(CalcError::DegenerateRegressionInput);
        }
        0.5 * (slopes[idx1] + slopes[idx2])
    };
    if !slope.is_finite() {
        return Err(CalcError::DegenerateRegressionInput);
    }

    let intercept = median_vec(x.iter().zip(y).map(|(&xi, &yi)| yi - slope * xi).collect())?;

    let nf = n as f64;
    let c_gamma = 1.959_963_984_54 * (nf * (nf - 1.0) * (2.0 * nf + 5.0) / 18.0).sqrt();
    let m1 = (((m as f64) - c_gamma) / 2.0).round().max(1.0) as usize;
    let m2 = m.saturating_sub(m1).saturating_add(1).min(m);
    let raw_lo = m1.saturating_sub(1) + k_neg;
    let raw_hi = m2.saturating_sub(1) + k_neg;
    let mut unbounded_ci = raw_hi >= m;

    let min_finite = slopes
        .iter()
        .copied()
        .find(|v| v.is_finite())
        .unwrap_or(slope);
    let max_finite = slopes
        .iter()
        .rev()
        .copied()
        .find(|v| v.is_finite())
        .unwrap_or(slope);

    let lo_cand = slopes[raw_lo.min(m - 1)];
    let hi_cand = slopes[raw_hi.min(m - 1)];
    let s_lo = if lo_cand.is_finite() {
        lo_cand
    } else {
        unbounded_ci = true;
        min_finite
    };
    let s_hi = if hi_cand.is_finite() {
        hi_cand
    } else {
        unbounded_ci = true;
        max_finite
    };
    let slope_ci95 = (s_lo.min(s_hi), s_lo.max(s_hi));

    // Cặp đường tương ứng: slope_hi -> a_from_hi (nhỏ hơn); slope_lo -> a_from_lo (lớn hơn)
    let a_from_hi = median_vec(
        x.iter()
            .zip(y)
            .map(|(&xi, &yi)| yi - slope_ci95.1 * xi)
            .collect(),
    )?;
    let a_from_lo = median_vec(
        x.iter()
            .zip(y)
            .map(|(&xi, &yi)| yi - slope_ci95.0 * xi)
            .collect(),
    )?;
    let intercept_ci95 = (a_from_hi.min(a_from_lo), a_from_hi.max(a_from_lo));

    Ok(PassingBablokFit {
        slope,
        slope_ci95,
        intercept,
        intercept_ci95,
        paired_lines: ((a_from_lo, slope_ci95.0), (a_from_hi, slope_ci95.1)),
        cusum_p: cusum_linearity_p(x, y, intercept, slope),
        skipped_ties,
        unbounded_ci,
    })
}

fn cusum_linearity_p(x: &[f64], y: &[f64], intercept: f64, slope: f64) -> f64 {
    let mut ranked: Vec<(f64, f64)> = x
        .iter()
        .zip(y)
        .map(|(&xi, &yi)| {
            let resid = yi - (intercept + slope * xi);
            let score = if slope > 0.0 {
                (slope * yi + xi - slope * intercept) / slope.hypot(1.0)
            } else {
                xi
            };
            (score, resid)
        })
        .collect();
    ranked.sort_by(|a, b| a.0.total_cmp(&b.0));

    let max_y = y.iter().map(|v| v.abs()).fold(0.0_f64, f64::max).max(1.0);
    let zero_tol = max_y * 1e-12;
    let n_pos = ranked.iter().filter(|&&(_, r)| r > zero_tol).count();
    let n_neg = ranked.iter().filter(|&&(_, r)| r < -zero_tol).count();
    if n_pos == 0 || n_neg == 0 {
        return 1.0;
    }
    let step_pos = (n_neg as f64 / n_pos as f64).sqrt();
    let step_neg = -(n_pos as f64 / n_neg as f64).sqrt();
    let mut cum = 0.0;
    let mut max_abs = 0.0_f64;
    for &(_, r) in &ranked {
        if r > zero_tol {
            cum += step_pos;
        } else if r < -zero_tol {
            cum += step_neg;
        }
        max_abs = max_abs.max(cum.abs());
    }
    ks_survival_p_value(max_abs / ((n_pos + n_neg) as f64).sqrt())
}
