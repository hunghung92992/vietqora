use serde_json::Value;
use vietqora_calc_engine::validation::{ProtocolRegistry, ValidationProtocol};

#[path = "validation_group_b_vectors_part2/ep21_ep24.rs"]
mod ep21_ep24;
#[path = "validation_group_b_vectors_part2/ep34_ep35.rs"]
mod ep34_ep35;
fn plugin(code: &str) -> (ProtocolRegistry, std::sync::Arc<dyn ValidationProtocol>) {
    let registry = ProtocolRegistry::with_all_22();
    let protocol = registry.get(code).expect("registered protocol").clone();
    (registry, protocol)
}
#[test]
fn all_eight_group_b_sample_payloads_pass_and_are_json_finite() {
    for code in [
        "EP05_A3",
        "EP07_EP37",
        "EP10_A3",
        "CARRYOVER",
        "EP21_ED2",
        "EP24_A2",
        "EP34_DILUTION",
        "EP35_EP25_SAMPLE",
    ] {
        let protocol = plugin(code).1;
        let output = protocol
            .compute(&protocol.sample_payload())
            .expect("sample computes");
        assert_eq!(output["verdict"], "PASS", "{code}: {output}");
        no_nonfinite(&output);
    }
}
fn no_nonfinite(value: &Value) {
    match value {
        Value::Number(number) => assert!(number.as_f64().is_none_or(f64::is_finite)),
        Value::Array(values) => values.iter().for_each(no_nonfinite),
        Value::Object(map) => map.values().for_each(no_nonfinite),
        _ => {}
    }
}
