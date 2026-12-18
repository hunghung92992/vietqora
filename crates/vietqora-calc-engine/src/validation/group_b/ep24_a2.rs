use crate::validation::{
    group_b::common::check_series_len,
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
    stats::norm_inv,
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    diseased: Vec<f64>,
    non_diseased: Vec<f64>,
    higher_is_positive: bool,
    min_auc: f64,
}
pub struct Ep24Protocol;
#[derive(Clone, Copy)]
struct Obs {
    value: f64,
    diseased: bool,
}
impl ValidationProtocol for Ep24Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "EP24_A2",
            version: "1.0",
            group: ProtocolGroup::ExtendedB,
            name_vi: "Đường cong ROC",
            standard_ref: "CLSI EP24-A2",
            description_vi: "ROC, AUC, ngưỡng Youden và sai số chuẩn DeLong.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        let nd = x.diseased.len();
        let nn = x.non_diseased.len();
        if nd < 5 || nn < 5 {
            return Err(CalcError::InsufficientPairs);
        }
        check_series_len(
            nd.checked_add(nn)
                .ok_or(CalcError::InvalidParameter("series_length"))?,
        )?;
        ensure_finite(&x.diseased)?;
        ensure_finite(&x.non_diseased)?;
        ensure_finite(&[x.min_auc])?;
        if x.min_auc <= 0.0 || x.min_auc > 1.0 {
            return Err(CalcError::InvalidParameter("min_auc"));
        }
        let mut all = Vec::with_capacity(nd + nn);
        all.extend(x.diseased.iter().map(|&value| Obs {
            value,
            diseased: true,
        }));
        all.extend(x.non_diseased.iter().map(|&value| Obs {
            value,
            diseased: false,
        }));
        all.sort_by(|a, b| {
            let order = a.value.total_cmp(&b.value);
            if x.higher_is_positive {
                order.reverse()
            } else {
                order
            }
        });
        let mut curve = vec![
            json!({"threshold":null,"sensitivity":0.0,"specificity":1.0,"fpr":0.0,"youden_j":0.0}),
        ];
        let mut curve_coords = vec![(0.0f64, 0.0f64)];
        let (mut tp, mut fp) = (0usize, 0usize);
        let (mut auc, mut best_j, mut best_t) = (0.0f64, -1.0f64, all[0].value);
        let (mut prev_tpr, mut prev_fpr) = (0.0f64, 0.0f64);
        let mut groups: Vec<(f64, f64, f64, f64, f64)> = Vec::new();
        let mut start = 0;
        while start < all.len() {
            let mut end = start + 1;
            while end < all.len() && all[end].value == all[start].value {
                end += 1;
            }
            let group = &all[start..end];
            let pos = group.iter().filter(|o| o.diseased).count();
            let neg = group.len() - pos;
            tp += pos;
            fp += neg;
            let tpr = tp as f64 / nd as f64;
            let fpr = fp as f64 / nn as f64;
            ensure_finite(&[tpr, fpr])?;
            auc += (fpr - prev_fpr) * (tpr + prev_tpr) * 0.5;
            let j = tpr - fpr;
            ensure_finite(&[j, auc])?;
            if j > best_j {
                best_j = j;
                best_t = all[start].value;
            }
            groups.push((all[start].value, tpr, 1.0 - fpr, fpr, j));
            curve_coords.push((fpr, tpr));
            prev_tpr = tpr;
            prev_fpr = fpr;
            start = end;
        }
        curve_coords.push((1.0, 1.0));
        curve.extend(groups.iter().map(|(t,s,sp,f,j)|json!({"threshold":t,"sensitivity":s,"specificity":sp,"fpr":f,"youden_j":j})));
        curve.push(
            json!({"threshold":null,"sensitivity":1.0,"specificity":0.0,"fpr":1.0,"youden_j":0.0}),
        );
        let mut auc_trapezoid = 0.0;
        for pair in curve_coords.windows(2) {
            auc_trapezoid += (pair[1].0 - pair[0].0) * (pair[1].1 + pair[0].1) * 0.5;
        }
        ensure_finite(&[auc_trapezoid])?;
        auc = auc_trapezoid;
        let mut groups_ranked = Vec::new();
        let (mut pos_before, mut neg_before) = (0usize, 0usize);
        let mut start = 0usize;
        while start < all.len() {
            let mut end = start + 1;
            while end < all.len() && all[end].value == all[start].value {
                end += 1;
            }
            let group = &all[start..end];
            let pos = group.iter().filter(|o| o.diseased).count();
            let neg = group.len() - pos;
            let pos_place = (nn as f64 - neg_before as f64 - neg as f64 * 0.5) / nn as f64;
            let neg_place = (pos_before as f64 + pos as f64 * 0.5) / nd as f64;
            groups_ranked.push((pos, neg, pos_place, neg_place));
            pos_before += pos;
            neg_before += neg;
            start = end;
        }
        let sum_pos = groups_ranked.iter().map(|g| g.0 as f64 * g.2).sum::<f64>();
        let sum_pos_sq = groups_ranked
            .iter()
            .map(|g| g.0 as f64 * g.2 * g.2)
            .sum::<f64>();
        let sum_neg = groups_ranked.iter().map(|g| g.1 as f64 * g.3).sum::<f64>();
        let sum_neg_sq = groups_ranked
            .iter()
            .map(|g| g.1 as f64 * g.3 * g.3)
            .sum::<f64>();
        let var_pos = ((sum_pos_sq - sum_pos * sum_pos / nd as f64) / (nd - 1) as f64).max(0.0);
        let var_neg = ((sum_neg_sq - sum_neg * sum_neg / nn as f64) / (nn - 1) as f64).max(0.0);
        let se = (var_pos / nd as f64 + var_neg / nn as f64).sqrt();
        let z = norm_inv(0.975)?;
        let ci = [(auc - z * se).max(0.0), (auc + z * se).min(1.0)];
        ensure_finite(&[auc, se, ci[0], ci[1], best_j, best_t])?;
        let warnings = if auc == 1.0 {
            vec!["PERFECT_SEPARATION_DEGENERATE_SE".to_owned()]
        } else {
            Vec::new()
        };
        let verdict = if ci[0] >= x.min_auc {
            ProtocolVerdict::Pass
        } else if auc >= x.min_auc {
            ProtocolVerdict::Conditional
        } else {
            ProtocolVerdict::Fail
        };
        let original_len = curve.len();
        if curve.len() > 500 {
            curve = downsample(curve, &groups, best_t, best_j);
        }
        Ok(crate::validation::group_b::common::finish_with_warnings(
            &self.metadata(),
            verdict,
            warnings,
            json!({"auc":auc,"se_auc":se,"ci95":ci,"optimal_threshold":best_t,"optimal_youden_j":best_j,"points_original":original_len,"points":curve}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"diseased":[4.0,5.0,6.0,7.0,8.0,9.0],"non_diseased":[0.0,1.0,2.0,3.0,4.0,5.0],"higher_is_positive":true,"min_auc":0.75})
    }
}

fn downsample(
    points: Vec<Value>,
    groups: &[(f64, f64, f64, f64, f64)],
    best_t: f64,
    best_j: f64,
) -> Vec<Value> {
    let len = points.len();
    let mut mandatory = vec![0, len - 1];
    if let Some(i) = groups.iter().position(|g| g.0 == best_t) {
        mandatory.push(i + 1);
    }
    if let Some(i) = groups.iter().position(|g| g.4 == best_j) {
        mandatory.push(i + 1);
    }
    mandatory.sort_unstable();
    mandatory.dedup();
    let capacity = 250usize.saturating_sub(mandatory.len());
    let mut indices = mandatory.clone();
    if capacity == 1 {
        indices.push((len - 1) / 2);
    } else if capacity > 1 {
        indices.extend((0..capacity).map(|i| i * (len - 1) / (capacity - 1)));
    }
    indices.sort_unstable();
    indices.dedup();
    indices
        .into_iter()
        .take(250)
        .filter_map(|i| points.get(i).cloned())
        .collect()
}
