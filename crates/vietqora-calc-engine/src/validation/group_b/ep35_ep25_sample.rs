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
    mode: String,
    primary: Option<Vec<f64>>,
    candidate: Option<Vec<f64>>,
    timepoints: Option<Vec<Point>>,
    target_hours: Option<f64>,
    max_drift: f64,
    allowable_bias: f64,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Point {
    time_hours: f64,
    values: Vec<f64>,
}
pub struct Ep35Protocol;
impl ValidationProtocol for Ep35Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP35_EP25_SAMPLE",
            version: "1.0",
            group: ProtocolGroup::ExtendedB,
            name_vi: "Ống mẫu và ổn định mẫu",
            standard_ref: "CLSI EP35 / EP25",
            description_vi: "Tương đương ống mẫu hoặc ổn định theo thời gian.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        ensure_finite(&[x.max_drift, x.allowable_bias])?;
        if let Some(target) = x.target_hours {
            ensure_finite(&[target])?;
        }
        if let Some(values) = &x.primary {
            check_series_len(values.len())?;
            ensure_finite(values)?;
        }
        if let Some(values) = &x.candidate {
            check_series_len(values.len())?;
            ensure_finite(values)?;
        }
        if let Some(points) = &x.timepoints {
            check_series_len(points.len())?;
            let mut total = 0usize;
            for point in points {
                total = total
                    .checked_add(point.values.len().max(1))
                    .ok_or(CalcError::InvalidParameter("series_length"))?;
                check_series_len(total)?;
                ensure_finite(&[point.time_hours])?;
                ensure_finite(&point.values)?;
            }
        }
        match x.mode.as_str() {
            "TUBE_EQUIVALENCE" => {
                let a = x.primary.ok_or(CalcError::InvalidPayload)?;
                let b = x.candidate.ok_or(CalcError::InvalidPayload)?;
                if a.len() != b.len() {
                    return Err(CalcError::PairLengthMismatch);
                }
                if a.len() < 10 {
                    return Err(CalcError::InsufficientPairs);
                }
                check_series_len(a.len())?;
                if x.allowable_bias <= 0.0 {
                    return Err(CalcError::InvalidParameter("allowable_bias"));
                }
                ensure_finite(&a)?;
                ensure_finite(&b)?;
                let d: Vec<f64> = a.iter().zip(&b).map(|(p, c)| c - p).collect();
                let (m, sd) = stats_at_least_two(&d)?;
                let h =
                    student_t_quantile(0.975, (d.len() - 1) as f64)? * sd / (d.len() as f64).sqrt();
                let ci = [m - h, m + h];
                let (primary_mean, _) = stats_at_least_two(&a)?;
                if primary_mean.abs() <= f64::EPSILON {
                    return Err(CalcError::ZeroCurrentLotValue);
                }
                let pct = if primary_mean.abs() <= f64::EPSILON {
                    None
                } else {
                    Some(m / primary_mean * 100.0)
                };
                ensure_finite(&[m, h, ci[0], ci[1]])?;
                if let Some(p) = pct {
                    ensure_finite(&[p])?
                }
                let verdict = if m.abs() > x.allowable_bias {
                    ProtocolVerdict::Fail
                } else if m.abs() + h > x.allowable_bias {
                    ProtocolVerdict::Conditional
                } else {
                    ProtocolVerdict::Pass
                };
                let warnings = if d.len() < 40 {
                    vec!["SAMPLE_SIZE_UNDER_40".to_owned()]
                } else {
                    Vec::new()
                };
                Ok(crate::validation::group_b::common::finish_with_warnings(
                    &self.metadata(),
                    verdict,
                    warnings,
                    json!({"mean_diff":m,"mean_diff_pct":pct,"ci95":ci}),
                ))
            }
            "SAMPLE_STABILITY" => stability(&self.metadata(), x),
            _ => Err(CalcError::InvalidParameter("mode")),
        }
    }
    fn sample_payload(&self) -> Value {
        json!({"mode":"TUBE_EQUIVALENCE","primary":[100.0,101.0,99.0,100.0,102.0,98.0,100.0,101.0,99.0,100.0],"candidate":[100.2,101.1,99.1,100.1,102.1,98.1,100.2,101.2,99.2,100.1],"allowable_bias":2.0,"max_drift":5.0})
    }
}

fn stability(meta: &ProtocolMetadata, x: Input) -> Result<Value, CalcError> {
    let pts = x.timepoints.ok_or(CalcError::InvalidPayload)?;
    if pts.len() < 3 {
        return Err(CalcError::InsufficientPairs);
    }
    if x.max_drift <= 0.0 {
        return Err(CalcError::InvalidParameter("max_drift"));
    }
    let target = x.target_hours.ok_or(CalcError::InvalidPayload)?;
    ensure_finite(&[target])?;
    if target <= 0.0 {
        return Err(CalcError::InvalidParameter("target_hours"));
    }
    let mut seen = Vec::new();
    let mut tx = Vec::new();
    let mut ys = Vec::new();
    for p in pts {
        ensure_finite(&[p.time_hours])?;
        if p.time_hours < 0.0 || p.values.is_empty() {
            return Err(CalcError::InvalidParameter("timepoint"));
        }
        check_series_len(
            tx.len()
                .checked_add(p.values.len())
                .ok_or(CalcError::InvalidParameter("series_length"))?,
        )?;
        ensure_finite(&p.values)?;
        seen.push(p.time_hours);
        for y in p.values {
            tx.push(p.time_hours);
            ys.push(y);
        }
    }
    seen.sort_by(f64::total_cmp);
    seen.dedup();
    let n = tx.len();
    if n < 4 {
        return Err(CalcError::InsufficientPairs);
    }
    let xm = tx.iter().sum::<f64>() / n as f64;
    let ym = ys.iter().sum::<f64>() / n as f64;
    let sxx = tx.iter().map(|t| (t - xm).powi(2)).sum::<f64>();
    if sxx <= 0.0 {
        return Err(CalcError::DegenerateRegressionInput);
    }
    if seen.len() < 3 {
        return Err(CalcError::InsufficientPairs);
    }
    let slope = tx
        .iter()
        .zip(&ys)
        .map(|(t, y)| (t - xm) * (y - ym))
        .sum::<f64>()
        / sxx;
    let intercept = ym - slope * xm;
    let rss = tx
        .iter()
        .zip(&ys)
        .map(|(t, y)| (y - intercept - slope * t).powi(2))
        .sum::<f64>();
    let se = (rss / (n - 2) as f64 / sxx).sqrt();
    let tcrit = student_t_quantile(0.95, (n - 2) as f64)?;
    let bound = slope.abs() + tcrit * se;
    ensure_finite(&[xm, ym, sxx, slope, intercept, rss, se, tcrit, bound])?;
    let (unbounded, stable, verdict) = if bound <= 1e-12 {
        (true, None, ProtocolVerdict::Pass)
    } else {
        let hours = x.max_drift / bound;
        ensure_finite(&[hours])?;
        (
            false,
            Some(hours),
            if hours >= target {
                ProtocolVerdict::Pass
            } else {
                ProtocolVerdict::Fail
            },
        )
    };
    Ok(crate::validation::group_b::common::finish_with_warnings(
        meta,
        verdict,
        Vec::new(),
        json!({"slope":slope,"intercept":intercept,"standard_error_slope":se,"slope_bound":bound,"is_unbounded":unbounded,"estimated_stability_hours":stable,"target_hours":target,"n_measurements":n}),
    ))
}
