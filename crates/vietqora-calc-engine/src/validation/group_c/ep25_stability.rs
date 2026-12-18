use crate::validation::{
    group_c::common::{check_series_len, finish_with_warnings},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
    stats::{student_t_cdf, student_t_quantile},
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    timepoints: Vec<Point>,
    drift_limit: f64,
    claimed_days: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    elapsed_days: f64,
    values: Vec<f64>,
}
pub struct ReagentEp25Protocol;

impl ValidationProtocol for ReagentEp25Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "REAGENT_EP25_STABILITY",
            version: "1.0",
            group: ProtocolGroup::ReagentC,
            name_vi: "Ổn định hóa chất mở nắp",
            standard_ref: "CLSI EP25-A",
            description_vi: "Hồi quy OLS trên toàn bộ phép đo và ước lượng ổn định.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        if x.timepoints.len() < 4 {
            return Err(CalcError::InsufficientPairs);
        }
        ensure_finite(&[x.drift_limit, x.claimed_days])?;
        if x.drift_limit <= 0.0 || x.claimed_days <= 0.0 {
            return Err(CalcError::InvalidParameter("stability_limit"));
        }
        let mut times = Vec::new();
        let mut values = Vec::new();
        let mut unique = BTreeSet::new();
        for p in x.timepoints {
            ensure_finite(&[p.elapsed_days])?;
            if p.elapsed_days < 0.0 {
                return Err(CalcError::InvalidParameter("elapsed_days"));
            }
            if p.values.is_empty() {
                return Err(CalcError::MissingSampleValue);
            }
            check_series_len(p.values.len())?;
            ensure_finite(&p.values)?;
            let next_len = times
                .len()
                .checked_add(p.values.len())
                .ok_or(CalcError::InvalidParameter("series_length"))?;
            check_series_len(next_len)?;
            unique.insert(if p.elapsed_days == 0.0 {
                0
            } else {
                p.elapsed_days.to_bits()
            });
            for y in p.values {
                times.push(p.elapsed_days);
                values.push(y);
            }
        }
        check_series_len(times.len())?;
        if unique.len() < 4 || times.len() < 4 {
            return Err(CalcError::InsufficientPairs);
        }
        let n = times.len();
        let xm = times.iter().sum::<f64>() / n as f64;
        let ym = values.iter().sum::<f64>() / n as f64;
        let sxx = times.iter().map(|t| (t - xm).powi(2)).sum::<f64>();
        if sxx <= 0.0 {
            return Err(CalcError::DegenerateRegressionInput);
        }
        let sxy = times
            .iter()
            .zip(&values)
            .map(|(t, y)| (t - xm) * (y - ym))
            .sum::<f64>();
        let slope = sxy / sxx;
        let intercept = ym - slope * xm;
        let residual = times
            .iter()
            .zip(&values)
            .map(|(t, y)| (y - intercept - slope * t).powi(2))
            .sum::<f64>();
        let df = (n - 2) as f64;
        let se = (residual / df / sxx).sqrt();
        let p_value = if se <= 1e-15 {
            if slope.abs() <= 1e-15 { 1.0 } else { 0.0 }
        } else {
            let t_stat = (slope / se).abs();
            (2.0 * (1.0 - student_t_cdf(t_stat, df))).clamp(0.0, 1.0)
        };
        let t_crit = student_t_quantile(0.95, df)?;
        let bound = slope.abs() + t_crit * se;
        ensure_finite(&[slope, intercept, residual, se, p_value, t_crit, bound])?;
        let (is_unbounded, days, verdict) = if bound <= 1e-12 {
            (true, None, ProtocolVerdict::Pass)
        } else {
            let d = x.drift_limit / bound;
            ensure_finite(&[d])?;
            (
                false,
                Some(d),
                if d >= x.claimed_days {
                    ProtocolVerdict::Pass
                } else {
                    ProtocolVerdict::Fail
                },
            )
        };
        Ok(finish_with_warnings(
            &self.metadata(),
            verdict,
            Vec::new(),
            json!({"slope":slope,"intercept":intercept,"se_slope":se,"t_critical_one_sided_95":t_crit,"degrees_of_freedom":df,"p_value":p_value,"is_unbounded":is_unbounded,"estimated_stability_days":days,"claimed_days":x.claimed_days}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"timepoints":[{"elapsed_days":0.0,"values":[100.0,101.0]},{"elapsed_days":2.0,"values":[100.0,100.0]},{"elapsed_days":4.0,"values":[99.0,100.0]},{"elapsed_days":6.0,"values":[99.0,99.0]}],"drift_limit":5.0,"claimed_days":4.0})
    }
}
