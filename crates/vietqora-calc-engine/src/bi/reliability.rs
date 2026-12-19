//! CALC-030 — equipment uptime and maintenance reliability.
#![forbid(unsafe_code)]

use serde::{Deserialize, Serialize};

use crate::{CalcError, ensure_finite};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EquipmentReliability {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub uptime_pct: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mtbf_hours: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mttr_hours: Option<f64>,
}

/// Computes uptime, mean time between failures, and mean time to repair.
pub fn compute_equipment_reliability(
    scheduled_hours: f64,
    downtime_hours: f64,
    failure_count: u32,
    total_repair_hours: f64,
) -> Result<EquipmentReliability, CalcError> {
    ensure_finite(&[scheduled_hours, downtime_hours, total_repair_hours])?;
    if scheduled_hours < 0.0 || downtime_hours < 0.0 || total_repair_hours < 0.0 {
        return Err(CalcError::InvalidParameter("equipment_hours"));
    }
    if downtime_hours > scheduled_hours {
        return Err(CalcError::InvalidParameter("downtime_hours"));
    }
    if failure_count == 0 && total_repair_hours > 0.0 {
        return Err(CalcError::InvalidParameter("repair_without_failure"));
    }
    let uptime_pct = (scheduled_hours > 0.0)
        .then(|| ((scheduled_hours - downtime_hours) / scheduled_hours * 100.0).clamp(0.0, 100.0));
    let mtbf_hours =
        (failure_count > 0).then(|| (scheduled_hours - downtime_hours) / f64::from(failure_count));
    let mttr_hours = (failure_count > 0).then(|| total_repair_hours / f64::from(failure_count));
    Ok(EquipmentReliability {
        uptime_pct,
        mtbf_hours,
        mttr_hours,
    })
}
