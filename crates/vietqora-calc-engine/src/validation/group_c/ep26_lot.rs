use crate::validation::{
    group_c::common::{check_series_len, finish_with_warnings, stats_at_least_two},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    levels: Vec<Level>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Level {
    current_lot_values: Vec<f64>,
    new_lot_values: Vec<f64>,
    critical_difference: f64,
    rejection_limit: f64,
}
pub struct ReagentEp26Protocol;

impl ValidationProtocol for ReagentEp26Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "REAGENT_EP26_LOT",
            version: "1.0",
            group: ProtocolGroup::ReagentC,
            name_vi: "Nghiệm thu lô hóa chất định lượng",
            standard_ref: "CLSI EP26-A / 2429-BYT",
            description_vi: "So sánh từng mức lô mới với giới hạn bác bỏ.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        if x.levels.is_empty() {
            return Err(CalcError::MissingSampleValue);
        }
        check_series_len(x.levels.len())?;
        let mut all_pass = true;
        let mut warnings = Vec::new();
        let mut levels = Vec::new();
        for (index, level) in x.levels.into_iter().enumerate() {
            let n = level.current_lot_values.len();
            if n != level.new_lot_values.len() {
                return Err(CalcError::PairLengthMismatch);
            }
            check_series_len(n)?;
            if n < 3 {
                return Err(CalcError::InsufficientPairs);
            }
            ensure_finite(&level.current_lot_values)?;
            ensure_finite(&level.new_lot_values)?;
            ensure_finite(&[level.critical_difference, level.rejection_limit])?;
            if level.critical_difference <= 0.0
                || level.rejection_limit <= 0.0
                || level.rejection_limit > level.critical_difference
            {
                return Err(CalcError::InvalidRejectionLimit);
            }
            let diffs: Vec<f64> = level
                .new_lot_values
                .iter()
                .zip(&level.current_lot_values)
                .map(|(new, current)| new - current)
                .collect();
            ensure_finite(&diffs)?;
            let (mean_current, _) = stats_at_least_two(&level.current_lot_values)?;
            let (mean_new, _) = stats_at_least_two(&level.new_lot_values)?;
            let mean_diff = mean_new - mean_current;
            let (_, sd_diff) = stats_at_least_two(&diffs)?;
            let within = diffs
                .iter()
                .filter(|d| d.abs() <= level.critical_difference)
                .count();
            let within_cd_rate_pct = within as f64 / n as f64 * 100.0;
            ensure_finite(&[
                mean_current,
                mean_new,
                mean_diff,
                sd_diff,
                within_cd_rate_pct,
            ])?;
            let passes = mean_diff.abs() <= level.rejection_limit;
            if !passes {
                warnings.push(format!("LEVEL_{}_EXCEEDS_REJECTION_LIMIT", index + 1));
            }
            all_pass &= passes;
            levels.push(json!({"mean_current":mean_current,"mean_new":mean_new,"mean_diff":mean_diff,"sd_diff":sd_diff,"within_cd_rate_pct":within_cd_rate_pct,"critical_difference":level.critical_difference,"rejection_limit":level.rejection_limit,"passes":passes}));
        }
        Ok(finish_with_warnings(
            &self.metadata(),
            if all_pass {
                ProtocolVerdict::Pass
            } else {
                ProtocolVerdict::Fail
            },
            warnings,
            json!({"levels":levels,"all_levels_pass":all_pass}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"levels":[{"current_lot_values":[100.0,101.0,99.0],"new_lot_values":[101.0,102.0,100.0],"critical_difference":4.0,"rejection_limit":2.0}]})
    }
}
