//! Shared BI input value objects.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

/// One EQA round before void rounds are removed from the denominator.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct EqaRoundInput {
    pub passed: bool,
    pub is_void: bool,
}

/// A laboratory's six already-normalized (0..=100) pillar scores.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LabBenchmarkInput {
    pub lab_code: String,
    pub pillar_scores: [f64; 6],
}
