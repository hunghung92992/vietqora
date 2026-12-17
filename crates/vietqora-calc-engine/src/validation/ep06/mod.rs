//! Plugin Nhóm A #03 — `EP06_ED2` (`CLSI EP06-Ed2`: `CALC-014`).

mod wls;

pub use wls::{
    AdlSpec, Ep06Input, Ep06LevelResult, Ep06Result, LinearityLevel, evaluate_linearity,
};

use serde::Deserialize;
use serde_json::json;

use crate::CalcError;
use crate::validation::registry::{
    ProtocolGroup, ProtocolMetadata, ValidationProtocol, wrap_protocol_output,
};

/// Plugin `EP06_ED2` cho `ProtocolRegistry`.
pub struct Ep06Protocol;

impl ValidationProtocol for Ep06Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP06_ED2",
            version: "1.0",
            group: ProtocolGroup::CoreA,
            name_vi: "Đánh giá Khoảng Tuyến tính WLS (CLSI EP06-Ed2)",
            standard_ref: "CLSI EP06-Ed2 (2020)",
            description_vi: "Hồi quy tuyến tính có trọng số WLS, tính DL/%DL, 90% CI và dải tuyến tính đạt ADL.",
        }
    }

    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
        let parsed = Ep06Input::deserialize(input).map_err(|_| CalcError::InvalidPayload)?;
        let res = evaluate_linearity(&parsed)?;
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
            "levels": [
                { "x": 10.0, "replicates": [9.90, 10.10, 10.30] },
                { "x": 20.0, "replicates": [19.80, 20.00, 20.20] },
                { "x": 30.0, "replicates": [30.00, 30.20, 30.40] },
                { "x": 40.0, "replicates": [39.70, 39.90, 40.10] },
                { "x": 50.0, "replicates": [49.60, 49.80, 50.00] }
            ],
            "adl": { "adl_pct": 5.0 },
            "confidence_level": 0.90
        })
    }
}
