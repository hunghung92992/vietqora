//! Phân hệ `MOD-003-CAT` (`/catalogs`) — Danh mục Xét nghiệm, Lô QC (`[Từ Kho]`),
//! Clone Lô (`%Bias EP26-A`), Chuỗi IQC, Lịch sử Mốc `CLSI C24` Bất biến & Luật Westgard.
//!
//! Quy tắc bảo mật & toàn vẹn (`WEB_SPEC.md v3.0-RS §3.3`, `M04`, `M05`, `M13`):
//! - 100% truy vấn qua [`vietqora_db::TenantTx`] (`SET LOCAL ROLE vietqora_api` + RLS)
//!   kèm `tenant_id = $x` tường minh và kiểm `tenants.enabled_modules` (`MOD-003-CAT` -> `MOD-003`).
//! - Cưỡng chế Zero-PII (`422 PII_REJECTED`) cho mọi đầu vào văn bản và JSONB.
//! - Mốc kiểm soát `iqc_control_limits` bất biến sau khi có điểm `iqc_runs` gắn vào (`409 Conflict` + trigger `M05`).
//! - Khóa `VIEWER` 2 lớp (`403 Forbidden` mọi thao tác ghi và `clone`).
//! - Toàn bộ phép tính `CV%`, `±1/2/3SD`, lọc ngoại lai, thống kê mô tả `CLSI C24` và `%Bias EP26-A`
//!   ủy quyền cho [`vietqora_calc_engine::iqc`].

use std::collections::{HashMap, HashSet};

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch, post};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Days, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_calc_engine::iqc::{bias, descriptive, limits};
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext, WestgardRule};

use crate::auth::require_write;
use crate::routes::auth::extract_client_ip;
use crate::routes::mod014_equipment::{
    deserialize_double_option, ensure_lab_read_access, ensure_module_enabled, ensure_zero_pii_json,
    ensure_zero_pii_text, escape_like, vietnam_today,
};
use crate::state::AppState;

const ALLOWED_DATA_TYPES: [&str; 3] = ["QUANT", "SEMI_QUANT", "QUAL"];
const ALLOWED_TEA_SOURCES: [&str; 5] = ["CLIA", "RICOS", "BV", "LAB", "OTHER"];
const ALLOWED_QC_LEVELS: [&str; 3] = ["L1", "L2", "L3"];
const ALLOWED_LIMIT_SOURCES: [&str; 5] = [
    "LAB_ESTABLISHED",
    "MANUFACTURER",
    "PEER_GROUP",
    "CLONE_EP26A",
    "CLSI_C24_SUGGESTED",
];
const QC_LOT_WARN_DAYS: i64 = 30;

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/catalogs/tests",
            get(list_test_catalogs).post(create_test_catalog),
        )
        .route("/api/v1/catalogs/tests/{id}", patch(update_test_catalog))
        .route(
            "/api/v1/catalogs/qc-lots",
            get(list_qc_lots).post(create_qc_lot),
        )
        .route("/api/v1/catalogs/qc-lots/{id}", patch(update_qc_lot))
        .route("/api/v1/catalogs/qc-lots/{id}/clone", post(clone_qc_lot))
        .route(
            "/api/v1/catalogs/chains",
            get(list_iqc_chains).post(create_iqc_chain),
        )
        .route("/api/v1/catalogs/chains/{id}", patch(update_iqc_chain))
        .route(
            "/api/v1/catalogs/chains/{chain_id}/control-limits",
            get(list_control_limits).post(create_control_limit),
        )
        .route(
            "/api/v1/catalogs/chains/{chain_id}/control-limits/{limit_id}",
            patch(update_control_limit),
        )
        .route(
            "/api/v1/catalogs/chains/{chain_id}/westgard-config",
            get(get_westgard_config).put(upsert_westgard_config),
        )
}

pub(crate) async fn ensure_catalogs_enabled(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
) -> Result<(), ApiError> {
    ensure_module_enabled(tx, ctx, "MOD-003-CAT").await
}

fn round_n(val: f64, decimals: u32) -> f64 {
    if !val.is_finite() {
        return val;
    }
    let factor = 10_f64.powi(decimals.min(6) as i32);
    let scaled = val * factor;
    if !scaled.is_finite() {
        return val;
    }
    scaled.round() / factor
}

// =============================================================================
// DTOs — Test Catalogs
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ListTestsQuery {
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub data_type: Option<String>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct TestCatalogDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub code: String,
    pub name: String,
    pub department: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub tea_percent: Option<f64>,
    pub tea_source: Option<String>,
    pub decimal_places: i32,
    pub ref_range_json: serde_json::Value,
    pub semi_quant_scale_json: Option<serde_json::Value>,
    pub is_active: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateTestCatalogRequest {
    pub code: String,
    pub name: String,
    #[serde(default = "default_department")]
    pub department: String,
    #[serde(default = "default_data_type")]
    pub data_type: String,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub tea_percent: Option<f64>,
    #[serde(default)]
    pub tea_source: Option<String>,
    #[serde(default)]
    pub decimal_places: Option<i32>,
    #[serde(default)]
    pub ref_range_json: Option<serde_json::Value>,
    #[serde(default)]
    pub semi_quant_scale_json: Option<serde_json::Value>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateTestCatalogRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub data_type: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub unit: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub tea_percent: Option<Option<f64>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub tea_source: Option<Option<String>>,
    #[serde(default)]
    pub decimal_places: Option<i32>,
    #[serde(default)]
    pub ref_range_json: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub semi_quant_scale_json: Option<Option<serde_json::Value>>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

fn default_department() -> String {
    "BIOCHEMISTRY".to_string()
}

fn default_data_type() -> String {
    "QUANT".to_string()
}

fn default_true() -> bool {
    true
}

// =============================================================================
// DTOs — QC Lots & Clone EP26-A
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ListQcLotsQuery {
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub from_inventory: Option<bool>,
    #[serde(default)]
    pub expiry_state: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct QcLotDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub inventory_lot_id: Option<Uuid>,
    pub from_inventory: bool,
    pub inventory_qty_on_hand: Option<f64>,
    pub inventory_qc_status: Option<String>,
    pub lot_number: String,
    pub name: String,
    pub department: String,
    pub manufacturer: Option<String>,
    pub level: String,
    pub closed_expiry_date: NaiveDate,
    pub open_date: Option<NaiveDate>,
    pub open_expiry_date: Option<NaiveDate>,
    pub effective_expiry_date: NaiveDate,
    pub days_until_expiry: i64,
    pub expiry_status: &'static str,
    pub is_expired: bool,
    pub is_active: bool,
    pub chains_count: i64,
    pub version: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateQcLotRequest {
    #[serde(default)]
    pub inventory_lot_id: Option<Uuid>,
    pub lot_number: String,
    pub name: String,
    #[serde(default = "default_department")]
    pub department: String,
    #[serde(default)]
    pub manufacturer: Option<String>,
    pub level: String,
    pub closed_expiry_date: NaiveDate,
    #[serde(default)]
    pub open_date: Option<NaiveDate>,
    #[serde(default)]
    pub open_expiry_date: Option<NaiveDate>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateQcLotRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub manufacturer: Option<Option<String>>,
    #[serde(default)]
    pub level: Option<String>,
    #[serde(default)]
    pub closed_expiry_date: Option<NaiveDate>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub open_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub open_expiry_date: Option<Option<NaiveDate>>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct CloneChainTrialInput {
    pub source_chain_id: Uuid,
    pub values: Vec<f64>,
    #[serde(default = "default_true")]
    pub filter_outliers_3sd: bool,
    #[serde(default = "default_true")]
    pub create_draft_limit: bool,
}

#[derive(Debug, Deserialize)]
pub struct CloneQcLotRequest {
    pub new_lot_number: String,
    #[serde(default)]
    pub new_name: Option<String>,
    pub closed_expiry_date: NaiveDate,
    #[serde(default)]
    pub open_date: Option<NaiveDate>,
    #[serde(default)]
    pub open_expiry_date: Option<NaiveDate>,
    #[serde(default)]
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub inventory_lot_id: Option<Uuid>,
    #[serde(default = "default_true")]
    pub copy_chains: bool,
    #[serde(default = "default_true")]
    pub copy_westgard_configs: bool,
    #[serde(default)]
    pub trial_runs: Vec<CloneChainTrialInput>,
}

#[derive(Debug, Serialize)]
pub struct CloneChainEp26aSummary {
    pub source_chain_id: Uuid,
    pub new_chain_id: Uuid,
    pub test_code: String,
    pub test_name: String,
    pub old_mean: Option<f64>,
    pub new_mean: Option<f64>,
    pub new_sd: Option<f64>,
    pub new_cv_pct: Option<f64>,
    pub n_input: usize,
    pub n_used: usize,
    pub outliers_removed: usize,
    pub bias_abs: Option<f64>,
    pub bias_pct: Option<f64>,
    pub low_n_warning: bool,
    pub created_limit_id: Option<Uuid>,
}

#[derive(Debug, Serialize)]
pub struct CloneQcLotResponse {
    pub new_lot: QcLotDto,
    pub cloned_chains_count: usize,
    pub cloned_westgard_count: usize,
    pub ep26a_summaries: Vec<CloneChainEp26aSummary>,
}

// =============================================================================
// DTOs — IQC Chains, CLSI C24 Control Limits, Westgard Configs
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ListChainsQuery {
    #[serde(default)]
    pub qc_lot_id: Option<Uuid>,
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
pub struct ActiveControlLimitSummary {
    pub id: Uuid,
    pub effective_from: NaiveDate,
    pub effective_to: Option<NaiveDate>,
    pub target_mean: f64,
    pub target_sd: f64,
    pub cv_pct: Option<f64>,
    pub lower_2sd: f64,
    pub upper_2sd: f64,
    pub lower_3sd: f64,
    pub upper_3sd: f64,
    pub source_type: String,
    pub in_use_runs_count: i64,
    pub is_locked_by_runs: bool,
}

#[derive(Debug, Serialize)]
pub struct IqcChainDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub equipment_id: Uuid,
    pub equipment_code: String,
    pub equipment_name: String,
    pub test_id: Uuid,
    pub test_code: String,
    pub test_name: String,
    pub data_type: String,
    pub unit: Option<String>,
    pub tea_percent: Option<f64>,
    pub decimal_places: i32,
    pub semi_quant_scale_json: Option<serde_json::Value>,
    pub qc_lot_id: Uuid,
    pub lot_number: String,
    pub level_no: i16,
    pub method_name: Option<String>,
    pub is_active: bool,
    pub active_limit: Option<ActiveControlLimitSummary>,
    pub westgard_rules_count: usize,
    pub across_level_enabled: bool,
    pub auto_sigma_mode: bool,
    pub version: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateIqcChainRequest {
    pub equipment_id: Uuid,
    #[serde(alias = "test_catalog_id")]
    pub test_id: Uuid,
    pub qc_lot_id: Uuid,
    #[serde(default)]
    pub level_no: Option<i16>,
    #[serde(default)]
    pub method_name: Option<String>,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpdateIqcChainRequest {
    #[serde(default)]
    pub level_no: Option<i16>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub method_name: Option<Option<String>>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

#[derive(Debug, Serialize)]
pub struct ControlLimitDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub chain_id: Uuid,
    pub effective_from: NaiveDate,
    pub effective_to: Option<NaiveDate>,
    pub target_mean: f64,
    pub target_sd: f64,
    pub cv_pct: Option<f64>,
    pub lower_1sd: f64,
    pub upper_1sd: f64,
    pub lower_2sd: f64,
    pub upper_2sd: f64,
    pub lower_3sd: f64,
    pub upper_3sd: f64,
    pub source_type: String,
    pub superseded_by_id: Option<Uuid>,
    pub in_use_runs_count: i64,
    pub is_locked_by_runs: bool,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct ClsiC24SuggestionDto {
    pub n_points: usize,
    pub min_recommended_n: usize,
    pub suggested_mean: Option<f64>,
    pub suggested_sd: Option<f64>,
    pub suggested_cv_pct: Option<f64>,
    pub low_n_warning: bool,
    pub ready: bool,
}

#[derive(Debug, Serialize)]
pub struct ControlLimitsListResponse {
    pub chain_id: Uuid,
    pub items: Vec<ControlLimitDto>,
    pub clsi_c24_suggestion: ClsiC24SuggestionDto,
}

#[derive(Debug, Deserialize)]
pub struct CreateControlLimitRequest {
    pub effective_from: NaiveDate,
    #[serde(default)]
    pub effective_to: Option<NaiveDate>,
    pub target_mean: f64,
    pub target_sd: f64,
    #[serde(default = "default_limit_source")]
    pub source_type: String,
}

fn default_limit_source() -> String {
    "LAB_ESTABLISHED".to_string()
}

#[derive(Debug, Deserialize)]
pub struct UpdateControlLimitRequest {
    #[serde(default)]
    pub effective_from: Option<NaiveDate>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub effective_to: Option<Option<NaiveDate>>,
    #[serde(default)]
    pub target_mean: Option<f64>,
    #[serde(default)]
    pub target_sd: Option<f64>,
    #[serde(default)]
    pub source_type: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct WestgardConfigDto {
    pub id: Option<Uuid>,
    pub chain_id: Uuid,
    pub enabled_rules: Vec<WestgardRule>,
    pub across_level_enabled: bool,
    pub reset_on_lot_change: bool,
    pub auto_sigma_mode: bool,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct UpsertWestgardConfigRequest {
    pub enabled_rules: Vec<WestgardRule>,
    #[serde(default = "default_true")]
    pub across_level_enabled: bool,
    #[serde(default = "default_true")]
    pub reset_on_lot_change: bool,
    #[serde(default)]
    pub auto_sigma_mode: bool,
}

// =============================================================================
// Internal SQL Rows (manual FromRow)
// =============================================================================

struct TestRow {
    id: Uuid,
    tenant_id: Uuid,
    code: String,
    name: String,
    department: String,
    data_type: String,
    unit: Option<String>,
    tea_percent: Option<f64>,
    ref_range_json: serde_json::Value,
    semi_quant_scale_json: Option<serde_json::Value>,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl<'r> FromRow<'r, PgRow> for TestRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            code: row.try_get("code")?,
            name: row.try_get("name")?,
            department: row.try_get("department")?,
            data_type: row.try_get("data_type")?,
            unit: row.try_get("unit")?,
            tea_percent: row.try_get("tea_percent")?,
            ref_range_json: row.try_get("ref_range_json")?,
            semi_quant_scale_json: row.try_get("semi_quant_scale_json")?,
            is_active: row.try_get("is_active")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

struct QcLotJoinedRow {
    id: Uuid,
    tenant_id: Uuid,
    inventory_lot_id: Option<Uuid>,
    inventory_qty_on_hand: Option<f64>,
    inventory_qc_status: Option<String>,
    lot_number: String,
    name: String,
    department: String,
    manufacturer: Option<String>,
    level: String,
    closed_expiry_date: NaiveDate,
    open_date: Option<NaiveDate>,
    open_expiry_date: Option<NaiveDate>,
    is_active: bool,
    chains_count: i64,
    version: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl<'r> FromRow<'r, PgRow> for QcLotJoinedRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            inventory_lot_id: row.try_get("inventory_lot_id")?,
            inventory_qty_on_hand: row.try_get("inventory_qty_on_hand")?,
            inventory_qc_status: row.try_get("inventory_qc_status")?,
            lot_number: row.try_get("lot_number")?,
            name: row.try_get("name")?,
            department: row.try_get("department")?,
            manufacturer: row.try_get("manufacturer")?,
            level: row.try_get("level")?,
            closed_expiry_date: row.try_get("closed_expiry_date")?,
            open_date: row.try_get("open_date")?,
            open_expiry_date: row.try_get("open_expiry_date")?,
            is_active: row.try_get("is_active")?,
            chains_count: row.try_get("chains_count")?,
            version: row.try_get("version")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

struct ChainJoinedRow {
    id: Uuid,
    tenant_id: Uuid,
    equipment_id: Uuid,
    equipment_code: String,
    equipment_name: String,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    data_type: String,
    unit: Option<String>,
    tea_percent: Option<f64>,
    ref_range_json: serde_json::Value,
    semi_quant_scale_json: Option<serde_json::Value>,
    qc_lot_id: Uuid,
    lot_number: String,
    level_no: i16,
    method_name: Option<String>,
    is_active: bool,
    version: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl<'r> FromRow<'r, PgRow> for ChainJoinedRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            equipment_id: row.try_get("equipment_id")?,
            equipment_code: row.try_get("equipment_code")?,
            equipment_name: row.try_get("equipment_name")?,
            test_id: row.try_get("test_id")?,
            test_code: row.try_get("test_code")?,
            test_name: row.try_get("test_name")?,
            data_type: row.try_get("data_type")?,
            unit: row.try_get("unit")?,
            tea_percent: row.try_get("tea_percent")?,
            ref_range_json: row.try_get("ref_range_json")?,
            semi_quant_scale_json: row.try_get("semi_quant_scale_json")?,
            qc_lot_id: row.try_get("qc_lot_id")?,
            lot_number: row.try_get("lot_number")?,
            level_no: row.try_get("level_no")?,
            method_name: row.try_get("method_name")?,
            is_active: row.try_get("is_active")?,
            version: row.try_get("version")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

struct ControlLimitRow {
    id: Uuid,
    tenant_id: Uuid,
    chain_id: Uuid,
    effective_from: NaiveDate,
    effective_to: Option<NaiveDate>,
    target_mean: f64,
    target_sd: f64,
    source_type: String,
    superseded_by_id: Option<Uuid>,
    in_use_runs_count: i64,
    created_by: Option<Uuid>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl<'r> FromRow<'r, PgRow> for ControlLimitRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            chain_id: row.try_get("chain_id")?,
            effective_from: row.try_get("effective_from")?,
            effective_to: row.try_get("effective_to")?,
            target_mean: row.try_get("target_mean")?,
            target_sd: row.try_get("target_sd")?,
            source_type: row.try_get("source_type")?,
            superseded_by_id: row.try_get("superseded_by_id")?,
            in_use_runs_count: row.try_get("in_use_runs_count")?,
            created_by: row.try_get("created_by")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

// =============================================================================
// 1. Test Catalogs (`GET/POST/PATCH /api/v1/catalogs/tests`)
// =============================================================================

async fn list_test_catalogs(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListTestsQuery>,
) -> Result<ApiResponse<Vec<TestCatalogDto>>, ApiError> {
    ensure_lab_read_access(&ctx)?;

    let dept_filter = query
        .department
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    let data_type_filter = query
        .data_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_data_type)
        .transpose()?;
    let q_pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like(s)));

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let rows: Vec<TestRow> = sqlx::query_as(
        r#"
        SELECT id, tenant_id, code, name, department, data_type, unit,
               tea_percent, ref_range_json, semi_quant_scale_json,
               is_active, created_at, updated_at
        FROM public.test_catalogs
        WHERE tenant_id = $1
          AND ($2::text IS NULL OR department = $2)
          AND ($3::text IS NULL OR data_type = $3)
          AND ($4::bool IS NULL OR is_active = $4)
          AND ($5::text IS NULL OR code ILIKE $5 ESCAPE '\' OR name ILIKE $5 ESCAPE '\')
        ORDER BY is_active DESC, department ASC, code ASC
        LIMIT 500
        "#,
    )
    .bind(tenant_id)
    .bind(dept_filter)
    .bind(data_type_filter)
    .bind(query.is_active)
    .bind(q_pattern)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "mod003_catalogs: lỗi tải test_catalogs");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    Ok(ApiResponse::ok(
        rows.into_iter().map(build_test_dto).collect(),
    ))
}

async fn create_test_catalog(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateTestCatalogRequest>,
) -> Result<(StatusCode, ApiResponse<TestCatalogDto>), ApiError> {
    require_write(&ctx)?;

    let code = validate_code(&req.code, "Mã xét nghiệm", 32)?.to_ascii_uppercase();
    let name = validate_text(&req.name, "Tên xét nghiệm", 200)?;
    let department = validate_text(&req.department, "Khoa / Bộ phận", 64)?.to_ascii_uppercase();
    let data_type = normalize_data_type(&req.data_type)?;
    let unit = normalize_opt_text(req.unit, 32, "Đơn vị đo")?;
    let tea_percent = validate_tea_percent(req.tea_percent)?;
    let tea_source = req
        .tea_source
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_tea_source)
        .transpose()?;
    let decimal_places = validate_decimal_places(req.decimal_places.unwrap_or(2))?;
    let ref_range_json = build_ref_range_json(
        req.ref_range_json.unwrap_or_else(|| serde_json::json!({})),
        Some(tea_source),
        Some(decimal_places),
    )?;
    let semi_quant_scale_json = validate_semi_quant_scale(&data_type, req.semi_quant_scale_json)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let row: TestRow = sqlx::query_as(
        r#"
        INSERT INTO public.test_catalogs (
            tenant_id, code, name, department, data_type, unit,
            tea_percent, ref_range_json, semi_quant_scale_json, is_active
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING id, tenant_id, code, name, department, data_type, unit,
                  tea_percent, ref_range_json, semi_quant_scale_json,
                  is_active, created_at, updated_at
        "#,
    )
    .bind(tenant_id)
    .bind(&code)
    .bind(&name)
    .bind(&department)
    .bind(&data_type)
    .bind(&unit)
    .bind(tea_percent)
    .bind(&ref_range_json)
    .bind(&semi_quant_scale_json)
    .bind(req.is_active)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "TEST_CATALOG_CREATE".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({
                "test_id": row.id,
                "code": row.code,
                "name": row.name,
                "department": row.department,
                "data_type": row.data_type,
                "unit": row.unit,
                "tea_percent": row.tea_percent,
                "is_active": row.is_active,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok((StatusCode::CREATED, ApiResponse::ok(build_test_dto(row))))
}

async fn update_test_catalog(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(test_id): Path<Uuid>,
    Json(req): Json<UpdateTestCatalogRequest>,
) -> Result<ApiResponse<TestCatalogDto>, ApiError> {
    require_write(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();
    lock_iqc_ops(&mut tx, tenant_id).await?;

    let existing: TestRow = sqlx::query_as(
        r#"
        SELECT id, tenant_id, code, name, department, data_type, unit,
               tea_percent, ref_range_json, semi_quant_scale_json,
               is_active, created_at, updated_at
        FROM public.test_catalogs
        WHERE tenant_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .bind(test_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %test_id, "update_test_catalog: lỗi khóa test");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy xét nghiệm trong danh mục."))?;

    let new_name = match req.name {
        Some(v) => validate_text(&v, "Tên xét nghiệm", 200)?,
        None => existing.name.clone(),
    };
    let new_dept = match req.department {
        Some(v) => validate_text(&v, "Khoa / Bộ phận", 64)?.to_ascii_uppercase(),
        None => existing.department.clone(),
    };
    let new_data_type = match req.data_type {
        Some(v) => normalize_data_type(&v)?,
        None => existing.data_type.clone(),
    };
    if new_data_type != existing.data_type {
        let has_iqc_history: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1
                FROM public.iqc_control_limits l
                JOIN public.iqc_chains c
                  ON c.tenant_id = l.tenant_id AND c.id = l.chain_id
                WHERE c.tenant_id = $1 AND c.test_id = $2
            ) OR EXISTS (
                SELECT 1
                FROM public.iqc_runs r
                WHERE r.tenant_id = $1 AND r.test_id = $2
            )
            "#,
        )
        .bind(tenant_id)
        .bind(test_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, %test_id, "update_test_catalog: lỗi kiểm tra lịch sử IQC");
            ApiError::database_unavailable()
        })?;
        if has_iqc_history {
            return Err(ApiError::conflict(
                "Không thể đổi kiểu dữ liệu xét nghiệm khi đã có mốc mục tiêu hoặc điểm nội kiểm IQC.",
            ));
        }
    }
    let new_unit = match req.unit {
        Some(Some(u)) => normalize_opt_text(Some(u), 32, "Đơn vị đo")?,
        Some(None) => None,
        None => existing.unit.clone(),
    };
    let new_tea = match req.tea_percent {
        Some(Some(t)) => validate_tea_percent(Some(t))?,
        Some(None) => None,
        None => existing.tea_percent,
    };
    let tea_source_opt = match req.tea_source {
        Some(Some(s)) if !s.trim().is_empty() => Some(Some(normalize_tea_source(&s)?)),
        Some(_) => Some(None),
        None => None,
    };
    let dec_opt = req
        .decimal_places
        .map(validate_decimal_places)
        .transpose()?;

    let base_ref = req
        .ref_range_json
        .unwrap_or_else(|| existing.ref_range_json.clone());
    let new_ref_range = build_ref_range_json(base_ref, tea_source_opt, dec_opt)?;

    let new_semi_quant = if new_data_type == "QUANT" {
        if let Some(Some(raw_sq)) = req.semi_quant_scale_json {
            ensure_zero_pii_json(&raw_sq)?;
        }
        None
    } else {
        match req.semi_quant_scale_json {
            Some(v) => validate_semi_quant_scale(&new_data_type, v)?,
            None => existing.semi_quant_scale_json.clone(),
        }
    };
    let new_active = req.is_active.unwrap_or(existing.is_active);

    let updated: TestRow = sqlx::query_as(
        r#"
        UPDATE public.test_catalogs
        SET name = $3,
            department = $4,
            data_type = $5,
            unit = $6,
            tea_percent = $7,
            ref_range_json = $8,
            semi_quant_scale_json = $9,
            is_active = $10
        WHERE tenant_id = $1 AND id = $2
        RETURNING id, tenant_id, code, name, department, data_type, unit,
                  tea_percent, ref_range_json, semi_quant_scale_json,
                  is_active, created_at, updated_at
        "#,
    )
    .bind(tenant_id)
    .bind(test_id)
    .bind(&new_name)
    .bind(&new_dept)
    .bind(&new_data_type)
    .bind(&new_unit)
    .bind(new_tea)
    .bind(&new_ref_range)
    .bind(&new_semi_quant)
    .bind(new_active)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "TEST_CATALOG_UPDATE".to_owned(),
            is_high_risk: false,
            before_json: Some(serde_json::json!({
                "test_id": existing.id,
                "code": existing.code,
                "name": existing.name,
                "department": existing.department,
                "data_type": existing.data_type,
                "unit": existing.unit,
                "tea_percent": existing.tea_percent,
                "ref_range_json": existing.ref_range_json,
                "semi_quant_scale_json": existing.semi_quant_scale_json,
                "is_active": existing.is_active,
            })),
            after_json: Some(serde_json::json!({
                "test_id": updated.id,
                "code": updated.code,
                "name": updated.name,
                "department": updated.department,
                "data_type": updated.data_type,
                "unit": updated.unit,
                "tea_percent": updated.tea_percent,
                "ref_range_json": updated.ref_range_json,
                "semi_quant_scale_json": updated.semi_quant_scale_json,
                "is_active": updated.is_active,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(build_test_dto(updated)))
}

// =============================================================================
// 2. QC Lots (`GET/POST/PATCH /api/v1/catalogs/qc-lots` & `/clone`)
// =============================================================================

async fn list_qc_lots(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListQcLotsQuery>,
) -> Result<ApiResponse<Vec<QcLotDto>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let today = vietnam_today();

    let dept_filter = query
        .department
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);
    let level_filter = query
        .level
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_qc_level)
        .transpose()?;
    let expiry_filter = query
        .expiry_state
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let up = s.to_ascii_uppercase();
            if matches!(up.as_str(), "OK" | "EXPIRING_SOON" | "EXPIRED") {
                Ok(up)
            } else {
                Err(ApiError::validation(
                    "Trạng thái hạn dùng không hợp lệ (OK, EXPIRING_SOON, EXPIRED).",
                ))
            }
        })
        .transpose()?;
    let q_pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like(s)));

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let rows: Vec<QcLotJoinedRow> = sqlx::query_as(
        r#"
        SELECT q.id, q.tenant_id, q.inventory_lot_id,
               il.qty_on_hand::double precision AS inventory_qty_on_hand,
               il.qc_status AS inventory_qc_status,
               q.lot_number, q.name, q.department, q.manufacturer, q.level,
               q.closed_expiry_date, q.open_date, q.open_expiry_date,
               q.is_active, q.version, q.created_at, q.updated_at,
               (
                   SELECT COUNT(*)::bigint
                   FROM public.iqc_chains c
                   WHERE c.tenant_id = q.tenant_id
                     AND c.qc_lot_id = q.id
                     AND NOT c.is_deleted
               ) AS chains_count
        FROM public.qc_lots q
        LEFT JOIN public.inventory_lots il
          ON il.tenant_id = q.tenant_id AND il.id = q.inventory_lot_id
        WHERE q.tenant_id = $1
          AND NOT q.is_deleted
          AND ($2::text IS NULL OR q.department = $2)
          AND ($3::text IS NULL OR q.level = $3)
          AND ($4::bool IS NULL OR q.is_active = $4)
          AND ($5::bool IS NULL OR (q.inventory_lot_id IS NOT NULL) = $5)
          AND ($6::text IS NULL
               OR q.lot_number ILIKE $6 ESCAPE '\'
               OR q.name ILIKE $6 ESCAPE '\'
               OR COALESCE(q.manufacturer, '') ILIKE $6 ESCAPE '\')
          AND (
              $9::text IS NULL
              OR ($9 = 'EXPIRED' AND LEAST(q.closed_expiry_date, COALESCE(q.open_expiry_date, q.closed_expiry_date)) < $7)
              OR ($9 = 'EXPIRING_SOON' AND LEAST(q.closed_expiry_date, COALESCE(q.open_expiry_date, q.closed_expiry_date)) >= $7
                  AND LEAST(q.closed_expiry_date, COALESCE(q.open_expiry_date, q.closed_expiry_date)) <= ($7 + $8))
              OR ($9 = 'OK' AND LEAST(q.closed_expiry_date, COALESCE(q.open_expiry_date, q.closed_expiry_date)) > ($7 + $8))
          )
        ORDER BY q.is_active DESC,
                 LEAST(q.closed_expiry_date, COALESCE(q.open_expiry_date, q.closed_expiry_date)) ASC,
                 q.created_at DESC
        LIMIT 500
        "#,
    )
    .bind(tenant_id)
    .bind(dept_filter)
    .bind(level_filter)
    .bind(query.is_active)
    .bind(query.from_inventory)
    .bind(q_pattern)
    .bind(today)
    .bind(QC_LOT_WARN_DAYS as i32)
    .bind(expiry_filter.as_deref())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "mod003_catalogs: lỗi tải qc_lots");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let dtos: Vec<QcLotDto> = rows
        .into_iter()
        .map(|r| build_qc_lot_dto(r, today))
        .collect();

    Ok(ApiResponse::ok(dtos))
}

async fn create_qc_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateQcLotRequest>,
) -> Result<(StatusCode, ApiResponse<QcLotDto>), ApiError> {
    require_write(&ctx)?;

    let lot_number = validate_code(&req.lot_number, "Số lô QC", 64)?;
    let name = validate_text(&req.name, "Tên lô vật liệu nội kiểm", 200)?;
    let department = validate_text(&req.department, "Khoa / Bộ phận", 64)?.to_ascii_uppercase();
    let manufacturer = normalize_opt_text(req.manufacturer, 200, "Hãng sản xuất")?;
    let level = normalize_qc_level(&req.level)?;
    validate_lot_dates(req.closed_expiry_date, req.open_date, req.open_expiry_date)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    if let Some(inv_lot_id) = req.inventory_lot_id {
        ensure_inventory_lot_exists(&mut tx, tenant_id, inv_lot_id).await?;
    }

    let id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO public.qc_lots (
            tenant_id, inventory_lot_id, lot_number, name, department,
            manufacturer, level, closed_expiry_date, open_date, open_expiry_date, is_active
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(req.inventory_lot_id)
    .bind(&lot_number)
    .bind(&name)
    .bind(&department)
    .bind(&manufacturer)
    .bind(&level)
    .bind(req.closed_expiry_date)
    .bind(req.open_date)
    .bind(req.open_expiry_date)
    .bind(req.is_active)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    let row = fetch_qc_lot_joined(&mut tx, tenant_id, id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "QC_LOT_CREATE".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({
                "qc_lot_id": row.id,
                "inventory_lot_id": row.inventory_lot_id,
                "lot_number": row.lot_number,
                "name": row.name,
                "department": row.department,
                "level": row.level,
                "closed_expiry_date": row.closed_expiry_date,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(build_qc_lot_dto(row, vietnam_today())),
    ))
}

async fn update_qc_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(lot_id): Path<Uuid>,
    Json(req): Json<UpdateQcLotRequest>,
) -> Result<ApiResponse<QcLotDto>, ApiError> {
    require_write(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();
    lock_iqc_ops(&mut tx, tenant_id).await?;

    let existing = fetch_qc_lot_for_update(&mut tx, tenant_id, lot_id).await?;

    let new_name = match req.name {
        Some(v) => validate_text(&v, "Tên lô QC", 200)?,
        None => existing.name.clone(),
    };
    let new_dept = match req.department {
        Some(v) => validate_text(&v, "Khoa / Bộ phận", 64)?.to_ascii_uppercase(),
        None => existing.department.clone(),
    };
    let new_mfr = match req.manufacturer {
        Some(Some(m)) => normalize_opt_text(Some(m), 200, "Hãng sản xuất")?,
        Some(None) => None,
        None => existing.manufacturer.clone(),
    };
    let new_level = match req.level {
        Some(v) => normalize_qc_level(&v)?,
        None => existing.level.clone(),
    };
    let new_closed_exp = req
        .closed_expiry_date
        .unwrap_or(existing.closed_expiry_date);
    let new_open_date = match req.open_date {
        Some(v) => v,
        None => existing.open_date,
    };
    let new_open_exp = match req.open_expiry_date {
        Some(v) => v,
        None => existing.open_expiry_date,
    };
    validate_lot_dates(new_closed_exp, new_open_date, new_open_exp)?;
    let new_active = req.is_active.unwrap_or(existing.is_active);

    sqlx::query(
        r#"
        UPDATE public.qc_lots
        SET name = $3,
            department = $4,
            manufacturer = $5,
            level = $6,
            closed_expiry_date = $7,
            open_date = $8,
            open_expiry_date = $9,
            is_active = $10,
            version = version + 1
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .bind(&new_name)
    .bind(&new_dept)
    .bind(&new_mfr)
    .bind(&new_level)
    .bind(new_closed_exp)
    .bind(new_open_date)
    .bind(new_open_exp)
    .bind(new_active)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    let updated = fetch_qc_lot_joined(&mut tx, tenant_id, lot_id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "QC_LOT_UPDATE".to_owned(),
            is_high_risk: false,
            before_json: Some(serde_json::json!({
                "qc_lot_id": existing.id,
                "name": existing.name,
                "department": existing.department,
                "manufacturer": existing.manufacturer,
                "level": existing.level,
                "closed_expiry_date": existing.closed_expiry_date,
                "open_date": existing.open_date,
                "open_expiry_date": existing.open_expiry_date,
                "is_active": existing.is_active,
            })),
            after_json: Some(serde_json::json!({
                "qc_lot_id": updated.id,
                "name": updated.name,
                "department": updated.department,
                "manufacturer": updated.manufacturer,
                "level": updated.level,
                "closed_expiry_date": updated.closed_expiry_date,
                "open_date": updated.open_date,
                "open_expiry_date": updated.open_expiry_date,
                "is_active": updated.is_active,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(build_qc_lot_dto(updated, vietnam_today())))
}

/// `POST /api/v1/catalogs/qc-lots/{id}/clone` — Clone Lô QC sang Lô mới, kế thừa chuỗi + Westgard
/// và tùy chọn tính kiểm tra chuyển lô `%Bias EP26-A` / lọc ngoại lai 3SD qua `vietqora-calc-engine`.
async fn clone_qc_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(source_lot_id): Path<Uuid>,
    Json(req): Json<CloneQcLotRequest>,
) -> Result<(StatusCode, ApiResponse<CloneQcLotResponse>), ApiError> {
    require_write(&ctx)?;

    let new_lot_number = validate_code(&req.new_lot_number, "Số lô QC mới", 64)?;
    let custom_name = normalize_opt_text(req.new_name, 200, "Tên lô QC mới")?;
    let custom_mfr = normalize_opt_text(req.manufacturer, 200, "Hãng sản xuất")?;
    validate_lot_dates(req.closed_expiry_date, req.open_date, req.open_expiry_date)?;

    if req.trial_runs.len() > 200 {
        return Err(ApiError::validation(
            "Dữ liệu chạy thử chuyển lô tối đa 200 chuỗi trong một lần Clone.",
        ));
    }
    if !req.copy_chains && !req.trial_runs.is_empty() {
        return Err(ApiError::validation(
            "Không thể gửi dữ liệu chạy thử chuyển lô khi đã tắt tùy chọn sao chép chuỗi nội kiểm (`copy_chains = false`).",
        ));
    }

    let mut trial_map: HashMap<Uuid, &CloneChainTrialInput> = HashMap::new();
    for t in &req.trial_runs {
        if t.values.len() < 2 {
            return Err(ApiError::validation(
                "Mỗi chuỗi chạy thử chuyển lô EP26-A cần tối thiểu 2 giá trị hợp lệ.",
            ));
        }
        if t.values.len() > 500 {
            return Err(ApiError::validation(
                "Dữ liệu chạy thử chuyển lô tối đa 500 điểm cho mỗi chuỗi.",
            ));
        }
        for &v in &t.values {
            if !v.is_finite() || v.abs() > 1e12 {
                return Err(ApiError::validation(
                    "Giá trị chạy thử chuyển lô phải là số thực hữu hạn trong khoảng [-10^12, 10^12].",
                ));
            }
        }
        if trial_map.insert(t.source_chain_id, t).is_some() {
            return Err(ApiError::validation(
                "Trùng mã chuỗi nguồn (`source_chain_id`) trong danh sách chạy thử chuyển lô.",
            ));
        }
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let source = fetch_qc_lot_for_update(&mut tx, tenant_id, source_lot_id).await?;
    if source.lot_number.eq_ignore_ascii_case(&new_lot_number) {
        return Err(ApiError::validation(
            "Số lô QC mới phải khác số lô nguồn khi thực hiện Clone Lô.",
        ));
    }

    if let Some(inv_lot_id) = req.inventory_lot_id {
        ensure_inventory_lot_exists(&mut tx, tenant_id, inv_lot_id).await?;
    }

    let final_name = custom_name.unwrap_or_else(|| source.name.clone());
    let final_mfr = custom_mfr.or_else(|| source.manufacturer.clone());

    let new_lot_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO public.qc_lots (
            tenant_id, inventory_lot_id, lot_number, name, department,
            manufacturer, level, closed_expiry_date, open_date, open_expiry_date, is_active
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, true)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(req.inventory_lot_id)
    .bind(&new_lot_number)
    .bind(&final_name)
    .bind(&source.department)
    .bind(&final_mfr)
    .bind(&source.level)
    .bind(req.closed_expiry_date)
    .bind(req.open_date)
    .bind(req.open_expiry_date)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    let mut cloned_chains_count = 0usize;
    let mut cloned_westgard_count = 0usize;
    let mut ep26a_summaries = Vec::new();
    let today = vietnam_today();

    if req.copy_chains {
        type SourceChainRow = (
            Uuid,
            Uuid,
            Uuid,
            i16,
            Option<String>,
            String,
            String,
            String,
        );
        let source_chains: Vec<SourceChainRow> = sqlx::query_as(
            r#"
            SELECT c.id, c.equipment_id, c.test_id, c.level_no, c.method_name,
                   t.code AS test_code, t.name AS test_name, t.data_type
            FROM public.iqc_chains c
            INNER JOIN public.equipment e
              ON e.tenant_id = c.tenant_id AND e.id = c.equipment_id AND NOT e.is_deleted
            INNER JOIN public.test_catalogs t
              ON t.tenant_id = c.tenant_id AND t.id = c.test_id
            WHERE c.tenant_id = $1
              AND c.qc_lot_id = $2
              AND NOT c.is_deleted
              AND c.is_active
            ORDER BY c.created_at ASC
            "#,
        )
        .bind(tenant_id)
        .bind(source_lot_id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, %source_lot_id, "clone_qc_lot: lỗi đọc chuỗi nguồn");
            ApiError::database_unavailable()
        })?;

        // Chặn giả mạo source_chain_id khác lô/khác Lab hoặc áp trial_runs lên xét nghiệm không định lượng
        let chain_data_types: HashMap<Uuid, &str> = source_chains
            .iter()
            .map(|row| (row.0, row.7.as_str()))
            .collect();
        for &req_chain_id in trial_map.keys() {
            match chain_data_types.get(&req_chain_id) {
                None => {
                    return Err(ApiError::validation(
                        "Chuỗi nguồn trong `trial_runs` không thuộc lô QC đang Clone hoặc đã ngừng hoạt động.",
                    ));
                }
                Some(&dt) if dt != "QUANT" => {
                    return Err(ApiError::validation(
                        "Kiểm tra chuyển lô EP26-A (`trial_runs`) chỉ áp dụng cho xét nghiệm định lượng (`QUANT`).",
                    ));
                }
                _ => {}
            }
        }

        for (
            src_chain_id,
            eq_id,
            test_id,
            level_no,
            method_name,
            test_code,
            test_name,
            _data_type,
        ) in source_chains
        {
            let new_chain_id: Uuid = sqlx::query_scalar(
                r#"
                INSERT INTO public.iqc_chains (
                    tenant_id, equipment_id, test_id, qc_lot_id, level_no, method_name, is_active
                )
                VALUES ($1, $2, $3, $4, $5, $6, true)
                RETURNING id
                "#,
            )
            .bind(tenant_id)
            .bind(eq_id)
            .bind(test_id)
            .bind(new_lot_id)
            .bind(level_no)
            .bind(&method_name)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(map_catalog_write_err)?;

            cloned_chains_count += 1;

            if req.copy_westgard_configs {
                type WgRow = (serde_json::Value, bool, bool, bool);
                let wg_opt: Option<WgRow> = sqlx::query_as(
                    r#"
                    SELECT rules_json, across_level_enabled, reset_on_lot_change, auto_sigma_mode
                    FROM public.iqc_westgard_configs
                    WHERE tenant_id = $1 AND chain_id = $2
                    "#,
                )
                .bind(tenant_id)
                .bind(src_chain_id)
                .fetch_optional(tx.tx_mut().as_mut())
                .await
                .map_err(|err| {
                    tracing::error!(error = %err, %tenant_id, %src_chain_id, "clone_qc_lot: lỗi đọc westgard nguồn");
                    ApiError::database_unavailable()
                })?;

                if let Some((rules_json, across, reset_lot, auto_sigma)) = wg_opt {
                    sqlx::query(
                        r#"
                        INSERT INTO public.iqc_westgard_configs (
                            tenant_id, chain_id, rules_json,
                            across_level_enabled, reset_on_lot_change, auto_sigma_mode
                        )
                        VALUES ($1, $2, $3, $4, $5, $6)
                        "#,
                    )
                    .bind(tenant_id)
                    .bind(new_chain_id)
                    .bind(rules_json)
                    .bind(across)
                    .bind(reset_lot)
                    .bind(auto_sigma)
                    .execute(tx.tx_mut().as_mut())
                    .await
                    .map_err(map_catalog_write_err)?;
                    cloned_westgard_count += 1;
                }
            }

            // Nếu người dùng dán dữ liệu chạy thử chuyển lô (EP26-A), lọc ngoại lai & tính Mean/SD/%Bias
            if let Some(trial) = trial_map.get(&src_chain_id) {
                let old_mean: Option<f64> = sqlx::query_scalar(
                    r#"
                    SELECT target_mean
                    FROM public.iqc_control_limits
                    WHERE tenant_id = $1 AND chain_id = $2 AND superseded_by_id IS NULL
                      AND target_mean IS NOT NULL
                    ORDER BY (effective_to IS NULL) DESC, effective_from DESC, created_at DESC
                    LIMIT 1
                    "#,
                )
                .bind(tenant_id)
                .bind(src_chain_id)
                .fetch_optional(tx.tx_mut().as_mut())
                .await
                .map_err(|err| {
                    tracing::error!(error = %err, %tenant_id, %src_chain_id, "clone_qc_lot: lỗi đọc mốc cũ");
                    ApiError::database_unavailable()
                })?;

                let finite_vals: Vec<f64> = trial
                    .values
                    .iter()
                    .copied()
                    .filter(|v| v.is_finite())
                    .collect();
                let n_input = finite_vals.len();

                let (cleaned_vals, outliers_removed) =
                    if trial.filter_outliers_3sd && finite_vals.len() >= 4 {
                        let initial = descriptive::describe(&finite_vals);
                        match (initial.mean, initial.sd) {
                            (Some(m), Some(s)) if m.is_finite() && s.is_finite() && s > 0.0 => {
                                let kept: Vec<f64> = finite_vals
                                    .iter()
                                    .copied()
                                    .filter(|v| (*v - m).abs() <= 3.0 * s)
                                    .collect();
                                let removed = finite_vals.len().saturating_sub(kept.len());
                                (kept, removed)
                            }
                            _ => (finite_vals, 0),
                        }
                    } else {
                        (finite_vals, 0)
                    };

                let stats = descriptive::describe(&cleaned_vals);
                let safe_mean = stats.mean.filter(|v| v.is_finite());
                let safe_sd = stats.sd.filter(|v| v.is_finite() && *v > 0.0);
                let safe_cv = stats.cv_pct.filter(|v| v.is_finite());

                let (bias_abs, bias_pct) = match (safe_mean, old_mean) {
                    (Some(nm), Some(om)) => match bias::bias(nm, Some(om)) {
                        Ok(b) => (
                            b.bias_abs.is_finite().then(|| round_n(b.bias_abs, 4)),
                            b.bias_pct.filter(|p| p.is_finite()).map(|p| round_n(p, 2)),
                        ),
                        Err(_) => (None, None),
                    },
                    _ => (None, None),
                };

                let created_limit_id = match (trial.create_draft_limit, safe_mean, safe_sd) {
                    (true, Some(nm), Some(ns)) => {
                        let stored_mean = round_n(nm, 4);
                        let rounded_sd = round_n(ns, 4);
                        let stored_sd = if rounded_sd > 0.0 && rounded_sd.is_finite() {
                            rounded_sd
                        } else {
                            ns
                        };
                        if !stored_mean.is_finite() || !stored_sd.is_finite() || stored_sd <= 0.0 {
                            None
                        } else {
                            let lim_id: Uuid = sqlx::query_scalar(
                                r#"
                                INSERT INTO public.iqc_control_limits (
                                    tenant_id, chain_id, effective_from, target_mean, target_sd,
                                    source_type, created_by
                                )
                                VALUES ($1, $2, $3, $4, $5, 'CLONE_EP26A', $6)
                                RETURNING id
                                "#,
                            )
                            .bind(tenant_id)
                            .bind(new_chain_id)
                            .bind(today)
                            .bind(stored_mean)
                            .bind(stored_sd)
                            .bind(ctx.user_id)
                            .fetch_one(tx.tx_mut().as_mut())
                            .await
                            .map_err(map_catalog_write_err)?;
                            Some(lim_id)
                        }
                    }
                    _ => None,
                };

                ep26a_summaries.push(CloneChainEp26aSummary {
                    source_chain_id: src_chain_id,
                    new_chain_id,
                    test_code,
                    test_name,
                    old_mean,
                    new_mean: safe_mean.map(|v| round_n(v, 4)),
                    new_sd: safe_sd.map(|v| {
                        let r = round_n(v, 4);
                        if r > 0.0 { r } else { v }
                    }),
                    new_cv_pct: safe_cv.map(|v| round_n(v, 2)),
                    n_input,
                    n_used: stats.n,
                    outliers_removed,
                    bias_abs,
                    bias_pct,
                    low_n_warning: stats.low_n_warning,
                    created_limit_id,
                });
            }
        }
    }

    let new_lot_row = fetch_qc_lot_joined(&mut tx, tenant_id, new_lot_id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "QC_LOT_CLONE".to_owned(),
            is_high_risk: false,
            before_json: Some(serde_json::json!({
                "source_qc_lot_id": source_lot_id,
                "source_lot_number": source.lot_number,
            })),
            after_json: Some(serde_json::json!({
                "new_qc_lot_id": new_lot_id,
                "new_lot_number": new_lot_number,
                "cloned_chains_count": cloned_chains_count,
                "cloned_westgard_count": cloned_westgard_count,
                "ep26a_calculated_chains": ep26a_summaries.len(),
            })),
            reason: Some(format!(
                "Clone Lô QC {} sang {}",
                source.lot_number, new_lot_number
            )),
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(CloneQcLotResponse {
            new_lot: build_qc_lot_dto(new_lot_row, today),
            cloned_chains_count,
            cloned_westgard_count,
            ep26a_summaries,
        }),
    ))
}

// =============================================================================
// 3. IQC Chains (`GET/POST/PATCH /api/v1/catalogs/chains`)
// =============================================================================

async fn list_iqc_chains(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListChainsQuery>,
) -> Result<ApiResponse<Vec<IqcChainDto>>, ApiError> {
    ensure_lab_read_access(&ctx)?;

    let q_pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like(s)));

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let rows: Vec<ChainJoinedRow> = sqlx::query_as(
        r#"
        SELECT c.id, c.tenant_id,
               c.equipment_id, e.code AS equipment_code, e.name AS equipment_name,
               c.test_id, t.code AS test_code, t.name AS test_name,
               t.data_type, t.unit, t.tea_percent, t.ref_range_json, t.semi_quant_scale_json,
               c.qc_lot_id, q.lot_number,
               c.level_no, c.method_name, c.is_active, c.version, c.created_at, c.updated_at
        FROM public.iqc_chains c
        INNER JOIN public.equipment e
          ON e.tenant_id = c.tenant_id AND e.id = c.equipment_id
        INNER JOIN public.test_catalogs t
          ON t.tenant_id = c.tenant_id AND t.id = c.test_id
        INNER JOIN public.qc_lots q
          ON q.tenant_id = c.tenant_id AND q.id = c.qc_lot_id
        WHERE c.tenant_id = $1
          AND NOT c.is_deleted
          AND NOT e.is_deleted
          AND NOT q.is_deleted
          AND ($2::uuid IS NULL OR c.qc_lot_id = $2)
          AND ($3::uuid IS NULL OR c.equipment_id = $3)
          AND ($4::uuid IS NULL OR c.test_id = $4)
          AND ($5::bool IS NULL OR c.is_active = $5)
          AND ($6::text IS NULL
               OR t.code ILIKE $6 ESCAPE '\'
               OR t.name ILIKE $6 ESCAPE '\'
               OR e.code ILIKE $6 ESCAPE '\'
               OR q.lot_number ILIKE $6 ESCAPE '\')
        ORDER BY c.is_active DESC, t.code ASC, c.level_no ASC
        LIMIT 500
        "#,
    )
    .bind(tenant_id)
    .bind(query.qc_lot_id)
    .bind(query.equipment_id)
    .bind(query.test_id)
    .bind(query.is_active)
    .bind(q_pattern)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "mod003_catalogs: lỗi tải iqc_chains");
        ApiError::database_unavailable()
    })?;

    let chain_ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
    let mut active_limits_map: HashMap<Uuid, ActiveControlLimitSummary> = HashMap::new();
    let mut wg_map: HashMap<Uuid, (usize, bool, bool)> = HashMap::new();

    if !chain_ids.is_empty() {
        let lim_rows: Vec<ControlLimitRow> = sqlx::query_as(
            r#"
            SELECT DISTINCT ON (l.chain_id)
                   l.id, l.tenant_id, l.chain_id, l.effective_from, l.effective_to,
                   l.target_mean, l.target_sd, l.source_type, l.superseded_by_id,
                   l.created_by, l.created_at, l.updated_at,
                   (
                       SELECT COUNT(*)::bigint
                       FROM public.iqc_runs r
                       WHERE r.tenant_id = l.tenant_id AND r.control_limit_id = l.id
                   ) AS in_use_runs_count
            FROM public.iqc_control_limits l
            WHERE l.tenant_id = $1 AND l.chain_id = ANY($2) AND l.superseded_by_id IS NULL
              AND l.target_mean IS NOT NULL
            ORDER BY l.chain_id, (l.effective_to IS NULL) DESC, l.effective_from DESC, l.created_at DESC
            "#,
        )
        .bind(tenant_id)
        .bind(&chain_ids)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, "mod003_catalogs: lỗi tải active limits cho chains");
            ApiError::database_unavailable()
        })?;

        for lim in lim_rows {
            let calc = limits::control_limits(lim.target_mean, lim.target_sd).ok();
            active_limits_map.insert(
                lim.chain_id,
                ActiveControlLimitSummary {
                    id: lim.id,
                    effective_from: lim.effective_from,
                    effective_to: lim.effective_to,
                    target_mean: lim.target_mean,
                    target_sd: lim.target_sd,
                    cv_pct: calc.and_then(|c| c.cv_pct).map(|v| round_n(v, 2)),
                    lower_2sd: calc
                        .map(|c| round_n(c.lower_2sd, 4))
                        .unwrap_or(lim.target_mean - 2.0 * lim.target_sd),
                    upper_2sd: calc
                        .map(|c| round_n(c.upper_2sd, 4))
                        .unwrap_or(lim.target_mean + 2.0 * lim.target_sd),
                    lower_3sd: calc
                        .map(|c| round_n(c.lower_3sd, 4))
                        .unwrap_or(lim.target_mean - 3.0 * lim.target_sd),
                    upper_3sd: calc
                        .map(|c| round_n(c.upper_3sd, 4))
                        .unwrap_or(lim.target_mean + 3.0 * lim.target_sd),
                    source_type: lim.source_type,
                    in_use_runs_count: lim.in_use_runs_count,
                    is_locked_by_runs: lim.in_use_runs_count > 0,
                },
            );
        }

        type WgMetaRow = (Uuid, serde_json::Value, bool, bool);
        let wg_rows: Vec<WgMetaRow> = sqlx::query_as(
            r#"
            SELECT chain_id, rules_json, across_level_enabled, auto_sigma_mode
            FROM public.iqc_westgard_configs
            WHERE tenant_id = $1 AND chain_id = ANY($2)
            "#,
        )
        .bind(tenant_id)
        .bind(&chain_ids)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, "mod003_catalogs: lỗi tải westgard configs");
            ApiError::database_unavailable()
        })?;

        for (cid, rules_json, across, auto_sigma) in wg_rows {
            let parsed = extract_westgard_rules(&rules_json);
            wg_map.insert(cid, (parsed.len(), across, auto_sigma));
        }
    }

    tx.commit().await?;

    let dtos: Vec<IqcChainDto> = rows
        .into_iter()
        .map(|r| {
            let active_limit = active_limits_map.remove(&r.id);
            let (wg_cnt, across, auto_sigma) =
                wg_map
                    .get(&r.id)
                    .copied()
                    .unwrap_or((WestgardRule::ALL.len(), true, false));
            build_chain_dto(r, active_limit, wg_cnt, across, auto_sigma)
        })
        .collect();

    Ok(ApiResponse::ok(dtos))
}

async fn create_iqc_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateIqcChainRequest>,
) -> Result<(StatusCode, ApiResponse<IqcChainDto>), ApiError> {
    require_write(&ctx)?;

    let method_name = normalize_opt_text(req.method_name, 150, "Phương pháp xét nghiệm")?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let eq_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM public.equipment WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)",
    )
    .bind(tenant_id)
    .bind(req.equipment_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "create_iqc_chain: lỗi kiểm equipment");
        ApiError::database_unavailable()
    })?;
    if !eq_ok {
        return Err(ApiError::not_found(
            "Không tìm thấy thiết bị trong phòng xét nghiệm.",
        ));
    }

    let test_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM public.test_catalogs WHERE tenant_id = $1 AND id = $2)",
    )
    .bind(tenant_id)
    .bind(req.test_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "create_iqc_chain: lỗi kiểm test_catalogs");
        ApiError::database_unavailable()
    })?;
    if !test_ok {
        return Err(ApiError::not_found(
            "Không tìm thấy xét nghiệm trong danh mục.",
        ));
    }

    let lot_level_opt: Option<String> = sqlx::query_scalar(
        "SELECT level FROM public.qc_lots WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted",
    )
    .bind(tenant_id)
    .bind(req.qc_lot_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "create_iqc_chain: lỗi kiểm qc_lots");
        ApiError::database_unavailable()
    })?;
    let Some(lot_level) = lot_level_opt else {
        return Err(ApiError::not_found(
            "Không tìm thấy lô QC trong phòng xét nghiệm.",
        ));
    };

    let inferred_level: i16 = match lot_level.as_str() {
        "L2" => 2,
        "L3" => 3,
        _ => 1,
    };
    let level_no = req.level_no.unwrap_or(inferred_level);
    if !(1..=3).contains(&level_no) {
        return Err(ApiError::validation("Mức QC (`level_no`) phải từ 1 đến 3."));
    }

    let dup_exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM public.iqc_chains
            WHERE tenant_id = $1
              AND equipment_id = $2
              AND test_id = $3
              AND qc_lot_id = $4
              AND level_no = $5
              AND NOT is_deleted
        )
        "#,
    )
    .bind(tenant_id)
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(req.qc_lot_id)
    .bind(level_no)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "create_iqc_chain: lỗi kiểm trùng chain");
        ApiError::database_unavailable()
    })?;
    if dup_exists {
        return Err(ApiError::conflict(
            "Chuỗi nội kiểm cho cặp (Thiết bị × Xét nghiệm × Lô QC × Mức) này đã tồn tại.",
        ));
    }

    let chain_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO public.iqc_chains (
            tenant_id, equipment_id, test_id, qc_lot_id, level_no, method_name, is_active
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(req.qc_lot_id)
    .bind(level_no)
    .bind(&method_name)
    .bind(req.is_active)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    // Khởi tạo cấu hình Westgard mặc định (12 quy tắc chuẩn + 7T)
    let default_rules = encode_westgard_rules(&WestgardRule::ALL);
    sqlx::query(
        r#"
        INSERT INTO public.iqc_westgard_configs (
            tenant_id, chain_id, rules_json,
            across_level_enabled, reset_on_lot_change, auto_sigma_mode
        )
        VALUES ($1, $2, $3, true, true, false)
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(&default_rules)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    let row = fetch_chain_joined(&mut tx, tenant_id, chain_id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "IQC_CHAIN_CREATE".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({
                "chain_id": row.id,
                "equipment_id": row.equipment_id,
                "test_id": row.test_id,
                "qc_lot_id": row.qc_lot_id,
                "level_no": row.level_no,
                "method_name": row.method_name,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(build_chain_dto(
            row,
            None,
            WestgardRule::ALL.len(),
            true,
            false,
        )),
    ))
}

async fn update_iqc_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(chain_id): Path<Uuid>,
    Json(req): Json<UpdateIqcChainRequest>,
) -> Result<ApiResponse<IqcChainDto>, ApiError> {
    require_write(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();
    lock_iqc_ops(&mut tx, tenant_id).await?;

    let existing = fetch_chain_joined_for_update(&mut tx, tenant_id, chain_id).await?;

    let new_level = req.level_no.unwrap_or(existing.level_no);
    if !(1..=3).contains(&new_level) {
        return Err(ApiError::validation("Mức QC (`level_no`) phải từ 1 đến 3."));
    }
    let new_method = match req.method_name {
        Some(Some(m)) => normalize_opt_text(Some(m), 150, "Phương pháp xét nghiệm")?,
        Some(None) => None,
        None => existing.method_name.clone(),
    };
    let new_active = req.is_active.unwrap_or(existing.is_active);

    if new_level != existing.level_no {
        let has_runs: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.iqc_runs WHERE tenant_id = $1 AND chain_id = $2)",
        )
        .bind(tenant_id)
        .bind(chain_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, %chain_id, "update_iqc_chain: lỗi kiểm tra điểm IQC");
            ApiError::database_unavailable()
        })?;
        if has_runs {
            return Err(ApiError::conflict(
                "Không thể đổi mức QC của chuỗi đã có điểm nội kiểm IQC.",
            ));
        }
    }

    if new_level != existing.level_no {
        let dup: bool = sqlx::query_scalar(
            r#"
            SELECT EXISTS (
                SELECT 1 FROM public.iqc_chains
                WHERE tenant_id = $1
                  AND equipment_id = $2
                  AND test_id = $3
                  AND qc_lot_id = $4
                  AND level_no = $5
                  AND id <> $6
                  AND NOT is_deleted
            )
            "#,
        )
        .bind(tenant_id)
        .bind(existing.equipment_id)
        .bind(existing.test_id)
        .bind(existing.qc_lot_id)
        .bind(new_level)
        .bind(chain_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, %chain_id, "update_iqc_chain: lỗi kiểm trùng");
            ApiError::database_unavailable()
        })?;
        if dup {
            return Err(ApiError::conflict(
                "Đã tồn tại chuỗi nội kiểm khác cho cùng Thiết bị × Xét nghiệm × Lô QC × Mức.",
            ));
        }
    }

    sqlx::query(
        r#"
        UPDATE public.iqc_chains
        SET level_no = $3,
            method_name = $4,
            is_active = $5,
            version = version + 1
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(new_level)
    .bind(&new_method)
    .bind(new_active)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    let updated = fetch_chain_joined(&mut tx, tenant_id, chain_id).await?;

    let active_limit_row: Option<ControlLimitRow> = sqlx::query_as(
        r#"
        SELECT l.id, l.tenant_id, l.chain_id, l.effective_from, l.effective_to,
               l.target_mean, l.target_sd, l.source_type, l.superseded_by_id,
               l.created_by, l.created_at, l.updated_at,
               (
                   SELECT COUNT(*)::bigint
                   FROM public.iqc_runs r
                   WHERE r.tenant_id = l.tenant_id AND r.control_limit_id = l.id
               ) AS in_use_runs_count
        FROM public.iqc_control_limits l
        WHERE l.tenant_id = $1 AND l.chain_id = $2 AND l.superseded_by_id IS NULL
          AND l.target_mean IS NOT NULL
        ORDER BY (l.effective_to IS NULL) DESC, l.effective_from DESC, l.created_at DESC
        LIMIT 1
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "update_iqc_chain: lỗi đọc active_limit");
        ApiError::database_unavailable()
    })?;

    let active_limit = active_limit_row.map(|lim| {
        let calc = limits::control_limits(lim.target_mean, lim.target_sd).ok();
        ActiveControlLimitSummary {
            id: lim.id,
            effective_from: lim.effective_from,
            effective_to: lim.effective_to,
            target_mean: lim.target_mean,
            target_sd: lim.target_sd,
            cv_pct: calc.and_then(|c| c.cv_pct).map(|v| round_n(v, 2)),
            lower_2sd: calc
                .map(|c| round_n(c.lower_2sd, 4))
                .unwrap_or(lim.target_mean - 2.0 * lim.target_sd),
            upper_2sd: calc
                .map(|c| round_n(c.upper_2sd, 4))
                .unwrap_or(lim.target_mean + 2.0 * lim.target_sd),
            lower_3sd: calc
                .map(|c| round_n(c.lower_3sd, 4))
                .unwrap_or(lim.target_mean - 3.0 * lim.target_sd),
            upper_3sd: calc
                .map(|c| round_n(c.upper_3sd, 4))
                .unwrap_or(lim.target_mean + 3.0 * lim.target_sd),
            source_type: lim.source_type,
            in_use_runs_count: lim.in_use_runs_count,
            is_locked_by_runs: lim.in_use_runs_count > 0,
        }
    });

    type WgSummaryRow = (serde_json::Value, bool, bool);
    let wg_row: Option<WgSummaryRow> = sqlx::query_as(
        r#"
        SELECT rules_json, across_level_enabled, auto_sigma_mode
        FROM public.iqc_westgard_configs
        WHERE tenant_id = $1 AND chain_id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "update_iqc_chain: lỗi đọc westgard");
        ApiError::database_unavailable()
    })?;

    let (wg_count, across_level, auto_sigma) = wg_row
        .map(|(rj, across, auto_s)| (extract_westgard_rules(&rj).len(), across, auto_s))
        .unwrap_or((WestgardRule::ALL.len(), true, false));

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "IQC_CHAIN_UPDATE".to_owned(),
            is_high_risk: false,
            before_json: Some(serde_json::json!({
                "chain_id": existing.id,
                "level_no": existing.level_no,
                "method_name": existing.method_name,
                "is_active": existing.is_active,
            })),
            after_json: Some(serde_json::json!({
                "chain_id": updated.id,
                "level_no": updated.level_no,
                "method_name": updated.method_name,
                "is_active": updated.is_active,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(build_chain_dto(
        updated,
        active_limit,
        wg_count,
        across_level,
        auto_sigma,
    )))
}

// =============================================================================
// 4. CLSI C24 Control Limits (`GET/POST/PATCH /api/v1/catalogs/chains/{chain_id}/control-limits`)
// =============================================================================

async fn list_control_limits(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
) -> Result<ApiResponse<ControlLimitsListResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    ensure_chain_exists(&mut tx, tenant_id, chain_id).await?;

    let rows: Vec<ControlLimitRow> = sqlx::query_as(
        r#"
        SELECT l.id, l.tenant_id, l.chain_id, l.effective_from, l.effective_to,
               l.target_mean, l.target_sd, l.source_type, l.superseded_by_id,
               l.created_by, l.created_at, l.updated_at,
               (
                   SELECT COUNT(*)::bigint
                   FROM public.iqc_runs r
                   WHERE r.tenant_id = l.tenant_id AND r.control_limit_id = l.id
               ) AS in_use_runs_count
        FROM public.iqc_control_limits l
        WHERE l.tenant_id = $1 AND l.chain_id = $2 AND l.target_mean IS NOT NULL
        ORDER BY l.effective_from DESC, l.created_at DESC
        LIMIT 200
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "list_control_limits: lỗi đọc mốc CLSI C24");
        ApiError::database_unavailable()
    })?;

    // Tính gợi ý mốc CLSI C24 từ >= 20 điểm IQC đạt gần nhất
    let recent_values: Vec<f64> = sqlx::query_scalar(
        r#"
        SELECT value
        FROM public.iqc_runs
        WHERE tenant_id = $1
          AND chain_id = $2
          AND value IS NOT NULL
          AND qual_value IS NULL
          AND NOT is_excluded
          AND status = 'PASS'
        ORDER BY measured_at DESC
        LIMIT 60
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "list_control_limits: lỗi đọc iqc_runs gợi ý C24");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let stats = descriptive::describe(&recent_values);
    let clsi_c24_suggestion = ClsiC24SuggestionDto {
        n_points: stats.n,
        min_recommended_n: descriptive::MIN_RECOMMENDED_N,
        suggested_mean: stats.mean.map(|v| round_n(v, 4)),
        suggested_sd: stats.sd.map(|v| round_n(v, 4)),
        suggested_cv_pct: stats.cv_pct.map(|v| round_n(v, 2)),
        low_n_warning: stats.low_n_warning,
        ready: stats.n >= descriptive::MIN_RECOMMENDED_N && stats.sd.is_some_and(|s| s > 0.0),
    };

    let items = rows.into_iter().map(build_control_limit_dto).collect();

    Ok(ApiResponse::ok(ControlLimitsListResponse {
        chain_id,
        items,
        clsi_c24_suggestion,
    }))
}

async fn create_control_limit(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(chain_id): Path<Uuid>,
    Json(req): Json<CreateControlLimitRequest>,
) -> Result<(StatusCode, ApiResponse<ControlLimitDto>), ApiError> {
    require_write(&ctx)?;

    if !req.target_mean.is_finite() {
        return Err(ApiError::validation(
            "Giá trị Mean mục tiêu phải là số thực hữu hạn.",
        ));
    }
    if !req.target_sd.is_finite() || req.target_sd <= 0.0 {
        return Err(ApiError::validation(
            "Độ lệch chuẩn SD mục tiêu phải lớn hơn 0.",
        ));
    }
    if let Some(to_date) = req.effective_to
        && to_date < req.effective_from
    {
        return Err(ApiError::validation(
            "Ngày kết thúc hiệu lực (`effective_to`) không thể sớm hơn ngày bắt đầu (`effective_from`).",
        ));
    }
    if !req.target_mean.is_finite() || req.target_mean.abs() > 1e12 {
        return Err(ApiError::validation(
            "Giá trị Mean mục tiêu phải là số hữu hạn trong khoảng [-10^12, 10^12].",
        ));
    }
    if !req.target_sd.is_finite() || req.target_sd <= 0.0 || req.target_sd > 1e12 {
        return Err(ApiError::validation(
            "Độ lệch chuẩn SD mục tiêu phải lớn hơn 0 và không vượt quá 10^12.",
        ));
    }
    let source_type = normalize_limit_source(&req.source_type)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();
    lock_iqc_ops(&mut tx, tenant_id).await?;

    // Khóa chuỗi cha FOR UPDATE và kiểm tra kiểu định lượng QUANT
    let chain_data_type: Option<String> = sqlx::query_scalar(
        r#"
        SELECT t.data_type
        FROM public.iqc_chains c
        INNER JOIN public.test_catalogs t
          ON t.tenant_id = c.tenant_id AND t.id = c.test_id
        WHERE c.tenant_id = $1 AND c.id = $2 AND NOT c.is_deleted
        FOR UPDATE OF c
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "create_control_limit: lỗi khóa chain");
        ApiError::database_unavailable()
    })?;
    let Some(data_type) = chain_data_type else {
        return Err(ApiError::not_found("Không tìm thấy chuỗi nội kiểm IQC."));
    };
    if data_type != "QUANT" {
        return Err(ApiError::validation(
            "Mốc giới hạn kiểm soát Mean/SD (CLSI C24) chỉ áp dụng cho xét nghiệm định lượng (`QUANT`).",
        ));
    }

    // Chặn trùng ngày hiệu lực trên cùng 1 chuỗi
    let same_date_exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM public.iqc_control_limits
            WHERE tenant_id = $1 AND chain_id = $2 AND effective_from = $3
        )
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(req.effective_from)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "create_control_limit: lỗi kiểm trùng effective_from");
        ApiError::database_unavailable()
    })?;
    if same_date_exists {
        return Err(ApiError::conflict(
            "Đã tồn tại mốc giới hạn kiểm soát bắt đầu vào ngày hiệu lực này.",
        ));
    }

    // Kiểm tra mốc mở đang hoạt động (effective_to IS NULL AND superseded_by_id IS NULL)
    let open_limit: Option<(Uuid, NaiveDate)> = sqlx::query_as(
        r#"
        SELECT id, effective_from
        FROM public.iqc_control_limits
        WHERE tenant_id = $1
          AND chain_id = $2
          AND effective_to IS NULL
          AND superseded_by_id IS NULL
          AND target_mean IS NOT NULL
        ORDER BY effective_from DESC
        LIMIT 1
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "create_control_limit: lỗi tìm mốc mở hiện tại");
        ApiError::database_unavailable()
    })?;

    let mut prev_to_close: Option<(Uuid, NaiveDate)> = None;
    if let Some((open_id, open_from)) = open_limit {
        if req.effective_from <= open_from {
            if req.effective_to.is_none() {
                return Err(ApiError::conflict(
                    "Không thể tạo mốc mở mới có ngày bắt đầu sớm hơn hoặc bằng mốc đang hiệu lực hiện tại.",
                ));
            }
        } else {
            // Sẽ tự động đóng mốc mở cũ tại ngày (req.effective_from - 1 ngày)
            let close_date = req
                .effective_from
                .checked_sub_days(Days::new(1))
                .filter(|d| *d >= open_from)
                .unwrap_or(open_from);

            // Chặn đóng ngược thời gian trước các điểm iqc_runs đã ghi nhận trên mốc cũ
            let max_run_date: Option<NaiveDate> = sqlx::query_scalar(
                r#"
                SELECT MAX((measured_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date)
                FROM public.iqc_runs
                WHERE tenant_id = $1 AND control_limit_id = $2
                "#,
            )
            .bind(tenant_id)
            .bind(open_id)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(|err| {
                tracing::error!(error = %err, %tenant_id, %open_id, "create_control_limit: lỗi kiểm ngày chạy của mốc cũ");
                ApiError::database_unavailable()
            })?;
            if let Some(last_run_day) = max_run_date
                && close_date < last_run_day
            {
                return Err(ApiError::conflict(format!(
                    "Mốc đang hiệu lực đã có điểm IQC chạy tới ngày {last_run_day}. Ngày hiệu lực mới phải sau ngày {last_run_day}."
                )));
            }
            prev_to_close = Some((open_id, close_date));
        }
    }

    // Kiểm tra chống chồng lấn khoảng [effective_from, effective_to] với mọi mốc khác trên chuỗi
    let exclude_id = prev_to_close.map(|(id, _)| id);
    let overlap_exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM public.iqc_control_limits l
            WHERE l.tenant_id = $1
              AND l.chain_id = $2
              AND ($3::uuid IS NULL OR l.id <> $3)
              AND l.effective_from <= COALESCE($5::date, '9999-12-31'::date)
              AND COALESCE(l.effective_to, '9999-12-31'::date) >= $4::date
        )
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(exclude_id)
    .bind(req.effective_from)
    .bind(req.effective_to)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "create_control_limit: lỗi kiểm chồng lấn khoảng hiệu lực");
        ApiError::database_unavailable()
    })?;
    if overlap_exists {
        return Err(ApiError::conflict(
            "Khoảng thời gian hiệu lực của mốc mới bị chồng lấn với mốc CLSI C24 đã tồn tại trên chuỗi.",
        ));
    }

    let new_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO public.iqc_control_limits (
            tenant_id, chain_id, effective_from, effective_to,
            target_mean, target_sd, source_type, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(req.effective_from)
    .bind(req.effective_to)
    .bind(req.target_mean)
    .bind(req.target_sd)
    .bind(&source_type)
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    if let Some((prev_id, close_date)) = prev_to_close {
        sqlx::query(
            r#"
            UPDATE public.iqc_control_limits
            SET effective_to = $3,
                superseded_by_id = $4
            WHERE tenant_id = $1 AND id = $2
            "#,
        )
        .bind(tenant_id)
        .bind(prev_id)
        .bind(close_date)
        .bind(new_id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(map_catalog_write_err)?;
    }

    let created = fetch_control_limit(&mut tx, tenant_id, chain_id, new_id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "IQC_LIMIT_CREATE".to_owned(),
            is_high_risk: false,
            before_json: prev_to_close.map(|(prev_id, close_date)| {
                serde_json::json!({
                    "superseded_limit_id": prev_id,
                    "superseded_close_date": close_date,
                })
            }),
            after_json: Some(serde_json::json!({
                "limit_id": created.id,
                "chain_id": created.chain_id,
                "effective_from": created.effective_from,
                "effective_to": created.effective_to,
                "target_mean": created.target_mean,
                "target_sd": created.target_sd,
                "source_type": created.source_type,
                "superseded_limit_id": prev_to_close.map(|(id, _)| id),
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(build_control_limit_dto(created)),
    ))
}

async fn update_control_limit(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path((chain_id, limit_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateControlLimitRequest>,
) -> Result<ApiResponse<ControlLimitDto>, ApiError> {
    require_write(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();
    lock_iqc_ops(&mut tx, tenant_id).await?;

    // Khóa chuỗi cha trước để tuần tự hóa với POST tạo mốc mới
    let chain_exists: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.iqc_chains WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "update_control_limit: lỗi khóa chain");
        ApiError::database_unavailable()
    })?;
    if chain_exists.is_none() {
        return Err(ApiError::not_found("Không tìm thấy chuỗi nội kiểm IQC."));
    }

    // Bước 1: Khóa bản ghi mốc FOR UPDATE trước (không đếm iqc_runs trong cùng câu lệnh để tránh TOCTOU READ COMMITTED)
    type LimitCoreRow = (
        Uuid,
        Uuid,
        Uuid,
        NaiveDate,
        Option<NaiveDate>,
        f64,
        f64,
        String,
        Option<Uuid>,
        Option<Uuid>,
        DateTime<Utc>,
        DateTime<Utc>,
    );
    let existing_core: LimitCoreRow = sqlx::query_as(
        r#"
        SELECT l.id, l.tenant_id, l.chain_id, l.effective_from, l.effective_to,
               l.target_mean, l.target_sd, l.source_type, l.superseded_by_id,
               l.created_by, l.created_at, l.updated_at
        FROM public.iqc_control_limits l
        WHERE l.tenant_id = $1 AND l.chain_id = $2 AND l.id = $3 AND l.target_mean IS NOT NULL
        FOR UPDATE OF l
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(limit_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %limit_id, "update_control_limit: lỗi khóa mốc");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy mốc giới hạn kiểm soát CLSI C24."))?;

    // Bước 2: Sau khi đã giữ khóa hàng, đọc số điểm iqc_runs và ngày chạy gần nhất (chống TOCTOU)
    let (in_use_runs_count, max_run_date): (i64, Option<NaiveDate>) = sqlx::query_as(
        r#"
        SELECT COUNT(*)::bigint,
               MAX((measured_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date)
        FROM public.iqc_runs
        WHERE tenant_id = $1 AND control_limit_id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(limit_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %limit_id, "update_control_limit: lỗi đếm iqc_runs sau khóa");
        ApiError::database_unavailable()
    })?;

    let existing = ControlLimitRow {
        id: existing_core.0,
        tenant_id: existing_core.1,
        chain_id: existing_core.2,
        effective_from: existing_core.3,
        effective_to: existing_core.4,
        target_mean: existing_core.5,
        target_sd: existing_core.6,
        source_type: existing_core.7,
        superseded_by_id: existing_core.8,
        created_by: existing_core.9,
        created_at: existing_core.10,
        updated_at: existing_core.11,
        in_use_runs_count,
    };

    // Mốc đã bị thay thế (lịch sử đã đóng) không được phép sửa hoặc mở lại
    if existing.superseded_by_id.is_some() {
        return Err(ApiError::conflict(
            "Mốc giới hạn kiểm soát CLSI C24 này đã được thay thế bởi phiên bản mới hơn, không thể chỉnh sửa hoặc mở lại.",
        ));
    }

    let new_from = req.effective_from.unwrap_or(existing.effective_from);
    let new_to = match req.effective_to {
        Some(v) => v,
        None => existing.effective_to,
    };
    let new_mean = req.target_mean.unwrap_or(existing.target_mean);
    let new_sd = req.target_sd.unwrap_or(existing.target_sd);
    let new_source = match req.source_type {
        Some(s) => normalize_limit_source(&s)?,
        None => existing.source_type.clone(),
    };

    if !new_mean.is_finite() || new_mean.abs() > 1e12 {
        return Err(ApiError::validation("Giá trị Mean mục tiêu không hợp lệ."));
    }
    if !new_sd.is_finite() || new_sd <= 0.0 || new_sd > 1e12 {
        return Err(ApiError::validation(
            "Độ lệch chuẩn SD mục tiêu phải lớn hơn 0.",
        ));
    }
    if let Some(to_dt) = new_to
        && to_dt < new_from
    {
        return Err(ApiError::validation(
            "Ngày kết thúc hiệu lực không thể sớm hơn ngày bắt đầu hiệu lực.",
        ));
    }

    // Cưỡng chế bất biến CLSI C24: khi đã có điểm IQC tham chiếu, cấm sửa Mean / SD / effective_from / source_type -> 409 Conflict!
    let mutates_immutable_fields = new_from != existing.effective_from
        || new_mean.to_bits() != existing.target_mean.to_bits()
        || new_sd.to_bits() != existing.target_sd.to_bits()
        || new_source != existing.source_type;

    if existing.in_use_runs_count > 0 && mutates_immutable_fields {
        return Err(ApiError::conflict(
            "Mốc giới hạn kiểm soát CLSI C24 đã có điểm chạy IQC gắn vào, không thể sửa trực tiếp Mean/SD/Nguồn/Ngày bắt đầu. Vui lòng tạo phiên bản mốc hiệu lực mới.",
        ));
    }

    if existing.in_use_runs_count > 0
        && let (Some(to_dt), Some(last_run_day)) = (new_to, max_run_date)
        && to_dt < last_run_day
    {
        return Err(ApiError::conflict(format!(
            "Ngày kết thúc hiệu lực ({to_dt}) không được sớm hơn ngày chạy IQC cuối cùng ({last_run_day}) của mốc này."
        )));
    }

    // Chống trùng effective_from hoặc chồng lấn khoảng hiệu lực với các mốc khác trên chuỗi
    let overlap_exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1
            FROM public.iqc_control_limits l
            WHERE l.tenant_id = $1
              AND l.chain_id = $2
              AND l.id <> $3
              AND l.effective_from <= COALESCE($5::date, '9999-12-31'::date)
              AND COALESCE(l.effective_to, '9999-12-31'::date) >= $4::date
        )
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(limit_id)
    .bind(new_from)
    .bind(new_to)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %limit_id, "update_control_limit: lỗi kiểm chồng lấn");
        ApiError::database_unavailable()
    })?;
    if overlap_exists {
        return Err(ApiError::conflict(
            "Khoảng hiệu lực cập nhật bị trùng hoặc chồng lấn với mốc CLSI C24 khác trên chuỗi.",
        ));
    }

    sqlx::query(
        r#"
        UPDATE public.iqc_control_limits
        SET effective_from = $4,
            effective_to = $5,
            target_mean = $6,
            target_sd = $7,
            source_type = $8
        WHERE tenant_id = $1 AND chain_id = $2 AND id = $3
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(limit_id)
    .bind(new_from)
    .bind(new_to)
    .bind(new_mean)
    .bind(new_sd)
    .bind(&new_source)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    let updated = fetch_control_limit(&mut tx, tenant_id, chain_id, limit_id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "IQC_LIMIT_UPDATE".to_owned(),
            is_high_risk: false,
            before_json: Some(serde_json::json!({
                "limit_id": existing.id,
                "effective_from": existing.effective_from,
                "effective_to": existing.effective_to,
                "target_mean": existing.target_mean,
                "target_sd": existing.target_sd,
                "source_type": existing.source_type,
            })),
            after_json: Some(serde_json::json!({
                "limit_id": updated.id,
                "effective_from": updated.effective_from,
                "effective_to": updated.effective_to,
                "target_mean": updated.target_mean,
                "target_sd": updated.target_sd,
                "source_type": updated.source_type,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(build_control_limit_dto(updated)))
}

// =============================================================================
// 5. Westgard Config (`GET/PUT /api/v1/catalogs/chains/{chain_id}/westgard-config`)
// =============================================================================

async fn get_westgard_config(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
) -> Result<ApiResponse<WestgardConfigDto>, ApiError> {
    ensure_lab_read_access(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    ensure_chain_exists(&mut tx, tenant_id, chain_id).await?;

    type WgRow = (Uuid, serde_json::Value, bool, bool, bool, DateTime<Utc>);
    let row_opt: Option<WgRow> = sqlx::query_as(
        r#"
        SELECT id, rules_json, across_level_enabled, reset_on_lot_change,
               auto_sigma_mode, updated_at
        FROM public.iqc_westgard_configs
        WHERE tenant_id = $1 AND chain_id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "get_westgard_config: lỗi đọc cấu hình");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let dto = match row_opt {
        Some((id, rules_json, across, reset_lot, auto_sigma, updated_at)) => WestgardConfigDto {
            id: Some(id),
            chain_id,
            enabled_rules: extract_westgard_rules(&rules_json),
            across_level_enabled: across,
            reset_on_lot_change: reset_lot,
            auto_sigma_mode: auto_sigma,
            updated_at: Some(updated_at),
        },
        None => WestgardConfigDto {
            id: None,
            chain_id,
            enabled_rules: WestgardRule::ALL.to_vec(),
            across_level_enabled: true,
            reset_on_lot_change: true,
            auto_sigma_mode: false,
            updated_at: None,
        },
    };

    Ok(ApiResponse::ok(dto))
}

async fn upsert_westgard_config(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(chain_id): Path<Uuid>,
    Json(req): Json<UpsertWestgardConfigRequest>,
) -> Result<ApiResponse<WestgardConfigDto>, ApiError> {
    require_write(&ctx)?;

    // Khử trùng và chuẩn hóa thứ tự theo WestgardRule::ALL; bắt buộc tối thiểu 1 quy tắc
    let selected_set: HashSet<WestgardRule> = req.enabled_rules.into_iter().collect();
    let canonical_rules: Vec<WestgardRule> = WestgardRule::ALL
        .into_iter()
        .filter(|r| selected_set.contains(r))
        .collect();
    if canonical_rules.is_empty() {
        return Err(ApiError::validation(
            "Phải bật tối thiểu 1 quy tắc Westgard cho chuỗi nội kiểm.",
        ));
    }
    let rules_json = encode_westgard_rules(&canonical_rules);

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_catalogs_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    ensure_chain_exists(&mut tx, tenant_id, chain_id).await?;

    type PriorWgRow = (serde_json::Value, bool, bool, bool);
    let prior_wg: Option<PriorWgRow> = sqlx::query_as(
        r#"
        SELECT rules_json, across_level_enabled, reset_on_lot_change, auto_sigma_mode
        FROM public.iqc_westgard_configs
        WHERE tenant_id = $1 AND chain_id = $2
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "upsert_westgard_config: lỗi đọc cấu hình cũ");
        ApiError::database_unavailable()
    })?;

    let before_json = prior_wg.map(|(rj, across, reset_lot, auto_sigma)| {
        serde_json::json!({
            "chain_id": chain_id,
            "enabled_rules": extract_westgard_rules(&rj),
            "across_level_enabled": across,
            "reset_on_lot_change": reset_lot,
            "auto_sigma_mode": auto_sigma,
        })
    });

    let (id, updated_at): (Uuid, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO public.iqc_westgard_configs (
            tenant_id, chain_id, rules_json,
            across_level_enabled, reset_on_lot_change, auto_sigma_mode
        )
        VALUES ($1, $2, $3, $4, $5, $6)
        ON CONFLICT (tenant_id, chain_id) DO UPDATE
        SET rules_json = EXCLUDED.rules_json,
            across_level_enabled = EXCLUDED.across_level_enabled,
            reset_on_lot_change = EXCLUDED.reset_on_lot_change,
            auto_sigma_mode = EXCLUDED.auto_sigma_mode,
            updated_at = now()
        RETURNING id, updated_at
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(&rules_json)
    .bind(req.across_level_enabled)
    .bind(req.reset_on_lot_change)
    .bind(req.auto_sigma_mode)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_catalog_write_err)?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-003-CAT".to_owned(),
            action: "IQC_WESTGARD_UPDATE".to_owned(),
            is_high_risk: false,
            before_json,
            after_json: Some(serde_json::json!({
                "chain_id": chain_id,
                "enabled_rules": canonical_rules,
                "across_level_enabled": req.across_level_enabled,
                "reset_on_lot_change": req.reset_on_lot_change,
                "auto_sigma_mode": req.auto_sigma_mode,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(WestgardConfigDto {
        id: Some(id),
        chain_id,
        enabled_rules: canonical_rules,
        across_level_enabled: req.across_level_enabled,
        reset_on_lot_change: req.reset_on_lot_change,
        auto_sigma_mode: req.auto_sigma_mode,
        updated_at: Some(updated_at),
    }))
}

// =============================================================================
// Helpers & Validators
// =============================================================================

async fn ensure_inventory_lot_exists(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    inv_lot_id: Uuid,
) -> Result<(), ApiError> {
    let row: Option<(String, bool)> = sqlx::query_as(
        r#"
        SELECT il.qc_status, i.is_iqc_material
        FROM public.inventory_lots il
        INNER JOIN public.inventory_items i
          ON i.tenant_id = il.tenant_id AND i.id = il.item_id
        WHERE il.tenant_id = $1 AND il.id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(inv_lot_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %inv_lot_id, "ensure_inventory_lot_exists: lỗi DB");
        ApiError::database_unavailable()
    })?;
    let Some((qc_status, is_iqc_material)) = row else {
        return Err(ApiError::not_found(
            "Không tìm thấy lô kho (`inventory_lot_id`) trong phòng xét nghiệm.",
        ));
    };
    if !is_iqc_material {
        return Err(ApiError::validation(
            "Chỉ lô kho thuộc nhóm Vật liệu nội kiểm (`is_iqc_material = true`) mới được liên kết sang Lô QC.",
        ));
    }
    if qc_status != "ACCEPTED" {
        return Err(ApiError::validation(
            "Lô kho liên kết phải đã được nghiệm thu (`ACCEPTED`) theo 2429-BYT trước khi sử dụng làm Lô QC.",
        ));
    }
    Ok(())
}

async fn ensure_chain_exists(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    chain_id: Uuid,
) -> Result<(), ApiError> {
    let exists: bool = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM public.iqc_chains WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)",
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "ensure_chain_exists: lỗi DB");
        ApiError::database_unavailable()
    })?;
    if !exists {
        return Err(ApiError::not_found(
            "Không tìm thấy chuỗi nội kiểm IQC trong phòng xét nghiệm.",
        ));
    }
    Ok(())
}

async fn fetch_qc_lot_joined(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    lot_id: Uuid,
) -> Result<QcLotJoinedRow, ApiError> {
    sqlx::query_as(
        r#"
        SELECT q.id, q.tenant_id, q.inventory_lot_id,
               il.qty_on_hand::double precision AS inventory_qty_on_hand,
               il.qc_status AS inventory_qc_status,
               q.lot_number, q.name, q.department, q.manufacturer, q.level,
               q.closed_expiry_date, q.open_date, q.open_expiry_date,
               q.is_active, q.version, q.created_at, q.updated_at,
               (
                   SELECT COUNT(*)::bigint
                   FROM public.iqc_chains c
                   WHERE c.tenant_id = q.tenant_id
                     AND c.qc_lot_id = q.id
                     AND NOT c.is_deleted
               ) AS chains_count
        FROM public.qc_lots q
        LEFT JOIN public.inventory_lots il
          ON il.tenant_id = q.tenant_id AND il.id = q.inventory_lot_id
        WHERE q.tenant_id = $1 AND q.id = $2 AND NOT q.is_deleted
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %lot_id, "fetch_qc_lot_joined: lỗi DB");
        ApiError::database_unavailable()
    })
}

async fn fetch_qc_lot_for_update(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    lot_id: Uuid,
) -> Result<QcLotJoinedRow, ApiError> {
    sqlx::query_as(
        r#"
        SELECT q.id, q.tenant_id, q.inventory_lot_id,
               il.qty_on_hand::double precision AS inventory_qty_on_hand,
               il.qc_status AS inventory_qc_status,
               q.lot_number, q.name, q.department, q.manufacturer, q.level,
               q.closed_expiry_date, q.open_date, q.open_expiry_date,
               q.is_active, q.version, q.created_at, q.updated_at,
               0::bigint AS chains_count
        FROM public.qc_lots q
        LEFT JOIN public.inventory_lots il
          ON il.tenant_id = q.tenant_id AND il.id = q.inventory_lot_id
        WHERE q.tenant_id = $1 AND q.id = $2 AND NOT q.is_deleted
        FOR UPDATE OF q
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %lot_id, "fetch_qc_lot_for_update: lỗi DB");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy lô QC trong phòng xét nghiệm."))
}

async fn fetch_chain_joined(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    chain_id: Uuid,
) -> Result<ChainJoinedRow, ApiError> {
    sqlx::query_as(
        r#"
        SELECT c.id, c.tenant_id,
               c.equipment_id, e.code AS equipment_code, e.name AS equipment_name,
               c.test_id, t.code AS test_code, t.name AS test_name,
               t.data_type, t.unit, t.tea_percent, t.ref_range_json, t.semi_quant_scale_json,
               c.qc_lot_id, q.lot_number,
               c.level_no, c.method_name, c.is_active, c.version, c.created_at, c.updated_at
        FROM public.iqc_chains c
        INNER JOIN public.equipment e
          ON e.tenant_id = c.tenant_id AND e.id = c.equipment_id
        INNER JOIN public.test_catalogs t
          ON t.tenant_id = c.tenant_id AND t.id = c.test_id
        INNER JOIN public.qc_lots q
          ON q.tenant_id = c.tenant_id AND q.id = c.qc_lot_id
        WHERE c.tenant_id = $1 AND c.id = $2 AND NOT c.is_deleted
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "fetch_chain_joined: lỗi DB");
        ApiError::database_unavailable()
    })
}

async fn fetch_chain_joined_for_update(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    chain_id: Uuid,
) -> Result<ChainJoinedRow, ApiError> {
    sqlx::query_as(
        r#"
        SELECT c.id, c.tenant_id,
               c.equipment_id, e.code AS equipment_code, e.name AS equipment_name,
               c.test_id, t.code AS test_code, t.name AS test_name,
               t.data_type, t.unit, t.tea_percent, t.ref_range_json, t.semi_quant_scale_json,
               c.qc_lot_id, q.lot_number,
               c.level_no, c.method_name, c.is_active, c.version, c.created_at, c.updated_at
        FROM public.iqc_chains c
        INNER JOIN public.equipment e
          ON e.tenant_id = c.tenant_id AND e.id = c.equipment_id
        INNER JOIN public.test_catalogs t
          ON t.tenant_id = c.tenant_id AND t.id = c.test_id
        INNER JOIN public.qc_lots q
          ON q.tenant_id = c.tenant_id AND q.id = c.qc_lot_id
        WHERE c.tenant_id = $1 AND c.id = $2 AND NOT c.is_deleted
        FOR UPDATE OF c
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %chain_id, "fetch_chain_joined_for_update: lỗi DB");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi nội kiểm IQC."))
}

async fn fetch_control_limit(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    chain_id: Uuid,
    limit_id: Uuid,
) -> Result<ControlLimitRow, ApiError> {
    sqlx::query_as(
        r#"
        SELECT l.id, l.tenant_id, l.chain_id, l.effective_from, l.effective_to,
               l.target_mean, l.target_sd, l.source_type, l.superseded_by_id,
               l.created_by, l.created_at, l.updated_at,
               (
                   SELECT COUNT(*)::bigint
                   FROM public.iqc_runs r
                   WHERE r.tenant_id = l.tenant_id AND r.control_limit_id = l.id
               ) AS in_use_runs_count
        FROM public.iqc_control_limits l
        WHERE l.tenant_id = $1 AND l.chain_id = $2 AND l.id = $3 AND l.target_mean IS NOT NULL
        "#,
    )
    .bind(tenant_id)
    .bind(chain_id)
    .bind(limit_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %limit_id, "fetch_control_limit: lỗi DB");
        ApiError::database_unavailable()
    })
}

fn build_test_dto(r: TestRow) -> TestCatalogDto {
    let tea_source = r
        .ref_range_json
        .get("tea_source")
        .and_then(|v| v.as_str())
        .map(str::to_owned);
    let decimal_places = r
        .ref_range_json
        .get("decimal_places")
        .and_then(|v| v.as_i64())
        .and_then(|n| i32::try_from(n).ok())
        .map(|n| n.clamp(0, 6))
        .unwrap_or(2);
    TestCatalogDto {
        id: r.id,
        tenant_id: r.tenant_id,
        code: r.code,
        name: r.name,
        department: r.department,
        data_type: r.data_type,
        unit: r.unit,
        tea_percent: r.tea_percent,
        tea_source,
        decimal_places,
        ref_range_json: r.ref_range_json,
        semi_quant_scale_json: r.semi_quant_scale_json,
        is_active: r.is_active,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

fn build_qc_lot_dto(r: QcLotJoinedRow, today: NaiveDate) -> QcLotDto {
    let eff = match r.open_expiry_date {
        Some(od) if od < r.closed_expiry_date => od,
        _ => r.closed_expiry_date,
    };
    let days_left = (eff - today).num_days();
    let expiry_status = if days_left < 0 {
        "EXPIRED"
    } else if days_left <= QC_LOT_WARN_DAYS {
        "EXPIRING_SOON"
    } else {
        "OK"
    };

    QcLotDto {
        id: r.id,
        tenant_id: r.tenant_id,
        from_inventory: r.inventory_lot_id.is_some(),
        inventory_lot_id: r.inventory_lot_id,
        inventory_qty_on_hand: r.inventory_qty_on_hand.map(|v| round_n(v, 2)),
        inventory_qc_status: r.inventory_qc_status,
        lot_number: r.lot_number,
        name: r.name,
        department: r.department,
        manufacturer: r.manufacturer,
        level: r.level,
        closed_expiry_date: r.closed_expiry_date,
        open_date: r.open_date,
        open_expiry_date: r.open_expiry_date,
        effective_expiry_date: eff,
        days_until_expiry: days_left,
        expiry_status,
        is_expired: days_left < 0,
        is_active: r.is_active,
        chains_count: r.chains_count,
        version: r.version,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

fn build_chain_dto(
    r: ChainJoinedRow,
    active_limit: Option<ActiveControlLimitSummary>,
    westgard_rules_count: usize,
    across_level_enabled: bool,
    auto_sigma_mode: bool,
) -> IqcChainDto {
    let decimal_places = r
        .ref_range_json
        .get("decimal_places")
        .and_then(|v| v.as_i64())
        .and_then(|n| i32::try_from(n).ok())
        .map(|n| n.clamp(0, 6))
        .unwrap_or(2);
    IqcChainDto {
        id: r.id,
        tenant_id: r.tenant_id,
        equipment_id: r.equipment_id,
        equipment_code: r.equipment_code,
        equipment_name: r.equipment_name,
        test_id: r.test_id,
        test_code: r.test_code,
        test_name: r.test_name,
        data_type: r.data_type,
        unit: r.unit,
        tea_percent: r.tea_percent,
        decimal_places,
        semi_quant_scale_json: r.semi_quant_scale_json,
        qc_lot_id: r.qc_lot_id,
        lot_number: r.lot_number,
        level_no: r.level_no,
        method_name: r.method_name,
        is_active: r.is_active,
        active_limit,
        westgard_rules_count,
        across_level_enabled,
        auto_sigma_mode,
        version: r.version,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

fn build_control_limit_dto(r: ControlLimitRow) -> ControlLimitDto {
    let calc = limits::control_limits(r.target_mean, r.target_sd).ok();
    ControlLimitDto {
        id: r.id,
        tenant_id: r.tenant_id,
        chain_id: r.chain_id,
        effective_from: r.effective_from,
        effective_to: r.effective_to,
        target_mean: r.target_mean,
        target_sd: r.target_sd,
        cv_pct: calc.and_then(|c| c.cv_pct).map(|v| round_n(v, 2)),
        lower_1sd: calc
            .map(|c| round_n(c.lower_1sd, 4))
            .unwrap_or(r.target_mean - r.target_sd),
        upper_1sd: calc
            .map(|c| round_n(c.upper_1sd, 4))
            .unwrap_or(r.target_mean + r.target_sd),
        lower_2sd: calc
            .map(|c| round_n(c.lower_2sd, 4))
            .unwrap_or(r.target_mean - 2.0 * r.target_sd),
        upper_2sd: calc
            .map(|c| round_n(c.upper_2sd, 4))
            .unwrap_or(r.target_mean + 2.0 * r.target_sd),
        lower_3sd: calc
            .map(|c| round_n(c.lower_3sd, 4))
            .unwrap_or(r.target_mean - 3.0 * r.target_sd),
        upper_3sd: calc
            .map(|c| round_n(c.upper_3sd, 4))
            .unwrap_or(r.target_mean + 3.0 * r.target_sd),
        source_type: r.source_type,
        superseded_by_id: r.superseded_by_id,
        in_use_runs_count: r.in_use_runs_count,
        is_locked_by_runs: r.in_use_runs_count > 0,
        created_by: r.created_by,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

fn encode_westgard_rules(rules: &[WestgardRule]) -> serde_json::Value {
    let mut map = serde_json::Map::new();
    for r in WestgardRule::ALL {
        map.insert(
            r.code().to_owned(),
            serde_json::Value::Bool(rules.contains(&r)),
        );
    }
    serde_json::json!({
        "enabled": rules,
        "rules": map,
    })
}

pub(crate) fn extract_westgard_rules(val: &serde_json::Value) -> Vec<WestgardRule> {
    if let Some(arr) = val.get("enabled").and_then(|v| v.as_array()) {
        let mut out = Vec::new();
        for item in arr {
            if let Some(code) = item.as_str()
                && let Some(r) = WestgardRule::from_code(code)
            {
                out.push(r);
            }
        }
        return out;
    }
    if let Some(obj) = val.get("rules").and_then(|v| v.as_object()) {
        return WestgardRule::ALL
            .into_iter()
            .filter(|r| obj.get(r.code()).and_then(|v| v.as_bool()).unwrap_or(false))
            .collect();
    }
    if let Some(obj) = val.as_object() {
        let matched: Vec<WestgardRule> = WestgardRule::ALL
            .into_iter()
            .filter(|r| obj.get(r.code()).and_then(|v| v.as_bool()).unwrap_or(false))
            .collect();
        if !matched.is_empty() {
            return matched;
        }
    }
    WestgardRule::ALL.to_vec()
}

pub(crate) fn validate_code(raw: &str, label: &str, max_len: usize) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > max_len {
        return Err(ApiError::validation(format!(
            "{label} không hợp lệ (độ dài 1..{max_len} ký tự)."
        )));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ApiError::validation(format!(
            "{label} không được chứa khoảng trắng hoặc ký tự điều khiển."
        )));
    }
    ensure_zero_pii_text(trimmed)?;
    Ok(trimmed.to_owned())
}

pub(crate) fn validate_text(raw: &str, label: &str, max_len: usize) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > max_len {
        return Err(ApiError::validation(format!(
            "{label} không hợp lệ (độ dài 1..{max_len} ký tự)."
        )));
    }
    if trimmed.chars().any(|c| c.is_control() && c != '\n') {
        return Err(ApiError::validation(format!(
            "{label} chứa ký tự điều khiển không hợp lệ."
        )));
    }
    ensure_zero_pii_text(trimmed)?;
    Ok(trimmed.to_owned())
}

pub(crate) fn normalize_opt_text(
    raw: Option<String>,
    max_len: usize,
    label: &str,
) -> Result<Option<String>, ApiError> {
    match raw {
        None => Ok(None),
        Some(v) => {
            let trimmed = v.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            if trimmed.chars().count() > max_len {
                return Err(ApiError::validation(format!(
                    "{label} tối đa {max_len} ký tự."
                )));
            }
            if trimmed.chars().any(|c| c.is_control() && c != '\n') {
                return Err(ApiError::validation(format!(
                    "{label} chứa ký tự điều khiển không hợp lệ."
                )));
            }
            ensure_zero_pii_text(trimmed)?;
            Ok(Some(trimmed.to_owned()))
        }
    }
}

fn normalize_data_type(raw: &str) -> Result<String, ApiError> {
    let up = raw.trim().to_ascii_uppercase();
    if ALLOWED_DATA_TYPES.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(ApiError::validation(
            "Kiểu dữ liệu xét nghiệm không hợp lệ (chỉ hỗ trợ: QUANT, SEMI_QUANT, QUAL).",
        ))
    }
}

fn normalize_tea_source(raw: &str) -> Result<String, ApiError> {
    let up = raw.trim().to_ascii_uppercase();
    if ALLOWED_TEA_SOURCES.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(ApiError::validation(
            "Nguồn chuẩn TEa không hợp lệ (chỉ hỗ trợ: CLIA, RICOS, BV, LAB, OTHER).",
        ))
    }
}

fn validate_tea_percent(raw: Option<f64>) -> Result<Option<f64>, ApiError> {
    match raw {
        None => Ok(None),
        Some(v) => {
            if !v.is_finite() || v <= 0.0 || v > 1000.0 {
                return Err(ApiError::validation(
                    "Giới hạn sai số tổng cho phép (TEa %) phải lớn hơn 0 và <= 1000.",
                ));
            }
            Ok(Some(round_n(v, 3)))
        }
    }
}

fn validate_decimal_places(val: i32) -> Result<i32, ApiError> {
    if !(0..=6).contains(&val) {
        return Err(ApiError::validation(
            "Số chữ số thập phân làm tròn (`decimal_places`) phải từ 0 đến 6.",
        ));
    }
    Ok(val)
}

fn build_ref_range_json(
    mut base: serde_json::Value,
    tea_source: Option<Option<String>>,
    decimal_places: Option<i32>,
) -> Result<serde_json::Value, ApiError> {
    if !base.is_object() {
        return Err(ApiError::validation(
            "`ref_range_json` phải là đối tượng JSON.",
        ));
    }
    if let Some(map) = base.as_object_mut() {
        if let Some(ts) = tea_source {
            match ts {
                Some(s) => {
                    map.insert("tea_source".to_owned(), serde_json::Value::String(s));
                }
                None => {
                    map.remove("tea_source");
                }
            }
        } else if let Some(existing_ts) = map.get("tea_source") {
            let valid_ts = existing_ts.as_str().ok_or_else(|| {
                ApiError::validation("`ref_range_json.tea_source` phải là chuỗi hợp lệ.")
            })?;
            let normalized = normalize_tea_source(valid_ts)?;
            map.insert(
                "tea_source".to_owned(),
                serde_json::Value::String(normalized),
            );
        }

        if let Some(dp) = decimal_places {
            map.insert(
                "decimal_places".to_owned(),
                serde_json::Value::Number(serde_json::Number::from(dp)),
            );
        } else if let Some(existing_dp) = map.get("decimal_places") {
            let dp_i32 = existing_dp
                .as_i64()
                .and_then(|n| i32::try_from(n).ok())
                .ok_or_else(|| {
                    ApiError::validation(
                        "`ref_range_json.decimal_places` phải là số nguyên từ 0 đến 6.",
                    )
                })?;
            validate_decimal_places(dp_i32)?;
        }
    }
    let ser = serde_json::to_string(&base)
        .map_err(|_| ApiError::validation("`ref_range_json` không hợp lệ."))?;
    if ser.len() > 16 * 1024 {
        return Err(ApiError::validation("`ref_range_json` tối đa 16 KB."));
    }
    ensure_zero_pii_json(&base)?;
    Ok(base)
}

fn validate_semi_quant_scale(
    data_type: &str,
    raw: Option<serde_json::Value>,
) -> Result<Option<serde_json::Value>, ApiError> {
    let Some(val) = raw else {
        return Ok(None);
    };
    ensure_zero_pii_json(&val)?;
    if data_type == "QUANT" {
        return Ok(None);
    }
    if !val.is_object() {
        return Err(ApiError::validation(
            "`semi_quant_scale_json` phải là đối tượng JSON.",
        ));
    }
    let ser = serde_json::to_string(&val)
        .map_err(|_| ApiError::validation("`semi_quant_scale_json` không hợp lệ."))?;
    if ser.len() > 16 * 1024 {
        return Err(ApiError::validation(
            "`semi_quant_scale_json` tối đa 16 KB.",
        ));
    }
    ensure_zero_pii_json(&val)?;
    Ok(Some(val))
}

fn normalize_qc_level(raw: &str) -> Result<String, ApiError> {
    let up = raw.trim().to_ascii_uppercase();
    if ALLOWED_QC_LEVELS.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(ApiError::validation(
            "Mức nồng độ QC (`level`) chỉ hỗ trợ: L1, L2, L3.",
        ))
    }
}

fn normalize_limit_source(raw: &str) -> Result<String, ApiError> {
    let up = raw.trim().to_ascii_uppercase();
    if ALLOWED_LIMIT_SOURCES.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(ApiError::validation(
            "Nguồn thiết lập mốc kiểm soát không hợp lệ (LAB_ESTABLISHED, MANUFACTURER, PEER_GROUP, CLONE_EP26A, CLSI_C24_SUGGESTED).",
        ))
    }
}

fn validate_lot_dates(
    closed_expiry_date: NaiveDate,
    open_date: Option<NaiveDate>,
    open_expiry_date: Option<NaiveDate>,
) -> Result<(), ApiError> {
    if let Some(od) = open_date
        && od > closed_expiry_date
    {
        return Err(ApiError::validation(
            "Ngày mở nắp (`open_date`) không được muộn hơn hạn dùng đóng nắp (`closed_expiry_date`).",
        ));
    }
    if let (Some(od), Some(oe)) = (open_date, open_expiry_date)
        && oe < od
    {
        return Err(ApiError::validation(
            "Hạn dùng sau mở nắp (`open_expiry_date`) không thể sớm hơn ngày mở nắp (`open_date`).",
        ));
    }
    if let Some(oe) = open_expiry_date
        && oe > closed_expiry_date
    {
        return Err(ApiError::validation(
            "Hạn dùng sau mở nắp không được vượt quá hạn dùng đóng nắp (`closed_expiry_date`).",
        ));
    }
    Ok(())
}

async fn lock_iqc_ops(tx: &mut TenantTx<'_>, tenant_id: Uuid) -> Result<(), ApiError> {
    sqlx::query("SELECT app.lock_iqc_operations($1)")
        .bind(tenant_id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(map_catalog_write_err)?;
    Ok(())
}

pub(crate) fn map_catalog_write_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        match db_err.code().as_deref() {
            Some("P0001")
                if db_err.message().contains("ky IQC") || db_err.message().contains("Ky IQC") =>
            {
                return ApiError::record_locked(
                    "Kỳ nội kiểm IQC đã chốt sổ, không thể thay đổi khoa/bộ phận liên quan.",
                );
            }
            Some("23505") => {
                return ApiError::conflict(
                    "Mã xét nghiệm, liên kết lô hoặc ánh xạ đã tồn tại trong phòng xét nghiệm.",
                );
            }
            Some("42501") => {
                if db_err.message().contains("CLSI C24") {
                    return ApiError::conflict(
                        "Mốc giới hạn kiểm soát CLSI C24 đã có điểm IQC gắn vào, không thể sửa/xóa trực tiếp.",
                    );
                }
                return ApiError::forbidden();
            }
            Some("23503") => {
                return ApiError::validation(
                    "Tham chiếu thiết bị / xét nghiệm / lô QC không tồn tại trong phòng xét nghiệm.",
                );
            }
            Some("23514") => {
                return ApiError::validation(
                    "Dữ liệu danh mục không hợp lệ theo ràng buộc toàn vẹn cơ sở dữ liệu.",
                );
            }
            _ => {}
        }
    }
    tracing::error!(error = %err, "mod003_catalogs: lỗi ghi CSDL");
    ApiError::database_unavailable()
}
