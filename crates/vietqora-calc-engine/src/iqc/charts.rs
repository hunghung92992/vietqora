//! CALC-026 — Dữ liệu biểu đồ `Youden Plot` & `OPSpecs Chart`.
//! (Hiển thị thực hiện ở `web/` bằng Apache ECharts; ở đây chỉ tính toán.)

use serde::Serialize;

use crate::iqc::sigma::{SigmaTier, sigma_metric};
use crate::iqc::sigma_rules::{self, Recommendation};
use crate::{CalcError, ensure_finite};

// ------------------------------------------------------------- Youden

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct YoudenPoint {
    /// `Z` của Mức 1.
    pub x: f64,
    /// `Z` của Mức 2.
    pub y: f64,
    /// Nằm trong hộp `[-2, +2]²` (biên tính là trong).
    pub within_2sd: bool,
    /// Nằm trong hộp `[-3, +3]²`.
    pub within_3sd: bool,
    /// Khoảng cách có dấu tới đường 45° `(y − x)/√2`: lớn → sai số ngẫu nhiên,
    /// nhỏ nhưng xa gốc → sai số hệ thống.
    pub diagonal_distance: f64,
}

/// Mỗi lượt chạy có đủ 2 mức `(Z_L1, Z_L2)` → 1 điểm. Cặp không hữu hạn bị bỏ.
pub fn youden_points(pairs: &[(f64, f64)]) -> Vec<YoudenPoint> {
    pairs
        .iter()
        .filter(|(x, y)| x.is_finite() && y.is_finite())
        .map(|&(x, y)| YoudenPoint {
            x,
            y,
            within_2sd: x.abs() <= 2.0 && y.abs() <= 2.0,
            within_3sd: x.abs() <= 3.0 && y.abs() <= 3.0,
            diagonal_distance: (y - x) / std::f64::consts::SQRT_2,
        })
        .collect()
}

// ------------------------------------------------------------- OPSpecs

/// Đường giới hạn vận hành `|Bias%| = TEa% − m·CV%` tại một giá trị `CV%`.
pub fn opspecs_bias_limit(tea_pct: f64, m: f64, cv_pct: f64) -> f64 {
    tea_pct - m * cv_pct
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct OpSpecsEvaluation {
    /// Điểm vận hành `(CV%, |Bias%|)`.
    pub cv_pct: f64,
    pub bias_abs_pct: f64,
    pub sigma: f64,
    pub tier: SigmaTier,
    /// `|Bias%|` tối đa trên đường 6-Sigma tại `CV%` hiện tại.
    pub bias_limit_at_6_sigma: f64,
    pub within_6_sigma: bool,
    /// Trục hoành `0 .. TEa%/2`, trục tung `0 .. TEa%`.
    pub axis_cv_max: f64,
    pub axis_bias_max: f64,
    /// Gợi ý quy tắc & số mức QC (CALC-008).
    pub recommendation: Recommendation,
}

pub fn opspecs_evaluate(
    tea_pct: f64,
    bias_pct: f64,
    cv_pct: f64,
) -> Result<OpSpecsEvaluation, CalcError> {
    ensure_finite(&[tea_pct, bias_pct, cv_pct])?;
    if tea_pct <= 0.0 {
        return Err(CalcError::InvalidParameter("tea_pct"));
    }
    let metric = sigma_metric(Some(tea_pct), bias_pct, Some(cv_pct))?;
    let bias_abs = bias_pct.abs();
    let limit6 = opspecs_bias_limit(tea_pct, 6.0, cv_pct);
    Ok(OpSpecsEvaluation {
        cv_pct,
        bias_abs_pct: bias_abs,
        sigma: metric.sigma,
        tier: metric.tier,
        bias_limit_at_6_sigma: limit6,
        within_6_sigma: bias_abs <= limit6,
        axis_cv_max: tea_pct / 2.0,
        axis_bias_max: tea_pct,
        recommendation: sigma_rules::recommend(Some(metric.sigma), sigma_rules::MIN_N_STANDARD),
    })
}
