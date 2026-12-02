//! CALC-025 — Tabular CUSUM (`k = 0.5`, `h = 2.7`) trên chuỗi Z đã chuẩn hóa.
//!
//! `S⁺ᵢ = max(0, S⁺ᵢ₋₁ + Zᵢ − k)`, `S⁻ᵢ = max(0, S⁻ᵢ₋₁ − Zᵢ − k)`;
//! tín hiệu khi `S > h` (bất đẳng thức nghiêm ngặt).

use serde::Serialize;

use crate::{CalcError, ensure_finite};

pub const DEFAULT_K: f64 = 0.5;
pub const DEFAULT_H: f64 = 2.7;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct CusumPoint {
    pub z: f64,
    pub s_pos: f64,
    pub s_neg: f64,
    /// `CUSUM_POS_SHIFT`
    pub pos_shift: bool,
    /// `CUSUM_NEG_SHIFT`
    pub neg_shift: bool,
}

pub fn tabular_cusum(z: &[f64], k: f64, h: f64) -> Result<Vec<CusumPoint>, CalcError> {
    ensure_finite(&[k, h])?;
    if k < 0.0 {
        return Err(CalcError::InvalidParameter("k"));
    }
    if h <= 0.0 {
        return Err(CalcError::InvalidParameter("h"));
    }
    ensure_finite(z)?;
    let (mut sp, mut sn) = (0.0_f64, 0.0_f64);
    Ok(z.iter()
        .map(|&zi| {
            sp = (sp + zi - k).max(0.0);
            sn = (sn - zi - k).max(0.0);
            CusumPoint {
                z: zi,
                s_pos: sp,
                s_neg: sn,
                pos_shift: sp > h,
                neg_shift: sn > h,
            }
        })
        .collect())
}
