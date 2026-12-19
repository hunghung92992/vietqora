//! CALC-034 — SUPER_ADMIN-only multi-lab benchmark.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::{CalcError, ensure_finite};

use super::types::LabBenchmarkInput;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RankedLabBenchmark {
    pub lab_code: String,
    pub pillar_scores: [f64; 6],
    pub composite_score: f64,
    pub rank: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MultiLabBenchmarkResult {
    pub labs: Vec<RankedLabBenchmark>,
    pub median_score: f64,
    pub p25_score: f64,
    pub p75_score: f64,
}

pub fn rank_multi_lab_benchmark(
    is_super_admin: bool,
    labs: &[LabBenchmarkInput],
) -> Result<MultiLabBenchmarkResult, CalcError> {
    if !is_super_admin {
        return Err(CalcError::InvalidParameter(
            "multi_lab_benchmark_requires_super_admin",
        ));
    }
    if labs.is_empty() {
        return Err(CalcError::InvalidParameter("multi_lab_benchmark_labs"));
    }
    let mut ranked = Vec::with_capacity(labs.len());
    for lab in labs {
        if lab.lab_code.trim().is_empty() {
            return Err(CalcError::InvalidParameter("lab_code"));
        }
        ensure_finite(&lab.pillar_scores)?;
        if lab
            .pillar_scores
            .iter()
            .any(|score| !(0.0..=100.0).contains(score))
        {
            return Err(CalcError::InvalidParameter("pillar_score"));
        }
        let composite_score = lab.pillar_scores.iter().sum::<f64>() / 6.0;
        ranked.push(RankedLabBenchmark {
            lab_code: lab.lab_code.clone(),
            pillar_scores: lab.pillar_scores,
            composite_score,
            rank: 0,
        });
    }
    ranked.sort_by(|a, b| {
        b.composite_score
            .total_cmp(&a.composite_score)
            .then_with(|| a.lab_code.cmp(&b.lab_code))
    });
    for (index, lab) in ranked.iter_mut().enumerate() {
        lab.rank = index + 1;
    }
    let mut scores: Vec<f64> = ranked.iter().map(|lab| lab.composite_score).collect();
    scores.sort_by(f64::total_cmp);
    Ok(MultiLabBenchmarkResult {
        median_score: percentile(&scores, 0.50),
        p25_score: percentile(&scores, 0.25),
        p75_score: percentile(&scores, 0.75),
        labs: ranked,
    })
}

fn percentile(sorted: &[f64], probability: f64) -> f64 {
    let position = (sorted.len() - 1) as f64 * probability;
    let lower = position.floor() as usize;
    let upper = position.ceil() as usize;
    if lower == upper {
        sorted[lower]
    } else {
        sorted[lower] + (sorted[upper] - sorted[lower]) * (position - lower as f64)
    }
}
