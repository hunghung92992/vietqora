//! Danh mục mã quy tắc Westgard (`WEB_SPEC.md v3.0-RS §3.4`, `BR-010`).
//!
//! 12 quy tắc chuẩn: `1_2s` (cảnh báo) + 11 quy tắc từ chối
//! `1_3s`, `2_2s`, `R_4s`, `2of3_2s`, `3_1s`, `4_1s`, `6_x`, `8_x`, `9_x`, `10_x`, `12_x`;
//! cộng quy tắc xu hướng mở rộng `7T` (`CALC-023`).
//! Mã chuỗi dùng làm giá trị `iqc_violations.rule_code` (`VARCHAR(16)`).

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum WestgardRule {
    #[serde(rename = "1_2s")]
    R1_2s,
    #[serde(rename = "1_3s")]
    R1_3s,
    #[serde(rename = "2_2s")]
    R2_2s,
    #[serde(rename = "R_4s")]
    R4s,
    #[serde(rename = "2of3_2s")]
    R2of3_2s,
    #[serde(rename = "3_1s")]
    R3_1s,
    #[serde(rename = "4_1s")]
    R4_1s,
    #[serde(rename = "6_x")]
    R6x,
    #[serde(rename = "8_x")]
    R8x,
    #[serde(rename = "9_x")]
    R9x,
    #[serde(rename = "10_x")]
    R10x,
    #[serde(rename = "12_x")]
    R12x,
    /// Xu hướng 7 điểm tăng/giảm liên tiếp (`CALC-023`).
    #[serde(rename = "7T")]
    Trend7T,
}

/// Mức độ vi phạm (`iqc_violations.severity`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RuleSeverity {
    Warning,
    Rejection,
}

/// Phạm vi đánh giá (`iqc_violations.scope`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum RuleScope {
    WithinLevel,
    AcrossLevel,
}

impl WestgardRule {
    /// Đủ 12 quy tắc chuẩn theo thứ tự hiển thị (không gồm `7T`).
    pub const STANDARD_12: [WestgardRule; 12] = [
        Self::R1_2s,
        Self::R1_3s,
        Self::R2_2s,
        Self::R4s,
        Self::R2of3_2s,
        Self::R3_1s,
        Self::R4_1s,
        Self::R6x,
        Self::R8x,
        Self::R9x,
        Self::R10x,
        Self::R12x,
    ];

    /// 12 quy tắc + `7T` — toàn bộ giá trị hợp lệ của `rule_code`.
    pub const ALL: [WestgardRule; 13] = [
        Self::R1_2s,
        Self::R1_3s,
        Self::R2_2s,
        Self::R4s,
        Self::R2of3_2s,
        Self::R3_1s,
        Self::R4_1s,
        Self::R6x,
        Self::R8x,
        Self::R9x,
        Self::R10x,
        Self::R12x,
        Self::Trend7T,
    ];

    /// Bộ 6 quy tắc MVP được mô tả công thức trong `CALC-003`.
    pub const MVP_6: [WestgardRule; 6] = [
        Self::R1_2s,
        Self::R1_3s,
        Self::R2_2s,
        Self::R4s,
        Self::R4_1s,
        Self::R10x,
    ];

    pub const fn code(self) -> &'static str {
        match self {
            Self::R1_2s => "1_2s",
            Self::R1_3s => "1_3s",
            Self::R2_2s => "2_2s",
            Self::R4s => "R_4s",
            Self::R2of3_2s => "2of3_2s",
            Self::R3_1s => "3_1s",
            Self::R4_1s => "4_1s",
            Self::R6x => "6_x",
            Self::R8x => "8_x",
            Self::R9x => "9_x",
            Self::R10x => "10_x",
            Self::R12x => "12_x",
            Self::Trend7T => "7T",
        }
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|r| r.code() == code)
    }

    /// `1_2s` là cảnh báo; mọi quy tắc khác là từ chối.
    pub const fn severity(self) -> RuleSeverity {
        match self {
            Self::R1_2s => RuleSeverity::Warning,
            _ => RuleSeverity::Rejection,
        }
    }

    /// Số điểm liên tiếp cùng phía đường trung bình với các quy tắc `N_x`.
    pub const fn mean_run_length(self) -> Option<usize> {
        match self {
            Self::R6x => Some(6),
            Self::R8x => Some(8),
            Self::R9x => Some(9),
            Self::R10x => Some(10),
            Self::R12x => Some(12),
            _ => None,
        }
    }
}

impl std::fmt::Display for WestgardRule {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.code())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn has_twelve_standard_rules_plus_7t() {
        assert_eq!(WestgardRule::STANDARD_12.len(), 12);
        assert_eq!(WestgardRule::ALL.len(), 13);
        let codes: Vec<_> = WestgardRule::STANDARD_12.iter().map(|r| r.code()).collect();
        assert_eq!(
            codes,
            [
                "1_2s", "1_3s", "2_2s", "R_4s", "2of3_2s", "3_1s", "4_1s", "6_x", "8_x", "9_x",
                "10_x", "12_x"
            ]
        );
    }

    #[test]
    fn codes_fit_varchar16_and_roundtrip() {
        for r in WestgardRule::ALL {
            assert!(r.code().len() <= 16);
            assert_eq!(WestgardRule::from_code(r.code()), Some(r));
            let json = serde_json::to_string(&r).unwrap();
            assert_eq!(json, format!("\"{}\"", r.code()));
        }
    }

    #[test]
    fn only_1_2s_is_warning() {
        for r in WestgardRule::ALL {
            let expect = if r == WestgardRule::R1_2s {
                RuleSeverity::Warning
            } else {
                RuleSeverity::Rejection
            };
            assert_eq!(r.severity(), expect);
        }
    }
}
