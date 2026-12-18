use serde_json::{Value, json};
use vietqora_calc_engine::validation::{
    ProtocolRegistry, ValidationProtocol, stats::chi2_quantile,
};

fn plugin(code: &str) -> (ProtocolRegistry, std::sync::Arc<dyn ValidationProtocol>) {
    let registry = ProtocolRegistry::with_all_22();
    let protocol = registry.get(code).expect("registered protocol").clone();
    (registry, protocol)
}
fn run(code: &str, input: Value) -> Value {
    plugin(code).1.compute(&input).expect("valid vector")
}
fn nested_days() -> Value {
    let offsets = [-2.0, -1.0, 0.0, 1.0, 2.0];
    json!({"days":offsets.iter().map(|d|(0..2).map(|r|{let run=if r==0{-0.5}else{0.5};vec![100.0+d+run-0.25,100.0+d+run+0.25]}).collect::<Vec<_>>()).collect::<Vec<_>>(),"claim_r":1.0,"claim_wl":2.0})
}

#[test]
fn ep05_balanced_nested_anova_and_chi_square_intervals_match_golden_vector() {
    let output = run("EP05_A3", nested_days());
    let m = &output["metrics"];
    assert!((m["s_r"].as_f64().expect("sr") - 0.125f64.sqrt()).abs() < 1e-12);
    assert!((m["s_run"].as_f64().expect("srun") - 0.4375f64.sqrt()).abs() < 1e-12);
    assert!((m["s_day"].as_f64().expect("sday") - 1.5).abs() < 1e-12);
    assert!((m["s_wl"].as_f64().expect("swl") - 2.8125f64.sqrt()).abs() < 1e-12);
    let df = 2.8125f64.powi(2)
        / (2.5f64.powi(2) / 4.0 + 0.25f64.powi(2) / 5.0 + 0.0625f64.powi(2) / 10.0);
    assert!((m["df_satterthwaite"].as_f64().expect("df") - df).abs() < 1e-12);
    let q_e_lo = chi2_quantile(0.025, 10.0).expect("chi lower");
    let q_e_hi = chi2_quantile(0.975, 10.0).expect("chi upper");
    let expected_r = [
        0.125f64.sqrt() * (10.0 / q_e_hi).sqrt(),
        0.125f64.sqrt() * (10.0 / q_e_lo).sqrt(),
    ];
    for (got, want) in m["ci95_s_r"]
        .as_array()
        .expect("ci r")
        .iter()
        .zip(expected_r)
    {
        assert!((got.as_f64().expect("ci") - want).abs() < 1e-12);
    }
    let q_w_lo = chi2_quantile(0.025, df).expect("chi wl lower");
    let q_w_hi = chi2_quantile(0.975, df).expect("chi wl upper");
    let expected_w = [
        2.8125f64.sqrt() * (df / q_w_hi).sqrt(),
        2.8125f64.sqrt() * (df / q_w_lo).sqrt(),
    ];
    for (got, want) in m["ci95_s_wl"]
        .as_array()
        .expect("ci wl")
        .iter()
        .zip(expected_w)
    {
        assert!((got.as_f64().expect("ci") - want).abs() < 1e-12);
    }
}

#[test]
fn ep05_zero_mean_claim_and_unbalanced_design_are_handled() {
    let mut zero = nested_days();
    for v in zero["days"]
        .as_array_mut()
        .expect("days")
        .iter_mut()
        .flat_map(|d| d.as_array_mut().expect("runs"))
        .flat_map(|r| r.as_array_mut().expect("replicates"))
    {
        *v = json!(0.0);
    }
    let output = run("EP05_A3", zero);
    assert!(output["metrics"]["cv_r_pct"].is_null());
    assert_eq!(output["verdict"], "PASS");
    let mut fail = nested_days();
    fail["claim_wl"] = json!(0.5);
    assert_eq!(run("EP05_A3", fail)["verdict"], "FAIL");
    let mut unbalanced = nested_days();
    unbalanced["days"][0][0].as_array_mut().expect("rep").pop();
    assert!(plugin("EP05_A3").1.compute(&unbalanced).is_err());
}

fn interference(diffs: &[f64], d_max: f64) -> Value {
    json!({"interference":[{"control":vec![10.0;diffs.len()],"test":diffs.iter().map(|d|10.0+d).collect::<Vec<_>>(),"d_max":d_max}]})
}
#[test]
fn ep07_diff_percent_and_three_ci_verdict_states_are_correct() {
    let pass = run("EP07_EP37", interference(&[1.0, 1.0, 1.0, 1.0], 2.0));
    assert_eq!(pass["verdict"], "PASS");
    assert!(
        (pass["metrics"]["interference"][0]["diff_pct"]
            .as_f64()
            .expect("pct")
            - 10.0)
            .abs()
            < 1e-12
    );
    let conditional = run("EP07_EP37", interference(&[1.8, 2.0, 1.8, 2.0], 2.0));
    assert_eq!(conditional["verdict"], "CONDITIONAL");
    assert!(
        !conditional["warnings"]
            .as_array()
            .expect("warnings")
            .is_empty()
    );
    let fail = run("EP07_EP37", interference(&[2.1, 2.1, 2.1, 2.1], 2.0));
    assert_eq!(fail["verdict"], "FAIL");
    assert!(
        plugin("EP07_EP37")
            .1
            .compute(&json!({"interference":[],"recovery":[]}))
            .is_err()
    );
    let zero_mean = run(
        "EP07_EP37",
        json!({"interference":[{"control":[-1.0,1.0],"test":[0.0,2.0],"d_max":2.0}]}),
    );
    assert!(zero_mean["metrics"]["interference"][0]["diff_pct"].is_null());
    let invalid = json!({"recovery":[{"measured_base":1.0,"measured_spiked":2.0,"expected_spike":1.0,"min_pct":0.0,"max_pct":100.0}]});
    assert!(plugin("EP07_EP37").1.compute(&invalid).is_err());
    let overflow = json!({"interference":[{"control":[-1.0e308,1.0e308],"test":[1.0e308,-1.0e308],"d_max":1.0e308}]});
    assert!(plugin("EP07_EP37").1.compute(&overflow).is_err());
}

fn ep10_payload(carry: f64, nonlinear: f64, day_drift: f64) -> Value {
    let levels = [90.0, 100.0, 110.0];
    let pattern = [1usize, 2, 0, 1, 1, 0, 0, 2, 2, 1];
    let days = (0..9)
        .map(|d| {
            (0..10)
                .map(|p| {
                    let x: f64 = levels[pattern[p]];
                    if p == 0 {
                        return x;
                    }
                    let prev = levels[pattern[p - 1]];
                    let noise = (((d * 7 + p * 3) % 11) as f64 - 5.0) * 0.001;
                    x + 0.2
                        + 0.001 * (x - 100.0)
                        + nonlinear * (x - 100.0).powi(2)
                        + carry * (prev - 100.0)
                        + 0.03 * (p as f64 - 5.0)
                        + day_drift * (d as f64 - 4.0)
                        + noise
                })
                .collect::<Vec<_>>()
        })
        .collect::<Vec<_>>();
    json!({"days":days,"low":90.0,"mid":100.0,"high":110.0,"allowable_bias":5.0})
}
#[test]
fn ep10_nine_day_regression_recovers_carryover_nonlinearity_and_day_drift() {
    let output = run("EP10_A3", ep10_payload(0.012, 0.0007, 0.08));
    let c = &output["metrics"]["coefficients"];
    assert!((c["carryover"]["estimate"].as_f64().expect("carry") - 0.012).abs() < 0.001);
    assert!((c["nonlinearity"]["estimate"].as_f64().expect("nonlinear") - 0.0007).abs() < 0.0001);
    assert!(
        (c["day_to_day_drift"]["estimate"]
            .as_f64()
            .expect("day drift")
            - 0.08)
            .abs()
            < 0.002
    );
    assert_eq!(
        plugin("EP10_A3")
            .1
            .compute(&plugin("EP10_A3").1.sample_payload())
            .expect("sample")["verdict"],
        "PASS"
    );
}

#[test]
fn carryover_uses_broughton_ratio_and_validates_limits() {
    let input = json!({"cycles":[[110.0,108.0,105.0,10.5,10.2,10.0]],"max_carryover_pct":15.0,"error_limit":2.0});
    let out = run("CARRYOVER", input.clone());
    assert!(
        (out["metrics"]["cycles"][0]["k_pct"].as_f64().expect("k") - 0.5 / 95.0 * 100.0).abs()
            < 1e-12
    );
    assert_eq!(out["verdict"], "PASS");
    let mut fail = input.clone();
    fail["max_carryover_pct"] = json!(0.1);
    assert_eq!(run("CARRYOVER", fail)["verdict"], "FAIL");
    let mut invalid = input.clone();
    invalid["cycles"][0][2] = json!(10.0);
    assert!(plugin("CARRYOVER").1.compute(&invalid).is_err());
    let mut negative = input;
    negative["error_limit"] = json!(-1.0);
    assert!(plugin("CARRYOVER").1.compute(&negative).is_err());
    let oversized = json!({"cycles":vec![[110.0,108.0,105.0,10.5,10.2,10.0];5001],"max_carryover_pct":5.0,"error_limit":2.0});
    assert!(plugin("CARRYOVER").1.compute(&oversized).is_err());
    let overflow = json!({"cycles":[[1.0,1.0,1.0e308,1.0e308,-1.0e308,-1.0e308]],"max_carryover_pct":5.0,"error_limit":2.0});
    assert!(plugin("CARRYOVER").1.compute(&overflow).is_err());
}
