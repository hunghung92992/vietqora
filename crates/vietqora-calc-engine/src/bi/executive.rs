//! CALC-031 — six executive quality pillars.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::{CalcError, ensure_finite};

use super::{EqaRoundInput, EquipmentReliability, compute_equipment_reliability};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutiveQiRawInput {
    pub sigma_values: Vec<f64>,
    pub iqc_passed_runs: u32,
    pub iqc_total_runs: u32,
    pub iqc_hard_lock_count: u32,
    pub iqc_excluded_points: u32,
    pub eqa_rounds: Vec<EqaRoundInput>,
    pub capa_open_count: u32,
    pub capa_overdue_count: u32,
    pub capa_closed_on_time: u32,
    pub capa_total_closed: u32,
    pub equipment_scheduled_hours: f64,
    pub equipment_downtime_hours: f64,
    pub equipment_failure_count: u32,
    pub equipment_total_repair_hours: f64,
    pub equipment_active_count: u32,
    pub equipment_overdue_calibration_count: u32,
    pub expired_or_wasted_qty: f64,
    pub total_issued_and_wasted_qty: f64,
    pub inventory_value_vnd: Option<f64>,
    pub waste_cost_vnd: Option<f64>,
    pub procurement_spend_vnd: Option<f64>,
    pub validated_tests: u32,
    pub total_active_tests: u32,
    pub alerts_resolved_within_sla: u32,
    pub total_resolved_alerts: u32,
    pub lis_disconnect_over_5m: u32,
    pub include_financial: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IqcExecutive {
    pub sigma_ge_6_count: u32,
    pub sigma_3_to_lt_6_count: u32,
    pub sigma_lt_3_count: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass_rate_pct: Option<f64>,
    pub hard_lock_count: u32,
    pub excluded_points: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqaExecutive {
    pub valid_rounds: u32,
    pub passed_rounds: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub pass_rate_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CapaExecutive {
    pub open_count: u32,
    pub overdue_count: u32,
    pub closed_on_time: u32,
    pub total_closed: u32,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub closed_on_time_pct: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EquipmentExecutive {
    pub reliability: EquipmentReliability,
    pub active_count: u32,
    pub overdue_calibration_count: u32,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct InventoryExecutive {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waste_rate_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub inventory_value_vnd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub waste_cost_vnd: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub procurement_spend_vnd: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ExecutiveQis {
    pub iqc: IqcExecutive,
    pub eqa: EqaExecutive,
    pub capa: CapaExecutive,
    pub equipment: EquipmentExecutive,
    pub inventory: InventoryExecutive,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub xngtsd_coverage_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alert_sla_on_time_pct: Option<f64>,
    pub lis_disconnect_over_5m: u32,
}

fn ratio_pct(numerator: f64, denominator: f64) -> Option<f64> {
    (denominator > 0.0).then(|| numerator / denominator * 100.0)
}

fn validate_counts(input: &ExecutiveQiRawInput) -> Result<(), CalcError> {
    if input.iqc_passed_runs > input.iqc_total_runs
        || input.capa_closed_on_time > input.capa_total_closed
        || input.alerts_resolved_within_sla > input.total_resolved_alerts
        || input.validated_tests > input.total_active_tests
    {
        return Err(CalcError::InvalidParameter("count_exceeds_total"));
    }
    ensure_finite(&[
        input.equipment_scheduled_hours,
        input.equipment_downtime_hours,
        input.equipment_total_repair_hours,
        input.expired_or_wasted_qty,
        input.total_issued_and_wasted_qty,
    ])?;
    if input.expired_or_wasted_qty < 0.0
        || input.total_issued_and_wasted_qty < 0.0
        || input.expired_or_wasted_qty > input.total_issued_and_wasted_qty
    {
        return Err(CalcError::InvalidParameter("inventory_quantity"));
    }
    ensure_finite(&input.sigma_values)?;
    for value in [
        input.inventory_value_vnd,
        input.waste_cost_vnd,
        input.procurement_spend_vnd,
    ]
    .into_iter()
    .flatten()
    {
        ensure_finite(&[value])?;
        if value < 0.0 {
            return Err(CalcError::InvalidParameter("financial_value"));
        }
    }
    Ok(())
}

pub fn compute_executive_qis(input: &ExecutiveQiRawInput) -> Result<ExecutiveQis, CalcError> {
    validate_counts(input)?;
    let mut sigma_ge_6_count = 0;
    let mut sigma_3_to_lt_6_count = 0;
    let mut sigma_lt_3_count = 0;
    for sigma in &input.sigma_values {
        if *sigma >= 6.0 {
            sigma_ge_6_count += 1;
        } else if *sigma >= 3.0 {
            sigma_3_to_lt_6_count += 1;
        } else {
            sigma_lt_3_count += 1;
        }
    }
    let valid_rounds = input
        .eqa_rounds
        .iter()
        .filter(|round| !round.is_void)
        .count() as u32;
    let passed_rounds = input
        .eqa_rounds
        .iter()
        .filter(|round| !round.is_void && round.passed)
        .count() as u32;
    let equipment = compute_equipment_reliability(
        input.equipment_scheduled_hours,
        input.equipment_downtime_hours,
        input.equipment_failure_count,
        input.equipment_total_repair_hours,
    )?;
    Ok(ExecutiveQis {
        iqc: IqcExecutive {
            sigma_ge_6_count,
            sigma_3_to_lt_6_count,
            sigma_lt_3_count,
            pass_rate_pct: ratio_pct(
                f64::from(input.iqc_passed_runs),
                f64::from(input.iqc_total_runs),
            ),
            hard_lock_count: input.iqc_hard_lock_count,
            excluded_points: input.iqc_excluded_points,
        },
        eqa: EqaExecutive {
            valid_rounds,
            passed_rounds,
            pass_rate_pct: ratio_pct(f64::from(passed_rounds), f64::from(valid_rounds)),
        },
        capa: CapaExecutive {
            open_count: input.capa_open_count,
            overdue_count: input.capa_overdue_count,
            closed_on_time: input.capa_closed_on_time,
            total_closed: input.capa_total_closed,
            closed_on_time_pct: ratio_pct(
                f64::from(input.capa_closed_on_time),
                f64::from(input.capa_total_closed),
            ),
        },
        equipment: EquipmentExecutive {
            reliability: equipment,
            active_count: input.equipment_active_count,
            overdue_calibration_count: input.equipment_overdue_calibration_count,
        },
        inventory: InventoryExecutive {
            waste_rate_pct: ratio_pct(
                input.expired_or_wasted_qty,
                input.total_issued_and_wasted_qty,
            ),
            inventory_value_vnd: input
                .include_financial
                .then_some(input.inventory_value_vnd)
                .flatten(),
            waste_cost_vnd: input
                .include_financial
                .then_some(input.waste_cost_vnd)
                .flatten(),
            procurement_spend_vnd: input
                .include_financial
                .then_some(input.procurement_spend_vnd)
                .flatten(),
        },
        xngtsd_coverage_pct: ratio_pct(
            f64::from(input.validated_tests),
            f64::from(input.total_active_tests),
        ),
        alert_sla_on_time_pct: ratio_pct(
            f64::from(input.alerts_resolved_within_sla),
            f64::from(input.total_resolved_alerts),
        ),
        lis_disconnect_over_5m: input.lis_disconnect_over_5m,
    })
}
