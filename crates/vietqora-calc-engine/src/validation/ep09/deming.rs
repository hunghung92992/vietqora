//! Hồi quy Deming & Weighted Deming kèm khoảng tin cậy 95% Jackknife đồng hiệp phương sai (`CLSI EP09c`).

use crate::CalcError;
use crate::validation::stats::student_t_quantile;

pub(super) struct DemingCi {
    pub slope_ci95: (f64, f64),
    pub intercept_ci95: (f64, f64),
    pub mdl_bias_cis: Vec<(f64, f64)>,
}

fn deming_point(
    x: &[f64],
    y: &[f64],
    lambda_ratio: f64,
    weights: Option<&[f64]>,
) -> Result<(f64, f64), CalcError> {
    let n = x.len();
    let (mut sum_w, mut wx, mut wy) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let w = weights.map_or(1.0, |ws| ws[i]);
        sum_w += w;
        wx += w * x[i];
        wy += w * y[i];
    }
    if sum_w <= 0.0 || !sum_w.is_finite() {
        return Err(CalcError::DegenerateRegressionInput);
    }
    let (mx, my) = (wx / sum_w, wy / sum_w);
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for i in 0..n {
        let w = weights.map_or(1.0, |ws| ws[i]);
        let (dx, dy) = (x[i] - mx, y[i] - my);
        sxx += w * dx * dx;
        syy += w * dy * dy;
        sxy += w * dx * dy;
    }
    let scale = (sxx * syy).sqrt();
    if !scale.is_finite() || scale == 0.0 || sxy.abs() <= 1e-15 * scale {
        return Err(CalcError::DegenerateRegressionInput);
    }
    let delta = 1.0 / lambda_ratio;
    let diff = syy - delta * sxx;
    let slope = (diff + (diff * diff + 4.0 * delta * sxy * sxy).sqrt()) / (2.0 * sxy);
    let intercept = my - slope * mx;
    if !slope.is_finite() || !intercept.is_finite() {
        return Err(CalcError::DegenerateRegressionInput);
    }
    Ok((slope, intercept))
}

pub(super) fn fit_deming_core(
    x: &[f64],
    y: &[f64],
    lambda_ratio: f64,
    weighted: bool,
) -> Result<(f64, f64), CalcError> {
    let (mut slope, mut intercept) = deming_point(x, y, lambda_ratio, None)?;
    if !weighted {
        return Ok((slope, intercept));
    }
    let n = x.len();
    let max_mag = x
        .iter()
        .chain(y.iter())
        .map(|v| v.abs())
        .fold(0.0_f64, f64::max)
        .max(1e-30);
    let floor = max_mag * 1e-6;
    let mut weights = vec![1.0; n];
    for _ in 0..30 {
        for i in 0..n {
            let x_hat = x[i]
                + (lambda_ratio * slope * (y[i] - intercept - slope * x[i]))
                    / (1.0 + lambda_ratio * slope * slope);
            let y_hat = intercept + slope * x_hat;
            let avg = ((x_hat + lambda_ratio * y_hat) / (1.0 + lambda_ratio))
                .abs()
                .max(floor);
            weights[i] = 1.0 / (avg * avg);
        }
        let (next_s, next_i) = deming_point(x, y, lambda_ratio, Some(&weights))?;
        let delta = (next_s - slope).abs() + (next_i - intercept).abs();
        slope = next_s;
        intercept = next_i;
        if delta <= 1e-10 * (1.0 + slope.abs() + intercept.abs()) {
            break;
        }
    }
    Ok((slope, intercept))
}

/// Ước lượng khoảng tin cậy 95% Jackknife cho slope, intercept và trực tiếp cho `Bias(X_c)` (bảo toàn hiệp phương sai).
pub(super) fn jackknife_ci(
    x: &[f64],
    y: &[f64],
    mdl_levels: &[f64],
    lambda_ratio: f64,
    weighted: bool,
    slope: f64,
    intercept: f64,
) -> Result<DemingCi, CalcError> {
    let n = x.len();
    let mut s_loo = Vec::with_capacity(n);
    let mut i_loo = Vec::with_capacity(n);
    for skip in 0..n {
        let mut xs = Vec::with_capacity(n - 1);
        let mut ys = Vec::with_capacity(n - 1);
        for idx in 0..n {
            if idx != skip {
                xs.push(x[idx]);
                ys.push(y[idx]);
            }
        }
        let (s, a) = fit_deming_core(&xs, &ys, lambda_ratio, weighted)?;
        s_loo.push(s);
        i_loo.push(a);
    }
    let nf = n as f64;
    let jack_se = |vals: &[f64]| -> f64 {
        let m = vals.iter().sum::<f64>() / nf;
        (((nf - 1.0) / nf) * vals.iter().map(|&v| (v - m).powi(2)).sum::<f64>()).sqrt()
    };
    let t = student_t_quantile(0.975, (n - 2) as f64)?;
    let se_s = jack_se(&s_loo);
    let se_i = jack_se(&i_loo);
    let slope_ci95 = (slope - t * se_s, slope + t * se_s);
    let intercept_ci95 = (intercept - t * se_i, intercept + t * se_i);
    if ![
        se_s,
        se_i,
        slope_ci95.0,
        slope_ci95.1,
        intercept_ci95.0,
        intercept_ci95.1,
    ]
    .iter()
    .all(|v| v.is_finite())
    {
        return Err(CalcError::NonFiniteInput);
    }

    let mut mdl_bias_cis = Vec::with_capacity(mdl_levels.len());
    for &xc in mdl_levels {
        let b_hat = (intercept + slope * xc) - xc;
        let b_loo: Vec<f64> = s_loo
            .iter()
            .zip(&i_loo)
            .map(|(&s, &a)| (a + s * xc) - xc)
            .collect();
        let se_b = jack_se(&b_loo);
        let lo = b_hat - t * se_b;
        let hi = b_hat + t * se_b;
        if !b_hat.is_finite() || !se_b.is_finite() || !lo.is_finite() || !hi.is_finite() {
            return Err(CalcError::NonFiniteInput);
        }
        mdl_bias_cis.push((lo, hi));
    }

    Ok(DemingCi {
        slope_ci95,
        intercept_ci95,
        mdl_bias_cis,
    })
}
