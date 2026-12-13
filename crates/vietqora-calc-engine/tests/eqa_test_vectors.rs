use vietqora_calc_engine::CalcError;
use vietqora_calc_engine::eqa::{
    AssessmentType, EqaAssessmentInput, EqaVerdict, PeerTier, QcLevels, TrendConfig, TrendRule,
    assess, en_score, evaluate_trend, rule1_above_3, rule2_two_of_three_2s, rule3_four_of_five_1s,
    rule4_trend_6, rule5_nine_x, rule6_split, rule7_alternating_14, z_score_and_bias,
};

const EPS: f64 = 1e-9;

fn quant_input(lab_value: f64) -> EqaAssessmentInput {
    EqaAssessmentInput {
        assessment_type: AssessmentType::Quant,
        sample_code: "S1".to_owned(),
        lab_value: Some(lab_value),
        peer_mean: Some(5.50),
        peer_sd: Some(0.10),
        assigned_value: None,
        u_lab: None,
        u_ref: None,
        peer_qualitative: None,
        lab_qualitative: None,
        semi_quant_lab: None,
        semi_quant_peer: None,
        peer_tier: PeerTier::AllMethods,
    }
}

#[test]
fn tv_027_z_bias_and_verdict() {
    let (z, sdi, bias, verdict) = z_score_and_bias(5.75, 5.50, 0.10).expect("valid vector");
    assert!((z - 2.5).abs() < EPS);
    assert!((sdi - 2.5).abs() < EPS);
    assert!((bias.expect("non-zero mean") - 4.545454545).abs() < 1e-9);
    assert_eq!(verdict, EqaVerdict::Warning);

    let result = assess(&quant_input(5.85)).expect("valid vector");
    assert_eq!(result.verdict, EqaVerdict::Fail);
    assert!((result.metrics.expect("quant metrics").z_score - 3.5).abs() < EPS);
}

#[test]
fn tv_028_en_boundaries() {
    let (score, verdict) = en_score(5.80, 5.50, 0.24, 0.18).expect("valid vector");
    assert!((score - 1.0).abs() < EPS);
    assert_eq!(verdict, EqaVerdict::Pass);

    let (score, verdict) = en_score(5.81, 5.50, 0.24, 0.18).expect("valid vector");
    assert!((score - 1.033333333).abs() < 1e-9);
    assert_eq!(verdict, EqaVerdict::Fail);
}

#[test]
fn eqa_rejects_invalid_numeric_inputs_without_panicking() {
    assert_eq!(
        z_score_and_bias(5.0, 5.0, 0.0).unwrap_err(),
        CalcError::ZeroPeerSd
    );
    assert_eq!(
        z_score_and_bias(f64::NAN, 5.0, 1.0).unwrap_err(),
        CalcError::NonFiniteInput
    );
    assert_eq!(
        en_score(5.0, 5.0, 0.0, 0.0).unwrap_err(),
        CalcError::MissingUncertainty
    );
    assert_eq!(
        en_score(5.0, 5.0, -0.1, 0.2).unwrap_err(),
        CalcError::InvalidUncertainty
    );
}

#[test]
fn two_peer_tiers_are_kept_independent() {
    let mut same = quant_input(5.75);
    same.peer_tier = PeerTier::SameInstrument;
    assert_eq!(
        assess(&same).expect("peer group present").peer_tier,
        PeerTier::SameInstrument
    );
}

#[test]
fn semi_quant_and_qual_are_explicitly_assessed() {
    let semi = EqaAssessmentInput {
        assessment_type: AssessmentType::SemiQuant,
        sample_code: "S2".to_owned(),
        lab_value: None,
        peer_mean: None,
        peer_sd: None,
        assigned_value: None,
        u_lab: None,
        u_ref: None,
        peer_qualitative: None,
        lab_qualitative: None,
        semi_quant_lab: Some(2),
        semi_quant_peer: Some(1),
        peer_tier: PeerTier::AllMethods,
    };
    let result = assess(&semi).expect("valid ordinal vector");
    assert_eq!(result.verdict, EqaVerdict::Warning);
    assert!(result.flags.contains(&"NO_CONTINUOUS_BIAS"));

    let mut qual = semi;
    qual.assessment_type = AssessmentType::Qual;
    qual.semi_quant_lab = None;
    qual.semi_quant_peer = None;
    qual.lab_qualitative = Some(" positive ".to_owned());
    qual.peer_qualitative = Some("POSITIVE".to_owned());
    assert_eq!(
        assess(&qual).expect("valid qualitative vector").verdict,
        EqaVerdict::Pass
    );
}

#[test]
fn missing_sample_and_peer_are_domain_errors() {
    let mut missing_sample = quant_input(5.75);
    missing_sample.sample_code.clear();
    assert_eq!(
        assess(&missing_sample).unwrap_err(),
        CalcError::MissingSampleValue
    );

    let mut missing_peer = quant_input(5.75);
    missing_peer.peer_sd = None;
    assert_eq!(
        assess(&missing_peer).unwrap_err(),
        CalcError::MissingPeerGroup
    );
}

// -----------------------------------------------------------------------------
// CALC-029 — Quy tắc theo dõi chuỗi SDI/Z-score EQA (XN.QTQL.016-BM.01 mục 5.3.6)
// -----------------------------------------------------------------------------

#[test]
fn tv_029_rule1_single_sample_beyond_3() {
    assert!(rule1_above_3(&[0.0, 0.5, 3.01]));
    assert!(rule1_above_3(&[-3.01, 0.0]));
    // Biên: đúng 3.0 chưa kích hoạt (bất đẳng thức nghiêm ngặt `> 3`).
    assert!(!rule1_above_3(&[3.0, -3.0, 0.1]));
}

#[test]
fn tv_029_rule2_two_of_three_same_side_2s() {
    assert!(rule2_two_of_three_2s(&[0.0, 2.0, 2.1]));
    assert!(rule2_two_of_three_2s(&[-2.0, -2.2, 0.5]));
    // Biên: chỉ 1 mẫu vượt 2SD trong 3 mẫu → không kích hoạt.
    assert!(!rule2_two_of_three_2s(&[2.5, 0.1, -0.2]));
}

#[test]
fn tv_029_rule3_four_of_five_same_side_1s() {
    assert!(rule3_four_of_five_1s(&[1.0, 1.1, 1.2, 1.3, 0.0]));
    assert!(rule3_four_of_five_1s(&[-1.0, -1.1, -1.2, -1.3, 0.5]));
    // Biên: 3 trong 5 mẫu vượt 1SD → không kích hoạt.
    assert!(!rule3_four_of_five_1s(&[1.5, 1.4, 1.3, 0.2, 0.1]));
}

#[test]
fn tv_029_rule4_six_consecutive_monotonic() {
    assert!(rule4_trend_6(&[1.0, 1.1, 1.2, 1.3, 1.4, 1.5]));
    assert!(rule4_trend_6(&[1.5, 1.4, 1.3, 1.2, 1.1, 1.0]));
    // Biên: 2 điểm bằng nhau làm đứt xu hướng (đơn điệu nghiêm ngặt).
    assert!(!rule4_trend_6(&[1.0, 1.1, 1.1, 1.3, 1.4, 1.5]));
    assert!(!rule4_trend_6(&[1.0, 1.1, 1.2, 1.3, 1.4]));
}

#[test]
fn tv_029_rule5_nine_consecutive_same_side_of_centre() {
    assert!(rule5_nine_x(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.9]));
    assert!(rule5_nine_x(&[
        -0.1, -0.2, -0.3, -0.4, -0.5, -0.6, -0.7, -0.8, -0.9
    ]));
    // Biên: điểm đúng 0 nằm trên đường trung tâm → ngắt chuỗi.
    assert!(!rule5_nine_x(&[
        0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8, 0.0
    ]));
    assert!(!rule5_nine_x(&[0.1, 0.2, 0.3, 0.4, 0.5, 0.6, 0.7, 0.8]));
}

#[test]
fn tv_029_rule6_split_window_depends_on_qc_levels() {
    let eight = [1.5, -1.5, 1.6, -1.6, 1.7, -1.7, 1.8, -1.8];
    let ten = [1.5, -1.5, 1.6, -1.6, 1.7, -1.7, 1.8, -1.8, 1.9, -1.9];
    // 2 mức QC: cửa sổ 8 mẫu → kích hoạt.
    assert!(rule6_split(&eight, QcLevels::Two));
    // 3 mức QC: cửa sổ 10 mẫu → chưa đủ dữ liệu.
    assert!(!rule6_split(&eight, QcLevels::Three));
    assert!(rule6_split(&ten, QcLevels::Three));
    // Biên: có điểm nằm trong [-1, 1] → không kích hoạt.
    assert!(!rule6_split(
        &[1.5, -1.5, 1.6, -1.6, 0.5, -1.7, 1.8, -1.8],
        QcLevels::Two
    ));
    // Biên: chỉ một bên trung tâm → không kích hoạt.
    assert!(!rule6_split(
        &[1.5, 1.6, 1.7, 1.8, 1.9, 2.0, 2.1, 2.2],
        QcLevels::Two
    ));
}

#[test]
fn tv_029_rule7_fourteen_alternating_samples() {
    let alternating = [
        1.0, -1.0, 1.1, -1.1, 1.2, -1.2, 1.3, -1.3, 1.4, -1.4, 1.5, -1.5, 1.6, -1.6,
    ];
    assert!(rule7_alternating_14(&alternating));
    // Biên: 2 cặp liên tiếp cùng chiều → không kích hoạt.
    let broken = [
        1.0, -1.0, 1.1, -1.1, 1.2, 1.3, -1.3, 1.4, -1.4, 1.5, -1.5, 1.6, -1.6, 1.7,
    ];
    assert!(!rule7_alternating_14(&broken));
    assert!(!rule7_alternating_14(&alternating[..13]));
}

#[test]
fn tv_029_evaluate_trend_reports_all_activated_rules() {
    let values = [
        3.2, 2.0, 2.1, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, -1.7, 1.8, -1.8,
    ];
    let hits = evaluate_trend(
        &values,
        &TrendConfig {
            qc_levels: QcLevels::Three,
        },
    )
    .expect("chuỗi hữu hạn");
    let rules: Vec<TrendRule> = hits.iter().map(|hit| hit.rule).collect();
    assert!(rules.contains(&TrendRule::Rule1Above3));
    assert!(rules.contains(&TrendRule::Rule2TwoOfThree2s));
    assert!(rules.contains(&TrendRule::Rule3FourOfFive1s));
    assert!(rules.contains(&TrendRule::Rule4Trend6));
    assert!(rules.contains(&TrendRule::Rule5NineX));
    // Cửa sổ kích hoạt phải nằm trong chuỗi và không vượt biên.
    for hit in &hits {
        assert!(hit.from_index <= hit.to_index);
        assert!(hit.to_index < values.len());
    }
}

#[test]
fn tv_029_evaluate_trend_reports_alternating_rule_on_alternating_series() {
    let values = [
        1.1, -1.2, 1.3, -1.4, 1.5, -1.6, 1.7, -1.8, 1.9, -2.0, 2.1, -2.2, 2.3, -2.4,
    ];
    let hits = evaluate_trend(
        &values,
        &TrendConfig {
            qc_levels: QcLevels::Three,
        },
    )
    .expect("chuỗi hữu hạn");
    let alternating = hits
        .iter()
        .find(|hit| hit.rule == TrendRule::Rule7Alternating14)
        .expect("chuỗi xen kẽ kích hoạt Quy tắc 7");
    assert_eq!(alternating.from_index, 0);
    assert_eq!(alternating.to_index, 13);
}

#[test]
fn tv_029_evaluate_trend_rejects_non_finite_series() {
    assert_eq!(
        evaluate_trend(&[0.0, f64::INFINITY], &TrendConfig::default()).unwrap_err(),
        vietqora_calc_engine::CalcError::NonFiniteInput
    );
}
