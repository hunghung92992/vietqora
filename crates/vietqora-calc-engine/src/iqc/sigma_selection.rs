//! CALC-024 — Chọn bộ quy tắc Westgard động theo Six Sigma (`TV-024`).

use serde::Serialize;
use vietqora_domain::WestgardRule as R;

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct RuleSelection {
    pub rules: Vec<R>,
    /// `σ < 4.0`: cảnh báo tăng tần suất QC / rà soát phương pháp.
    pub increase_qc_frequency_warning: bool,
}

pub fn select(sigma: f64) -> RuleSelection {
    let (rules, adequate) = if sigma >= 6.0 {
        (vec![R::R1_3s], true)
    } else if sigma >= 5.0 {
        (vec![R::R1_3s, R::R2_2s, R::R4s], true)
    } else if sigma >= 4.0 {
        (vec![R::R1_3s, R::R2_2s, R::R4s, R::R4_1s], true)
    } else {
        // Bộ luật phòng thủ đầy đủ — áp dụng cả khi σ không hữu hạn (an toàn).
        (
            vec![
                R::R1_3s,
                R::R2_2s,
                R::R4s,
                R::R4_1s,
                R::R10x,
                R::R8x,
                R::Trend7T,
            ],
            false,
        )
    };
    RuleSelection {
        rules,
        increase_qc_frequency_warning: !adequate,
    }
}
