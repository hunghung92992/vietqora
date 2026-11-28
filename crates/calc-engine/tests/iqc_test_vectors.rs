//! Test vector đối chiếu tài liệu gốc cho nhóm IQC.
//!
//! Nguồn:
//! - `docs/reference/Requirements/IQC_MVP_REQUIREMENTS_AND_CALC_SPEC.md` §D (CALC-001..008)
//! - `docs/reference/Requirements/QCLAB_MERGED_MODULES_SPECIFICATION.md` §4 (TV-023..026)
//! - `docs/reference/Requirements/FUNCTION_AND_RULE_CATALOG.md` `BR-010` (12 quy tắc Westgard)

use vietqora_calc_engine::CalcError;
use vietqora_calc_engine::iqc::{
    bias, charts, cusum, descriptive, limits, sdi, sigma, sigma_rules, sigma_selection,
    total_error, westgard, westgard_ext,
};
use vietqora_calc_engine::rounding::round_half_up;
use vietqora_shared::WestgardRule as R;

const EPS: f64 = 1e-6;

fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= EPS
}

macro_rules! assert_close {
    ($a:expr, $b:expr) => {{
        let (a, b): (f64, f64) = ($a, $b);
        assert!(close(a, b), "{} != {} (|Δ| = {:e})", a, b, (a - b).abs());
    }};
}

// ---------------------------------------------------------------- làm tròn
#[test]
fn rounding_half_up_display() {
    assert_close!(round_half_up(4.475, 2), 4.48); // TV CALC-006 hiển thị 4.48
    assert_close!(round_half_up(1.285649, 2), 1.29); // TV CALC-004
    assert_close!(round_half_up(0.070711, 2), 0.07);
    assert_close!(round_half_up(-2.68, 2), -2.68);
    assert_close!(round_half_up(-2.675, 2), -2.68); // half-up theo trị tuyệt đối
    assert_close!(round_half_up(2.5, 0), 3.0);
}

// ---------------------------------------------------------------- CALC-001
#[test]
fn calc_001_control_limits_tv() {
    // mean = 5.50, sd = 0.11 → CV 2.00 %, 2SD = [5.28, 5.72]
    let r = limits::control_limits(5.50, 0.11).unwrap();
    assert_close!(r.cv_pct.unwrap(), 2.0);
    assert_close!(r.lower_2sd, 5.28);
    assert_close!(r.upper_2sd, 5.72);
    assert_close!(r.lower_1sd, 5.39);
    assert_close!(r.upper_3sd, 5.83);
}

#[test]
fn calc_001_errors_and_boundaries() {
    assert_eq!(
        limits::control_limits(5.5, 0.0).unwrap_err(),
        CalcError::InvalidSd
    );
    assert_eq!(
        limits::control_limits(5.5, -1.0).unwrap_err(),
        CalcError::InvalidSd
    );
    assert_eq!(
        limits::control_limits(f64::NAN, 1.0).unwrap_err(),
        CalcError::NonFiniteInput
    );
    let z = limits::control_limits(0.0, 0.5).unwrap();
    assert!(z.cv_pct.is_none()); // ZERO_MEAN_CV_UNDEFINED
    assert!(z.zero_mean_cv_undefined);
}

// ---------------------------------------------------------------- CALC-002
#[test]
fn calc_002_sdi_tv() {
    // x = 5.2052, mean = 5.50, sd = 0.11 → SDI = -2.680000
    let r = sdi::sdi(5.2052, 5.50, 0.11).unwrap();
    assert_close!(r.sdi, -2.68);
    assert_close!(r.plot_sdi, -2.68);
    assert!(!r.is_clamped);
}

#[test]
fn calc_002_clamp_and_errors() {
    let r = sdi::sdi(5.995, 5.50, 0.11).unwrap(); // SDI = +4.50
    assert_close!(r.sdi, 4.5);
    assert_close!(r.plot_sdi, 4.0);
    assert!(r.is_clamped);
    assert_close!(sdi::sdi(5.5, 5.5, 0.11).unwrap().sdi, 0.0);
    assert_eq!(sdi::sdi(5.0, 5.5, 0.0).unwrap_err(), CalcError::InvalidSd);
}

// ---------------------------------------------------------------- CALC-003
fn pt(run: u64, level: u8, lot: &str, z: f64) -> westgard::QcPoint {
    westgard::QcPoint {
        run_key: run,
        level_no: level,
        lot_key: lot.to_owned(),
        sdi: z,
        excluded: false,
    }
}

fn mvp6() -> westgard::WestgardConfig {
    westgard::WestgardConfig {
        enabled_rules: R::MVP_6.to_vec(),
        ..Default::default()
    }
}

#[test]
fn calc_003_v1_1_3s() {
    let out = westgard::evaluate(&[pt(1, 1, "A", 3.12)], &mvp6());
    assert_eq!(out[0].warnings, vec![R::R1_2s]);
    assert_eq!(out[0].rejections, vec![R::R1_3s]);
    assert!(out[0].stop_release_required);
}

#[test]
fn calc_003_v2_r_4s_same_run() {
    let out = westgard::evaluate(&[pt(1, 1, "A", 2.20), pt(1, 2, "A", -2.10)], &mvp6());
    assert_eq!(out[0].rejections, vec![R::R4s]);
    assert_eq!(out[1].rejections, vec![R::R4s]);
}

#[test]
fn calc_003_v3_4_1s() {
    let zs = [1.10, 1.25, 1.05, 1.40];
    let pts: Vec<_> = zs
        .iter()
        .enumerate()
        .map(|(i, z)| pt(i as u64, 1, "A", *z))
        .collect();
    let out = westgard::evaluate(&pts, &mvp6());
    for e in &out[..3] {
        assert!(e.rejections.is_empty());
    }
    assert_eq!(out[3].rejections, vec![R::R4_1s]);
}

#[test]
fn calc_003_v4_10_x_and_lot_reset() {
    let zs = [0.10, 0.20, 0.30, 0.40, 0.50, 0.60, 0.70, 0.80, 0.85, 0.90];
    let same_lot: Vec<_> = zs
        .iter()
        .enumerate()
        .map(|(i, z)| pt(i as u64, 1, "A", *z))
        .collect();
    let out = westgard::evaluate(&same_lot, &mvp6());
    assert_eq!(out[9].rejections, vec![R::R10x]);
    assert!(out[8].rejections.is_empty());

    // Đổi lô ở điểm thứ 6, reset_on_lot_change = true → không kích hoạt 10_x
    let changed: Vec<_> = zs
        .iter()
        .enumerate()
        .map(|(i, z)| pt(i as u64, 1, if i < 5 { "A" } else { "B" }, *z))
        .collect();
    let out = westgard::evaluate(&changed, &mvp6());
    assert!(out.iter().all(|e| e.rejections.is_empty()));
}

#[test]
fn calc_003_excluded_points_are_skipped() {
    let mut pts: Vec<_> = [1.2, 1.3, 9.9, 1.1, 1.4]
        .iter()
        .enumerate()
        .map(|(i, z)| pt(i as u64, 1, "A", *z))
        .collect();
    pts[2].excluded = true;
    let out = westgard::evaluate(&pts, &mvp6());
    assert!(out[2].warnings.is_empty() && out[2].rejections.is_empty());
    assert_eq!(out[4].rejections, vec![R::R4_1s]);
}

#[test]
fn calc_003_boundary_exact_two_is_not_1_2s() {
    let out = westgard::evaluate(&[pt(1, 1, "A", 2.0)], &westgard::WestgardConfig::default());
    assert!(out[0].warnings.is_empty());
}

#[test]
fn calc_003_full_12_rules() {
    let cfg = westgard::WestgardConfig::default();
    assert_eq!(cfg.enabled_rules, R::STANDARD_12.to_vec());

    // 2of3_2s: +2.5, +1.0, +2.3 → điểm 3
    let out = westgard::evaluate(
        &[pt(1, 1, "A", 2.5), pt(2, 1, "A", 1.0), pt(3, 1, "A", 2.3)],
        &cfg,
    );
    assert!(out[2].rejections.contains(&R::R2of3_2s));
    assert!(!out[2].rejections.contains(&R::R2_2s));

    // 3_1s ở điểm 3 và 4_1s ở điểm 4
    let zs = [1.10, 1.25, 1.05, 1.40];
    let pts: Vec<_> = zs
        .iter()
        .enumerate()
        .map(|(i, z)| pt(i as u64, 1, "A", *z))
        .collect();
    let out = westgard::evaluate(&pts, &cfg);
    assert_eq!(out[2].rejections, vec![R::R3_1s]);
    assert_eq!(out[3].rejections, vec![R::R3_1s, R::R4_1s]);

    // N_x: 12 điểm âm liên tiếp → 6_x từ điểm 6, ... 12_x ở điểm 12
    let pts: Vec<_> = (0..12).map(|i| pt(i, 1, "A", -0.3)).collect();
    let out = westgard::evaluate(&pts, &cfg);
    assert_eq!(out[4].rejections, Vec::<R>::new());
    assert_eq!(out[5].rejections, vec![R::R6x]);
    assert_eq!(out[7].rejections, vec![R::R6x, R::R8x]);
    assert_eq!(out[8].rejections, vec![R::R6x, R::R8x, R::R9x]);
    assert_eq!(
        out[11].rejections,
        vec![R::R6x, R::R8x, R::R9x, R::R10x, R::R12x]
    );
}

#[test]
fn calc_003_cross_level_2_2s_respects_scope() {
    let pts = [pt(1, 1, "A", 2.3), pt(1, 2, "A", 2.1)];
    let out = westgard::evaluate(&pts, &mvp6());
    assert!(out[1].rejections.contains(&R::R2_2s));
    let within_only = westgard::WestgardConfig {
        scope_mode: westgard::ScopeMode::WithinLevelOnly,
        ..mvp6()
    };
    let out = westgard::evaluate(&pts, &within_only);
    assert!(!out[1].rejections.contains(&R::R2_2s));
}

#[test]
fn calc_003_empty_input() {
    assert!(westgard::evaluate(&[], &westgard::WestgardConfig::default()).is_empty());
}

// ---------------------------------------------------------------- CALC-004
#[test]
fn calc_004_descriptive_tv() {
    let r = descriptive::describe(&[5.40, 5.50, 5.60, 5.50, 5.50]);
    assert_eq!(r.n, 5);
    assert_close!(r.mean.unwrap(), 5.50);
    assert_close!(r.sd.unwrap(), 0.070711);
    assert_close!(r.cv_pct.unwrap(), 1.285649);
    assert!(r.low_n_warning);
    assert_close!(round_half_up(r.sd.unwrap(), 2), 0.07);
    assert_close!(round_half_up(r.cv_pct.unwrap(), 2), 1.29);
}

#[test]
fn calc_004_boundaries() {
    let one = descriptive::describe(&[5.0]);
    assert!(one.sd.is_none() && one.cv_pct.is_none());
    assert!(one.insufficient_data);
    let same = descriptive::describe(&[3.0, 3.0, 3.0]);
    assert_close!(same.sd.unwrap(), 0.0);
    assert_close!(same.cv_pct.unwrap(), 0.0);
    let zero = descriptive::describe(&[-1.0, 1.0]);
    assert!(zero.cv_pct.is_none());
    let twenty: Vec<f64> = (0..20).map(|i| i as f64).collect();
    assert!(!descriptive::describe(&twenty).low_n_warning);
}

// ---------------------------------------------------------------- CALC-005
#[test]
fn calc_005_bias_tv() {
    let r = bias::bias(5.61, Some(5.50)).unwrap();
    assert_close!(r.bias_abs, 0.11);
    assert_close!(r.bias_pct.unwrap(), 2.0);
    assert_eq!(
        bias::bias(5.61, None).unwrap_err(),
        CalcError::MissingTargetValue
    );
    assert!(bias::bias(0.5, Some(0.0)).unwrap().bias_pct.is_none());
}

// ---------------------------------------------------------------- CALC-006
#[test]
fn calc_006_total_error_tv() {
    let r = total_error::total_error(2.00, 1.50, total_error::DEFAULT_Z, Some(8.00)).unwrap();
    assert_close!(r.te_pct, 4.475);
    assert_eq!(r.meets_tea, Some(true));
    assert_close!(round_half_up(r.te_pct, 2), 4.48);
    // |Bias| dùng trị tuyệt đối; TE == TEa vẫn đạt
    let r = total_error::total_error(-2.0, 2.0, 2.0, Some(6.0)).unwrap();
    assert_close!(r.te_pct, 6.0);
    assert_eq!(r.meets_tea, Some(true));
}

// ---------------------------------------------------------------- CALC-007
#[test]
fn calc_007_sigma_tv() {
    let r = sigma::sigma_metric(Some(8.0), 2.0, Some(1.5)).unwrap();
    assert_close!(r.sigma, 4.0);
    assert_eq!(r.tier, sigma::SigmaTier::Good);
    assert_eq!(
        sigma::sigma_metric(Some(8.0), 2.0, Some(0.0)).unwrap_err(),
        CalcError::ZeroOrMissingCv
    );
    assert_eq!(
        sigma::sigma_metric(None, 2.0, Some(1.0)).unwrap_err(),
        CalcError::MissingTea
    );
    assert_eq!(
        sigma::SigmaTier::from_sigma(6.0),
        sigma::SigmaTier::WorldClass
    );
    let neg = sigma::sigma_metric(Some(2.0), 3.0, Some(1.0)).unwrap();
    assert!(neg.sigma < 0.0);
    assert_eq!(neg.tier, sigma::SigmaTier::Unacceptable);
}

// ---------------------------------------------------------------- CALC-008
#[test]
fn calc_008_sigma_rules_tv() {
    let r = sigma_rules::recommend(Some(4.0), 60);
    assert_eq!(r.rules, vec![R::R1_3s, R::R2_2s, R::R4s, R::R4_1s]);
    assert_eq!(r.confidence, sigma_rules::Confidence::Standard);
    assert_eq!(r.qc_levels_per_run, Some((2, 4)));
}

#[test]
fn calc_008_boundaries() {
    assert_eq!(
        sigma_rules::recommend(Some(5.0), 30).rules,
        vec![R::R1_3s, R::R2_2s, R::R4s]
    );
    assert_eq!(sigma_rules::recommend(Some(6.0), 30).rules, vec![R::R1_3s]);
    assert_eq!(
        sigma_rules::recommend(Some(6.0), 10).confidence,
        sigma_rules::Confidence::Provisional
    );
    assert_eq!(
        sigma_rules::recommend(Some(3.5), 30).rules,
        vec![R::R1_3s, R::R2_2s, R::R4s, R::R4_1s, R::R10x]
    );
    assert!(sigma_rules::recommend(Some(2.5), 30).method_inadequate);
    let none = sigma_rules::recommend(None, 30);
    assert!(none.rules.is_empty() && none.missing_input);
    // Gợi ý tần suất (BR-010): ≥6: 1000, 5–6: 450, 4–5: 200, <4: 45
    assert_eq!(
        sigma_rules::recommend(Some(6.2), 30).max_patient_samples_between_qc,
        Some(1000)
    );
    assert_eq!(
        sigma_rules::recommend(Some(5.2), 30).max_patient_samples_between_qc,
        Some(450)
    );
    assert_eq!(
        sigma_rules::recommend(Some(4.2), 30).max_patient_samples_between_qc,
        Some(200)
    );
    assert_eq!(
        sigma_rules::recommend(Some(3.2), 30).max_patient_samples_between_qc,
        Some(45)
    );
}

// ---------------------------------------------------------------- CALC-023 (TV-023)
#[test]
fn tv_023_7t_trend() {
    assert!(westgard_ext::trend_7t(&[
        5.01, 5.05, 5.09, 5.14, 5.20, 5.25, 5.31
    ]));
    assert!(!westgard_ext::trend_7t(&[
        5.01, 5.05, 5.09, 5.14, 5.20, 5.25, 5.25
    ]));
    assert!(westgard_ext::trend_7t(&[
        5.31, 5.25, 5.20, 5.14, 5.09, 5.05, 5.01
    ]));
    assert!(!westgard_ext::trend_7t(&[5.01, 5.05, 5.09]));
}

#[test]
fn tv_023_across_level() {
    let r =
        westgard_ext::across_level_within_run(&[2.25, -1.85], westgard_ext::R4sMode::RangeAtLeast4);
    assert!(r.contains(&R::R4s));
    assert!(!r.contains(&R::R2_2s));
    let r =
        westgard_ext::across_level_within_run(&[2.15, 2.40], westgard_ext::R4sMode::RangeAtLeast4);
    assert_eq!(r, vec![R::R2_2s]);
    // Chế độ Westgard cổ điển: +2.25/−1.85 không đủ (mức 2 chưa dưới −2SD)
    let r = westgard_ext::across_level_within_run(&[2.25, -1.85], westgard_ext::R4sMode::Classic);
    assert!(r.is_empty());
    assert!(
        westgard_ext::across_level_within_run(&[3.0], westgard_ext::R4sMode::RangeAtLeast4)
            .is_empty()
    );
}

// ---------------------------------------------------------------- CALC-024 (TV-024)
#[test]
fn tv_024_sigma_selection() {
    assert_eq!(sigma_selection::select(6.20).rules, vec![R::R1_3s]);
    assert_eq!(
        sigma_selection::select(5.40).rules,
        vec![R::R1_3s, R::R2_2s, R::R4s]
    );
    assert_eq!(
        sigma_selection::select(4.30).rules,
        vec![R::R1_3s, R::R2_2s, R::R4s, R::R4_1s]
    );
    let low = sigma_selection::select(3.20);
    assert_eq!(
        low.rules,
        vec![
            R::R1_3s,
            R::R2_2s,
            R::R4s,
            R::R4_1s,
            R::R10x,
            R::R8x,
            R::Trend7T
        ]
    );
    assert!(low.increase_qc_frequency_warning);
    assert!(!sigma_selection::select(4.0).increase_qc_frequency_warning);
}

// ---------------------------------------------------------------- CALC-025 (TV-025)
#[test]
fn tv_025_tabular_cusum() {
    let out = cusum::tabular_cusum(
        &[1.0, 1.2, 1.5, 1.3, 1.1],
        cusum::DEFAULT_K,
        cusum::DEFAULT_H,
    )
    .unwrap();
    let s: Vec<f64> = out.iter().map(|p| p.s_pos).collect();
    assert_close!(s[0], 0.50);
    assert_close!(s[1], 1.20);
    assert_close!(s[2], 2.20);
    assert_close!(s[3], 3.00);
    assert!(!out[2].pos_shift);
    assert!(out[3].pos_shift); // CUSUM_POS_SHIFT tại điểm 4
    assert!(out.iter().all(|p| p.s_neg == 0.0 && !p.neg_shift));
}

#[test]
fn tv_025_negative_shift_and_errors() {
    let out = cusum::tabular_cusum(&[-1.5, -1.5, -1.5], 0.5, 2.7).unwrap();
    assert_close!(out[2].s_neg, 3.0);
    assert!(out[2].neg_shift);
    assert_eq!(
        cusum::tabular_cusum(&[1.0], 0.5, 0.0).unwrap_err(),
        CalcError::InvalidParameter("h")
    );
    assert_eq!(
        cusum::tabular_cusum(&[f64::INFINITY], 0.5, 2.7).unwrap_err(),
        CalcError::NonFiniteInput
    );
}

// ---------------------------------------------------------------- CALC-026 (TV-026)
#[test]
fn tv_026_opspecs() {
    let r = charts::opspecs_evaluate(10.0, 1.5, 1.2).unwrap();
    assert_close!(r.sigma, 7.083333);
    assert_close!(r.bias_limit_at_6_sigma, 2.8);
    assert!(r.within_6_sigma);
    assert_eq!(r.tier, sigma::SigmaTier::WorldClass);
    assert_eq!(r.recommendation.rules, vec![R::R1_3s]);
    assert_eq!(r.recommendation.qc_levels_per_run, Some((2, 2)));
    assert_close!(r.axis_cv_max, 5.0);
    assert_close!(r.axis_bias_max, 10.0);
    assert_close!(charts::opspecs_bias_limit(10.0, 6.0, 1.2), 2.8);
}

#[test]
fn tv_026_youden() {
    let pts = charts::youden_points(&[(1.0, 1.1), (2.5, -0.5), (-3.2, 0.0)]);
    assert!(pts[0].within_2sd && pts[0].within_3sd);
    assert!(!pts[1].within_2sd && pts[1].within_3sd);
    assert!(!pts[2].within_3sd);
    // khoảng cách có dấu tới đường 45°: (y − x)/√2
    assert_close!(pts[1].diagonal_distance, (-0.5 - 2.5) / 2f64.sqrt());
}
