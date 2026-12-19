use vietqora_calc_engine::bi::{
    CapaCause5M, CorrelationStrength, EqaRoundInput, ExecutiveQiRawInput, LabBenchmarkInput,
    compute_capa_pareto_5m, compute_equipment_reliability, compute_executive_qis,
    pearson_correlation, rank_multi_lab_benchmark,
};

fn raw() -> ExecutiveQiRawInput {
    ExecutiveQiRawInput {
        sigma_values: vec![6.0, 5.5, 2.9, 3.0],
        iqc_passed_runs: 8,
        iqc_total_runs: 10,
        iqc_hard_lock_count: 2,
        iqc_excluded_points: 1,
        eqa_rounds: vec![
            EqaRoundInput {
                passed: true,
                is_void: false,
            },
            EqaRoundInput {
                passed: false,
                is_void: false,
            },
            EqaRoundInput {
                passed: true,
                is_void: true,
            },
        ],
        capa_open_count: 2,
        capa_overdue_count: 1,
        capa_closed_on_time: 3,
        capa_total_closed: 4,
        equipment_scheduled_hours: 720.0,
        equipment_downtime_hours: 12.0,
        equipment_failure_count: 3,
        equipment_total_repair_hours: 9.0,
        equipment_active_count: 4,
        equipment_overdue_calibration_count: 1,
        expired_or_wasted_qty: 5.0,
        total_issued_and_wasted_qty: 100.0,
        inventory_value_vnd: Some(1000.0),
        waste_cost_vnd: Some(20.0),
        procurement_spend_vnd: Some(500.0),
        validated_tests: 90,
        total_active_tests: 100,
        alerts_resolved_within_sla: 8,
        total_resolved_alerts: 10,
        lis_disconnect_over_5m: 2,
        include_financial: false,
    }
}

#[test]
fn tv_bi_01_reliability_and_boundaries() {
    let result = compute_equipment_reliability(720.0, 12.0, 3, 9.0).expect("valid");
    assert!((result.uptime_pct.unwrap() - 98.3333333333).abs() < 1e-9);
    assert_eq!(result.mtbf_hours, Some(236.0));
    assert_eq!(result.mttr_hours, Some(3.0));
    let zero = compute_equipment_reliability(0.0, 0.0, 0, 0.0).expect("zero boundary");
    assert_eq!(zero.uptime_pct, None);
    assert_eq!(zero.mtbf_hours, None);
    assert!(compute_equipment_reliability(1.0, 2.0, 1, 0.0).is_err());
    assert!(compute_equipment_reliability(f64::NAN, 0.0, 1, 0.0).is_err());
}

#[test]
fn tv_bi_02_executive_qis_filters_void_and_hides_finance() {
    let result = compute_executive_qis(&raw()).expect("valid");
    assert_eq!(result.iqc.sigma_ge_6_count, 1);
    assert_eq!(result.iqc.sigma_3_to_lt_6_count, 2);
    assert_eq!(result.iqc.sigma_lt_3_count, 1);
    assert_eq!(result.eqa.valid_rounds, 2);
    assert_eq!(result.eqa.passed_rounds, 1);
    assert_eq!(result.inventory.inventory_value_vnd, None);
    assert_eq!(result.inventory.waste_cost_vnd, None);
    assert_eq!(result.inventory.procurement_spend_vnd, None);
}

#[test]
fn tv_bi_03_empty_rates_are_finite_and_bad_counts_rejected() {
    let mut input = raw();
    input.iqc_passed_runs = 0;
    input.iqc_total_runs = 0;
    input.eqa_rounds.clear();
    input.capa_closed_on_time = 0;
    input.capa_total_closed = 0;
    input.expired_or_wasted_qty = 0.0;
    input.total_issued_and_wasted_qty = 0.0;
    input.validated_tests = 0;
    input.total_active_tests = 0;
    input.alerts_resolved_within_sla = 0;
    input.total_resolved_alerts = 0;
    let result = compute_executive_qis(&input).expect("empty denominators are valid");
    assert!(result.iqc.pass_rate_pct.unwrap_or(0.0).is_finite());
    assert!(result.capa.closed_on_time_pct.unwrap_or(0.0).is_finite());
    input.iqc_passed_runs = 1;
    assert!(compute_executive_qis(&input).is_err());
    input.iqc_passed_runs = 0;
    input.expired_or_wasted_qty = 10.0;
    input.total_issued_and_wasted_qty = 5.0;
    assert!(compute_executive_qis(&input).is_err());
}

#[test]
fn tv_bi_04_pareto_is_deterministic_and_closes_at_100() {
    let causes = [
        CapaCause5M::Material,
        CapaCause5M::Man,
        CapaCause5M::Machine,
        CapaCause5M::Man,
        CapaCause5M::Machine,
        CapaCause5M::Other,
    ];
    let result = compute_capa_pareto_5m(&causes).expect("valid");
    assert_eq!(result[0].cause, CapaCause5M::Man);
    assert_eq!(result[1].cause, CapaCause5M::Machine);
    assert_eq!(result.last().map(|item| item.cumulative_pct), Some(100.0));
    assert!(compute_capa_pareto_5m(&[]).expect("empty").is_empty());
}

#[test]
fn tv_bi_05_pearson_handles_perfect_and_degenerate_data() {
    let positive = pearson_correlation(&[(1.0, 2.0), (2.0, 4.0), (3.0, 6.0)])
        .expect("valid")
        .expect("defined");
    assert_eq!(positive.r, 1.0);
    assert_eq!(positive.strength, CorrelationStrength::Strong);
    assert_eq!(
        pearson_correlation(&[(1.0, 3.0), (2.0, 2.0), (3.0, 1.0)])
            .expect("valid")
            .expect("defined")
            .r,
        -1.0
    );
    assert!(
        pearson_correlation(&[(1.0, 2.0), (1.0, 3.0), (1.0, 4.0)])
            .expect("constant")
            .is_none()
    );
    assert!(
        pearson_correlation(&[(1.0, 2.0), (2.0, 4.0)])
            .expect("short")
            .is_none()
    );
    assert!(pearson_correlation(&[(1.0, 2.0), (2.0, f64::INFINITY), (3.0, 6.0)]).is_err());
}

#[test]
fn tv_bi_06_benchmark_authorization_ranking_and_percentiles() {
    let labs = vec![
        LabBenchmarkInput {
            lab_code: "B".into(),
            pillar_scores: [80.0; 6],
        },
        LabBenchmarkInput {
            lab_code: "A".into(),
            pillar_scores: [80.0; 6],
        },
        LabBenchmarkInput {
            lab_code: "C".into(),
            pillar_scores: [60.0; 6],
        },
    ];
    assert!(rank_multi_lab_benchmark(false, &labs).is_err());
    assert!(matches!(
        rank_multi_lab_benchmark(
            true,
            &[LabBenchmarkInput {
                lab_code: "   ".into(),
                pillar_scores: [80.0; 6],
            }]
        ),
        Err(vietqora_calc_engine::CalcError::InvalidParameter(
            "lab_code"
        ))
    ));
    let result = rank_multi_lab_benchmark(true, &labs).expect("super admin");
    assert_eq!(result.labs[0].lab_code, "A");
    assert_eq!(result.labs[0].rank, 1);
    assert_eq!(result.labs[1].rank, 2);
    assert_eq!(result.labs[2].rank, 3);
    assert_eq!(result.median_score, 80.0);
    assert_eq!(result.p25_score, 70.0);
    assert_eq!(result.p75_score, 80.0);
}

#[test]
fn tv_bi_07_serialization_is_clean() {
    let result = compute_executive_qis(&raw()).expect("valid");
    let json = serde_json::to_string(&result).expect("serialize");
    assert!(!json.contains("NaN"));
    assert!(!json.contains("Infinity"));
    assert!(!json.contains("inventory_value_vnd"));
    assert!(!json.contains("procurement_spend_vnd"));
    let round_trip: vietqora_calc_engine::bi::ExecutiveQis =
        serde_json::from_str(&json).expect("round-trip");
    assert_eq!(round_trip.iqc.sigma_ge_6_count, result.iqc.sigma_ge_6_count);
}
