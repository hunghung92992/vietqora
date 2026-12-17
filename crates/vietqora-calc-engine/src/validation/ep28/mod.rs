//! Plugin Nhóm A #04 — `EP28_A3C` (`CLSI EP28-A3c`: `CALC-015` & `CALC-016`).

mod establish;
mod verify;

pub use establish::{Ep28EstablishResult, establish_nonparametric};
pub use verify::{Ep28VerifyInput, Ep28VerifyResult, TransferenceDecision, verify_transference};

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::CalcError;
use crate::validation::registry::{
    ProtocolGroup, ProtocolMetadata, ValidationProtocol, wrap_protocol_output,
};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "mode")]
pub enum Ep28PluginInput {
    #[serde(rename = "VERIFY_20")]
    Verify20(Ep28VerifyInput),
    #[serde(rename = "ESTABLISH_120")]
    Establish120 { values: Vec<f64> },
}

/// Plugin `EP28_A3C` cho `ProtocolRegistry`.
pub struct Ep28Protocol;

impl ValidationProtocol for Ep28Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP28_A3C",
            version: "1.0",
            group: ProtocolGroup::CoreA,
            name_vi: "Xác nhận & Thiết lập Khoảng Tham chiếu (CLSI EP28-A3c)",
            standard_ref: "CLSI EP28-A3c (2010 / R2020)",
            description_vi: "Kiểm định ngoại lai Dixon-Reed, chuyển giao n=20 (2 vòng) và thiết lập phi tham số n>=120.",
        }
    }

    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
        let parsed = Ep28PluginInput::deserialize(input).map_err(|_| CalcError::InvalidPayload)?;
        match parsed {
            Ep28PluginInput::Verify20(v) => {
                let res = verify_transference(&v)?;
                let metrics = serde_json::to_value(&res).map_err(|_| CalcError::InvalidPayload)?;
                let warnings = res.warnings.iter().map(|&s| s.to_owned()).collect();
                Ok(wrap_protocol_output(
                    &self.metadata(),
                    res.verdict,
                    warnings,
                    metrics,
                ))
            }
            Ep28PluginInput::Establish120 { values } => {
                let res = establish_nonparametric(&values)?;
                let metrics = serde_json::to_value(&res).map_err(|_| CalcError::InvalidPayload)?;
                let warnings = res.warnings.iter().map(|&s| s.to_owned()).collect();
                Ok(wrap_protocol_output(
                    &self.metadata(),
                    res.verdict,
                    warnings,
                    metrics,
                ))
            }
        }
    }

    fn sample_payload(&self) -> serde_json::Value {
        json!({
            "mode": "VERIFY_20",
            "claimed_lower": 3.90,
            "claimed_upper": 5.60,
            "round_no": 1,
            "values": [
                3.85, 4.10, 4.20, 4.30, 4.40, 4.50, 4.60, 4.70, 4.80, 4.90,
                5.00, 5.05, 5.10, 5.15, 5.20, 5.25, 5.30, 5.40, 5.50, 5.70
            ]
        })
    }
}
