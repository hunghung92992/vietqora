//! `CALC-019` — Đánh giá Xét nghiệm Định tính Nhị phân, `Wilson Score 95% CI` & `Cohen's Kappa`
//! (`EP12_ED3`: `CLSI EP12-Ed3`).

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::validation::registry::{
    ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol, wrap_protocol_output,
};
use crate::validation::stats::{norm_inv, wilson_ci_pct};
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ReferenceType {
    ClinicalReference,
    ComparativeMethod,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep12Input {
    pub reference_type: ReferenceType,
    pub a: u64,
    pub b: u64,
    pub c: u64,
    pub d: u64,
    #[serde(default)]
    pub equivocal_count: u64,
    #[serde(default = "default_alpha")]
    pub alpha: f64,
    #[serde(default)]
    pub prevalence: Option<f64>,
    #[serde(default)]
    pub min_pos_pct: Option<f64>,
    #[serde(default)]
    pub min_neg_pct: Option<f64>,
}

fn default_alpha() -> f64 {
    0.05
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ep12Result {
    pub reference_type: ReferenceType,
    pub pos_label: &'static str,
    pub neg_label: &'static str,
    pub overall_label: &'static str,
    pub n_evaluated: u64,
    pub equivocal_count: u64,
    pub pos_pct: f64,
    pub pos_ci_pct: (f64, f64),
    pub neg_pct: f64,
    pub neg_ci_pct: (f64, f64),
    pub overall_pct: f64,
    pub overall_ci_pct: (f64, f64),
    pub kappa: Option<f64>,
    pub lr_pos: Option<f64>,
    pub lr_neg: Option<f64>,
    pub ppv_pct: Option<f64>,
    pub npv_pct: Option<f64>,
    pub verdict: ProtocolVerdict,
    pub warnings: Vec<&'static str>,
}

/// `CALC-019`: Đánh giá bảng 2×2 `(a, b, c, d)` kèm Wilson Score CI và Cohen's Kappa.
pub fn evaluate_binary_performance(input: &Ep12Input) -> Result<Ep12Result, CalcError> {
    ensure_finite(&[input.alpha])?;
    if !(0.001..0.5).contains(&input.alpha) {
        return Err(CalcError::InvalidParameter("alpha"));
    }
    if let Some(prev) = input.prevalence {
        ensure_finite(&[prev])?;
        if !(0.0..1.0).contains(&prev) || prev == 0.0 {
            return Err(CalcError::InvalidParameter("prevalence"));
        }
    }
    if let Some(m) = input.min_pos_pct {
        ensure_finite(&[m])?;
        if !(0.0..=100.0).contains(&m) {
            return Err(CalcError::InvalidParameter("min_pos_pct"));
        }
    }
    if let Some(m) = input.min_neg_pct {
        ensure_finite(&[m])?;
        if !(0.0..=100.0).contains(&m) {
            return Err(CalcError::InvalidParameter("min_neg_pct"));
        }
    }

    let pos_den = input
        .a
        .checked_add(input.c)
        .ok_or(CalcError::InvalidParameter("a_plus_c"))?;
    let neg_den = input
        .b
        .checked_add(input.d)
        .ok_or(CalcError::InvalidParameter("b_plus_d"))?;
    if pos_den == 0 || neg_den == 0 {
        return Err(CalcError::ZeroClassDenominator);
    }
    let n_total = pos_den
        .checked_add(neg_den)
        .ok_or(CalcError::InvalidParameter("n_total"))?;
    let concordant = input
        .a
        .checked_add(input.d)
        .ok_or(CalcError::InvalidParameter("a_plus_d"))?;
    let pred_pos = input
        .a
        .checked_add(input.b)
        .ok_or(CalcError::InvalidParameter("a_plus_b"))?;
    let pred_neg = input
        .c
        .checked_add(input.d)
        .ok_or(CalcError::InvalidParameter("c_plus_d"))?;

    let z = if (input.alpha - 0.05).abs() < 1e-12 {
        1.96
    } else {
        norm_inv(1.0 - input.alpha / 2.0)?
    };

    let p_pos = (input.a as f64) / (pos_den as f64);
    let p_neg = (input.d as f64) / (neg_den as f64);
    let p_o = (concordant as f64) / (n_total as f64);

    let pos_ci_pct = wilson_ci_pct(input.a, pos_den, z)?;
    let neg_ci_pct = wilson_ci_pct(input.d, neg_den, z)?;
    let overall_ci_pct = wilson_ci_pct(concordant, n_total, z)?;

    let nf = n_total as f64;
    let p_e =
        ((pred_pos as f64) * (pos_den as f64) + (pred_neg as f64) * (neg_den as f64)) / (nf * nf);
    let mut warnings = Vec::new();
    let kappa = if (1.0 - p_e).abs() <= 1e-15 {
        warnings.push("UNDEFINED_KAPPA_ZERO_VARIANCE");
        None
    } else {
        Some((p_o - p_e) / (1.0 - p_e))
    };

    let (pos_label, neg_label, overall_label) = match input.reference_type {
        ReferenceType::ClinicalReference => ("Sensitivity", "Specificity", "Overall Accuracy"),
        ReferenceType::ComparativeMethod => ("PPA", "NPA", "OPA"),
    };

    let (lr_pos, lr_neg, ppv_pct, npv_pct) = match input.reference_type {
        ReferenceType::ClinicalReference => {
            let lrp = if (1.0 - p_neg) > 0.0 {
                Some(p_pos / (1.0 - p_neg))
            } else {
                None
            };
            let lrn = if p_neg > 0.0 {
                Some((1.0 - p_pos) / p_neg)
            } else {
                None
            };
            let (ppv, npv) = match input.prevalence {
                Some(prev) => {
                    let tp = p_pos * prev;
                    let fp = (1.0 - p_neg) * (1.0 - prev);
                    let tn = p_neg * (1.0 - prev);
                    let fn_ = (1.0 - p_pos) * prev;
                    (
                        (tp + fp > 0.0).then(|| (tp / (tp + fp)) * 100.0),
                        (tn + fn_ > 0.0).then(|| (tn / (tn + fn_)) * 100.0),
                    )
                }
                None => (None, None),
            };
            (lrp, lrn, ppv, npv)
        }
        ReferenceType::ComparativeMethod => (None, None, None, None),
    };

    if input.equivocal_count > 0 {
        warnings.push("EQUIVOCAL_SAMPLES_REPORTED_SEPARATELY");
    }

    let pos_ok = input.min_pos_pct.is_none_or(|m| p_pos * 100.0 >= m);
    let neg_ok = input.min_neg_pct.is_none_or(|m| p_neg * 100.0 >= m);
    let ci_ok = input.min_pos_pct.is_none_or(|m| pos_ci_pct.0 >= m)
        && input.min_neg_pct.is_none_or(|m| neg_ci_pct.0 >= m);

    let verdict = if input.min_pos_pct.is_none() && input.min_neg_pct.is_none() {
        ProtocolVerdict::Conditional
    } else if !pos_ok || !neg_ok {
        ProtocolVerdict::Fail
    } else if ci_ok {
        ProtocolVerdict::Pass
    } else {
        ProtocolVerdict::Conditional
    };

    Ok(Ep12Result {
        reference_type: input.reference_type,
        pos_label,
        neg_label,
        overall_label,
        n_evaluated: n_total,
        equivocal_count: input.equivocal_count,
        pos_pct: p_pos * 100.0,
        pos_ci_pct,
        neg_pct: p_neg * 100.0,
        neg_ci_pct,
        overall_pct: p_o * 100.0,
        overall_ci_pct,
        kappa,
        lr_pos,
        lr_neg,
        ppv_pct,
        npv_pct,
        verdict,
        warnings,
    })
}

/// Plugin Nhóm A #06 — `EP12_ED3`.
pub struct Ep12Protocol;

impl ValidationProtocol for Ep12Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP12_ED3",
            version: "1.0",
            group: ProtocolGroup::CoreA,
            name_vi: "Đánh giá Xét nghiệm Định tính Nhị phân (CLSI EP12-Ed3)",
            standard_ref: "CLSI EP12-Ed3 (2023)",
            description_vi: "Bảng 2×2 Sens/Spec hoặc PPA/NPA/OPA kèm Wilson 95% CI, Kappa, LR và PPV/NPV.",
        }
    }

    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
        let parsed = Ep12Input::deserialize(input).map_err(|_| CalcError::InvalidPayload)?;
        let res = evaluate_binary_performance(&parsed)?;
        let metrics = serde_json::to_value(&res).map_err(|_| CalcError::InvalidPayload)?;
        let warnings = res.warnings.iter().map(|&s| s.to_owned()).collect();
        Ok(wrap_protocol_output(
            &self.metadata(),
            res.verdict,
            warnings,
            metrics,
        ))
    }

    fn sample_payload(&self) -> serde_json::Value {
        json!({
            "reference_type": "COMPARATIVE_METHOD",
            "a": 48,
            "b": 2,
            "c": 2,
            "d": 48,
            "equivocal_count": 0,
            "alpha": 0.05,
            "min_pos_pct": 85.0,
            "min_neg_pct": 85.0
        })
    }
}
