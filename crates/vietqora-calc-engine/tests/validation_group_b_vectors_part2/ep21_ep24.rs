use serde_json::{Value, json};
use std::time::Instant;
use vietqora_calc_engine::validation::{ProtocolRegistry, ValidationProtocol};

fn plugin(code: &str) -> (ProtocolRegistry, std::sync::Arc<dyn ValidationProtocol>) {
    let registry = ProtocolRegistry::with_all_22();
    let protocol = registry.get(code).expect("registered protocol").clone();
    (registry, protocol)
}
fn run(code: &str, input: Value) -> Value {
    plugin(code).1.compute(&input).expect("valid vector")
}
fn roc(diseased: Vec<f64>, non_diseased: Vec<f64>, min_auc: f64) -> Value {
    json!({"diseased":diseased,"non_diseased":non_diseased,"higher_is_positive":true,"min_auc":min_auc})
}

#[test]
fn ep21_uses_percent_units_type_six_quantiles_and_guards_zero_reference() {
    let reference = (0..40).map(|i| 1000.0 + i as f64).collect::<Vec<_>>();
    let candidate = reference.iter().map(|r| r * 1.02).collect::<Vec<_>>();
    let output = run(
        "EP21_ED2",
        json!({"reference":reference,"candidate":candidate,"tea_pct":3.0}),
    );
    assert_eq!(output["verdict"], "CONDITIONAL");
    assert!(
        (output["metrics"]["within_tea_pct"]
            .as_f64()
            .expect("within")
            - 100.0)
            .abs()
            < 1e-12
    );
    assert!(
        output["metrics"]["difference_ci95"][0]
            .as_f64()
            .expect("difference")
            > 3.0
    );
    assert_eq!(output["warnings"][0], "SAMPLE_SIZE_UNDER_120");
    let reference = (1..41).map(|i| i as f64).collect::<Vec<_>>();
    let candidate = reference
        .iter()
        .enumerate()
        .map(|(i, r)| r + if i < 3 { 10.0 } else { 0.0 })
        .collect::<Vec<_>>();
    let failed = run(
        "EP21_ED2",
        json!({"reference":reference,"candidate":candidate,"tea_pct":1.0}),
    );
    assert_eq!(failed["verdict"], "FAIL");
    assert!(
        failed["metrics"]["within_tea_pct"]
            .as_f64()
            .expect("within")
            < 95.0
    );
    let r = (1..41).map(|i| i as f64).collect::<Vec<_>>();
    let c = r.iter().map(|v| v + 1.0).collect::<Vec<_>>();
    let out = run(
        "EP21_ED2",
        json!({"reference":r,"candidate":c,"tea_pct":2.0}),
    );
    let rel = out["metrics"]["relative_difference_ci95"][0]
        .as_f64()
        .expect("rel lower");
    let rel_hi = out["metrics"]["relative_difference_ci95"][1]
        .as_f64()
        .expect("rel upper");
    assert!((rel - (2.5 + (100.0 / 39.0 - 2.5) * 0.025)).abs() < 1e-12);
    assert!((rel_hi - 98.75).abs() < 1e-12);
    assert!(
        (out["metrics"]["difference_ci95"][0]
            .as_f64()
            .expect("lower")
            - 1.0)
            .abs()
            < 1e-12
    );
    assert!(
        (out["metrics"]["difference_ci95"][1]
            .as_f64()
            .expect("upper")
            - 1.0)
            .abs()
            < 1e-12
    );
    let mut zero = (1..41).map(|i| i as f64).collect::<Vec<_>>();
    zero[0] = 0.0;
    let c = zero.clone();
    assert!(
        plugin("EP21_ED2")
            .1
            .compute(&json!({"reference":zero,"candidate":c,"tea_pct":2.0}))
            .is_err()
    );
}

#[test]
fn ep24_auc_ties_delong_verdict_orientation_and_endpoints() {
    let output = run(
        "EP24_A2",
        roc(
            vec![1.0, 2.0, 3.0, 3.0, 4.0],
            vec![1.0, 2.0, 2.0, 3.0, 5.0],
            0.4,
        ),
    );
    let m = &output["metrics"];
    assert!((m["auc"].as_f64().expect("auc") - 0.54).abs() < 1e-12);
    let se = (0.083_f64 / 5.0 + 0.123_f64 / 5.0).sqrt();
    assert!((m["se_auc"].as_f64().expect("se") - se).abs() < 1e-12);
    let points = m["points"].as_array().expect("points");
    assert_eq!(points[0]["fpr"], 0.0);
    assert_eq!(points[0]["sensitivity"], 0.0);
    assert_eq!(points.last().expect("last")["fpr"], 1.0);
    assert_eq!(points.last().expect("last")["sensitivity"], 1.0);
    assert!(points.last().expect("last")["threshold"].is_null());
    assert_eq!(output["verdict"], "CONDITIONAL");
    assert_eq!(
        run(
            "EP24_A2",
            roc(
                vec![5.0, 6.0, 7.0, 8.0, 9.0],
                vec![0.0, 1.0, 2.0, 3.0, 4.0],
                0.8
            )
        )["verdict"],
        "PASS"
    );
    assert_eq!(
        run(
            "EP24_A2",
            roc(
                vec![0.0, 1.0, 2.0, 3.0, 4.0],
                vec![5.0, 6.0, 7.0, 8.0, 9.0],
                0.8
            )
        )["verdict"],
        "FAIL"
    );
    let reverse = run(
        "EP24_A2",
        json!({"diseased":[0.0,1.0,2.0,3.0,4.0],"non_diseased":[5.0,6.0,7.0,8.0,9.0],"higher_is_positive":false,"min_auc":0.95}),
    );
    assert_eq!(reverse["metrics"]["auc"], 1.0);
    assert_eq!(reverse["warnings"][0], "PERFECT_SEPARATION_DEGENERATE_SE");
    let lower = run(
        "EP24_A2",
        json!({"diseased":[-1.0,-2.0,-3.0,-3.0,-4.0],"non_diseased":[-1.0,-2.0,-2.0,-3.0,-5.0],"higher_is_positive":false,"min_auc":0.4}),
    );
    assert!((lower["metrics"]["auc"].as_f64().expect("auc") - 0.54).abs() < 1e-12);
    assert!((lower["metrics"]["se_auc"].as_f64().expect("se") - se).abs() < 1e-12);
}

#[test]
fn ep24_roc_scaling_and_max_series_limit() {
    let protocol = plugin("EP24_A2").1;
    let input = json!({"diseased":(0..1000).map(|i|i as f64+2000.0).collect::<Vec<_>>(),"non_diseased":(0..1000).map(|i|i as f64).collect::<Vec<_>>(),"higher_is_positive":true,"min_auc":0.5});
    let start = Instant::now();
    let out = protocol.compute(&input).expect("ROC computed");
    assert!(start.elapsed().as_millis() < 50);
    assert!(out["metrics"]["points"].as_array().expect("points").len() <= 250);
    let oversized = json!({"diseased":vec![1.0;2501],"non_diseased":vec![0.0;2500],"higher_is_positive":true,"min_auc":0.5});
    assert!(plugin("EP24_A2").1.compute(&oversized).is_err());
}
