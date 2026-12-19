use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

#[derive(Debug, Deserialize)]
pub struct UpdateGuideRequest {
    pub section_ref: String,
    pub sample_prep_title: String,
    pub principles: Vec<String>,
    pub records_to_keep: Vec<String>,
    pub video_title: String,
    pub video_duration_hint: String,
    pub video_source_type: String,
    #[serde(default)]
    pub video_url: Option<String>,
    #[serde(default)]
    pub video_file_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct GuideDto {
    pub id: Uuid,
    pub protocol_code: String,
    pub section_ref: String,
    pub sample_prep_title: String,
    pub principles: Value,
    pub records_to_keep: Value,
    pub video_title: String,
    pub video_duration_hint: String,
    pub video_source_type: String,
    pub video_url: Option<String>,
    pub video_file_id: Option<Uuid>,
    pub video_file_name: Option<String>,
    pub video_mime_type: Option<String>,
}

pub type GuideRow = (
    Uuid,
    String,
    String,
    String,
    Value,
    Value,
    String,
    String,
    String,
    Option<String>,
    Option<Uuid>,
    Option<String>,
    Option<String>,
);

pub const GUIDE_SELECT: &str = "SELECT g.id,g.protocol_code,g.section_ref,g.sample_prep_title,g.principles_json,g.records_to_keep_json,g.video_title,g.video_duration_hint,g.video_source_type,g.video_url,g.video_file_id,e.file_name,e.mime_type FROM public.validation_protocol_guides g LEFT JOIN public.evidence_files e ON e.tenant_id=g.tenant_id AND e.id=g.video_file_id WHERE g.tenant_id=$1 ORDER BY g.protocol_code";
pub const GUIDE_BY_CODE: &str = "SELECT g.id,g.protocol_code,g.section_ref,g.sample_prep_title,g.principles_json,g.records_to_keep_json,g.video_title,g.video_duration_hint,g.video_source_type,g.video_url,g.video_file_id,e.file_name,e.mime_type FROM public.validation_protocol_guides g LEFT JOIN public.evidence_files e ON e.tenant_id=g.tenant_id AND e.id=g.video_file_id WHERE g.tenant_id=$1 AND g.protocol_code=$2";

pub fn map_guide(row: GuideRow) -> GuideDto {
    GuideDto {
        id: row.0,
        protocol_code: row.1,
        section_ref: row.2,
        sample_prep_title: row.3,
        principles: row.4,
        records_to_keep: row.5,
        video_title: row.6,
        video_duration_hint: row.7,
        video_source_type: row.8,
        video_url: row.9,
        video_file_id: row.10,
        video_file_name: row.11,
        video_mime_type: row.12,
    }
}
