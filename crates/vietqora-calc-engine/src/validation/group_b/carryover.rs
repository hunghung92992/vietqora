use crate::validation::{
    group_b::common::check_series_len,
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    cycles: Vec<[f64; 6]>,
    max_carryover_pct: f64,
    error_limit: f64,
}
pub struct CarryoverProtocol;
impl ValidationProtocol for CarryoverProtocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "CARRYOVER",
            version: "1.0",
            group: ProtocolGroup::ExtendedB,
            name_vi: "Nhiễm chéo",
            standard_ref: "Broughton / IUPAC",
            description_vi: "Tính carryover H1-H3, L1-L3.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        check_series_len(x.cycles.len())?;
        ensure_finite(&[x.max_carryover_pct, x.error_limit])?;
        if x.cycles.is_empty() {
            return Err(CalcError::MissingSampleValue);
        }
        if x.max_carryover_pct <= 0.0 || x.error_limit <= 0.0 {
            return Err(CalcError::InvalidParameter("carryover_limit"));
        }
        let mut out = Vec::new();
        let mut pass = true;
        let (mut sum, mut max_delta) = (0.0f64, 0.0f64);
        for c in x.cycles {
            ensure_finite(&c)?;
            if c[2] <= c[5] {
                return Err(CalcError::InvalidParameter("high_must_exceed_low"));
            }
            let delta = c[3] - c[5];
            let range = c[2] - c[5];
            ensure_finite(&[delta, range])?;
            let k = delta / range * 100.0;
            ensure_finite(&[k])?;
            pass &= k.abs() <= x.max_carryover_pct && delta.abs() <= x.error_limit;
            sum += k;
            max_delta = max_delta.max(delta.abs());
            out.push(json!({"k_pct":k,"delta":delta}));
        }
        let mean = sum / out.len() as f64;
        ensure_finite(&[mean, max_delta])?;
        Ok(crate::validation::group_b::common::finish_with_warnings(
            &self.metadata(),
            if pass {
                ProtocolVerdict::Pass
            } else {
                ProtocolVerdict::Fail
            },
            Vec::new(),
            json!({"cycles":out,"mean_k_pct":mean,"max_abs_delta":max_delta}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"cycles":[[110.0,108.0,105.0,10.5,10.2,10.0]],"max_carryover_pct":5.0,"error_limit":2.0})
    }
}
