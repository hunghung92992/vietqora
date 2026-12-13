//! CALC-029 — Quy tắc theo dõi chuỗi `SDI`/`Z-score` EQA (`XN.QTQL.016-BM.01` mục 5.3.6).
//!
//! Bảy quy tắc theo dõi trên chuỗi `SDI` (= `Z-score`) của một chuỗi EQA:
//!
//! | Quy tắc | Điều kiện kích hoạt |
//! | --- | --- |
//! | 1 | 1 mẫu vượt `±3` (`\|z\| > 3`) |
//! | 2 | 2 trong 3 mẫu liên tiếp cùng bên `≥ ±2` |
//! | 3 | 4 trong 5 mẫu liên tiếp cùng bên `≥ ±1` |
//! | 4 | 6 mẫu liên tiếp tăng hoặc giảm đơn điệu (nghiêm ngặt) |
//! | 5 | 9 mẫu liên tiếp cùng một bên đường trung tâm (`z > 0` hoặc `z < 0`) |
//! | 6 | 8 mẫu (2 mức QC) hoặc 10 mẫu (3 mức QC) phân bố cả hai bên, không điểm nào nằm trong `[-1, 1]` |
//! | 7 | 14 mẫu liên tiếp xen kẽ tăng–giảm (7 cặp luân phiên) |
//!
//! Mọi so sánh thực hiện trên `f64` chưa làm tròn; chuỗi chứa giá trị không hữu hạn
//! trả lỗi miền [`CalcError::NonFiniteInput`] thay vì báo động.

use serde::Serialize;

use crate::CalcError;

/// Số mức QC của chuỗi EQA — quyết định cửa sổ của Quy tắc 6.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum QcLevels {
    /// Chuỗi 2 mức: Quy tắc 6 xét 8 mẫu liên tiếp.
    #[default]
    Two,
    /// Chuỗi 3 mức: Quy tắc 6 xét 10 mẫu liên tiếp.
    Three,
}

impl QcLevels {
    /// Số mẫu liên tiếp của Quy tắc 6.
    pub const fn split_window(self) -> usize {
        match self {
            Self::Two => 8,
            Self::Three => 10,
        }
    }
}

/// Danh mục 7 quy tắc theo dõi chuỗi EQA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize)]
pub enum TrendRule {
    /// Quy tắc 1 — 1 mẫu vượt `±3`.
    #[serde(rename = "1_3s")]
    Rule1Above3,
    /// Quy tắc 2 — 2 trong 3 mẫu liên tiếp cùng bên `≥ ±2`.
    #[serde(rename = "2of3_2s")]
    Rule2TwoOfThree2s,
    /// Quy tắc 3 — 4 trong 5 mẫu liên tiếp cùng bên `≥ ±1`.
    #[serde(rename = "4of5_1s")]
    Rule3FourOfFive1s,
    /// Quy tắc 4 — 6 mẫu liên tiếp tăng hoặc giảm đơn điệu.
    #[serde(rename = "6T")]
    Rule4Trend6,
    /// Quy tắc 5 — 9 mẫu liên tiếp cùng một bên đường trung tâm.
    #[serde(rename = "9_x")]
    Rule5NineX,
    /// Quy tắc 6 — 8/10 mẫu liên tiếp phân bố cả hai bên, không điểm nào trong `[-1, 1]`.
    #[serde(rename = "8x_10x")]
    Rule6Split,
    /// Quy tắc 7 — 14 mẫu liên tiếp xen kẽ tăng–giảm.
    #[serde(rename = "14T_alt")]
    Rule7Alternating14,
}

impl TrendRule {
    /// Mã quy tắc ổn định để hiển thị và lưu trữ.
    pub const fn code(self) -> &'static str {
        match self {
            Self::Rule1Above3 => "1_3s",
            Self::Rule2TwoOfThree2s => "2of3_2s",
            Self::Rule3FourOfFive1s => "4of5_1s",
            Self::Rule4Trend6 => "6T",
            Self::Rule5NineX => "9_x",
            Self::Rule6Split => "8x_10x",
            Self::Rule7Alternating14 => "14T_alt",
        }
    }
}

/// Cấu hình đánh giá chuỗi xu hướng EQA.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TrendConfig {
    /// Số mức QC của chuỗi (ảnh hưởng cửa sổ Quy tắc 6).
    pub qc_levels: QcLevels,
}

/// Một quy tắc được kích hoạt kèm cửa sổ mẫu đã kích hoạt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrendHit {
    /// Quy tắc được kích hoạt.
    pub rule: TrendRule,
    /// Chỉ số mẫu đầu của cửa sổ kích hoạt (không chỉ số tuyệt đối trong chuỗi).
    pub from_index: usize,
    /// Chỉ số mẫu cuối của cửa sổ kích hoạt.
    pub to_index: usize,
}

/// Quy tắc 1 — 1 mẫu vượt `±3` (`|z| > 3`).
pub fn rule1_above_3(values: &[f64]) -> bool {
    rule1_hit(values).is_some()
}

/// Quy tắc 2 — 2 trong 3 mẫu liên tiếp cùng bên `≥ ±2`.
pub fn rule2_two_of_three_2s(values: &[f64]) -> bool {
    rule2_hit(values).is_some()
}

/// Quy tắc 3 — 4 trong 5 mẫu liên tiếp cùng bên `≥ ±1`.
pub fn rule3_four_of_five_1s(values: &[f64]) -> bool {
    rule3_hit(values).is_some()
}

/// Quy tắc 4 — 6 mẫu liên tiếp tăng hoặc giảm đơn điệu (nghiêm ngặt).
pub fn rule4_trend_6(values: &[f64]) -> bool {
    rule4_hit(values).is_some()
}

/// Quy tắc 5 — 9 mẫu liên tiếp cùng một bên đường trung tâm.
pub fn rule5_nine_x(values: &[f64]) -> bool {
    rule5_hit(values).is_some()
}

/// Quy tắc 6 — 8 mẫu (2 mức) hoặc 10 mẫu (3 mức) phân bố cả hai bên trung tâm,
/// không điểm nào nằm trong `[-1, 1]`.
pub fn rule6_split(values: &[f64], qc_levels: QcLevels) -> bool {
    rule6_hit(values, qc_levels).is_some()
}

/// Quy tắc 7 — 14 mẫu liên tiếp xen kẽ tăng–giảm (7 cặp luân phiên).
pub fn rule7_alternating_14(values: &[f64]) -> bool {
    rule7_hit(values).is_some()
}

/// Đánh giá toàn bộ 7 quy tắc trên một chuỗi `SDI`; trả về các quy tắc bị kích hoạt
/// cùng cửa sổ mẫu tương ứng, theo thứ tự Quy tắc 1 → 7.
pub fn evaluate_trend(values: &[f64], cfg: &TrendConfig) -> Result<Vec<TrendHit>, CalcError> {
    crate::ensure_finite(values)?;
    let candidates = [
        (TrendRule::Rule1Above3, rule1_hit(values)),
        (TrendRule::Rule2TwoOfThree2s, rule2_hit(values)),
        (TrendRule::Rule3FourOfFive1s, rule3_hit(values)),
        (TrendRule::Rule4Trend6, rule4_hit(values)),
        (TrendRule::Rule5NineX, rule5_hit(values)),
        (TrendRule::Rule6Split, rule6_hit(values, cfg.qc_levels)),
        (TrendRule::Rule7Alternating14, rule7_hit(values)),
    ];
    Ok(candidates
        .into_iter()
        .filter_map(|(rule, hit)| {
            hit.map(|(from_index, to_index)| TrendHit {
                rule,
                from_index,
                to_index,
            })
        })
        .collect())
}

fn rule1_hit(values: &[f64]) -> Option<(usize, usize)> {
    values
        .iter()
        .position(|z| z.abs() > 3.0)
        .map(|index| (index, index))
}

fn rule2_hit(values: &[f64]) -> Option<(usize, usize)> {
    values.windows(3).enumerate().find_map(|(index, window)| {
        let above = window.iter().filter(|&&z| z >= 2.0).count();
        let below = window.iter().filter(|&&z| z <= -2.0).count();
        (above >= 2 || below >= 2).then_some((index, index + 2))
    })
}

fn rule3_hit(values: &[f64]) -> Option<(usize, usize)> {
    values.windows(5).enumerate().find_map(|(index, window)| {
        let above = window.iter().filter(|&&z| z >= 1.0).count();
        let below = window.iter().filter(|&&z| z <= -1.0).count();
        (above >= 4 || below >= 4).then_some((index, index + 4))
    })
}

fn rule4_hit(values: &[f64]) -> Option<(usize, usize)> {
    values.windows(6).enumerate().find_map(|(index, window)| {
        let up = window.windows(2).all(|pair| pair[1] > pair[0]);
        let down = window.windows(2).all(|pair| pair[1] < pair[0]);
        (up || down).then_some((index, index + 5))
    })
}

fn rule5_hit(values: &[f64]) -> Option<(usize, usize)> {
    values.windows(9).enumerate().find_map(|(index, window)| {
        let above = window.iter().all(|&z| z > 0.0);
        let below = window.iter().all(|&z| z < 0.0);
        (above || below).then_some((index, index + 8))
    })
}

fn rule6_hit(values: &[f64], qc_levels: QcLevels) -> Option<(usize, usize)> {
    let size = qc_levels.split_window();
    values
        .windows(size)
        .enumerate()
        .find_map(|(index, window)| {
            let above = window.iter().filter(|&&z| z > 0.0).count();
            let below = window.iter().filter(|&&z| z < 0.0).count();
            let outside = window.iter().all(|&z| z.abs() > 1.0);
            (above > 0 && below > 0 && outside).then_some((index, index + size - 1))
        })
}

fn rule7_hit(values: &[f64]) -> Option<(usize, usize)> {
    values.windows(14).enumerate().find_map(|(index, window)| {
        let alternating = window
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .collect::<Vec<f64>>()
            .windows(2)
            .all(|pair| (pair[0] > 0.0 && pair[1] < 0.0) || (pair[0] < 0.0 && pair[1] > 0.0));
        alternating.then_some((index, index + 13))
    })
}
