//! `CALC-012` — Đánh giá Độ đúng 6 Kịch bản (`A1..DE`) theo `CLSI EP15-A3` mục 3.3.

use serde::{Deserialize, Serialize};

use crate::validation::stats::{norm_inv, student_t_quantile};
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum AllowableBiasUnit {
    Absolute,
    Percent,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TruenessStatus {
    Pass,
    PassAllowableBias,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "SCREAMING_SNAKE_CASE")]
pub enum TargetScenario {
    A1ExpandedK {
        expanded_u: f64,
        k_cov: f64,
    },
    A2ExpandedCoverage {
        expanded_u: f64,
        coverage_pct: f64,
    },
    A3IntervalCoverage {
        lower: f64,
        upper: f64,
        coverage_pct: f64,
    },
    A4StandardU {
        standard_u: f64,
    },
    BcPeerGroup {
        peer_sd: f64,
        n_labs: usize,
    },
    DeConventional,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TruenessInput {
    pub observed_mean: f64,
    pub target_value: f64,
    pub se_xbar: f64,
    pub df_xbar: f64,
    pub scenario: TargetScenario,
    #[serde(default)]
    pub allowable_bias: Option<f64>,
    #[serde(default = "default_bias_unit")]
    pub allowable_bias_unit: AllowableBiasUnit,
    #[serde(default = "default_alpha")]
    pub alpha: f64,
    #[serde(default = "default_n_sample")]
    pub n_sample: usize,
}

fn default_bias_unit() -> AllowableBiasUnit {
    AllowableBiasUnit::Absolute
}
fn default_alpha() -> f64 {
    0.05
}
fn default_n_sample() -> usize {
    1
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TruenessResult {
    pub bias_abs: f64,
    pub bias_pct: Option<f64>,
    pub se_xbar: f64,
    pub se_rm: f64,
    pub se_c: f64,
    pub df_c: Option<f64>,
    pub m_factor: f64,
    pub vi_lower: f64,
    pub vi_upper: f64,
    pub status: TruenessStatus,
}

fn resolve_se_rm(scenario: &TargetScenario) -> Result<(f64, Option<f64>), CalcError> {
    match *scenario {
        TargetScenario::A1ExpandedK { expanded_u, k_cov } => {
            ensure_finite(&[expanded_u, k_cov])?;
            if expanded_u < 0.0 {
                return Err(CalcError::InvalidUncertainty);
            }
            if k_cov <= 0.0 {
                return Err(CalcError::InvalidParameter("k_cov"));
            }
            Ok((expanded_u / k_cov, None))
        }
        TargetScenario::A2ExpandedCoverage {
            expanded_u,
            coverage_pct,
        } => {
            ensure_finite(&[expanded_u, coverage_pct])?;
            if expanded_u < 0.0 {
                return Err(CalcError::InvalidUncertainty);
            }
            if !(0.0..100.0).contains(&coverage_pct) || coverage_pct == 0.0 {
                return Err(CalcError::InvalidParameter("coverage_pct"));
            }
            let z = norm_inv(0.5 + coverage_pct / 200.0)?;
            Ok((expanded_u / z, None))
        }
        TargetScenario::A3IntervalCoverage {
            lower,
            upper,
            coverage_pct,
        } => {
            ensure_finite(&[lower, upper, coverage_pct])?;
            if upper < lower {
                return Err(CalcError::InvalidInterval);
            }
            if !(0.0..100.0).contains(&coverage_pct) || coverage_pct == 0.0 {
                return Err(CalcError::InvalidParameter("coverage_pct"));
            }
            let z = norm_inv(0.5 + coverage_pct / 200.0)?;
            Ok(((upper - lower) / (2.0 * z), None))
        }
        TargetScenario::A4StandardU { standard_u } => {
            ensure_finite(&[standard_u])?;
            if standard_u < 0.0 {
                return Err(CalcError::InvalidUncertainty);
            }
            Ok((standard_u, None))
        }
        TargetScenario::BcPeerGroup { peer_sd, n_labs } => {
            ensure_finite(&[peer_sd])?;
            if peer_sd < 0.0 {
                return Err(CalcError::InvalidUncertainty);
            }
            if n_labs < 2 {
                return Err(CalcError::InvalidParameter("n_labs"));
            }
            Ok((peer_sd / (n_labs as f64).sqrt(), Some((n_labs - 1) as f64)))
        }
        TargetScenario::DeConventional => Ok((0.0, None)),
    }
}

/// `CALC-012`: Đánh giá độ đúng & Khoảng xác nhận `VI = TV ± m · SE_c`.
pub fn evaluate_trueness(input: &TruenessInput) -> Result<TruenessResult, CalcError> {
    ensure_finite(&[
        input.observed_mean,
        input.target_value,
        input.se_xbar,
        input.df_xbar,
        input.alpha,
    ])?;
    if input.se_xbar < 0.0 {
        return Err(CalcError::InvalidUncertainty);
    }
    if input.df_xbar < 1.0 {
        return Err(CalcError::InvalidParameter("df_xbar"));
    }
    if !(0.001..0.5).contains(&input.alpha) {
        return Err(CalcError::InvalidParameter("alpha"));
    }
    if input.n_sample == 0 {
        return Err(CalcError::InvalidParameter("n_sample"));
    }
    if let Some(limit) = input.allowable_bias {
        ensure_finite(&[limit])?;
        if limit < 0.0 {
            return Err(CalcError::InvalidParameter("allowable_bias"));
        }
        if input.allowable_bias_unit == AllowableBiasUnit::Percent && input.target_value == 0.0 {
            return Err(CalcError::InvalidParameter("target_value"));
        }
    }

    let (se_rm, df_rm) = resolve_se_rm(&input.scenario)?;
    ensure_finite(&[se_rm])?;
    let se_c = input.se_xbar.hypot(se_rm);

    let df_c: Option<f64> = if se_rm == 0.0 {
        Some(input.df_xbar)
    } else if input.se_xbar == 0.0 {
        df_rm
    } else {
        let scale = input.se_xbar.max(se_rm);
        let rx = input.se_xbar / scale;
        let rrm = se_rm / scale;
        let vx = rx * rx;
        let vrm = rrm * rrm;
        let num = (vx + vrm).powi(2);
        let term_x = (vx * vx) / input.df_xbar;
        let term_rm = match df_rm {
            Some(df) if df >= 1.0 => (vrm * vrm) / df,
            _ => 0.0,
        };
        let den = term_x + term_rm;
        if den > 0.0 {
            let ratio = num / den;
            if ratio.is_finite() {
                Some(ratio.max(1.0))
            } else {
                None
            }
        } else {
            None
        }
    };

    let p = 1.0 - input.alpha / (2.0 * (input.n_sample as f64));
    let m_factor = student_t_quantile(p, df_c.unwrap_or(f64::INFINITY))?;
    let half = m_factor * se_c;
    let vi_lower = input.target_value - half;
    let vi_upper = input.target_value + half;

    let bias_abs = input.observed_mean - input.target_value;
    let bias_pct = if input.target_value.abs() > 0.0 {
        Some((bias_abs / input.target_value.abs()) * 100.0)
    } else {
        None
    };
    ensure_finite(&[se_c, m_factor, half, vi_lower, vi_upper, bias_abs])?;
    if let Some(bp) = bias_pct {
        ensure_finite(&[bp])?;
    }

    let within_vi = input.observed_mean >= vi_lower && input.observed_mean <= vi_upper;
    let status = if within_vi {
        TruenessStatus::Pass
    } else if let Some(limit) = input.allowable_bias {
        let ok = match input.allowable_bias_unit {
            AllowableBiasUnit::Absolute => bias_abs.abs() <= limit,
            AllowableBiasUnit::Percent => bias_pct.is_some_and(|bp| bp.abs() <= limit),
        };
        if ok {
            TruenessStatus::PassAllowableBias
        } else {
            TruenessStatus::Fail
        }
    } else {
        TruenessStatus::Fail
    };

    Ok(TruenessResult {
        bias_abs,
        bias_pct,
        se_xbar: input.se_xbar,
        se_rm,
        se_c,
        df_c,
        m_factor,
        vi_lower,
        vi_upper,
        status,
    })
}
