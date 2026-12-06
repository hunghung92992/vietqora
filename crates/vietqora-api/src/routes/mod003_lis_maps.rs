//! Phân hệ `MOD-003-CAT` (`/catalogs` — Tab 3): Mapping LIS (`lis_device_test_maps`),
//! Hộp thư `Unmapped Inbox` (`lis_device_messages`) và Chạy thử (`Dry-Run`).
//!
//! Quy tắc bảo mật & toàn vẹn (`WEB_SPEC.md v3.0-RS §3.3`, `M04`, `M06`):
//! - 100% truy vấn qua [`vietqora_db::TenantTx`] (`SET LOCAL ROLE vietqora_api` + RLS)
//!   kèm `tenant_id = $x` tường minh và kiểm `tenants.enabled_modules` (`MOD-003-CAT` -> `MOD-003`).
//! - Thao tác ghi/xóa Mapping LIS yêu cầu cả `require_write` (chặn `VIEWER` 403)
//!   và cờ quyền lớp 2 `PermissionFlag::ManageLisBridgeSandbox`.
//! - Cưỡng chế Zero-PII (`422 PII_REJECTED`) trên mọi đầu vào (`lis_test_code`, `qc_sample_pattern`,
//!   `raw_value`, `sample_id`) và ghi `append_audit_log` cho mọi thao tác tạo/sửa/xóa mapping.
//! - Endpoint `dry-run` chỉ đọc (không ghi CSDL), chuyển đổi đơn vị theo `conversion_factor` +
//!   số chữ số thập phân của `test_catalogs`, kiểm khớp `qc_sample_pattern` và tìm các chuỗi
//!   `iqc_chains` tương ứng kèm Z-score dự kiến (nếu có mốc kiểm soát đang hiệu lực).

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch, post};
use axum::{Extension, Json, Router};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, PermissionFlag, TenantContext};

use crate::auth::{require_flag, require_write};
use crate::routes::auth::extract_client_ip;
use crate::routes::mod003_catalogs::{ensure_catalogs_enabled, map_catalog_write_err};
use crate::routes::mod014_equipment::{
    deserialize_double_option, ensure_lab_read_access, ensure_zero_pii_text, escape_like,
    vietnam_today,
};
use crate::state::AppState;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/catalogs/lis-maps",
            get(list_lis_maps).post(create_lis_map),
        )
        .route(
            "/api/v1/catalogs/lis-maps/{id}",
            patch(update_lis_map).delete(delete_lis_map),
        )
        .route("/api/v1/catalogs/lis-unmapped", get(list_lis_unmapped))
        .route("/api/v1/catalogs/lis-maps/dry-run", post(dry_run_lis_map))
}

fn default_true() -> bool {
    true
}

fn default_conversion_factor() -> f64 {
    1.0
}

fn round_n(val: f64, decimals: u32) -> f64 {
    let factor = 10_f64.powi(decimals.min(6) as i32);
    (val * factor).round() / factor
}

fn clean_text(field_label: &str, raw: &str, max_len: usize) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation(format!(
            "{field_label} không được để trống."
        )));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(ApiError::validation(format!(
            "{field_label} không được chứa ký tự điều khiển."
        )));
    }
    if trimmed.chars().count() > max_len {
        return Err(ApiError::validation(format!(
            "{field_label} không được vượt quá {max_len} ký tự."
        )));
    }
    ensure_zero_pii_text(trimmed)?;
    Ok(trimmed.to_string())
}

// =============================================================================
// DTOs — LIS Device Test Maps
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ListLisMapsQuery {
    #[serde(default)]
    pub equipment_id: Option<Uuid>,
    #[serde(default)]
    pub test_id: Option<Uuid>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct LisDeviceTestMapDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub equipment_id: Uuid,
    pub equipment_code: String,
    pub equipment_name: String,
    pub lis_test_code: String,
    pub test_id: Uuid,
    pub test_code: String,
    pub test_name: String,
    pub test_data_type: String,
    pub test_unit: Option<String>,
    pub decimal_places: u32,
    pub qc_sample_pattern: Option<String>,
    pub conversion_factor: f64,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateLisMapRequest {
    pub equipment_id: Uuid,
    #[serde(alias = "host_test_code")]
    pub lis_test_code: String,
    #[serde(alias = "test_catalog_id")]
    pub test_id: Uuid,
    #[serde(default)]
    pub qc_sample_pattern: Option<String>,
    #[serde(default = "default_conversion_factor")]
    pub conversion_factor: f64,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLisMapRequest {
    #[serde(default, alias = "host_test_code")]
    pub lis_test_code: Option<String>,
    #[serde(default, alias = "test_catalog_id")]
    pub test_id: Option<Uuid>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub qc_sample_pattern: Option<Option<String>>,
    #[serde(default)]
    pub conversion_factor: Option<f64>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

// =============================================================================
// DTOs — Unmapped Inbox
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ListLisUnmappedQuery {
    #[serde(default)]
    pub equipment_id: Option<Uuid>,
    #[serde(default)]
    pub only_unresolved: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct LisUnmappedMessageDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub equipment_id: Uuid,
    pub equipment_code: String,
    pub equipment_name: String,
    pub unmapped_code: Option<String>,
    pub raw_payload: String,
    pub parse_status: String,
    pub already_mapped: bool,
    pub ingested_at: DateTime<Utc>,
    pub reprocessed_at: Option<DateTime<Utc>>,
}

// =============================================================================
// DTOs — Dry-Run
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct DryRunLisMapRequest {
    pub equipment_id: Uuid,
    #[serde(alias = "host_test_code")]
    pub lis_test_code: String,
    pub raw_value: String,
    #[serde(default)]
    pub sample_id: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct DryRunMatchedChainDto {
    pub chain_id: Uuid,
    pub qc_lot_id: Uuid,
    pub qc_lot_number: String,
    pub qc_lot_name: String,
    pub level_no: i16,
    pub is_lot_expired: bool,
    pub target_mean: Option<f64>,
    pub target_sd: Option<f64>,
    pub preview_z_score: Option<f64>,
}

#[derive(Debug, Serialize)]
pub struct DryRunLisMapResponse {
    pub matched: bool,
    pub message: String,
    pub map_id: Option<Uuid>,
    pub equipment_id: Uuid,
    pub equipment_code: String,
    pub equipment_name: String,
    pub lis_test_code: String,
    pub test_id: Option<Uuid>,
    pub test_code: Option<String>,
    pub test_name: Option<String>,
    pub test_data_type: Option<String>,
    pub test_unit: Option<String>,
    pub conversion_factor: Option<f64>,
    pub decimal_places: Option<u32>,
    pub raw_value: String,
    pub numeric_raw_value: Option<f64>,
    pub converted_numeric: Option<f64>,
    pub converted_display: Option<String>,
    pub scale_matched: Option<bool>,
    pub qc_sample_pattern: Option<String>,
    pub sample_pattern_matched: Option<bool>,
    pub matched_chains: Vec<DryRunMatchedChainDto>,
}

// =============================================================================
// Row Models (manual sqlx::FromRow)
// =============================================================================

struct LisMapRow {
    id: Uuid,
    tenant_id: Uuid,
    equipment_id: Uuid,
    equipment_code: String,
    equipment_name: String,
    lis_test_code: String,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    test_data_type: String,
    test_unit: Option<String>,
    ref_range_json: serde_json::Value,
    semi_quant_scale_json: Option<serde_json::Value>,
    qc_sample_pattern: Option<String>,
    conversion_factor: f64,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl<'r> FromRow<'r, PgRow> for LisMapRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            equipment_id: row.try_get("equipment_id")?,
            equipment_code: row.try_get("equipment_code")?,
            equipment_name: row.try_get("equipment_name")?,
            lis_test_code: row.try_get("lis_test_code")?,
            test_id: row.try_get("test_id")?,
            test_code: row.try_get("test_code")?,
            test_name: row.try_get("test_name")?,
            test_data_type: row.try_get("test_data_type")?,
            test_unit: row.try_get("test_unit")?,
            ref_range_json: row.try_get("ref_range_json")?,
            semi_quant_scale_json: row.try_get("semi_quant_scale_json")?,
            qc_sample_pattern: row.try_get("qc_sample_pattern")?,
            conversion_factor: row.try_get("conversion_factor")?,
            is_active: row.try_get("is_active")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

impl LisMapRow {
    fn decimal_places(&self) -> u32 {
        self.ref_range_json
            .get("decimal_places")
            .and_then(|v| v.as_u64())
            .map(|v| (v as u32).min(6))
            .unwrap_or(2)
    }

    fn into_dto(self) -> LisDeviceTestMapDto {
        let decimal_places = self.decimal_places();
        LisDeviceTestMapDto {
            id: self.id,
            tenant_id: self.tenant_id,
            equipment_id: self.equipment_id,
            equipment_code: self.equipment_code,
            equipment_name: self.equipment_name,
            lis_test_code: self.lis_test_code,
            test_id: self.test_id,
            test_code: self.test_code,
            test_name: self.test_name,
            test_data_type: self.test_data_type,
            test_unit: self.test_unit,
            decimal_places,
            qc_sample_pattern: self.qc_sample_pattern,
            conversion_factor: self.conversion_factor,
            is_active: self.is_active,
            created_at: self.created_at,
            updated_at: self.updated_at,
        }
    }
}

struct LisUnmappedRow {
    id: Uuid,
    tenant_id: Uuid,
    equipment_id: Uuid,
    equipment_code: String,
    equipment_name: String,
    unmapped_code: Option<String>,
    raw_payload: String,
    parse_status: String,
    already_mapped: bool,
    ingested_at: DateTime<Utc>,
    reprocessed_at: Option<DateTime<Utc>>,
}

impl<'r> FromRow<'r, PgRow> for LisUnmappedRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            equipment_id: row.try_get("equipment_id")?,
            equipment_code: row.try_get("equipment_code")?,
            equipment_name: row.try_get("equipment_name")?,
            unmapped_code: row.try_get("unmapped_code")?,
            raw_payload: row.try_get("raw_payload")?,
            parse_status: row.try_get("parse_status")?,
            already_mapped: row.try_get("already_mapped")?,
            ingested_at: row.try_get("ingested_at")?,
            reprocessed_at: row.try_get("reprocessed_at")?,
        })
    }
}

struct DryRunChainRow {
    chain_id: Uuid,
    qc_lot_id: Uuid,
    qc_lot_number: String,
    qc_lot_name: String,
    level_no: i16,
    closed_expiry_date: NaiveDate,
    open_expiry_date: Option<NaiveDate>,
    target_mean: Option<f64>,
    target_sd: Option<f64>,
}

impl<'r> FromRow<'r, PgRow> for DryRunChainRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            chain_id: row.try_get("chain_id")?,
            qc_lot_id: row.try_get("qc_lot_id")?,
            qc_lot_number: row.try_get("qc_lot_number")?,
            qc_lot_name: row.try_get("qc_lot_name")?,
            level_no: row.try_get("level_no")?,
            closed_expiry_date: row.try_get("closed_expiry_date")?,
            open_expiry_date: row.try_get("open_expiry_date")?,
            target_mean: row.try_get("target_mean")?,
            target_sd: row.try_get("target_sd")?,
        })
    }
}

// =============================================================================
// Handlers — LIS Device Test Maps
// =============================================================================

async fn list_lis_maps(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListLisMapsQuery>,
) -> Result<ApiResponse<Vec<LisDeviceTestMapDto>>, ApiError> {
    ensure_lab_read_access(&ctx)?;

    let q_like = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like(s)));

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let rows: Vec<LisMapRow> = sqlx::query_as(
        r#"
        SELECT
            m.id,
            m.tenant_id,
            m.equipment_id,
            e.code AS equipment_code,
            e.name AS equipment_name,
            m.lis_test_code,
            m.test_id,
            t.code AS test_code,
            t.name AS test_name,
            t.data_type AS test_data_type,
            t.unit AS test_unit,
            t.ref_range_json,
            t.semi_quant_scale_json,
            m.qc_sample_pattern,
            m.conversion_factor::DOUBLE PRECISION AS conversion_factor,
            m.is_active,
            m.created_at,
            m.updated_at
        FROM public.lis_device_test_maps m
        JOIN public.equipment e
          ON e.id = m.equipment_id
         AND e.tenant_id = m.tenant_id
         AND NOT e.is_deleted
        JOIN public.test_catalogs t
          ON t.id = m.test_id
         AND t.tenant_id = m.tenant_id
        WHERE m.tenant_id = $1
          AND ($2::UUID IS NULL OR m.equipment_id = $2)
          AND ($3::UUID IS NULL OR m.test_id = $3)
          AND ($4::BOOLEAN IS NULL OR m.is_active = $4)
          AND (
              $5::TEXT IS NULL
              OR m.lis_test_code ILIKE $5 ESCAPE '\'
              OR t.code ILIKE $5 ESCAPE '\'
              OR t.name ILIKE $5 ESCAPE '\'
              OR e.code ILIKE $5 ESCAPE '\'
              OR e.name ILIKE $5 ESCAPE '\'
          )
        ORDER BY e.code ASC, m.lis_test_code ASC
        LIMIT 500
        "#,
    )
    .bind(tenant_id)
    .bind(query.equipment_id)
    .bind(query.test_id)
    .bind(query.is_active)
    .bind(q_like.as_deref())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, "mod003_lis_maps: lỗi list_lis_maps");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;
    Ok(ApiResponse::ok(
        rows.into_iter().map(LisMapRow::into_dto).collect(),
    ))
}

async fn create_lis_map(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateLisMapRequest>,
) -> Result<(StatusCode, ApiResponse<LisDeviceTestMapDto>), ApiError> {
    require_write(&ctx)?;
    require_flag(&ctx, PermissionFlag::ManageLisBridgeSandbox)?;
    ensure_lab_read_access(&ctx)?;

    let lis_test_code = clean_text("Mã xét nghiệm từ máy (LIS)", &req.lis_test_code, 80)?;
    let qc_sample_pattern = match req.qc_sample_pattern.as_deref() {
        Some(v) if !v.trim().is_empty() => {
            Some(clean_text("Mẫu nhận diện QC", v, 120)?)
        }
        _ => None,
    };
    validate_conversion_factor(req.conversion_factor)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_equipment_and_test_exist(&mut tx, tenant_id, req.equipment_id, req.test_id).await?;

    let inserted_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO public.lis_device_test_maps (
            tenant_id, equipment_id, lis_test_code, test_id,
            qc_sample_pattern, conversion_factor, is_active
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(req.equipment_id)
    .bind(&lis_test_code)
    .bind(req.test_id)
    .bind(qc_sample_pattern.as_deref())
    .bind(req.conversion_factor)
    .bind(req.is_active)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    let dto = fetch_lis_map_by_id(&mut tx, tenant_id, inserted_id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy ánh xạ LIS vừa tạo."))?
        .into_dto();

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "LIS_MAP_CREATE".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: serde_json::to_value(&dto).ok(),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(dto)))
}

async fn update_lis_map(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<UpdateLisMapRequest>,
) -> Result<ApiResponse<LisDeviceTestMapDto>, ApiError> {
    require_write(&ctx)?;
    require_flag(&ctx, PermissionFlag::ManageLisBridgeSandbox)?;
    ensure_lab_read_access(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    // Khóa bản ghi FOR UPDATE trước khi cập nhật để chống race condition
    let locked_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.lis_device_test_maps WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, "mod003_lis_maps: lỗi khóa update_lis_map");
        ApiError::database_unavailable()
    })?;
    if locked_id.is_none() {
        return Err(ApiError::not_found("Không tìm thấy cấu hình ánh xạ LIS."));
    }

    let existing = fetch_lis_map_by_id(&mut tx, tenant_id, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy cấu hình ánh xạ LIS."))?;
    let before_dto = existing.into_dto();

    let next_lis_code = match req.lis_test_code.as_deref() {
        Some(v) => clean_text("Mã xét nghiệm từ máy (LIS)", v, 80)?,
        None => before_dto.lis_test_code.clone(),
    };
    let next_test_id = req.test_id.unwrap_or(before_dto.test_id);
    if next_test_id != before_dto.test_id {
        ensure_equipment_and_test_exist(&mut tx, tenant_id, before_dto.equipment_id, next_test_id)
            .await?;
    }

    let next_pattern = match req.qc_sample_pattern {
        Some(Some(v)) if !v.trim().is_empty() => {
            Some(clean_text("Mẫu nhận diện QC", &v, 120)?)
        }
        Some(_) => None,
        None => before_dto.qc_sample_pattern.clone(),
    };
    let next_factor = req.conversion_factor.unwrap_or(before_dto.conversion_factor);
    validate_conversion_factor(next_factor)?;
    let next_active = req.is_active.unwrap_or(before_dto.is_active);

    sqlx::query(
        r#"
        UPDATE public.lis_device_test_maps
        SET lis_test_code = $3,
            test_id = $4,
            qc_sample_pattern = $5,
            conversion_factor = $6,
            is_active = $7,
            updated_at = now()
        WHERE id = $1 AND tenant_id = $2
        "#,
    )
    .bind(id)
    .bind(tenant_id)
    .bind(&next_lis_code)
    .bind(next_test_id)
    .bind(next_pattern.as_deref())
    .bind(next_factor)
    .bind(next_active)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    let after_dto = fetch_lis_map_by_id(&mut tx, tenant_id, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy cấu hình ánh xạ LIS sau cập nhật."))?
        .into_dto();

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "LIS_MAP_UPDATE".to_owned(),
            is_high_risk: false,
            before_json: serde_json::to_value(&before_dto).ok(),
            after_json: serde_json::to_value(&after_dto).ok(),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(after_dto))
}

async fn delete_lis_map(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&ctx)?;
    require_flag(&ctx, PermissionFlag::ManageLisBridgeSandbox)?;
    ensure_lab_read_access(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let locked_id: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.lis_device_test_maps WHERE id = $1 AND tenant_id = $2 FOR UPDATE",
    )
    .bind(id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, "mod003_lis_maps: lỗi khóa delete_lis_map");
        ApiError::database_unavailable()
    })?;
    if locked_id.is_none() {
        return Err(ApiError::not_found("Không tìm thấy cấu hình ánh xạ LIS để xóa."));
    }

    let existing = fetch_lis_map_by_id(&mut tx, tenant_id, id)
        .await?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy cấu hình ánh xạ LIS để xóa."))?;
    let before_dto = existing.into_dto();

    let del_res = sqlx::query("DELETE FROM public.lis_device_test_maps WHERE id = $1 AND tenant_id = $2")
        .bind(id)
        .bind(tenant_id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(map_catalog_write_err)?;
    if del_res.rows_affected() == 0 {
        return Err(ApiError::not_found("Không tìm thấy cấu hình ánh xạ LIS để xóa."));
    }

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "LIS_MAP_DELETE".to_owned(),
            is_high_risk: false,
            before_json: serde_json::to_value(&before_dto).ok(),
            after_json: None,
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({
        "deleted": true,
        "id": id
    })))
}

// =============================================================================
// Handler — Unmapped Inbox
// =============================================================================

async fn list_lis_unmapped(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListLisUnmappedQuery>,
) -> Result<ApiResponse<Vec<LisUnmappedMessageDto>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let only_unresolved = query.only_unresolved.unwrap_or(false);

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let rows: Vec<LisUnmappedRow> = sqlx::query_as(
        r#"
        SELECT
            msg.id,
            msg.tenant_id,
            msg.equipment_id,
            e.code AS equipment_code,
            e.name AS equipment_name,
            msg.unmapped_code,
            msg.raw_payload,
            msg.parse_status,
            EXISTS (
                SELECT 1
                FROM public.lis_device_test_maps m
                WHERE m.tenant_id = msg.tenant_id
                  AND m.equipment_id = msg.equipment_id
                  AND m.is_active = true
                  AND msg.unmapped_code IS NOT NULL
                  AND m.lis_test_code = msg.unmapped_code
            ) AS already_mapped,
            msg.ingested_at,
            msg.reprocessed_at
        FROM public.lis_device_messages msg
        JOIN public.equipment e
          ON e.id = msg.equipment_id
         AND e.tenant_id = msg.tenant_id
         AND NOT e.is_deleted
        WHERE msg.tenant_id = $1
          AND msg.parse_status = 'UNMAPPED'
          AND ($2::UUID IS NULL OR msg.equipment_id = $2)
          AND (
              $3::BOOLEAN = false
              OR NOT EXISTS (
                  SELECT 1
                  FROM public.lis_device_test_maps m
                  WHERE m.tenant_id = msg.tenant_id
                    AND m.equipment_id = msg.equipment_id
                    AND m.is_active = true
                    AND msg.unmapped_code IS NOT NULL
                    AND m.lis_test_code = msg.unmapped_code
              )
          )
        ORDER BY msg.ingested_at DESC
        LIMIT 200
        "#,
    )
    .bind(tenant_id)
    .bind(query.equipment_id)
    .bind(only_unresolved)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, "mod003_lis_maps: lỗi list_lis_unmapped");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(|r| LisUnmappedMessageDto {
            id: r.id,
            tenant_id: r.tenant_id,
            equipment_id: r.equipment_id,
            equipment_code: r.equipment_code,
            equipment_name: r.equipment_name,
            unmapped_code: r.unmapped_code,
            raw_payload: r.raw_payload,
            parse_status: r.parse_status,
            already_mapped: r.already_mapped,
            ingested_at: r.ingested_at,
            reprocessed_at: r.reprocessed_at,
        })
        .collect();

    Ok(ApiResponse::ok(items))
}

// =============================================================================
// Handler — Dry-Run Simulation (Read-Only)
// =============================================================================

async fn dry_run_lis_map(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<DryRunLisMapRequest>,
) -> Result<ApiResponse<DryRunLisMapResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;

    let lis_test_code = clean_text("Mã xét nghiệm từ máy (LIS)", &req.lis_test_code, 80)?;
    let raw_value = clean_text("Giá trị thô từ máy", &req.raw_value, 120)?;
    let sample_id = match req.sample_id.as_deref() {
        Some(v) if !v.trim().is_empty() => Some(clean_text("Mã mẫu QC", v, 120)?),
        _ => None,
    };

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let eq_row: Option<(String, String)> = sqlx::query_as(
        "SELECT code, name FROM public.equipment WHERE id = $1 AND tenant_id = $2 AND NOT is_deleted",
    )
    .bind(req.equipment_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let (equipment_code, equipment_name) = eq_row
        .ok_or_else(|| ApiError::not_found("Không tìm thấy thiết bị trong phòng xét nghiệm."))?;

    let map_row: Option<LisMapRow> = sqlx::query_as(
        r#"
        SELECT
            m.id,
            m.tenant_id,
            m.equipment_id,
            e.code AS equipment_code,
            e.name AS equipment_name,
            m.lis_test_code,
            m.test_id,
            t.code AS test_code,
            t.name AS test_name,
            t.data_type AS test_data_type,
            t.unit AS test_unit,
            t.ref_range_json,
            t.semi_quant_scale_json,
            m.qc_sample_pattern,
            m.conversion_factor::DOUBLE PRECISION AS conversion_factor,
            m.is_active,
            m.created_at,
            m.updated_at
        FROM public.lis_device_test_maps m
        JOIN public.equipment e
          ON e.id = m.equipment_id
         AND e.tenant_id = m.tenant_id
        JOIN public.test_catalogs t
          ON t.id = m.test_id
         AND t.tenant_id = m.tenant_id
        WHERE m.tenant_id = $1
          AND m.equipment_id = $2
          AND m.lis_test_code = $3
          AND m.is_active = true
        LIMIT 1
        "#,
    )
    .bind(tenant_id)
    .bind(req.equipment_id)
    .bind(&lis_test_code)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, "mod003_lis_maps: lỗi dry_run lookup");
        ApiError::database_unavailable()
    })?;

    let Some(map) = map_row else {
        tx.commit().await?;
        return Ok(ApiResponse::ok(DryRunLisMapResponse {
            matched: false,
            message: format!(
                "Chưa có ánh xạ LIS đang hoạt động cho mã '{}' trên thiết bị {} ({}).",
                lis_test_code, equipment_code, equipment_name
            ),
            map_id: None,
            equipment_id: req.equipment_id,
            equipment_code,
            equipment_name,
            lis_test_code,
            test_id: None,
            test_code: None,
            test_name: None,
            test_data_type: None,
            test_unit: None,
            conversion_factor: None,
            decimal_places: None,
            raw_value,
            numeric_raw_value: None,
            converted_numeric: None,
            converted_display: None,
            scale_matched: None,
            qc_sample_pattern: None,
            sample_pattern_matched: None,
            matched_chains: Vec::new(),
        }));
    };

    let decimal_places = map.decimal_places();
    let sample_pattern_matched = match (map.qc_sample_pattern.as_deref(), sample_id.as_deref()) {
        (Some(pattern), Some(sid)) => Some(wildcard_matches(pattern, sid)),
        (None, Some(_)) => Some(true),
        _ => None,
    };

    let mut numeric_raw_value: Option<f64> = None;
    let mut converted_numeric: Option<f64> = None;
    let mut converted_display: Option<String> = None;
    let mut scale_matched: Option<bool> = None;
    let message: String;

    if map.test_data_type == "QUANT" {
        match parse_clinical_number(&raw_value) {
            Some(num) => {
                numeric_raw_value = Some(num);
                let converted = round_n(num * map.conversion_factor, decimal_places);
                if !converted.is_finite() {
                    return Err(ApiError::validation(
                        "Giá trị sau nhân hệ số chuyển đổi vượt giới hạn số học hợp lệ.",
                    ));
                }
                converted_numeric = Some(converted);
                let formatted = format!("{:.*}", decimal_places as usize, converted);
                converted_display = Some(match map.test_unit.as_deref() {
                    Some(u) if !u.trim().is_empty() => format!("{} {}", formatted, u.trim()),
                    _ => formatted,
                });
                message = format!(
                    "Khớp ánh xạ '{}' -> {} ({}): chuyển đổi thành công với hệ số ×{}.",
                    lis_test_code, map.test_code, map.test_name, map.conversion_factor
                );
            }
            None => {
                message = format!(
                    "Khớp ánh xạ '{}' -> {} ({}), nhưng giá trị thô '{}' không phải số hợp lệ cho xét nghiệm định lượng.",
                    lis_test_code, map.test_code, map.test_name, raw_value
                );
            }
        }
    } else {
        converted_display = Some(raw_value.clone());
        if map.test_data_type == "SEMI_QUANT"
            && let Some(scale) = &map.semi_quant_scale_json
            && let Some(levels) = scale.get("levels").and_then(|v| v.as_array())
        {
            let matched_level = levels.iter().any(|lvl| {
                lvl.as_str()
                    .map(|s| s.trim().eq_ignore_ascii_case(raw_value.trim()))
                    .unwrap_or(false)
            });
            scale_matched = Some(matched_level);
        }
        message = format!(
            "Khớp ánh xạ '{}' -> {} ({}, kiểu {}): giữ nguyên giá trị '{}'.",
            lis_test_code, map.test_code, map.test_name, map.test_data_type, raw_value
        );
    }

    let chain_rows: Vec<DryRunChainRow> = sqlx::query_as(
        r#"
        SELECT
            c.id AS chain_id,
            c.qc_lot_id,
            l.lot_number AS qc_lot_number,
            l.name AS qc_lot_name,
            c.level_no,
            l.closed_expiry_date,
            l.open_expiry_date,
            cl.target_mean::DOUBLE PRECISION AS target_mean,
            cl.target_sd::DOUBLE PRECISION AS target_sd
        FROM public.iqc_chains c
        JOIN public.qc_lots l
          ON l.id = c.qc_lot_id
         AND l.tenant_id = c.tenant_id
        LEFT JOIN LATERAL (
            SELECT lim.target_mean, lim.target_sd
            FROM public.iqc_control_limits lim
            WHERE lim.tenant_id = c.tenant_id
              AND lim.chain_id = c.id
              AND lim.superseded_by_id IS NULL
            ORDER BY (lim.effective_to IS NULL) DESC, lim.effective_from DESC, lim.created_at DESC
            LIMIT 1
        ) cl ON true
        WHERE c.tenant_id = $1
          AND c.equipment_id = $2
          AND c.test_id = $3
          AND c.is_active = true
          AND c.is_deleted = false
          AND l.is_deleted = false
          AND l.is_active = true
        ORDER BY c.level_no ASC, l.lot_number ASC
        LIMIT 20
        "#,
    )
    .bind(tenant_id)
    .bind(req.equipment_id)
    .bind(map.test_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, "mod003_lis_maps: lỗi dry_run chains");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let today = vietnam_today();
    let matched_chains: Vec<DryRunMatchedChainDto> = chain_rows
        .into_iter()
        .map(|row| {
            let effective_exp = match row.open_expiry_date {
                Some(oe) if oe < row.closed_expiry_date => oe,
                _ => row.closed_expiry_date,
            };
            let is_lot_expired = effective_exp < today;
            let preview_z_score = match (converted_numeric, row.target_mean, row.target_sd) {
                (Some(val), Some(mean), Some(sd)) if sd > 0.0 => {
                    let z = (val - mean) / sd;
                    z.is_finite().then(|| round_n(z, 3))
                }
                _ => None,
            };
            DryRunMatchedChainDto {
                chain_id: row.chain_id,
                qc_lot_id: row.qc_lot_id,
                qc_lot_number: row.qc_lot_number,
                qc_lot_name: row.qc_lot_name,
                level_no: row.level_no,
                is_lot_expired,
                target_mean: row.target_mean,
                target_sd: row.target_sd,
                preview_z_score,
            }
        })
        .collect();

    Ok(ApiResponse::ok(DryRunLisMapResponse {
        matched: true,
        message,
        map_id: Some(map.id),
        equipment_id: map.equipment_id,
        equipment_code: map.equipment_code,
        equipment_name: map.equipment_name,
        lis_test_code: map.lis_test_code,
        test_id: Some(map.test_id),
        test_code: Some(map.test_code),
        test_name: Some(map.test_name),
        test_data_type: Some(map.test_data_type),
        test_unit: map.test_unit,
        conversion_factor: Some(map.conversion_factor),
        decimal_places: Some(decimal_places),
        raw_value,
        numeric_raw_value,
        converted_numeric,
        converted_display,
        scale_matched,
        qc_sample_pattern: map.qc_sample_pattern,
        sample_pattern_matched,
        matched_chains,
    }))
}

// =============================================================================
// Helpers
// =============================================================================

async fn fetch_lis_map_by_id(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    id: Uuid,
) -> Result<Option<LisMapRow>, ApiError> {
    sqlx::query_as(
        r#"
        SELECT
            m.id,
            m.tenant_id,
            m.equipment_id,
            e.code AS equipment_code,
            e.name AS equipment_name,
            m.lis_test_code,
            m.test_id,
            t.code AS test_code,
            t.name AS test_name,
            t.data_type AS test_data_type,
            t.unit AS test_unit,
            t.ref_range_json,
            t.semi_quant_scale_json,
            m.qc_sample_pattern,
            m.conversion_factor::DOUBLE PRECISION AS conversion_factor,
            m.is_active,
            m.created_at,
            m.updated_at
        FROM public.lis_device_test_maps m
        JOIN public.equipment e
          ON e.id = m.equipment_id
         AND e.tenant_id = m.tenant_id
         AND NOT e.is_deleted
        JOIN public.test_catalogs t
          ON t.id = m.test_id
         AND t.tenant_id = m.tenant_id
        WHERE m.id = $1 AND m.tenant_id = $2
        "#,
    )
    .bind(id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, "mod003_lis_maps: lỗi fetch_lis_map_by_id");
        ApiError::database_unavailable()
    })
}

async fn ensure_equipment_and_test_exist(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    equipment_id: Uuid,
    test_id: Uuid,
) -> Result<(), ApiError> {
    let eq_exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.equipment WHERE id = $1 AND tenant_id = $2 AND NOT is_deleted",
    )
            .bind(equipment_id)
            .bind(tenant_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(|_| ApiError::database_unavailable())?;
    if eq_exists.is_none() {
        return Err(ApiError::not_found(
            "Không tìm thấy thiết bị trong phòng xét nghiệm.",
        ));
    }

    let test_exists: Option<Uuid> =
        sqlx::query_scalar("SELECT id FROM public.test_catalogs WHERE id = $1 AND tenant_id = $2")
            .bind(test_id)
            .bind(tenant_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(|_| ApiError::database_unavailable())?;
    if test_exists.is_none() {
        return Err(ApiError::not_found(
            "Không tìm thấy xét nghiệm trong danh mục phòng xét nghiệm.",
        ));
    }
    Ok(())
}

fn validate_conversion_factor(factor: f64) -> Result<(), ApiError> {
    if !factor.is_finite() || factor <= 0.0 || factor > 1_000_000.0 {
        return Err(ApiError::validation(
            "Hệ số chuyển đổi đơn vị (`conversion_factor`) phải là số dương hợp lệ (> 0 và ≤ 1.000.000).",
        ));
    }
    Ok(())
}

fn parse_clinical_number(raw: &str) -> Option<f64> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let normalized = if !trimmed.contains('.') && trimmed.matches(',').count() == 1 {
        trimmed.replace(',', ".")
    } else {
        trimmed.to_string()
    };
    let parsed = normalized.parse::<f64>().ok()?;
    parsed.is_finite().then_some(parsed)
}

/// Khớp mẫu nhận diện mẫu QC dạng ký tự đại diện `*` và `?` (hỗ trợ nhiều mẫu cách nhau bằng dấu phẩy,
/// không phân biệt hoa/thường, an toàn chống ReDoS). Nếu sub-pattern không chứa `*`/`?` sẽ khớp chuỗi con.
fn wildcard_matches(pattern: &str, text: &str) -> bool {
    let trimmed = pattern.trim();
    if trimmed.is_empty() {
        return true;
    }
    let parts: Vec<&str> = trimmed
        .split(',')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    if parts.is_empty() {
        return true;
    }
    parts.into_iter().any(|sub| wildcard_matches_single(sub, text))
}

fn wildcard_matches_single(pattern: &str, text: &str) -> bool {
    let p_str = pattern.trim().to_ascii_lowercase();
    let t_str = text.trim().to_ascii_lowercase();
    if p_str.is_empty() {
        return true;
    }
    if !p_str.contains('*') && !p_str.contains('?') {
        return t_str.contains(&p_str);
    }

    let p: Vec<char> = p_str.chars().collect();
    let t: Vec<char> = t_str.chars().collect();
    let (mut pi, mut ti) = (0usize, 0usize);
    let mut star_idx: Option<usize> = None;
    let mut match_idx = 0usize;

    while ti < t.len() {
        if pi < p.len() && (p[pi] == '?' || p[pi] == t[ti]) {
            pi += 1;
            ti += 1;
        } else if pi < p.len() && p[pi] == '*' {
            star_idx = Some(pi);
            match_idx = ti;
            pi += 1;
        } else if let Some(si) = star_idx {
            pi = si + 1;
            match_idx += 1;
            ti = match_idx;
        } else {
            return false;
        }
    }
    while pi < p.len() && p[pi] == '*' {
        pi += 1;
    }
    pi == p.len()
}

#[cfg(test)]
mod tests {
    use super::{parse_clinical_number, wildcard_matches};

    #[test]
    fn wildcard_pattern_works() {
        assert!(wildcard_matches("QC*", "QC-L1-001"));
        assert!(wildcard_matches("*L2*", "ctrl_l2_morning"));
        assert!(!wildcard_matches("QC-L1-*", "QC-L2-001"));
        assert!(wildcard_matches("QC", "SAMPLE_QC_01"));
        assert!(wildcard_matches("QC*, CTRL-*", "CTRL-L1-02"));
        assert!(wildcard_matches("QC*, CTRL-*", "QC-L1-01"));
        assert!(!wildcard_matches("QC*, CTRL-*", "PATIENT-001"));
    }

    #[test]
    fn parse_clinical_number_accepts_dot_and_comma() {
        assert_eq!(parse_clinical_number("5.50"), Some(5.5));
        assert_eq!(parse_clinical_number("99,1"), Some(99.1));
        assert_eq!(parse_clinical_number("POS 2+"), None);
    }
}
