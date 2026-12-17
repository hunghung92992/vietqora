//! Hàm toán thống kê chung cho `MOD-002` (thuần Rust `IEEE 754 f64`, 0 I/O, không `.unwrap()`).

mod beta_t;
mod special;

use std::f64::consts::{FRAC_1_SQRT_2, PI};

pub use beta_t::{f_cdf, f_quantile, student_t_cdf, student_t_quantile};
pub use special::chi2_quantile;
use special::{ln_gamma, reg_gamma_p, reg_gamma_q};

use crate::CalcError;

fn erfc_exact(x: f64) -> f64 {
    if x == 0.0 {
        return 1.0;
    }
    if x < 0.0 {
        return 2.0 - erfc_exact(-x);
    }
    let x2 = x * x;
    if x2 < 1.5 {
        1.0 - reg_gamma_p(0.5, x2)
    } else {
        reg_gamma_q(0.5, x2)
    }
}

/// CDF phân phối chuẩn tắc `Φ(z)`.
pub fn normal_cdf(z: f64) -> f64 {
    if z.is_nan() {
        return f64::NAN;
    }
    if z <= -40.0 {
        return 0.0;
    }
    if z >= 40.0 {
        return 1.0;
    }
    0.5 * erfc_exact(-z * FRAC_1_SQRT_2)
}

fn normal_pdf(z: f64) -> f64 {
    (-0.5 * z * z).exp() / (2.0 * PI).sqrt()
}

/// Phân vị phân phối chuẩn tắc `Φ⁻¹(p)` (Acklam + hiệu chỉnh Halley/Newton).
pub fn norm_inv(p: f64) -> Result<f64, CalcError> {
    if !p.is_finite() || p <= 0.0 || p >= 1.0 {
        return Err(CalcError::InvalidParameter("probability"));
    }
    const A: [f64; 6] = [
        -3.969_683_028_665_376e1,
        2.209_460_984_245_205e2,
        -2.759_285_104_469_687e2,
        1.383_577_518_672_69e2,
        -3.066_479_806_614_716e1,
        2.506_628_277_459_239,
    ];
    const B: [f64; 5] = [
        -5.447_609_879_822_406e1,
        1.615_858_368_580_409e2,
        -1.556_989_798_598_866e2,
        6.680_131_188_771_972e1,
        -1.328_068_155_288_572e1,
    ];
    const C: [f64; 6] = [
        -7.784_894_002_430_293e-3,
        -3.223_964_580_411_365e-1,
        -2.400_758_277_161_838,
        -2.549_732_539_343_734,
        4.374_664_141_464_968,
        2.938_163_982_698_783,
    ];
    const D: [f64; 4] = [
        7.784_695_709_041_462e-3,
        3.224_671_290_700_398e-1,
        2.445_134_137_142_996,
        3.754_408_661_907_416,
    ];
    const P_LOW: f64 = 0.02425;
    const P_HIGH: f64 = 1.0 - P_LOW;

    let mut x = if p < P_LOW {
        let q = (-2.0 * p.ln()).sqrt();
        (((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    } else if p <= P_HIGH {
        let q = p - 0.5;
        let r = q * q;
        (((((A[0] * r + A[1]) * r + A[2]) * r + A[3]) * r + A[4]) * r + A[5]) * q
            / (((((B[0] * r + B[1]) * r + B[2]) * r + B[3]) * r + B[4]) * r + 1.0)
    } else {
        let q = (-2.0 * (1.0 - p).ln()).sqrt();
        -(((((C[0] * q + C[1]) * q + C[2]) * q + C[3]) * q + C[4]) * q + C[5])
            / ((((D[0] * q + D[1]) * q + D[2]) * q + D[3]) * q + 1.0)
    };

    for _ in 0..2 {
        let err = normal_cdf(x) - p;
        let pdf = normal_pdf(x);
        if pdf > 0.0 {
            let u = err / pdf;
            x -= u / (1.0 + 0.5 * x * u);
        }
    }
    Ok(x)
}

/// CDF phân phối nhị thức `P(K <= k)` với `K ~ Binomial(n, p)`.
pub fn binomial_cdf(k: usize, n: usize, p: f64) -> Result<f64, CalcError> {
    if !p.is_finite() || !(0.0..=1.0).contains(&p) {
        return Err(CalcError::InvalidParameter("binomial_p"));
    }
    if k >= n || p == 0.0 {
        return Ok(1.0);
    }
    if p == 1.0 {
        return Ok(0.0);
    }
    let ln_n_fact = ln_gamma((n as f64) + 1.0);
    let ln_p = p.ln();
    let ln_q = (1.0 - p).ln();
    let mut sum = 0.0;
    for i in 0..=k {
        let ln_comb = ln_n_fact - ln_gamma((i as f64) + 1.0) - ln_gamma(((n - i) as f64) + 1.0);
        sum += (ln_comb + (i as f64) * ln_p + ((n - i) as f64) * ln_q).exp();
    }
    Ok(sum.clamp(0.0, 1.0))
}

/// Khoảng tin cậy hai phía Wilson Score (trả về tỷ lệ `%` trong `[0, 100]`).
pub fn wilson_ci_pct(successes: u64, total: u64, z: f64) -> Result<(f64, f64), CalcError> {
    if total == 0 || successes > total || !z.is_finite() || z <= 0.0 {
        return Err(CalcError::InvalidParameter("wilson_ci"));
    }
    let n = total as f64;
    let p_hat = (successes as f64) / n;
    let z2 = z * z;
    let denom = 1.0 + z2 / n;
    let center = p_hat + z2 / (2.0 * n);
    let half = z * (p_hat * (1.0 - p_hat) / n + z2 / (4.0 * n * n)).sqrt();
    let lo = ((center - half) / denom).clamp(0.0, 1.0) * 100.0;
    let hi = ((center + half) / denom).clamp(0.0, 1.0) * 100.0;
    Ok((lo, hi))
}

/// Xác suất p-value tiệm cận Kolmogorov-Smirnov (Cusum EP09c).
pub fn ks_survival_p_value(lambda: f64) -> f64 {
    if !lambda.is_finite() || lambda < 0.27 {
        return 1.0;
    }
    let mut sum = 0.0;
    for k in 1..=100 {
        let kf = k as f64;
        let term = (-2.0 * kf * kf * lambda * lambda).exp();
        if k % 2 == 1 {
            sum += term;
        } else {
            sum -= term;
        }
        if term < 1e-15 {
            break;
        }
    }
    (2.0 * sum).clamp(0.0, 1.0)
}

/// Trung vị an toàn trên lát đã sắp xếp.
pub fn median_sorted(sorted: &[f64]) -> Option<f64> {
    let n = sorted.len();
    if n == 0 {
        return None;
    }
    if n % 2 == 1 {
        Some(sorted[n / 2])
    } else {
        Some(0.5 * (sorted[n / 2 - 1] + sorted[n / 2]))
    }
}

/// Tứ phân vị `(Q1, Q3, IQR)` trên lát đã sắp xếp (nội suy tuyến tính).
pub fn quartiles_iqr_sorted(sorted: &[f64]) -> Option<(f64, f64, f64)> {
    let n = sorted.len();
    if n < 4 {
        return None;
    }
    let interp = |q: f64| -> f64 {
        let pos = q * ((n - 1) as f64);
        let lo = pos.floor() as usize;
        let hi = pos.ceil() as usize;
        let frac = pos - (lo as f64);
        sorted[lo] + frac * (sorted[hi] - sorted[lo])
    };
    let q1 = interp(0.25);
    let q3 = interp(0.75);
    Some((q1, q3, q3 - q1))
}

/// Trung bình và độ lệch chuẩn mẫu (`ddof = 1`), chống tràn số vô cực.
pub fn mean_and_sample_sd(values: &[f64]) -> Result<(f64, f64), CalcError> {
    if values.len() < 2 {
        return Err(CalcError::InsufficientPairs);
    }
    let n = values.len() as f64;
    let mean = values.iter().sum::<f64>() / n;
    let ss = values.iter().map(|&v| (v - mean).powi(2)).sum::<f64>();
    let sd = (ss / (n - 1.0)).sqrt();
    if !mean.is_finite() || !sd.is_finite() {
        return Err(CalcError::NonFiniteInput);
    }
    Ok((mean, sd))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reference_distributions_match_exact_values() {
        let z = norm_inv(0.975).expect("z0.975");
        assert!((z - 1.959_963_984_54).abs() < 1e-9);

        let chi2 = chi2_quantile(1.0 - 0.05 / 3.0, 20.0).expect("chi2");
        assert!((chi2 - 35.702_470_44).abs() < 1e-6);

        let t4 = student_t_quantile(0.975, 4.0).expect("t4");
        assert!((t4 - 2.776_445_105).abs() < 1e-7);

        let f_val = f_quantile(0.95, 4.0, 20.0).expect("f(0.95,4,20)");
        assert!((f_val - 2.866_081_4).abs() < 1e-5);

        let cov120 =
            binomial_cdf(6, 120, 0.025).expect("cdf6") - binomial_cdf(0, 120, 0.025).expect("cdf0");
        assert!((cov120 - 0.920_466_55).abs() < 1e-6);

        let (q1, q3, iqr) = quartiles_iqr_sorted(&[1.0, 2.0, 3.0, 4.0, 5.0]).expect("iqr");
        assert!((q1 - 2.0).abs() < 1e-12 && (q3 - 4.0).abs() < 1e-12 && (iqr - 2.0).abs() < 1e-12);
    }
}
