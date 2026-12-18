//! DTO dùng chung cho các endpoint EQA (`MOD-011`).

use serde::{Deserialize, Deserializer};
use uuid::Uuid;

fn deserialize_double_option<'de, T, D>(deserializer: D) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

#[derive(Debug, Deserialize)]
pub struct ListProgramsQuery {
    pub active: Option<bool>,
    pub department: Option<String>,
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateProgramRequest {
    pub provider_name: String,
    pub program_name: String,
    pub department: Option<String>,
    #[serde(default = "default_stat_method")]
    pub stat_method: String,
    pub program_code: Option<String>,
    pub cycle_year: Option<i16>,
    #[serde(default)]
    pub plan_meta_json: serde_json::Value,
    pub ocr_template_json: Option<serde_json::Value>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateProgramRequest {
    pub provider_name: Option<String>,
    pub program_name: Option<String>,
    pub department: Option<Option<String>>,
    pub stat_method: Option<String>,
    pub program_code: Option<Option<String>>,
    pub cycle_year: Option<Option<i16>>,
    pub plan_meta_json: Option<serde_json::Value>,
    pub ocr_template_json: Option<Option<serde_json::Value>>,
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ListRoundsQuery {
    pub program_id: Option<Uuid>,
    pub phase: Option<String>,
    pub include_void: Option<bool>,
    pub assigned_to: Option<Uuid>,
    pub unassigned: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRoundRequest {
    pub program_id: Uuid,
    pub round_code: String,
    pub due_date: String,
    #[serde(default)]
    pub received_date: Option<String>,
    #[serde(default)]
    pub analyzed_date: Option<String>,
    #[serde(default)]
    pub report_received_date: Option<String>,
    #[serde(default)]
    pub review_form_json: Option<serde_json::Value>,
    #[serde(default)]
    pub assigned_to: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UpdateRoundAssigneeRequest {
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub assigned_to: Option<Option<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct PhaseBRequest {
    #[serde(default)]
    pub review_form_json: Option<serde_json::Value>,
}

#[derive(Debug, Deserialize)]
pub struct LockRoundRequest {
    #[serde(default)]
    pub approval_note: Option<String>,
    pub expected_sha256: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReasonRequest {
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct ListResultsQuery {
    pub sample_code: Option<String>,
    pub test_id: Option<Uuid>,
    pub peer_tier: Option<String>,
    pub include_void: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CreateResultRequest {
    pub test_id: Uuid,
    pub equipment_id: Option<Uuid>,
    #[serde(default = "default_sample_code")]
    pub sample_code: String,
    #[serde(default = "default_assessment_type")]
    pub assessment_type: String,
    #[serde(default = "default_peer_tier")]
    pub peer_tier: String,
    pub lab_value: Option<f64>,
    pub peer_mean: Option<f64>,
    pub peer_sd: Option<f64>,
    pub assigned_value: Option<f64>,
    pub u_lab: Option<f64>,
    pub u_ref: Option<f64>,
    pub qualitative_expected: Option<String>,
    pub qualitative_reported: Option<String>,
    pub semi_quant_lab: Option<i32>,
    pub semi_quant_peer: Option<i32>,
    pub unit: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateResultRequest {
    pub lab_value: Option<f64>,
    pub peer_mean: Option<f64>,
    pub peer_sd: Option<f64>,
    pub assigned_value: Option<f64>,
    pub u_lab: Option<f64>,
    pub u_ref: Option<f64>,
    pub qualitative_expected: Option<String>,
    pub qualitative_reported: Option<String>,
    pub semi_quant_lab: Option<i32>,
    pub semi_quant_peer: Option<i32>,
    pub unit: Option<String>,
    pub note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ChartQuery {
    pub chart_type: Option<String>,
    pub test_id: Option<Uuid>,
    pub sample_code: Option<String>,
    pub peer_tier: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateEqaCapaRequest {
    pub reason: String,
    pub risk_level: Option<String>,
}

fn default_stat_method() -> String {
    "ISO_13528".to_owned()
}
fn default_true() -> bool {
    true
}
fn default_sample_code() -> String {
    "S1".to_owned()
}
fn default_assessment_type() -> String {
    "QUANT".to_owned()
}
fn default_peer_tier() -> String {
    "SAME_INSTRUMENT".to_owned()
}
