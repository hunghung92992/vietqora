use axum::http::HeaderMap;
use chrono::Utc;
use serde_json::{Value, json};
use sqlx::PgConnection;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::load_manifest;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, AuditRecordInput, TenantContext, ZeroPiiString};

use crate::auth::require_documents_edit;
use crate::routes::auth::extract_client_ip;
use crate::routes::mod014_equipment::ensure_module_enabled;

pub(crate) const MODULE: &str = "DOCUMENTS";

pub(crate) async fn begin_documents_tx<'a>(
    db: &'a sqlx::PgPool,
    ctx: &TenantContext,
) -> Result<TenantTx<'a>, ApiError> {
    ctx.ensure_user_active()?;
    ctx.ensure_lab_active()?;
    let mut tx = TenantTx::begin(db, ctx).await?;
    ensure_module_enabled(&mut tx, ctx, MODULE).await?;
    Ok(tx)
}

pub(crate) fn edit_gate(ctx: &TenantContext) -> Result<(), ApiError> {
    require_documents_edit(ctx)
}

pub(crate) fn validate_text(
    value: &str,
    label: &str,
    min: usize,
    max: usize,
) -> Result<String, ApiError> {
    let value = value.trim();
    if value.chars().count() < min || value.chars().count() > max {
        return Err(ApiError::validation(format!(
            "{label} phải dài từ {min} đến {max} ký tự."
        )));
    }
    ZeroPiiString::try_new(value.to_owned())
        .map_err(|_| ApiError::pii_rejected(format!("{label} chứa dữ liệu định danh bị cấm.")))?;
    Ok(value.to_owned())
}

pub(crate) fn validate_sha(value: &str) -> Result<String, ApiError> {
    let value = value.trim().to_ascii_lowercase();
    if value.len() != 64 || !value.chars().all(|c| c.is_ascii_hexdigit()) {
        return Err(ApiError::validation("sha256 phải là chuỗi hex 64 ký tự."));
    }
    Ok(value)
}

pub(crate) fn validate_criteria(criteria: &[String]) -> Result<Vec<String>, ApiError> {
    let manifest = load_manifest().map_err(|_| ApiError::internal())?;
    let mut out = Vec::with_capacity(criteria.len());
    for raw in criteria {
        let code = validate_text(raw, "Mã tiêu chí", 1, 16)?;
        if manifest.criterion_by_code(&code).is_none() {
            return Err(ApiError::validation(format!(
                "Tiêu chí 2429-BYT không hợp lệ: {code}."
            )));
        }
        out.push(code);
    }
    out.sort();
    out.dedup();
    Ok(out)
}

pub(crate) fn chapter_for_criterion(code: &str) -> Result<i16, ApiError> {
    let manifest = load_manifest().map_err(|_| ApiError::internal())?;
    manifest
        .chapters
        .iter()
        .find(|chapter| {
            chapter
                .criteria
                .iter()
                .any(|criterion| criterion.code == code)
        })
        .map(|chapter| i16::from(chapter.chapter_no))
        .ok_or_else(|| ApiError::validation("Tiêu chí 2429-BYT không hợp lệ."))
}

pub(crate) async fn audit(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    action: &str,
    id: Uuid,
    before: Option<Value>,
    after: Value,
    high_risk: bool,
) -> Result<(), ApiError> {
    append_audit_log(
        tx,
        &AuditRecordInput {
            module_code: MODULE.to_owned(),
            action: action.to_owned(),
            is_high_risk: high_risk,
            before_json: before,
            after_json: Some(json!({"id": id, "data": after})),
            reason: None,
            ip_addr: extract_client_ip(headers),
            created_at: Utc::now(),
        },
    )
    .await
    .map(|_| ())
}

pub(crate) fn db_error(error: sqlx::Error, operation: &str) -> ApiError {
    tracing::error!(error = %error, operation, "documents database operation failed");
    ApiError::database_unavailable()
}

pub(crate) fn constraint_error(error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db) = &error {
        match db.code().as_deref() {
            Some("23505") => return ApiError::conflict("Tài liệu đã tồn tại."),
            Some("23503") => {
                return ApiError::not_found("Tham chiếu tài liệu không tồn tại trong Lab.");
            }
            Some("23514") => return ApiError::validation("Tài liệu vi phạm ràng buộc nghiệp vụ."),
            Some("42501") => return ApiError::record_locked("Tài liệu đã khóa bất biến."),
            _ => {}
        }
    }
    db_error(error, "documents constraint")
}

pub(crate) async fn sync_sop_criteria(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    document_id: Uuid,
    criteria: &[String],
    file_name: &str,
    sha256: &str,
    created_by: Uuid,
) -> Result<(), ApiError> {
    sqlx::query(
        "UPDATE public.iso2429_evidence_items SET status='ARCHIVED',updated_at=now() WHERE tenant_id=$1 AND source_kind='SOP' AND sop_document_id=$2 AND status='ACTIVE' AND NOT (criterion_code = ANY($3))",
    )
    .bind(tenant_id)
    .bind(document_id)
    .bind(criteria)
    .execute(&mut *conn)
    .await
    .map_err(|e| db_error(e, "archive removed SOP criteria"))?;

    for criterion in criteria {
        let chapter = chapter_for_criterion(criterion)?;
        let existing: Option<Uuid> = sqlx::query_scalar(
            "SELECT id FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND source_kind='SOP' AND sop_document_id=$2 AND criterion_code=$3 ORDER BY id LIMIT 1",
        )
        .bind(tenant_id)
        .bind(document_id)
        .bind(criterion)
        .fetch_optional(&mut *conn)
        .await
        .map_err(|e| db_error(e, "find SOP criterion evidence"))?;
        if let Some(item_id) = existing {
            sqlx::query("UPDATE public.iso2429_evidence_items SET chapter_no=$3,status='ACTIVE',file_name_snapshot=$4,sha256=$5,updated_at=now() WHERE tenant_id=$1 AND id=$2")
                .bind(tenant_id).bind(item_id).bind(chapter).bind(file_name).bind(sha256)
                .execute(&mut *conn).await.map_err(|e| db_error(e, "reactivate SOP criterion evidence"))?;
        } else {
            sqlx::query("INSERT INTO public.iso2429_evidence_items(id,tenant_id,criterion_code,chapter_no,evidence_scope,valid_from_year,status,source_kind,sop_document_id,file_name_snapshot,sha256,created_by) VALUES(gen_random_uuid(),$1,$2,$3,'MULTI_YEAR',EXTRACT(YEAR FROM CURRENT_DATE)::int,'ACTIVE','SOP',$4,$5,$6,$7)")
                .bind(tenant_id).bind(criterion).bind(chapter).bind(document_id).bind(file_name).bind(sha256).bind(created_by)
                .execute(&mut *conn).await.map_err(constraint_error)?;
        }
    }
    Ok(())
}

pub(crate) async fn file_metadata(
    conn: &mut PgConnection,
    tenant_id: Uuid,
    file_id: Uuid,
) -> Result<(Uuid, String, String, String), ApiError> {
    sqlx::query_as(
        "SELECT owner_id, file_name, sha256, s3_key FROM public.evidence_files WHERE tenant_id=$1 AND id=$2 AND owner_module='DOCUMENTS' AND status='COMMITTED'",
    )
    .bind(tenant_id)
    .bind(file_id)
    .fetch_optional(conn)
    .await
    .map_err(|e| db_error(e, "document evidence file"))?
    .ok_or_else(|| ApiError::not_found("Tệp chưa COMMITTED hoặc không thuộc Lab."))
}
