//! Plugin Nhóm A #07 — `EP09C` (`CLSI EP09c`: `CALC-020` Bland-Altman & `CALC-021` Hồi quy).

mod bland_altman;
mod deming;
mod passing_bablok;
mod regression;

pub use bland_altman::{BlandAltmanPoint, BlandAltmanResult, bland_altman};
pub use regression::{
    Ep09RegressionInput, Ep09RegressionResult, MdlBiasEval, RegressionMethod, evaluate_regression,
};

use serde::Deserialize;
use serde_json::json;

use crate::CalcError;
use crate::validation::registry::{
    ProtocolGroup, ProtocolMetadata, ValidationProtocol, wrap_protocol_output,
};

/// Plugin `EP09C` cho `ProtocolRegistry`.
pub struct Ep09Protocol;

impl ValidationProtocol for Ep09Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP09C",
            version: "1.0",
            group: ProtocolGroup::CoreA,
            name_vi: "So sánh Phương pháp & Ước lượng Độ chệch (CLSI EP09c)",
            standard_ref: "CLSI EP09c (Ed3, 2018)",
            description_vi: "Phân tích Bland-Altman, Passing-Bablok/Deming và ước lượng Bias tại ngưỡng X_c.",
        }
    }

    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
        let parsed =
            Ep09RegressionInput::deserialize(input).map_err(|_| CalcError::InvalidPayload)?;
        let ba = bland_altman(&parsed.x, &parsed.y)?;
        let reg = evaluate_regression(&parsed)?;

        let mut warnings: Vec<String> = reg.warnings.iter().map(|&s| s.to_owned()).collect();
        for &w in &ba.warnings {
            if !warnings.iter().any(|existing| existing == w) {
                warnings.push(w.to_owned());
            }
        }

        Ok(wrap_protocol_output(
            &self.metadata(),
            reg.verdict,
            warnings,
            json!({ "bland_altman": ba, "regression": reg }),
        ))
    }

    fn sample_payload(&self) -> serde_json::Value {
        json!({
            "x": [10.0, 20.0, 30.0, 40.0, 50.0],
            "y": [10.2, 20.4, 30.3, 40.8, 50.8],
            "mdl_levels": [20.0],
            "allowable_bias_pct": 3.0,
            "method": "PASSING_BABLOK",
            "lambda_ratio": 1.0
        })
    }
}
