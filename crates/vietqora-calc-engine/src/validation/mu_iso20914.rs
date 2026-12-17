//! `CALC-013` — Ước tính Độ không đảm bảo đo Top-Down (`ISO_20914_MU`: `ISO/TS 20914:2019`).

use serde::{Deserialize, Serialize};
use serde_json::json;

use crate::validation::registry::{
    ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol, wrap_protocol_output,
};
use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum MuUnitMode {
    Absolute,
    Percent,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MuInput {
    pub unit_mode: MuUnitMode,
    #[serde(default)]
    pub cal_unit_mode: Option<MuUnitMode>,
    #[serde(default)]
    pub bias_unit_mode: Option<MuUnitMode>,
    pub u_rw: f64,
    #[serde(default)]
    pub u_cal: Option<f64>,
    #[serde(default)]
    pub expanded_u_cal: Option<f64>,
    #[serde(default)]
    pub k_cal: Option<f64>,
    #[serde(default)]
    pub u_bias: f64,
    #[serde(default = "default_k_cov")]
    pub k_cov: f64,
    #[serde(default)]
    pub concentration: Option<f64>,
    #[serde(default)]
    pub u_max: Option<f64>,
    #[serde(default)]
    pub iqc_n_points: Option<usize>,
}

fn default_k_cov() -> f64 {
    2.0
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MuResult {
    pub unit_mode: MuUnitMode,
    pub u_rw: f64,
    pub u_cal: f64,
    pub u_bias: f64,
    pub u_c: f64,
    pub expanded_u: f64,
    pub expanded_u_pct: Option<f64>,
    pub share_rw_pct: f64,
    pub share_cal_pct: f64,
    pub share_bias_pct: f64,
    pub meets_target: Option<bool>,
    pub verdict: ProtocolVerdict,
    pub flags: Vec<&'static str>,
}

/// Gộp độ không đảm bảo tái lặp dài hạn `u_Rw` qua nhiều lô IQC theo trọng số bậc tự do.
pub fn pool_u_rw_across_lots(lots: &[(usize, f64)]) -> Result<f64, CalcError> {
    if lots.is_empty() {
        return Err(CalcError::InvalidUrw);
    }
    let mut max_sd = 0.0_f64;
    let mut den = 0usize;
    for &(n, sd) in lots {
        ensure_finite(&[sd])?;
        if n < 2 || sd < 0.0 {
            return Err(CalcError::InvalidUrw);
        }
        max_sd = max_sd.max(sd);
        den = den.checked_add(n - 1).ok_or(CalcError::InvalidUrw)?;
    }
    if den == 0 || max_sd <= 0.0 {
        return Err(CalcError::InvalidUrw);
    }
    let mut scaled_num = 0.0;
    for &(n, sd) in lots {
        let r = sd / max_sd;
        scaled_num += ((n - 1) as f64) * r * r;
    }
    let pooled = max_sd * (scaled_num / (den as f64)).sqrt();
    ensure_finite(&[pooled])?;
    Ok(pooled)
}

/// `CALC-013`: Tính `u_c`, `U = k · u_c`, tỷ trọng phương sai % và kiểm đồng nhất đơn vị.
pub fn evaluate_mu(input: &MuInput) -> Result<MuResult, CalcError> {
    if input.cal_unit_mode.is_some_and(|m| m != input.unit_mode)
        || input.bias_unit_mode.is_some_and(|m| m != input.unit_mode)
    {
        return Err(CalcError::UnitMismatch);
    }
    ensure_finite(&[input.u_rw, input.u_bias, input.k_cov])?;
    if input.u_rw <= 0.0 {
        return Err(CalcError::InvalidUrw);
    }
    if input.u_bias < 0.0 {
        return Err(CalcError::InvalidUncertainty);
    }
    if input.k_cov <= 0.0 {
        return Err(CalcError::InvalidParameter("k_cov"));
    }
    if let Some(c) = input.concentration {
        ensure_finite(&[c])?;
    }
    if let Some(k) = input.k_cal {
        ensure_finite(&[k])?;
        if k <= 0.0 {
            return Err(CalcError::InvalidParameter("k_cal"));
        }
    }
    if let Some(big_u) = input.expanded_u_cal {
        ensure_finite(&[big_u])?;
        if big_u < 0.0 {
            return Err(CalcError::InvalidUncertainty);
        }
    }

    let mut flags = Vec::new();
    let u_cal = match (input.u_cal, input.expanded_u_cal) {
        (Some(u), _) => {
            ensure_finite(&[u])?;
            if u < 0.0 {
                return Err(CalcError::InvalidUncertainty);
            }
            u
        }
        (None, Some(big_u)) => big_u / input.k_cal.unwrap_or(2.0),
        (None, None) => {
            flags.push("CAL_UNCERTAINTY_UNAVAILABLE");
            0.0
        }
    };

    if input.iqc_n_points.is_some_and(|n| n < 30) {
        flags.push("SHORT_TERM_DATA_ONLY");
    }

    // Chuẩn hóa theo scale để chống underflow/overflow khi bình phương ở giá trị rất nhỏ/lớn
    let scale = input.u_rw.max(u_cal).max(input.u_bias);
    let r_rw = input.u_rw / scale;
    let r_cal = u_cal / scale;
    let r_bias = input.u_bias / scale;
    let r_tot = r_rw * r_rw + r_cal * r_cal + r_bias * r_bias;
    let u_c = scale * r_tot.sqrt();
    let expanded_u = input.k_cov * u_c;
    if !u_c.is_finite() || !expanded_u.is_finite() {
        return Err(CalcError::NonFiniteInput);
    }

    let expanded_u_pct = match input.unit_mode {
        MuUnitMode::Percent => Some(expanded_u),
        MuUnitMode::Absolute => input
            .concentration
            .filter(|c| c.abs() > 0.0)
            .map(|c| (expanded_u / c.abs()) * 100.0),
    };
    if let Some(pct) = expanded_u_pct {
        ensure_finite(&[pct])?;
    }

    let (meets_target, verdict) = match input.u_max {
        Some(limit) => {
            ensure_finite(&[limit])?;
            if limit <= 0.0 {
                return Err(CalcError::InvalidParameter("u_max"));
            }
            let ok = expanded_u <= limit;
            (
                Some(ok),
                if ok {
                    ProtocolVerdict::Pass
                } else {
                    ProtocolVerdict::Fail
                },
            )
        }
        None => (None, ProtocolVerdict::Conditional),
    };

    Ok(MuResult {
        unit_mode: input.unit_mode,
        u_rw: input.u_rw,
        u_cal,
        u_bias: input.u_bias,
        u_c,
        expanded_u,
        expanded_u_pct,
        share_rw_pct: (r_rw * r_rw / r_tot) * 100.0,
        share_cal_pct: (r_cal * r_cal / r_tot) * 100.0,
        share_bias_pct: (r_bias * r_bias / r_tot) * 100.0,
        meets_target,
        verdict,
        flags,
    })
}

/// Plugin Nhóm A #02 — `ISO_20914_MU`.
pub struct MuIso20914Protocol;

impl ValidationProtocol for MuIso20914Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "ISO_20914_MU",
            version: "1.0",
            group: ProtocolGroup::CoreA,
            name_vi: "Ước tính Độ không đảm bảo đo (ISO/TS 20914)",
            standard_ref: "ISO/TS 20914:2019 / CLSI EP29-A",
            description_vi: "Tổ hợp độ không đảm bảo chuẩn u_Rw, u_cal, u_bias và tỷ trọng phương sai.",
        }
    }

    fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
        let parsed = MuInput::deserialize(input).map_err(|_| CalcError::InvalidPayload)?;
        let res = evaluate_mu(&parsed)?;
        let metrics = serde_json::to_value(&res).map_err(|_| CalcError::InvalidPayload)?;
        let warnings = res.flags.iter().map(|&s| s.to_owned()).collect();
        Ok(wrap_protocol_output(
            &self.metadata(),
            res.verdict,
            warnings,
            metrics,
        ))
    }

    fn sample_payload(&self) -> serde_json::Value {
        json!({
            "unit_mode": "ABSOLUTE",
            "u_rw": 0.080,
            "expanded_u_cal": 0.120,
            "k_cal": 2.0,
            "u_bias": 0.0,
            "k_cov": 2.0,
            "concentration": 5.50,
            "u_max": 0.250,
            "iqc_n_points": 120
        })
    }
}
