use crate::validation::{
    group_b::common::{check_series_len, safe_cv_pct, stats_at_least_two},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
    stats::student_t_quantile,
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    days: Vec<[f64; 10]>,
    low: f64,
    mid: f64,
    high: f64,
    allowable_bias: f64,
}
pub struct Ep10Protocol;
const PATTERN: [usize; 10] = [1, 2, 0, 1, 1, 0, 0, 2, 2, 1];
type Matrix = [[f64; 6]; 6];

impl ValidationProtocol for Ep10Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP10_A3",
            version: "1.0",
            group: ProtocolGroup::ExtendedB,
            name_vi: "Đánh giá sơ bộ nhanh",
            standard_ref: "CLSI EP10-A3",
            description_vi: "Đánh giá sơ bộ hồi quy đa biến trong tối đa 50 ngày.",
        }
    }
    fn compute(&self, value: &Value) -> Result<Value, CalcError> {
        let input: Input =
            serde_json::from_value(value.clone()).map_err(|_| CalcError::InvalidPayload)?;
        let d = input.days.len();
        if !(5..=50).contains(&d) {
            return Err(CalcError::InsufficientPairs);
        }
        check_series_len(d * 9)?;
        ensure_finite(&[input.low, input.mid, input.high, input.allowable_bias])?;
        if !(input.low < input.mid && input.mid < input.high) || input.allowable_bias <= 0.0 {
            return Err(CalcError::InvalidParameter(
                "concentration_or_allowable_bias",
            ));
        }
        ensure_finite(&input.days.iter().flatten().copied().collect::<Vec<_>>())?;
        let levels = [input.low, input.mid, input.high];
        let mut observations: [Vec<f64>; 3] = std::array::from_fn(|_| Vec::new());
        let mut xtx = [[0.0; 6]; 6];
        let mut xty = [0.0; 6];
        let n = d * 9;
        for (day_idx, day) in input.days.iter().enumerate() {
            for p in 1..10 {
                let x = levels[PATTERN[p]];
                let previous = levels[PATTERN[p - 1]];
                let y = day[p];
                observations[PATTERN[p]].push(y);
                let row = [
                    1.0,
                    x - input.mid,
                    (x - input.mid).powi(2),
                    previous - input.mid,
                    p as f64 - 5.0,
                    day_idx as f64 - (d as f64 - 1.0) / 2.0,
                ];
                let response = y - x;
                for a in 0..6 {
                    xty[a] += row[a] * response;
                    for b in 0..6 {
                        xtx[a][b] += row[a] * row[b];
                    }
                }
            }
        }
        for row in &xtx {
            ensure_finite(row)?;
        }
        ensure_finite(&xty)?;
        let (beta, inverse) = solve(xtx, xty)?;
        let mut residual_ss = 0.0;
        for (day_idx, day) in input.days.iter().enumerate() {
            for p in 1..10 {
                let x = levels[PATTERN[p]];
                let previous = levels[PATTERN[p - 1]];
                let row = [
                    1.0,
                    x - input.mid,
                    (x - input.mid).powi(2),
                    previous - input.mid,
                    p as f64 - 5.0,
                    day_idx as f64 - (d as f64 - 1.0) / 2.0,
                ];
                let predicted = row.iter().zip(beta).map(|(a, b)| a * b).sum::<f64>();
                residual_ss += (day[p] - x - predicted).powi(2);
            }
        }
        let df = (n - 6) as f64;
        let mse = residual_ss / df;
        let tcrit = student_t_quantile(0.975, df)?;
        let mut coefficients = Vec::new();
        for idx in 0..6 {
            let se = (mse * inverse[idx][idx].max(0.0)).sqrt();
            let t_stat = if se > f64::EPSILON {
                Some(beta[idx] / se)
            } else {
                None
            };
            ensure_finite(&[beta[idx], se])?;
            if let Some(t) = t_stat {
                ensure_finite(&[t])?;
            }
            coefficients.push(json!({"estimate":beta[idx],"standard_error":se,"t_stat":t_stat}));
        }
        let mut stats = Vec::new();
        let mut fail_components = Vec::new();
        for (idx, name) in ["low", "mid", "high"].into_iter().enumerate() {
            let (mean, sd) = stats_at_least_two(&observations[idx])?;
            let bias = mean - levels[idx];
            ensure_finite(&[mean, bias, sd])?;
            let cv = safe_cv_pct(sd, mean)?;
            if bias.abs() > input.allowable_bias {
                fail_components.push(format!("bias_{name}"));
            }
            stats.push(json!({"level":name,"mean":mean,"bias":bias,"sd_total":sd,"cv_pct":cv}));
        }
        let max_deviation = (input.mid - input.low).max(input.high - input.mid);
        let nonlinear = (beta[2] * max_deviation.powi(2)).abs();
        let carryover = beta[3].abs() * max_deviation;
        let drift = beta[4].abs() * 4.0 + beta[5].abs() * (d as f64 - 1.0) / 2.0;
        let slope = 1.0 + beta[1];
        for (name, val) in [
            ("nonlinearity", nonlinear),
            ("carryover", carryover),
            ("drift", drift),
        ] {
            if val > input.allowable_bias {
                fail_components.push(name.to_owned());
            }
        }
        ensure_finite(&[residual_ss, mse, tcrit, nonlinear, carryover, drift, slope])?;
        let verdict = if fail_components.is_empty() {
            ProtocolVerdict::Pass
        } else {
            ProtocolVerdict::Fail
        };
        let warnings = fail_components
            .iter()
            .map(|s| format!("ALLOWABLE_BIAS_EXCEEDED_{s}"))
            .collect();
        Ok(crate::validation::group_b::common::finish_with_warnings(
            &self.metadata(),
            verdict,
            warnings,
            json!({"n":n,"df":df,"level_statistics":stats,"coefficients":{"intercept":coefficients[0],"slope_deviation":coefficients[1],"slope":slope,"nonlinearity":coefficients[2],"carryover":coefficients[3],"within_day_drift":coefficients[4],"day_to_day_drift":coefficients[5]},"effects":{"nonlinearity":nonlinear,"carryover":carryover,"drift":drift},"residual_sd":mse.sqrt(),"t_critical_95":tcrit}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"days":(0..9).map(|d|(0..10).map(|p|{let levels=[90.0,100.0,110.0]; let x=levels[PATTERN[p]]; if p==0 {x} else {x+0.08*((d*7+p*3)%11) as f64/10.0-0.04}}).collect::<Vec<_>>()).collect::<Vec<_>>(),"low":90.0,"mid":100.0,"high":110.0,"allowable_bias":5.0})
    }
}

fn solve(mut a: Matrix, mut b: [f64; 6]) -> Result<([f64; 6], Matrix), CalcError> {
    for row in &a {
        ensure_finite(row)?;
    }
    ensure_finite(&b)?;
    let scale = a.iter().flatten().map(|v| v.abs()).fold(0.0_f64, f64::max);
    if !scale.is_finite() || scale <= 0.0 {
        return Err(CalcError::DegenerateRegressionInput);
    }
    let pivot_tolerance = scale * f64::EPSILON * 6.0;
    let mut inv = [[0.0; 6]; 6];
    for (i, row) in inv.iter_mut().enumerate() {
        row[i] = 1.0;
    }
    for col in 0..6 {
        let pivot = (col..6)
            .max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))
            .ok_or(CalcError::DegenerateRegressionInput)?;
        if a[pivot][col].abs() <= pivot_tolerance {
            return Err(CalcError::DegenerateRegressionInput);
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        inv.swap(col, pivot);
        let divisor = a[col][col];
        for j in 0..6 {
            a[col][j] /= divisor;
            inv[col][j] /= divisor;
        }
        b[col] /= divisor;
        for row in 0..6 {
            if row != col {
                let factor = a[row][col];
                for j in 0..6 {
                    a[row][j] -= factor * a[col][j];
                    inv[row][j] -= factor * inv[col][j];
                }
                b[row] -= factor * b[col];
            }
        }
    }
    ensure_finite(&b)?;
    for row in &inv {
        ensure_finite(row)?;
    }
    Ok((b, inv))
}
