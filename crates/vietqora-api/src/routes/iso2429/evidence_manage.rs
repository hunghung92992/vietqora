use super::evidence_links::{
    EvidenceDto, EvidenceInsertParams, build_related_map, extract_related_codes,
    insert_evidence_row, resolve_link_key,
};
use super::evidence_validate::{
    ensure_cabinet_unlocked, resolve_related_codes, validate_evidence_url, validate_sub_item_codes,
};
use super::support::{
    audit, clean_text, constraint_error, db_error, edit_gate, module_gate, write_gate,
};
use crate::routes::validation::ensure_validation_zero_pii_json;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::patch,
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use std::collections::HashSet;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::load_manifest;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Debug, Deserialize)]
struct EvidencePatch {
    file_name_snapshot: Option<String>,
    description: Option<String>,
    sub_item_codes: Option<Vec<String>>,
    live_link_json: Option<Value>,
    status: Option<String>,
    valid_from_year: Option<i32>,
    valid_until_year: Option<Option<i32>>,
    related_criteria: Option<Vec<String>>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/api/v1/iso2429/evidence/{id}", patch(patch_evidence))
}

async fn patch_evidence(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<EvidencePatch>,
) -> Result<ApiResponse<EvidenceDto>, ApiError> {
    write_gate(&ctx)?;
    let manifest = load_manifest().map_err(|_| ApiError::internal())?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    let row = sqlx::query(
        "SELECT e.id,e.cabinet_id,e.criterion_code,e.chapter_no,e.evidence_scope,e.fiscal_year,e.valid_from_year,e.valid_until_year,e.status,e.source_kind,e.evidence_file_id,e.sop_document_id,e.live_link_json,e.file_name_snapshot,e.description,e.sub_item_codes,f.mime_type,e.sha256 FROM public.iso2429_evidence_items e LEFT JOIN public.evidence_files f ON f.tenant_id=e.tenant_id AND f.id=e.evidence_file_id WHERE e.tenant_id=$1 AND e.id=$2 FOR UPDATE OF e",
    )
    .bind(tenant)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load evidence"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy bằng chứng trong Lab."))?;

    let ch: i16 = row.try_get("chapter_no").map_err(|e| db_error(e, "ch"))?;
    let ch_u8 = u8::try_from(ch).map_err(|_| ApiError::validation("Chương không hợp lệ."))?;
    edit_gate(&ctx, ch_u8)?;

    let cabinet_id: Option<Uuid> = row.try_get("cabinet_id").ok();
    ensure_cabinet_unlocked(&mut tx, tenant, cabinet_id, false).await?;

    let criterion_code: String = row
        .try_get("criterion_code")
        .map_err(|e| db_error(e, "code"))?;
    let scope: String = row
        .try_get("evidence_scope")
        .map_err(|e| db_error(e, "scope"))?;
    let fiscal_year: Option<i32> = row.try_get("fiscal_year").ok();
    let old_status: String = row.try_get("status").map_err(|e| db_error(e, "status"))?;
    let source_kind: String = row
        .try_get("source_kind")
        .map_err(|e| db_error(e, "source"))?;
    let evidence_file_id: Option<Uuid> = row.try_get("evidence_file_id").ok();
    let sop_document_id: Option<Uuid> = row.try_get("sop_document_id").ok();
    let mut live_link: Option<Value> = row.try_get("live_link_json").ok();
    let mime_type: Option<String> = row.try_get("mime_type").ok();
    let sha256: String = row.try_get("sha256").map_err(|e| db_error(e, "sha"))?;

    let mut file_name: String = row
        .try_get("file_name_snapshot")
        .map_err(|e| db_error(e, "name"))?;
    if let Some(ref name) = req.file_name_snapshot {
        file_name = clean_text(name, "Tên hồ sơ minh chứng", 1, 512)?;
    }
    let mut description: String = row.try_get("description").unwrap_or_default();
    if let Some(ref desc) = req.description {
        description = if desc.trim().is_empty() {
            String::new()
        } else {
            clean_text(desc, "Nội dung diễn giải", 1, 4000)?
        };
    }
    let mut sub_item_codes: Vec<String> = row.try_get("sub_item_codes").unwrap_or_default();
    if let Some(ref subs) = req.sub_item_codes {
        sub_item_codes = validate_sub_item_codes(manifest, &criterion_code, Some(subs))?;
    }
    let valid_from = req.valid_from_year.unwrap_or(
        row.try_get("valid_from_year")
            .map_err(|e| db_error(e, "from"))?,
    );
    let valid_until = match req.valid_until_year {
        Some(v) => v,
        None => row.try_get("valid_until_year").ok(),
    };
    if valid_until.is_some_and(|u| u < valid_from) {
        return Err(ApiError::validation(
            "Năm hết hiệu lực phải lớn hơn hoặc bằng năm bắt đầu.",
        ));
    }
    let new_status = match req.status {
        Some(st) if matches!(st.as_str(), "ACTIVE" | "SUPERSEDED" | "ARCHIVED") => st,
        Some(_) => return Err(ApiError::validation("Trạng thái bằng chứng không hợp lệ.")),
        None => old_status.clone(),
    };

    if let Some(mut next_link) = req.live_link_json {
        if source_kind != "LIVE_LINK" {
            return Err(ApiError::validation(
                "Chỉ bằng chứng văn bản/đường link mới sửa được nội dung trực tiếp.",
            ));
        }
        ensure_validation_zero_pii_json(&next_link)?;
        validate_evidence_url(&next_link)?;
        if let Some(gid) = live_link
            .as_ref()
            .and_then(|v| v.get("group_id"))
            .and_then(Value::as_str)
            && let Some(obj) = next_link.as_object_mut()
        {
            obj.insert("group_id".to_owned(), Value::String(gid.to_owned()));
        }
        live_link = Some(next_link);
    }

    let resolved_rel =
        resolve_related_codes(manifest, &criterion_code, req.related_criteria.as_deref())?;
    for (rch, _) in &resolved_rel {
        edit_gate(&ctx, *rch)?;
    }
    if req.related_criteria.is_some() && source_kind == "LIVE_LINK" {
        let has_gid = live_link
            .as_ref()
            .and_then(|v| v.get("group_id"))
            .and_then(Value::as_str)
            .is_some();
        if !has_gid && let Some(obj) = live_link.as_mut().and_then(Value::as_object_mut) {
            obj.insert(
                "group_id".to_owned(),
                Value::String(Uuid::new_v4().to_string()),
            );
        }
    }

    sqlx::query(
        "UPDATE public.iso2429_evidence_items SET file_name_snapshot=$3,description=$4,sub_item_codes=$5,live_link_json=$6,status=$7,valid_from_year=$8,valid_until_year=$9,updated_at=now() WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tenant).bind(id).bind(&file_name).bind(&description).bind(&sub_item_codes).bind(&live_link).bind(&new_status).bind(valid_from).bind(valid_until)
    .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;

    if req.related_criteria.is_some() && new_status != "ARCHIVED" {
        let link_key = resolve_link_key(
            &source_kind,
            evidence_file_id,
            sop_document_id,
            live_link.as_ref(),
        );
        if let Some(key) = link_key {
            let siblings = sqlx::query(
                "SELECT id,criterion_code FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND id<>$2 AND status<>'ARCHIVED' AND ((source_kind='S3' AND evidence_file_id=$3) OR (source_kind='SOP' AND sop_document_id=$4) OR (source_kind='LIVE_LINK' AND live_link_json->>'group_id'=$5))",
            )
            .bind(tenant)
            .bind(id)
            .bind(evidence_file_id)
            .bind(sop_document_id)
            .bind(key.strip_prefix("LINK:").map(str::to_owned))
            .fetch_all(tx.tx_mut().as_mut())
            .await
            .map_err(|e| db_error(e, "siblings"))?;

            let desired: HashSet<String> = resolved_rel.iter().map(|(_, c)| c.clone()).collect();
            let mut existing = HashSet::new();
            for s in siblings {
                let sid: Uuid = s.try_get("id").map_err(|e| db_error(e, "sid"))?;
                let scode: String = s
                    .try_get("criterion_code")
                    .map_err(|e| db_error(e, "scode"))?;
                if desired.contains(&scode) {
                    existing.insert(scode);
                } else {
                    sqlx::query("UPDATE public.iso2429_evidence_items SET status='ARCHIVED',updated_at=now() WHERE tenant_id=$1 AND id=$2")
                        .bind(tenant)
                        .bind(sid)
                        .execute(tx.tx_mut().as_mut())
                        .await
                        .map_err(constraint_error)?;
                }
            }
            for (rch, rcode) in &resolved_rel {
                if existing.contains(rcode) {
                    continue;
                }
                insert_evidence_row(
                    &mut tx,
                    &EvidenceInsertParams {
                        id: Uuid::new_v4(),
                        tenant,
                        cabinet_id,
                        criterion_code: rcode,
                        chapter_no: i16::from(*rch),
                        scope: &scope,
                        fiscal_year,
                        valid_from,
                        valid_until,
                        status: &new_status,
                        source_kind: &source_kind,
                        evidence_file_id,
                        sop_document_id,
                        live_link_json: &live_link,
                        file_name: &file_name,
                        description: &description,
                        sub_item_codes: &[],
                        sha256: &sha256,
                        created_by: ctx.user_id,
                    },
                )
                .await?;
            }
        }
    }

    let action = if new_status == "ARCHIVED" {
        "ARCHIVE_ISO2429_EVIDENCE"
    } else if new_status != old_status {
        "TOGGLE_ISO2429_EVIDENCE_STATUS"
    } else {
        "UPDATE_ISO2429_EVIDENCE"
    };
    audit(
        &mut tx,
        &headers,
        action,
        id,
        Some(json!({"status": old_status})),
        json!({"status": new_status, "criterion_code": criterion_code, "file_name_snapshot": file_name}),
        false,
    )
    .await?;

    let year_for_rel = fiscal_year.unwrap_or(valid_from);
    let rel_map = build_related_map(&mut tx, tenant, year_for_rel).await?;
    let related_criteria = extract_related_codes(
        &criterion_code,
        &source_kind,
        evidence_file_id,
        sop_document_id,
        live_link.as_ref(),
        &rel_map,
    );

    tx.commit().await?;
    Ok(ApiResponse::ok(EvidenceDto {
        id,
        criterion_code,
        chapter_no: ch,
        evidence_scope: scope,
        fiscal_year,
        valid_from_year: valid_from,
        valid_until_year: valid_until,
        status: new_status,
        source_kind,
        evidence_file_id,
        sop_document_id,
        live_link_json: live_link,
        file_name_snapshot: file_name,
        description,
        sub_item_codes,
        mime_type,
        sha256,
        related_criteria,
    }))
}
