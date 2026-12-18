use serde_json::json;
use vietqora_calc_engine::validation::{ProtocolRegistry, ValidationProtocol};

fn plugin(code: &str) -> (ProtocolRegistry, std::sync::Arc<dyn ValidationProtocol>) {
    let registry = ProtocolRegistry::with_all_22();
    let protocol = registry.get(code).expect("registered protocol").clone();
    (registry, protocol)
}
fn run(code: &str, input: serde_json::Value) -> serde_json::Value {
    plugin(code).1.compute(&input).expect("valid vector")
}

#[test]
fn ep34_stops_contiguous_dilution_chain_at_first_failed_level() {
    let out = run(
        "EP34_DILUTION",
        json!({"levels":[{"dilution_factor":8.0,"expected":100.0,"diluted_replicates":[1.0,1.1]},{"dilution_factor":2.0,"expected":100.0,"diluted_replicates":[49.0,50.0]},{"dilution_factor":4.0,"expected":100.0,"diluted_replicates":[35.0,36.0]}],"allowable_bias_pct":10.0}),
    );
    assert_eq!(out["metrics"]["max_dilution_factor"], 2.0);
    assert_eq!(out["verdict"], "FAIL");
    let first = run(
        "EP34_DILUTION",
        json!({"levels":[{"dilution_factor":2.0,"expected":100.0,"diluted_replicates":[10.0,11.0]},{"dilution_factor":4.0,"expected":100.0,"diluted_replicates":[24.5,25.0]}],"allowable_bias_pct":10.0}),
    );
    assert!(first["metrics"]["max_dilution_factor"].is_null());
    let zero = run(
        "EP34_DILUTION",
        json!({"levels":[{"dilution_factor":2.0,"expected":100.0,"diluted_replicates":[-1.0,1.0]}],"allowable_bias_pct":200.0}),
    );
    assert!(zero["metrics"]["levels"][0]["cv_pct"].is_null());
    assert!(
        plugin("EP34_DILUTION")
            .1
            .compute(&json!({"levels":[],"allowable_bias_pct":10.0}))
            .is_err()
    );
    let levels=(0..2501).map(|i|json!({"dilution_factor":i as f64+2.0,"expected":100.0,"diluted_replicates":[49.0,50.0]})).collect::<Vec<_>>();
    assert!(
        plugin("EP34_DILUTION")
            .1
            .compute(&json!({"levels":levels,"allowable_bias_pct":10.0}))
            .is_err()
    );
}

#[test]
fn ep35_tube_percent_conditional_and_stability_time_are_correct() {
    let a = vec![100.0; 10];
    let b = [
        100.0, 100.2, 100.4, 100.6, 100.8, 101.0, 101.2, 101.4, 101.6, 101.8,
    ]
    .to_vec();
    let tube = run(
        "EP35_EP25_SAMPLE",
        json!({"mode":"TUBE_EQUIVALENCE","primary":a,"candidate":b,"allowable_bias":1.0,"max_drift":5.0}),
    );
    assert!((tube["metrics"]["mean_diff_pct"].as_f64().expect("pct") - 0.9).abs() < 1e-12);
    assert_eq!(tube["verdict"], "CONDITIONAL");
    let times = [0.0, 1.0, 2.0, 3.0, 4.0, 5.0];
    let pts = times
        .iter()
        .map(|t| json!({"time_hours":t,"values":[100.0-0.1*t-0.002,100.0-0.1*t+0.002]}))
        .collect::<Vec<_>>();
    let stable = run(
        "EP35_EP25_SAMPLE",
        json!({"mode":"SAMPLE_STABILITY","timepoints":pts,"target_hours":40.0,"max_drift":5.0,"allowable_bias":1.0}),
    );
    assert!((stable["metrics"]["intercept"].as_f64().expect("intercept") - 100.0).abs() < 1e-12);
    assert!((stable["metrics"]["slope"].as_f64().expect("slope") + 0.1).abs() < 1e-12);
    assert!(
        (40.0..=50.0).contains(
            &stable["metrics"]["estimated_stability_hours"]
                .as_f64()
                .expect("hours")
        )
    );
    let flat = times
        .iter()
        .map(|t| json!({"time_hours":t,"values":[100.0,100.0]}))
        .collect::<Vec<_>>();
    let out = run(
        "EP35_EP25_SAMPLE",
        json!({"mode":"SAMPLE_STABILITY","timepoints":flat,"target_hours":40.0,"max_drift":5.0,"allowable_bias":1.0}),
    );
    assert_eq!(out["metrics"]["is_unbounded"], true);
    assert!(out["metrics"]["estimated_stability_hours"].is_null());
    assert_eq!(out["verdict"], "PASS");
    let same = [1.0, 1.0, 1.0]
        .iter()
        .map(|t| json!({"time_hours":t,"values":[100.0,100.1]}))
        .collect::<Vec<_>>();
    let error=plugin("EP35_EP25_SAMPLE").1.compute(&json!({"mode":"SAMPLE_STABILITY","timepoints":same,"target_hours":4.0,"max_drift":5.0,"allowable_bias":1.0})).err();
    assert_eq!(
        error,
        Some(vietqora_calc_engine::CalcError::DegenerateRegressionInput)
    );
}
