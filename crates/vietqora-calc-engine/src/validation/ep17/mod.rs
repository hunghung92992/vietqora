//! Plugin Nhóm A #05 — `EP17_A2` (`CLSI EP17-A2`: `CALC-017` LoB/LoD & `CALC-018` LoQ).

mod detection;
mod loq;

pub use detection::{
    Ep17DetectionInput, Ep17DetectionResult, Ep17Mode, LowSampleSeries,
    evaluate_detection_capability,
};
pub use loq::{LoqLevel, LoqLevelEval, LoqModel, LoqResult, evaluate_loq};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::CalcError;
use crate::validation::registry::{
    ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol, wrap_protocol_output,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ep17PluginInput {
    pub detection: Ep17DetectionInput,
    #[serde(default)]
    pub loq_levels: Vec<LoqLevel>,
    #[serde(default = "default_loq_model")]
    pub loq_model: LoqModel,
    #[serde(default)]
    pub loq_goal_pct: Option<f64>,
}

fn default_loq_model() -> LoqModel {
    LoqModel::Westgard2Sd
}

/// Plugin `EP17_A2` cho `ProtocolRegistry`.
pub struct Ep17Protocol;

impl ValidationProtocol for Ep17Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP17_A2",
            version: "1.0",
            group: ProtocolGroup::CoreA,
            name_vi: "Đánh giá Năng lực Phát hiện LoB / LoD / LoQ (CLSI EP17-A2)",
            standard_ref: "CLSI EP17-A2 (2012 / R2017)",
            description_vi: "Xác nhận nhị thức >=17/20, thiết lập tham số/phi tham số với c_p và hồ sơ LoQ.",
        }
    }

    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
        let parsed = Ep17PluginInput::deserialize(input).map_err(|_| CalcError::InvalidPayload)?;
        let det = evaluate_detection_capability(&parsed.detection)?;
        let mut warnings: Vec<String> = det.warnings.iter().map(|&s| s.to_owned()).collect();
        let loq = if !parsed.loq_levels.is_empty() {
            let goal = parsed
                .loq_goal_pct
                .ok_or(CalcError::InvalidParameter("loq_goal_pct"))?;
            let r = evaluate_loq(&parsed.loq_levels, parsed.loq_model, goal, det.lod)?;
            warnings.extend(r.warnings.iter().map(|&s| s.to_owned()));
            Some(r)
        } else {
            None
        };

        let verdict = match (&det.verdict, loq.as_ref().map(|r| r.verdict)) {
            (ProtocolVerdict::Fail, _) | (_, Some(ProtocolVerdict::Fail)) => ProtocolVerdict::Fail,
            _ => ProtocolVerdict::Pass,
        };
        Ok(wrap_protocol_output(
            &self.metadata(),
            verdict,
            warnings,
            json!({ "detection": det, "loq": loq }),
        ))
    }

    fn sample_payload(&self) -> serde_json::Value {
        let mut blanks = vec![0.02; 18];
        blanks.extend([0.06, 0.07]);
        let mut lows = vec![0.08; 19];
        lows.push(0.04);
        json!({
            "detection": {
                "mode": "VERIFY",
                "claimed_lob": 0.05,
                "alpha": 0.05,
                "beta": 0.05,
                "blank_values": blanks,
                "low_samples": [{ "sample_id": "LOW-1", "values": lows }]
            }
        })
    }
}
