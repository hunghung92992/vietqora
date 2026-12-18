use crate::validation::{
    group_b::common::{check_series_len, stats_at_least_two},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
    stats::student_t_quantile,
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    interference: Option<Vec<Interference>>,
    recovery: Option<Vec<Recovery>>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Interference {
    control: Vec<f64>,
    test: Vec<f64>,
    d_max: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Recovery {
    measured_base: f64,
    measured_spiked: f64,
    expected_spike: f64,
    min_pct: f64,
    max_pct: f64,
}
pub struct Ep07Protocol;

impl ValidationProtocol for Ep07Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP07_EP37",
            version: "1.0",
            group: ProtocolGroup::ExtendedB,
            name_vi: "Gây nhiễu HIL và thu hồi",
            standard_ref: "CLSI EP07/EP37",
            description_vi: "Sai khác ghép cặp và thu hồi.",
        }
    }
    fn compute(&self, value: &Value) -> Result<Value, CalcError> {
        let input: Input =
            serde_json::from_value(value.clone()).map_err(|_| CalcError::InvalidPayload)?;
        if input.interference.as_ref().is_none_or(Vec::is_empty)
            && input.recovery.as_ref().is_none_or(Vec::is_empty)
        {
            return Err(CalcError::MissingSampleValue);
        }
        let mut count = 0usize;
        let mut warnings = Vec::new();
        let mut worst = ProtocolVerdict::Pass;
        let mut interference = Vec::new();
        for item in input.interference.unwrap_or_default() {
            let item_len = item
                .control
                .len()
                .checked_add(item.test.len())
                .ok_or(CalcError::InvalidParameter("series_length"))?;
            count = count
                .checked_add(item_len.max(1))
                .ok_or(CalcError::InvalidParameter("series_length"))?;
            check_series_len(count)?;
            if item.control.len() != item.test.len() || item.control.len() < 2 {
                return Err(CalcError::InsufficientPairs);
            }
            ensure_finite(&item.control)?;
            ensure_finite(&item.test)?;
            ensure_finite(&[item.d_max])?;
            if item.d_max <= 0.0 {
                return Err(CalcError::InvalidParameter("d_max"));
            }
            let diffs: Vec<f64> = item
                .test
                .iter()
                .zip(&item.control)
                .map(|(t, c)| t - c)
                .collect();
            let (mean_diff, sd) = stats_at_least_two(&diffs)?;
            let n = diffs.len() as f64;
            let half = student_t_quantile(0.975, n - 1.0)? * sd / n.sqrt();
            let ci = [mean_diff - half, mean_diff + half];
            let (mean_control, _) = stats_at_least_two(&item.control)?;
            let diff_pct = if mean_control.abs() <= f64::EPSILON {
                None
            } else {
                Some(mean_diff / mean_control.abs() * 100.0)
            };
            ensure_finite(&[mean_diff, sd, half, ci[0], ci[1]])?;
            if let Some(pct) = diff_pct {
                ensure_finite(&[pct])?;
            }
            let verdict = if mean_diff.abs() > item.d_max {
                ProtocolVerdict::Fail
            } else if mean_diff.abs() + half > item.d_max {
                warnings.push("INTERFERENCE_CI_CROSSES_LIMIT".to_owned());
                ProtocolVerdict::Conditional
            } else {
                ProtocolVerdict::Pass
            };
            worst = combine(worst, verdict);
            interference.push(json!({"diff":mean_diff,"diff_pct":diff_pct,"ci95":ci,"d_max":item.d_max,"verdict":verdict}));
        }
        let mut recovery = Vec::new();
        for item in input.recovery.unwrap_or_default() {
            count = count
                .checked_add(1)
                .ok_or(CalcError::InvalidParameter("series_length"))?;
            check_series_len(count)?;
            ensure_finite(&[
                item.measured_base,
                item.measured_spiked,
                item.expected_spike,
                item.min_pct,
                item.max_pct,
            ])?;
            if item.expected_spike <= 0.0 || item.min_pct <= 0.0 || item.min_pct >= item.max_pct {
                return Err(CalcError::InvalidParameter("recovery"));
            }
            let pct = (item.measured_spiked - item.measured_base) / item.expected_spike * 100.0;
            ensure_finite(&[pct])?;
            let verdict = if (item.min_pct..=item.max_pct).contains(&pct) {
                ProtocolVerdict::Pass
            } else {
                ProtocolVerdict::Fail
            };
            worst = combine(worst, verdict);
            recovery.push(
                json!({"recovery_pct":pct,"limits":[item.min_pct,item.max_pct],"verdict":verdict}),
            );
        }
        Ok(crate::validation::group_b::common::finish_with_warnings(
            &self.metadata(),
            worst,
            warnings,
            json!({"interference":interference,"recovery":recovery}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"interference":[{"control":[10.0,10.1,9.9],"test":[10.2,10.0,10.1],"d_max":1.0}],"recovery":[{"measured_base":10.0,"measured_spiked":20.0,"expected_spike":10.0,"min_pct":90.0,"max_pct":110.0}]})
    }
}

fn combine(current: ProtocolVerdict, next: ProtocolVerdict) -> ProtocolVerdict {
    match (current, next) {
        (_, ProtocolVerdict::Fail) | (ProtocolVerdict::Fail, _) => ProtocolVerdict::Fail,
        (_, ProtocolVerdict::Conditional) | (ProtocolVerdict::Conditional, _) => {
            ProtocolVerdict::Conditional
        }
        _ => ProtocolVerdict::Pass,
    }
}
