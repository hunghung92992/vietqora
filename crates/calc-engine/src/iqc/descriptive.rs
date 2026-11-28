//! CALC-004 — Thống kê mô tả kỳ dài hạn (`N`, `TB`, `SD` mẫu ddof = 1, `CV%`).
//!
//! Theo giả định chốt `Q-017`: hàm nhận tập điểm của **một** `(chuỗi, mức, lô)`
//! đã lọc `exclude_from_stats = false`; việc gộp đa lô (nếu có) do tầng gọi
//! quyết định và gắn cờ `POOLED`.

use serde::Serialize;

/// Ngưỡng khuyến nghị `CLSI C24`: tối thiểu 20 điểm.
pub const MIN_RECOMMENDED_N: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Serialize)]
pub struct Descriptive {
    pub n: usize,
    pub mean: Option<f64>,
    /// `None` khi `n < 2` (`INSUFFICIENT_DATA_N_LT_2`).
    pub sd: Option<f64>,
    /// `None` khi `n < 2` hoặc `mean == 0`.
    pub cv_pct: Option<f64>,
    /// `n < 20`.
    pub low_n_warning: bool,
    /// `n < 2`.
    pub insufficient_data: bool,
}

/// Thống kê mẫu không chệch. Giá trị không hữu hạn bị bỏ qua.
pub fn describe(values: &[f64]) -> Descriptive {
    let xs: Vec<f64> = values.iter().copied().filter(|v| v.is_finite()).collect();
    let n = xs.len();
    let mean = (n > 0).then(|| xs.iter().sum::<f64>() / n as f64);
    let sd = match (n >= 2, mean) {
        (true, Some(m)) => {
            let ss: f64 = xs.iter().map(|x| (x - m).powi(2)).sum();
            Some((ss / (n as f64 - 1.0)).sqrt())
        }
        _ => None,
    };
    let cv_pct = match (sd, mean) {
        (Some(s), Some(m)) if m != 0.0 => Some(s / m.abs() * 100.0),
        _ => None,
    };
    Descriptive {
        n,
        mean,
        sd,
        cv_pct,
        low_n_warning: n < MIN_RECOMMENDED_N,
        insufficient_data: n < 2,
    }
}
