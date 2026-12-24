use insta::assert_json_snapshot;
use proptest::prelude::*;
use vietqora_calc_engine::bi::{
    EqaRoundInput, ExecutiveQiRawInput, compute_executive_qis, pearson_correlation,
};
use vietqora_calc_engine::iqc::limits;
use vietqora_calc_engine::iqc::westgard::{QcPoint, WestgardConfig, evaluate};
use vietqora_calc_engine::iso2429::{StarLevel, load_manifest};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn control_limits_are_deterministic_for_finite_inputs(
        mean in -1.0e6f64..1.0e6,
        sd in 1.0e-6f64..1.0e6,
    ) {
        let first = limits::control_limits(mean, sd);
        let second = limits::control_limits(mean, sd);
        prop_assert_eq!(first, second);
        prop_assert!(first.is_ok());
    }

    #[test]
    fn invalid_standard_deviations_are_rejected(
        mean in -1.0e6f64..1.0e6,
        sd in -1.0e6f64..=0.0,
    ) {
        prop_assert!(limits::control_limits(mean, sd).is_err());
    }

    #[test]
    fn westgard_evaluate_preserves_length_and_determinism(
        sdis in proptest::collection::vec(-8.0f64..8.0, 1..40),
    ) {
        let points: Vec<QcPoint> = sdis
            .iter()
            .enumerate()
            .map(|(idx, &sdi)| QcPoint {
                run_key: (idx / 2) as u64,
                level_no: if idx % 2 == 0 { 1 } else { 2 },
                lot_key: "LOT-A".to_owned(),
                sdi,
                excluded: false,
            })
            .collect();
        let cfg = WestgardConfig::default();
        let out_a = evaluate(&points, &cfg);
        let out_b = evaluate(&points, &cfg);
        prop_assert_eq!(out_a.len(), points.len());
        prop_assert_eq!(out_a, out_b);
    }

    #[test]
    fn pearson_correlation_is_clamped_and_symmetric(
        pairs in proptest::collection::vec((-1.0e4f64..1.0e4, -1.0e4f64..1.0e4), 3..50),
    ) {
        let forward = pearson_correlation(&pairs).expect("finite pairs");
        let swapped: Vec<(f64, f64)> = pairs.iter().map(|&(x, y)| (y, x)).collect();
        let reverse = pearson_correlation(&swapped).expect("finite swapped pairs");
        match (forward, reverse) {
            (Some(a), Some(b)) => {
                prop_assert!((-1.0..=1.0).contains(&a.r));
                prop_assert!((a.r - b.r).abs() < 1e-9);
                prop_assert_eq!(a.strength, b.strength);
            }
            (None, None) => {}
            other => prop_assert!(false, "asymmetric correlation: {other:?}"),
        }
    }
}

#[test]
fn snapshot_iso2429_manifest_baseline_counts() {
    let manifest = load_manifest().expect("manifest");
    let summary = serde_json::json!({
        "chapters": manifest.chapters.len(),
        "criteria": manifest.criteria_count(),
        "sub_items": manifest.sub_item_count(),
        "max_score": manifest.total_max_score(),
        "star1": manifest.star_count(StarLevel::Star1),
        "star3": manifest.star_count(StarLevel::Star3),
    });
    assert_json_snapshot!(summary, @r###"
    {
      "chapters": 12,
      "criteria": 169,
      "max_score": 268,
      "star1": 15,
      "star3": 18,
      "sub_items": 226
    }
    "###);
}

#[test]
fn snapshot_executive_qis_hides_financial_fields_when_disabled() {
    let input = ExecutiveQiRawInput {
        sigma_values: vec![6.0, 5.5, 3.0],
        iqc_passed_runs: 9,
        iqc_total_runs: 10,
        iqc_hard_lock_count: 1,
        iqc_excluded_points: 0,
        eqa_rounds: vec![
            EqaRoundInput {
                passed: true,
                is_void: false,
            },
            EqaRoundInput {
                passed: false,
                is_void: true,
            },
        ],
        capa_open_count: 1,
        capa_overdue_count: 0,
        capa_closed_on_time: 4,
        capa_total_closed: 4,
        equipment_scheduled_hours: 100.0,
        equipment_downtime_hours: 2.0,
        equipment_failure_count: 1,
        equipment_total_repair_hours: 2.0,
        equipment_active_count: 5,
        equipment_overdue_calibration_count: 0,
        expired_or_wasted_qty: 2.0,
        total_issued_and_wasted_qty: 100.0,
        inventory_value_vnd: Some(9_999_000.0),
        waste_cost_vnd: Some(150_000.0),
        procurement_spend_vnd: Some(4_500_000.0),
        validated_tests: 20,
        total_active_tests: 20,
        alerts_resolved_within_sla: 10,
        total_resolved_alerts: 10,
        lis_disconnect_over_5m: 0,
        include_financial: false,
    };
    let qis = compute_executive_qis(&input).expect("valid executive qis");
    let json = serde_json::to_value(&qis).expect("serialize");
    assert!(json.get("inventory_value_vnd").is_none());
    assert!(json["inventory"].get("inventory_value_vnd").is_none());
    assert_json_snapshot!(json["eqa"], @r###"
    {
      "pass_rate_pct": 100.0,
      "passed_rounds": 1,
      "valid_rounds": 1
    }
    "###);
}
