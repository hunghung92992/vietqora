use crate::validation::{
    group_c::common::{check_series_len, finish_with_warnings, safe_cv_pct, stats_at_least_two},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};
use std::collections::BTreeSet;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    ntc_positive_count: u64,
    standard_curve: Vec<Standard>,
    ct_replicates: Vec<f64>,
    lod_hits: u64,
    lod_total: u64,
    #[serde(default)]
    max_sd_ct: Option<f64>,
    #[serde(default)]
    max_cv_ct_pct: Option<f64>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Standard {
    log10_copies: f64,
    ct_values: Vec<f64>,
}
pub struct Mm03Protocol;

impl ValidationProtocol for Mm03Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "REAGENT_MM03_PCR",
            version: "1.0",
            group: ProtocolGroup::ReagentC,
            name_vi: "Sinh phẩm PCR",
            standard_ref: "CLSI MM03 / EP17",
            description_vi: "NTC, đường chuẩn, độ lặp Ct và LoD.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        check_series_len(x.standard_curve.len())?;
        if x.standard_curve.len() < 4 {
            return Err(CalcError::InsufficientPairs);
        }
        if x.lod_total == 0 {
            return Err(CalcError::InvalidParameter("lod_total"));
        }
        if x.lod_hits > x.lod_total {
            return Err(CalcError::InvalidParameter("lod_hits"));
        }
        if x.ct_replicates.len() < 2 {
            return Err(CalcError::InsufficientPairs);
        }
        check_series_len(x.ct_replicates.len())?;
        ensure_finite(&x.ct_replicates)?;
        if x.ct_replicates.iter().any(|ct| *ct <= 0.0) {
            return Err(CalcError::InvalidParameter("ct_value"));
        }
        for limit in [x.max_sd_ct, x.max_cv_ct_pct].into_iter().flatten() {
            ensure_finite(&[limit])?;
            if limit <= 0.0 {
                return Err(CalcError::InvalidParameter("ct_repeatability_limit"));
            }
        }
        let mut xs = Vec::new();
        let mut ys = Vec::new();
        let mut unique_levels = BTreeSet::new();
        for standard in x.standard_curve {
            ensure_finite(&[standard.log10_copies])?;
            if standard.ct_values.is_empty() {
                return Err(CalcError::MissingSampleValue);
            }
            check_series_len(standard.ct_values.len())?;
            ensure_finite(&standard.ct_values)?;
            if standard.ct_values.iter().any(|ct| *ct <= 0.0) {
                return Err(CalcError::InvalidParameter("ct_value"));
            }
            unique_levels.insert(if standard.log10_copies == 0.0 {
                0
            } else {
                standard.log10_copies.to_bits()
            });
            check_series_len(xs.len().saturating_add(standard.ct_values.len()))?;
            for ct in standard.ct_values {
                xs.push(standard.log10_copies);
                ys.push(ct);
            }
        }
        let total_points = xs
            .len()
            .checked_add(x.ct_replicates.len())
            .ok_or(CalcError::InvalidParameter("series_length"))?;
        check_series_len(total_points)?;
        if unique_levels.len() < 4 {
            return Err(CalcError::InsufficientPairs);
        }
        check_series_len(xs.len())?;
        let n = xs.len();
        let xm = xs.iter().sum::<f64>() / n as f64;
        let ym = ys.iter().sum::<f64>() / n as f64;
        let sxx = xs.iter().map(|xv| (xv - xm).powi(2)).sum::<f64>();
        let syy = ys.iter().map(|yv| (yv - ym).powi(2)).sum::<f64>();
        if sxx <= 0.0 {
            return Err(CalcError::DegenerateRegressionInput);
        }
        let sxy = xs
            .iter()
            .zip(&ys)
            .map(|(xv, yv)| (xv - xm) * (yv - ym))
            .sum::<f64>();
        let slope = sxy / sxx;
        let intercept = ym - slope * xm;
        let r_squared = if syy <= 0.0 {
            0.0
        } else {
            (sxy * sxy / (sxx * syy)).clamp(0.0, 1.0)
        };
        let efficiency = if slope >= -1e-6 {
            None
        } else {
            let value = (10.0_f64.powf(-1.0 / slope) - 1.0) * 100.0;
            ensure_finite(&[value])?;
            Some(value)
        };
        let (mean_ct, sd_ct) = stats_at_least_two(&x.ct_replicates)?;
        let cv_ct_pct = safe_cv_pct(sd_ct, mean_ct)?;
        let lod_hit_rate_pct = x.lod_hits as f64 / x.lod_total as f64 * 100.0;
        ensure_finite(&[
            slope,
            intercept,
            r_squared,
            mean_ct,
            sd_ct,
            lod_hit_rate_pct,
        ])?;
        if let Some(cv) = cv_ct_pct {
            ensure_finite(&[cv])?;
        }
        let repeatability_pass = x.max_sd_ct.is_none_or(|max| sd_ct <= max)
            && x.max_cv_ct_pct
                .is_none_or(|max| cv_ct_pct.is_some_and(|cv| cv <= max));
        let efficiency_pass = efficiency.is_some_and(|e| (90.0..=110.0).contains(&e));
        let other_pass = x.ntc_positive_count == 0
            && efficiency_pass
            && r_squared >= 0.98
            && lod_hit_rate_pct >= 95.0
            && repeatability_pass;
        let mut warnings = Vec::new();
        if efficiency.is_none() {
            warnings.push("INVALID_PCR_SLOPE".to_owned());
        }
        if x.lod_total < 20 {
            warnings.push("LOD_TOTAL_UNDER_20".to_owned());
        }
        let verdict = if !other_pass {
            ProtocolVerdict::Fail
        } else if x.lod_total < 20 {
            ProtocolVerdict::Conditional
        } else {
            ProtocolVerdict::Pass
        };
        Ok(finish_with_warnings(
            &self.metadata(),
            verdict,
            warnings,
            json!({"slope":slope,"intercept":intercept,"efficiency_pct":efficiency,"r_squared":r_squared,"mean_ct":mean_ct,"sd_ct":sd_ct,"cv_ct_pct":cv_ct_pct,"lod_hit_rate_pct":lod_hit_rate_pct,"lod_total":x.lod_total,"ntc_positive_count":x.ntc_positive_count,"repeatability_pass":repeatability_pass}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"ntc_positive_count":0,"standard_curve":[{"log10_copies":1.0,"ct_values":[35.96,36.02]},{"log10_copies":2.0,"ct_values":[32.64,32.58]},{"log10_copies":3.0,"ct_values":[29.32,29.37]},{"log10_copies":4.0,"ct_values":[26.00,25.96]}],"ct_replicates":[29.0,29.08,28.96,29.04],"lod_hits":20,"lod_total":20,"max_sd_ct":0.2,"max_cv_ct_pct":1.0})
    }
}
