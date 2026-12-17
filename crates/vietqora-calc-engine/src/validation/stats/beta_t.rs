//! Hàm beta không đầy đủ chuẩn hóa, Student's `t` và phân phối Fisher-Snedecor `F`.

use std::f64::consts::PI;

use super::norm_inv;
use super::special::ln_gamma;
use crate::CalcError;

fn betacf(x: f64, a: f64, b: f64) -> f64 {
    const TINY: f64 = 1e-30;
    let (qab, qap, qam) = (a + b, a + 1.0, a - 1.0);
    let mut c = 1.0;
    let mut d = 1.0 - qab * x / qap;
    if d.abs() < TINY {
        d = TINY;
    }
    d = 1.0 / d;
    let mut h = d;
    for m in 1..=300 {
        let mf = m as f64;
        let m2 = 2.0 * mf;
        let aa = mf * (b - mf) * x / ((qam + m2) * (a + m2));
        d = 1.0 + aa * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + aa / c;
        if c.abs() < TINY {
            c = TINY;
        }
        d = 1.0 / d;
        h *= d * c;
        let aa = -(a + mf) * (qab + mf) * x / ((a + m2) * (qap + m2));
        d = 1.0 + aa * d;
        if d.abs() < TINY {
            d = TINY;
        }
        c = 1.0 + aa / c;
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
    h
}

pub(crate) fn reg_beta_i(x: f64, a: f64, b: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    if x >= 1.0 {
        return 1.0;
    }
    let bt = (ln_gamma(a + b) - ln_gamma(a) - ln_gamma(b) + a * x.ln() + b * (1.0 - x).ln()).exp();
    if x < (a + 1.0) / (a + b + 2.0) {
        (bt * betacf(x, a, b) / a).clamp(0.0, 1.0)
    } else {
        (1.0 - bt * betacf(1.0 - x, b, a) / b).clamp(0.0, 1.0)
    }
}

/// CDF phân phối Student's `t(df)`.
pub fn student_t_cdf(t: f64, df: f64) -> f64 {
    let ib = reg_beta_i(df / (df + t * t), 0.5 * df, 0.5);
    if t >= 0.0 { 1.0 - 0.5 * ib } else { 0.5 * ib }
}

/// Phân vị Student's `t(p, df)` (hỗ trợ cả `df = ∞` và `df >= 1e5` qua Cornish-Fisher).
pub fn student_t_quantile(p: f64, df: f64) -> Result<f64, CalcError> {
    if !p.is_finite() || p <= 0.0 || p >= 1.0 || df.is_nan() || df <= 0.0 {
        return Err(CalcError::InvalidParameter("student_t_quantile"));
    }
    if (p - 0.5).abs() < 1e-15 {
        return Ok(0.0);
    }
    if p < 0.5 {
        return Ok(-student_t_quantile(1.0 - p, df)?);
    }
    if df.is_infinite() || df >= 1e5 {
        let z = norm_inv(p)?;
        if df.is_infinite() {
            return Ok(z);
        }
        let z2 = z * z;
        let z3 = z2 * z;
        let z5 = z3 * z2;
        return Ok(z + (z3 + z) / (4.0 * df) + (5.0 * z5 + 16.0 * z3 + 3.0 * z) / (96.0 * df * df));
    }
    let mut lo = 0.0;
    let mut hi = norm_inv(p)?.max(1.0);
    while student_t_cdf(hi, df) < p {
        hi *= 2.0;
        if hi > 1e12 {
            return Err(CalcError::InvalidParameter("student_t_overflow"));
        }
    }
    let log_const = ln_gamma(0.5 * (df + 1.0)) - ln_gamma(0.5 * df) - 0.5 * (df * PI).ln();
    let mut t = 0.5 * (lo + hi);
    for _ in 0..100 {
        let diff = student_t_cdf(t, df) - p;
        if diff.abs() <= 1e-13 {
            break;
        }
        if diff < 0.0 {
            lo = t;
        } else {
            hi = t;
        }
        let pdf = (log_const - 0.5 * (df + 1.0) * (1.0 + (t * t) / df).ln()).exp();
        let next = if pdf > 1e-30 {
            t - diff / pdf
        } else {
            0.5 * (lo + hi)
        };
        t = if next > lo && next < hi {
            next
        } else {
            0.5 * (lo + hi)
        };
        if (hi - lo) <= 1e-12 * t.max(1.0) {
            break;
        }
    }
    Ok(t)
}

/// CDF phân phối Fisher-Snedecor `F(x; d1, d2)`.
pub fn f_cdf(x: f64, d1: f64, d2: f64) -> Result<f64, CalcError> {
    if !x.is_finite() || !d1.is_finite() || !d2.is_finite() || d1 <= 0.0 || d2 <= 0.0 {
        return Err(CalcError::InvalidParameter("f_cdf"));
    }
    if x <= 0.0 {
        return Ok(0.0);
    }
    let num = d1 * x;
    let u = if num.is_finite() {
        num / (num + d2)
    } else {
        1.0 / (1.0 + (d2 / d1) / x)
    };
    Ok(reg_beta_i(u, 0.5 * d1, 0.5 * d2))
}

/// Phân vị phân phối `F(p; d1, d2)`.
pub fn f_quantile(p: f64, d1: f64, d2: f64) -> Result<f64, CalcError> {
    if !p.is_finite()
        || !d1.is_finite()
        || !d2.is_finite()
        || p <= 0.0
        || p >= 1.0
        || d1 <= 0.0
        || d2 <= 0.0
    {
        return Err(CalcError::InvalidParameter("f_quantile"));
    }
    let mut lo = 0.0;
    let mut hi = 1.0;
    while f_cdf(hi, d1, d2)? < p {
        hi *= 2.0;
        if hi > 1e12 {
            return Err(CalcError::InvalidParameter("f_overflow"));
        }
    }
    for _ in 0..100 {
        let mid = 0.5 * (lo + hi);
        let diff = f_cdf(mid, d1, d2)? - p;
        if diff.abs() <= 1e-12 || (hi - lo) <= 1e-12 * mid.max(1.0) {
            return Ok(mid);
        }
        if diff < 0.0 {
            lo = mid;
        } else {
            hi = mid;
        }
    }
    Ok(0.5 * (lo + hi))
}
