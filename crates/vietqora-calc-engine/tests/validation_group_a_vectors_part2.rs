//! Test vectors TDD Nhóm A phần 2 (`TV-017..TV-022`: EP17-A2, EP12-Ed3, EP09c, EP26-Ed2)
//! và kiểm thử `ProtocolRegistry`.

mod validation_helpers;

use std::sync::Arc;

use serde_json::json;
use validation_helpers::{EPS, assert_close, tv_017b_datasets, tv_018_values_40};
use vietqora_calc_engine::rounding::round_half_up;
use vietqora_calc_engine::validation::{
    ProtocolGroup, ProtocolMetadata, ProtocolRegistry, ProtocolVerdict, ValidationProtocol,
    ep09::{Ep09RegressionInput, RegressionMethod, bland_altman, evaluate_regression},
    ep12::{Ep12Input, ReferenceType, evaluate_binary_performance},
    ep15::one_way_anova,
    ep17::{
        Ep17DetectionInput, Ep17Mode, LoqLevel, LoqModel, LowSampleSeries,
        evaluate_detection_capability, evaluate_loq,
    },
    ep26::{Ep26Input, Ep26Mode, evaluate_lot_change},
};
use vietqora_calc_engine::{CalcError, ENGINE_VERSION};

#[test]
fn tv_017_018_ep17_detection_and_loq() {
    let mut blanks = vec![0.02; 18];
    blanks.extend([0.06, 0.07]);
    let mut lows = vec![0.08; 19];
    lows.push(0.04);
    let a = evaluate_detection_capability(&Ep17DetectionInput {
        mode: Ep17Mode::Verify,
        blank_values: blanks,
        low_samples: vec![LowSampleSeries {
            sample_id: "L1".to_owned(),
            values: lows,
        }],
        claimed_lob: Some(0.05),
        claimed_lod: Some(0.10),
        alpha: 0.05,
        beta: 0.05,
    })
    .expect("TV-017a");
    assert_eq!(a.verdict, ProtocolVerdict::Pass);
    assert_eq!(a.min_blank_rate_pct, Some(85.0));

    let (blank_60, low_samples) = tv_017b_datasets();
    let b = evaluate_detection_capability(&Ep17DetectionInput {
        mode: Ep17Mode::EstablishParametric,
        blank_values: blank_60.clone(),
        low_samples: low_samples.clone(),
        claimed_lob: None,
        claimed_lod: None,
        alpha: 0.05,
        beta: 0.05,
    })
    .expect("TV-017b");
    assert_close(b.lob, 0.044675, EPS, "LoB");
    assert_close(b.c_p.expect("c_p"), 1.652377, EPS, "c_p");
    assert_close(b.lod.expect("LoD"), 0.085984, EPS, "LoD");

    let np = evaluate_detection_capability(&Ep17DetectionInput {
        mode: Ep17Mode::EstablishNonParametric,
        blank_values: blank_60,
        low_samples,
        claimed_lob: None,
        claimed_lod: None,
        alpha: 0.05,
        beta: 0.05,
    })
    .expect("EP17 nonparametric");
    assert!(np.lod.expect("lod") >= np.lob);

    let loq = evaluate_loq(
        &[LoqLevel {
            target_value: Some(0.500),
            values: tv_018_values_40(),
        }],
        LoqModel::Westgard2Sd,
        20.0,
        None,
    )
    .expect("TV-018");
    let ev = &loq.level_evaluations[0];
    assert_close(ev.te_westgard.expect("te_w"), 0.080, 1e-12, "TE Westgard");
    assert_close(ev.te_rms.expect("te_rms"), 0.036056, EPS, "TE RMS");
    assert_eq!(loq.verified_loq, Some(0.500));
}

#[test]
fn tv_019_020_021_022_ep12_ep09_ep26() {
    let q = evaluate_binary_performance(&Ep12Input {
        reference_type: ReferenceType::ComparativeMethod,
        a: 48,
        b: 2,
        c: 2,
        d: 48,
        equivocal_count: 1,
        alpha: 0.05,
        prevalence: None,
        min_pos_pct: Some(85.0),
        min_neg_pct: Some(85.0),
    })
    .expect("TV-019");
    assert_eq!(
        (q.pos_label, q.neg_label, q.overall_label),
        ("PPA", "NPA", "OPA")
    );
    assert_eq!(round_half_up(q.pos_ci_pct.0, 1), 86.5);
    assert_eq!(round_half_up(q.pos_ci_pct.1, 1), 98.9);
    assert_close(q.kappa.expect("kappa"), 0.920, 1e-12, "kappa");

    let x = vec![10.0, 20.0, 30.0, 40.0, 50.0];
    let y = vec![10.2, 20.4, 30.3, 40.8, 50.8];
    let ba = bland_altman(&x, &y).expect("TV-020");
    assert_close(ba.mean_diff, 0.500, 1e-12, "mean_diff");
    assert_close(ba.sd_diff, 0.282843, EPS, "sd_diff");
    assert_eq!(round_half_up(ba.loa_lower, 3), -0.054);
    assert_eq!(round_half_up(ba.loa_upper, 3), 1.054);
    assert_close(ba.mean_pct_diff.expect("mean%"), 1.72, 1e-9, "mean%");

    let pb = evaluate_regression(&Ep09RegressionInput {
        x,
        y,
        mdl_levels: vec![20.0],
        allowable_bias_pct: Some(3.0),
        allowable_bias_abs: None,
        method: RegressionMethod::PassingBablok,
        lambda_ratio: 1.0,
    })
    .expect("TV-021");
    assert_close(pb.slope, 1.0175, 1e-12, "PB slope");
    assert_close(pb.intercept, 0.0250, 1e-12, "PB intercept");
    assert_close(pb.mdl_bias[0].bias_abs, 0.3750, 1e-12, "MDL bias");
    assert_eq!(round_half_up(pb.mdl_bias[0].bias_pct, 2), 1.88);

    let lot = evaluate_lot_change(&Ep26Input {
        x_current: vec![98.0, 100.0, 102.0, 99.0, 101.0, 100.0],
        y_candidate: vec![99.5, 101.0, 103.5, 100.2, 102.8, 102.0],
        cd: 4.00,
        rl: 2.60,
        mode: Ep26Mode::Absolute,
        prior_lot_drifts: vec![1.10, 1.40],
        designed_n: Some(6),
    })
    .expect("TV-022");
    assert_close(lot.mean_diff, 1.500, 1e-12, "mean_diff");
    assert_eq!(round_half_up(lot.sd_diff, 4), 0.3688);
    assert!(lot.lot_accepted && lot.cumulative_drift_alert);
    assert_eq!(lot.verdict, ProtocolVerdict::Conditional);
}

#[test]
fn protocol_registry_core_a_and_plugin_extensibility() {
    let reg = ProtocolRegistry::with_core_a();
    assert_eq!(reg.list_by_group(ProtocolGroup::CoreA).len(), 8);
    for code in [
        "EP15_A3",
        "ISO_20914_MU",
        "EP06_ED2",
        "EP28_A3C",
        "EP17_A2",
        "EP12_ED3",
        "EP09C",
        "EP26_ED2",
    ] {
        let p = reg.get(code).expect("core A registered");
        let out = reg
            .compute_by_code(code, &p.sample_payload())
            .expect("sample passes");
        assert_eq!(out["protocol_code"], code);
        assert_eq!(out["engine_version"], ENGINE_VERSION);
        assert_eq!(out["verdict"], "PASS");
        assert!(out["metrics"].is_object());
    }

    struct CustomExtB;
    impl ValidationProtocol for CustomExtB {
        fn metadata(&self) -> ProtocolMetadata {
            ProtocolMetadata {
                code: "EXT_B_SAMPLE",
                version: "1.0",
                group: ProtocolGroup::ExtendedB,
                name_vi: "Mẫu Nhóm B",
                standard_ref: "CLSI EP05",
                description_vi: "Kiểm thử mở rộng",
            }
        }
        fn compute(&self, input: &serde_json::Value) -> Result<serde_json::Value, CalcError> {
            let v = input
                .get("v")
                .and_then(serde_json::Value::as_f64)
                .ok_or(CalcError::InvalidPayload)?;
            Ok(
                json!({ "engine_version": ENGINE_VERSION, "verdict": if v > 0.0 { "PASS" } else { "FAIL" } }),
            )
        }
        fn sample_payload(&self) -> serde_json::Value {
            json!({ "v": 1.0 })
        }
    }

    let mut reg2 = ProtocolRegistry::with_core_a();
    reg2.register(Arc::new(CustomExtB)).expect("register ext");
    assert_eq!(
        reg2.register(Arc::new(CustomExtB)).unwrap_err(),
        CalcError::DuplicateProtocol
    );
    assert_eq!(
        reg2.compute_by_code("UNKNOWN", &json!({})).unwrap_err(),
        CalcError::UnknownProtocol
    );
    assert_eq!(
        one_way_anova(&[vec![f64::NAN, 1.0], vec![1.0, 2.0]]).unwrap_err(),
        CalcError::NonFiniteInput
    );
    assert_eq!(
        bland_altman(&[1.0, f64::INFINITY, 3.0], &[1.0, 2.0, 3.0]).unwrap_err(),
        CalcError::NonFiniteInput
    );
    assert_eq!(
        evaluate_lot_change(&Ep26Input {
            x_current: vec![0.0, 10.0, 20.0],
            y_candidate: vec![1.0, 10.0, 20.0],
            cd: 5.0,
            rl: 2.0,
            mode: Ep26Mode::Percent,
            prior_lot_drifts: vec![],
            designed_n: None,
        })
        .unwrap_err(),
        CalcError::ZeroCurrentLotValue
    );
}
