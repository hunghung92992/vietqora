use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

use crate::{ReportError, mod002_report::contains_pii};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ManagementReviewInput {
    pub organization_name: String,
    pub department_name: String,
    pub period_label: String,
    pub sop_footer_code: String,
    pub prepared_by: String,
    pub locked_sha256: Option<String>,
    pub include_financial: bool,
    pub iqc_sigma: IqcSigmaSummary,
    pub eqa: EqaSummary,
    pub capa: CapaSummary,
    pub equipment: EquipmentSummary,
    pub inventory_fefo: InventoryFefoSummary,
    pub validation_lis_alerts: ValidationLisAlertsSummary,
    pub bi_clusters: Vec<BiClusterSummary>,
    pub multi_lab_rows: Option<Vec<MultiLabRow>>,
    pub is_super_admin: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct IqcSigmaSummary {
    pub pass_rate_pct: f64,
    pub processes_ge_6_sigma: u32,
    pub processes_3_to_6_sigma: u32,
    pub processes_lt_3_sigma: u32,
    pub hard_lock_count: u32,
    pub excluded_points: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EqaSummary {
    pub valid_rounds: u32,
    pub pass_rate_pct: f64,
    pub deviations_requiring_capa: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct CapaSummary {
    pub open_count: u32,
    pub overdue_count: u32,
    pub closed_on_time_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct EquipmentSummary {
    pub active_count: u32,
    pub uptime_pct: f64,
    pub overdue_calibration_count: u32,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct InventoryFefoSummary {
    pub expiring_lots: u32,
    pub waste_rate_pct: f64,
    pub inventory_value_vnd: Option<i64>,
    pub waste_cost_vnd: Option<i64>,
    pub procurement_spend_vnd: Option<i64>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct ValidationLisAlertsSummary {
    pub xngtsd_coverage_pct: f64,
    pub lis_disconnect_over_5m: u32,
    pub alert_sla_on_time_pct: f64,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct BiClusterSummary {
    pub cluster_label: String,
    pub items: Vec<String>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct MultiLabRow {
    pub lab_label: String,
    pub pass_rate_pct: f64,
    pub alert_count: u32,
}

pub(crate) fn validate_management_review(input: &ManagementReviewInput) -> Result<(), ReportError> {
    for text in [
        &input.organization_name,
        &input.department_name,
        &input.period_label,
        &input.sop_footer_code,
        &input.prepared_by,
    ] {
        validate_text(text)?;
    }
    if let Some(hash) = input.locked_sha256.as_deref() {
        if hash.len() != 64
            || !hash
                .bytes()
                .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
        {
            return Err(ReportError::InvalidInput(
                "locked_sha256 must be 64 lowercase hexadecimal characters".to_owned(),
            ));
        }
    }
    for number in [
        input.iqc_sigma.pass_rate_pct,
        input.eqa.pass_rate_pct,
        input.capa.closed_on_time_pct,
        input.equipment.uptime_pct,
        input.inventory_fefo.waste_rate_pct,
        input.validation_lis_alerts.xngtsd_coverage_pct,
        input.validation_lis_alerts.alert_sla_on_time_pct,
    ] {
        if !number.is_finite() {
            return Err(ReportError::InvalidInput(
                "report metrics must be finite numbers".to_owned(),
            ));
        }
    }
    for cluster in &input.bi_clusters {
        validate_text(&cluster.cluster_label)?;
        for item in &cluster.items {
            validate_text(item)?;
        }
    }
    if input.is_super_admin {
        for row in input.multi_lab_rows.as_deref().unwrap_or_default() {
            validate_text(&row.lab_label)?;
            if !row.pass_rate_pct.is_finite() {
                return Err(ReportError::InvalidInput(
                    "multi-lab metrics must be finite numbers".to_owned(),
                ));
            }
        }
    }
    Ok(())
}

pub(crate) fn canonical_summary(input: &ManagementReviewInput) -> Result<String, ReportError> {
    validate_management_review(input)?;
    let mut value = serde_json::to_value(input)
        .map_err(|error| ReportError::InvalidInput(format!("cannot serialize report: {error}")))?;
    if !input.is_super_admin {
        if let Some(object) = value.as_object_mut() {
            object.remove("multi_lab_rows");
            object.remove("is_super_admin");
        }
    }
    if !input.include_financial {
        if let Some(inventory) = value
            .get_mut("inventory_fefo")
            .and_then(Value::as_object_mut)
        {
            inventory.remove("inventory_value_vnd");
            inventory.remove("waste_cost_vnd");
            inventory.remove("procurement_spend_vnd");
        }
    }
    canonicalize_object(&mut value);
    serde_json::to_string(&value)
        .map_err(|error| ReportError::InvalidInput(format!("cannot encode report: {error}")))
}

fn validate_text(value: &str) -> Result<(), ReportError> {
    if contains_pii(value) {
        return Err(ReportError::ZeroPiiViolation(
            "management review text contains PII".to_owned(),
        ));
    }
    Ok(())
}

fn canonicalize_object(value: &mut Value) {
    match value {
        Value::Object(object) => {
            let mut sorted = Map::new();
            let keys = object.keys().cloned().collect::<Vec<_>>();
            for key in keys {
                if let Some(mut child) = object.remove(&key) {
                    canonicalize_object(&mut child);
                    sorted.insert(key, child);
                }
            }
            *object = sorted;
        }
        Value::Array(array) => {
            for child in array {
                canonicalize_object(child);
            }
        }
        _ => {}
    }
}
