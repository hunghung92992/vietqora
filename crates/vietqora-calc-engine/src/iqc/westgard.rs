//! CALC-003 — Động cơ đánh giá đa quy tắc Westgard (đủ 12 quy tắc, D-05 / `BR-010`).
//!
//! **Đầu vào:** chuỗi điểm của một `chain_id`, đã sắp theo thời gian
//! `(run_date, run_index)`; các điểm cùng lượt chạy phải đứng liền nhau và có
//! cùng `run_key`.
//!
//! **Quy tắc nội-mức** (cửa sổ theo từng `level_no`, bỏ qua điểm bị loại,
//! ngắt khi đổi lô nếu `reset_on_lot_change`), mọi so sánh là bất đẳng thức
//! nghiêm ngặt trên `sdi` chưa làm tròn:
//! - `1_2s` (cảnh báo): `|z| > 2`
//! - `1_3s`: `|z| > 3`
//! - `2_2s`: 2 điểm liên tiếp cùng phía vượt 2SD
//! - `2of3_2s`: điểm hiện tại vượt 2SD và ≥ 2 trong 3 điểm gần nhất vượt 2SD cùng phía
//! - `3_1s` / `4_1s`: 3 / 4 điểm liên tiếp cùng phía vượt 1SD
//! - `6_x`, `8_x`, `9_x`, `10_x`, `12_x`: N điểm liên tiếp cùng một phía đường trung bình
//!   (`z = 0` ngắt chuỗi)
//!
//! **Quy tắc liên mức trong cùng lượt chạy:**
//! - `R_4s` (luôn xét, cần ≥ 2 mức): một mức `z > +2`, mức khác `z < −2`, `|Δ| > 4`
//! - `2_2s` liên mức (chỉ khi `ScopeMode::WithinAndCrossLevel`): 2 mức cùng vượt 2SD cùng phía
//!
//! Định nghĩa `2of3_2s`, `3_1s`, `6_x`, `8_x`, `9_x`, `12_x` theo Westgard công khai
//! (tài liệu gốc chỉ liệt kê tên — xem `IMPLEMENTATION_PLAN.md §7.2`).

use std::collections::HashMap;

use serde::Serialize;
use vietqora_domain::{RuleSeverity, WestgardRule as R};

/// Một điểm đo QC đã quy đổi `SDI`.
#[derive(Debug, Clone, PartialEq)]
pub struct QcPoint {
    /// Khóa lượt chạy đơn điệu tăng theo `(run_date, run_index)`.
    pub run_key: u64,
    pub level_no: u8,
    /// Định danh lô QC (để ngắt cửa sổ khi đổi lô).
    pub lot_key: String,
    pub sdi: f64,
    /// `is_excluded_from_stats`.
    pub excluded: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ScopeMode {
    /// Mặc định: xét nội-mức và liên mức trong cùng lượt chạy.
    #[default]
    WithinAndCrossLevel,
    /// Chỉ xét nội-mức cho `2_2s` (`R_4s` vốn là quy tắc liên mức nên vẫn xét).
    WithinLevelOnly,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WestgardConfig {
    pub enabled_rules: Vec<R>,
    pub scope_mode: ScopeMode,
    pub reset_on_lot_change: bool,
}

impl Default for WestgardConfig {
    fn default() -> Self {
        Self {
            enabled_rules: R::STANDARD_12.to_vec(),
            scope_mode: ScopeMode::default(),
            reset_on_lot_change: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Default, Serialize)]
pub struct PointEvaluation {
    pub warnings: Vec<R>,
    pub rejections: Vec<R>,
    /// Quy tắc được kích hoạt nhờ đánh giá liên mức (`scope = ACROSS_LEVEL`).
    pub across_level: Vec<R>,
    /// `rejections` không rỗng.
    pub stop_release_required: bool,
}

/// Số điểm lịch sử tối đa cần giữ cho mỗi mức (quy tắc dài nhất là `12_x`).
const MAX_WINDOW: usize = 12;

/// Đánh giá toàn chuỗi; trả về một [`PointEvaluation`] cho mỗi điểm đầu vào
/// (điểm bị loại hoặc không hữu hạn nhận kết quả rỗng).
pub fn evaluate(points: &[QcPoint], cfg: &WestgardConfig) -> Vec<PointEvaluation> {
    let enabled = |r: R| cfg.enabled_rules.contains(&r);
    let mut hits: Vec<Vec<(R, bool)>> = vec![Vec::new(); points.len()];
    let mut history: HashMap<u8, (Option<&str>, Vec<f64>)> = HashMap::new();
    let usable = |p: &QcPoint| !p.excluded && p.sdi.is_finite();

    let mut start = 0;
    while start < points.len() {
        let run = points[start].run_key;
        let mut end = start;
        while end < points.len() && points[end].run_key == run {
            end += 1;
        }

        // 1) Nội-mức
        for idx in start..end {
            let p = &points[idx];
            if !usable(p) {
                continue;
            }
            let (lot, window) = history.entry(p.level_no).or_insert((None, Vec::new()));
            if cfg.reset_on_lot_change && lot.is_some_and(|l| l != p.lot_key) {
                window.clear();
            }
            *lot = Some(p.lot_key.as_str());
            window.push(p.sdi);
            if window.len() > MAX_WINDOW {
                window.remove(0);
            }
            for rule in within_level_rules(window) {
                if enabled(rule) {
                    hits[idx].push((rule, false));
                }
            }
        }

        // 2) Liên mức trong cùng lượt chạy
        let members: Vec<usize> = (start..end).filter(|&i| usable(&points[i])).collect();
        for (ai, &a) in members.iter().enumerate() {
            for &b in &members[ai + 1..] {
                if points[a].level_no == points[b].level_no {
                    continue;
                }
                let (za, zb) = (points[a].sdi, points[b].sdi);
                if enabled(R::R4s) && classic_r4s(za, zb) {
                    hits[a].push((R::R4s, true));
                    hits[b].push((R::R4s, true));
                }
                if cfg.scope_mode == ScopeMode::WithinAndCrossLevel
                    && enabled(R::R2_2s)
                    && ((za > 2.0 && zb > 2.0) || (za < -2.0 && zb < -2.0))
                {
                    hits[a].push((R::R2_2s, true));
                    hits[b].push((R::R2_2s, true));
                }
            }
        }
        start = end;
    }

    hits.into_iter().map(finalize).collect()
}

fn finalize(mut h: Vec<(R, bool)>) -> PointEvaluation {
    h.sort();
    let mut rules: Vec<R> = h.iter().map(|(r, _)| *r).collect();
    rules.dedup();
    let mut across: Vec<R> = h.iter().filter(|(_, x)| *x).map(|(r, _)| *r).collect();
    across.dedup();
    let (warnings, rejections): (Vec<R>, Vec<R>) = rules
        .into_iter()
        .partition(|r| r.severity() == RuleSeverity::Warning);
    PointEvaluation {
        stop_release_required: !rejections.is_empty(),
        warnings,
        rejections,
        across_level: across,
    }
}

/// `R_4s` cổ điển: một điểm `> +2`, điểm kia `< −2`, chênh lệch `> 4`.
fn classic_r4s(za: f64, zb: f64) -> bool {
    ((za > 2.0 && zb < -2.0) || (za < -2.0 && zb > 2.0)) && (za - zb).abs() > 4.0
}

/// `n` điểm cuối cùng đều `> thr` hoặc đều `< −thr`.
fn last_n_same_side(w: &[f64], n: usize, thr: f64) -> bool {
    if w.len() < n {
        return false;
    }
    let tail = &w[w.len() - n..];
    tail.iter().all(|&z| z > thr) || tail.iter().all(|&z| z < -thr)
}

/// Các quy tắc nội-mức thỏa mãn tại điểm cuối của `w`.
fn within_level_rules(w: &[f64]) -> Vec<R> {
    let Some(&z) = w.last() else {
        return Vec::new();
    };
    let mut out = Vec::new();
    if z.abs() > 2.0 {
        out.push(R::R1_2s);
    }
    if z.abs() > 3.0 {
        out.push(R::R1_3s);
    }
    if last_n_same_side(w, 2, 2.0) {
        out.push(R::R2_2s);
    }
    if z.abs() > 2.0 {
        let tail = &w[w.len().saturating_sub(3)..];
        let same_side = tail
            .iter()
            .filter(|&&t| if z > 0.0 { t > 2.0 } else { t < -2.0 })
            .count();
        if same_side >= 2 {
            out.push(R::R2of3_2s);
        }
    }
    if last_n_same_side(w, 3, 1.0) {
        out.push(R::R3_1s);
    }
    if last_n_same_side(w, 4, 1.0) {
        out.push(R::R4_1s);
    }
    for rule in [R::R6x, R::R8x, R::R9x, R::R10x, R::R12x] {
        if let Some(n) = rule.mean_run_length()
            && last_n_same_side(w, n, 0.0)
        {
            out.push(rule);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_breaks_mean_runs() {
        let mut w = vec![0.5; 9];
        w.push(0.0);
        w.push(0.5);
        assert!(!within_level_rules(&w).contains(&R::R6x));
    }

    #[test]
    fn across_level_flags_are_reported() {
        let pts = [
            QcPoint {
                run_key: 1,
                level_no: 1,
                lot_key: "A".into(),
                sdi: 2.2,
                excluded: false,
            },
            QcPoint {
                run_key: 1,
                level_no: 2,
                lot_key: "A".into(),
                sdi: -2.1,
                excluded: false,
            },
        ];
        let out = evaluate(&pts, &WestgardConfig::default());
        assert_eq!(out[0].across_level, vec![R::R4s]);
        assert!(out[0].stop_release_required);
    }

    #[test]
    fn different_runs_do_not_trigger_r4s() {
        let pts = [
            QcPoint {
                run_key: 1,
                level_no: 1,
                lot_key: "A".into(),
                sdi: 2.2,
                excluded: false,
            },
            QcPoint {
                run_key: 2,
                level_no: 2,
                lot_key: "A".into(),
                sdi: -2.1,
                excluded: false,
            },
        ];
        let out = evaluate(&pts, &WestgardConfig::default());
        assert!(!out[1].rejections.contains(&R::R4s));
    }
}
