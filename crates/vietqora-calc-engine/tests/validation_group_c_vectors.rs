use serde_json::{Value, json};
use vietqora_calc_engine::validation::{ProtocolGroup, ProtocolRegistry, ValidationProtocol};
use vietqora_calc_engine::{
    CalcError,
    validation::{
        group_c::{
            ep12_rapid::ReagentEp12Protocol, ep25_stability::ReagentEp25Protocol,
            ep26_lot::ReagentEp26Protocol, iso11133_media::Iso11133Protocol,
            m100_ast::M100Protocol, mm03_pcr::Mm03Protocol,
        },
        stats::{student_t_cdf, student_t_quantile},
    },
};

fn output<P: ValidationProtocol>(protocol: &P, input: Value) -> Value {
    protocol
        .compute(&input)
        .unwrap_or_else(|e| panic!("unexpected error: {e}"))
}
fn assert_close(a: f64, b: f64, tol: f64) {
    assert!((a - b).abs() <= tol, "{a} != {b} within {tol}");
}

#[test]
fn ep26_golden_pair_statistics_and_acceptance_limits() {
    let p = ReagentEp26Protocol;
    let pass = output(
        &p,
        json!({"levels":[{"current_lot_values":[10.0,11.0,12.0],"new_lot_values":[11.0,13.0,13.0],"critical_difference":3.0,"rejection_limit":2.0}]}),
    );
    let level = &pass["metrics"]["levels"][0];
    assert_eq!(pass["verdict"], "PASS");
    assert_close(
        level["mean_diff"].as_f64().unwrap_or(-99.0),
        4.0 / 3.0,
        1e-12,
    );
    assert_close(
        level["sd_diff"].as_f64().unwrap_or(-99.0),
        0.577_350_269_189_625_7,
        1e-12,
    );
    assert_close(
        level["within_cd_rate_pct"].as_f64().unwrap_or(-99.0),
        100.0,
        1e-12,
    );
    let fail = output(
        &p,
        json!({"levels":[{"current_lot_values":[10.0,11.0,12.0],"new_lot_values":[15.0,16.0,17.0],"critical_difference":4.0,"rejection_limit":2.0}]}),
    );
    assert_eq!(fail["verdict"], "FAIL");
    assert_eq!(fail["warnings"][0], "LEVEL_1_EXCEEDS_REJECTION_LIMIT");
    let invalid = json!({"levels":[{"current_lot_values":[1.0,2.0,3.0],"new_lot_values":[1.0,2.0,3.0],"critical_difference":2.0,"rejection_limit":3.0}]});
    assert_eq!(p.compute(&invalid), Err(CalcError::InvalidRejectionLimit));
    let too_short = json!({"levels":[{"current_lot_values":[1.0,2.0],"new_lot_values":[1.0,2.0],"critical_difference":2.0,"rejection_limit":1.0}]});
    assert_eq!(p.compute(&too_short), Err(CalcError::InsufficientPairs));
}

#[test]
fn ep12_golden_wilson_kappa_and_overflow_cases() {
    let p = ReagentEp12Protocol;
    let payload = json!({"tp":90,"fp":10,"fn":10,"tn":90,"invalid_count":0,"min_ppa":80.0,"min_npa":80.0,"max_invalid_rate":1.0});
    let result = output(&p, payload);
    assert_eq!(result["verdict"], "PASS");
    assert_close(
        result["metrics"]["ppa_pct"].as_f64().unwrap_or_default(),
        90.0,
        1e-12,
    );
    assert_close(
        result["metrics"]["npa_pct"].as_f64().unwrap_or_default(),
        90.0,
        1e-12,
    );
    assert_close(
        result["metrics"]["opa_pct"].as_f64().unwrap_or_default(),
        90.0,
        1e-12,
    );
    let ci = &result["metrics"]["wilson_ci_pct"][0];
    assert_close(ci[0].as_f64().unwrap_or_default(), 82.562_9, 0.001);
    assert_close(
        result["metrics"]["se_kappa"].as_f64().unwrap_or_default(),
        0.042_426_406_871_192_85,
        1e-12,
    );
    let conditional = output(
        &p,
        json!({"tp":9,"fp":1,"fn":1,"tn":9,"invalid_count":0,"min_ppa":85.0,"min_npa":85.0,"max_invalid_rate":1.0}),
    );
    assert_eq!(conditional["verdict"], "CONDITIONAL");
    let fail = output(
        &p,
        json!({"tp":8,"fp":2,"fn":2,"tn":8,"invalid_count":5,"min_ppa":90.0,"min_npa":90.0,"max_invalid_rate":10.0}),
    );
    assert_eq!(fail["verdict"], "FAIL");
    let overflow = json!({"tp":u64::MAX,"fp":1,"fn":0,"tn":1,"invalid_count":0,"min_ppa":0.0,"min_npa":0.0,"max_invalid_rate":100.0});
    assert_eq!(
        p.compute(&overflow),
        Err(CalcError::InvalidParameter("overflow"))
    );
    let invalid_overflow = json!({"tp":u64::MAX / 2,"fp":0,"fn":0,"tn":u64::MAX / 2,"invalid_count":2,"min_ppa":0.0,"min_npa":0.0,"max_invalid_rate":100.0});
    assert_eq!(
        p.compute(&invalid_overflow),
        Err(CalcError::InvalidParameter("overflow"))
    );
    let zero_variance = output(
        &p,
        json!({"tp":u64::MAX - 1,"fp":0,"fn":0,"tn":1,"invalid_count":0,"min_ppa":0.0,"min_npa":0.0,"max_invalid_rate":1.0}),
    );
    assert!(zero_variance["metrics"]["kappa"].is_null());
    assert!(zero_variance["metrics"]["se_kappa"].is_null());
    assert_eq!(
        zero_variance["warnings"][0],
        "UNDEFINED_KAPPA_ZERO_VARIANCE"
    );
}

#[test]
fn ep25_regression_uses_every_replicate_and_student_t() {
    let p = ReagentEp25Protocol;
    let result = output(&p, p.sample_payload());
    let df = result["metrics"]["degrees_of_freedom"]
        .as_f64()
        .unwrap_or_default();
    assert_eq!(df, 6.0);
    let tcrit = result["metrics"]["t_critical_one_sided_95"]
        .as_f64()
        .unwrap_or_default();
    assert_close(
        tcrit,
        student_t_quantile(0.95, 6.0).unwrap_or_default(),
        1e-12,
    );
    let slope = result["metrics"]["slope"].as_f64().unwrap_or_default();
    let se = result["metrics"]["se_slope"].as_f64().unwrap_or_default();
    let expected_p = if se <= 1e-15 {
        0.0
    } else {
        2.0 * (1.0 - student_t_cdf((slope / se).abs(), df))
    };
    assert_close(
        result["metrics"]["p_value"].as_f64().unwrap_or_default(),
        expected_p,
        1e-12,
    );
    assert_eq!(result["verdict"], "PASS");
    let uneven = output(
        &p,
        json!({"timepoints":[{"elapsed_days":0.0,"values":[10.0]},{"elapsed_days":1.0,"values":[8.0,8.0,8.0]},{"elapsed_days":2.0,"values":[6.0]},{"elapsed_days":3.0,"values":[4.0,4.0]}],"drift_limit":5.0,"claimed_days":1.0}),
    );
    let xs = [0.0_f64, 1.0, 1.0, 1.0, 2.0, 3.0, 3.0];
    let ys = [10.0_f64, 8.0, 8.0, 8.0, 6.0, 4.0, 4.0];
    let xm = xs.iter().sum::<f64>() / xs.len() as f64;
    let ym = ys.iter().sum::<f64>() / ys.len() as f64;
    let expected_slope = xs
        .iter()
        .zip(ys)
        .map(|(x, y)| (x - xm) * (y - ym))
        .sum::<f64>()
        / xs.iter().map(|x| (x - xm).powi(2)).sum::<f64>();
    assert_close(
        uneven["metrics"]["slope"].as_f64().unwrap_or_default(),
        expected_slope,
        1e-12,
    );
    assert_eq!(uneven["metrics"]["degrees_of_freedom"], 5.0);
    let flat = json!({"timepoints":[{"elapsed_days":0.0,"values":[7.0,7.0]},{"elapsed_days":1.0,"values":[7.0,7.0]},{"elapsed_days":2.0,"values":[7.0,7.0]},{"elapsed_days":3.0,"values":[7.0,7.0]}],"drift_limit":1.0,"claimed_days":30.0});
    let flat_result = output(&p, flat);
    assert_eq!(flat_result["metrics"]["p_value"], 1.0);
    assert_eq!(flat_result["metrics"]["is_unbounded"], true);
    assert!(flat_result["metrics"]["estimated_stability_days"].is_null());
    let fail = output(
        &p,
        json!({"timepoints":[{"elapsed_days":0.0,"values":[10.0,10.1]},{"elapsed_days":1.0,"values":[8.0,8.1]},{"elapsed_days":2.0,"values":[6.0,6.1]},{"elapsed_days":3.0,"values":[4.0,4.1]}],"drift_limit":1.0,"claimed_days":100.0}),
    );
    assert_eq!(fail["verdict"], "FAIL");
}

#[test]
fn registry_group_counts_and_sample_payload_verdicts() {
    let registry = ProtocolRegistry::with_all_22();
    let mut core_codes: Vec<_> = ProtocolRegistry::with_core_a()
        .list_metadata()
        .into_iter()
        .map(|meta| meta.code)
        .collect();
    core_codes.sort_unstable();
    assert_eq!(
        core_codes,
        [
            "EP06_ED2",
            "EP09C",
            "EP12_ED3",
            "EP15_A3",
            "EP17_A2",
            "EP26_ED2",
            "EP28_A3C",
            "ISO_20914_MU"
        ]
    );
    assert_eq!(registry.list_by_group(ProtocolGroup::CoreA).len(), 8);
    assert_eq!(registry.list_by_group(ProtocolGroup::ReagentC).len(), 6);
    assert_eq!(registry.list_metadata().len(), 22);
    for protocol in registry.list_metadata() {
        let plugin = registry.get(protocol.code).expect("registered protocol");
        let result = plugin
            .compute(&plugin.sample_payload())
            .expect("sample computes");
        assert_eq!(result["verdict"], "PASS", "{}", protocol.code);
        let serialized = result.to_string().to_ascii_lowercase();
        assert!(!serialized.contains("nan") && !serialized.contains("inf"));
        assert!(
            !serialized.contains("@")
                && !serialized.contains("patient")
                && !serialized.contains("cccd")
        );
    }
}

#[test]
fn ep12_golden_se_matches_fleiss_cohen_everitt_formula() {
    let p = ReagentEp12Protocol;
    let result = output(
        &p,
        json!({"tp":90,"fp":10,"fn":10,"tn":90,"invalid_count":0,"min_ppa":80.0,"min_npa":80.0,"max_invalid_rate":1.0}),
    );
    let expected = 0.042_426_406_871_192_85_f64;
    assert_close(
        result["metrics"]["se_kappa"].as_f64().unwrap_or_default(),
        expected,
        1e-12,
    );
}

#[test]
fn remaining_c_samples_are_pass_and_finite() {
    let protocols: [&dyn ValidationProtocol; 3] = [&Iso11133Protocol, &M100Protocol, &Mm03Protocol];
    for protocol in protocols {
        let result = protocol
            .compute(&protocol.sample_payload())
            .expect("sample computes");
        assert_eq!(result["verdict"], "PASS", "{}", protocol.metadata().code);
        assert!(!result.to_string().to_ascii_lowercase().contains("nan"));
    }
}
