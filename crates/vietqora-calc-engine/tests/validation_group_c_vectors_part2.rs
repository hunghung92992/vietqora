use serde_json::json;
use vietqora_calc_engine::CalcError;
use vietqora_calc_engine::validation::{
    ValidationProtocol,
    group_c::{iso11133_media::Iso11133Protocol, m100_ast::M100Protocol, mm03_pcr::Mm03Protocol},
};

fn payload(mode: &str, n: usize, outside: usize) -> serde_json::Value {
    let mut values = vec![5.0; n];
    for value in values.iter_mut().take(outside) {
        *value = 20.0;
    }
    json!({"mode":mode,"observed_values":values,"qc_min":1.0,"qc_max":10.0})
}

#[test]
fn iso11133_productivity_selectivity_sterility_and_finite_guards() {
    let protocol = Iso11133Protocol;
    let selective = protocol.compute(&json!({"sterility_colonies":0,"productivity_tests":[{"selective":true,"n_s":50.0,"n_0":100.0,"d_0":3.0,"d_s":1.0,"specificity_passed":true}]})).expect("valid selective test");
    assert_eq!(selective["verdict"], "PASS");
    let low_selectivity = protocol
        .compute(&json!({"sterility_colonies":0,"productivity_tests":[{"selective":true,"n_s":70.0,"n_0":100.0,"d_0":2.9,"d_s":1.0,"specificity_passed":true}]}))
        .expect("selectivity failure result");
    assert_eq!(low_selectivity["verdict"], "FAIL");
    let specificity_fail = protocol
        .compute(&json!({"sterility_colonies":0,"productivity_tests":[{"selective":false,"n_s":80.0,"n_0":100.0,"d_0":0.0,"d_s":0.0,"specificity_passed":false}]}))
        .expect("specificity failure result");
    assert_eq!(specificity_fail["verdict"], "FAIL");
    let nonselective = protocol.compute(&json!({"sterility_colonies":0,"productivity_tests":[{"selective":false,"n_s":69.0,"n_0":100.0,"d_0":0.0,"d_s":0.0,"specificity_passed":true}]})).expect("valid productivity test");
    assert_eq!(nonselective["verdict"], "FAIL");
    let threshold = protocol.compute(&json!({"sterility_colonies":0,"productivity_tests":[{"selective":false,"n_s":70.0,"n_0":100.0,"d_0":0.0,"d_s":0.0,"specificity_passed":true}]})).expect("exact productivity threshold");
    assert_eq!(threshold["verdict"], "PASS");
    let sterile_fail = protocol.compute(&json!({"sterility_colonies":1,"productivity_tests":[{"selective":true,"n_s":80.0,"n_0":100.0,"d_0":4.0,"d_s":1.0,"specificity_passed":true}]})).expect("sterility result");
    assert_eq!(sterile_fail["verdict"], "FAIL");
    assert_eq!(sterile_fail["warnings"][0], "STERILITY_FAILED");
    assert_eq!(protocol.compute(&json!({"sterility_colonies":0,"productivity_tests":[{"selective":false,"n_s":-1.0,"n_0":1.0,"d_0":1.0,"d_s":0.0,"specificity_passed":true}]})), Err(CalcError::InvalidParameter("media_count")));
    assert_eq!(protocol.compute(&json!({"sterility_colonies":0,"productivity_tests":[{"selective":false,"n_s":1.0,"n_0":1e-310,"d_0":1.0,"d_s":0.0,"specificity_passed":true}]})), Err(CalcError::NonFiniteInput));
}

#[test]
fn m100_plan_specific_outside_range_limits() {
    let protocol = M100Protocol;
    for (n, out) in [(5, 0), (15, 0), (20, 1), (30, 3)] {
        let result = protocol
            .compute(&payload("MIC", n, out))
            .expect("valid M100 plan");
        assert_eq!(result["verdict"], "PASS", "n={n}, outside={out}");
        assert_eq!(result["metrics"]["allowed_outside_count"], out);
    }
    for input in [
        payload("MIC", 5, 1),
        payload("MIC", 15, 1),
        payload("MIC", 20, 2),
        payload("MIC", 30, 4),
    ] {
        assert_eq!(
            protocol.compute(&input).expect("result available")["verdict"],
            "FAIL"
        );
    }
    let extended = protocol
        .compute(&payload("MIC", 40, 2))
        .expect("extended M100 series");
    assert_eq!(extended["verdict"], "PASS");
    assert_eq!(extended["metrics"]["allowed_outside_count"], 2);
    assert_eq!(extended["warnings"][0], "EXTENDED_SERIES_M100_5PCT_RULE");
    assert_eq!(
        protocol.compute(&json!({"mode":"MIC","observed_values":[0.0],"qc_min":1.0,"qc_max":2.0})),
        Err(CalcError::InvalidParameter("mic_value"))
    );
    assert_eq!(
        protocol.compute(
            &json!({"mode":"DISK_DIFFUSION","observed_values":[-0.1],"qc_min":0.0,"qc_max":2.0})
        ),
        Err(CalcError::InvalidParameter("disk_diameter_mm"))
    );
    assert_eq!(
        protocol
            .compute(&json!({"mode":"OTHER","observed_values":[1.0],"qc_min":0.0,"qc_max":2.0})),
        Err(CalcError::InvalidParameter("mode"))
    );
}

#[test]
fn mm03_slope_repeatability_ntc_and_lod_vectors() {
    let protocol = Mm03Protocol;
    let sample = protocol
        .compute(&protocol.sample_payload())
        .expect("valid PCR example");
    let efficiency = sample["metrics"]["efficiency_pct"]
        .as_f64()
        .expect("efficiency value");
    assert!((90.0..=110.0).contains(&efficiency));
    assert!(
        sample["metrics"]["r_squared"]
            .as_f64()
            .is_some_and(|r| r >= 0.98)
    );
    assert_eq!(sample["verdict"], "PASS");
    let mut flat = protocol.sample_payload();
    flat["standard_curve"] = json!([
        {"log10_copies":1.0,"ct_values":[30.0,30.0]},
        {"log10_copies":2.0,"ct_values":[30.0,30.0]},
        {"log10_copies":3.0,"ct_values":[30.0,30.0]},
        {"log10_copies":4.0,"ct_values":[30.0,30.0]}
    ]);
    let flat_result = protocol.compute(&flat).expect("flat PCR curve");
    assert_eq!(flat_result["metrics"]["r_squared"], 0.0);
    assert!(flat_result["metrics"]["efficiency_pct"].is_null());
    assert_eq!(flat_result["verdict"], "FAIL");
    assert_eq!(flat_result["warnings"][0], "INVALID_PCR_SLOPE");
    let mut lod_invalid = protocol.sample_payload();
    lod_invalid["lod_hits"] = json!(21);
    assert_eq!(
        protocol.compute(&lod_invalid),
        Err(CalcError::InvalidParameter("lod_hits"))
    );
    let mut ntc = protocol.sample_payload();
    ntc["ntc_positive_count"] = json!(1);
    assert_eq!(
        protocol.compute(&ntc).expect("NTC fail result")["verdict"],
        "FAIL"
    );
    let mut sd_fail = protocol.sample_payload();
    sd_fail["max_sd_ct"] = json!(0.01);
    assert_eq!(
        protocol
            .compute(&sd_fail)
            .expect("repeatability fail result")["verdict"],
        "FAIL"
    );
    let mut cv_fail = protocol.sample_payload();
    cv_fail["max_cv_ct_pct"] = json!(0.01);
    assert_eq!(
        protocol
            .compute(&cv_fail)
            .expect("CV repeatability fail result")["verdict"],
        "FAIL"
    );
    let mut low_lod = protocol.sample_payload();
    low_lod["lod_total"] = json!(19);
    low_lod["lod_hits"] = json!(19);
    let low_lod_result = protocol
        .compute(&low_lod)
        .expect("low total conditional result");
    assert_eq!(low_lod_result["verdict"], "CONDITIONAL");
    assert_eq!(low_lod_result["warnings"][0], "LOD_TOTAL_UNDER_20");
}
