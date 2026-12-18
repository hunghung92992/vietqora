use crate::validation::{
    group_b::common::{check_series_len, safe_cv_pct, stats_at_least_two},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Level {
    dilution_factor: f64,
    expected: f64,
    diluted_replicates: Vec<f64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    levels: Vec<Level>,
    allowable_bias_pct: f64,
}
pub struct Ep34Protocol;
impl ValidationProtocol for Ep34Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP34_DILUTION",
            version: "1.0",
            group: ProtocolGroup::ExtendedB,
            name_vi: "Pha loãng mở rộng",
            standard_ref: "CLSI EP34",
            description_vi: "Độ thu hồi và bias theo hệ số pha loãng.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let mut x: Input =
            serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        if x.levels.is_empty() {
            return Err(CalcError::MissingSampleValue);
        }
        check_series_len(x.levels.len())?;
        ensure_finite(&[x.allowable_bias_pct])?;
        if x.allowable_bias_pct <= 0.0 {
            return Err(CalcError::InvalidParameter("allowable_bias_pct"));
        }
        let mut total_replicates = 0usize;
        for l in &x.levels {
            total_replicates = total_replicates
                .checked_add(l.diluted_replicates.len())
                .ok_or(CalcError::InvalidParameter("series_length"))?;
            check_series_len(total_replicates)?;
            ensure_finite(&[l.dilution_factor, l.expected])?;
            if l.dilution_factor <= 1.0 || l.expected <= 0.0 {
                return Err(CalcError::InvalidParameter("dilution"));
            }
            if l.diluted_replicates.len() < 2 {
                return Err(CalcError::InsufficientPairs);
            }
            ensure_finite(&l.diluted_replicates)?;
        }
        x.levels
            .sort_by(|a, b| a.dilution_factor.total_cmp(&b.dilution_factor));
        let mut out = Vec::new();
        let mut pass_all = true;
        let mut chain_open = true;
        let mut max = None;
        for l in x.levels {
            let (m, sd) = stats_at_least_two(&l.diluted_replicates)?;
            let recovered = m * l.dilution_factor;
            let bias = (recovered - l.expected) / l.expected * 100.0;
            let recovery = recovered / l.expected * 100.0;
            ensure_finite(&[recovered, bias, recovery])?;
            let cv = safe_cv_pct(sd, m)?;
            let ok = bias.abs() <= x.allowable_bias_pct;
            pass_all &= ok;
            if chain_open && ok {
                max = Some(l.dilution_factor)
            } else {
                chain_open = false
            }
            out.push(json!({"factor":l.dilution_factor,"recovered":recovered,"recovery_pct":recovery,"bias_pct":bias,"cv_pct":cv,"passes":ok}));
        }
        Ok(crate::validation::group_b::common::finish_with_warnings(
            &self.metadata(),
            if pass_all {
                ProtocolVerdict::Pass
            } else {
                ProtocolVerdict::Fail
            },
            Vec::new(),
            json!({"levels":out,"max_dilution_factor":max}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"levels":[{"dilution_factor":2.0,"expected":100.0,"diluted_replicates":[49.0,50.0,51.0]},{"dilution_factor":4.0,"expected":100.0,"diluted_replicates":[24.5,25.0,25.5]}],"allowable_bias_pct":10.0})
    }
}
