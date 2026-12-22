//! Excel and ZIP interchange for MOD-004 ISO 2429 cabinets.
#![forbid(unsafe_code)]
use super::support::{
    audit, constraint_error, db_error, edit_gate, is_level1_manager, module_gate, parse_sub_items,
    read_gate, score_for_cabinet, status_value, write_gate,
};
use crate::state::AppState;
use axum::{
    Extension, Router,
    body::{Body, Bytes},
    extract::{DefaultBodyLimit, Path, State},
    http::{HeaderValue, Response, StatusCode, header},
    routing::{get, post},
};
use chrono::Utc;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::{
    CriterionEvalInput, CriterionStatus, StarLevel, criterion_by_code,
};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};
use vietqora_reports::{
    Iso2429CriterionInput, Iso2429ExcelInput, ZipEntry, build_iso2429_12folder_zip,
    parse_and_validate_iso2429_xlsx, render_iso2429_16sheet_xlsx,
};
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";
const ZIP: &str = "application/zip";
const MAX_IMPORT: usize = 10 * 1024 * 1024;
pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/iso2429/cabinets/{year}/export/xlsx",
            get(export_xlsx),
        )
        .route(
            "/api/v1/iso2429/cabinets/{year}/export/zip",
            get(export_zip),
        )
        .route(
            "/api/v1/iso2429/cabinets/{year}/import/xlsx",
            post(import_xlsx).layer(DefaultBodyLimit::max(MAX_IMPORT)),
        )
}
async fn export_xlsx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<Response<Body>, ApiError> {
    export(state, ctx, year, false).await
}
async fn export_zip(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<Response<Body>, ApiError> {
    export(state, ctx, year, true).await
}
async fn export(
    state: AppState,
    ctx: TenantContext,
    year: i32,
    zip: bool,
) -> Result<Response<Body>, ApiError> {
    read_gate(&ctx)?;
    validate_year(year)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let (cabinet, input, score) = load_export_data(&mut tx, year).await?;
    let evidence = if zip {
        vec![load_evidence_index(&mut tx, cabinet).await?]
    } else {
        Vec::new()
    };
    tx.commit().await?;
    let (bytes, kind, name) = if zip {
        (
            build_iso2429_12folder_zip(&input, &score, &evidence)
                .map_err(map_report_error)?
                .0,
            ZIP,
            format!("ISO2429_{year}.zip"),
        )
    } else {
        (
            render_iso2429_16sheet_xlsx(&input).map_err(map_report_error)?,
            XLSX,
            format!("ISO2429_{year}.xlsx"),
        )
    };
    binary_response(kind, &name, bytes)
}
async fn import_xlsx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: axum::http::HeaderMap,
    Path(year): Path<i32>,
    body: Bytes,
) -> Result<ApiResponse<Value>, ApiError> {
    write_gate(&ctx)?;
    if !is_level1_manager(&ctx) {
        return Err(ApiError::forbidden());
    }
    validate_year(year)?;
    if body.is_empty() {
        return Err(ApiError::validation(
            "Tệp Excel 2429-BYT không được để trống.",
        ));
    }
    let report = parse_and_validate_iso2429_xlsx(body.as_ref()).map_err(map_report_error)?;
    if report.criteria.is_empty() {
        return Err(ApiError::validation("Tệp Excel không có tiêu chí để nhập."));
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    let cabinet = sqlx::query("SELECT id,status FROM public.iso2429_cabinets WHERE tenant_id=$1 AND fiscal_year=$2 FOR UPDATE").bind(tenant).bind(year).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "lock cabinet for import"))?.ok_or_else(|| ApiError::not_found("Không tìm thấy tủ hồ sơ 2429-BYT."))?;
    let cabinet_id: Uuid = cabinet
        .try_get("id")
        .map_err(|e| db_error(e, "import cabinet id"))?;
    if cabinet
        .try_get::<String, _>("status")
        .map_err(|e| db_error(e, "import cabinet status"))?
        == "LOCKED"
    {
        return Err(ApiError::record_locked(
            "Tủ hồ sơ 2429-BYT đã LOCKED, không thể nhập Excel.",
        ));
    }
    let rows = sqlx::query("SELECT criterion_code,chapter_no,status FROM public.iso2429_evaluations WHERE tenant_id=$1 AND cabinet_id=$2 FOR UPDATE").bind(tenant).bind(cabinet_id).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "load evaluations for import"))?;
    let mut chapters = std::collections::HashMap::with_capacity(rows.len());
    let mut before = Vec::with_capacity(rows.len());
    for row in rows {
        let code: String = row
            .try_get("criterion_code")
            .map_err(|e| db_error(e, "import criterion"))?;
        chapters.insert(
            code.clone(),
            row.try_get::<i16, _>("chapter_no")
                .map_err(|e| db_error(e, "import chapter"))?,
        );
        before.push(json!({"criterion_code": code, "status": row.try_get::<Option<String>, _>("status").ok()}));
    }
    for criterion in &report.criteria {
        let chapter = u8::try_from(*chapters.get(&criterion.criterion_code).ok_or_else(|| {
            ApiError::validation("Tệp Excel chứa tiêu chí không thuộc tủ hồ sơ.")
        })?)
        .map_err(|_| ApiError::validation("Chương 2429-BYT không hợp lệ."))?;
        edit_gate(&ctx, chapter)?;
        update_evaluation(&mut tx, cabinet_id, chapter, criterion).await?;
    }
    let score = score_for_cabinet(&mut tx, cabinet_id).await?;
    audit(&mut tx, &headers, "IMPORT_ISO2429_XLSX", cabinet_id, Some(json!({"evaluations": before})), json!({"fiscal_year": year, "updated_count": report.criteria.len(), "earned": score.earned, "applied_max": score.applied_max}), true).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"cabinet_id": cabinet_id, "fiscal_year": year, "updated_count": report.criteria.len(), "score": score}),
    ))
}
async fn update_evaluation(
    tx: &mut TenantTx<'_>,
    cabinet: Uuid,
    chapter: u8,
    criterion: &CriterionEvalInput,
) -> Result<(), ApiError> {
    let def = criterion_by_code(&criterion.criterion_code)
        .map_err(|_| ApiError::validation("Mã tiêu chí 2429-BYT không hợp lệ."))?;
    let star = match def.star_level {
        StarLevel::None => 0,
        StarLevel::Star1 => 1,
        StarLevel::Star3 => 3,
    };
    let scored = vietqora_calc_engine::iso2429::score_cabinet(std::slice::from_ref(criterion))
        .map_err(|e| ApiError::validation(format!("Dữ liệu chấm điểm không hợp lệ: {e}")))?;
    let earned = scored
        .traces
        .iter()
        .find(|x| x.criterion_code == criterion.criterion_code)
        .map(|x| x.earned)
        .ok_or_else(ApiError::internal)?;
    let sub_items = serde_json::to_value(&criterion.sub_items).map_err(|_| ApiError::internal())?;
    let result = sqlx::query("UPDATE public.iso2429_evaluations SET status=$3,star_level=$4,sub_items_json=$5,score=$6,comment=$7,updated_at=now() WHERE tenant_id=$1 AND cabinet_id=$2 AND chapter_no=$8 AND criterion_code=$9").bind(tx.tenant_id()).bind(cabinet).bind(status_code(&criterion.status)).bind(star).bind(sub_items).bind(earned).bind(&criterion.note).bind(i16::from(chapter)).bind(&criterion.criterion_code).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    if result.rows_affected() != 1 {
        return Err(ApiError::validation(
            "Không thể cập nhật tiêu chí 2429-BYT.",
        ));
    }
    Ok(())
}
async fn load_export_data(
    tx: &mut TenantTx<'_>,
    year: i32,
) -> Result<
    (
        Uuid,
        Iso2429ExcelInput,
        vietqora_calc_engine::iso2429::CabinetScoreResult,
    ),
    ApiError,
> {
    let row = sqlx::query("SELECT c.id,COALESCE(NULLIF(btrim(t.organization_name),''),t.name) AS organization_name,t.name AS lab_name FROM public.iso2429_cabinets c JOIN public.tenants t ON t.id=c.tenant_id WHERE c.tenant_id=$1 AND c.fiscal_year=$2").bind(tx.tenant_id()).bind(year).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "load export cabinet"))?.ok_or_else(|| ApiError::not_found("Không tìm thấy tủ hồ sơ 2429-BYT."))?;
    let cabinet: Uuid = row
        .try_get("id")
        .map_err(|e| db_error(e, "export cabinet id"))?;
    let rows = sqlx::query("SELECT criterion_code,status,sub_items_json,comment FROM public.iso2429_evaluations WHERE tenant_id=$1 AND cabinet_id=$2 ORDER BY chapter_no,criterion_code").bind(tx.tenant_id()).bind(cabinet).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "load export evaluations"))?;
    let mut criteria = Vec::with_capacity(rows.len());
    for row in rows {
        let raw_status = row.try_get::<Option<String>, _>("status").ok().flatten();
        let status = status_value(raw_status.as_deref().unwrap_or("K"))?;
        let sub: Value = row
            .try_get("sub_items_json")
            .map_err(|e| db_error(e, "export subitems"))?;
        criteria.push(Iso2429CriterionInput {
            criterion_code: row
                .try_get("criterion_code")
                .map_err(|e| db_error(e, "export criterion"))?,
            status,
            sub_items: parse_sub_items(&sub)?,
            comment: row.try_get("comment").ok(),
            evidence_note: None,
        });
    }
    let score = score_for_cabinet(tx, cabinet).await?;
    Ok((
        cabinet,
        Iso2429ExcelInput {
            organization_name: row
                .try_get("organization_name")
                .map_err(|e| db_error(e, "export organization"))?,
            lab_name: row
                .try_get("lab_name")
                .map_err(|e| db_error(e, "export lab"))?,
            fiscal_year: year,
            exported_at: Utc::now().to_rfc3339(),
            inspector_name: String::new(),
            hide_financial_inspector_view: true,
            criteria,
        },
        score,
    ))
}
async fn load_evidence_index(tx: &mut TenantTx<'_>, cabinet: Uuid) -> Result<ZipEntry, ApiError> {
    let rows = sqlx::query("SELECT criterion_code,chapter_no,evidence_scope,source_kind,file_name_snapshot,sha256,status FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND ((cabinet_id=$2 AND evidence_scope='ANNUAL') OR (cabinet_id IS NULL AND evidence_scope='MULTI_YEAR')) ORDER BY chapter_no,criterion_code,file_name_snapshot").bind(tx.tenant_id()).bind(cabinet).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "load export evidence"))?;
    let mut entries = Vec::with_capacity(rows.len());
    for row in rows {
        entries.push(json!({"criterion_code": row.try_get::<String, _>("criterion_code").map_err(|e| db_error(e, "evidence criterion"))?, "chapter_no": row.try_get::<i16, _>("chapter_no").map_err(|e| db_error(e, "evidence chapter"))?, "evidence_scope": row.try_get::<String, _>("evidence_scope").map_err(|e| db_error(e, "evidence scope"))?, "source_kind": row.try_get::<String, _>("source_kind").map_err(|e| db_error(e, "evidence source"))?, "file_name": row.try_get::<String, _>("file_name_snapshot").map_err(|e| db_error(e, "evidence file"))?, "sha256": row.try_get::<String, _>("sha256").map_err(|e| db_error(e, "evidence hash"))?, "status": row.try_get::<String, _>("status").map_err(|e| db_error(e, "evidence status"))?}));
    }
    Ok(ZipEntry::new(
        "evidence/evidence_index.json",
        serde_json::to_vec(&entries).map_err(|_| ApiError::internal())?,
    ))
}
fn validate_year(year: i32) -> Result<(), ApiError> {
    if (2020..=2100).contains(&year) {
        Ok(())
    } else {
        Err(ApiError::validation(
            "Năm tài chính phải nằm trong khoảng 2020..=2100.",
        ))
    }
}
fn status_code(status: &CriterionStatus) -> &'static str {
    match status {
        CriterionStatus::Dat => "D",
        CriterionStatus::MotPhan => "MP",
        CriterionStatus::KhongDat => "K",
        CriterionStatus::KhongApDung => "KAD",
    }
}
fn map_report_error(error: vietqora_reports::ReportError) -> ApiError {
    match error {
        vietqora_reports::ReportError::ZeroPiiViolation(detail) => ApiError::pii_rejected(detail),
        vietqora_reports::ReportError::InvalidInput(detail)
        | vietqora_reports::ReportError::CalcEngine(detail) => ApiError::validation(detail),
        vietqora_reports::ReportError::FormulaInjection => {
            ApiError::validation("Tệp Excel chứa công thức không được phép.")
        }
        other => {
            tracing::error!(error = %other, "MOD-004 Excel report operation failed");
            ApiError::internal()
        }
    }
}
fn binary_response(kind: &str, filename: &str, bytes: Vec<u8>) -> Result<Response<Body>, ApiError> {
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .map_err(|_| ApiError::internal())?;
    Response::builder()
        .status(StatusCode::OK)
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())
}
