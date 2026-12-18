use crate::validation::{
    group_b::common::{check_series_len, safe_cv_pct, stats_at_least_two},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
    stats::chi2_quantile,
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    days: Vec<Vec<Vec<f64>>>,
    claim_r: Option<f64>,
    claim_wl: Option<f64>,
}

pub struct Ep05A3Protocol;

impl ValidationProtocol for Ep05A3Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP05_A3",
            version: "1.0",
            group: ProtocolGroup::ExtendedB,
            name_vi: "Độ chụm mở rộng",
            standard_ref: "CLSI EP05-A3",
            description_vi: "ANOVA lồng ngày, lượt, lặp.",
        }
    }

    fn compute(&self, value: &Value) -> Result<Value, CalcError> {
        let input: Input =
            serde_json::from_value(value.clone()).map_err(|_| CalcError::InvalidPayload)?;
        if input.days.len() < 5 {
            return Err(CalcError::InsufficientPairs);
        }
        check_series_len(input.days.len())?;
        let runs = input.days.first().map_or(0, Vec::len);
        let reps = input
            .days
            .first()
            .and_then(|day| day.first())
            .map_or(0, Vec::len);
        check_series_len(runs)?;
        check_series_len(reps)?;
        if runs < 2
            || reps < 2
            || input
                .days
                .iter()
                .any(|day| day.len() != runs || day.iter().any(|r| r.len() != reps))
        {
            return Err(CalcError::InvalidPayload);
        }
        let n = input
            .days
            .len()
            .checked_mul(runs)
            .and_then(|v| v.checked_mul(reps))
            .ok_or(CalcError::InvalidParameter("series_length"))?;
        check_series_len(n)?;
        for claim in [input.claim_r, input.claim_wl].into_iter().flatten() {
            ensure_finite(&[claim])?;
            if claim <= 0.0 {
                return Err(CalcError::InvalidClaim);
            }
        }

        let (i, j, k) = (input.days.len(), runs, reps);
        let mut all = Vec::with_capacity(n);
        let mut day_means = Vec::with_capacity(i);
        let mut run_means = Vec::with_capacity(i * j);
        let mut ss_error = 0.0;
        for day in &input.days {
            let mut dsum = 0.0;
            for run in day {
                ensure_finite(run)?;
                let (mean, _) = stats_at_least_two(run)?;
                ss_error += run.iter().map(|v| (v - mean).powi(2)).sum::<f64>();
                run_means.push(mean);
                dsum += mean;
                all.extend_from_slice(run);
            }
            day_means.push(dsum / j as f64);
        }
        let (grand_mean, _) = stats_at_least_two(&all)?;
        let run_means_by_day = run_means.chunks(j);
        let mut ss_run = 0.0;
        for (day_idx, means) in run_means_by_day.enumerate() {
            for mean in means {
                ss_run += (mean - day_means[day_idx]).powi(2);
            }
        }
        let ss_day = day_means
            .iter()
            .map(|m| (m - grand_mean).powi(2))
            .sum::<f64>();
        let df_e = (i * j * (k - 1)) as f64;
        let df_run = (i * (j - 1)) as f64;
        let df_day = (i - 1) as f64;
        let ms_e = ss_error / df_e;
        let ms_run = k as f64 * ss_run / df_run;
        let ms_day = (j * k) as f64 * ss_day / df_day;
        let v_r = ms_e;
        let v_run = ((ms_run - ms_e) / k as f64).max(0.0);
        let v_day = ((ms_day - ms_run) / (j * k) as f64).max(0.0);
        let v_wl = v_r + v_run + v_day;
        let (a1, a2, a3) = (
            1.0 / (j * k) as f64,
            (j - 1) as f64 / (j * k) as f64,
            (k - 1) as f64 / k as f64,
        );
        let comb = a1 * ms_day + a2 * ms_run + a3 * ms_e;
        let denominator = (a1 * ms_day).powi(2) / df_day
            + (a2 * ms_run).powi(2) / df_run
            + (a3 * ms_e).powi(2) / df_e;
        let df_wl = if denominator <= 0.0 {
            df_e
        } else {
            comb.powi(2) / denominator
        };
        ensure_finite(&[
            ss_error,
            ss_run,
            ss_day,
            ms_e,
            ms_run,
            ms_day,
            v_r,
            v_run,
            v_day,
            v_wl,
            comb,
            denominator,
            df_wl,
        ])?;
        let (s_r, s_run, s_day, s_wl) = (v_r.sqrt(), v_run.sqrt(), v_day.sqrt(), v_wl.sqrt());
        let chi_e_lo = chi2_quantile(0.025, df_e)?;
        let chi_e_hi = chi2_quantile(0.975, df_e)?;
        let chi_w_lo = chi2_quantile(0.025, df_wl)?;
        let chi_w_hi = chi2_quantile(0.975, df_wl)?;
        let ci_s_r = [
            s_r * (df_e / chi_e_hi).sqrt(),
            s_r * (df_e / chi_e_lo).sqrt(),
        ];
        let ci_s_wl = [
            s_wl * (df_wl / chi_w_hi).sqrt(),
            s_wl * (df_wl / chi_w_lo).sqrt(),
        ];
        ensure_finite(&[
            grand_mean, ms_e, ms_run, ms_day, s_r, s_run, s_day, s_wl, df_wl, ci_s_r[0], ci_s_r[1],
            ci_s_wl[0], ci_s_wl[1],
        ])?;
        let cv_r = safe_cv_pct(s_r, grand_mean)?;
        let cv_wl = safe_cv_pct(s_wl, grand_mean)?;
        let verdict =
            if input.claim_r.is_some_and(|c| s_r > c) || input.claim_wl.is_some_and(|c| s_wl > c) {
                ProtocolVerdict::Fail
            } else {
                ProtocolVerdict::Pass
            };
        Ok(crate::validation::group_b::common::finish_with_warnings(
            &self.metadata(),
            verdict,
            Vec::new(),
            json!({
                "mean":grand_mean,"s_r":s_r,"s_run":s_run,"s_day":s_day,"s_wl":s_wl,
                "cv_r_pct":cv_r,"cv_wl_pct":cv_wl,"df_error":df_e,"df_run":df_run,"df_day":df_day,"df_satterthwaite":df_wl,
                "ci95_s_r":ci_s_r,"ci95_s_wl":ci_s_wl
            }),
        ))
    }

    fn sample_payload(&self) -> Value {
        json!({"days":(0..5).map(|d|(0..2).map(|r|(0..2).map(|q|100.0+d as f64*0.1+r as f64*0.03+q as f64*0.02).collect::<Vec<_>>()).collect::<Vec<_>>()).collect::<Vec<_>>(),"claim_r":1.0,"claim_wl":2.0})
    }
}
