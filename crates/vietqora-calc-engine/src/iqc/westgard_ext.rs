//! CALC-023 — Quy tắc xu hướng `7T` & đánh giá đa mức chéo trong cùng lượt chạy
//! (`QCLAB_MERGED_MODULES_SPECIFICATION.md`, `TV-023`).

use serde::Serialize;
use vietqora_domain::WestgardRule as R;

/// Số điểm của quy tắc `7T`.
pub const TREND_LEN: usize = 7;

/// `7T`: 7 điểm hợp lệ cuối cùng tăng **nghiêm ngặt** hoặc giảm **nghiêm ngặt**
/// (2 điểm bằng nhau ngắt xu hướng). Ít hơn 7 điểm → `false`.
pub fn trend_7t(values: &[f64]) -> bool {
    if values.len() < TREND_LEN || values.iter().any(|v| !v.is_finite()) {
        return false;
    }
    let tail = &values[values.len() - TREND_LEN..];
    let up = tail.windows(2).all(|w| w[1] > w[0]);
    let down = tail.windows(2).all(|w| w[1] < w[0]);
    up || down
}

/// Cách đánh giá `R_4s` liên mức.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum R4sMode {
    /// Cấu hình nghiêm ngặt QC Lab Manager Pro: `Zmax − Zmin ≥ 4.0` (đúng `TV-023`).
    #[default]
    RangeAtLeast4,
    /// Westgard cổ điển: `Zmax − Zmin ≥ 4.0` **và** có mức `> +2`, mức `< −2`.
    Classic,
}

/// Đánh giá liên mức cho tập `Z` của các mức trong cùng `(run_id, chain_id)`.
/// Cần ≥ 2 mức hữu hạn. Trả về `R_4s` và/hoặc `2_2s` (phạm vi `ACROSS_LEVEL`).
pub fn across_level_within_run(z_levels: &[f64], mode: R4sMode) -> Vec<R> {
    let zs: Vec<f64> = z_levels.iter().copied().filter(|z| z.is_finite()).collect();
    if zs.len() < 2 {
        return Vec::new();
    }
    let max = zs.iter().copied().fold(f64::NEG_INFINITY, f64::max);
    let min = zs.iter().copied().fold(f64::INFINITY, f64::min);
    let mut out = Vec::new();

    let above = zs.iter().filter(|&&z| z > 2.0).count();
    let below = zs.iter().filter(|&&z| z < -2.0).count();
    if above >= 2 || below >= 2 {
        out.push(R::R2_2s);
    }

    let r4s = match mode {
        R4sMode::RangeAtLeast4 => max - min >= 4.0,
        R4sMode::Classic => max - min >= 4.0 && above >= 1 && below >= 1,
    };
    if r4s {
        out.push(R::R4s);
    }
    out
}
