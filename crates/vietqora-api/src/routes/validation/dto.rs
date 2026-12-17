//! Hợp đồng DTO Request/Response cho phân hệ `MOD-002` (`/api/v1/validation/*`).

use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::routes::mod014_equipment::deserialize_double_option;

#[derive(Debug, Deserialize)]
pub struct ListDossiersQuery {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub target_type: Option<String>,
    #[serde(default)]
    pub equipment_id: Option<Uuid>,
    #[serde(default)]
    pub test_id: Option<Uuid>,
    #[serde(default)]
    pub inventory_lot_id: Option<Uuid>,
    #[serde(default)]
    pub q: Option<String>,
    #[serde(default)]
    pub limit: Option<i64>,
    #[serde(default)]
    pub offset: Option<i64>,
}

#[derive(Debug, Deserialize)]
pub struct CreateDossierRequest {
    pub dossier_code: String,
    pub target_type: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub template_code: Option<String>,
    #[serde(default)]
    pub equipment_id: Option<Uuid>,
    #[serde(default)]
    pub test_id: Option<Uuid>,
    #[serde(default)]
    pub inventory_lot_id: Option<Uuid>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateDossierRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub notes: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub template_code: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub equipment_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub test_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub inventory_lot_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub status: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DossierSummaryDto {
    pub id: Uuid,
    pub dossier_code: String,
    pub target_type: String,
    pub title: String,
    pub template_code: Option<String>,
    pub equipment_id: Option<Uuid>,
    pub test_id: Option<Uuid>,
    pub inventory_lot_id: Option<Uuid>,
    pub status: String,
    pub overall_verdict: Option<String>,
    pub integrity_hash: Option<String>,
    pub capa_ticket_id: Option<Uuid>,
    pub study_count: i64,
    pub has_sample_data: bool,
    pub evidence_count: i64,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct DossierListResponse {
    pub items: Vec<DossierSummaryDto>,
    pub total: i64,
    pub limit: i64,
    pub offset: i64,
}

#[derive(Debug, Serialize)]
pub struct StudyDto {
    pub id: Uuid,
    pub dossier_id: Uuid,
    pub protocol_code: String,
    pub protocol_version: String,
    pub engine_version: Option<String>,
    pub display_order: i32,
    pub is_sample_data: bool,
    pub input_payload: Value,
    pub result_payload: Value,
    pub cross_links_json: Value,
    pub verdict: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct LinkedRefSummary {
    pub id: Uuid,
    pub code: String,
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub extra: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DossierDetailDto {
    pub id: Uuid,
    pub dossier_code: String,
    pub target_type: String,
    pub title: String,
    pub notes: Option<String>,
    pub reopen_reason: Option<String>,
    pub template_code: Option<String>,
    pub equipment_id: Option<Uuid>,
    pub test_id: Option<Uuid>,
    pub inventory_lot_id: Option<Uuid>,
    pub capa_ticket_id: Option<Uuid>,
    pub status: String,
    pub overall_verdict: Option<String>,
    pub integrity_hash: Option<String>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub has_sample_data: bool,
    pub evidence_count: i64,
    pub equipment: Option<LinkedRefSummary>,
    pub test: Option<LinkedRefSummary>,
    pub inventory_lot: Option<LinkedRefSummary>,
    pub capa_ticket: Option<LinkedRefSummary>,
    pub studies: Vec<StudyDto>,
}

#[derive(Debug, Deserialize)]
pub struct ComputeStudyRequest {
    pub protocol_code: String,
    pub input_payload: Value,
}

#[derive(Debug, Serialize)]
pub struct ComputeStudyResponse {
    pub protocol_code: String,
    pub protocol_version: String,
    pub engine_version: &'static str,
    pub verdict: Option<String>,
    pub result_payload: Value,
}

#[derive(Debug, Deserialize)]
pub struct UpsertStudyRequest {
    pub protocol_code: String,
    #[serde(default)]
    pub is_sample_data: bool,
    #[serde(default = "default_empty_object")]
    pub input_payload: Value,
    #[serde(default = "default_empty_object")]
    pub cross_links_json: Value,
    #[serde(default)]
    pub display_order: Option<i32>,
    #[serde(default)]
    pub run_compute: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateStudyRequest {
    #[serde(default)]
    pub is_sample_data: Option<bool>,
    #[serde(default)]
    pub input_payload: Option<Value>,
    #[serde(default)]
    pub cross_links_json: Option<Value>,
    #[serde(default)]
    pub display_order: Option<i32>,
    #[serde(default)]
    pub run_compute: bool,
}

#[derive(Debug, Deserialize)]
pub struct MuPullRequest {
    #[serde(default)]
    pub test_id: Option<Uuid>,
    #[serde(default)]
    pub equipment_id: Option<Uuid>,
    #[serde(default)]
    pub from_date: Option<NaiveDate>,
    #[serde(default)]
    pub to_date: Option<NaiveDate>,
    #[serde(default)]
    pub unit_mode: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ApproveDossierRequest {
    #[serde(default)]
    pub overall_verdict: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct RejectDossierRequest {
    pub reason: String,
}

#[derive(Debug, Deserialize)]
pub struct LockDossierRequest {
    #[serde(default)]
    pub overall_verdict: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ReopenDossierRequest {
    pub reopen_reason: String,
}

fn default_empty_object() -> Value {
    Value::Object(serde_json::Map::new())
}
