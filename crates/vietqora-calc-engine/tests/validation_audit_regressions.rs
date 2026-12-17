//! Kiểm thử ghim lỗi sau kiểm toán toán học (`1 lỗi = 1 test vĩnh viễn`).

use vietqora_calc_engine::CalcError;
use vietqora_calc_engine::validation::{
    ProtocolVerdict,
    ep06::{AdlSpec, Ep06Input, LinearityLevel, evaluate_linearity},
    ep09::{Ep09RegressionInput, RegressionMethod, evaluate_regression},
    ep12::{Ep12Input, ReferenceType, evaluate_binary_performance},
    ep15::{
        AllowableBiasUnit, AnovaResult, ClaimUnit, PrecisionClaim, TargetScenario, TruenessInput,
        TruenessResult, evaluate_precision_uvl, evaluate_trueness,
    },
    ep17::{LoqLevel, LoqModel, evaluate_loq},
    ep26::{Ep26Input, Ep26Mode, evaluate_lot_change},
    mu_iso20914::{MuInput, MuUnitMode, evaluate_mu, pool_u_rw_across_lots},
    stats::{chi2_quantile, f_cdf, ks_survival_p_value, normal_cdf, student_t_quantile},
};

#[test]
fn audit_c1_ep12_checked_u64_overflow_and_no_threshold_verdict() {
    let err = evaluate_binary_performance(&Ep12Input {
        reference_type: ReferenceType::ClinicalReference,
        a: u64::MAX,
        b: 1,
        c: 1,
        d: 1,
        equivocal_count: 0,
        alpha: 0.05,
        prevalence: None,
        min_pos_pct: None,
        min_neg_pct: None,
    })
    .unwrap_err();
    assert_eq!(err, CalcError::InvalidParameter("a_plus_c"));

    // Không cấu hình ngưỡng -> không bao giờ trả PASS khi hiệu năng 0%
    let zero = evaluate_binary_performance(&Ep12Input {
        reference_type: ReferenceType::ClinicalReference,
        a: 0,
        b: 50,
        c: 50,
        d: 0,
        equivocal_count: 0,
        alpha: 0.05,
        prevalence: None,
        min_pos_pct: None,
        min_neg_pct: None,
    })
    .expect("hop le");
    assert_eq!(zero.verdict, ProtocolVerdict::Conditional);
}

#[test]
fn audit_c2_ep09_covariance_aware_mdl_bias_ci() {
    let x = vec![10.0, 20.0, 30.0, 40.0, 50.0];
    let y = vec![10.2, 20.4, 30.3, 40.8, 50.8];
    let pb = evaluate_regression(&Ep09RegressionInput {
        x: x.clone(),
        y: y.clone(),
        mdl_levels: vec![20.0],
        allowable_bias_pct: Some(3.0),
        allowable_bias_abs: None,
        method: RegressionMethod::PassingBablok,
        lambda_ratio: 1.0,
    })
    .expect("PB");
    let (lo, hi) = pb.mdl_bias[0].bias_ci95;
    assert!(
        hi - lo < 0.6,
        "PB MDL CI qua rong (thieu hiep phuong sai): [{lo}, {hi}]"
    );

    let dm = evaluate_regression(&Ep09RegressionInput {
        x,
        y,
        mdl_levels: vec![20.0],
        allowable_bias_pct: None,
        allowable_bias_abs: None,
        method: RegressionMethod::Deming,
        lambda_ratio: 2.0,
    })
    .expect("Deming");
    let (dlo, dhi) = dm.mdl_bias[0].bias_ci95;
    assert!(dhi - dlo < 1.0 && dlo <= dm.mdl_bias[0].bias_abs && dhi >= dm.mdl_bias[0].bias_abs);
    assert_eq!(dm.verdict, ProtocolVerdict::Conditional);
}

#[test]
fn audit_c3_h1_h2_stats_large_df_and_small_ks_lambda() {
    let t_inf = student_t_quantile(0.975, f64::INFINITY).expect("t inf");
    assert!((t_inf - 1.959_963_984_54).abs() < 1e-8);
    let t_huge = student_t_quantile(0.975, 1e20).expect("t 1e20");
    assert!((t_huge - 1.959_963_984_54).abs() < 1e-8);

    let chi_big = chi2_quantile(0.95, 10_000.0).expect("chi2 10000");
    assert!(chi_big.is_finite() && chi_big > 10_000.0);

    assert_eq!(ks_survival_p_value(0.01), 1.0);
    assert_eq!(ks_survival_p_value(0.001), 1.0);

    // EP15 Trueness: se_xbar == 0, se_rm > 0 (A4) -> df_c = inf -> m = z_0.975 = 1.96
    let tr = evaluate_trueness(&TruenessInput {
        observed_mean: 5.51,
        target_value: 5.50,
        se_xbar: 0.0,
        df_xbar: 4.0,
        scenario: TargetScenario::A4StandardU { standard_u: 0.02 },
        allowable_bias: None,
        allowable_bias_unit: AllowableBiasUnit::Absolute,
        alpha: 0.05,
        n_sample: 1,
    })
    .expect("se_xbar = 0");
    assert!((tr.m_factor - 1.959_963_984_54).abs() < 1e-6);
    assert_eq!(tr.df_c, None);
    let round_trip: TruenessResult =
        serde_json::from_value(serde_json::to_value(&tr).expect("serialize"))
            .expect("round-trip df_c=None");
    assert_eq!(round_trip.df_c, None);

    // H5: allowable_bias < 0 vẫn bị chặn dù within_vi == true
    assert!(
        evaluate_trueness(&TruenessInput {
            observed_mean: 5.50,
            target_value: 5.50,
            se_xbar: 0.02,
            df_xbar: 4.0,
            scenario: TargetScenario::DeConventional,
            allowable_bias: Some(-1.0),
            allowable_bias_unit: AllowableBiasUnit::Absolute,
            alpha: 0.05,
            n_sample: 1,
        })
        .is_err()
    );
}

#[test]
fn audit_h4_h8_h9_m5_edge_invariants() {
    // H8: u_rw cực nhỏ 1e-200 không underflow thành NaN
    let tiny = evaluate_mu(&MuInput {
        unit_mode: MuUnitMode::Absolute,
        cal_unit_mode: None,
        bias_unit_mode: None,
        u_rw: 1e-200,
        u_cal: Some(0.0),
        expanded_u_cal: None,
        k_cal: None,
        u_bias: 0.0,
        k_cov: 2.0,
        concentration: None,
        u_max: None,
        iqc_n_points: None,
    })
    .expect("tiny u_rw");
    assert!(tiny.u_c > 0.0 && (tiny.share_rw_pct - 100.0).abs() < 1e-9);

    // H4/M2: EP06 chặn trùng nồng độ x
    let dup = evaluate_linearity(&Ep06Input {
        levels: vec![
            LinearityLevel {
                x: 10.0,
                replicates: vec![10.0, 10.1],
            },
            LinearityLevel {
                x: 10.0,
                replicates: vec![10.0, 10.2],
            },
            LinearityLevel {
                x: 20.0,
                replicates: vec![20.0, 20.1],
            },
            LinearityLevel {
                x: 30.0,
                replicates: vec![30.0, 30.1],
            },
            LinearityLevel {
                x: 40.0,
                replicates: vec![40.0, 40.1],
            },
        ],
        adl: AdlSpec {
            adl_pct: 5.0,
            adl_abs: None,
            adl_cutoff: None,
        },
        confidence_level: 0.90,
    });
    assert_eq!(
        dup.unwrap_err(),
        CalcError::InvalidParameter("duplicate_x_levels")
    );

    // H9: EP17 LoQ chọn đuôi đạt đơn điệu (0.1 pass, 0.2 fail, 0.5 pass -> verified_loq = 0.5)
    let loq = evaluate_loq(
        &[
            LoqLevel {
                target_value: Some(0.1),
                values: vec![0.10, 0.101, 0.099],
            },
            LoqLevel {
                target_value: Some(0.2),
                values: vec![0.35, 0.36, 0.34],
            },
            LoqLevel {
                target_value: Some(0.5),
                values: vec![0.50, 0.505, 0.495],
            },
        ],
        LoqModel::Westgard2Sd,
        20.0,
        None,
    )
    .expect("non-monotonic");
    assert_eq!(loq.verified_loq, Some(0.5));
    assert!(loq.warnings.contains(&"NON_MONOTONIC_LOQ_PROFILE"));

    // M5: EP26 cd rất nhỏ không bật alert giả khi drift == 0
    let lot = evaluate_lot_change(&Ep26Input {
        x_current: vec![1.0, 2.0, 3.0],
        y_candidate: vec![1.0, 2.0, 3.0],
        cd: 1e-13,
        rl: 5e-14,
        mode: Ep26Mode::Absolute,
        prior_lot_drifts: vec![],
        designed_n: Some(3),
    })
    .expect("tiny cd");
    assert!(!lot.cumulative_drift_alert);
}

#[test]
fn audit_r2_high1_med1_numeric_overflow_and_json_safety() {
    // Scaled Satterthwaite df_wl không tràn thành usize::MAX ở ms lớn
    let huge_anova = AnovaResult {
        k_days: 5,
        n_total: 25,
        n0: 5.0,
        grand_mean: 1e100,
        day_means: vec![1e100; 5],
        df1: 4,
        df2: 20,
        ss1: 4e154,
        ss2: 20e154,
        ms1: 1e154,
        ms2: 1e154,
        v_w: 1e154,
        v_b: 0.0,
        s_r: 1e77,
        s_b: 0.0,
        s_wl: 1e77,
        cv_r_pct: Some(1e-21),
        cv_wl_pct: Some(1e-21),
    };
    let uvl = evaluate_precision_uvl(
        &huge_anova,
        &PrecisionClaim {
            unit: ClaimUnit::Sd,
            repeatability: 1e77,
            within_lab: 1e77,
        },
        0.05,
        1,
    )
    .expect("scaled df_wl");
    assert!(uvl.df_wl <= 30 && uvl.uvl_wl_sd.is_finite());

    // pearson_r quy mô 1e200 & Passing-Bablok slope cực nhỏ không trả NaN
    let pb_inp = |x: Vec<f64>, y: Vec<f64>| Ep09RegressionInput {
        x,
        y,
        mdl_levels: vec![],
        allowable_bias_pct: None,
        allowable_bias_abs: None,
        method: RegressionMethod::PassingBablok,
        lambda_ratio: 1.0,
    };
    let reg_big = evaluate_regression(&pb_inp(
        vec![1e200, 2e200, 3e200, 4e200, 5e200],
        vec![1.01e200, 2.02e200, 3.03e200, 4.04e200, 5.05e200],
    ))
    .expect("large scale PB");
    assert!(reg_big.pearson_r.is_finite() && (reg_big.pearson_r - 1.0).abs() < 1e-12);

    let reg_tiny = evaluate_regression(&pb_inp(
        vec![1.0, 2.0, 3.0, 4.0, 5.0],
        vec![1e-160, 2e-160, 3e-160, 4e-160, 5e-160],
    ))
    .expect("tiny slope PB");
    assert!(reg_tiny.cusum_p.is_some_and(|p| p.is_finite()));

    // normal_cdf, f_cdf cực trị & pool_u_rw_across_lots chống tràn usize
    assert_eq!(normal_cdf(1e200), 1.0);
    assert_eq!(normal_cdf(-1e200), 0.0);
    assert_eq!(f_cdf(1e300, 10.0, 10.0).expect("f_cdf huge"), 1.0);
    assert_eq!(
        pool_u_rw_across_lots(&[(usize::MAX, 0.1), (3, 0.1)]).unwrap_err(),
        CalcError::InvalidUrw
    );
}
