//! CALC-032 — deterministic CAPA Pareto by 5M cause.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::CalcError;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum CapaCause5M {
    Man,
    Machine,
    Material,
    Method,
    Environment,
    Other,
}

impl CapaCause5M {
    const ALL: [Self; 6] = [
        Self::Man,
        Self::Machine,
        Self::Material,
        Self::Method,
        Self::Environment,
        Self::Other,
    ];

    const fn order(self) -> u8 {
        match self {
            Self::Man => 0,
            Self::Machine => 1,
            Self::Material => 2,
            Self::Method => 3,
            Self::Environment => 4,
            Self::Other => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CapaParetoRow {
    pub cause: CapaCause5M,
    pub count: u32,
    pub pct: f64,
    pub cumulative_pct: f64,
}

pub fn compute_capa_pareto_5m(causes: &[CapaCause5M]) -> Result<Vec<CapaParetoRow>, CalcError> {
    if causes.is_empty() {
        return Ok(Vec::new());
    }
    let mut rows: Vec<(CapaCause5M, u32)> = CapaCause5M::ALL
        .into_iter()
        .map(|cause| {
            (
                cause,
                causes.iter().filter(|item| **item == cause).count() as u32,
            )
        })
        .collect();
    rows.sort_by(|(cause_a, count_a), (cause_b, count_b)| {
        count_b
            .cmp(count_a)
            .then_with(|| cause_a.order().cmp(&cause_b.order()))
    });
    let total = causes.len() as f64;
    let mut cumulative_pct = 0.0;
    let mut output = Vec::with_capacity(rows.len());
    for (index, (cause, count)) in rows.into_iter().enumerate() {
        let pct = f64::from(count) / total * 100.0;
        cumulative_pct = (cumulative_pct + pct).min(100.0);
        if index == 5 {
            cumulative_pct = 100.0;
        }
        output.push(CapaParetoRow {
            cause,
            count,
            pct,
            cumulative_pct,
        });
    }
    Ok(output)
}
