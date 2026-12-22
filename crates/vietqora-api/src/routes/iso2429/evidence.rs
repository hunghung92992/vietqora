use super::evidence_links::{
    EvidenceDto, EvidenceInsertParams, build_related_map, insert_evidence_row, row_to_dto,
};
use super::evidence_validate::{
    ensure_cabinet_unlocked, resolve_related_codes, sort_criterion_codes, validate_evidence_url,
    validate_sub_item_codes,
};
use super::support::{
    audit, clean_text, db_error, edit_gate, is_level1_manager, module_gate, read_gate, write_gate,
};
use crate::routes::validation::ensure_validation_zero_pii_json;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::{AssertSqlSafe, Row};
use uuid::Uuid;
use vietqora_calc_engine::iso2429::{is_valid_sha256_hex, load_manifest};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Debug, Deserialize)]
struct EvidenceQuery {
    chapter: Option<i16>,
    criterion: Option<String>,
    include_history: Option<bool>,
}
#[derive(Debug, Deserialize)]
struct EvidenceCreate {
    cabinet_id: Option<Uuid>,
    criterion_code: String,
    chapter_no: i16,
    evidence_scope: String,
    fiscal_year: Option<i32>,
    valid_from_year: i32,
    valid_until_year: Option<i32>,
    status: Option<String>,
    source_kind: String,
    evidence_file_id: Option<Uuid>,
    sop_document_id: Option<Uuid>,
    live_link_json: Option<Value>,
    file_name_snapshot: Option<String>,
    description: Option<String>,
    sub_item_codes: Option<Vec<String>>,
    sha256: String,
    related_criteria: Option<Vec<String>>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/iso2429/cabinets/{year}/evidence",
            get(list_evidence),
        )
        .route("/api/v1/iso2429/evidence", post(create_evidence))
}

async fn list_evidence(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
    Query(query): Query<EvidenceQuery>,
) -> Result<ApiResponse<Vec<EvidenceDto>>, ApiError> {
    read_gate(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    let mut sql = String::from(
        "SELECT e.id,e.criterion_code,e.chapter_no,e.evidence_scope,e.fiscal_year,e.valid_from_year,e.valid_until_year,e.status,e.source_kind,e.evidence_file_id,e.sop_document_id,e.live_link_json,e.file_name_snapshot,e.description,e.sub_item_codes,f.mime_type,e.sha256 FROM public.iso2429_evidence_items e LEFT JOIN public.evidence_files f ON f.tenant_id=e.tenant_id AND f.id=e.evidence_file_id WHERE e.tenant_id=$1 AND e.status<>'ARCHIVED' AND (e.fiscal_year=$2 OR e.evidence_scope='MULTI_YEAR')",
    );
    if query.chapter.is_some() {
        sql.push_str(" AND e.chapter_no=$3");
    }
    if query.criterion.is_some() {
        sql.push_str(if query.chapter.is_some() {
            " AND e.criterion_code=$4"
        } else {
            " AND e.criterion_code=$3"
        });
    }
    sql.push_str(" ORDER BY e.chapter_no, e.criterion_code, e.created_at DESC");
    let mut q = sqlx::query(AssertSqlSafe(sql)).bind(tenant).bind(year);
    if let Some(ch) = query.chapter {
        q = q.bind(ch);
    }
    if let Some(crit) = query.criterion {
        q = q.bind(crit);
    }
    let rows = q
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "list evidence"))?;
    let rel_map = build_related_map(&mut tx, tenant, year).await?;
    let non_mgr = !is_level1_manager(&ctx);
    let include_history = query.include_history.unwrap_or(false);
    let mut items = Vec::new();
    for row in rows {
        let status: String = row.try_get("status").map_err(|e| db_error(e, "status"))?;
        let from: i32 = row
            .try_get("valid_from_year")
            .map_err(|e| db_error(e, "from"))?;
        let until: Option<i32> = row.try_get("valid_until_year").ok();
        let ch: i16 = row
            .try_get("chapter_no")
            .map_err(|e| db_error(e, "chapter"))?;
        let can_edit_ch = u8::try_from(ch).is_ok_and(|c| ctx.can_edit_iso2429_chapter(c));
        if !include_history
            && (ctx.is_viewer() || (non_mgr && !can_edit_ch))
            && (status != "ACTIVE" || from > year || until.is_some_and(|v| v < year))
        {
            continue;
        }
        items.push(row_to_dto(&row, ch, from, until, status, &rel_map)?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(items))
}

async fn create_evidence(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<EvidenceCreate>,
) -> Result<ApiResponse<EvidenceDto>, ApiError> {
    write_gate(&ctx)?;
    let ch_u8 =
        u8::try_from(req.chapter_no).map_err(|_| ApiError::validation("Chương không hợp lệ."))?;
    edit_gate(&ctx, ch_u8)?;
    let manifest = load_manifest().map_err(|_| ApiError::internal())?;
    let valid_code = manifest
        .chapters
        .iter()
        .find(|c| c.chapter_no == ch_u8)
        .is_some_and(|c| c.criteria.iter().any(|k| k.code == req.criterion_code));
    if !valid_code {
        return Err(ApiError::validation(
            "Mã tiêu chí không khớp với chương trong danh mục 169 tiêu chí 2429-BYT.",
        ));
    }
    let resolved_rel = resolve_related_codes(
        manifest,
        &req.criterion_code,
        req.related_criteria.as_deref(),
    )?;
    for (rch, _) in &resolved_rel {
        edit_gate(&ctx, *rch)?;
    }
    let sub_item_codes =
        validate_sub_item_codes(manifest, &req.criterion_code, req.sub_item_codes.as_deref())?;
    let description = match req.description {
        Some(ref d) if !d.trim().is_empty() => clean_text(d, "Nội dung diễn giải", 1, 4000)?,
        _ => String::new(),
    };
    let status = req.status.unwrap_or_else(|| "ACTIVE".to_owned());
    if !matches!(req.evidence_scope.as_str(), "MULTI_YEAR" | "ANNUAL")
        || !matches!(req.source_kind.as_str(), "S3" | "SOP" | "LIVE_LINK")
        || !matches!(
            status.as_str(),
            "ACTIVE" | "SUPERSEDED" | "ARCHIVED" | "MISSING"
        )
        || !is_valid_sha256_hex(&req.sha256)
    {
        return Err(ApiError::validation("Thông tin bằng chứng không hợp lệ."));
    }
    let mut live_link_json = req.live_link_json;
    if let Some(ref mut link) = live_link_json {
        ensure_validation_zero_pii_json(link)?;
        validate_evidence_url(link)?;
        if req.source_kind == "LIVE_LINK"
            && !resolved_rel.is_empty()
            && link.get("group_id").and_then(Value::as_str).is_none()
            && let Some(obj) = link.as_object_mut()
        {
            obj.insert(
                "group_id".to_owned(),
                Value::String(Uuid::new_v4().to_string()),
            );
        }
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    ensure_cabinet_unlocked(&mut tx, tenant, req.cabinet_id, true).await?;
    let mut sha256 = req.sha256;
    let mut mime_type: Option<String> = None;
    let mut file_name = match req.file_name_snapshot {
        Some(v) if !v.trim().is_empty() => clean_text(&v, "Tên tệp bằng chứng", 1, 512)?,
        _ => String::new(),
    };
    if req.source_kind == "S3" && status != "MISSING" {
        let fid = req
            .evidence_file_id
            .ok_or_else(|| ApiError::validation("Bằng chứng S3 phải chỉ định evidence_file_id."))?;
        let frow: Option<(String, String, String)> = sqlx::query_as(
            "SELECT file_name, sha256, mime_type FROM public.evidence_files WHERE tenant_id=$1 AND id=$2 AND status='COMMITTED'",
        )
        .bind(tenant)
        .bind(fid)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "verify file"))?;
        let Some((cname, csha, cmime)) = frow else {
            return Err(ApiError::not_found(
                "Tệp bằng chứng S3 chưa COMMITTED hoặc không thuộc Lab.",
            ));
        };
        if sha256 != csha {
            return Err(ApiError::validation(
                "SHA-256 không khớp với tệp bằng chứng đã COMMITTED.",
            ));
        }
        sha256 = csha;
        mime_type = Some(cmime);
        if file_name.is_empty() {
            file_name = clean_text(&cname, "Tên tệp bằng chứng", 1, 512)?;
        }
    }
    if req.evidence_scope == "ANNUAL" && status != "MISSING" && file_name.is_empty() {
        return Err(ApiError::validation("Bằng chứng ANNUAL phải có tên tệp."));
    }
    let id = Uuid::new_v4();
    let mut targets = vec![(id, ch_u8, req.criterion_code.clone())];
    for (rch, rcode) in &resolved_rel {
        targets.push((Uuid::new_v4(), *rch, rcode.clone()));
    }
    let empty_subs: [String; 0] = [];
    for (row_id, target_ch, target_code) in &targets {
        let row_subs: &[String] = if *row_id == id {
            &sub_item_codes
        } else {
            &empty_subs
        };
        insert_evidence_row(
            &mut tx,
            &EvidenceInsertParams {
                id: *row_id,
                tenant,
                cabinet_id: req.cabinet_id,
                criterion_code: target_code,
                chapter_no: i16::from(*target_ch),
                scope: &req.evidence_scope,
                fiscal_year: req.fiscal_year,
                valid_from: req.valid_from_year,
                valid_until: req.valid_until_year,
                status: &status,
                source_kind: &req.source_kind,
                evidence_file_id: req.evidence_file_id,
                sop_document_id: req.sop_document_id,
                live_link_json: &live_link_json,
                file_name: &file_name,
                description: &description,
                sub_item_codes: row_subs,
                sha256: &sha256,
                created_by: ctx.user_id,
            },
        )
        .await?;
    }
    let mut related_criteria: Vec<String> = resolved_rel.into_iter().map(|(_, c)| c).collect();
    sort_criterion_codes(&mut related_criteria);
    audit(
        &mut tx,
        &headers,
        "CREATE_ISO2429_EVIDENCE",
        id,
        None,
        serde_json::json!({"criterion_code": &req.criterion_code, "related_criteria": &related_criteria, "scope": &req.evidence_scope, "status": &status}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(EvidenceDto {
        id,
        criterion_code: req.criterion_code,
        chapter_no: req.chapter_no,
        evidence_scope: req.evidence_scope,
        fiscal_year: req.fiscal_year,
        valid_from_year: req.valid_from_year,
        valid_until_year: req.valid_until_year,
        status,
        source_kind: req.source_kind,
        evidence_file_id: req.evidence_file_id,
        sop_document_id: req.sop_document_id,
        live_link_json,
        file_name_snapshot: file_name,
        description,
        sub_item_codes,
        mime_type,
        sha256,
        related_criteria,
    }))
}
