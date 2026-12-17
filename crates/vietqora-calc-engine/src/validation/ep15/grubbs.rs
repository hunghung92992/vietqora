//! `CALC-011` — Kiểm định ngoại lai `Grubbs` 2 phía theo `CLSI EP15-A3`.

use serde::{Deserialize, Serialize};

use crate::validation::stats::{mean_and_sample_sd, student_t_quantile};
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GrubbsResult {
    pub n: usize,
    pub alpha_g: f64,
    pub g_stat: f64,
    pub g_crit: f64,
    pub has_outlier: bool,
    pub outlier_indices: Vec<usize>,
}

/// `CALC-011`: Kiểm định ngoại lai Grubbs 2 phía (chỉ cảnh báo, không tự xóa dữ liệu gốc).
pub fn grubbs_two_sided(values: &[f64], alpha_g: f64) -> Result<GrubbsResult, CalcError> {
    let n = values.len();
    if n < 3 {
        return Err(CalcError::InsufficientGrubbsSamples);
    }
    ensure_finite(values)?;
    ensure_finite(&[alpha_g])?;
    if !(1e-6..0.5).contains(&alpha_g) {
        return Err(CalcError::InvalidParameter("alpha_g"));
    }

    let nf = n as f64;
    let t_prob = 1.0 - alpha_g / (2.0 * nf);
    let t = student_t_quantile(t_prob, nf - 2.0)?;
    let t2 = t * t;
    let g_crit = ((nf - 1.0) / nf.sqrt()) * (t2 / (nf - 2.0 + t2)).sqrt();

    let (mean, sd) = mean_and_sample_sd(values)?;
    if sd == 0.0 {
        return Ok(GrubbsResult {
            n,
            alpha_g,
            g_stat: 0.0,
            g_crit,
            has_outlier: false,
            outlier_indices: vec![],
        });
    }

    let mut max_dev = 0.0_f64;
    for &v in values {
        max_dev = max_dev.max((v - mean).abs());
    }
    let g_stat = max_dev / sd;

    let outlier_indices: Vec<usize> = values
        .iter()
        .enumerate()
        .filter_map(|(idx, &v)| {
            if (v - mean).abs() / sd > g_crit {
                Some(idx)
            } else {
                None
            }
        })
        .collect();

    Ok(GrubbsResult {
        n,
        alpha_g,
        g_stat,
        g_crit,
        has_outlier: !outlier_indices.is_empty(),
        outlier_indices,
    })
}
