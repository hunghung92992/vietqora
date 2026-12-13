//! EQA ISO 13528 — thuần Rust, không I/O.

mod metrics;
mod peer;
pub mod trend;

pub use metrics::{EqaVerdict, QuantMetrics, en_score, quant_metrics, z_score_and_bias};
pub use peer::{AssessmentType, EqaAssessment, EqaAssessmentInput, PeerTier, assess};
pub use trend::{
    QcLevels, TrendConfig, TrendHit, TrendRule, evaluate_trend, rule1_above_3,
    rule2_two_of_three_2s, rule3_four_of_five_1s, rule4_trend_6, rule5_nine_x, rule6_split,
    rule7_alternating_14,
};

#[cfg(test)]
mod tests {
    use super::{QcLevels, TrendConfig, TrendRule, evaluate_trend};

    #[test]
    fn trend_module_rejects_non_finite_input() {
        assert!(evaluate_trend(&[0.0, f64::NAN], &TrendConfig::default()).is_err());
    }

    #[test]
    fn trend_module_reports_rule_order() {
        let values = [
            3.1, 2.0, 2.1, 1.0, 1.1, 1.2, 1.3, 1.4, 1.5, 1.6, 1.7, -1.7, 1.8, -1.8,
        ];
        let hits = evaluate_trend(
            &values,
            &TrendConfig {
                qc_levels: QcLevels::Three,
            },
        )
        .expect("finite vector");
        assert_eq!(
            hits.first().map(|hit| hit.rule),
            Some(TrendRule::Rule1Above3)
        );
    }
}
