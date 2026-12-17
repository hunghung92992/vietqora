//! Hàm gamma không đầy đủ chuẩn hóa & phân vị chi bình phương `χ²(p, df)`.

use std::f64::consts::PI;

use super::norm_inv;
use crate::CalcError;

/// Hàm log-Gamma `ln(Γ(z))` theo xấp xỉ Lanczos (`g = 7`, 9 hệ số).
pub(crate) fn ln_gamma(z: f64) -> f64 {
    const COEFFS: [f64; 9] = [
        0.999_999_999_999_809_9,
        676.520_368_121_885_1,
        -1_259.139_216_722_402_8,
        771.323_428_777_653_1,
        -176.615_029_162_140_6,
        12.507_343_278_686_905,
        -0.138_571_095_265_720_12,
        9.984_369_578_019_572e-6,
        1.505_632_735_149_311_6e-7,
    ];
    if z < 0.5 {
        return PI.ln() - (PI * z).sin().ln() - ln_gamma(1.0 - z);
    }
    let z = z - 1.0;
    let mut x = COEFFS[0];
    for (i, &c) in COEFFS.iter().enumerate().skip(1) {
        x += c / (z + i as f64);
    }
    let t = z + 7.5;
    0.5 * (2.0 * PI).ln() + (z + 0.5) * t.ln() - t + x.ln()
}

/// Hàm gamma không đầy đủ chuẩn hóa dưới `P(a, x)`.
pub(crate) fn reg_gamma_p(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x < a + 1.0 {
        let mut ap = a;
        let mut term = 1.0 / a;
        let mut sum = term;
        for _ in 0..5000 {
            ap += 1.0;
            term *= x / ap;
            sum += term;
            if term.abs() < sum.abs() * 1e-15 {
                break;
            }
        }
        (sum * (-x + a * x.ln() - ln_gamma(a)).exp()).clamp(0.0, 1.0)
    } else {
        (1.0 - reg_gamma_q(a, x)).clamp(0.0, 1.0)
    }
}

/// Hàm gamma không đầy đủ chuẩn hóa trên `Q(a, x)` qua phân số liên tục Lentz.
pub(crate) fn reg_gamma_q(a: f64, x: f64) -> f64 {
    if x <= 0.0 {
        return 1.0;
    }
    if x < a + 1.0 {
        return (1.0 - reg_gamma_p(a, x)).clamp(0.0, 1.0);
    }
    const TINY: f64 = 1e-30;
    let mut b = x + 1.0 - a;
    let mut c = 1.0 / TINY;
    let mut d = 1.0 / b;
    let mut h = d;
    for i in 1..=5000 {
        let an = -(i as f64) * ((i as f64) - a);
        b += 2.0;
        d = an * d + b;
        if d.abs() < TINY {
            d = TINY;
        }
        c = b + an / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        let del = d * c;
        h *= del;
        if (del - 1.0).abs() < 1e-15 {
            break;
        }
    }
    ((-x + a * x.ln() - ln_gamma(a)).exp() * h).clamp(0.0, 1.0)
}

/// Phân vị chi bình phương `χ²(p, df)`.
pub fn chi2_quantile(p: f64, df: f64) -> Result<f64, CalcError> {
    if !p.is_finite() || !df.is_finite() || p <= 0.0 || p >= 1.0 || df <= 0.0 {
        return Err(CalcError::InvalidParameter("chi2_quantile"));
    }
    let a = 0.5 * df;
    let z = norm_inv(p)?;
    let t = 1.0 - 2.0 / (9.0 * df) + z * (2.0 / (9.0 * df)).sqrt();
    let mut x = if t > 0.0 {
        df * t * t * t
    } else {
        (df * 0.1).max(1e-6)
    };
    if df >= 5_000.0 && x.is_finite() && x > 0.0 {
        return Ok(x);
    }
    if !x.is_finite() || x <= 0.0 {
        x = df;
    }
    let mut lo = 0.0;
    let mut hi = x.max(df);
    while reg_gamma_p(a, 0.5 * hi) < p {
        hi *= 2.0;
        if hi > 1e12 {
            return Err(CalcError::InvalidParameter("chi2_overflow"));
        }
    }
    x = x.clamp(lo + 1e-12, hi);
    let log_norm = a * 2.0_f64.ln() + ln_gamma(a);
    for _ in 0..80 {
        let diff = reg_gamma_p(a, 0.5 * x) - p;
        if diff.abs() <= 1e-13 {
            break;
        }
        if diff < 0.0 {
            lo = x;
        } else {
            hi = x;
        }
        let pdf = ((a - 1.0) * x.ln() - 0.5 * x - log_norm).exp();
        let next = if pdf > 1e-30 {
            x - diff / pdf
        } else {
            0.5 * (lo + hi)
        };
        x = if next > lo && next < hi {
            next
        } else {
            0.5 * (lo + hi)
        };
        if (hi - lo) <= 1e-12 * x.max(1.0) {
            break;
        }
    }
    Ok(x)
}
