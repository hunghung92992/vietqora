use crate::validation::{
    group_c::common::{check_series_len, finish_with_warnings},
    registry::{ProtocolGroup, ProtocolMetadata, ProtocolVerdict, ValidationProtocol},
};
use crate::{CalcError, ensure_finite};
use serde::Deserialize;
use serde_json::{Value, json};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Input {
    sterility_colonies: u64,
    productivity_tests: Vec<ProductivityTest>,
}
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ProductivityTest {
    selective: bool,
    n_s: f64,
    n_0: f64,
    d_0: f64,
    d_s: f64,
    #[serde(default)]
    min_pr: Option<f64>,
    specificity_passed: bool,
}
pub struct Iso11133Protocol;

impl ValidationProtocol for Iso11133Protocol {
    fn metadata(&self) -> ProtocolMetadata {
        ProtocolMetadata {
            code: "REAGENT_ISO11133_MEDIA",
            version: "1.0",
            group: ProtocolGroup::ReagentC,
            name_vi: "Môi trường vi sinh",
            standard_ref: "ISO 11133 / CLSI M22",
            description_vi: "Vô khuẩn, năng suất, chọn lọc và đặc hiệu.",
        }
    }
    fn compute(&self, v: &Value) -> Result<Value, CalcError> {
        let x: Input = serde_json::from_value(v.clone()).map_err(|_| CalcError::InvalidPayload)?;
        if x.sterility_colonies > 0 {
            return Ok(finish_with_warnings(
                &self.metadata(),
                ProtocolVerdict::Fail,
                vec!["STERILITY_FAILED".to_owned()],
                json!({"productivity_tests":[],"sterility_colonies":x.sterility_colonies,"sterility_passed":false,"all_tests_pass":false}),
            ));
        }
        if x.productivity_tests.is_empty() {
            return Err(CalcError::MissingSampleValue);
        }
        check_series_len(x.productivity_tests.len())?;
        let mut tests = Vec::new();
        let mut all_pass = x.sterility_colonies == 0;
        for test in x.productivity_tests {
            ensure_finite(&[test.n_s, test.n_0, test.d_0, test.d_s])?;
            if test.n_s < 0.0 || test.n_0 <= 0.0 || test.d_0 < 0.0 || test.d_s < 0.0 {
                return Err(CalcError::InvalidParameter("media_count"));
            }
            let min_pr = test
                .min_pr
                .unwrap_or(if test.selective { 0.50 } else { 0.70 });
            ensure_finite(&[min_pr])?;
            if !(0.0..=1.0).contains(&min_pr) || min_pr == 0.0 {
                return Err(CalcError::InvalidParameter("min_pr"));
            }
            let pr = test.n_s / test.n_0;
            let sf = test.d_0 - test.d_s;
            ensure_finite(&[pr, sf])?;
            let productivity_pass = pr >= min_pr;
            let selectivity_pass = !test.selective || sf >= 2.0;
            let passes = productivity_pass && selectivity_pass && test.specificity_passed;
            all_pass &= passes;
            tests.push(json!({"productivity_ratio":pr,"minimum_pr":min_pr,"selectivity_factor":sf,"selective":test.selective,"specificity_passed":test.specificity_passed,"passes":passes}));
        }
        let warnings = if x.sterility_colonies > 0 {
            vec!["STERILITY_FAILED".to_owned()]
        } else {
            Vec::new()
        };
        Ok(finish_with_warnings(
            &self.metadata(),
            if all_pass {
                ProtocolVerdict::Pass
            } else {
                ProtocolVerdict::Fail
            },
            warnings,
            json!({"productivity_tests":tests,"sterility_colonies":x.sterility_colonies,"sterility_passed":x.sterility_colonies==0,"all_tests_pass":all_pass}),
        ))
    }
    fn sample_payload(&self) -> Value {
        json!({"sterility_colonies":0,"productivity_tests":[{"selective":true,"n_s":80.0,"n_0":100.0,"d_0":4.0,"d_s":1.0,"specificity_passed":true}]})
    }
}
