//! `CALC-022` — Đánh giá Thay đổi Lô Thuốc thử & Độ Trôi Tích lũy Đa lô (`EP26_ED2`: `CLSI EP26-Ed2`).

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::validation::registry::{
    ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol, wrap_protocol_output,
};
use crate::validation::stats::mean_and_sample_sd;
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Ep26Mode {
    Absolute,
    Percent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep26Input {
    pub x_current: Vec<f64>,
    pub y_candidate: Vec<f64>,
    pub cd: f64,
    pub rl: f64,
    pub mode: Ep26Mode,
    #[serde(default)]
    pub prior_lot_drifts: Vec<f64>,
    #[serde(default)]
    pub designed_n: Option<usize>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Ep26Result {
    pub n: usize,
    pub mode: Ep26Mode,
    pub diffs: Vec<f64>,
    pub mean_diff: f64,
    pub sd_diff: f64,
    pub cd: f64,
    pub rl: f64,
    pub lot_accepted: bool,
    pub within_cd_rate_pct: f64,
    pub cumulative_drift: f64,
    pub cumulative_drift_alert: bool,
    pub verdict: ProtocolVerdict,
    pub warnings: Vec<&'static str>,
}

/// `CALC-022`: Đánh giá lô thuốc thử mới so với `RL`/`CD` và cộng dồn độ trôi tích lũy.
pub fn evaluate_lot_change(input: &Ep26Input) -> Result<Ep26Result, CalcError> {
    if input.x_current.len() != input.y_candidate.len() {
        return Err(CalcError::PairLengthMismatch);
    }
    if input.x_current.len() < 3 {
        return Err(CalcError::InsufficientPairs);
    }
    ensure_finite(&input.x_current)?;
    ensure_finite(&input.y_candidate)?;
    ensure_finite(&input.prior_lot_drifts)?;
    ensure_finite(&[input.cd, input.rl])?;

    if input.cd <= 0.0 {
        return Err(CalcError::InvalidParameter("cd"));
    }
    if input.rl <= 0.0 || input.rl > input.cd {
        return Err(CalcError::InvalidRejectionLimit);
    }

    let mut diffs = Vec::with_capacity(input.x_current.len());
    for (&x, &y) in input.x_current.iter().zip(&input.y_candidate) {
        let d = match input.mode {
            Ep26Mode::Absolute => y - x,
            Ep26Mode::Percent => {
                if x == 0.0 {
                    return Err(CalcError::ZeroCurrentLotValue);
                }
                ((y - x) / x) * 100.0
            }
        };
        diffs.push(d);
    }
    ensure_finite(&diffs)?;

    let (mean_diff, sd_diff) = mean_and_sample_sd(&diffs)?;
    let lot_accepted = mean_diff.abs() <= input.rl * (1.0 + 1e-12);
    let within_cd = diffs
        .iter()
        .filter(|&&d| d.abs() <= input.cd * (1.0 + 1e-12))
        .count();
    let within_cd_rate_pct = (within_cd as f64 / diffs.len() as f64) * 100.0;

    let mut warnings = Vec::new();
    if input.prior_lot_drifts.is_empty() {
        warnings.push("CUMULATIVE_DRIFT_BASELINE_RESET");
    }
    if let Some(dn) = input.designed_n {
        if dn == 0 {
            return Err(CalcError::InvalidParameter("designed_n"));
        }
        if input.x_current.len() < dn {
            warnings.push("UNDERPOWERED_LOT_CHECK");
        }
    }

    let prior_sum: f64 = input.prior_lot_drifts.iter().sum();
    let cumulative_drift = prior_sum + mean_diff;
    ensure_finite(&[prior_sum, cumulative_drift])?;
    let cumulative_drift_alert = cumulative_drift.abs() >= input.cd * (1.0 - 1e-12);
    if cumulative_drift_alert {
        warnings.push("CUMULATIVE_DRIFT_REACHED_CD");
    }

    let verdict = if !lot_accepted {
        ProtocolVerdict::Fail
    } else if cumulative_drift_alert {
        ProtocolVerdict::Conditional
    } else {
        ProtocolVerdict::Pass
    };

    Ok(Ep26Result {
        n: input.x_current.len(),
        mode: input.mode,
        diffs,
        mean_diff,
        sd_diff,
        cd: input.cd,
        rl: input.rl,
        lot_accepted,
        within_cd_rate_pct,
        cumulative_drift,
        cumulative_drift_alert,
        verdict,
        warnings,
    })
}

/// Plugin Nhóm A #08 — `EP26_ED2`.
pub struct Ep26Protocol;

impl ValidationProtocol for Ep26Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP26_ED2",
            version: "1.0",
            group: ProtocolGroup::CoreA,
            name_vi: "Đánh giá Thay đổi Lô Thuốc thử & Trôi Tích lũy (CLSI EP26-Ed2)",
            standard_ref: "CLSI EP26-Ed2 (2022) / EP31-Ed2",
            description_vi: "So sánh lô cũ – lô mới theo RL/CD và theo dõi độ trôi tích lũy đa lô.",
        }
    }

    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
        let parsed = Ep26Input::deserialize(input).map_err(|_| CalcError::InvalidPayload)?;
        let res = evaluate_lot_change(&parsed)?;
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
            "mode": "ABSOLUTE",
            "cd": 4.00,
            "rl": 2.60,
            "x_current": [98.0, 100.0, 102.0, 99.0, 101.0, 100.0],
            "y_candidate": [99.5, 101.0, 103.5, 100.2, 102.8, 102.0],
            "prior_lot_drifts": [0.50, 0.50],
            "designed_n": 6
        })
    }
}
