//! CALC-008 — Gợi ý quy tắc Westgard & tần suất QC theo Sigma
//! (`Westgard Sigma Rules`, `CLSI C24-Ed4`; tần suất theo `BR-010`).

use serde::Serialize;
use vietqora_domain::WestgardRule as R;

/// Dưới ngưỡng này kết quả gắn cờ `PROVISIONAL`.
pub const MIN_N_STANDARD: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Confidence {
    Standard,
    Provisional,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Recommendation {
    pub rules: Vec<R>,
    /// Số mức QC mỗi lần chạy `(tối thiểu, tối đa)`.
    pub qc_levels_per_run: Option<(u8, u8)>,
    /// Số mẫu bệnh nhân tối đa giữa 2 lần QC (`BR-010`: 1000/450/200/45).
    pub max_patient_samples_between_qc: Option<u32>,
    pub frequency_note: &'static str,
    pub confidence: Confidence,
    /// `σ < 3`: phương pháp không đủ năng lực kiểm soát bằng IQC thống kê đơn thuần.
    pub method_inadequate: bool,
    /// `σ` không có → không gợi ý.
    pub missing_input: bool,
}

/// Bảng gợi ý 4 mốc `3.0 / 4.0 / 5.0 / 6.0` (so sánh trên `f64` chưa làm tròn).
///
/// Với `σ < 3` đặc tả không liệt kê bộ quy tắc riêng; hàm trả bộ nghiêm ngặt
/// nhất đã định nghĩa (nhóm `[3, 4)`) kèm `method_inadequate = true`.
pub fn recommend(sigma: Option<f64>, n_obs: usize) -> Recommendation {
    let confidence = if n_obs < MIN_N_STANDARD {
        Confidence::Provisional
    } else {
        Confidence::Standard
    };
    let Some(s) = sigma.filter(|s| s.is_finite()) else {
        return Recommendation {
            rules: Vec::new(),
            qc_levels_per_run: None,
            max_patient_samples_between_qc: None,
            frequency_note: "Thiếu chỉ số Sigma — chưa thể gợi ý quy tắc.",
            confidence,
            method_inadequate: false,
            missing_input: true,
        };
    };

    let (rules, levels, samples, note): (Vec<R>, (u8, u8), u32, &'static str) = if s >= 6.0 {
        (
            vec![R::R1_3s],
            (2, 2),
            1000,
            "Tần suất thấp: 1 lần/ca hoặc mỗi 1.000 mẫu theo đánh giá rủi ro.",
        )
    } else if s >= 5.0 {
        (
            vec![R::R1_3s, R::R2_2s, R::R4s],
            (2, 2),
            450,
            "Tần suất trung bình.",
        )
    } else if s >= 4.0 {
        (
            vec![R::R1_3s, R::R2_2s, R::R4s, R::R4_1s],
            (2, 4),
            200,
            "Tần suất cao hơn.",
        )
    } else if s >= 3.0 {
        (
            vec![R::R1_3s, R::R2_2s, R::R4s, R::R4_1s, R::R10x],
            (4, 6),
            45,
            "Cần rà soát quy trình; tăng tần suất QC.",
        )
    } else {
        (
            vec![R::R1_3s, R::R2_2s, R::R4s, R::R4_1s, R::R10x],
            (4, 6),
            45,
            "Cảnh báo: phương pháp không đủ năng lực kiểm soát bằng IQC thống kê; cần cải tiến phương pháp và tăng tối đa tần suất QC.",
        )
    };

    Recommendation {
        rules,
        qc_levels_per_run: Some(levels),
        max_patient_samples_between_qc: Some(samples),
        frequency_note: note,
        confidence,
        method_inadequate: s < 3.0,
        missing_input: false,
    }
}
