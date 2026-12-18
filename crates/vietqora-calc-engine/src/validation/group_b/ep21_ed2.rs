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
    reference: Vec<f64>,
    candidate: Vec<f64>,
    tea_pct: f64,
}
pub struct Ep21Protocol;
fn percentile_sorted(values: &[f64], p: f64) -> Result<f64, CalcError> {
    let n = values.len();
    let pos = (p * (n + 1) as f64 - 1.0).clamp(0.0, (n - 1) as f64);
    let lo = pos.floor() as usize;
    let hi = pos.ceil() as usize;
    let a = *values.get(lo).ok_or(CalcError::InvalidPayload)?;
    let b = *values.get(hi).ok_or(CalcError::InvalidPayload)?;
    let result = a + (b - a) * (pos - lo as f64);
    ensure_finite(&[result])?;
    Ok(result)
}
impl ValidationProtocol for Ep21Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP21_ED2",
            version: "1.0",
            group: ProtocolGroup::ExtendedB,
            name_vi: "Tổng sai số phân tích",
            standard_ref: "CLSI EP21-Ed2",
            description_vi: "Khoảng sai khác trung tâm phi tham số và tỷ lệ trong TEa.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        let n = x.reference.len();
        let candidate_len = x.candidate.len();
        if n != candidate_len {
            return Err(CalcError::PairLengthMismatch);
        }
        check_series_len(n)?;
        if n < 40 {
            return Err(CalcError::InsufficientPairs);
        }
        ensure_finite(&x.reference)?;
        ensure_finite(&x.candidate)?;
        ensure_finite(&[x.tea_pct])?;
        if x.tea_pct <= 0.0 {
            return Err(CalcError::InvalidParameter("tea_pct"));
        }
        if x.reference.contains(&0.0) {
            return Err(CalcError::ZeroCurrentLotValue);
        }
        let mut dif = Vec::with_capacity(n);
        let mut rel = Vec::with_capacity(n);
        for (candidate, reference) in x.candidate.iter().zip(&x.reference) {
            let d = candidate - reference;
            let r = d / reference * 100.0;
            ensure_finite(&[d, r])?;
            dif.push(d);
            rel.push(r);
        }
        let within = rel.iter().filter(|r| r.abs() <= x.tea_pct).count();
        let rate = within as f64 / n as f64 * 100.0;
        dif.sort_by(f64::total_cmp);
        rel.sort_by(f64::total_cmp);
        let diff_ci = [
            percentile_sorted(&dif, 0.025)?,
            percentile_sorted(&dif, 0.975)?,
        ];
        let rel_ci = [
            percentile_sorted(&rel, 0.025)?,
            percentile_sorted(&rel, 0.975)?,
        ];
        ensure_finite(&[rate, diff_ci[0], diff_ci[1], rel_ci[0], rel_ci[1]])?;
        let warnings = if n < 120 {
            vec!["SAMPLE_SIZE_UNDER_120".to_owned()]
        } else {
            Vec::new()
        };
        let verdict = if rate < 95.0 {
            ProtocolVerdict::Fail
        } else if n < 120 {
            ProtocolVerdict::Conditional
        } else {
            ProtocolVerdict::Pass
        };
        Ok(crate::validation::group_b::common::finish_with_warnings(
            &self.metadata(),
            verdict,
            warnings,
            json!({"n":n,"difference_ci95":diff_ci,"relative_difference_ci95":rel_ci,"within_tea_pct":rate}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"reference":(0..120).map(|i|100.0+i as f64).collect::<Vec<_>>(),"candidate":(0..120).map(|i|100.5+i as f64).collect::<Vec<_>>(),"tea_pct":5.0})
    }
}
