//! `CALC-018` — Đánh giá Giới hạn Định lượng `LoQ` theo Sai số Toàn phần & `CV%` (`CLSI EP17-A2`).

use serde::{Deserialize, Serialize};

use crate::validation::registry::ProtocolVerdict;
use crate::validation::stats::mean_and_sample_sd;
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum LoqModel {
    Westgard2Sd,
    Rms,
    CvOnly,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoqLevel {
    #[serde(default)]
    pub target_value: Option<f64>,
    pub values: Vec<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LoqLevelEval {
    pub target_value: Option<f64>,
    pub n: usize,
    pub mean: f64,
    pub sd: f64,
    pub cv_pct: Option<f64>,
    pub bias_abs: Option<f64>,
    pub bias_pct: Option<f64>,
    pub te_westgard: Option<f64>,
    pub te_westgard_pct: Option<f64>,
    pub te_rms: Option<f64>,
    pub te_rms_pct: Option<f64>,
    pub pass: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct LoqResult {
    pub model: LoqModel,
    pub goal_pct: f64,
    pub level_evaluations: Vec<LoqLevelEval>,
    pub verified_loq: Option<f64>,
    pub verdict: ProtocolVerdict,
    pub warnings: Vec<&'static str>,
}

/// `CALC-018`: Đánh giá `LoQ` theo `Westgard 2SD`, `RMS` hoặc `CV%`, bảo toàn `LoQ >= LoD`.
pub fn evaluate_loq(
    levels: &[LoqLevel],
    model: LoqModel,
    goal_pct: f64,
    lod_value: Option<f64>,
) -> Result<LoqResult, CalcError> {
    if levels.is_empty() {
        return Err(CalcError::MissingSampleValue);
    }
    ensure_finite(&[goal_pct])?;
    if goal_pct <= 0.0 {
        return Err(CalcError::InvalidParameter("goal_pct"));
    }
    if let Some(lod) = lod_value {
        ensure_finite(&[lod])?;
    }

    let mut evaluations = Vec::with_capacity(levels.len());

    for lvl in levels {
        ensure_finite(&lvl.values)?;
        if lvl.values.len() < 2 {
            return Err(CalcError::InvalidParameter("loq_level_replicates"));
        }
        let (mean, sd) = mean_and_sample_sd(&lvl.values)?;
        let cv_pct = if mean.abs() > 0.0 {
            let cv = (sd / mean.abs()) * 100.0;
            ensure_finite(&[cv])?;
            Some(cv)
        } else {
            None
        };

        let (bias_abs, bias_pct, te_w, te_w_pct, te_rms, te_rms_pct) = match lvl.target_value {
            Some(tv) => {
                ensure_finite(&[tv])?;
                if tv <= 0.0 {
                    return Err(CalcError::InvalidParameter("target_value"));
                }
                let bias = mean - tv;
                let bias_p = (bias / tv) * 100.0;
                let tw = bias.abs() + 2.0 * sd;
                let tw_p = (tw / tv) * 100.0;
                let tr = bias.hypot(sd);
                let tr_p = (tr / tv) * 100.0;
                ensure_finite(&[bias, bias_p, tw, tw_p, tr, tr_p])?;
                (
                    Some(bias),
                    Some(bias_p),
                    Some(tw),
                    Some(tw_p),
                    Some(tr),
                    Some(tr_p),
                )
            }
            None => {
                if !matches!(model, LoqModel::CvOnly) {
                    return Err(CalcError::MissingTargetValue);
                }
                (None, None, None, None, None, None)
            }
        };

        let level_conc = lvl.target_value.unwrap_or(mean);
        let pass = level_conc > 0.0
            && match model {
                LoqModel::Westgard2Sd => te_w_pct.is_some_and(|p| p <= goal_pct),
                LoqModel::Rms => te_rms_pct.is_some_and(|p| p <= goal_pct),
                LoqModel::CvOnly => cv_pct.is_some_and(|c| c <= goal_pct),
            };

        evaluations.push(LoqLevelEval {
            target_value: lvl.target_value,
            n: lvl.values.len(),
            mean,
            sd,
            cv_pct,
            bias_abs,
            bias_pct,
            te_westgard: te_w,
            te_westgard_pct: te_w_pct,
            te_rms,
            te_rms_pct,
            pass,
        });
    }

    // Chọn mức thấp nhất mà từ đó trở lên mọi mức đã kiểm tra đều đạt (CLSI EP17-A2 §6.3)
    let mut ordered: Vec<(f64, bool)> = evaluations
        .iter()
        .map(|e| (e.target_value.unwrap_or(e.mean), e.pass))
        .collect();
    ordered.sort_by(|a, b| a.0.total_cmp(&b.0));

    let mut warnings = Vec::new();
    let mut tail_passing: Option<f64> = None;
    let mut seen_fail_above = false;
    for &(conc, pass) in ordered.iter().rev() {
        if pass && !seen_fail_above {
            tail_passing = Some(conc);
        } else if !pass {
            seen_fail_above = true;
        } else if pass && seen_fail_above {
            warnings.push("NON_MONOTONIC_LOQ_PROFILE");
        }
    }

    let verified_loq = match (tail_passing, lod_value) {
        (Some(loq), Some(lod)) if loq < lod => {
            warnings.push("LOQ_RAISED_TO_LOD");
            Some(lod)
        }
        (other, _) => other,
    };

    Ok(LoqResult {
        model,
        goal_pct,
        level_evaluations: evaluations,
        verified_loq,
        verdict: if verified_loq.is_some() {
            ProtocolVerdict::Pass
        } else {
            ProtocolVerdict::Fail
        },
        warnings,
    })
}
