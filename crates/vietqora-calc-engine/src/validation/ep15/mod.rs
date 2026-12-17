//! Plugin Nhóm A #01 — `EP15_A3` (`CLSI EP15-A3`: `CALC-009..012`).

mod anova;
mod grubbs;
mod trueness;

pub use anova::{
    AnovaResult, ClaimUnit, PrecisionClaim, PrecisionStatus, PrecisionUvlResult,
    evaluate_precision_uvl, one_way_anova,
};
pub use grubbs::{GrubbsResult, grubbs_two_sided};
pub use trueness::{
    AllowableBiasUnit, TargetScenario, TruenessInput, TruenessResult, TruenessStatus,
    evaluate_trueness,
};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::CalcError;
use crate::validation::registry::{
    ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol, wrap_protocol_output,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep15LevelInput {
    pub level_name: String,
    pub days: Vec<Vec<f64>>,
    pub claim: PrecisionClaim,
    #[serde(default)]
    pub target_value: Option<f64>,
    #[serde(default)]
    pub scenario: Option<TargetScenario>,
    #[serde(default)]
    pub allowable_bias: Option<f64>,
    #[serde(default = "default_bias_unit")]
    pub allowable_bias_unit: AllowableBiasUnit,
}

fn default_bias_unit() -> AllowableBiasUnit {
    AllowableBiasUnit::Absolute
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep15StudyInput {
    #[serde(default = "default_alpha")]
    pub alpha: f64,
    #[serde(default = "default_grubbs_alpha")]
    pub grubbs_alpha: f64,
    #[serde(default)]
    pub n_sample: Option<usize>,
    pub levels: Vec<Ep15LevelInput>,
}

fn default_alpha() -> f64 {
    0.05
}
fn default_grubbs_alpha() -> f64 {
    0.01
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ep15LevelOutput {
    pub level_name: String,
    pub anova: AnovaResult,
    pub uvl: PrecisionUvlResult,
    pub grubbs: GrubbsResult,
    pub trueness: Option<TruenessResult>,
    pub verdict: ProtocolVerdict,
}

/// Plugin `EP15_A3` cho `ProtocolRegistry`.
pub struct Ep15Protocol;

fn evaluate_study(
    input: &Ep15StudyInput,
) -> Result<(Vec<Ep15LevelOutput>, ProtocolVerdict, Vec<String>), CalcError> {
    if input.levels.is_empty() {
        return Err(CalcError::MissingSampleValue);
    }
    let n_sample = input.n_sample.unwrap_or(input.levels.len());
    if n_sample == 0 || n_sample > 20 {
        return Err(CalcError::InvalidParameter("n_sample"));
    }

    let mut outputs = Vec::with_capacity(input.levels.len());
    let mut warnings = Vec::new();
    let mut overall = ProtocolVerdict::Pass;

    for lvl in &input.levels {
        let anova = one_way_anova(&lvl.days)?;
        let uvl = evaluate_precision_uvl(&anova, &lvl.claim, input.alpha, n_sample)?;
        warnings.extend(
            uvl.warnings
                .iter()
                .map(|&w| format!("{}: {w}", lvl.level_name)),
        );

        let flat: Vec<f64> = lvl.days.iter().flatten().copied().collect();
        let grubbs = grubbs_two_sided(&flat, input.grubbs_alpha)?;
        if grubbs.has_outlier {
            warnings.push(format!("{}: GRUBBS_OUTLIER_FLAGGED", lvl.level_name));
        }

        let trueness = match lvl.target_value {
            Some(tv) => {
                let se_xbar = ((anova.n0 * anova.v_b + anova.v_w)
                    / ((anova.k_days as f64) * anova.n0))
                    .sqrt();
                let df_xbar = if anova.v_b > 0.0 {
                    anova.df1 as f64
                } else {
                    anova.df2 as f64
                };
                Some(evaluate_trueness(&TruenessInput {
                    observed_mean: anova.grand_mean,
                    target_value: tv,
                    se_xbar,
                    df_xbar,
                    scenario: lvl
                        .scenario
                        .clone()
                        .unwrap_or(TargetScenario::DeConventional),
                    allowable_bias: lvl.allowable_bias,
                    allowable_bias_unit: lvl.allowable_bias_unit,
                    alpha: input.alpha,
                    n_sample,
                })?)
            }
            None => None,
        };

        let level_verdict = combine_level(
            uvl.repeatability_status,
            uvl.within_lab_status,
            trueness.as_ref().map(|t| t.status),
        );
        if level_verdict == ProtocolVerdict::Fail {
            overall = ProtocolVerdict::Fail;
        } else if level_verdict == ProtocolVerdict::Conditional && overall == ProtocolVerdict::Pass
        {
            overall = ProtocolVerdict::Conditional;
        }

        outputs.push(Ep15LevelOutput {
            level_name: lvl.level_name.clone(),
            anova,
            uvl,
            grubbs,
            trueness,
            verdict: level_verdict,
        });
    }

    Ok((outputs, overall, warnings))
}

fn combine_level(
    r: PrecisionStatus,
    wl: PrecisionStatus,
    trueness: Option<TruenessStatus>,
) -> ProtocolVerdict {
    if r == PrecisionStatus::Fail
        || wl == PrecisionStatus::Fail
        || trueness == Some(TruenessStatus::Fail)
    {
        ProtocolVerdict::Fail
    } else if r == PrecisionStatus::PassUvl
        || wl == PrecisionStatus::PassUvl
        || trueness == Some(TruenessStatus::PassAllowableBias)
    {
        ProtocolVerdict::Conditional
    } else {
        ProtocolVerdict::Pass
    }
}

impl ValidationProtocol for Ep15Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP15_A3",
            version: "1.0",
            group: ProtocolGroup::CoreA,
            name_vi: "Xác nhận Độ chụm & Ước lượng Độ đúng (CLSI EP15-A3)",
            standard_ref: "CLSI EP15-A3 (2014 / R2019)",
            description_vi: "ANOVA 1 chiều, UVL theo Satterthwaite, Grubbs 2 phía và 6 kịch bản độ đúng.",
        }
    }

    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
        let parsed = Ep15StudyInput::deserialize(input).map_err(|_| CalcError::InvalidPayload)?;
        let (levels, verdict, warnings) = evaluate_study(&parsed)?;
        Ok(wrap_protocol_output(
            &self.metadata(),
            verdict,
            warnings,
            json!({ "levels": levels }),
        ))
    }

    fn sample_payload(&self) -> serde_json::Value {
        let offsets = [-0.08, -0.04, 0.0, 0.04, 0.08];
        let day_means = [5.48, 5.52, 5.50, 5.49, 5.51];
        let days: Vec<Vec<f64>> = day_means
            .iter()
            .map(|&m| offsets.iter().map(|&d| m + d).collect())
            .collect();
        json!({
            "alpha": 0.05,
            "grubbs_alpha": 0.01,
            "n_sample": 1,
            "levels": [{
                "level_name": "QC Level 1 (Glucose)",
                "days": days,
                "claim": { "unit": "SD", "repeatability": 0.10, "within_lab": 0.12 },
                "target_value": 5.50,
                "scenario": { "type": "DE_CONVENTIONAL" },
                "allowable_bias": 0.10,
                "allowable_bias_unit": "ABSOLUTE"
            }]
        })
    }
}
