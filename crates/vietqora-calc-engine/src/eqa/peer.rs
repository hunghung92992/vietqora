//! Peer-group validation and two-tier selection.

use super::metrics::{EqaVerdict, QuantMetrics, quant_metrics};
use crate::CalcError;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AssessmentType {
    Quant,
    SemiQuant,
    Qual,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PeerTier {
    AllMethods,
    SameInstrument,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EqaAssessmentInput {
    pub assessment_type: AssessmentType,
    pub sample_code: String,
    pub lab_value: Option<f64>,
    pub peer_mean: Option<f64>,
    pub peer_sd: Option<f64>,
    pub assigned_value: Option<f64>,
    pub u_lab: Option<f64>,
    pub u_ref: Option<f64>,
    pub peer_qualitative: Option<String>,
    pub lab_qualitative: Option<String>,
    pub semi_quant_lab: Option<i32>,
    pub semi_quant_peer: Option<i32>,
    pub peer_tier: PeerTier,
}

#[derive(Debug, Clone, PartialEq)]
pub struct EqaAssessment {
    pub sample_code: String,
    pub peer_tier: PeerTier,
    pub metrics: Option<QuantMetrics>,
    pub verdict: EqaVerdict,
    pub flags: Vec<&'static str>,
    pub is_assessable: bool,
}

fn require_sample(sample_code: &str) -> Result<(), CalcError> {
    if sample_code.trim().is_empty() {
        Err(CalcError::MissingSampleValue)
    } else {
        Ok(())
    }
}

/// Assesses QUANT, SEMI_QUANT and QUAL without silently changing peer tier.
pub fn assess(input: &EqaAssessmentInput) -> Result<EqaAssessment, CalcError> {
    require_sample(&input.sample_code)?;
    match input.assessment_type {
        AssessmentType::Quant => assess_quant(input),
        AssessmentType::SemiQuant => assess_semi_quant(input),
        AssessmentType::Qual => assess_qual(input),
    }
}

fn assess_quant(input: &EqaAssessmentInput) -> Result<EqaAssessment, CalcError> {
    let lab = input.lab_value.ok_or(CalcError::MissingSampleValue)?;
    let mean = input.peer_mean.ok_or(CalcError::MissingPeerGroup)?;
    let sd = input.peer_sd.ok_or(CalcError::MissingPeerGroup)?;
    let metrics = quant_metrics(
        lab,
        mean,
        sd,
        input.assigned_value,
        input.u_lab,
        input.u_ref,
    )?;
    let verdict = metrics.en_verdict.map_or(metrics.verdict, |en| {
        if matches!(en, EqaVerdict::Fail) {
            EqaVerdict::Fail
        } else {
            metrics.verdict
        }
    });
    Ok(EqaAssessment {
        sample_code: input.sample_code.clone(),
        peer_tier: input.peer_tier,
        metrics: Some(metrics),
        verdict,
        flags: Vec::new(),
        is_assessable: true,
    })
}

fn assess_semi_quant(input: &EqaAssessmentInput) -> Result<EqaAssessment, CalcError> {
    let lab = input.semi_quant_lab.ok_or(CalcError::MissingSampleValue)?;
    let peer = input.semi_quant_peer.ok_or(CalcError::MissingPeerGroup)?;
    let delta = (lab - peer).abs();
    Ok(EqaAssessment {
        sample_code: input.sample_code.clone(),
        peer_tier: input.peer_tier,
        metrics: None,
        verdict: if delta == 0 {
            EqaVerdict::Pass
        } else {
            EqaVerdict::Warning
        },
        flags: vec!["SEMI_QUANT_ORDINAL", "NO_CONTINUOUS_BIAS"],
        is_assessable: true,
    })
}

fn assess_qual(input: &EqaAssessmentInput) -> Result<EqaAssessment, CalcError> {
    let lab = input
        .lab_qualitative
        .as_deref()
        .ok_or(CalcError::MissingSampleValue)?;
    let peer = input
        .peer_qualitative
        .as_deref()
        .ok_or(CalcError::MissingPeerGroup)?;
    let matches = canonicalize(lab) == canonicalize(peer);
    Ok(EqaAssessment {
        sample_code: input.sample_code.clone(),
        peer_tier: input.peer_tier,
        metrics: None,
        verdict: if matches {
            EqaVerdict::Pass
        } else {
            EqaVerdict::Fail
        },
        flags: vec!["QUAL_EXACT_CANONICALIZED"],
        is_assessable: true,
    })
}

fn canonicalize(value: &str) -> String {
    value.trim().to_ascii_uppercase()
}
