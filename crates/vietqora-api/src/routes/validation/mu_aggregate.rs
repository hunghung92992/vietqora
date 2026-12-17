//! Thuật toán tổng hợp thuần túy cho `u_Rw` (IQC) & `u_bias` (EQA `<> VOID`) theo `ISO/TS 20914`.

use std::collections::BTreeMap;

use chrono::NaiveDate;
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use vietqora_calc_engine::iqc::descriptive;
use vietqora_calc_engine::validation::mu_iso20914::pool_u_rw_across_lots;

pub(super) type IqcPullRow = (Uuid, String, i16, f64);
pub(super) type EqaPullRow = (
    Uuid,
    Uuid,
    String,
    String,
    String,
    String,
    Option<Uuid>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
);

#[derive(Debug, Serialize)]
pub struct IqcLotGroupDto {
    pub qc_lot_id: Uuid,
    pub lot_number: String,
    pub level_no: i16,
    pub n: usize,
    pub mean: Option<f64>,
    pub sd: Option<f64>,
    pub cv_pct: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct EqaBiasSourceDto {
    pub result_id: Uuid,
    pub round_id: Uuid,
    pub round_code: String,
    pub phase: String,
    pub sample_code: String,
    pub peer_tier: String,
    pub equipment_id: Option<Uuid>,
    pub lab_value: Option<f64>,
    pub reference_value: Option<f64>,
    pub bias_abs: Option<f64>,
    pub bias_pct: Option<f64>,
    pub u_bias: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct MuPullResponse {
    pub dossier_id: Uuid,
    pub test_id: Uuid,
    pub equipment_id: Option<Uuid>,
    pub from_date: NaiveDate,
    pub to_date: NaiveDate,
    pub unit_mode: String,
    pub u_rw: Option<f64>,
    pub u_rw_abs: Option<f64>,
    pub u_rw_pct: Option<f64>,
    pub iqc_n_points: usize,
    pub iqc_groups: Vec<IqcLotGroupDto>,
    pub u_bias: f64,
    pub u_bias_abs: f64,
    pub u_bias_pct: f64,
    pub eqa_n_points: usize,
    pub eqa_sources: Vec<EqaBiasSourceDto>,
    pub excluded_void_eqa_rounds: bool,
    pub warnings: Vec<&'static str>,
    pub suggested_mu_input: Value,
}

pub(super) fn aggregate_iqc(
    rows: &[IqcPullRow],
) -> (Vec<IqcLotGroupDto>, usize, Option<f64>, Option<f64>) {
    let mut grouped: BTreeMap<(Uuid, String, i16), Vec<f64>> = BTreeMap::new();
    let mut total_n = 0usize;
    for (lot_id, lot_number, level_no, val) in rows {
        if val.is_finite() {
            grouped
                .entry((*lot_id, lot_number.clone(), *level_no))
                .or_default()
                .push(*val);
            total_n += 1;
        }
    }

    let mut groups = Vec::with_capacity(grouped.len());
    let mut abs_lots = Vec::new();
    let mut pct_lots = Vec::new();
    for ((qc_lot_id, lot_number, level_no), vals) in grouped {
        let desc = descriptive::describe(&vals);
        if desc.n >= 2 {
            // Bao gồm cả lô có sd == 0.0 để bảo toàn bậc tự do mẫu số khi gộp nhiều lô
            if let Some(sd) = desc.sd.filter(|v| v.is_finite() && *v >= 0.0) {
                abs_lots.push((desc.n, sd));
            }
            if let Some(cv) = desc.cv_pct.filter(|v| v.is_finite() && *v >= 0.0) {
                pct_lots.push((desc.n, cv));
            }
        }
        groups.push(IqcLotGroupDto {
            qc_lot_id,
            lot_number,
            level_no,
            n: desc.n,
            mean: desc.mean.filter(|v| v.is_finite()),
            sd: desc.sd.filter(|v| v.is_finite()),
            cv_pct: desc.cv_pct.filter(|v| v.is_finite()),
        });
    }

    let u_rw_abs = pool_u_rw_across_lots(&abs_lots)
        .ok()
        .filter(|v| v.is_finite());
    let u_rw_pct = pool_u_rw_across_lots(&pct_lots)
        .ok()
        .filter(|v| v.is_finite());
    (groups, total_n, u_rw_abs, u_rw_pct)
}

/// RMS có chuẩn hóa `max_abs` chống tràn `f64::INFINITY` trên giá trị rất lớn/nhỏ.
fn scaled_rms(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let max_abs = values
        .iter()
        .filter(|v| v.is_finite())
        .map(|v| v.abs())
        .fold(0.0_f64, f64::max);
    if max_abs == 0.0 || !max_abs.is_finite() {
        return 0.0;
    }
    let scaled_sq: f64 = values
        .iter()
        .filter(|v| v.is_finite())
        .map(|v| {
            let r = v / max_abs;
            r * r
        })
        .sum();
    let res = max_abs * (scaled_sq / (values.len() as f64)).sqrt();
    if res.is_finite() { res } else { 0.0 }
}

/// Tổng hợp `u_bias` từng dòng EQA (kết hợp đồng nhất dòng có `u_bias` tường minh và dòng tính từ `bias`/`u_ref`).
pub(super) fn aggregate_eqa(rows: &[EqaPullRow]) -> (Vec<EqaBiasSourceDto>, usize, f64, f64, bool) {
    let mut sources = Vec::with_capacity(rows.len());
    let mut row_u_abs = Vec::new();
    let mut row_u_pct = Vec::new();
    let mut has_unassigned_equipment = false;

    for r in rows {
        let ref_val = r.9.or(r.8).filter(|v| v.is_finite());
        let lab_val = r.7.filter(|v| v.is_finite());
        let bias_abs = match (lab_val, ref_val) {
            (Some(l), Some(rf)) => Some(l - rf).filter(|v| v.is_finite()),
            _ => None,
        };
        let bias_pct =
            r.10.filter(|v| v.is_finite())
                .or_else(|| match (bias_abs, ref_val) {
                    (Some(b), Some(rf)) if rf.abs() > 0.0 => {
                        Some((b / rf) * 100.0).filter(|v| v.is_finite())
                    }
                    _ => None,
                });
        let u_bias_col = r.11.filter(|v| v.is_finite() && *v >= 0.0);
        let u_cre = r.12.or(r.13).filter(|v| v.is_finite() && *v >= 0.0);

        let per_row_abs = u_bias_col.or_else(|| {
            bias_abs
                .map(|b| b.hypot(u_cre.unwrap_or(0.0)))
                .filter(|v| v.is_finite())
        });
        let per_row_pct = u_bias_col
            .and_then(|ub| {
                ref_val
                    .filter(|rf| rf.abs() > 0.0)
                    .map(|rf| (ub / rf.abs()) * 100.0)
                    .filter(|v| v.is_finite())
            })
            .or_else(|| {
                let u_cre_pct = u_cre
                    .and_then(|uc| {
                        ref_val
                            .filter(|rf| rf.abs() > 0.0)
                            .map(|rf| (uc / rf.abs()) * 100.0)
                            .filter(|v| v.is_finite())
                    })
                    .unwrap_or(0.0);
                bias_pct
                    .map(|bp| bp.hypot(u_cre_pct))
                    .filter(|v| v.is_finite())
            });

        if per_row_abs.is_none() && per_row_pct.is_none() {
            continue;
        }
        if r.6.is_none() {
            has_unassigned_equipment = true;
        }
        if let Some(v) = per_row_abs {
            row_u_abs.push(v);
        }
        if let Some(v) = per_row_pct {
            row_u_pct.push(v);
        }

        sources.push(EqaBiasSourceDto {
            result_id: r.0,
            round_id: r.1,
            round_code: r.2.clone(),
            phase: r.3.clone(),
            sample_code: r.4.clone(),
            peer_tier: r.5.clone(),
            equipment_id: r.6,
            lab_value: lab_val,
            reference_value: ref_val,
            bias_abs,
            bias_pct,
            u_bias: u_bias_col.or(per_row_abs),
        });
    }

    let valid_count = sources.len();
    (
        sources,
        valid_count,
        scaled_rms(&row_u_abs),
        scaled_rms(&row_u_pct),
        has_unassigned_equipment,
    )
}
