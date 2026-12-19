//! Binary exports for MOD-002 validation dossiers.

use axum::{
    Extension, Router,
    body::Body,
    extract::{Path, State},
    http::Response,
    routing::get,
};
use chrono::{DateTime, Utc};
use serde_json::json;
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};
use vietqora_reports::{
    Mod002DossierReportInput, Mod002StudySummary, ZipEntry, build_mod002_zip_bundle,
    render_mod002_docx, render_mod002_xlsx,
};

use super::{ensure_read, ensure_validation_enabled, map_db, support};
use crate::state::AppState;
use support::{binary_response, map_report_error, sanitize_filename_component, warning_text};

const DOCX_TYPE: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const XLSX_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

#[derive(Debug, Clone, Copy)]
enum ExportFormat {
    Docx,
    Xlsx,
    Zip,
}

impl ExportFormat {
    fn content_type(self) -> &'static str {
        match self {
            Self::Docx => DOCX_TYPE,
            Self::Xlsx => XLSX_TYPE,
            Self::Zip => "application/zip",
        }
    }
}

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/validation/dossiers/{id}/export/docx",
            get(export_docx),
        )
        .route(
            "/api/v1/validation/dossiers/{id}/export/xlsx",
            get(export_xlsx),
        )
        .route(
            "/api/v1/validation/dossiers/{id}/export/zip",
            get(export_zip),
        )
}

async fn export_docx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Response<Body>, ApiError> {
    export_report(state, ctx, id, ExportFormat::Docx).await
}

async fn export_xlsx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Response<Body>, ApiError> {
    export_report(state, ctx, id, ExportFormat::Xlsx).await
}

async fn export_zip(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Response<Body>, ApiError> {
    export_report(state, ctx, id, ExportFormat::Zip).await
}

async fn export_report(
    state: AppState,
    ctx: TenantContext,
    id: Uuid,
    format: ExportFormat,
) -> Result<Response<Body>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let input = load_report_input(&mut tx, id).await?;
    let attachments = if matches!(format, ExportFormat::Zip) {
        vec![load_metadata_entry(&mut tx, id, &input).await?]
    } else {
        Vec::new()
    };
    tx.commit().await?;
    let (bytes, extension) = match format {
        ExportFormat::Docx => (
            render_mod002_docx(&input).map_err(map_report_error)?,
            "docx",
        ),
        ExportFormat::Xlsx => (
            render_mod002_xlsx(&input).map_err(map_report_error)?,
            "xlsx",
        ),
        ExportFormat::Zip => (
            build_mod002_zip_bundle(&input, &attachments)
                .map_err(map_report_error)?
                .0,
            "zip",
        ),
    };
    let code = sanitize_filename_component(&input.dossier_code);
    let filename = if extension == "zip" {
        format!("MOD002_{code}_bundle.zip")
    } else {
        format!("MOD002_{code}.{extension}")
    };
    binary_response(format.content_type(), &filename, bytes)
}

async fn load_report_input(
    tx: &mut TenantTx<'_>,
    id: Uuid,
) -> Result<Mod002DossierReportInput, ApiError> {
    let dossier = sqlx::query(
        "SELECT d.dossier_code, d.title, d.template_code, d.status, d.overall_verdict, btrim(d.integrity_hash) AS integrity_hash, d.approved_at, COALESCE(NULLIF(btrim(t.name), ''), 'Phòng Xét nghiệm') AS tenant_name FROM public.validation_dossiers d LEFT JOIN public.tenants t ON t.id=d.tenant_id WHERE d.tenant_id=$1 AND d.id=$2",
    ).bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await
        .map_err(|e| map_db(e, "load validation export dossier"))?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm."))?;
    let status: String = dossier
        .try_get("status")
        .map_err(|e| map_db(e, "export status"))?;
    let approved_at: Option<DateTime<Utc>> = dossier
        .try_get("approved_at")
        .map_err(|e| map_db(e, "export approved_at"))?;
    let rows = sqlx::query("SELECT protocol_code, protocol_version, verdict, result_payload FROM public.validation_studies WHERE tenant_id=$1 AND dossier_id=$2 ORDER BY protocol_code ASC")
        .bind(tx.tenant_id()).bind(id).fetch_all(tx.tx_mut().as_mut()).await
        .map_err(|e| map_db(e, "load validation export studies"))?;
    let studies = rows
        .iter()
        .map(|row| {
            let payload: serde_json::Value = row
                .try_get("result_payload")
                .map_err(|e| map_db(e, "export result payload"))?;
            Ok(Mod002StudySummary {
                protocol_code: row
                    .try_get("protocol_code")
                    .map_err(|e| map_db(e, "export protocol"))?,
                protocol_version: row
                    .try_get("protocol_version")
                    .map_err(|e| map_db(e, "export protocol version"))?,
                verdict: row
                    .try_get::<Option<String>, _>("verdict")
                    .map_err(|e| map_db(e, "export verdict"))?
                    .unwrap_or_else(|| "PENDING".to_owned()),
                warning: warning_text(&payload),
            })
        })
        .collect::<Result<Vec<_>, ApiError>>()?;
    let tenant_name: String = dossier
        .try_get("tenant_name")
        .map_err(|e| map_db(e, "export tenant"))?;
    Ok(Mod002DossierReportInput {
        dossier_code: dossier
            .try_get("dossier_code")
            .map_err(|e| map_db(e, "export dossier code"))?,
        title: dossier
            .try_get("title")
            .map_err(|e| map_db(e, "export title"))?,
        template_type: dossier
            .try_get::<Option<String>, _>("template_code")
            .map_err(|e| map_db(e, "export template"))?
            .unwrap_or_else(|| "CUSTOM".to_owned()),
        status: status.clone(),
        overall_verdict: dossier
            .try_get::<Option<String>, _>("overall_verdict")
            .map_err(|e| map_db(e, "export overall verdict"))?
            .unwrap_or_else(|| "PENDING".to_owned()),
        organization_name: tenant_name.clone(),
        department_name: tenant_name,
        integrity_hash: dossier
            .try_get("integrity_hash")
            .map_err(|e| map_db(e, "export hash"))?,
        locked_at: if status == "LOCKED" {
            approved_at.map(|value| value.to_rfc3339())
        } else {
            None
        },
        studies,
    })
}

async fn load_metadata_entry(
    tx: &mut TenantTx<'_>,
    id: Uuid,
    input: &Mod002DossierReportInput,
) -> Result<ZipEntry, ApiError> {
    let rows = sqlx::query("SELECT file_name, sha256 FROM public.evidence_files WHERE tenant_id=$1 AND owner_module='MOD-002' AND owner_id=$2 AND status='COMMITTED' ORDER BY file_name ASC, id ASC")
        .bind(tx.tenant_id()).bind(id).fetch_all(tx.tx_mut().as_mut()).await
        .map_err(|e| map_db(e, "load validation export evidence"))?;
    let evidence_files = rows.iter().map(|row| Ok(json!({
        "file_name": row.try_get::<String, _>("file_name").map_err(|e| map_db(e, "export evidence name"))?,
        "sha256": row.try_get::<String, _>("sha256").map_err(|e| map_db(e, "export evidence hash"))?,
    }))).collect::<Result<Vec<_>, ApiError>>()?;
    let metadata = json!({ "dossier_code": input.dossier_code, "title": input.title, "status": input.status, "overall_verdict": input.overall_verdict, "integrity_hash": input.integrity_hash, "evidence_files": evidence_files });
    Ok(ZipEntry::new(
        "dossier_metadata.json",
        serde_json::to_vec(&metadata).map_err(|_| ApiError::internal())?,
    ))
}
