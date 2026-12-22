use super::support::{
    audit, clean_text, constraint_error, db_error, edit_gate, is_level1_manager, module_gate,
    read_gate, write_gate,
};
use crate::routes::validation::ensure_validation_zero_pii_json;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, post},
};
use serde::{Deserialize, Serialize};
use sqlx::{AssertSqlSafe, Row};
use uuid::Uuid;
use vietqora_calc_engine::iso2429::{is_valid_sha256_hex, load_manifest};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Debug, Deserialize)]
struct EvidenceQuery {
    chapter: Option<i16>,
    criterion: Option<String>,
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
    live_link_json: Option<serde_json::Value>,
    file_name_snapshot: Option<String>,
    sha256: String,
}
#[derive(Debug, Serialize)]
struct EvidenceDto {
    id: Uuid,
    criterion_code: String,
    chapter_no: i16,
    evidence_scope: String,
    fiscal_year: Option<i32>,
    valid_from_year: i32,
    valid_until_year: Option<i32>,
    status: String,
    source_kind: String,
    evidence_file_id: Option<Uuid>,
    sop_document_id: Option<Uuid>,
    file_name_snapshot: String,
    sha256: String,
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
    let mut sql = String::from(
        "SELECT id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,valid_until_year,status,source_kind,evidence_file_id,sop_document_id,file_name_snapshot,sha256 FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND (fiscal_year=$2 OR evidence_scope='MULTI_YEAR')",
    );
    if query.chapter.is_some() {
        sql.push_str(" AND chapter_no=$3");
    }
    if query.criterion.is_some() {
        sql.push_str(if query.chapter.is_some() {
            " AND criterion_code=$4"
        } else {
            " AND criterion_code=$3"
        });
    }
    sql.push_str(" ORDER BY chapter_no, criterion_code, created_at DESC");
    let mut q = sqlx::query(AssertSqlSafe(sql))
        .bind(tx.tenant_id())
        .bind(year);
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
    let non_mgr = !is_level1_manager(&ctx);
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
        if (ctx.is_viewer() || (non_mgr && !can_edit_ch))
            && (status != "ACTIVE" || from > year || until.is_some_and(|v| v < year))
        {
            continue;
        }
        items.push(row_to_dto(&row, ctx.is_viewer(), ch, from, until, status)?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(items))
}

fn row_to_dto(
    row: &sqlx::postgres::PgRow,
    viewer: bool,
    chapter_no: i16,
    valid_from_year: i32,
    valid_until_year: Option<i32>,
    status: String,
) -> Result<EvidenceDto, ApiError> {
    Ok(EvidenceDto {
        id: row.try_get("id").map_err(|e| db_error(e, "id"))?,
        criterion_code: row
            .try_get("criterion_code")
            .map_err(|e| db_error(e, "code"))?,
        chapter_no,
        evidence_scope: row
            .try_get("evidence_scope")
            .map_err(|e| db_error(e, "scope"))?,
        fiscal_year: row.try_get("fiscal_year").ok(),
        valid_from_year,
        valid_until_year,
        status,
        source_kind: row
            .try_get("source_kind")
            .map_err(|e| db_error(e, "source"))?,
        evidence_file_id: (!viewer)
            .then(|| row.try_get("evidence_file_id").ok())
            .flatten(),
        sop_document_id: row.try_get("sop_document_id").ok(),
        file_name_snapshot: row
            .try_get("file_name_snapshot")
            .map_err(|e| db_error(e, "name"))?,
        sha256: row.try_get("sha256").map_err(|e| db_error(e, "sha256"))?,
    })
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
    if let Some(ref link) = req.live_link_json {
        ensure_validation_zero_pii_json(link)?;
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    if let Some(cab_id) = req.cabinet_id {
        let cab_st: Option<String> = sqlx::query_scalar(
            "SELECT status FROM public.iso2429_cabinets WHERE tenant_id=$1 AND id=$2 FOR SHARE",
        )
        .bind(tenant)
        .bind(cab_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "check cabinet"))?;
        match cab_st.as_deref() {
            None => return Err(ApiError::not_found("Không tìm thấy tủ hồ sơ 2429-BYT.")),
            Some("LOCKED") => {
                return Err(ApiError::record_locked(
                    "Tủ hồ sơ 2429-BYT đã LOCKED, không thể thêm bằng chứng.",
                ));
            }
            _ => {}
        }
    }
    let mut sha256 = req.sha256;
    let mut file_name = match req.file_name_snapshot {
        Some(v) if !v.trim().is_empty() => clean_text(&v, "Tên tệp bằng chứng", 1, 512)?,
        _ => String::new(),
    };
    if req.source_kind == "S3" && status != "MISSING" {
        let fid = req
            .evidence_file_id
            .ok_or_else(|| ApiError::validation("Bằng chứng S3 phải chỉ định evidence_file_id."))?;
        let frow: Option<(String, String)> = sqlx::query_as("SELECT file_name, sha256 FROM public.evidence_files WHERE tenant_id=$1 AND id=$2 AND status='COMMITTED'")
            .bind(tenant).bind(fid).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "verify file"))?;
        let Some((cname, csha)) = frow else {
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
        if file_name.is_empty() {
            file_name = clean_text(&cname, "Tên tệp bằng chứng", 1, 512)?;
        }
    }
    if req.evidence_scope == "ANNUAL" && status != "MISSING" && file_name.is_empty() {
        return Err(ApiError::validation("Bằng chứng ANNUAL phải có tên tệp."));
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.iso2429_evidence_items(id,tenant_id,cabinet_id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,valid_until_year,status,source_kind,evidence_file_id,sop_document_id,live_link_json,file_name_snapshot,sha256,created_by) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)")
        .bind(id).bind(tenant).bind(req.cabinet_id).bind(&req.criterion_code).bind(req.chapter_no).bind(&req.evidence_scope).bind(req.fiscal_year).bind(req.valid_from_year).bind(req.valid_until_year).bind(&status).bind(&req.source_kind).bind(req.evidence_file_id).bind(req.sop_document_id).bind(req.live_link_json).bind(&file_name).bind(&sha256).bind(ctx.user_id).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(&mut tx, &headers, "CREATE_ISO2429_EVIDENCE", id, None, serde_json::json!({"criterion_code": &req.criterion_code, "scope": &req.evidence_scope, "status": &status}), false).await?;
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
        file_name_snapshot: file_name,
        sha256,
    }))
}
