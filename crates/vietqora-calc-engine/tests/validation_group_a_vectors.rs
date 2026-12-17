//! Test vectors TDD Nhóm A phần 1 (`TV-009..TV-016`: EP15-A3, ISO 20914 MU, EP06-Ed2, EP28-A3c).

mod validation_helpers;

use validation_helpers::{EPS, assert_close, tv_009_matrix, tv_016_values_120};
use vietqora_calc_engine::CalcError;
use vietqora_calc_engine::rounding::round_half_up;
use vietqora_calc_engine::validation::{
    ProtocolVerdict,
    ep06::{AdlSpec, Ep06Input, LinearityLevel, evaluate_linearity},
    ep15::{
        AllowableBiasUnit, ClaimUnit, PrecisionClaim, PrecisionStatus, TargetScenario,
        TruenessInput, TruenessStatus, evaluate_precision_uvl, evaluate_trueness, grubbs_two_sided,
        one_way_anova,
    },
    ep28::{Ep28VerifyInput, TransferenceDecision, establish_nonparametric, verify_transference},
    mu_iso20914::{MuInput, MuUnitMode, evaluate_mu, pool_u_rw_across_lots},
};

#[test]
fn tv_009_010_011_012_ep15_a3_core() {
    let days = tv_009_matrix();
    let anova = one_way_anova(&days).expect("TV-009");
    assert_eq!((anova.df1, anova.df2), (4, 20));
    assert_close(anova.ms1, 0.00125, 1e-12, "MS1");
    assert_close(anova.ms2, 0.0040, 1e-12, "MS2");
    assert_close(anova.s_r, 0.0632455532, EPS, "s_r");
    assert_close(anova.s_b, 0.0, 1e-12, "s_b");
    assert_close(anova.s_wl, 0.0632455532, EPS, "s_wl");

    let claim = PrecisionClaim {
        unit: ClaimUnit::Sd,
        repeatability: 0.10,
        within_lab: 0.12,
    };
    let uvl = evaluate_precision_uvl(&anova, &claim, 0.05, 3).expect("TV-010");
    assert_close(uvl.f_r, 1.336085, EPS, "F_R");
    assert_close(uvl.uvl_r_sd, 0.133609, EPS, "UVL_R");
    assert_eq!(uvl.repeatability_status, PrecisionStatus::Pass);

    let mut flat: Vec<f64> = days.iter().flatten().copied().collect();
    let g_ok = grubbs_two_sided(&flat, 0.01).expect("TV-011 ok");
    assert_close(g_ok.g_crit, 3.1353, 1e-4, "G_crit");
    assert_eq!(round_half_up(g_ok.g_crit, 3), 3.135);
    assert!(!g_ok.has_outlier);
    flat[24] = 7.50;
    assert_eq!(
        grubbs_two_sided(&flat, 0.01)
            .expect("outlier")
            .outlier_indices,
        vec![24]
    );

    let tr = evaluate_trueness(&TruenessInput {
        observed_mean: 5.52,
        target_value: 5.50,
        se_xbar: 0.02,
        df_xbar: 4.0,
        scenario: TargetScenario::DeConventional,
        allowable_bias: Some(0.10),
        allowable_bias_unit: AllowableBiasUnit::Absolute,
        alpha: 0.05,
        n_sample: 1,
    })
    .expect("TV-012");
    assert_close(tr.m_factor, 2.776445, EPS, "m_factor");
    assert_close(tr.vi_lower, 5.444471, 1e-5, "VI lower");
    assert_close(tr.vi_upper, 5.555529, 1e-5, "VI upper");
    assert_eq!(tr.status, TruenessStatus::Pass);

    let scenarios = [
        (
            TargetScenario::A1ExpandedK {
                expanded_u: 0.06,
                k_cov: 2.0,
            },
            0.03,
        ),
        (
            TargetScenario::A2ExpandedCoverage {
                expanded_u: 0.0588,
                coverage_pct: 95.0,
            },
            0.03,
        ),
        (
            TargetScenario::A3IntervalCoverage {
                lower: 5.4412,
                upper: 5.5588,
                coverage_pct: 95.0,
            },
            0.03,
        ),
        (TargetScenario::A4StandardU { standard_u: 0.025 }, 0.025),
        (
            TargetScenario::BcPeerGroup {
                peer_sd: 0.12,
                n_labs: 16,
            },
            0.03,
        ),
    ];
    for (sc, exp_se) in scenarios {
        let r = evaluate_trueness(&TruenessInput {
            observed_mean: 5.52,
            target_value: 5.50,
            se_xbar: 0.02,
            df_xbar: 4.0,
            scenario: sc,
            allowable_bias: None,
            allowable_bias_unit: AllowableBiasUnit::Absolute,
            alpha: 0.05,
            n_sample: 1,
        })
        .expect("scenario");
        assert_close(r.se_rm, exp_se, 1e-4, "se_rm");
    }
}

#[test]
fn tv_013_iso_20914_mu() {
    let a = evaluate_mu(&MuInput {
        unit_mode: MuUnitMode::Absolute,
        cal_unit_mode: None,
        bias_unit_mode: None,
        u_rw: 0.080,
        u_cal: None,
        expanded_u_cal: Some(0.120),
        k_cal: Some(2.0),
        u_bias: 0.0,
        k_cov: 2.0,
        concentration: Some(5.50),
        u_max: Some(0.250),
        iqc_n_points: Some(120),
    })
    .expect("TV-013a");
    assert_close(a.u_c, 0.1000, 1e-12, "u_c");
    assert_close(a.expanded_u, 0.2000, 1e-12, "U");
    assert_eq!(round_half_up(a.expanded_u_pct.expect("U%"), 2), 3.64);
    assert_close(a.share_rw_pct, 64.0, 1e-9, "share_rw");
    assert_close(a.share_cal_pct, 36.0, 1e-9, "share_cal");
    assert_eq!(a.verdict, ProtocolVerdict::Pass);

    let b = evaluate_mu(&MuInput {
        unit_mode: MuUnitMode::Absolute,
        cal_unit_mode: None,
        bias_unit_mode: None,
        u_rw: 0.080,
        u_cal: Some(0.030),
        expanded_u_cal: None,
        k_cal: None,
        u_bias: 0.040,
        k_cov: 2.0,
        concentration: None,
        u_max: None,
        iqc_n_points: Some(20),
    })
    .expect("TV-013b");
    assert_close(b.u_c, 0.094340, EPS, "u_c b");
    assert_close(b.expanded_u, 0.188680, EPS, "U b");
    assert!(b.flags.contains(&"SHORT_TERM_DATA_ONLY"));
    assert_close(
        pool_u_rw_across_lots(&[(31, 0.08), (31, 0.08)]).expect("pool"),
        0.08,
        1e-12,
        "pool",
    );

    let mismatch = evaluate_mu(&MuInput {
        unit_mode: MuUnitMode::Absolute,
        cal_unit_mode: Some(MuUnitMode::Percent),
        bias_unit_mode: None,
        u_rw: 0.08,
        u_cal: Some(1.0),
        expanded_u_cal: None,
        k_cal: None,
        u_bias: 0.0,
        k_cov: 2.0,
        concentration: None,
        u_max: None,
        iqc_n_points: None,
    });
    assert_eq!(mismatch.unwrap_err(), CalcError::UnitMismatch);
}

#[test]
fn tv_014_015_016_ep06_and_ep28() {
    let spec = [
        (10.0, 10.10),
        (20.0, 20.00),
        (30.0, 30.20),
        (40.0, 39.90),
        (50.0, 49.80),
    ];
    let levels = spec
        .iter()
        .map(|&(x, m)| LinearityLevel {
            x,
            replicates: vec![m - 0.20, m, m + 0.20],
        })
        .collect();
    let lin = evaluate_linearity(&Ep06Input {
        levels,
        adl: AdlSpec {
            adl_pct: 5.0,
            adl_abs: None,
            adl_cutoff: None,
        },
        confidence_level: 0.90,
    })
    .expect("TV-014");
    assert_close(lin.slope, 0.9930, 1e-9, "slope");
    assert_close(lin.intercept, 0.2100, 1e-9, "intercept");
    assert_eq!(lin.verified_range, Some((10.0, 50.0)));
    assert_eq!(lin.verdict, ProtocolVerdict::Pass);

    let mut vals = vec![
        3.85, 4.10, 4.20, 4.30, 4.40, 4.50, 4.60, 4.70, 4.80, 4.90, 5.00, 5.05, 5.10, 5.15, 5.20,
        5.25, 5.30, 5.40, 5.50, 5.70,
    ];
    let v_ok = verify_transference(&Ep28VerifyInput {
        values: vals.clone(),
        claimed_lower: Some(3.90),
        claimed_upper: Some(5.60),
        round_no: 1,
    })
    .expect("TV-015a");
    assert_eq!(round_half_up(v_ok.dr_low.expect("dr_low"), 4), 0.1351);
    assert_eq!(round_half_up(v_ok.dr_high.expect("dr_high"), 4), 0.1081);
    assert_eq!(v_ok.decision, TransferenceDecision::AcceptTransference);

    vals[19] = 6.90;
    let v_out = verify_transference(&Ep28VerifyInput {
        values: vals,
        claimed_lower: Some(3.90),
        claimed_upper: Some(5.60),
        round_no: 1,
    })
    .expect("TV-015b");
    assert_eq!(round_half_up(v_out.dr_high.expect("dr_high"), 4), 0.4590);
    assert_eq!(v_out.outlier_values, vec![6.90]);

    let est = establish_nonparametric(&tv_016_values_120()).expect("TV-016");
    assert_close(est.lower_limit, 3.9025, 1e-12, "L");
    assert_eq!(est.lower_ci_90, (3.70, 4.15));
    assert_close(est.upper_limit, 5.5975, 1e-12, "U");
    assert_eq!(est.upper_ci_90, (5.40, 5.80));
}
