//! Gói 2A — Tách chiết mẫu nội kiểm (Aliquoting) & Đánh giá IQC Định tính (Vạch C/T).
//!
//! - Tự sinh mã ống `[eqa_sample_code]/D1..Dn` (chứng dương) & `[eqa_sample_code]/A1..An` (chứng âm)
//!   trên server, khóa tuần tự chống trùng mã.
//! - Tiêu thụ ống `AVAILABLE -> USED` nguyên tử trong cùng transaction tạo/cập nhật phiếu định tính
//!   bằng `app.lock_iqc_operations` + `FOR UPDATE` + kiểm `rows_affected() == 1`.
//! - Zero-PII tuyệt đối trên mọi trường văn bản/JSON, Audit Hash Chain đầy đủ, chặn `VIEWER` `403`.

use std::collections::{HashMap, HashSet};

use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::auth::require_write;
use crate::routes::mod011_capa::{
    ensure_capa_enabled, ensure_capa_zero_pii_json, next_ticket_code,
};
use crate::routes::mod014_equipment::vietnam_today;
use crate::state::AppState;

use super::analytics::ensure_entity_exists;
use super::{
    audit_with_risk, begin, begin_read, database_error, lock_operations, locked, require_manage,
    validate_clean_text, validate_clinical_date, validate_single_line_text,
};

const MAX_TUBES_PER_GENERATE_REQ: usize = 200;
const MAX_COMPARISONS_PER_BATCH: usize = 50;
const MAX_READINGS_PER_RECORD: usize = 100;

fn default_source_type() -> String {
    "EQA_SAMPLE".to_owned()
}

fn default_department() -> String {
    "GENERAL".to_owned()
}

fn default_json_object() -> Value {
    json!({})
}

fn default_true() -> bool {
    true
}

fn escape_like_pattern(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len() + 2);
    out.push('%');
    for ch in raw.chars() {
        if matches!(ch, '\\' | '%' | '_') {
            out.push('\\');
        }
        out.push(ch);
    }
    out.push('%');
    out
}

async fn ensure_qual_period_open(
    tx: &mut TenantTx<'_>,
    department: &str,
    performed_date: NaiveDate,
) -> Result<(), ApiError> {
    let period_ym = format!("{:04}-{:02}", performed_date.year(), performed_date.month());
    let is_locked: bool = sqlx::query_scalar(
        "SELECT EXISTS(
           SELECT 1 FROM public.iqc_month_locks
           WHERE tenant_id = $1 AND department = $2 AND period_ym = $3 AND status = 'LOCKED'
         )",
    )
    .bind(tx.tenant_id())
    .bind(department)
    .bind(&period_ym)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if is_locked {
        return Err(locked());
    }
    Ok(())
}

fn validate_sample_code(raw: &str) -> Result<String, ApiError> {
    let cleaned = validate_single_line_text(raw, "Mã mẫu ngoại kiểm", 1, 64)?;
    if cleaned.chars().any(|c| matches!(c, '|' | '/' | '\\')) {
        return Err(ApiError::validation(
            "Mã mẫu ngoại kiểm không được chứa ký tự |, /, \\.",
        ));
    }
    Ok(cleaned)
}

fn validate_source_type(raw: &str) -> Result<&'static str, ApiError> {
    match raw.trim() {
        "EQA_SAMPLE" => Ok("EQA_SAMPLE"),
        "REFERENCE_MATERIAL" => Ok("REFERENCE_MATERIAL"),
        "IN_HOUSE_POOL" => Ok("IN_HOUSE_POOL"),
        _ => Err(ApiError::validation(
            "Nguồn mẫu tách chiết phải là EQA_SAMPLE, REFERENCE_MATERIAL hoặc IN_HOUSE_POOL.",
        )),
    }
}

fn validate_batch_status(raw: &str) -> Result<&'static str, ApiError> {
    match raw.trim() {
        "ACTIVE" => Ok("ACTIVE"),
        "COMPLETED" => Ok("COMPLETED"),
        "ARCHIVED" => Ok("ARCHIVED"),
        _ => Err(ApiError::validation(
            "Trạng thái đợt tách chiết phải là ACTIVE, COMPLETED hoặc ARCHIVED.",
        )),
    }
}

fn validate_sample_role(raw: &str) -> Result<&'static str, ApiError> {
    match raw.trim() {
        "POSITIVE" => Ok("POSITIVE"),
        "NEGATIVE" => Ok("NEGATIVE"),
        "MIXED" => Ok("MIXED"),
        _ => Err(ApiError::validation(
            "Vai trò mẫu đối chiếu phải là POSITIVE, NEGATIVE hoặc MIXED.",
        )),
    }
}

fn validate_process_params(
    centrifuge_rpm: Option<i32>,
    centrifuge_minutes: Option<f64>,
    aliquot_volume_ul: Option<f64>,
    storage_temp_c: Option<f64>,
    extra_params: &Value,
) -> Result<(), ApiError> {
    if let Some(rpm) = centrifuge_rpm
        && !(0..=100_000).contains(&rpm)
    {
        return Err(ApiError::validation(
            "Tốc độ ly tâm phải từ 0 đến 100.000 rpm.",
        ));
    }
    if let Some(min) = centrifuge_minutes
        && (!min.is_finite() || !(0.0..=1440.0).contains(&min))
    {
        return Err(ApiError::validation(
            "Thời gian ly tâm phải từ 0 đến 1440 phút.",
        ));
    }
    if let Some(vol) = aliquot_volume_ul
        && (!vol.is_finite() || vol < 0.01 || vol > 1_000_000.0)
    {
        return Err(ApiError::validation(
            "Thể tích tách chiết phải trong [0.01, 1.000.000] µL.",
        ));
    }
    if let Some(temp) = storage_temp_c
        && (!temp.is_finite() || !(-196.0..=60.0).contains(&temp))
    {
        return Err(ApiError::validation(
            "Nhiệt độ bảo quản phải từ -196°C đến 60°C.",
        ));
    }
    if !extra_params.is_object() {
        return Err(ApiError::validation(
            "extra_params_json phải là đối tượng JSON.",
        ));
    }
    ensure_capa_zero_pii_json(extra_params)?;
    Ok(())
}

async fn next_aliquot_batch_code(
    tx: &mut TenantTx<'_>,
    aliquot_date: NaiveDate,
) -> Result<String, ApiError> {
    let prefix = format!("TC-{}", aliquot_date.format("%Y%m%d"));
    let pattern = format!("{prefix}-%");
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM public.iqc_aliquot_batches
         WHERE tenant_id = $1 AND batch_code LIKE $2",
    )
    .bind(tx.tenant_id())
    .bind(&pattern)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    for offset in 1..=1000i64 {
        let candidate = format!("{prefix}-{:04}", count + offset);
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM public.iqc_aliquot_batches WHERE tenant_id = $1 AND batch_code = $2)",
        )
        .bind(tx.tenant_id())
        .bind(&candidate)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        if !exists {
            return Ok(candidate);
        }
    }
    Ok(format!(
        "{prefix}-{}",
        &Uuid::new_v4().simple().to_string()[..8]
    ))
}

async fn next_qual_record_code(
    tx: &mut TenantTx<'_>,
    performed_date: NaiveDate,
) -> Result<String, ApiError> {
    let prefix = format!("QL-{}", performed_date.format("%Y%m%d"));
    let pattern = format!("{prefix}-%");
    let count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM public.iqc_qualitative_records
         WHERE tenant_id = $1 AND record_code LIKE $2",
    )
    .bind(tx.tenant_id())
    .bind(&pattern)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    for offset in 1..=1000i64 {
        let candidate = format!("{prefix}-{:04}", count + offset);
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM public.iqc_qualitative_records WHERE tenant_id = $1 AND record_code = $2)",
        )
        .bind(tx.tenant_id())
        .bind(&candidate)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        if !exists {
            return Ok(candidate);
        }
    }
    Ok(format!(
        "{prefix}-{}",
        &Uuid::new_v4().simple().to_string()[..8]
    ))
}

// =============================================================================
// DTOs — Aliquoting
// =============================================================================

#[derive(Serialize)]
pub(super) struct AliquotBatchSummaryDto {
    id: Uuid,
    batch_code: String,
    source_type: String,
    eqa_provider: String,
    eqa_round_code: String,
    eqa_result_date: Option<NaiveDate>,
    retest_reagent_name: String,
    retest_reagent_lot: Option<String>,
    retest_reagent_expiry: Option<NaiveDate>,
    aliquot_date: NaiveDate,
    expiry_date: Option<NaiveDate>,
    performed_by: Uuid,
    performed_by_name: Option<String>,
    equipment_id: Option<Uuid>,
    equipment_name: Option<String>,
    test_id: Option<Uuid>,
    test_code: Option<String>,
    test_name: Option<String>,
    department: String,
    centrifuge_rpm: Option<i32>,
    centrifuge_minutes: Option<f64>,
    aliquot_volume_ul: Option<f64>,
    storage_temp_c: Option<f64>,
    process_notes: Option<String>,
    extra_params_json: Value,
    status: String,
    comparisons_count: i64,
    total_tubes: i64,
    available_tubes: i64,
    used_tubes: i64,
    discarded_tubes: i64,
    expired_tubes: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct AliquotComparisonDto {
    id: Uuid,
    batch_id: Uuid,
    eqa_sample_code: String,
    sample_role: String,
    provider_result: String,
    retest_result: String,
    is_concordant: bool,
    positive_tube_count: i32,
    negative_tube_count: i32,
    notes: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct AliquotTubeDto {
    id: Uuid,
    batch_id: Uuid,
    batch_code: Option<String>,
    comparison_id: Option<Uuid>,
    eqa_sample_code: String,
    control_type: String,
    seq_no: i32,
    tube_code: String,
    volume_ul: Option<f64>,
    storage_location: Option<String>,
    expiry_date: Option<NaiveDate>,
    status: String,
    used_at: Option<DateTime<Utc>>,
    used_by: Option<Uuid>,
    used_by_name: Option<String>,
    used_in_qual_record_id: Option<Uuid>,
    used_in_record_code: Option<String>,
    status_note: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct AliquotBatchDetailResponse {
    batch: AliquotBatchSummaryDto,
    comparisons: Vec<AliquotComparisonDto>,
    tubes: Vec<AliquotTubeDto>,
}

fn map_batch_row(r: &sqlx::postgres::PgRow) -> AliquotBatchSummaryDto {
    AliquotBatchSummaryDto {
        id: r.get("id"),
        batch_code: r.get("batch_code"),
        source_type: r.get("source_type"),
        eqa_provider: r.get("eqa_provider"),
        eqa_round_code: r.get("eqa_round_code"),
        eqa_result_date: r.get("eqa_result_date"),
        retest_reagent_name: r.get("retest_reagent_name"),
        retest_reagent_lot: r.get("retest_reagent_lot"),
        retest_reagent_expiry: r.get("retest_reagent_expiry"),
        aliquot_date: r.get("aliquot_date"),
        expiry_date: r.get("expiry_date"),
        performed_by: r.get("performed_by"),
        performed_by_name: r.get("performed_by_name"),
        equipment_id: r.get("equipment_id"),
        equipment_name: r.get("equipment_name"),
        test_id: r.get("test_id"),
        test_code: r.get("test_code"),
        test_name: r.get("test_name"),
        department: r.get("department"),
        centrifuge_rpm: r.get("centrifuge_rpm"),
        centrifuge_minutes: r.get("centrifuge_minutes"),
        aliquot_volume_ul: r.get("aliquot_volume_ul"),
        storage_temp_c: r.get("storage_temp_c"),
        process_notes: r.get("process_notes"),
        extra_params_json: r.get("extra_params_json"),
        status: r.get("status"),
        comparisons_count: r.get("comparisons_count"),
        total_tubes: r.get("total_tubes"),
        available_tubes: r.get("available_tubes"),
        used_tubes: r.get("used_tubes"),
        discarded_tubes: r.get("discarded_tubes"),
        expired_tubes: r.get("expired_tubes"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

fn map_tube_row(r: &sqlx::postgres::PgRow) -> AliquotTubeDto {
    AliquotTubeDto {
        id: r.get("id"),
        batch_id: r.get("batch_id"),
        batch_code: r.get("batch_code"),
        comparison_id: r.get("comparison_id"),
        eqa_sample_code: r.get("eqa_sample_code"),
        control_type: r.get("control_type"),
        seq_no: r.get("seq_no"),
        tube_code: r.get("tube_code"),
        volume_ul: r.get("volume_ul"),
        storage_location: r.get("storage_location"),
        expiry_date: r.get("expiry_date"),
        status: r.get("status"),
        used_at: r.get("used_at"),
        used_by: r.get("used_by"),
        used_by_name: r.get("used_by_name"),
        used_in_qual_record_id: r.get("used_in_qual_record_id"),
        used_in_record_code: r.get("used_in_record_code"),
        status_note: r.get("status_note"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

async fn load_aliquot_batch_detail(
    tx: &mut TenantTx<'_>,
    batch_id: Uuid,
) -> Result<Option<AliquotBatchDetailResponse>, ApiError> {
    let tenant_id = tx.tenant_id();
    let row = sqlx::query(
        "SELECT b.id, b.batch_code, b.source_type, b.eqa_provider, b.eqa_round_code,
                b.eqa_result_date, b.retest_reagent_name, b.retest_reagent_lot,
                b.retest_reagent_expiry, b.aliquot_date, b.expiry_date,
                b.performed_by, u.full_name AS performed_by_name,
                b.equipment_id, e.name AS equipment_name,
                b.test_id, t.code AS test_code, t.name AS test_name,
                b.department, b.centrifuge_rpm,
                b.centrifuge_minutes::double precision AS centrifuge_minutes,
                b.aliquot_volume_ul::double precision AS aliquot_volume_ul,
                b.storage_temp_c::double precision AS storage_temp_c,
                b.process_notes, b.extra_params_json, b.status,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_comparisons c
                 WHERE (c.tenant_id, c.batch_id) = (b.tenant_id, b.id)) AS comparisons_count,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id)) AS total_tubes,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id) AND tb.status = 'AVAILABLE') AS available_tubes,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id) AND tb.status = 'USED') AS used_tubes,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id) AND tb.status = 'DISCARDED') AS discarded_tubes,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id) AND tb.status = 'EXPIRED') AS expired_tubes,
                b.created_at, b.updated_at
         FROM public.iqc_aliquot_batches b
         LEFT JOIN public.users u ON u.id = b.performed_by
         LEFT JOIN public.equipment e ON (e.tenant_id, e.id) = (b.tenant_id, b.equipment_id)
         LEFT JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (b.tenant_id, b.test_id)
         WHERE b.tenant_id = $1 AND b.id = $2",
    )
    .bind(tenant_id)
    .bind(batch_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let Some(batch_row) = row else {
        return Ok(None);
    };
    let batch = map_batch_row(&batch_row);

    let comp_rows = sqlx::query(
        "SELECT id, batch_id, eqa_sample_code, sample_role, provider_result, retest_result,
                is_concordant, positive_tube_count, negative_tube_count, notes, created_at, updated_at
         FROM public.iqc_aliquot_comparisons
         WHERE tenant_id = $1 AND batch_id = $2
         ORDER BY created_at ASC, eqa_sample_code ASC",
    )
    .bind(tenant_id)
    .bind(batch_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let comparisons = comp_rows
        .into_iter()
        .map(|r| AliquotComparisonDto {
            id: r.get("id"),
            batch_id: r.get("batch_id"),
            eqa_sample_code: r.get("eqa_sample_code"),
            sample_role: r.get("sample_role"),
            provider_result: r.get("provider_result"),
            retest_result: r.get("retest_result"),
            is_concordant: r.get("is_concordant"),
            positive_tube_count: r.get("positive_tube_count"),
            negative_tube_count: r.get("negative_tube_count"),
            notes: r.get("notes"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        })
        .collect();

    let tube_rows = sqlx::query(
        "SELECT tb.id, tb.batch_id, b.batch_code, tb.comparison_id, tb.eqa_sample_code,
                tb.control_type, tb.seq_no, tb.tube_code,
                tb.volume_ul::double precision AS volume_ul,
                tb.storage_location, tb.expiry_date, tb.status,
                tb.used_at, tb.used_by, u.full_name AS used_by_name,
                tb.used_in_qual_record_id, q.record_code AS used_in_record_code,
                tb.status_note, tb.created_at, tb.updated_at
         FROM public.iqc_aliquot_tubes tb
         JOIN public.iqc_aliquot_batches b ON (b.tenant_id, b.id) = (tb.tenant_id, tb.batch_id)
         LEFT JOIN public.users u ON u.id = tb.used_by
         LEFT JOIN public.iqc_qualitative_records q
           ON (q.tenant_id, q.id) = (tb.tenant_id, tb.used_in_qual_record_id)
         WHERE tb.tenant_id = $1 AND tb.batch_id = $2
         ORDER BY tb.eqa_sample_code ASC, tb.control_type ASC, tb.seq_no ASC",
    )
    .bind(tenant_id)
    .bind(batch_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let tubes = tube_rows.iter().map(map_tube_row).collect();
    Ok(Some(AliquotBatchDetailResponse {
        batch,
        comparisons,
        tubes,
    }))
}

// =============================================================================
// 1) GET /api/v1/iqc/aliquot-batches
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ListAliquotBatchesQuery {
    department: Option<String>,
    source_type: Option<String>,
    status: Option<String>,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    search: Option<String>,
    limit: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct ListAliquotBatchesResponse {
    items: Vec<AliquotBatchSummaryDto>,
}

pub(super) async fn list_aliquot_batches(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<ListAliquotBatchesQuery>,
) -> Result<ApiResponse<ListAliquotBatchesResponse>, ApiError> {
    let department = match req.department.as_deref() {
        Some(raw) => Some(validate_single_line_text(raw, "Khoa/phòng", 1, 64)?),
        None => None,
    };
    let source_type = match req.source_type.as_deref() {
        Some(raw) => Some(validate_source_type(raw)?),
        None => None,
    };
    let status = match req.status.as_deref() {
        Some(raw) => Some(validate_batch_status(raw)?),
        None => None,
    };
    let search_pattern = match req.search.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            let s = validate_single_line_text(raw, "Từ khóa tìm kiếm", 1, 100)?;
            Some(escape_like_pattern(&s))
        }
        _ => None,
    };
    let limit = req.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) {
        return Err(ApiError::validation("Giới hạn bản ghi từ 1 đến 200."));
    }

    let mut tx = begin_read(&state, &ctx).await?;
    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    if let Some(id) = req.test_id {
        ensure_entity_exists(&mut tx, "test_catalogs", id, "Không tìm thấy xét nghiệm.").await?;
    }

    let rows = sqlx::query(
        "SELECT b.id, b.batch_code, b.source_type, b.eqa_provider, b.eqa_round_code,
                b.eqa_result_date, b.retest_reagent_name, b.retest_reagent_lot,
                b.retest_reagent_expiry, b.aliquot_date, b.expiry_date,
                b.performed_by, u.full_name AS performed_by_name,
                b.equipment_id, e.name AS equipment_name,
                b.test_id, t.code AS test_code, t.name AS test_name,
                b.department, b.centrifuge_rpm,
                b.centrifuge_minutes::double precision AS centrifuge_minutes,
                b.aliquot_volume_ul::double precision AS aliquot_volume_ul,
                b.storage_temp_c::double precision AS storage_temp_c,
                b.process_notes, b.extra_params_json, b.status,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_comparisons c
                 WHERE (c.tenant_id, c.batch_id) = (b.tenant_id, b.id)) AS comparisons_count,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id)) AS total_tubes,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id) AND tb.status = 'AVAILABLE') AS available_tubes,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id) AND tb.status = 'USED') AS used_tubes,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id) AND tb.status = 'DISCARDED') AS discarded_tubes,
                (SELECT COUNT(*)::bigint FROM public.iqc_aliquot_tubes tb
                 WHERE (tb.tenant_id, tb.batch_id) = (b.tenant_id, b.id) AND tb.status = 'EXPIRED') AS expired_tubes,
                b.created_at, b.updated_at
         FROM public.iqc_aliquot_batches b
         LEFT JOIN public.users u ON u.id = b.performed_by
         LEFT JOIN public.equipment e ON (e.tenant_id, e.id) = (b.tenant_id, b.equipment_id)
         LEFT JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (b.tenant_id, b.test_id)
         WHERE b.tenant_id = $1
           AND ($2::text IS NULL OR b.department = $2)
           AND ($3::text IS NULL OR b.source_type = $3)
           AND ($4::text IS NULL OR b.status = $4)
           AND ($5::uuid IS NULL OR b.equipment_id = $5)
           AND ($6::uuid IS NULL OR b.test_id = $6)
           AND ($7::text IS NULL
                OR b.batch_code ILIKE $7
                OR b.eqa_provider ILIKE $7
                OR b.eqa_round_code ILIKE $7)
         ORDER BY b.aliquot_date DESC, b.created_at DESC
         LIMIT $8",
    )
    .bind(tx.tenant_id())
    .bind(department.as_deref())
    .bind(source_type)
    .bind(status)
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(search_pattern.as_deref())
    .bind(limit)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    tx.commit().await?;

    let items = rows.iter().map(map_batch_row).collect();
    Ok(ApiResponse::ok(ListAliquotBatchesResponse { items }))
}

// =============================================================================
// 2) POST /api/v1/iqc/aliquot-batches
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ComparisonInput {
    eqa_sample_code: String,
    #[serde(default = "default_positive")]
    sample_role: String,
    provider_result: String,
    retest_result: String,
    #[serde(default = "default_true")]
    is_concordant: bool,
    #[serde(default)]
    positive_tube_count: i32,
    #[serde(default)]
    negative_tube_count: i32,
    notes: Option<String>,
}

fn default_positive() -> String {
    "POSITIVE".to_owned()
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateAliquotBatchRequest {
    batch_code: Option<String>,
    #[serde(default = "default_source_type")]
    source_type: String,
    eqa_provider: String,
    eqa_round_code: String,
    eqa_result_date: Option<NaiveDate>,
    retest_reagent_name: String,
    retest_reagent_lot: Option<String>,
    retest_reagent_expiry: Option<NaiveDate>,
    aliquot_date: NaiveDate,
    expiry_date: Option<NaiveDate>,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    #[serde(default = "default_department")]
    department: String,
    centrifuge_rpm: Option<i32>,
    centrifuge_minutes: Option<f64>,
    aliquot_volume_ul: Option<f64>,
    storage_temp_c: Option<f64>,
    process_notes: Option<String>,
    #[serde(default = "default_json_object")]
    extra_params_json: Value,
    #[serde(default)]
    comparisons: Vec<ComparisonInput>,
    #[serde(default)]
    auto_generate_tubes: bool,
    storage_location: Option<String>,
}

struct GenerateSpec {
    comparison_id: Option<Uuid>,
    eqa_sample_code: String,
    positive_count: usize,
    negative_count: usize,
    volume_ul: Option<f64>,
    storage_location: Option<String>,
    expiry_date: Option<NaiveDate>,
}

async fn insert_generated_tubes(
    tx: &mut TenantTx<'_>,
    batch_id: Uuid,
    specs: &[GenerateSpec],
) -> Result<Vec<Uuid>, ApiError> {
    let mut total_requested = 0usize;
    for s in specs {
        let pair = s
            .positive_count
            .checked_add(s.negative_count)
            .ok_or_else(|| ApiError::validation("Số lượng ống tách chiết vượt giới hạn hợp lệ."))?;
        total_requested = total_requested
            .checked_add(pair)
            .ok_or_else(|| ApiError::validation("Tổng số ống tách chiết vượt giới hạn hợp lệ."))?;
        if total_requested > MAX_TUBES_PER_GENERATE_REQ {
            return Err(ApiError::validation(
                "Mỗi lần sinh mã tối đa 200 ống tách chiết.",
            ));
        }
    }
    if total_requested == 0 {
        return Err(ApiError::validation(
            "Cần ít nhất 1 ống (chứng dương hoặc chứng âm) để sinh mã.",
        ));
    }

    let tenant_id = tx.tenant_id();
    let mut created_ids = Vec::with_capacity(total_requested);

    for spec in specs {
        for (control_type, prefix, count) in [
            ("POSITIVE", "D", spec.positive_count),
            ("NEGATIVE", "A", spec.negative_count),
        ] {
            if count == 0 {
                continue;
            }
            let count_i32 = i32::try_from(count)
                .map_err(|_| ApiError::validation("Số lượng ống tách chiết không hợp lệ."))?;
            let max_seq: i32 = sqlx::query_scalar(
                "SELECT COALESCE(MAX(seq_no), 0)
                 FROM public.iqc_aliquot_tubes
                 WHERE tenant_id = $1 AND eqa_sample_code = $2 AND control_type = $3",
            )
            .bind(tenant_id)
            .bind(&spec.eqa_sample_code)
            .bind(control_type)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;

            let end_seq = max_seq.checked_add(count_i32).ok_or_else(|| {
                ApiError::validation("Số thứ tự ống vượt giới hạn tối đa (10.000) cho mã mẫu này.")
            })?;
            if end_seq > 10_000 {
                return Err(ApiError::validation(
                    "Số thứ tự ống vượt giới hạn tối đa (10.000) cho mã mẫu này.",
                ));
            }

            for step in 1..=count_i32 {
                let seq_no = max_seq + step;
                let tube_code = format!("{}/{}{}", spec.eqa_sample_code, prefix, seq_no);
                let tube_id = Uuid::new_v4();
                sqlx::query(
                    "INSERT INTO public.iqc_aliquot_tubes (
                       id, tenant_id, batch_id, comparison_id, eqa_sample_code,
                       control_type, seq_no, tube_code, volume_ul, storage_location,
                       expiry_date, status
                     ) VALUES (
                       $1, $2, $3, $4, $5,
                       $6, $7, $8, ROUND($9::double precision::numeric, 2), $10,
                       $11, 'AVAILABLE'
                     )",
                )
                .bind(tube_id)
                .bind(tenant_id)
                .bind(batch_id)
                .bind(spec.comparison_id)
                .bind(&spec.eqa_sample_code)
                .bind(control_type)
                .bind(seq_no)
                .bind(&tube_code)
                .bind(spec.volume_ul)
                .bind(spec.storage_location.as_deref())
                .bind(spec.expiry_date)
                .execute(tx.tx_mut().as_mut())
                .await
                .map_err(database_error)?;
                created_ids.push(tube_id);
            }
        }
    }

    Ok(created_ids)
}

pub(super) async fn create_aliquot_batch(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<CreateAliquotBatchRequest>,
) -> Result<(StatusCode, ApiResponse<AliquotBatchDetailResponse>), ApiError> {
    require_write(&ctx)?;
    let source_type = validate_source_type(&req.source_type)?;
    let eqa_provider = validate_clean_text(&req.eqa_provider, "Đơn vị ngoại kiểm", 1, 200)?;
    let eqa_round_code =
        validate_single_line_text(&req.eqa_round_code, "Mã đợt ngoại kiểm", 1, 64)?;
    let retest_reagent_name =
        validate_clean_text(&req.retest_reagent_name, "Sinh phẩm thử lại", 1, 200)?;
    let retest_reagent_lot = match req.retest_reagent_lot.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_single_line_text(
            raw,
            "Số lô sinh phẩm thử lại",
            1,
            64,
        )?),
        _ => None,
    };
    let department = validate_single_line_text(&req.department, "Khoa/phòng", 1, 64)?;
    let process_notes = match req.process_notes.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_clean_text(
            raw,
            "Ghi chú quy trình tách chiết",
            1,
            1000,
        )?),
        _ => None,
    };
    let storage_location = match req.storage_location.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Vị trí bảo quản", 1, 200)?)
        }
        _ => None,
    };

    validate_clinical_date(req.aliquot_date)?;
    if let Some(d) = req.eqa_result_date {
        validate_clinical_date(d)?;
    }
    if let Some(d) = req.retest_reagent_expiry {
        validate_clinical_date(d)?;
    }
    if let Some(d) = req.expiry_date {
        validate_clinical_date(d)?;
        if d < req.aliquot_date {
            return Err(ApiError::validation(
                "Hạn sử dụng mẫu tách chiết phải lớn hơn hoặc bằng ngày tách chiết.",
            ));
        }
    }
    validate_process_params(
        req.centrifuge_rpm,
        req.centrifuge_minutes,
        req.aliquot_volume_ul,
        req.storage_temp_c,
        &req.extra_params_json,
    )?;

    if req.comparisons.len() > MAX_COMPARISONS_PER_BATCH {
        return Err(ApiError::validation(
            "Mỗi đợt tách chiết tối đa 50 mẫu đối chiếu.",
        ));
    }

    let mut validated_comps = Vec::with_capacity(req.comparisons.len());
    let mut seen_codes = HashSet::new();
    for c in &req.comparisons {
        let sample_code = validate_sample_code(&c.eqa_sample_code)?;
        if !seen_codes.insert(sample_code.clone()) {
            return Err(ApiError::validation(
                "Danh sách đối chiếu chứa mã mẫu ngoại kiểm bị trùng.",
            ));
        }
        let role = validate_sample_role(&c.sample_role)?;
        let provider_result =
            validate_clean_text(&c.provider_result, "Kết quả ngoại kiểm", 1, 200)?;
        let retest_result = validate_clean_text(&c.retest_result, "Kết quả thử lại", 1, 200)?;
        if !(0..=500).contains(&c.positive_tube_count)
            || !(0..=500).contains(&c.negative_tube_count)
        {
            return Err(ApiError::validation(
                "Số lượng ống dự kiến phải từ 0 đến 500.",
            ));
        }
        let c_notes = match c.notes.as_deref() {
            Some(raw) if !raw.trim().is_empty() => {
                Some(validate_clean_text(raw, "Ghi chú mẫu đối chiếu", 1, 500)?)
            }
            _ => None,
        };
        validated_comps.push((
            sample_code,
            role,
            provider_result,
            retest_result,
            c.is_concordant,
            c.positive_tube_count,
            c.negative_tube_count,
            c_notes,
        ));
    }

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    if let Some(id) = req.test_id {
        ensure_entity_exists(&mut tx, "test_catalogs", id, "Không tìm thấy xét nghiệm.").await?;
    }

    let batch_code = match req.batch_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            validate_single_line_text(raw, "Mã đợt tách chiết", 1, 64)?
        }
        _ => next_aliquot_batch_code(&mut tx, req.aliquot_date).await?,
    };

    let batch_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO public.iqc_aliquot_batches (
           id, tenant_id, batch_code, source_type, eqa_provider, eqa_round_code,
           eqa_result_date, retest_reagent_name, retest_reagent_lot, retest_reagent_expiry,
           aliquot_date, expiry_date, performed_by, equipment_id, test_id, department,
           centrifuge_rpm, centrifuge_minutes, aliquot_volume_ul, storage_temp_c,
           process_notes, extra_params_json, status
         ) VALUES (
           $1, $2, $3, $4, $5, $6,
           $7, $8, $9, $10,
           $11, $12, $13, $14, $15, $16,
           $17, ROUND($18::double precision::numeric, 2),
           ROUND($19::double precision::numeric, 2),
           ROUND($20::double precision::numeric, 2),
           $21, $22, 'ACTIVE'
         )",
    )
    .bind(batch_id)
    .bind(tenant_id)
    .bind(&batch_code)
    .bind(source_type)
    .bind(&eqa_provider)
    .bind(&eqa_round_code)
    .bind(req.eqa_result_date)
    .bind(&retest_reagent_name)
    .bind(retest_reagent_lot.as_deref())
    .bind(req.retest_reagent_expiry)
    .bind(req.aliquot_date)
    .bind(req.expiry_date)
    .bind(ctx.user_id)
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(&department)
    .bind(req.centrifuge_rpm)
    .bind(req.centrifuge_minutes)
    .bind(req.aliquot_volume_ul)
    .bind(req.storage_temp_c)
    .bind(process_notes.as_deref())
    .bind(&req.extra_params_json)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let mut auto_specs = Vec::new();
    for (code, role, prov, retest, conc, pos_cnt, neg_cnt, notes) in validated_comps {
        let comp_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO public.iqc_aliquot_comparisons (
               id, tenant_id, batch_id, eqa_sample_code, sample_role,
               provider_result, retest_result, is_concordant,
               positive_tube_count, negative_tube_count, notes
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)",
        )
        .bind(comp_id)
        .bind(tenant_id)
        .bind(batch_id)
        .bind(&code)
        .bind(role)
        .bind(&prov)
        .bind(&retest)
        .bind(conc)
        .bind(pos_cnt)
        .bind(neg_cnt)
        .bind(notes.as_deref())
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        if req.auto_generate_tubes && (pos_cnt > 0 || neg_cnt > 0) {
            auto_specs.push(GenerateSpec {
                comparison_id: Some(comp_id),
                eqa_sample_code: code,
                positive_count: pos_cnt as usize,
                negative_count: neg_cnt as usize,
                volume_ul: req.aliquot_volume_ul,
                storage_location: storage_location.clone(),
                expiry_date: req.expiry_date,
            });
        }
    }

    let generated_tubes = if !auto_specs.is_empty() {
        insert_generated_tubes(&mut tx, batch_id, &auto_specs)
            .await?
            .len()
    } else {
        0
    };

    let detail = load_aliquot_batch_detail(&mut tx, batch_id)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_ALIQUOT_BATCH_CREATE",
        false,
        None,
        None,
        json!({
            "batch_id": batch_id,
            "batch_code": batch_code,
            "eqa_provider": eqa_provider,
            "eqa_round_code": eqa_round_code,
            "comparisons_count": detail.comparisons.len(),
            "auto_generated_tubes": generated_tubes,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, ApiResponse::ok(detail)))
}

// =============================================================================
// 3) GET /api/v1/iqc/aliquot-batches/{id}
// =============================================================================

pub(super) async fn get_aliquot_batch(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<AliquotBatchDetailResponse>, ApiError> {
    let mut tx = begin_read(&state, &ctx).await?;
    let detail = load_aliquot_batch_detail(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy đợt tách chiết mẫu nội kiểm."))?;
    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}

// =============================================================================
// 4) PATCH /api/v1/iqc/aliquot-batches/{id}
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateAliquotBatchRequest {
    eqa_result_date: Option<NaiveDate>,
    retest_reagent_name: Option<String>,
    retest_reagent_lot: Option<String>,
    retest_reagent_expiry: Option<NaiveDate>,
    expiry_date: Option<NaiveDate>,
    centrifuge_rpm: Option<i32>,
    centrifuge_minutes: Option<f64>,
    aliquot_volume_ul: Option<f64>,
    storage_temp_c: Option<f64>,
    process_notes: Option<String>,
    extra_params_json: Option<Value>,
    status: Option<String>,
    comparisons: Option<Vec<ComparisonInput>>,
}

pub(super) async fn update_aliquot_batch(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<UpdateAliquotBatchRequest>,
) -> Result<ApiResponse<AliquotBatchDetailResponse>, ApiError> {
    require_write(&ctx)?;
    let status = match req.status.as_deref() {
        Some(raw) => Some(validate_batch_status(raw)?),
        None => None,
    };
    let retest_reagent_name = match req.retest_reagent_name.as_deref() {
        Some(raw) => Some(validate_clean_text(raw, "Sinh phẩm thử lại", 1, 200)?),
        None => None,
    };
    let retest_reagent_lot = match req.retest_reagent_lot.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_single_line_text(raw, "Số lô sinh phẩm", 1, 64)?)
        }
        _ => None,
    };
    let process_notes = match req.process_notes.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Ghi chú quy trình", 1, 1000)?)
        }
        _ => None,
    };
    if let Some(d) = req.eqa_result_date {
        validate_clinical_date(d)?;
    }
    if let Some(d) = req.retest_reagent_expiry {
        validate_clinical_date(d)?;
    }
    if let Some(d) = req.expiry_date {
        validate_clinical_date(d)?;
    }
    let extra_for_check = req
        .extra_params_json
        .clone()
        .unwrap_or_else(default_json_object);
    validate_process_params(
        req.centrifuge_rpm,
        req.centrifuge_minutes,
        req.aliquot_volume_ul,
        req.storage_temp_c,
        &extra_for_check,
    )?;

    // Xác thực trước danh sách đối chiếu trước khi mở transaction & giữ khóa tenant.
    let validated_comps = if let Some(ref comps) = req.comparisons {
        if comps.len() > MAX_COMPARISONS_PER_BATCH {
            return Err(ApiError::validation("Tối đa 50 mẫu đối chiếu mỗi đợt."));
        }
        let mut seen = HashSet::new();
        let mut parsed = Vec::with_capacity(comps.len());
        for c in comps {
            let code = validate_sample_code(&c.eqa_sample_code)?;
            if !seen.insert(code.clone()) {
                return Err(ApiError::validation(
                    "Mã mẫu ngoại kiểm bị trùng trong yêu cầu.",
                ));
            }
            let role = validate_sample_role(&c.sample_role)?;
            let prov = validate_clean_text(&c.provider_result, "Kết quả ngoại kiểm", 1, 200)?;
            let retest = validate_clean_text(&c.retest_result, "Kết quả thử lại", 1, 200)?;
            if !(0..=500).contains(&c.positive_tube_count)
                || !(0..=500).contains(&c.negative_tube_count)
            {
                return Err(ApiError::validation(
                    "Số lượng ống dự kiến phải từ 0 đến 500.",
                ));
            }
            let notes = match c.notes.as_deref() {
                Some(raw) if !raw.trim().is_empty() => {
                    Some(validate_clean_text(raw, "Ghi chú mẫu đối chiếu", 1, 500)?)
                }
                _ => None,
            };
            parsed.push((
                code,
                role,
                prov,
                retest,
                c.is_concordant,
                c.positive_tube_count,
                c.negative_tube_count,
                notes,
            ));
        }
        Some(parsed)
    } else {
        None
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    type BatchBeforeRow = (
        NaiveDate,
        String,
        String,
        Option<String>,
        Option<NaiveDate>,
        Option<i32>,
        Option<String>,
    );
    let cur: Option<BatchBeforeRow> = sqlx::query_as(
        "SELECT aliquot_date, status, retest_reagent_name, retest_reagent_lot,
                expiry_date, centrifuge_rpm, process_notes
         FROM public.iqc_aliquot_batches
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let (aliquot_date, old_status, old_reagent, old_lot, old_expiry, old_rpm, old_notes) =
        cur.ok_or_else(|| ApiError::not_found("Không tìm thấy đợt tách chiết mẫu nội kiểm."))?;

    if let Some(exp) = req.expiry_date
        && exp < aliquot_date
    {
        return Err(ApiError::validation(
            "Hạn sử dụng phải lớn hơn hoặc bằng ngày tách chiết.",
        ));
    }

    sqlx::query(
        "UPDATE public.iqc_aliquot_batches
         SET eqa_result_date = COALESCE($3, eqa_result_date),
             retest_reagent_name = COALESCE($4, retest_reagent_name),
             retest_reagent_lot = COALESCE($5, retest_reagent_lot),
             retest_reagent_expiry = COALESCE($6, retest_reagent_expiry),
             expiry_date = COALESCE($7, expiry_date),
             centrifuge_rpm = COALESCE($8, centrifuge_rpm),
             centrifuge_minutes = COALESCE(ROUND($9::double precision::numeric, 2), centrifuge_minutes),
             aliquot_volume_ul = COALESCE(ROUND($10::double precision::numeric, 2), aliquot_volume_ul),
             storage_temp_c = COALESCE(ROUND($11::double precision::numeric, 2), storage_temp_c),
             process_notes = COALESCE($12, process_notes),
             extra_params_json = COALESCE($13, extra_params_json),
             status = COALESCE($14, status),
             updated_at = now()
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(req.eqa_result_date)
    .bind(retest_reagent_name.as_deref())
    .bind(retest_reagent_lot.as_deref())
    .bind(req.retest_reagent_expiry)
    .bind(req.expiry_date)
    .bind(req.centrifuge_rpm)
    .bind(req.centrifuge_minutes)
    .bind(req.aliquot_volume_ul)
    .bind(req.storage_temp_c)
    .bind(process_notes.as_deref())
    .bind(&req.extra_params_json)
    .bind(status)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    if let Some(comps) = validated_comps {
        for (code, role, prov, retest, conc, pos_cnt, neg_cnt, notes) in comps {
            sqlx::query(
                "INSERT INTO public.iqc_aliquot_comparisons (
                   id, tenant_id, batch_id, eqa_sample_code, sample_role,
                   provider_result, retest_result, is_concordant,
                   positive_tube_count, negative_tube_count, notes
                 ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11)
                 ON CONFLICT (tenant_id, batch_id, eqa_sample_code) DO UPDATE SET
                   sample_role = EXCLUDED.sample_role,
                   provider_result = EXCLUDED.provider_result,
                   retest_result = EXCLUDED.retest_result,
                   is_concordant = EXCLUDED.is_concordant,
                   positive_tube_count = EXCLUDED.positive_tube_count,
                   negative_tube_count = EXCLUDED.negative_tube_count,
                   notes = EXCLUDED.notes,
                   updated_at = now()",
            )
            .bind(Uuid::new_v4())
            .bind(tenant_id)
            .bind(id)
            .bind(&code)
            .bind(role)
            .bind(&prov)
            .bind(&retest)
            .bind(conc)
            .bind(pos_cnt)
            .bind(neg_cnt)
            .bind(notes.as_deref())
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
        }
        let total_comps: i64 = sqlx::query_scalar(
            "SELECT COUNT(*)::bigint FROM public.iqc_aliquot_comparisons
             WHERE tenant_id = $1 AND batch_id = $2",
        )
        .bind(tenant_id)
        .bind(id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        if total_comps > MAX_COMPARISONS_PER_BATCH as i64 {
            return Err(ApiError::validation(
                "Tổng số mẫu đối chiếu của đợt tách chiết không được vượt quá 50.",
            ));
        }
    }

    let detail = load_aliquot_batch_detail(&mut tx, id)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_ALIQUOT_BATCH_UPDATE",
        false,
        None,
        Some(json!({
            "batch_id": id,
            "status": old_status,
            "retest_reagent_name": old_reagent,
            "retest_reagent_lot": old_lot,
            "expiry_date": old_expiry,
            "centrifuge_rpm": old_rpm,
            "process_notes": old_notes,
        })),
        json!({
            "batch_id": id,
            "status": detail.batch.status,
            "retest_reagent_name": detail.batch.retest_reagent_name,
            "retest_reagent_lot": detail.batch.retest_reagent_lot,
            "expiry_date": detail.batch.expiry_date,
            "centrifuge_rpm": detail.batch.centrifuge_rpm,
            "process_notes": detail.batch.process_notes,
            "comparisons_count": detail.comparisons.len(),
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(detail))
}

// =============================================================================
// 5) POST /api/v1/iqc/aliquot-batches/{id}/generate-tubes
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GenerateTubeSpecInput {
    comparison_id: Option<Uuid>,
    eqa_sample_code: Option<String>,
    #[serde(default)]
    positive_count: u16,
    #[serde(default)]
    negative_count: u16,
    volume_ul: Option<f64>,
    storage_location: Option<String>,
    expiry_date: Option<NaiveDate>,
}

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct GenerateTubesRequest {
    #[serde(default)]
    items: Vec<GenerateTubeSpecInput>,
}

#[derive(Serialize)]
pub(super) struct GenerateTubesResponse {
    batch_id: Uuid,
    generated_count: usize,
    tubes: Vec<AliquotTubeDto>,
}

pub(super) async fn generate_aliquot_tubes(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(batch_id): Path<Uuid>,
    headers: HeaderMap,
    payload: Option<axum::Json<GenerateTubesRequest>>,
) -> Result<(StatusCode, ApiResponse<GenerateTubesResponse>), ApiError> {
    require_write(&ctx)?;
    let req = payload.map(|p| p.0).unwrap_or_default();

    // Xác thực toàn bộ req.items trước khi mở transaction & giữ khóa tenant (chống lock DoS / overflow).
    if req.items.len() > MAX_COMPARISONS_PER_BATCH {
        return Err(ApiError::validation(
            "Mỗi lần sinh mã tối đa 50 dòng mẫu đối chiếu.",
        ));
    }
    struct PreValidatedItem {
        comparison_id: Option<Uuid>,
        eqa_sample_code: Option<String>,
        positive_count: usize,
        negative_count: usize,
        volume_ul: Option<f64>,
        storage_location: Option<String>,
        expiry_date: Option<NaiveDate>,
    }
    let mut pre_items = Vec::with_capacity(req.items.len());
    let mut pre_total = 0usize;
    for item in &req.items {
        let pos = usize::from(item.positive_count);
        let neg = usize::from(item.negative_count);
        let pair = pos.saturating_add(neg);
        if pair == 0 {
            return Err(ApiError::validation(
                "Mỗi mục sinh ống cần ít nhất 1 ống chứng dương hoặc chứng âm.",
            ));
        }
        pre_total = pre_total
            .checked_add(pair)
            .ok_or_else(|| ApiError::validation("Tổng số ống yêu cầu vượt giới hạn."))?;
        if pre_total > MAX_TUBES_PER_GENERATE_REQ {
            return Err(ApiError::validation(
                "Mỗi lần sinh mã tối đa 200 ống tách chiết.",
            ));
        }
        if let Some(v) = item.volume_ul
            && (!v.is_finite() || v < 0.01 || v > 1_000_000.0)
        {
            return Err(ApiError::validation(
                "Thể tích ống phải trong [0.01, 1.000.000] µL.",
            ));
        }
        if let Some(d) = item.expiry_date {
            validate_clinical_date(d)?;
        }
        let storage_location = match item.storage_location.as_deref() {
            Some(raw) if !raw.trim().is_empty() => {
                Some(validate_clean_text(raw, "Vị trí bảo quản", 1, 200)?)
            }
            _ => None,
        };
        let eqa_sample_code = match item.eqa_sample_code.as_deref() {
            Some(raw) => Some(validate_sample_code(raw)?),
            None => None,
        };
        if item.comparison_id.is_none() && eqa_sample_code.is_none() {
            return Err(ApiError::validation(
                "Mỗi mục sinh ống cần truyền comparison_id hoặc eqa_sample_code.",
            ));
        }
        pre_items.push(PreValidatedItem {
            comparison_id: item.comparison_id,
            eqa_sample_code,
            positive_count: pos,
            negative_count: neg,
            volume_ul: item.volume_ul,
            storage_location,
            expiry_date: item.expiry_date,
        });
    }

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    let batch_row: Option<(Option<f64>, Option<NaiveDate>, String)> = sqlx::query_as(
        "SELECT aliquot_volume_ul::double precision, expiry_date, status
         FROM public.iqc_aliquot_batches
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(batch_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let (default_vol, default_expiry, status) = batch_row
        .ok_or_else(|| ApiError::not_found("Không tìm thấy đợt tách chiết mẫu nội kiểm."))?;
    if status == "ARCHIVED" {
        return Err(ApiError::conflict(
            "Đợt tách chiết đã lưu trữ (ARCHIVED), không thể sinh thêm ống.",
        ));
    }

    let mut specs = Vec::new();
    if pre_items.is_empty() {
        // Tự lấy từ bảng đối chiếu của đợt.
        let comps: Vec<(Uuid, String, i32, i32)> = sqlx::query_as(
            "SELECT id, eqa_sample_code, positive_tube_count, negative_tube_count
             FROM public.iqc_aliquot_comparisons
             WHERE tenant_id = $1 AND batch_id = $2
             ORDER BY created_at ASC, eqa_sample_code ASC",
        )
        .bind(tenant_id)
        .bind(batch_id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        for (cid, code, pos, neg) in comps {
            if pos > 0 || neg > 0 {
                specs.push(GenerateSpec {
                    comparison_id: Some(cid),
                    eqa_sample_code: code,
                    positive_count: pos as usize,
                    negative_count: neg as usize,
                    volume_ul: default_vol,
                    storage_location: None,
                    expiry_date: default_expiry,
                });
            }
        }
    } else {
        for item in pre_items {
            let (comp_id, sample_code) = if let Some(cid) = item.comparison_id {
                let code: String = sqlx::query_scalar(
                    "SELECT eqa_sample_code FROM public.iqc_aliquot_comparisons
                     WHERE tenant_id = $1 AND id = $2 AND batch_id = $3",
                )
                .bind(tenant_id)
                .bind(cid)
                .bind(batch_id)
                .fetch_optional(tx.tx_mut().as_mut())
                .await
                .map_err(database_error)?
                .ok_or_else(|| {
                    ApiError::not_found("Không tìm thấy dòng đối chiếu ngoại kiểm trong đợt này.")
                })?;
                (Some(cid), code)
            } else {
                let code = item.eqa_sample_code.expect("validated above");
                let cid: Option<Uuid> = sqlx::query_scalar(
                    "SELECT id FROM public.iqc_aliquot_comparisons
                     WHERE tenant_id = $1 AND batch_id = $2 AND eqa_sample_code = $3",
                )
                .bind(tenant_id)
                .bind(batch_id)
                .bind(&code)
                .fetch_optional(tx.tx_mut().as_mut())
                .await
                .map_err(database_error)?;
                (cid, code)
            };

            specs.push(GenerateSpec {
                comparison_id: comp_id,
                eqa_sample_code: sample_code,
                positive_count: item.positive_count,
                negative_count: item.negative_count,
                volume_ul: item.volume_ul.or(default_vol),
                storage_location: item.storage_location,
                expiry_date: item.expiry_date.or(default_expiry),
            });
        }
    }

    let created_ids = insert_generated_tubes(&mut tx, batch_id, &specs).await?;

    let rows = sqlx::query(
        "SELECT tb.id, tb.batch_id, b.batch_code, tb.comparison_id, tb.eqa_sample_code,
                tb.control_type, tb.seq_no, tb.tube_code,
                tb.volume_ul::double precision AS volume_ul,
                tb.storage_location, tb.expiry_date, tb.status,
                tb.used_at, tb.used_by, u.full_name AS used_by_name,
                tb.used_in_qual_record_id, q.record_code AS used_in_record_code,
                tb.status_note, tb.created_at, tb.updated_at
         FROM public.iqc_aliquot_tubes tb
         JOIN public.iqc_aliquot_batches b ON (b.tenant_id, b.id) = (tb.tenant_id, tb.batch_id)
         LEFT JOIN public.users u ON u.id = tb.used_by
         LEFT JOIN public.iqc_qualitative_records q
           ON (q.tenant_id, q.id) = (tb.tenant_id, tb.used_in_qual_record_id)
         WHERE tb.tenant_id = $1 AND tb.id = ANY($2)
         ORDER BY tb.eqa_sample_code ASC, tb.control_type ASC, tb.seq_no ASC",
    )
    .bind(tenant_id)
    .bind(&created_ids)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let tubes: Vec<AliquotTubeDto> = rows.iter().map(map_tube_row).collect();
    let tube_codes: Vec<&str> = tubes.iter().map(|t| t.tube_code.as_str()).collect();

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_ALIQUOT_GENERATE_TUBES",
        false,
        None,
        None,
        json!({
            "batch_id": batch_id,
            "generated_count": tubes.len(),
            "tube_codes": tube_codes,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(GenerateTubesResponse {
            batch_id,
            generated_count: tubes.len(),
            tubes,
        }),
    ))
}

// =============================================================================
// 6) GET /api/v1/iqc/aliquot-tubes
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ListAliquotTubesQuery {
    batch_id: Option<Uuid>,
    status: Option<String>,
    control_type: Option<String>,
    eqa_sample_code: Option<String>,
    search: Option<String>,
    only_usable: Option<bool>,
    limit: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct ListAliquotTubesResponse {
    total: usize,
    items: Vec<AliquotTubeDto>,
}

pub(super) async fn list_aliquot_tubes(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<ListAliquotTubesQuery>,
) -> Result<ApiResponse<ListAliquotTubesResponse>, ApiError> {
    if let Some(ref st) = req.status
        && !matches!(st.as_str(), "AVAILABLE" | "USED" | "DISCARDED" | "EXPIRED")
    {
        return Err(ApiError::validation(
            "Trạng thái ống phải là AVAILABLE, USED, DISCARDED hoặc EXPIRED.",
        ));
    }
    if let Some(ref ct) = req.control_type
        && !matches!(ct.as_str(), "POSITIVE" | "NEGATIVE")
    {
        return Err(ApiError::validation(
            "Loại chứng ống phải là POSITIVE hoặc NEGATIVE.",
        ));
    }
    let sample_code = match req.eqa_sample_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_sample_code(raw)?),
        _ => None,
    };
    let search_pattern = match req.search.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            let s = validate_single_line_text(raw, "Từ khóa tìm kiếm", 1, 100)?;
            Some(escape_like_pattern(&s))
        }
        _ => None,
    };
    let limit = req.limit.unwrap_or(100);
    if !(1..=500).contains(&limit) {
        return Err(ApiError::validation("Giới hạn danh sách ống từ 1 đến 500."));
    }
    let only_usable = req.only_usable.unwrap_or(false);
    let today = vietnam_today();

    let mut tx = begin_read(&state, &ctx).await?;
    if let Some(bid) = req.batch_id {
        ensure_entity_exists(
            &mut tx,
            "iqc_aliquot_batches",
            bid,
            "Không tìm thấy đợt tách chiết mẫu nội kiểm.",
        )
        .await?;
    }

    let rows = sqlx::query(
        "SELECT tb.id, tb.batch_id, b.batch_code, tb.comparison_id, tb.eqa_sample_code,
                tb.control_type, tb.seq_no, tb.tube_code,
                tb.volume_ul::double precision AS volume_ul,
                tb.storage_location, tb.expiry_date, tb.status,
                tb.used_at, tb.used_by, u.full_name AS used_by_name,
                tb.used_in_qual_record_id, q.record_code AS used_in_record_code,
                tb.status_note, tb.created_at, tb.updated_at
         FROM public.iqc_aliquot_tubes tb
         JOIN public.iqc_aliquot_batches b ON (b.tenant_id, b.id) = (tb.tenant_id, tb.batch_id)
         LEFT JOIN public.users u ON u.id = tb.used_by
         LEFT JOIN public.iqc_qualitative_records q
           ON (q.tenant_id, q.id) = (tb.tenant_id, tb.used_in_qual_record_id)
         WHERE tb.tenant_id = $1
           AND ($2::uuid IS NULL OR tb.batch_id = $2)
           AND ($3::text IS NULL OR tb.status = $3)
           AND ($4::text IS NULL OR tb.control_type = $4)
           AND ($5::text IS NULL OR tb.eqa_sample_code = $5)
           AND ($6::text IS NULL
                OR tb.tube_code ILIKE $6
                OR tb.eqa_sample_code ILIKE $6
                OR COALESCE(tb.storage_location, '') ILIKE $6)
           AND (NOT $7::bool OR (tb.status = 'AVAILABLE' AND (tb.expiry_date IS NULL OR tb.expiry_date >= $8)))
         ORDER BY (tb.status = 'AVAILABLE') DESC, tb.expiry_date ASC NULLS LAST,
                  tb.eqa_sample_code ASC, tb.control_type ASC, tb.seq_no ASC
         LIMIT $9",
    )
    .bind(tx.tenant_id())
    .bind(req.batch_id)
    .bind(req.status.as_deref())
    .bind(req.control_type.as_deref())
    .bind(sample_code.as_deref())
    .bind(search_pattern.as_deref())
    .bind(only_usable)
    .bind(today)
    .bind(limit)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    tx.commit().await?;

    let items: Vec<AliquotTubeDto> = rows.iter().map(map_tube_row).collect();
    Ok(ApiResponse::ok(ListAliquotTubesResponse {
        total: items.len(),
        items,
    }))
}

// =============================================================================
// 7) PATCH /api/v1/iqc/aliquot-tubes/{id}/status
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateTubeStatusRequest {
    status: String,
    status_note: Option<String>,
    storage_location: Option<String>,
}

pub(super) async fn update_aliquot_tube_status(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<UpdateTubeStatusRequest>,
) -> Result<ApiResponse<AliquotTubeDto>, ApiError> {
    require_write(&ctx)?;
    let next_status = match req.status.trim() {
        "USED" => "USED",
        "DISCARDED" => "DISCARDED",
        "EXPIRED" => "EXPIRED",
        "AVAILABLE" => "AVAILABLE",
        _ => {
            return Err(ApiError::validation(
                "Trạng thái ống phải là AVAILABLE, USED, DISCARDED hoặc EXPIRED.",
            ));
        }
    };
    let status_note = match req.status_note.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Ghi chú trạng thái ống", 1, 500)?)
        }
        _ => None,
    };
    let storage_location = match req.storage_location.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Vị trí bảo quản", 1, 200)?)
        }
        _ => None,
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    let cur: Option<(String, String, Option<NaiveDate>)> = sqlx::query_as(
        "SELECT tube_code, status, expiry_date FROM public.iqc_aliquot_tubes
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let (tube_code, old_status, expiry_date) =
        cur.ok_or_else(|| ApiError::not_found("Không tìm thấy ống mẫu tách chiết."))?;

    if old_status == "USED" && next_status != "USED" {
        return Err(ApiError::conflict(
            "Ống mẫu tách chiết đã sử dụng (USED), không thể hoàn hoặc đổi trạng thái.",
        ));
    }
    if matches!(old_status.as_str(), "DISCARDED" | "EXPIRED")
        && matches!(next_status, "AVAILABLE" | "USED")
    {
        return Err(ApiError::conflict(
            "Ống mẫu đã hủy hoặc hết hạn, không thể khôi phục về AVAILABLE hoặc USED.",
        ));
    }
    if next_status == "USED"
        && let Some(exp) = expiry_date
        && exp < vietnam_today()
    {
        return Err(ApiError::conflict(
            "Ống mẫu tách chiết đã hết hạn sử dụng, không thể đánh dấu USED.",
        ));
    }

    let now = Utc::now();
    let becoming_used = old_status != "USED" && next_status == "USED";
    sqlx::query(
        "UPDATE public.iqc_aliquot_tubes
         SET status = $3,
             used_at = CASE WHEN $4 THEN $5 ELSE used_at END,
             used_by = CASE WHEN $4 THEN $6 ELSE used_by END,
             status_note = COALESCE($7, status_note),
             storage_location = COALESCE($8, storage_location),
             updated_at = $5
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(next_status)
    .bind(becoming_used)
    .bind(now)
    .bind(ctx.user_id)
    .bind(status_note.as_deref())
    .bind(storage_location.as_deref())
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let row = sqlx::query(
        "SELECT tb.id, tb.batch_id, b.batch_code, tb.comparison_id, tb.eqa_sample_code,
                tb.control_type, tb.seq_no, tb.tube_code,
                tb.volume_ul::double precision AS volume_ul,
                tb.storage_location, tb.expiry_date, tb.status,
                tb.used_at, tb.used_by, u.full_name AS used_by_name,
                tb.used_in_qual_record_id, q.record_code AS used_in_record_code,
                tb.status_note, tb.created_at, tb.updated_at
         FROM public.iqc_aliquot_tubes tb
         JOIN public.iqc_aliquot_batches b ON (b.tenant_id, b.id) = (tb.tenant_id, tb.batch_id)
         LEFT JOIN public.users u ON u.id = tb.used_by
         LEFT JOIN public.iqc_qualitative_records q
           ON (q.tenant_id, q.id) = (tb.tenant_id, tb.used_in_qual_record_id)
         WHERE tb.tenant_id = $1 AND tb.id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let dto = map_tube_row(&row);

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_ALIQUOT_TUBE_STATUS",
        false,
        status_note,
        Some(json!({ "tube_id": id, "tube_code": tube_code, "status": old_status })),
        json!({ "tube_id": id, "tube_code": dto.tube_code, "status": dto.status }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(dto))
}

// =============================================================================
// Nhóm 2: Phiếu đánh giá IQC Định tính (Vạch C/T & tổng quát — Zero-PII)
// =============================================================================

#[derive(Serialize)]
pub(super) struct QualReadingDto {
    id: Uuid,
    line_order: i16,
    control_type: String,
    control_code: Option<String>,
    control_line_c: String,
    test_line_t: String,
    observed_result: String,
    expected_result: Option<String>,
    is_pass: bool,
    notes: Option<String>,
}

#[derive(Serialize)]
pub(super) struct QualRecordSummaryDto {
    id: Uuid,
    record_code: String,
    performed_date: NaiveDate,
    performed_at: DateTime<Utc>,
    department: String,
    equipment_id: Option<Uuid>,
    equipment_name: Option<String>,
    test_id: Option<Uuid>,
    test_code: Option<String>,
    test_name: Option<String>,
    qc_lot_id: Option<Uuid>,
    lot_number: Option<String>,
    reagent_name: String,
    reagent_lot: String,
    reagent_expiry_date: NaiveDate,
    control_source: String,
    negative_control_code: Option<String>,
    negative_aliquot_tube_id: Option<Uuid>,
    positive_control_code: Option<String>,
    positive_aliquot_tube_id: Option<Uuid>,
    conclusion: String,
    approval_status: String,
    performed_by: Uuid,
    performed_by_name: Option<String>,
    reviewed_by: Option<Uuid>,
    reviewed_by_name: Option<String>,
    reviewed_at: Option<DateTime<Utc>>,
    review_note: Option<String>,
    notes: Option<String>,
    capa_ticket_id: Option<Uuid>,
    capa_ticket_code: Option<String>,
    readings_count: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct QualRecordDetailResponse {
    record: QualRecordSummaryDto,
    readings: Vec<QualReadingDto>,
}

fn map_qual_record_row(r: &sqlx::postgres::PgRow) -> QualRecordSummaryDto {
    QualRecordSummaryDto {
        id: r.get("id"),
        record_code: r.get("record_code"),
        performed_date: r.get("performed_date"),
        performed_at: r.get("performed_at"),
        department: r.get("department"),
        equipment_id: r.get("equipment_id"),
        equipment_name: r.get("equipment_name"),
        test_id: r.get("test_id"),
        test_code: r.get("test_code"),
        test_name: r.get("test_name"),
        qc_lot_id: r.get("qc_lot_id"),
        lot_number: r.get("lot_number"),
        reagent_name: r.get("reagent_name"),
        reagent_lot: r.get("reagent_lot"),
        reagent_expiry_date: r.get("reagent_expiry_date"),
        control_source: r.get("control_source"),
        negative_control_code: r.get("negative_control_code"),
        negative_aliquot_tube_id: r.get("negative_aliquot_tube_id"),
        positive_control_code: r.get("positive_control_code"),
        positive_aliquot_tube_id: r.get("positive_aliquot_tube_id"),
        conclusion: r.get("conclusion"),
        approval_status: r.get("approval_status"),
        performed_by: r.get("performed_by"),
        performed_by_name: r.get("performed_by_name"),
        reviewed_by: r.get("reviewed_by"),
        reviewed_by_name: r.get("reviewed_by_name"),
        reviewed_at: r.get("reviewed_at"),
        review_note: r.get("review_note"),
        notes: r.get("notes"),
        capa_ticket_id: r.get("capa_ticket_id"),
        capa_ticket_code: r.get("capa_ticket_code"),
        readings_count: r.get("readings_count"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

async fn load_qual_record_detail(
    tx: &mut TenantTx<'_>,
    record_id: Uuid,
) -> Result<Option<QualRecordDetailResponse>, ApiError> {
    let tenant_id = tx.tenant_id();
    let row = sqlx::query(
        "SELECT q.id, q.record_code, q.performed_date, q.performed_at, q.department,
                q.equipment_id, e.name AS equipment_name,
                q.test_id, t.code AS test_code, t.name AS test_name,
                q.qc_lot_id, l.lot_number,
                q.reagent_name, q.reagent_lot, q.reagent_expiry_date, q.control_source,
                q.negative_control_code, q.negative_aliquot_tube_id,
                q.positive_control_code, q.positive_aliquot_tube_id,
                q.conclusion, q.approval_status,
                q.performed_by, u_pf.full_name AS performed_by_name,
                q.reviewed_by, u_rv.full_name AS reviewed_by_name, q.reviewed_at, q.review_note,
                q.notes, q.capa_ticket_id, cp.ticket_code AS capa_ticket_code,
                (SELECT COUNT(*)::bigint FROM public.iqc_qualitative_readings rd
                 WHERE (rd.tenant_id, rd.record_id) = (q.tenant_id, q.id)) AS readings_count,
                q.created_at, q.updated_at
         FROM public.iqc_qualitative_records q
         LEFT JOIN public.equipment e ON (e.tenant_id, e.id) = (q.tenant_id, q.equipment_id)
         LEFT JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (q.tenant_id, q.test_id)
         LEFT JOIN public.qc_lots l ON (l.tenant_id, l.id) = (q.tenant_id, q.qc_lot_id)
         LEFT JOIN public.users u_pf ON u_pf.id = q.performed_by
         LEFT JOIN public.users u_rv ON u_rv.id = q.reviewed_by
         LEFT JOIN public.capa_tickets cp ON (cp.tenant_id, cp.id) = (q.tenant_id, q.capa_ticket_id)
         WHERE q.tenant_id = $1 AND q.id = $2",
    )
    .bind(tenant_id)
    .bind(record_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let Some(rec_row) = row else {
        return Ok(None);
    };
    let record = map_qual_record_row(&rec_row);

    let rd_rows = sqlx::query(
        "SELECT id, line_order, control_type, control_code, control_line_c,
                test_line_t, observed_result, expected_result, is_pass, notes
         FROM public.iqc_qualitative_readings
         WHERE tenant_id = $1 AND record_id = $2
         ORDER BY line_order ASC",
    )
    .bind(tenant_id)
    .bind(record_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let readings = rd_rows
        .into_iter()
        .map(|r| QualReadingDto {
            id: r.get("id"),
            line_order: r.get("line_order"),
            control_type: r.get("control_type"),
            control_code: r.get("control_code"),
            control_line_c: r.get("control_line_c"),
            test_line_t: r.get("test_line_t"),
            observed_result: r.get("observed_result"),
            expected_result: r.get("expected_result"),
            is_pass: r.get("is_pass"),
            notes: r.get("notes"),
        })
        .collect();

    Ok(Some(QualRecordDetailResponse { record, readings }))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct QualReadingInput {
    line_order: Option<i16>,
    control_type: String,
    control_code: Option<String>,
    control_line_c: String,
    test_line_t: String,
    observed_result: String,
    expected_result: Option<String>,
    is_pass: bool,
    notes: Option<String>,
}

struct ValidatedReading {
    line_order: i16,
    control_type: &'static str,
    control_code: Option<String>,
    control_line_c: &'static str,
    test_line_t: &'static str,
    observed_result: String,
    expected_result: Option<String>,
    is_pass: bool,
    notes: Option<String>,
}

fn validate_readings(
    inputs: &[QualReadingInput],
    requested_conclusion: Option<&str>,
) -> Result<(Vec<ValidatedReading>, &'static str), ApiError> {
    if inputs.is_empty() || inputs.len() > MAX_READINGS_PER_RECORD {
        return Err(ApiError::validation(
            "Phiếu định tính cần từ 1 đến 100 dòng đọc kết quả.",
        ));
    }

    let mut out = Vec::with_capacity(inputs.len());
    let mut seen_orders = HashSet::new();

    for (idx, item) in inputs.iter().enumerate() {
        let order = item.line_order.unwrap_or((idx + 1) as i16);
        if !(1..=100).contains(&order) || !seen_orders.insert(order) {
            return Err(ApiError::validation(
                "Thứ tự dòng đọc (line_order) phải từ 1 đến 100 và không trùng lặp.",
            ));
        }
        let control_type = match item.control_type.trim() {
            "POSITIVE" => "POSITIVE",
            "NEGATIVE" => "NEGATIVE",
            "INTERNAL_CONTROL" => "INTERNAL_CONTROL",
            "OTHER" => "OTHER",
            _ => {
                return Err(ApiError::validation(
                    "Loại đối chứng dòng đọc phải là POSITIVE, NEGATIVE, INTERNAL_CONTROL hoặc OTHER.",
                ));
            }
        };
        let control_line_c = match item.control_line_c.trim() {
            "PRESENT" => "PRESENT",
            "ABSENT" => "ABSENT",
            "INVALID" => "INVALID",
            "NA" => "NA",
            _ => {
                return Err(ApiError::validation(
                    "Vạch chứng C (control_line_c) phải là PRESENT, ABSENT, INVALID hoặc NA.",
                ));
            }
        };
        let test_line_t = match item.test_line_t.trim() {
            "POSITIVE" => "POSITIVE",
            "NEGATIVE" => "NEGATIVE",
            "WEAK_POSITIVE" => "WEAK_POSITIVE",
            "INVALID" => "INVALID",
            "NA" => "NA",
            _ => {
                return Err(ApiError::validation(
                    "Vạch thử T (test_line_t) phải là POSITIVE, NEGATIVE, WEAK_POSITIVE, INVALID hoặc NA.",
                ));
            }
        };
        if (matches!(control_line_c, "ABSENT" | "INVALID") || test_line_t == "INVALID")
            && item.is_pass
        {
            return Err(ApiError::validation(
                "Vạch chứng C vắng mặt/không hợp lệ hoặc vạch thử T không hợp lệ bắt buộc kết luận không đạt (is_pass = false).",
            ));
        }
        let observed_result =
            validate_clean_text(&item.observed_result, "Kết quả quan sát", 1, 48)?;
        let expected_result = match item.expected_result.as_deref() {
            Some(raw) if !raw.trim().is_empty() => {
                Some(validate_clean_text(raw, "Kết quả kỳ vọng", 1, 48)?)
            }
            _ => None,
        };
        let control_code = match item.control_code.as_deref() {
            Some(raw) if !raw.trim().is_empty() => {
                Some(validate_single_line_text(raw, "Mã mẫu đối chứng", 1, 96)?)
            }
            _ => None,
        };
        let notes = match item.notes.as_deref() {
            Some(raw) if !raw.trim().is_empty() => {
                Some(validate_clean_text(raw, "Ghi chú dòng đọc", 1, 500)?)
            }
            _ => None,
        };
        out.push(ValidatedReading {
            line_order: order,
            control_type,
            control_code,
            control_line_c,
            test_line_t,
            observed_result,
            expected_result,
            is_pass: item.is_pass,
            notes,
        });
    }

    let derived = if out.iter().all(|r| r.is_pass) {
        "PASS"
    } else {
        "FAIL"
    };

    if let Some(req_conc) = requested_conclusion {
        let trimmed = req_conc.trim();
        if !matches!(trimmed, "PASS" | "FAIL") {
            return Err(ApiError::validation(
                "Kết luận phiếu định tính phải là PASS hoặc FAIL.",
            ));
        }
        if trimmed != derived {
            return Err(ApiError::validation(
                "Kết luận phiếu không khớp với các dòng đọc Vạch C/T.",
            ));
        }
    }

    Ok((out, derived))
}

/// Khóa `FOR UPDATE` các ống tách chiết cần gắn vào phiếu định tính, kiểm tra
/// quyền sở hữu tenant (`404`), đúng loại chứng (`422`), trạng thái `AVAILABLE` và hạn dùng (`409`).
async fn lock_and_validate_aliquot_tubes(
    tx: &mut TenantTx<'_>,
    neg_tube_id: Option<Uuid>,
    pos_tube_id: Option<Uuid>,
    performed_date: NaiveDate,
) -> Result<(Option<String>, Option<String>), ApiError> {
    if let (Some(a), Some(b)) = (neg_tube_id, pos_tube_id)
        && a == b
    {
        return Err(ApiError::validation(
            "Ống chứng âm và ống chứng dương không được trùng nhau.",
        ));
    }

    let mut ids: Vec<Uuid> = [neg_tube_id, pos_tube_id].into_iter().flatten().collect();
    if ids.is_empty() {
        return Ok((None, None));
    }
    ids.sort_unstable();

    let rows: Vec<(Uuid, String, String, String, Option<NaiveDate>)> = sqlx::query_as(
        "SELECT id, control_type, tube_code, status, expiry_date
         FROM public.iqc_aliquot_tubes
         WHERE tenant_id = $1 AND id = ANY($2)
         ORDER BY id FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(&ids)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    if rows.len() != ids.len() {
        return Err(ApiError::not_found(
            "Không tìm thấy ống mẫu tách chiết trong phòng xét nghiệm hiện tại.",
        ));
    }

    let by_id: HashMap<Uuid, (String, String, String, Option<NaiveDate>)> = rows
        .into_iter()
        .map(|(id, ct, code, st, exp)| (id, (ct, code, st, exp)))
        .collect();

    let mut neg_code = None;
    let mut pos_code = None;

    for (expected_type, opt_id, out_code) in [
        ("NEGATIVE", neg_tube_id, &mut neg_code),
        ("POSITIVE", pos_tube_id, &mut pos_code),
    ] {
        if let Some(tid) = opt_id {
            let (ct, code, status, expiry) = by_id
                .get(&tid)
                .ok_or_else(|| ApiError::not_found("Không tìm thấy ống mẫu tách chiết."))?;
            if ct != expected_type {
                return Err(ApiError::validation(
                    "Loại chứng của ống mẫu tách chiết không khớp (chứng âm phải là NEGATIVE, chứng dương phải là POSITIVE).",
                ));
            }
            if status != "AVAILABLE" {
                return Err(ApiError::conflict(
                    "Ống mẫu tách chiết đã được sử dụng hoặc không còn khả dụng.",
                ));
            }
            if let Some(exp) = expiry
                && *exp < performed_date
            {
                return Err(ApiError::conflict(
                    "Ống mẫu tách chiết đã hết hạn sử dụng so với ngày thực hiện.",
                ));
            }
            *out_code = Some(code.clone());
        }
    }

    Ok((neg_code, pos_code))
}

async fn consume_aliquot_tubes_atomic(
    tx: &mut TenantTx<'_>,
    tube_ids: &[Uuid],
    record_id: Uuid,
    actor_id: Uuid,
    now: DateTime<Utc>,
) -> Result<(), ApiError> {
    let tenant_id = tx.tenant_id();
    for &tid in tube_ids {
        let updated = sqlx::query(
            "UPDATE public.iqc_aliquot_tubes
             SET status = 'USED', used_at = $3, used_by = $4,
                 used_in_qual_record_id = $5, updated_at = $3
             WHERE tenant_id = $1 AND id = $2 AND status = 'AVAILABLE'",
        )
        .bind(tenant_id)
        .bind(tid)
        .bind(now)
        .bind(actor_id)
        .bind(record_id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
        .rows_affected();

        if updated != 1 {
            return Err(ApiError::conflict(
                "Ống mẫu tách chiết vừa được tiêu thụ bởi phiếu IQC khác.",
            ));
        }
    }
    Ok(())
}

// =============================================================================
// 8) GET /api/v1/iqc/qualitative
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ListQualitativeQuery {
    department: Option<String>,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    conclusion: Option<String>,
    approval_status: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    limit: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct ListQualitativeResponse {
    items: Vec<QualRecordSummaryDto>,
}

pub(super) async fn list_qualitative(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<ListQualitativeQuery>,
) -> Result<ApiResponse<ListQualitativeResponse>, ApiError> {
    let department = match req.department.as_deref() {
        Some(raw) => Some(validate_single_line_text(raw, "Khoa/phòng", 1, 64)?),
        None => None,
    };
    if let Some(ref c) = req.conclusion
        && !matches!(c.as_str(), "PASS" | "FAIL")
    {
        return Err(ApiError::validation("Kết luận phải là PASS hoặc FAIL."));
    }
    if let Some(ref st) = req.approval_status
        && !matches!(st.as_str(), "DRAFT" | "APPROVED")
    {
        return Err(ApiError::validation(
            "Trạng thái duyệt phải là DRAFT hoặc APPROVED.",
        ));
    }
    if let Some(d) = req.from {
        validate_clinical_date(d)?;
    }
    if let Some(d) = req.to {
        validate_clinical_date(d)?;
    }
    if let (Some(f), Some(t)) = (req.from, req.to)
        && f > t
    {
        return Err(ApiError::validation(
            "Ngày bắt đầu không được lớn hơn ngày kết thúc.",
        ));
    }
    let limit = req.limit.unwrap_or(50);
    if !(1..=200).contains(&limit) {
        return Err(ApiError::validation("Giới hạn danh sách từ 1 đến 200."));
    }

    let mut tx = begin_read(&state, &ctx).await?;
    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    if let Some(id) = req.test_id {
        ensure_entity_exists(&mut tx, "test_catalogs", id, "Không tìm thấy xét nghiệm.").await?;
    }
    if let Some(id) = req.qc_lot_id {
        ensure_entity_exists(&mut tx, "qc_lots", id, "Không tìm thấy lô QC.").await?;
    }

    let rows = sqlx::query(
        "SELECT q.id, q.record_code, q.performed_date, q.performed_at, q.department,
                q.equipment_id, e.name AS equipment_name,
                q.test_id, t.code AS test_code, t.name AS test_name,
                q.qc_lot_id, l.lot_number,
                q.reagent_name, q.reagent_lot, q.reagent_expiry_date, q.control_source,
                q.negative_control_code, q.negative_aliquot_tube_id,
                q.positive_control_code, q.positive_aliquot_tube_id,
                q.conclusion, q.approval_status,
                q.performed_by, u_pf.full_name AS performed_by_name,
                q.reviewed_by, u_rv.full_name AS reviewed_by_name, q.reviewed_at, q.review_note,
                q.notes, q.capa_ticket_id, cp.ticket_code AS capa_ticket_code,
                (SELECT COUNT(*)::bigint FROM public.iqc_qualitative_readings rd
                 WHERE (rd.tenant_id, rd.record_id) = (q.tenant_id, q.id)) AS readings_count,
                q.created_at, q.updated_at
         FROM public.iqc_qualitative_records q
         LEFT JOIN public.equipment e ON (e.tenant_id, e.id) = (q.tenant_id, q.equipment_id)
         LEFT JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (q.tenant_id, q.test_id)
         LEFT JOIN public.qc_lots l ON (l.tenant_id, l.id) = (q.tenant_id, q.qc_lot_id)
         LEFT JOIN public.users u_pf ON u_pf.id = q.performed_by
         LEFT JOIN public.users u_rv ON u_rv.id = q.reviewed_by
         LEFT JOIN public.capa_tickets cp ON (cp.tenant_id, cp.id) = (q.tenant_id, q.capa_ticket_id)
         WHERE q.tenant_id = $1
           AND ($2::text IS NULL OR q.department = $2)
           AND ($3::uuid IS NULL OR q.equipment_id = $3)
           AND ($4::uuid IS NULL OR q.test_id = $4)
           AND ($5::uuid IS NULL OR q.qc_lot_id = $5)
           AND ($6::text IS NULL OR q.conclusion = $6)
           AND ($7::text IS NULL OR q.approval_status = $7)
           AND ($8::date IS NULL OR q.performed_date >= $8)
           AND ($9::date IS NULL OR q.performed_date <= $9)
         ORDER BY q.performed_date DESC, q.created_at DESC
         LIMIT $10",
    )
    .bind(tx.tenant_id())
    .bind(department.as_deref())
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(req.qc_lot_id)
    .bind(req.conclusion.as_deref())
    .bind(req.approval_status.as_deref())
    .bind(req.from)
    .bind(req.to)
    .bind(limit)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    tx.commit().await?;

    let items = rows.iter().map(map_qual_record_row).collect();
    Ok(ApiResponse::ok(ListQualitativeResponse { items }))
}

// =============================================================================
// 9) POST /api/v1/iqc/qualitative
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateQualitativeRequest {
    record_code: Option<String>,
    performed_date: NaiveDate,
    performed_at: Option<DateTime<Utc>>,
    #[serde(default = "default_department")]
    department: String,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    reagent_name: String,
    reagent_lot: String,
    reagent_expiry_date: NaiveDate,
    control_source: String,
    negative_control_code: Option<String>,
    negative_aliquot_tube_id: Option<Uuid>,
    positive_control_code: Option<String>,
    positive_aliquot_tube_id: Option<Uuid>,
    conclusion: Option<String>,
    notes: Option<String>,
    readings: Vec<QualReadingInput>,
}

pub(super) async fn create_qualitative(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<CreateQualitativeRequest>,
) -> Result<(StatusCode, ApiResponse<QualRecordDetailResponse>), ApiError> {
    require_write(&ctx)?;
    validate_clinical_date(req.performed_date)?;
    if req.performed_date > vietnam_today() {
        return Err(ApiError::validation(
            "Ngày thực hiện phiếu định tính không được ở tương lai.",
        ));
    }
    let now = Utc::now();
    let performed_at = req.performed_at.unwrap_or(now);
    if performed_at > now {
        return Err(ApiError::validation(
            "Thời điểm thực hiện phiếu định tính không được ở tương lai.",
        ));
    }
    validate_clinical_date((performed_at + Duration::hours(7)).date_naive())?;
    validate_clinical_date(req.reagent_expiry_date)?;
    let department = validate_single_line_text(&req.department, "Khoa/phòng", 1, 64)?;
    let reagent_name = validate_clean_text(&req.reagent_name, "Tên sinh phẩm", 1, 200)?;
    let reagent_lot = validate_single_line_text(&req.reagent_lot, "Số lô sinh phẩm", 1, 64)?;
    let control_source = validate_clean_text(&req.control_source, "Nguồn mẫu đối chứng", 1, 300)?;
    let mut neg_code = match req.negative_control_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_single_line_text(raw, "Mã chứng âm", 1, 96)?)
        }
        _ => None,
    };
    let mut pos_code = match req.positive_control_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_single_line_text(raw, "Mã chứng dương", 1, 96)?)
        }
        _ => None,
    };
    let notes = match req.notes.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_clean_text(
            raw,
            "Ghi chú phiếu định tính",
            1,
            1000,
        )?),
        _ => None,
    };
    let (readings, conclusion) = validate_readings(&req.readings, req.conclusion.as_deref())?;

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    ensure_qual_period_open(&mut tx, &department, req.performed_date).await?;

    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    if let Some(id) = req.test_id {
        ensure_entity_exists(&mut tx, "test_catalogs", id, "Không tìm thấy xét nghiệm.").await?;
    }
    if let Some(id) = req.qc_lot_id {
        ensure_entity_exists(&mut tx, "qc_lots", id, "Không tìm thấy lô QC.").await?;
    }

    let (locked_neg_code, locked_pos_code) = lock_and_validate_aliquot_tubes(
        &mut tx,
        req.negative_aliquot_tube_id,
        req.positive_aliquot_tube_id,
        req.performed_date,
    )
    .await?;

    if let Some(code) = locked_neg_code {
        if let Some(ref manual) = neg_code
            && manual != &code
        {
            return Err(ApiError::validation(
                "Mã chứng âm nhập tay không khớp mã ống tách chiết đã chọn.",
            ));
        }
        neg_code = Some(code);
    }
    if let Some(code) = locked_pos_code {
        if let Some(ref manual) = pos_code
            && manual != &code
        {
            return Err(ApiError::validation(
                "Mã chứng dương nhập tay không khớp mã ống tách chiết đã chọn.",
            ));
        }
        pos_code = Some(code);
    }

    let record_code = match req.record_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            validate_single_line_text(raw, "Mã phiếu định tính", 1, 64)?
        }
        _ => next_qual_record_code(&mut tx, req.performed_date).await?,
    };

    let record_id = Uuid::new_v4();

    sqlx::query(
        "INSERT INTO public.iqc_qualitative_records (
           id, tenant_id, record_code, performed_date, performed_at, department,
           equipment_id, test_id, qc_lot_id, reagent_name, reagent_lot,
           reagent_expiry_date, control_source,
           negative_control_code, negative_aliquot_tube_id,
           positive_control_code, positive_aliquot_tube_id,
           conclusion, approval_status, performed_by, notes
         ) VALUES (
           $1, $2, $3, $4, $5, $6,
           $7, $8, $9, $10, $11,
           $12, $13,
           $14, $15,
           $16, $17,
           $18, 'DRAFT', $19, $20
         )",
    )
    .bind(record_id)
    .bind(tenant_id)
    .bind(&record_code)
    .bind(req.performed_date)
    .bind(performed_at)
    .bind(&department)
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(req.qc_lot_id)
    .bind(&reagent_name)
    .bind(&reagent_lot)
    .bind(req.reagent_expiry_date)
    .bind(&control_source)
    .bind(neg_code.as_deref())
    .bind(req.negative_aliquot_tube_id)
    .bind(pos_code.as_deref())
    .bind(req.positive_aliquot_tube_id)
    .bind(conclusion)
    .bind(ctx.user_id)
    .bind(notes.as_deref())
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    for r in &readings {
        sqlx::query(
            "INSERT INTO public.iqc_qualitative_readings (
               id, tenant_id, record_id, line_order, control_type, control_code,
               control_line_c, test_line_t, observed_result, expected_result, is_pass, notes
             ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
        )
        .bind(Uuid::new_v4())
        .bind(tenant_id)
        .bind(record_id)
        .bind(r.line_order)
        .bind(r.control_type)
        .bind(r.control_code.as_deref())
        .bind(r.control_line_c)
        .bind(r.test_line_t)
        .bind(&r.observed_result)
        .bind(r.expected_result.as_deref())
        .bind(r.is_pass)
        .bind(r.notes.as_deref())
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
    }

    let tubes_to_consume: Vec<Uuid> = [req.negative_aliquot_tube_id, req.positive_aliquot_tube_id]
        .into_iter()
        .flatten()
        .collect();
    if !tubes_to_consume.is_empty() {
        consume_aliquot_tubes_atomic(&mut tx, &tubes_to_consume, record_id, ctx.user_id, now)
            .await?;
    }

    let detail = load_qual_record_detail(&mut tx, record_id)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_QUAL_CREATE",
        false,
        None,
        None,
        json!({
            "record_id": record_id,
            "record_code": record_code,
            "conclusion": conclusion,
            "negative_aliquot_tube_id": req.negative_aliquot_tube_id,
            "positive_aliquot_tube_id": req.positive_aliquot_tube_id,
            "readings_count": readings.len(),
        }),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, ApiResponse::ok(detail)))
}

// =============================================================================
// 10) GET /api/v1/iqc/qualitative/{id}
// =============================================================================

pub(super) async fn get_qualitative(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<QualRecordDetailResponse>, ApiError> {
    let mut tx = begin_read(&state, &ctx).await?;
    let detail = load_qual_record_detail(&mut tx, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy phiếu đánh giá IQC định tính."))?;
    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}

// =============================================================================
// 11) PATCH /api/v1/iqc/qualitative/{id}
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateQualitativeRequest {
    reagent_name: Option<String>,
    reagent_lot: Option<String>,
    reagent_expiry_date: Option<NaiveDate>,
    control_source: Option<String>,
    negative_control_code: Option<String>,
    negative_aliquot_tube_id: Option<Uuid>,
    positive_control_code: Option<String>,
    positive_aliquot_tube_id: Option<Uuid>,
    conclusion: Option<String>,
    notes: Option<String>,
    readings: Option<Vec<QualReadingInput>>,
}

pub(super) async fn update_qualitative(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<UpdateQualitativeRequest>,
) -> Result<ApiResponse<QualRecordDetailResponse>, ApiError> {
    require_write(&ctx)?;
    let reagent_name = match req.reagent_name.as_deref() {
        Some(raw) => Some(validate_clean_text(raw, "Tên sinh phẩm", 1, 200)?),
        None => None,
    };
    let reagent_lot = match req.reagent_lot.as_deref() {
        Some(raw) => Some(validate_single_line_text(raw, "Số lô sinh phẩm", 1, 64)?),
        None => None,
    };
    if let Some(d) = req.reagent_expiry_date {
        validate_clinical_date(d)?;
    }
    let control_source = match req.control_source.as_deref() {
        Some(raw) => Some(validate_clean_text(raw, "Nguồn mẫu đối chứng", 1, 300)?),
        None => None,
    };
    let mut neg_code = match req.negative_control_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_single_line_text(raw, "Mã chứng âm", 1, 96)?)
        }
        _ => None,
    };
    let mut pos_code = match req.positive_control_code.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_single_line_text(raw, "Mã chứng dương", 1, 96)?)
        }
        _ => None,
    };
    let notes = match req.notes.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_clean_text(
            raw,
            "Ghi chú phiếu định tính",
            1,
            1000,
        )?),
        _ => None,
    };

    let validated_readings = match req.readings.as_deref() {
        Some(list) => Some(validate_readings(list, req.conclusion.as_deref())?),
        None => {
            if req.conclusion.is_some() {
                return Err(ApiError::validation(
                    "Khi đổi kết luận phiếu định tính cần truyền kèm danh sách dòng đọc (readings).",
                ));
            }
            None
        }
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    type QualUpdateStateRow = (
        String,
        String,
        String,
        NaiveDate,
        Option<Uuid>,
        Option<String>,
        Option<Uuid>,
        Option<String>,
        Option<Uuid>,
        String,
        String,
        Option<String>,
    );
    let cur: Option<QualUpdateStateRow> = sqlx::query_as(
        "SELECT approval_status, conclusion, department, performed_date,
                negative_aliquot_tube_id, negative_control_code,
                positive_aliquot_tube_id, positive_control_code,
                capa_ticket_id, reagent_name, reagent_lot, notes
         FROM public.iqc_qualitative_records
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let (
        approval_status,
        old_conclusion,
        department,
        performed_date,
        cur_neg_tube,
        cur_neg_code,
        cur_pos_tube,
        cur_pos_code,
        cur_capa_id,
        old_reagent_name,
        old_reagent_lot,
        old_notes,
    ) = cur.ok_or_else(|| ApiError::not_found("Không tìm thấy phiếu đánh giá IQC định tính."))?;

    ensure_qual_period_open(&mut tx, &department, performed_date).await?;

    if approval_status == "APPROVED" {
        return Err(ApiError::record_locked(
            "Phiếu IQC định tính đã ký duyệt, không thể chỉnh sửa.",
        ));
    }

    let new_neg_tube = match (cur_neg_tube, req.negative_aliquot_tube_id) {
        (Some(existing), Some(requested)) if existing != requested => {
            return Err(ApiError::conflict(
                "Không thể thay đổi ống mẫu chứng âm đã gắn vào phiếu.",
            ));
        }
        (None, Some(requested)) => Some(requested),
        _ => None,
    };
    let new_pos_tube = match (cur_pos_tube, req.positive_aliquot_tube_id) {
        (Some(existing), Some(requested)) if existing != requested => {
            return Err(ApiError::conflict(
                "Không thể thay đổi ống mẫu chứng dương đã gắn vào phiếu.",
            ));
        }
        (None, Some(requested)) => Some(requested),
        _ => None,
    };

    if cur_neg_tube.is_some()
        && let Some(ref manual) = neg_code
        && cur_neg_code.as_deref() != Some(manual.as_str())
    {
        return Err(ApiError::validation(
            "Không thể sửa mã chứng âm lệch với ống mẫu tách chiết đã gắn vào phiếu.",
        ));
    }
    if cur_pos_tube.is_some()
        && let Some(ref manual) = pos_code
        && cur_pos_code.as_deref() != Some(manual.as_str())
    {
        return Err(ApiError::validation(
            "Không thể sửa mã chứng dương lệch với ống mẫu tách chiết đã gắn vào phiếu.",
        ));
    }

    let (locked_neg_code, locked_pos_code) =
        lock_and_validate_aliquot_tubes(&mut tx, new_neg_tube, new_pos_tube, performed_date)
            .await?;
    if let Some(code) = locked_neg_code {
        if let Some(ref manual) = neg_code
            && manual != &code
        {
            return Err(ApiError::validation(
                "Mã chứng âm nhập tay không khớp mã ống tách chiết đã chọn.",
            ));
        }
        neg_code = Some(code);
    }
    if let Some(code) = locked_pos_code {
        if let Some(ref manual) = pos_code
            && manual != &code
        {
            return Err(ApiError::validation(
                "Mã chứng dương nhập tay không khớp mã ống tách chiết đã chọn.",
            ));
        }
        pos_code = Some(code);
    }

    let next_conclusion = validated_readings
        .as_ref()
        .map(|(_, c)| *c)
        .unwrap_or(old_conclusion.as_str());

    if cur_capa_id.is_some() && next_conclusion != "FAIL" {
        return Err(ApiError::conflict(
            "Phiếu IQC định tính đã liên kết SKPH, không thể đổi kết luận sang PASS.",
        ));
    }

    let now = Utc::now();
    sqlx::query(
        "UPDATE public.iqc_qualitative_records
         SET reagent_name = COALESCE($3, reagent_name),
             reagent_lot = COALESCE($4, reagent_lot),
             reagent_expiry_date = COALESCE($5, reagent_expiry_date),
             control_source = COALESCE($6, control_source),
             negative_control_code = COALESCE($7, negative_control_code),
             negative_aliquot_tube_id = COALESCE($8, negative_aliquot_tube_id),
             positive_control_code = COALESCE($9, positive_control_code),
             positive_aliquot_tube_id = COALESCE($10, positive_aliquot_tube_id),
             conclusion = $11,
             notes = COALESCE($12, notes),
             updated_at = $13
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(reagent_name.as_deref())
    .bind(reagent_lot.as_deref())
    .bind(req.reagent_expiry_date)
    .bind(control_source.as_deref())
    .bind(neg_code.as_deref())
    .bind(new_neg_tube)
    .bind(pos_code.as_deref())
    .bind(new_pos_tube)
    .bind(next_conclusion)
    .bind(notes.as_deref())
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    if let Some((readings, _)) = validated_readings {
        sqlx::query(
            "DELETE FROM public.iqc_qualitative_readings
             WHERE tenant_id = $1 AND record_id = $2",
        )
        .bind(tenant_id)
        .bind(id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        for r in &readings {
            sqlx::query(
                "INSERT INTO public.iqc_qualitative_readings (
                   id, tenant_id, record_id, line_order, control_type, control_code,
                   control_line_c, test_line_t, observed_result, expected_result, is_pass, notes
                 ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
            )
            .bind(Uuid::new_v4())
            .bind(tenant_id)
            .bind(id)
            .bind(r.line_order)
            .bind(r.control_type)
            .bind(r.control_code.as_deref())
            .bind(r.control_line_c)
            .bind(r.test_line_t)
            .bind(&r.observed_result)
            .bind(r.expected_result.as_deref())
            .bind(r.is_pass)
            .bind(r.notes.as_deref())
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
        }
    }

    let tubes_to_consume: Vec<Uuid> = [new_neg_tube, new_pos_tube].into_iter().flatten().collect();
    if !tubes_to_consume.is_empty() {
        consume_aliquot_tubes_atomic(&mut tx, &tubes_to_consume, id, ctx.user_id, now).await?;
    }

    let detail = load_qual_record_detail(&mut tx, id)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_QUAL_UPDATE",
        false,
        None,
        Some(json!({
            "record_id": id,
            "conclusion": old_conclusion,
            "reagent_name": old_reagent_name,
            "reagent_lot": old_reagent_lot,
            "negative_control_code": cur_neg_code,
            "positive_control_code": cur_pos_code,
            "notes": old_notes,
        })),
        json!({
            "record_id": id,
            "conclusion": detail.record.conclusion,
            "reagent_name": detail.record.reagent_name,
            "reagent_lot": detail.record.reagent_lot,
            "negative_control_code": detail.record.negative_control_code,
            "positive_control_code": detail.record.positive_control_code,
            "notes": detail.record.notes,
            "readings_count": detail.readings.len(),
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(detail))
}

// =============================================================================
// 12) POST /api/v1/iqc/qualitative/{id}/approve
// =============================================================================

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ApproveQualitativeRequest {
    review_note: Option<String>,
}

pub(super) async fn approve_qualitative(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    payload: Option<axum::Json<ApproveQualitativeRequest>>,
) -> Result<ApiResponse<QualRecordDetailResponse>, ApiError> {
    require_manage(&ctx)?;
    let req = payload.map(|p| p.0).unwrap_or_default();
    let review_note = match req.review_note.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Ghi chú ký duyệt", 1, 1000)?)
        }
        _ => None,
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    type QualApproveRow = (String, String, String, String, NaiveDate);
    let cur: Option<QualApproveRow> = sqlx::query_as(
        "SELECT record_code, approval_status, conclusion, department, performed_date
         FROM public.iqc_qualitative_records
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let (record_code, approval_status, conclusion, department, performed_date) =
        cur.ok_or_else(|| ApiError::not_found("Không tìm thấy phiếu đánh giá IQC định tính."))?;

    ensure_qual_period_open(&mut tx, &department, performed_date).await?;

    if approval_status == "APPROVED" {
        return Err(ApiError::conflict(
            "Phiếu IQC định tính đã được duyệt trước đó.",
        ));
    }

    let readings_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*)::bigint FROM public.iqc_qualitative_readings
         WHERE tenant_id = $1 AND record_id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if readings_count == 0 {
        return Err(ApiError::validation(
            "Phiếu định tính cần tối thiểu 1 dòng đọc kết quả trước khi ký duyệt.",
        ));
    }

    let now = Utc::now();
    sqlx::query(
        "UPDATE public.iqc_qualitative_records
         SET approval_status = 'APPROVED', reviewed_by = $3, reviewed_at = $4,
             review_note = $5, updated_at = $4
         WHERE tenant_id = $1 AND id = $2 AND approval_status = 'DRAFT'",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(ctx.user_id)
    .bind(now)
    .bind(review_note.as_deref())
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let detail = load_qual_record_detail(&mut tx, id)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_QUAL_APPROVE",
        true,
        review_note,
        Some(json!({ "record_id": id, "record_code": record_code, "approval_status": "DRAFT" })),
        json!({
            "record_id": id,
            "record_code": detail.record.record_code,
            "approval_status": "APPROVED",
            "conclusion": conclusion,
            "reviewed_by": ctx.user_id,
            "reviewed_at": now,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(detail))
}

// =============================================================================
// 13) POST /api/v1/iqc/qualitative/{id}/capa
// =============================================================================

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct QualitativeCapaRequest {
    capa_ticket_id: Option<Uuid>,
    description: Option<String>,
}

#[derive(Serialize)]
pub(super) struct QualitativeCapaLinkResponse {
    id: Uuid,
    ticket_code: String,
    qualitative_record_id: Uuid,
    created: bool,
}

pub(super) async fn capa_from_qualitative(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(record_id): Path<Uuid>,
    headers: HeaderMap,
    payload: Option<axum::Json<QualitativeCapaRequest>>,
) -> Result<(StatusCode, ApiResponse<QualitativeCapaLinkResponse>), ApiError> {
    require_write(&ctx)?;
    let req = payload.map(|p| p.0).unwrap_or_default();
    let custom_desc = match req.description.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Mô tả sự không phù hợp", 1, 1000)?)
        }
        _ => None,
    };

    let mut tx = begin(&state, &ctx).await?;
    ensure_capa_enabled(&mut tx, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    type QualCapaRow = (
        String,
        String,
        String,
        Option<Uuid>,
        Option<Uuid>,
        NaiveDate,
        DateTime<Utc>,
        String,
        String,
        Option<Uuid>,
    );
    let row: Option<QualCapaRow> = sqlx::query_as(
        "SELECT record_code, department, conclusion, equipment_id, qc_lot_id,
                performed_date, performed_at, reagent_name, reagent_lot, capa_ticket_id
         FROM public.iqc_qualitative_records
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(record_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let (
        record_code,
        department,
        conclusion,
        equipment_id,
        qc_lot_id,
        performed_date,
        performed_at,
        reagent_name,
        reagent_lot,
        existing_capa_id,
    ) = row.ok_or_else(|| ApiError::not_found("Không tìm thấy phiếu đánh giá IQC định tính."))?;

    ensure_qual_period_open(&mut tx, &department, performed_date).await?;

    if conclusion != "FAIL" {
        return Err(ApiError::conflict(
            "Phiếu IQC định tính đạt PASS, chỉ mở/liên kết SKPH khi kết luận FAIL.",
        ));
    }

    if let Some(linked_id) = existing_capa_id {
        if let Some(requested_id) = req.capa_ticket_id
            && requested_id != linked_id
        {
            return Err(ApiError::conflict(
                "Phiếu IQC định tính này đã liên kết với một phiếu SKPH khác.",
            ));
        }
        let ticket_code: String = sqlx::query_scalar(
            "SELECT ticket_code FROM public.capa_tickets WHERE tenant_id = $1 AND id = $2",
        )
        .bind(tenant_id)
        .bind(linked_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        tx.commit().await?;
        return Ok((
            StatusCode::OK,
            ApiResponse::ok(QualitativeCapaLinkResponse {
                id: linked_id,
                ticket_code,
                qualitative_record_id: record_id,
                created: false,
            }),
        ));
    }

    // Trường hợp liên kết tới phiếu SKPH đã tồn tại
    if let Some(capa_id) = req.capa_ticket_id {
        let capa_row: Option<(String, String)> = sqlx::query_as(
            "SELECT ticket_code, source_type FROM public.capa_tickets
             WHERE tenant_id = $1 AND id = $2",
        )
        .bind(tenant_id)
        .bind(capa_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        let Some((ticket_code, source_type)) = capa_row else {
            return Err(ApiError::not_found("Không tìm thấy phiếu SKPH (/capa)."));
        };
        if source_type != "IQC" {
            return Err(ApiError::validation(
                "Chỉ được liên kết phiếu SKPH có nguồn IQC vào phiếu đánh giá IQC định tính.",
            ));
        }

        sqlx::query(
            "UPDATE public.iqc_qualitative_records
             SET capa_ticket_id = $3, updated_at = now()
             WHERE tenant_id = $1 AND id = $2",
        )
        .bind(tenant_id)
        .bind(record_id)
        .bind(capa_id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        audit_with_risk(
            &mut tx,
            &headers,
            "IQC_QUAL_LINK_CAPA",
            false,
            None,
            Some(json!({ "record_id": record_id, "capa_ticket_id": null })),
            json!({
                "record_id": record_id,
                "record_code": record_code,
                "capa_ticket_id": capa_id,
                "ticket_code": ticket_code,
            }),
        )
        .await?;
        tx.commit().await?;

        return Ok((
            StatusCode::OK,
            ApiResponse::ok(QualitativeCapaLinkResponse {
                id: capa_id,
                ticket_code,
                qualitative_record_id: record_id,
                created: false,
            }),
        ));
    }

    // Trường hợp tạo mới SKPH từ phiếu IQC định tính FAIL
    let ticket_code = next_ticket_code(&mut tx, tenant_id).await?;
    let ticket_id = Uuid::new_v4();
    let description = custom_desc.unwrap_or_else(|| {
        format!(
            "Phiếu IQC định tính {record_code} (sinh phẩm {reagent_name}, lô {reagent_lot}) không đạt yêu cầu (FAIL)."
        )
    });
    let part_a = json!({
        "title": format!("IQC định tính không đạt — {record_code}"),
        "description": description,
        "department": department,
        "sub_source": "ANALYTICAL",
        "equipment_id": equipment_id,
        "qc_lot_id": qc_lot_id,
        "occurred_at": performed_at,
        "iqc_qualitative_record_id": record_id,
        "iqc_qualitative_record_code": record_code,
    });
    ensure_capa_zero_pii_json(&part_a)?;

    sqlx::query(
        "INSERT INTO public.capa_tickets
          (id, tenant_id, ticket_code, source_type, source_ref_id, risk_level, part_a_json, created_by)
         VALUES ($1, $2, $3, 'IQC', $4, 'HIGH', $5, $6)",
    )
    .bind(ticket_id)
    .bind(tenant_id)
    .bind(&ticket_code)
    .bind(record_id)
    .bind(&part_a)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    sqlx::query(
        "UPDATE public.iqc_qualitative_records
         SET capa_ticket_id = $3, updated_at = now()
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(record_id)
    .bind(ticket_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_QUAL_CREATE_CAPA",
        true,
        None,
        None,
        json!({
            "record_id": record_id,
            "record_code": record_code,
            "ticket_id": ticket_id,
            "ticket_code": ticket_code,
            "part_a": part_a,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(QualitativeCapaLinkResponse {
            id: ticket_id,
            ticket_code,
            qualitative_record_id: record_id,
            created: true,
        }),
    ))
}
