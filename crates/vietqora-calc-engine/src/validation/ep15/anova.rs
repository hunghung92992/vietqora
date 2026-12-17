//! `CALC-009` & `CALC-010` — One-Way ANOVA & UVL/Satterthwaite df (`CLSI EP15-A3`).

use serde::{Deserialize, Serialize};

use crate::validation::stats::chi2_quantile;
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AnovaResult {
    pub k_days: usize,
    pub n_total: usize,
    pub n0: f64,
    pub grand_mean: f64,
    pub day_means: Vec<f64>,
    pub df1: usize,
    pub df2: usize,
    pub ss1: f64,
    pub ss2: f64,
    pub ms1: f64,
    pub ms2: f64,
    pub v_w: f64,
    pub v_b: f64,
    pub s_r: f64,
    pub s_b: f64,
    pub s_wl: f64,
    pub cv_r_pct: Option<f64>,
    pub cv_wl_pct: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ClaimUnit {
    Sd,
    CvPct,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum PrecisionStatus {
    Pass,
    PassUvl,
    Fail,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PrecisionClaim {
    pub unit: ClaimUnit,
    pub repeatability: f64,
    pub within_lab: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct PrecisionUvlResult {
    pub claim_r_sd: f64,
    pub claim_wl_sd: f64,
    pub df_r: usize,
    pub df_wl: usize,
    pub f_r: f64,
    pub f_wl: f64,
    pub uvl_r_sd: f64,
    pub uvl_wl_sd: f64,
    pub uvl_r_cv_pct: Option<f64>,
    pub uvl_wl_cv_pct: Option<f64>,
    pub repeatability_status: PrecisionStatus,
    pub within_lab_status: PrecisionStatus,
    pub warnings: Vec<&'static str>,
}

/// `CALC-009`: One-Way ANOVA (`CLSI EP15-A3` mục 2.3), hỗ trợ cân bằng và mất cân bằng.
pub fn one_way_anova(days: &[Vec<f64>]) -> Result<AnovaResult, CalcError> {
    let k = days.len();
    if k < 2 {
        return Err(CalcError::InsufficientAnovaDf);
    }
    let mut n_total = 0usize;
    let mut sum_n_sq = 0.0;
    let mut grand_sum = 0.0;
    let mut day_means = Vec::with_capacity(k);

    for day in days {
        if day.is_empty() {
            return Err(CalcError::InsufficientAnovaDf);
        }
        ensure_finite(day)?;
        let ni = day.len();
        n_total += ni;
        sum_n_sq += (ni as f64).powi(2);
        let s: f64 = day.iter().sum();
        grand_sum += s;
        day_means.push(s / (ni as f64));
    }

    if n_total <= k {
        return Err(CalcError::InsufficientAnovaDf);
    }

    let grand_mean = grand_sum / (n_total as f64);
    let df1 = k - 1;
    let df2 = n_total - k;

    let mut ss1 = 0.0;
    let mut ss2 = 0.0;
    for (day, &day_mean) in days.iter().zip(&day_means) {
        let ni = day.len() as f64;
        ss1 += ni * (day_mean - grand_mean).powi(2);
        for &x in day {
            ss2 += (x - day_mean).powi(2);
        }
    }

    let ms1 = ss1 / (df1 as f64);
    let ms2 = ss2 / (df2 as f64);
    let n0 = ((n_total as f64) - sum_n_sq / (n_total as f64)) / (df1 as f64);
    let v_w = ms2;
    let v_b = ((ms1 - ms2) / n0).max(0.0);
    let s_r = v_w.sqrt();
    let s_b = v_b.sqrt();
    let s_wl = (v_w + v_b).sqrt();
    ensure_finite(&[grand_mean, ss1, ss2, ms1, ms2, n0, v_w, v_b, s_r, s_b, s_wl])?;

    let (cv_r_pct, cv_wl_pct) = if grand_mean.abs() > 0.0 {
        let cr = (s_r / grand_mean.abs()) * 100.0;
        let cwl = (s_wl / grand_mean.abs()) * 100.0;
        ensure_finite(&[cr, cwl])?;
        (Some(cr), Some(cwl))
    } else {
        (None, None)
    };

    Ok(AnovaResult {
        k_days: k,
        n_total,
        n0,
        grand_mean,
        day_means,
        df1,
        df2,
        ss1,
        ss2,
        ms1,
        ms2,
        v_w,
        v_b,
        s_r,
        s_b,
        s_wl,
        cv_r_pct,
        cv_wl_pct,
    })
}

/// `CALC-010`: Tính Giới hạn Xác nhận Trên (`UVL`) & bậc tự do Satterthwaite (`df_WL`).
pub fn evaluate_precision_uvl(
    anova: &AnovaResult,
    claim: &PrecisionClaim,
    alpha: f64,
    n_sample: usize,
) -> Result<PrecisionUvlResult, CalcError> {
    ensure_finite(&[
        anova.n0,
        anova.grand_mean,
        anova.ms1,
        anova.ms2,
        anova.s_r,
        anova.s_wl,
        claim.repeatability,
        claim.within_lab,
        alpha,
    ])?;
    if anova.df1 == 0
        || anova.df2 == 0
        || anova.n0 <= 1.0
        || anova.ms1 < 0.0
        || anova.ms2 < 0.0
        || anova.s_r < 0.0
        || anova.s_wl < 0.0
    {
        return Err(CalcError::InsufficientAnovaDf);
    }
    if claim.repeatability <= 0.0 || claim.within_lab <= 0.0 {
        return Err(CalcError::InvalidClaim);
    }
    if !(0.001..0.5).contains(&alpha) {
        return Err(CalcError::InvalidParameter("alpha"));
    }
    if n_sample == 0 {
        return Err(CalcError::InvalidParameter("n_sample"));
    }

    let mut warnings = Vec::new();
    if claim.within_lab < claim.repeatability {
        warnings.push("WARNING_SWL_LT_SR");
    }

    let (claim_r_sd, claim_wl_sd) = match claim.unit {
        ClaimUnit::Sd => (claim.repeatability, claim.within_lab),
        ClaimUnit::CvPct => {
            if anova.grand_mean.abs() == 0.0 {
                return Err(CalcError::InvalidClaim);
            }
            let scale = anova.grand_mean.abs() / 100.0;
            (claim.repeatability * scale, claim.within_lab * scale)
        }
    };

    let df_r = anova.df2;
    let term2 = (anova.n0 - 1.0) * anova.ms2;
    ensure_finite(&[term2])?;
    let scale = anova.ms1.max(term2);
    let df_wl = if scale == 0.0 {
        df_r.max(1)
    } else {
        let r1 = anova.ms1 / scale;
        let r2 = term2 / scale;
        let num = (r1 + r2).powi(2);
        let den = (r1 * r1) / (anova.df1 as f64) + (r2 * r2) / (anova.df2 as f64);
        if den <= 0.0 || !num.is_finite() {
            df_r.max(1)
        } else {
            (num / den).floor().max(1.0) as usize
        }
    };

    let p = 1.0 - alpha / (n_sample as f64);
    let chi2_r = chi2_quantile(p, df_r as f64)?;
    let chi2_wl = chi2_quantile(p, df_wl as f64)?;
    let f_r = (chi2_r / (df_r as f64)).sqrt();
    let f_wl = (chi2_wl / (df_wl as f64)).sqrt();

    let uvl_r_sd = f_r * claim_r_sd;
    let uvl_wl_sd = f_wl * claim_wl_sd;
    ensure_finite(&[claim_r_sd, claim_wl_sd, f_r, f_wl, uvl_r_sd, uvl_wl_sd])?;

    let (uvl_r_cv_pct, uvl_wl_cv_pct) = if anova.grand_mean.abs() > 0.0 {
        let m = anova.grand_mean.abs();
        let ur = (uvl_r_sd / m) * 100.0;
        let uwl = (uvl_wl_sd / m) * 100.0;
        ensure_finite(&[ur, uwl])?;
        (Some(ur), Some(uwl))
    } else {
        (None, None)
    };

    Ok(PrecisionUvlResult {
        claim_r_sd,
        claim_wl_sd,
        df_r,
        df_wl,
        f_r,
        f_wl,
        uvl_r_sd,
        uvl_wl_sd,
        uvl_r_cv_pct,
        uvl_wl_cv_pct,
        repeatability_status: classify_precision(anova.s_r, claim_r_sd, uvl_r_sd),
        within_lab_status: classify_precision(anova.s_wl, claim_wl_sd, uvl_wl_sd),
        warnings,
    })
}

fn classify_precision(observed: f64, claim: f64, uvl: f64) -> PrecisionStatus {
    if observed <= claim {
        PrecisionStatus::Pass
    } else if observed <= uvl {
        PrecisionStatus::PassUvl
    } else {
        PrecisionStatus::Fail
    }
}
