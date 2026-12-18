use crate::validation::{
    group_c::common::{check_series_len, finish_with_warnings},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    mode: String,
    observed_values: Vec<f64>,
    qc_min: f64,
    qc_max: f64,
}
pub struct M100Protocol;

impl ValidationProtocol for M100Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "REAGENT_M100_AST",
            version: "1.0",
            group: ProtocolGroup::ReagentC,
            name_vi: "Đĩa kháng sinh và AST",
            standard_ref: "CLSI M100",
            description_vi: "QC vùng ức chế khuếch tán hoặc MIC.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        if x.observed_values.is_empty() {
            return Err(CalcError::MissingSampleValue);
        }
        check_series_len(x.observed_values.len())?;
        ensure_finite(&x.observed_values)?;
        ensure_finite(&[x.qc_min, x.qc_max])?;
        if x.qc_min > x.qc_max {
            return Err(CalcError::InvalidParameter("qc_range"));
        }
        match x.mode.as_str() {
            "MIC" => {
                if x.qc_min <= 0.0 || x.observed_values.iter().any(|v| *v <= 0.0) {
                    return Err(CalcError::InvalidParameter("mic_value"));
                }
            }
            "DISK_DIFFUSION" => {
                if x.qc_min < 0.0 || x.observed_values.iter().any(|v| *v < 0.0) {
                    return Err(CalcError::InvalidParameter("disk_diameter_mm"));
                }
            }
            _ => return Err(CalcError::InvalidParameter("mode")),
        };
        let within = x
            .observed_values
            .iter()
            .filter(|&&z| z >= x.qc_min && z <= x.qc_max)
            .count();
        let n = x.observed_values.len();
        let outside = n - within;
        let (allowed, warning) = if n <= 15 {
            (0, false)
        } else if n <= 20 {
            (1, false)
        } else if n <= 30 {
            (3, false)
        } else {
            (n / 20, true)
        };
        let within_range_pct = within as f64 / n as f64 * 100.0;
        ensure_finite(&[within_range_pct])?;
        let verdict = if outside <= allowed {
            ProtocolVerdict::Pass
        } else {
            ProtocolVerdict::Fail
        };
        let warnings = if warning {
            vec!["EXTENDED_SERIES_M100_5PCT_RULE".to_owned()]
        } else {
            Vec::new()
        };
        Ok(finish_with_warnings(
            &self.metadata(),
            verdict,
            warnings,
            json!({"mode":x.mode,"within_range_count":within,"outside_range_count":outside,"within_range_pct":within_range_pct,"allowed_outside_count":allowed}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"mode":"DISK_DIFFUSION","observed_values":[28.0,29.0,30.0,31.0,30.0],"qc_min":27.0,"qc_max":32.0})
    }
}
