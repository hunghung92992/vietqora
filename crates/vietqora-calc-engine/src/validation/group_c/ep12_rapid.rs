use crate::validation::{
    group_c::common::finish_with_warnings,
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
    stats::wilson_ci_pct,
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    tp: u64,
    fp: u64,
    #[serde(rename = "fn")]
    fn_: u64,
    tn: u64,
    invalid_count: u64,
    min_ppa: f64,
    min_npa: f64,
    max_invalid_rate: f64,
}
pub struct ReagentEp12Protocol;

impl ValidationProtocol for ReagentEp12Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "REAGENT_EP12_RAPID",
            version: "1.0",
            group: ProtocolGroup::ReagentC,
            name_vi: "Nghiệm thu test nhanh",
            standard_ref: "CLSI EP12",
            description_vi: "PPA/NPA/OPA với Wilson 95%, Kappa và tỷ lệ invalid.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        ensure_finite(&[x.min_ppa, x.min_npa, x.max_invalid_rate])?;
        if !(0.0..=100.0).contains(&x.min_ppa)
            || !(0.0..=100.0).contains(&x.min_npa)
            || !(0.0..=100.0).contains(&x.max_invalid_rate)
        {
            return Err(CalcError::InvalidParameter("acceptance_threshold"));
        }
        let add = |a: u64, b: u64| {
            a.checked_add(b)
                .ok_or(CalcError::InvalidParameter("overflow"))
        };
        let pden = add(x.tp, x.fn_)?;
        let nden = add(x.tn, x.fp)?;
        let total = add(pden, nden)?;
        let total_with_invalid = add(total, x.invalid_count)?;
        let concordant = add(x.tp, x.tn)?;
        let predp = add(x.tp, x.fp)?;
        let predn = add(x.fn_, x.tn)?;
        if pden == 0 || nden == 0 || total == 0 {
            return Err(CalcError::ZeroClassDenominator);
        }
        let nf = total as f64;
        let ppa = x.tp as f64 / pden as f64;
        let npa = x.tn as f64 / nden as f64;
        let po = concordant as f64 / nf;
        let pe = (predp as f64 * pden as f64 + predn as f64 * nden as f64) / (nf * nf);
        let invalid_rate_pct = x.invalid_count as f64 / total_with_invalid as f64 * 100.0;
        let ci = [
            wilson_ci_pct(x.tp, pden, 1.96)?,
            wilson_ci_pct(x.tn, nden, 1.96)?,
            wilson_ci_pct(concordant, total, 1.96)?,
        ];
        let mut warnings = Vec::new();
        let (kappa, se_kappa) = if (1.0 - pe).abs() <= 1e-12 {
            warnings.push("UNDEFINED_KAPPA_ZERO_VARIANCE".to_owned());
            (None, None)
        } else {
            let kappa = (po - pe) / (1.0 - pe);
            let p11 = x.tp as f64 / nf;
            let p12 = x.fp as f64 / nf;
            let p21 = x.fn_ as f64 / nf;
            let p22 = x.tn as f64 / nf;
            let r1 = predp as f64 / nf;
            let r2 = predn as f64 / nf;
            let c1 = pden as f64 / nf;
            let c2 = nden as f64 / nf;
            let one_minus = 1.0 - kappa;
            let a = p11 * (1.0 - (r1 + c1) * one_minus).powi(2)
                + p22 * (1.0 - (r2 + c2) * one_minus).powi(2);
            let b = one_minus.powi(2) * (p12 * (c1 + r2).powi(2) + p21 * (c2 + r1).powi(2));
            let c = (kappa - pe * one_minus).powi(2);
            (
                Some(kappa),
                Some((0.0_f64.max(a + b - c)).sqrt() / ((1.0 - pe) * nf.sqrt())),
            )
        };
        let values = [ppa * 100.0, npa * 100.0, po * 100.0, pe, invalid_rate_pct];
        ensure_finite(&values)?;
        ensure_finite(&[ci[0].0, ci[0].1, ci[1].0, ci[1].1, ci[2].0, ci[2].1])?;
        if let Some(k) = kappa {
            ensure_finite(&[k])?;
        }
        if let Some(se) = se_kappa {
            ensure_finite(&[se])?;
        }
        let point_pass = ppa * 100.0 >= x.min_ppa
            && npa * 100.0 >= x.min_npa
            && invalid_rate_pct <= x.max_invalid_rate;
        let ci_pass = ci[0].0 >= x.min_ppa && ci[1].0 >= x.min_npa;
        let verdict = if !point_pass {
            ProtocolVerdict::Fail
        } else if ci_pass {
            ProtocolVerdict::Pass
        } else {
            warnings.push("WILSON_CI_LOWER_BELOW_THRESHOLD".to_owned());
            ProtocolVerdict::Conditional
        };
        Ok(finish_with_warnings(
            &self.metadata(),
            verdict,
            warnings,
            json!({"ppa_pct":values[0],"npa_pct":values[1],"opa_pct":values[2],"wilson_ci_pct":ci,"kappa":kappa,"se_kappa":se_kappa,"invalid_rate_pct":invalid_rate_pct}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"tp":48,"fp":2,"fn":2,"tn":48,"invalid_count":1,"min_ppa":85.0,"min_npa":85.0,"max_invalid_rate":5.0})
    }
}
