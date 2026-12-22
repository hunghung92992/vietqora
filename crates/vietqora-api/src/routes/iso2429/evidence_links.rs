use super::evidence_validate::sort_criterion_codes;
use super::support::{constraint_error, db_error};
use serde::Serialize;
use serde_json::Value;
use sqlx::Row;
use std::collections::{BTreeSet, HashMap};
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;

#[derive(Debug, Serialize)]
pub(super) struct EvidenceDto {
    pub(super) id: Uuid,
    pub(super) criterion_code: String,
    pub(super) chapter_no: i16,
    pub(super) evidence_scope: String,
    pub(super) fiscal_year: Option<i32>,
    pub(super) valid_from_year: i32,
    pub(super) valid_until_year: Option<i32>,
    pub(super) status: String,
    pub(super) source_kind: String,
    pub(super) evidence_file_id: Option<Uuid>,
    pub(super) sop_document_id: Option<Uuid>,
    pub(super) live_link_json: Option<Value>,
    pub(super) file_name_snapshot: String,
    pub(super) description: String,
    pub(super) sub_item_codes: Vec<String>,
    pub(super) mime_type: Option<String>,
    pub(super) sha256: String,
    pub(super) related_criteria: Vec<String>,
}

pub(super) struct EvidenceInsertParams<'a> {
    pub(super) id: Uuid,
    pub(super) tenant: Uuid,
    pub(super) cabinet_id: Option<Uuid>,
    pub(super) criterion_code: &'a str,
    pub(super) chapter_no: i16,
    pub(super) scope: &'a str,
    pub(super) fiscal_year: Option<i32>,
    pub(super) valid_from: i32,
    pub(super) valid_until: Option<i32>,
    pub(super) status: &'a str,
    pub(super) source_kind: &'a str,
    pub(super) evidence_file_id: Option<Uuid>,
    pub(super) sop_document_id: Option<Uuid>,
    pub(super) live_link_json: &'a Option<Value>,
    pub(super) file_name: &'a str,
    pub(super) description: &'a str,
    pub(super) sub_item_codes: &'a [String],
    pub(super) sha256: &'a str,
    pub(super) created_by: Uuid,
}

pub(super) async fn insert_evidence_row(
    tx: &mut TenantTx<'_>,
    p: &EvidenceInsertParams<'_>,
) -> Result<(), ApiError> {
    sqlx::query(
        "INSERT INTO public.iso2429_evidence_items(id,tenant_id,cabinet_id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,valid_until_year,status,source_kind,evidence_file_id,sop_document_id,live_link_json,file_name_snapshot,description,sub_item_codes,sha256,created_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19)",
    )
    .bind(p.id)
    .bind(p.tenant)
    .bind(p.cabinet_id)
    .bind(p.criterion_code)
    .bind(p.chapter_no)
    .bind(p.scope)
    .bind(p.fiscal_year)
    .bind(p.valid_from)
    .bind(p.valid_until)
    .bind(p.status)
    .bind(p.source_kind)
    .bind(p.evidence_file_id)
    .bind(p.sop_document_id)
    .bind(p.live_link_json)
    .bind(p.file_name)
    .bind(p.description)
    .bind(p.sub_item_codes)
    .bind(p.sha256)
    .bind(p.created_by)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(constraint_error)?;
    Ok(())
}

pub(super) fn resolve_link_key(
    source_kind: &str,
    evidence_file_id: Option<Uuid>,
    sop_document_id: Option<Uuid>,
    live_link: Option<&Value>,
) -> Option<String> {
    match source_kind {
        "S3" => evidence_file_id.map(|id| format!("S3:{id}")),
        "SOP" => sop_document_id.map(|id| format!("SOP:{id}")),
        "LIVE_LINK" => live_link
            .and_then(|v| v.get("group_id"))
            .and_then(Value::as_str)
            .filter(|s| !s.is_empty())
            .map(|gid| format!("LINK:{gid}")),
        _ => None,
    }
}

pub(super) async fn build_related_map(
    tx: &mut TenantTx<'_>,
    tenant: Uuid,
    year: i32,
) -> Result<HashMap<String, BTreeSet<String>>, ApiError> {
    let rows = sqlx::query(
        "SELECT criterion_code,source_kind,evidence_file_id,sop_document_id,live_link_json FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND status<>'ARCHIVED' AND (fiscal_year=$2 OR evidence_scope='MULTI_YEAR')",
    )
    .bind(tenant)
    .bind(year)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "related map"))?;
    let mut map: HashMap<String, BTreeSet<String>> = HashMap::new();
    for r in rows {
        let code: String = r
            .try_get("criterion_code")
            .map_err(|e| db_error(e, "code"))?;
        let sk: String = r.try_get("source_kind").map_err(|e| db_error(e, "sk"))?;
        let fid: Option<Uuid> = r.try_get("evidence_file_id").ok();
        let sid: Option<Uuid> = r.try_get("sop_document_id").ok();
        let link: Option<Value> = r.try_get("live_link_json").ok();
        if let Some(key) = resolve_link_key(&sk, fid, sid, link.as_ref()) {
            map.entry(key).or_default().insert(code);
        }
    }
    Ok(map)
}

pub(super) fn extract_related_codes(
    criterion_code: &str,
    source_kind: &str,
    evidence_file_id: Option<Uuid>,
    sop_document_id: Option<Uuid>,
    live_link_json: Option<&Value>,
    rel_map: &HashMap<String, BTreeSet<String>>,
) -> Vec<String> {
    let mut related = resolve_link_key(
        source_kind,
        evidence_file_id,
        sop_document_id,
        live_link_json,
    )
    .and_then(|k| rel_map.get(&k))
    .map(|set| {
        set.iter()
            .filter(|c| c.as_str() != criterion_code)
            .cloned()
            .collect::<Vec<_>>()
    })
    .unwrap_or_default();
    sort_criterion_codes(&mut related);
    related
}

pub(super) fn row_to_dto(
    row: &sqlx::postgres::PgRow,
    chapter_no: i16,
    valid_from_year: i32,
    valid_until_year: Option<i32>,
    status: String,
    rel_map: &HashMap<String, BTreeSet<String>>,
) -> Result<EvidenceDto, ApiError> {
    let criterion_code: String = row
        .try_get("criterion_code")
        .map_err(|e| db_error(e, "code"))?;
    let source_kind: String = row
        .try_get("source_kind")
        .map_err(|e| db_error(e, "source"))?;
    let evidence_file_id: Option<Uuid> = row.try_get("evidence_file_id").ok();
    let sop_document_id: Option<Uuid> = row.try_get("sop_document_id").ok();
    let live_link_json: Option<Value> = row.try_get("live_link_json").ok();
    let related_criteria = extract_related_codes(
        &criterion_code,
        &source_kind,
        evidence_file_id,
        sop_document_id,
        live_link_json.as_ref(),
        rel_map,
    );
    Ok(EvidenceDto {
        id: row.try_get("id").map_err(|e| db_error(e, "id"))?,
        criterion_code,
        chapter_no,
        evidence_scope: row
            .try_get("evidence_scope")
            .map_err(|e| db_error(e, "scope"))?,
        fiscal_year: row.try_get("fiscal_year").ok(),
        valid_from_year,
        valid_until_year,
        status,
        source_kind,
        evidence_file_id,
        sop_document_id,
        live_link_json,
        file_name_snapshot: row
            .try_get("file_name_snapshot")
            .map_err(|e| db_error(e, "name"))?,
        description: row.try_get("description").unwrap_or_default(),
        sub_item_codes: row.try_get("sub_item_codes").unwrap_or_default(),
        mime_type: row.try_get("mime_type").ok(),
        sha256: row.try_get("sha256").map_err(|e| db_error(e, "sha256"))?,
        related_criteria,
    })
}
