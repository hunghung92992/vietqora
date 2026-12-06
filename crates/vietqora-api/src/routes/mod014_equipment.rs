//! Phân hệ `MOD-014` — Cụm Thiết bị, Dụng cụ đo & Cấu hình LIS (`equipment`, `equipment_maintenance_logs`).
//!
//! Quy tắc bắt buộc (`WEB_SPEC.md v3.0-RS §1.4 & §3.2`, `M03`):
//! - 100% truy vấn CSDL đi qua [`vietqora_db::TenantTx`] (`SET LOCAL ROLE vietqora_api` + RLS).
//! - 4 nhóm thiết bị: `MAIN_ANALYZER`, `SUPPORT_EQUIPMENT`, `MEASURING_TOOL` (1 dụng cụ = 1 dòng), `IT_INFRA`.
//! - 4 kiểu kết nối LIS: `TCP_IP`, `SERIAL`, `FILE`, `NONE` kèm kiểm định thông số nghiêm ngặt.
//! - Khóa Tài chính 2 lớp (`VIEW_INVENTORY_FINANCIAL`): lược bỏ hoàn toàn `cost_amount` khỏi JSON
//!   response khi thiếu cờ; trả `403 Forbidden` nếu cố ghi `cost_amount` trái phép.
//! - Khóa `VIEWER` 2 lớp: chặn `403 Forbidden` mọi thao tác ghi.
//! - Mọi thao tác tạo/sửa thiết bị và ghi nhật ký BT/HC/Sửa chữa đều ghi `audit_logs` bất biến.

use std::net::IpAddr;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Duration, NaiveDate, Utc};
use serde::{Deserialize, Deserializer, Serialize};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{
    ApiError, ApiResponse, AuditRecordInput, ConnectionType, DeviceStatus, PermissionFlag,
    RoleCode, TenantContext, ZeroPiiString,
};

use crate::auth::require_write;
use crate::routes::auth::{extract_client_ip, validate_human_name};
use crate::routes::files::module_is_enabled_for_tenant;
use crate::state::AppState;

const ALLOWED_GROUP_TYPES: [&str; 4] = [
    "MAIN_ANALYZER",
    "SUPPORT_EQUIPMENT",
    "MEASURING_TOOL",
    "IT_INFRA",
];

const ALLOWED_PROTOCOLS: [&str; 4] = ["ASTM_1394", "HL7_V2", "RAW_ASCII", "NONE"];

const ALLOWED_LOG_TYPES: [&str; 6] = [
    "MAINTENANCE",
    "CALIBRATION",
    "REPAIR",
    "USAGE_LOG",
    "DECONTAMINATION",
    "DECOMMISSION",
];

const ALLOWED_DECON_REASONS: [&str; 4] = ["CALIBRATION", "MAINTENANCE", "REPAIR", "LIQUIDATION"];

const ALLOWED_DECON_POST_STATUSES: [&str; 4] = [
    "NORMAL",
    "SENT_CALIBRATION",
    "SENT_REPAIR",
    "LIQUIDATION",
];

const ALLOWED_CAL_RESULTS: [&str; 3] = ["PASS", "FAIL", "PASS_WITH_CORRECTION"];

const ALLOWED_DIRECTOR_DECISIONS: [&str; 2] = ["PENDING", "APPROVED_TRANSFER"];

const ALLOWED_DIRECTOR_TARGETS: [&str; 3] = ["APPRAISAL", "REPAIR", "MAINTENANCE"];

const DECOMMISSION_META_KEYS: [&str; 7] = [
    "decommission_reason",
    "decommission_request",
    "director_decision",
    "director_transfer_targets",
    "director_notes",
    "decommission_date",
    "decommission_log_id",
];

const ALLOWED_SERIAL_PARITIES: [&str; 6] = ["N", "E", "O", "NONE", "EVEN", "ODD"];

const CALIBRATION_WARN_DAYS: i64 = 30;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/equipment", get(list_equipment).post(create_equipment))
        .route("/api/v1/equipment/logs", get(list_lab_equipment_logs))
        .route("/api/v1/equipment/{id}", patch(update_equipment))
        .route(
            "/api/v1/equipment/{id}/maintenance-logs",
            get(list_maintenance_logs).post(create_maintenance_log),
        )
        .route(
            "/api/v1/equipment/{id}/usage-logs/{month}",
            get(get_equipment_usage_log).put(upsert_equipment_usage_log),
        )
}

/// Kiểm tra quyền xem & ghi giá trị tài chính (`VIEW_INVENTORY_FINANCIAL`).
/// `VIEWER` bị khóa tuyệt đối ngay cả khi có cấu hình bất thường.
pub(crate) fn can_view_financial(ctx: &TenantContext) -> bool {
    !ctx.is_viewer() && ctx.has_flag(PermissionFlag::ViewInventoryFinancial)
}

pub(crate) fn ensure_lab_read_access(ctx: &TenantContext) -> Result<(), ApiError> {
    ctx.ensure_user_active()?;
    if ctx.role == RoleCode::SuperAdmin {
        if ctx.super_session_id.is_none() {
            return Err(ApiError::forbidden());
        }
    } else {
        ctx.ensure_lab_active()?;
    }
    Ok(())
}

/// Ngày nghiệp vụ chuẩn Việt Nam (`Asia/Ho_Chi_Minh`, UTC+7) đồng bộ với trigger FEFO tầng DB.
pub(crate) fn vietnam_today() -> NaiveDate {
    (Utc::now() + Duration::hours(7)).date_naive()
}

/// Helper Serde phân biệt giữa trường bị bỏ qua (`None`) và trường truyền tường minh `null` (`Some(None)`).
pub(crate) fn deserialize_double_option<'de, T, D>(
    deserializer: D,
) -> Result<Option<Option<T>>, D::Error>
where
    T: Deserialize<'de>,
    D: Deserializer<'de>,
{
    Deserialize::deserialize(deserializer).map(Some)
}

/// Cưỡng chế Zero-PII cho mọi trường văn bản đầu vào (`422 PII_REJECTED`).
pub(crate) fn ensure_zero_pii_text(value: &str) -> Result<(), ApiError> {
    ZeroPiiString::try_new(value.to_owned()).map(|_| ())
}

/// Kiểm tra đệ quy Zero-PII trên giá trị JSONB (ví dụ `lis_driver_profile`).
pub(crate) fn ensure_zero_pii_json(val: &serde_json::Value) -> Result<(), ApiError> {
    match val {
        serde_json::Value::String(s) => ensure_zero_pii_text(s),
        serde_json::Value::Array(arr) => {
            for item in arr {
                ensure_zero_pii_json(item)?;
            }
            Ok(())
        }
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                ensure_zero_pii_text(k)?;
                ensure_zero_pii_json(v)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

/// Kiểm tra ngữ cảnh Lab hợp lệ + gói `module_code` đang được kích hoạt trên `tenants.enabled_modules`.
pub(crate) async fn ensure_module_enabled(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    module_code: &str,
) -> Result<(), ApiError> {
    if ctx.role == RoleCode::SuperAdmin && ctx.super_session_id.is_none() {
        return Err(ApiError::forbidden());
    }
    let tenant_id = tx.tenant_id();
    let enabled_modules: Option<Vec<String>> = sqlx::query_scalar(
        "SELECT enabled_modules FROM public.tenants WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, module_code, "ensure_module_enabled: lỗi đọc tenants");
        ApiError::database_unavailable()
    })?;

    let Some(mods) = enabled_modules else {
        return Err(ApiError::not_found("Không tìm thấy phòng xét nghiệm."));
    };
    if !module_is_enabled_for_tenant(&mods, module_code) {
        return Err(ApiError::forbidden());
    }
    Ok(())
}

pub(crate) async fn ensure_mod014_enabled(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
) -> Result<(), ApiError> {
    ensure_module_enabled(tx, ctx, "MOD-014").await
}

fn can_manage_equipment_lifecycle(ctx: &TenantContext) -> bool {
    !ctx.is_viewer()
        && matches!(
            ctx.role,
            RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::Qa
        )
}

fn validate_lis_driver_profile(
    profile: Option<serde_json::Value>,
) -> Result<Option<serde_json::Value>, ApiError> {
    let Some(val) = profile else {
        return Ok(None);
    };
    if !val.is_object() {
        return Err(ApiError::validation(
            "Cấu hình driver LIS (`lis_driver_profile`) phải là đối tượng JSON.",
        ));
    }
    let serialized = serde_json::to_string(&val)
        .map_err(|_| ApiError::validation("Cấu hình driver LIS không hợp lệ."))?;
    if serialized.len() > 32 * 1024 {
        return Err(ApiError::validation(
            "Cấu hình driver LIS tối đa 32 KB.",
        ));
    }
    ensure_zero_pii_json(&val)?;
    Ok(Some(val))
}

// =============================================================================
// DTOs
// =============================================================================

#[derive(Debug, Deserialize)]
pub struct ListEquipmentQuery {
    #[serde(default)]
    pub group_type: Option<String>,
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EquipmentDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub code: String,
    pub name: String,
    pub department: String,
    pub group_type: String,
    pub model: String,
    pub serial_number: Option<String>,
    pub manufacturer: Option<String>,
    pub country_of_origin: Option<String>,
    pub commissioned_date: Option<NaiveDate>,
    pub operating_range: Option<String>,
    pub manager_name: Option<String>,
    pub manager_phone: Option<String>,
    pub calibration_interval_months: Option<i32>,
    pub requires_calibration: bool,
    pub qtql014_meta: serde_json::Value,
    pub protocol: String,
    pub connection_config: ConnectionType,
    pub lis_driver_profile: Option<serde_json::Value>,
    pub maintenance_interval_days: i32,
    pub last_maintenance_date: Option<NaiveDate>,
    pub next_calibration_date: Option<NaiveDate>,
    pub status: DeviceStatus,
    pub calibration_status: &'static str,
    pub version: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct EquipmentSummaryCounts {
    pub total: usize,
    pub active: usize,
    pub maintenance: usize,
    pub broken: usize,
    pub retired: usize,
    pub calibration_due_soon: usize,
    pub calibration_overdue: usize,
}

#[derive(Debug, Serialize)]
pub struct EquipmentListResponse {
    pub tenant_id: Uuid,
    pub items: Vec<EquipmentDto>,
    pub total: usize,
    pub summary: EquipmentSummaryCounts,
}

#[derive(Debug, Deserialize)]
pub struct CreateEquipmentRequest {
    pub code: String,
    pub name: String,
    #[serde(default)]
    pub department: Option<String>,
    pub group_type: String,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default)]
    pub serial_number: Option<String>,
    #[serde(default)]
    pub manufacturer: Option<String>,
    #[serde(default)]
    pub country_of_origin: Option<String>,
    #[serde(default)]
    pub commissioned_date: Option<NaiveDate>,
    #[serde(default)]
    pub operating_range: Option<String>,
    #[serde(default)]
    pub manager_name: Option<String>,
    #[serde(default)]
    pub manager_phone: Option<String>,
    #[serde(default)]
    pub calibration_interval_months: Option<i32>,
    #[serde(default)]
    pub requires_calibration: Option<bool>,
    #[serde(default)]
    pub qtql014_meta: Option<serde_json::Value>,
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub connection_config: Option<ConnectionType>,
    #[serde(default)]
    pub lis_driver_profile: Option<serde_json::Value>,
    #[serde(default)]
    pub maintenance_interval_days: Option<i32>,
    #[serde(default)]
    pub last_maintenance_date: Option<NaiveDate>,
    #[serde(default)]
    pub next_calibration_date: Option<NaiveDate>,
    #[serde(default)]
    pub status: Option<DeviceStatus>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateEquipmentRequest {
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub group_type: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub serial_number: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub manufacturer: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub country_of_origin: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub commissioned_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub operating_range: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub manager_name: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub manager_phone: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub calibration_interval_months: Option<Option<i32>>,
    #[serde(default)]
    pub requires_calibration: Option<bool>,
    #[serde(default)]
    pub qtql014_meta: Option<serde_json::Value>,
    #[serde(default)]
    pub protocol: Option<String>,
    #[serde(default)]
    pub connection_config: Option<ConnectionType>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub lis_driver_profile: Option<Option<serde_json::Value>>,
    #[serde(default)]
    pub maintenance_interval_days: Option<i32>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub last_maintenance_date: Option<Option<NaiveDate>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub next_calibration_date: Option<Option<NaiveDate>>,
    #[serde(default)]
    pub status: Option<DeviceStatus>,
}

#[derive(Debug, Serialize)]
pub struct MaintenanceLogEvidenceDto {
    pub id: Uuid,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub slot_code: Option<String>,
    pub sha256: String,
    pub uploaded_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct MaintenanceLogDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub equipment_id: Uuid,
    pub log_type: String,
    pub reported_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub downtime_minutes: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_amount: Option<f64>,
    pub performed_by: Option<String>,
    pub notes: Option<String>,
    pub details_json: serde_json::Value,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
    pub evidence_files: Vec<MaintenanceLogEvidenceDto>,
}

#[derive(Debug, Serialize)]
pub struct MaintenanceLogsListResponse {
    pub equipment_id: Uuid,
    pub items: Vec<MaintenanceLogDto>,
    pub total: usize,
    pub total_downtime_minutes: i64,
}

#[derive(Debug, Deserialize)]
pub struct ListDeviceLogsQuery {
    #[serde(default)]
    pub log_type: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListLabEquipmentLogsQuery {
    #[serde(default)]
    pub log_type: Option<String>,
    #[serde(default)]
    pub equipment_id: Option<Uuid>,
    #[serde(default)]
    pub limit: Option<i64>,
    pub offset: Option<i64>,
}

#[derive(Debug, Serialize)]
pub struct EquipmentLogWithDeviceDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub equipment_id: Uuid,
    pub equipment_code: String,
    pub equipment_name: String,
    pub equipment_model: String,
    pub equipment_serial_number: Option<String>,
    pub equipment_department: String,
    pub equipment_status: DeviceStatus,
    pub log_type: String,
    pub reported_at: Option<DateTime<Utc>>,
    pub started_at: Option<DateTime<Utc>>,
    pub completed_at: Option<DateTime<Utc>>,
    pub downtime_minutes: Option<i32>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub cost_amount: Option<f64>,
    pub performed_by: Option<String>,
    pub notes: Option<String>,
    pub details_json: serde_json::Value,
    pub created_by: Option<Uuid>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct EquipmentLogsListResponse {
    pub tenant_id: Uuid,
    pub items: Vec<EquipmentLogWithDeviceDto>,
    pub total: usize,
}

#[derive(Debug, Deserialize)]
pub struct UpsertUsageLogRequest {
    pub expected_updated_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub daily: serde_json::Value,
    #[serde(default)]
    pub weekly: serde_json::Value,
    #[serde(default)]
    pub monthly: serde_json::Value,
    #[serde(default)]
    pub custom_labels: Option<serde_json::Value>,
    #[serde(default)]
    pub notes: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct EquipmentUsageLogResponse {
    pub equipment_id: Uuid,
    pub equipment_code: String,
    pub equipment_name: String,
    pub month: String,
    pub exists: bool,
    pub log_id: Option<Uuid>,
    pub data: serde_json::Value,
    pub updated_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMaintenanceLogRequest {
    pub log_type: String,
    #[serde(default)]
    pub reported_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub started_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub completed_at: Option<DateTime<Utc>>,
    #[serde(default)]
    pub downtime_minutes: Option<i32>,
    #[serde(default)]
    pub cost_amount: Option<f64>,
    #[serde(default)]
    pub performed_by: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub details_json: Option<serde_json::Value>,
    /// Tùy chọn đồng bộ trạng thái thiết bị ngay khi ghi nhận sự cố / bảo trì / hoàn tất hiệu chuẩn.
    #[serde(default)]
    pub update_equipment_status: Option<DeviceStatus>,
    /// Tùy chọn cập nhật hạn hiệu chuẩn tiếp theo của thiết bị.
    #[serde(default)]
    pub next_calibration_date: Option<NaiveDate>,
}

struct RawEquipmentRow {
    id: Uuid,
    tenant_id: Uuid,
    code: String,
    name: String,
    department: String,
    group_type: String,
    model: String,
    serial_number: Option<String>,
    manufacturer: Option<String>,
    country_of_origin: Option<String>,
    commissioned_date: Option<NaiveDate>,
    operating_range: Option<String>,
    manager_name: Option<String>,
    manager_phone: Option<String>,
    calibration_interval_months: Option<i32>,
    requires_calibration: bool,
    qtql014_meta: serde_json::Value,
    protocol: String,
    connection_config: serde_json::Value,
    lis_driver_profile: Option<serde_json::Value>,
    maintenance_interval_days: i32,
    last_maintenance_date: Option<NaiveDate>,
    next_calibration_date: Option<NaiveDate>,
    status: String,
    version: i64,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> for RawEquipmentRow {
    fn from_row(row: &'r sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            code: row.try_get("code")?,
            name: row.try_get("name")?,
            department: row.try_get("department")?,
            group_type: row.try_get("group_type")?,
            model: row.try_get("model")?,
            serial_number: row.try_get("serial_number")?,
            manufacturer: row.try_get("manufacturer")?,
            country_of_origin: row.try_get("country_of_origin")?,
            commissioned_date: row.try_get("commissioned_date")?,
            operating_range: row.try_get("operating_range")?,
            manager_name: row.try_get("manager_name")?,
            manager_phone: row.try_get("manager_phone")?,
            calibration_interval_months: row.try_get("calibration_interval_months")?,
            requires_calibration: row.try_get("requires_calibration")?,
            qtql014_meta: row.try_get("qtql014_meta")?,
            protocol: row.try_get("protocol")?,
            connection_config: row.try_get("connection_config")?,
            lis_driver_profile: row.try_get("lis_driver_profile")?,
            maintenance_interval_days: row.try_get("maintenance_interval_days")?,
            last_maintenance_date: row.try_get("last_maintenance_date")?,
            next_calibration_date: row.try_get("next_calibration_date")?,
            status: row.try_get("status")?,
            version: row.try_get("version")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

fn parse_device_status(raw: &str) -> Result<DeviceStatus, ApiError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "ACTIVE" => Ok(DeviceStatus::Active),
        "MAINTENANCE" => Ok(DeviceStatus::Maintenance),
        "BROKEN" => Ok(DeviceStatus::Broken),
        "RETIRED" => Ok(DeviceStatus::Retired),
        _ => Err(ApiError::validation(
            "Trạng thái thiết bị (`status`) không hợp lệ (hỗ trợ: ACTIVE, MAINTENANCE, BROKEN, RETIRED).",
        )),
    }
}

fn device_status_str(s: DeviceStatus) -> &'static str {
    match s {
        DeviceStatus::Active => "ACTIVE",
        DeviceStatus::Maintenance => "MAINTENANCE",
        DeviceStatus::Broken => "BROKEN",
        DeviceStatus::Retired => "RETIRED",
    }
}

fn compute_calibration_status(
    status: DeviceStatus,
    next_cal: Option<NaiveDate>,
    today: NaiveDate,
) -> &'static str {
    if status == DeviceStatus::Retired {
        return "NONE";
    }
    let Some(due) = next_cal else {
        return "NONE";
    };
    let delta = (due - today).num_days();
    if delta < 0 {
        "OVERDUE"
    } else if delta <= CALIBRATION_WARN_DAYS {
        "DUE_SOON"
    } else {
        "OK"
    }
}

fn map_equipment_row(r: RawEquipmentRow, today: NaiveDate) -> EquipmentDto {
    let status = parse_device_status(&r.status).unwrap_or(DeviceStatus::Active);
    let connection_config =
        serde_json::from_value::<ConnectionType>(r.connection_config).unwrap_or(ConnectionType::None);
    let calibration_status = compute_calibration_status(status, r.next_calibration_date, today);

    EquipmentDto {
        id: r.id,
        tenant_id: r.tenant_id,
        code: r.code,
        name: r.name,
        department: r.department,
        group_type: r.group_type,
        model: r.model,
        serial_number: r.serial_number,
        manufacturer: r.manufacturer,
        country_of_origin: r.country_of_origin,
        commissioned_date: r.commissioned_date,
        operating_range: r.operating_range,
        manager_name: r.manager_name,
        manager_phone: r.manager_phone,
        calibration_interval_months: r.calibration_interval_months,
        requires_calibration: r.requires_calibration,
        qtql014_meta: r.qtql014_meta,
        protocol: r.protocol,
        connection_config,
        lis_driver_profile: r.lis_driver_profile,
        maintenance_interval_days: r.maintenance_interval_days,
        last_maintenance_date: r.last_maintenance_date,
        next_calibration_date: r.next_calibration_date,
        status,
        calibration_status,
        version: r.version,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

// =============================================================================
// Handlers — Thiết bị & Dụng cụ đo LIS
// =============================================================================

/// `GET /api/v1/equipment` — Danh sách thiết bị của Lab hiện tại kèm bộ lọc 4 nhóm & tổng hợp KPI.
async fn list_equipment(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListEquipmentQuery>,
) -> Result<ApiResponse<EquipmentListResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;

    let group_filter = match query
        .group_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(normalize_group_type(raw)?),
        None => None,
    };

    let status_filter = match query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(device_status_str(parse_device_status(raw)?).to_owned()),
        None => None,
    };

    let dept_filter = query
        .department
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_ascii_uppercase);

    let q_filter = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like(&s.to_ascii_lowercase())));

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let rows: Vec<RawEquipmentRow> = sqlx::query_as(
        r#"
        SELECT
            id, tenant_id, code, name, department, group_type, model, serial_number,
            manufacturer, country_of_origin, commissioned_date, operating_range,
            manager_name, manager_phone, calibration_interval_months, requires_calibration,
            qtql014_meta,
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status::text AS status, version,
            created_at, updated_at
        FROM public.equipment
        WHERE tenant_id = $1
          AND is_deleted = false
          AND ($2::text IS NULL OR group_type = $2)
          AND ($3::text IS NULL OR status::text = $3)
          AND ($4::text IS NULL OR upper(department) = $4)
          AND (
              $5::text IS NULL
              OR lower(code) LIKE $5 ESCAPE '\'
              OR lower(name) LIKE $5 ESCAPE '\'
              OR lower(model) LIKE $5 ESCAPE '\'
              OR lower(COALESCE(serial_number, '')) LIKE $5 ESCAPE '\'
              OR lower(COALESCE(manufacturer, '')) LIKE $5 ESCAPE '\'
          )
        ORDER BY
          CASE group_type
            WHEN 'MAIN_ANALYZER' THEN 1
            WHEN 'SUPPORT_EQUIPMENT' THEN 2
            WHEN 'MEASURING_TOOL' THEN 3
            ELSE 4
          END,
          code ASC
        "#,
    )
    .bind(tenant_id)
    .bind(&group_filter)
    .bind(&status_filter)
    .bind(&dept_filter)
    .bind(&q_filter)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "list_equipment: lỗi đọc public.equipment");
        ApiError::database_unavailable()
    })?;

    // Tổng hợp KPI toàn Lab trực tiếp bằng SQL aggregate (tránh nạp toàn bộ bảng về RAM)
    let today = vietnam_today();
    let warn_limit = today
        .checked_add_days(chrono::Days::new(CALIBRATION_WARN_DAYS as u64))
        .unwrap_or(today);

    let (total_c, active_c, maint_c, broken_c, retired_c, due_soon_c, overdue_c): (
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
        i64,
    ) = sqlx::query_as(
        r#"
        SELECT
            COUNT(*)::bigint,
            COUNT(*) FILTER (WHERE status = 'ACTIVE')::bigint,
            COUNT(*) FILTER (WHERE status = 'MAINTENANCE')::bigint,
            COUNT(*) FILTER (WHERE status = 'BROKEN')::bigint,
            COUNT(*) FILTER (WHERE status = 'RETIRED')::bigint,
            COUNT(*) FILTER (
                WHERE status <> 'RETIRED'
                  AND next_calibration_date IS NOT NULL
                  AND next_calibration_date >= $2
                  AND next_calibration_date <= $3
            )::bigint,
            COUNT(*) FILTER (
                WHERE status <> 'RETIRED'
                  AND next_calibration_date IS NOT NULL
                  AND next_calibration_date < $2
            )::bigint
        FROM public.equipment
        WHERE tenant_id = $1 AND is_deleted = false
        "#,
    )
    .bind(tenant_id)
    .bind(today)
    .bind(warn_limit)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "list_equipment: lỗi tổng hợp KPI thiết bị");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let summary = EquipmentSummaryCounts {
        total: usize::try_from(total_c.max(0)).unwrap_or(0),
        active: usize::try_from(active_c.max(0)).unwrap_or(0),
        maintenance: usize::try_from(maint_c.max(0)).unwrap_or(0),
        broken: usize::try_from(broken_c.max(0)).unwrap_or(0),
        retired: usize::try_from(retired_c.max(0)).unwrap_or(0),
        calibration_due_soon: usize::try_from(due_soon_c.max(0)).unwrap_or(0),
        calibration_overdue: usize::try_from(overdue_c.max(0)).unwrap_or(0),
    };

    let items: Vec<EquipmentDto> = rows
        .into_iter()
        .map(|r| map_equipment_row(r, today))
        .collect();
    let total = items.len();

    Ok(ApiResponse::ok(EquipmentListResponse {
        tenant_id,
        items,
        total,
        summary,
    }))
}

/// `POST /api/v1/equipment` — Thêm thiết bị / dụng cụ đo mới (quy tắc 1 dụng cụ đo = 1 dòng).
async fn create_equipment(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateEquipmentRequest>,
) -> Result<(StatusCode, ApiResponse<EquipmentDto>), ApiError> {
    require_write(&ctx)?;
    let ip_addr = extract_client_ip(&headers);

    let code = normalize_equipment_code(&req.code)?;
    ensure_zero_pii_text(&code)?;
    let name = validate_human_name(&req.name, "Tên thiết bị / dụng cụ", 2, 200)?;
    ensure_zero_pii_text(&name)?;
    let group_type = normalize_group_type(&req.group_type)?;
    let department = normalize_department(req.department.as_deref())?;
    let model = match req.model.as_deref() {
        Some(m) if !m.trim().is_empty() => {
            let v = validate_human_name(m, "Model thiết bị", 1, 150)?;
            ensure_zero_pii_text(&v)?;
            v
        }
        _ => String::new(),
    };
    let serial_number = match req.serial_number.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => {
            let v = validate_human_name(s, "Số serial / Mã hiệu chuẩn", 1, 128)?;
            ensure_zero_pii_text(&v)?;
            Some(v)
        }
        _ => None,
    };

    // Quy tắc 1 dụng cụ đo = 1 dòng (`WEB_SPEC.md §3.2`): bắt buộc có mã định danh riêng hoặc số serial
    if group_type == "MEASURING_TOOL" && serial_number.is_none() {
        return Err(ApiError::validation(
            "Dụng cụ đo lường (Pipet, nhiệt kế...) bắt buộc khai báo Số serial / Mã hiệu chuẩn riêng biệt (quy tắc 1 chiếc = 1 dòng).",
        ));
    }

    let protocol = normalize_protocol(req.protocol.as_deref())?;
    let raw_conn = req.connection_config.unwrap_or(ConnectionType::None);
    let connection_config = validate_and_normalize_connection_config(&protocol, raw_conn)?;
    let lis_driver_profile = validate_lis_driver_profile(req.lis_driver_profile)?;

    // Khóa Lớp 2: cấu hình LIS / Edge Bridge yêu cầu cờ `MANAGE_LIS_BRIDGE_SANDBOX`
    let touches_lis_config = protocol != "NONE"
        || !matches!(connection_config, ConnectionType::None)
        || lis_driver_profile.is_some();
    if touches_lis_config && !ctx.has_flag(PermissionFlag::ManageLisBridgeSandbox) {
        return Err(ApiError::forbidden());
    }

    let manufacturer = validate_optional_text(req.manufacturer.as_deref(), "Hãng sản xuất", 150)?;
    let country_of_origin =
        validate_optional_text(req.country_of_origin.as_deref(), "Nước sản xuất", 100)?;
    let operating_range =
        validate_optional_text(req.operating_range.as_deref(), "Giới hạn thường dùng", 200)?;
    let manager_name =
        validate_optional_text(req.manager_name.as_deref(), "Người quản lý thiết bị", 120)?;
    let manager_phone = validate_optional_phone(req.manager_phone.as_deref())?;
    let calibration_interval_months =
        validate_calibration_interval_months(req.calibration_interval_months)?;
    let requires_calibration = req.requires_calibration.unwrap_or_else(|| {
        group_type == "MEASURING_TOOL"
            || req.next_calibration_date.is_some()
            || calibration_interval_months.is_some_and(|m| m > 0)
    });
    let mut qtql014_meta = match req.qtql014_meta {
        Some(v) => validate_json_object(v, "Hồ sơ XN.QTQL.014")?,
        None => serde_json::json!({}),
    };
    if meta_touches_decommission(&qtql014_meta) && !can_manage_equipment_lifecycle(&ctx) {
        return Err(ApiError::forbidden());
    }

    let interval_days = req.maintenance_interval_days.unwrap_or(180);
    if !(0..=3650).contains(&interval_days) {
        return Err(ApiError::validation(
            "Chu kỳ bảo trì / hiệu chuẩn (`maintenance_interval_days`) phải từ 0 đến 3650 ngày.",
        ));
    }

    let status = req.status.unwrap_or(DeviceStatus::Active);
    if status == DeviceStatus::Retired && !can_manage_equipment_lifecycle(&ctx) {
        return Err(ApiError::forbidden());
    }
    if matches!(status, DeviceStatus::Broken | DeviceStatus::Retired) {
        stamp_status_changed_date(&mut qtql014_meta, vietnam_today(), false);
    }
    let conn_json = serde_json::to_value(&connection_config)
        .map_err(|_| ApiError::validation("Cấu hình kết nối LIS không hợp lệ."))?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let row: RawEquipmentRow = sqlx::query_as(
        r#"
        INSERT INTO public.equipment (
            tenant_id, code, name, department, group_type, model, serial_number,
            manufacturer, country_of_origin, commissioned_date, operating_range,
            manager_name, manager_phone, calibration_interval_months, requires_calibration,
            qtql014_meta,
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status
        )
        VALUES (
            $1, $2, $3, $4, $5, $6, $7,
            $8, $9, $10, $11,
            $12, $13, $14, $15,
            $16,
            $17, $18, $19, $20,
            $21, $22, $23::public.device_status
        )
        RETURNING
            id, tenant_id, code, name, department, group_type, model, serial_number,
            manufacturer, country_of_origin, commissioned_date, operating_range,
            manager_name, manager_phone, calibration_interval_months, requires_calibration,
            qtql014_meta,
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status::text AS status, version,
            created_at, updated_at
        "#,
    )
    .bind(tenant_id)
    .bind(&code)
    .bind(&name)
    .bind(&department)
    .bind(&group_type)
    .bind(&model)
    .bind(&serial_number)
    .bind(&manufacturer)
    .bind(&country_of_origin)
    .bind(req.commissioned_date)
    .bind(&operating_range)
    .bind(&manager_name)
    .bind(&manager_phone)
    .bind(calibration_interval_months)
    .bind(requires_calibration)
    .bind(&qtql014_meta)
    .bind(&protocol)
    .bind(&conn_json)
    .bind(&lis_driver_profile)
    .bind(interval_days)
    .bind(req.last_maintenance_date)
    .bind(req.next_calibration_date)
    .bind(device_status_str(status))
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_equipment_write_err)?;

    let audit_entry = AuditRecordInput {
        module_code: "MOD-014".to_owned(),
        action: "EQUIPMENT_CREATE".to_owned(),
        is_high_risk: false,
        before_json: None,
        after_json: Some(serde_json::json!({
            "equipment_id": row.id,
            "code": code,
            "name": name,
            "department": department,
            "group_type": group_type,
            "serial_number": serial_number,
            "manufacturer": manufacturer,
            "country_of_origin": country_of_origin,
            "commissioned_date": req.commissioned_date,
            "requires_calibration": requires_calibration,
            "calibration_interval_months": calibration_interval_months,
            "protocol": protocol,
            "connection_config": conn_json,
            "lis_driver_profile": lis_driver_profile,
            "status": status,
        })),
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    let dto = map_equipment_row(row, vietnam_today());
    Ok((StatusCode::CREATED, ApiResponse::ok(dto)))
}

/// `PATCH /api/v1/equipment/{id}` — Cập nhật thông tin thiết bị, cấu hình kết nối LIS & trạng thái.
async fn update_equipment(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(equipment_id): Path<Uuid>,
    Json(req): Json<UpdateEquipmentRequest>,
) -> Result<ApiResponse<EquipmentDto>, ApiError> {
    require_write(&ctx)?;
    let ip_addr = extract_client_ip(&headers);

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let existing: RawEquipmentRow = sqlx::query_as(
        r#"
        SELECT
            id, tenant_id, code, name, department, group_type, model, serial_number,
            manufacturer, country_of_origin, commissioned_date, operating_range,
            manager_name, manager_phone, calibration_interval_months, requires_calibration,
            qtql014_meta,
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status::text AS status, version,
            created_at, updated_at
        FROM public.equipment
        WHERE id = $1 AND tenant_id = $2 AND is_deleted = false
        FOR UPDATE
        "#,
    )
    .bind(equipment_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %equipment_id, "update_equipment: lỗi khóa thiết bị");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy thiết bị trong phòng xét nghiệm."))?;

    let existing_status = parse_device_status(&existing.status).unwrap_or(DeviceStatus::Active);
    let existing_conn = serde_json::from_value::<ConnectionType>(existing.connection_config.clone())
        .unwrap_or(ConnectionType::None);

    let before_snapshot = serde_json::json!({
        "equipment_id": existing.id,
        "code": existing.code,
        "name": existing.name,
        "department": existing.department,
        "group_type": existing.group_type,
        "model": existing.model,
        "serial_number": existing.serial_number,
        "manufacturer": existing.manufacturer,
        "country_of_origin": existing.country_of_origin,
        "commissioned_date": existing.commissioned_date,
        "operating_range": existing.operating_range,
        "manager_name": existing.manager_name,
        "manager_phone": existing.manager_phone,
        "calibration_interval_months": existing.calibration_interval_months,
        "requires_calibration": existing.requires_calibration,
        "qtql014_meta": existing.qtql014_meta,
        "protocol": existing.protocol,
        "connection_config": existing.connection_config,
        "lis_driver_profile": existing.lis_driver_profile,
        "maintenance_interval_days": existing.maintenance_interval_days,
        "last_maintenance_date": existing.last_maintenance_date,
        "next_calibration_date": existing.next_calibration_date,
        "status": existing_status,
    });

    let new_name = match req.name {
        Some(n) => {
            let v = validate_human_name(&n, "Tên thiết bị / dụng cụ", 2, 200)?;
            ensure_zero_pii_text(&v)?;
            v
        }
        None => existing.name,
    };
    let new_department = match req.department.as_deref() {
        Some(d) => normalize_department(Some(d))?,
        None => existing.department,
    };
    let new_group_type = match req.group_type.as_deref() {
        Some(g) => normalize_group_type(g)?,
        None => existing.group_type,
    };
    let new_model = match req.model {
        Some(m) => {
            let v = validate_human_name(&m, "Model thiết bị", 0, 150)?;
            ensure_zero_pii_text(&v)?;
            v
        }
        None => existing.model,
    };
    let new_serial = match req.serial_number {
        Some(Some(s)) if !s.trim().is_empty() => {
            let v = validate_human_name(&s, "Số serial / Mã hiệu chuẩn", 1, 128)?;
            ensure_zero_pii_text(&v)?;
            Some(v)
        }
        Some(_) => None,
        None => existing.serial_number,
    };
    if new_group_type == "MEASURING_TOOL" && new_serial.is_none() {
        return Err(ApiError::validation(
            "Dụng cụ đo lường bắt buộc có Số serial / Mã hiệu chuẩn riêng biệt (quy tắc 1 chiếc = 1 dòng).",
        ));
    }

    let new_manufacturer = match req.manufacturer {
        Some(opt) => validate_optional_text(opt.as_deref(), "Hãng sản xuất", 150)?,
        None => existing.manufacturer,
    };
    let new_country = match req.country_of_origin {
        Some(opt) => validate_optional_text(opt.as_deref(), "Nước sản xuất", 100)?,
        None => existing.country_of_origin,
    };
    let new_commissioned = match req.commissioned_date {
        Some(opt) => opt,
        None => existing.commissioned_date,
    };
    let new_operating_range = match req.operating_range {
        Some(opt) => validate_optional_text(opt.as_deref(), "Giới hạn thường dùng", 200)?,
        None => existing.operating_range,
    };
    let new_manager_name = match req.manager_name {
        Some(opt) => validate_optional_text(opt.as_deref(), "Người quản lý thiết bị", 120)?,
        None => existing.manager_name,
    };
    let new_manager_phone = match req.manager_phone {
        Some(opt) => validate_optional_phone(opt.as_deref())?,
        None => existing.manager_phone,
    };
    let new_cal_interval_months = match req.calibration_interval_months {
        Some(opt) => validate_calibration_interval_months(opt)?,
        None => existing.calibration_interval_months,
    };
    let new_requires_cal = req
        .requires_calibration
        .unwrap_or(existing.requires_calibration);

    let mut new_qtql_meta = existing.qtql014_meta.clone();
    let mut caller_set_status_date = false;
    if let Some(patch_meta) = req.qtql014_meta {
        let valid_patch = validate_json_object(patch_meta, "Hồ sơ XN.QTQL.014")?;
        if meta_touches_decommission(&valid_patch) && !can_manage_equipment_lifecycle(&ctx) {
            return Err(ApiError::forbidden());
        }
        if valid_patch
            .as_object()
            .is_some_and(|m| m.contains_key("status_changed_date"))
        {
            caller_set_status_date = true;
        }
        merge_json_objects(&mut new_qtql_meta, &valid_patch);
        let serialized_len = serde_json::to_string(&new_qtql_meta)
            .map(|s| s.len())
            .unwrap_or(usize::MAX);
        if serialized_len > 32 * 1024 {
            return Err(ApiError::validation("Hồ sơ XN.QTQL.014 tối đa 32 KB."));
        }
    }

    let new_protocol = match req.protocol.as_deref() {
        Some(p) => normalize_protocol(Some(p))?,
        None => existing.protocol.clone(),
    };
    let new_conn = match req.connection_config {
        Some(c) => validate_and_normalize_connection_config(&new_protocol, c)?,
        None => validate_and_normalize_connection_config(&new_protocol, existing_conn.clone())?,
    };
    let new_conn_json = serde_json::to_value(&new_conn)
        .map_err(|_| ApiError::validation("Cấu hình kết nối LIS không hợp lệ."))?;

    let new_driver_profile = match req.lis_driver_profile {
        Some(v) => validate_lis_driver_profile(v)?,
        None => existing.lis_driver_profile.clone(),
    };

    let lis_changed = new_protocol != existing.protocol
        || new_conn_json != existing.connection_config
        || new_driver_profile != existing.lis_driver_profile;
    if lis_changed && !ctx.has_flag(PermissionFlag::ManageLisBridgeSandbox) {
        return Err(ApiError::forbidden());
    }

    let new_interval = req
        .maintenance_interval_days
        .unwrap_or(existing.maintenance_interval_days);
    if !(0..=3650).contains(&new_interval) {
        return Err(ApiError::validation(
            "Chu kỳ bảo trì / hiệu chuẩn (`maintenance_interval_days`) phải từ 0 đến 3650 ngày.",
        ));
    }
    let new_last_maint = match req.last_maintenance_date {
        Some(v) => v,
        None => existing.last_maintenance_date,
    };
    let new_next_cal = match req.next_calibration_date {
        Some(v) => v,
        None => existing.next_calibration_date,
    };
    let new_status = req.status.unwrap_or(existing_status);
    if new_status != existing_status
        && (new_status == DeviceStatus::Retired || existing_status == DeviceStatus::Retired)
        && !can_manage_equipment_lifecycle(&ctx)
    {
        return Err(ApiError::forbidden());
    }
    if new_status != existing_status
        && matches!(new_status, DeviceStatus::Broken | DeviceStatus::Retired)
        && !caller_set_status_date
    {
        stamp_status_changed_date(&mut new_qtql_meta, vietnam_today(), true);
    }

    let updated: RawEquipmentRow = sqlx::query_as(
        r#"
        UPDATE public.equipment
        SET
            name = $3,
            department = $4,
            group_type = $5,
            model = $6,
            serial_number = $7,
            manufacturer = $8,
            country_of_origin = $9,
            commissioned_date = $10,
            operating_range = $11,
            manager_name = $12,
            manager_phone = $13,
            calibration_interval_months = $14,
            requires_calibration = $15,
            qtql014_meta = $16,
            protocol = $17,
            connection_config = $18,
            lis_driver_profile = $19,
            maintenance_interval_days = $20,
            last_maintenance_date = $21,
            next_calibration_date = $22,
            status = $23::public.device_status,
            version = version + 1
        WHERE id = $1 AND tenant_id = $2
        RETURNING
            id, tenant_id, code, name, department, group_type, model, serial_number,
            manufacturer, country_of_origin, commissioned_date, operating_range,
            manager_name, manager_phone, calibration_interval_months, requires_calibration,
            qtql014_meta,
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status::text AS status, version,
            created_at, updated_at
        "#,
    )
    .bind(equipment_id)
    .bind(tenant_id)
    .bind(&new_name)
    .bind(&new_department)
    .bind(&new_group_type)
    .bind(&new_model)
    .bind(&new_serial)
    .bind(&new_manufacturer)
    .bind(&new_country)
    .bind(new_commissioned)
    .bind(&new_operating_range)
    .bind(&new_manager_name)
    .bind(&new_manager_phone)
    .bind(new_cal_interval_months)
    .bind(new_requires_cal)
    .bind(&new_qtql_meta)
    .bind(&new_protocol)
    .bind(&new_conn_json)
    .bind(&new_driver_profile)
    .bind(new_interval)
    .bind(new_last_maint)
    .bind(new_next_cal)
    .bind(device_status_str(new_status))
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_equipment_write_err)?;

    let is_high_risk = new_status == DeviceStatus::Broken || new_status == DeviceStatus::Retired;
    let audit_entry = AuditRecordInput {
        module_code: "MOD-014".to_owned(),
        action: "EQUIPMENT_UPDATE".to_owned(),
        is_high_risk,
        before_json: Some(before_snapshot),
        after_json: Some(serde_json::json!({
            "equipment_id": updated.id,
            "code": updated.code,
            "name": new_name,
            "department": new_department,
            "group_type": new_group_type,
            "model": new_model,
            "serial_number": new_serial,
            "manufacturer": new_manufacturer,
            "country_of_origin": new_country,
            "commissioned_date": new_commissioned,
            "operating_range": new_operating_range,
            "manager_name": new_manager_name,
            "manager_phone": new_manager_phone,
            "calibration_interval_months": new_cal_interval_months,
            "requires_calibration": new_requires_cal,
            "qtql014_meta": new_qtql_meta,
            "protocol": new_protocol,
            "connection_config": new_conn_json,
            "lis_driver_profile": new_driver_profile,
            "maintenance_interval_days": new_interval,
            "last_maintenance_date": new_last_maint,
            "next_calibration_date": new_next_cal,
            "status": new_status,
        })),
        reason: None,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(map_equipment_row(updated, vietnam_today())))
}

// =============================================================================
// Handlers — Nhật ký Bảo trì, Hiệu chuẩn & Sự cố Downtime
// =============================================================================

/// `GET /api/v1/equipment/{id}/maintenance-logs` — Danh sách nhật ký BT/HC/Sửa chữa/Khử nhiễm/Thanh lý kèm chứng từ `MOD-014`.
/// Tự động ẩn hoàn toàn `cost_amount` khi phiên không có cờ `VIEW_INVENTORY_FINANCIAL`.
async fn list_maintenance_logs(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(equipment_id): Path<Uuid>,
    Query(query): Query<ListDeviceLogsQuery>,
) -> Result<ApiResponse<MaintenanceLogsListResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let show_financial = can_view_financial(&ctx);
    let log_type_filter = match query
        .log_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(normalize_log_type(raw)?),
        None => None,
    };

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let exists: Option<(Uuid,)> = sqlx::query_as(
        "SELECT id FROM public.equipment WHERE id = $1 AND tenant_id = $2 AND is_deleted = false",
    )
    .bind(equipment_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    if exists.is_none() {
        return Err(ApiError::not_found(
            "Không tìm thấy thiết bị trong phòng xét nghiệm.",
        ));
    }

    type LogRow = (
        Uuid,
        Uuid,
        Uuid,
        String,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        Option<i32>,
        Option<f64>,
        Option<String>,
        Option<String>,
        serde_json::Value,
        Option<Uuid>,
        DateTime<Utc>,
    );
    let rows: Vec<LogRow> = sqlx::query_as(
        r#"
        SELECT
            id, tenant_id, equipment_id, log_type, reported_at, started_at, completed_at,
            downtime_minutes, cost_amount::double precision, performed_by, notes,
            details_json, created_by, created_at
        FROM public.equipment_maintenance_logs
        WHERE tenant_id = $1
          AND equipment_id = $2
          AND (
              ($3::text IS NULL AND log_type <> 'USAGE_LOG')
              OR log_type = $3
          )
        ORDER BY COALESCE(completed_at, started_at, reported_at, created_at) DESC, created_at DESC
        "#,
    )
    .bind(tenant_id)
    .bind(equipment_id)
    .bind(&log_type_filter)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %equipment_id, "list_maintenance_logs: lỗi đọc nhật ký");
        ApiError::database_unavailable()
    })?;

    let log_ids: Vec<Uuid> = rows.iter().map(|r| r.0).collect();

    // Tải kèm tệp chứng chỉ / biên bản đã COMMITTED cho các nhật ký này (1 query, không N+1)
    type EvRow = (
        Uuid,
        Uuid,
        String,
        String,
        i64,
        Option<String>,
        String,
        DateTime<Utc>,
    );
    let ev_rows: Vec<EvRow> = if log_ids.is_empty() {
        Vec::new()
    } else {
        sqlx::query_as(
            r#"
            SELECT id, owner_id, file_name, mime_type, file_size_bytes, slot_code, sha256, uploaded_at
            FROM public.evidence_files
            WHERE tenant_id = $1
              AND owner_module = 'MOD-014'
              AND owner_id = ANY($2)
              AND status = 'COMMITTED'
            ORDER BY uploaded_at DESC
            "#,
        )
        .bind(tenant_id)
        .bind(&log_ids)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?
    };

    tx.commit().await?;

    let mut ev_map: std::collections::HashMap<Uuid, Vec<MaintenanceLogEvidenceDto>> =
        std::collections::HashMap::new();
    for ev in ev_rows {
        ev_map
            .entry(ev.1)
            .or_default()
            .push(MaintenanceLogEvidenceDto {
                id: ev.0,
                file_name: ev.2,
                mime_type: ev.3,
                file_size_bytes: ev.4,
                slot_code: ev.5,
                sha256: ev.6,
                uploaded_at: ev.7,
            });
    }

    let mut total_downtime_minutes: i64 = 0;
    let items: Vec<MaintenanceLogDto> = rows
        .into_iter()
        .map(|r| {
            if let Some(dt) = r.7 {
                total_downtime_minutes += i64::from(dt.max(0));
            }
            let evidence_files = ev_map.remove(&r.0).unwrap_or_default();
            MaintenanceLogDto {
                id: r.0,
                tenant_id: r.1,
                equipment_id: r.2,
                log_type: r.3,
                reported_at: r.4,
                started_at: r.5,
                completed_at: r.6,
                downtime_minutes: r.7,
                cost_amount: if show_financial { r.8 } else { None },
                performed_by: r.9,
                notes: r.10,
                details_json: r.11,
                created_by: r.12,
                created_at: r.13,
                evidence_files,
            }
        })
        .collect();
    let total = items.len();

    Ok(ApiResponse::ok(MaintenanceLogsListResponse {
        equipment_id,
        items,
        total,
        total_downtime_minutes,
    }))
}

/// `GET /api/v1/equipment/logs` — Sổ nhật ký tổng hợp toàn Lab (Khử nhiễm BM.11, Đề nghị BT/SC BM.04,
/// Xem xét HC BM.08, Đề nghị thanh lý BM.10) có cô lập RLS và khóa tài chính 2 lớp.
async fn list_lab_equipment_logs(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListLabEquipmentLogsQuery>,
) -> Result<ApiResponse<EquipmentLogsListResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let show_financial = can_view_financial(&ctx);
    let log_type_filter = match query
        .log_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(raw) => Some(normalize_log_type(raw)?),
        None => None,
    };
    let limit = query.limit.unwrap_or(200).clamp(1, 500);

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let rows = sqlx::query(
        r#"
        SELECT
            l.id, l.tenant_id, l.equipment_id,
            e.code AS equipment_code,
            e.name AS equipment_name,
            e.model AS equipment_model,
            e.serial_number AS equipment_serial_number,
            e.department AS equipment_department,
            e.status::text AS equipment_status,
            l.log_type, l.reported_at, l.started_at, l.completed_at,
            l.downtime_minutes, l.cost_amount::double precision AS cost_amount,
            l.performed_by, l.notes, l.details_json, l.created_by, l.created_at
        FROM public.equipment_maintenance_logs l
        INNER JOIN public.equipment e
            ON e.id = l.equipment_id
           AND e.tenant_id = l.tenant_id
           AND e.is_deleted = false
        WHERE l.tenant_id = $1
          AND (
              ($2::text IS NULL AND l.log_type <> 'USAGE_LOG')
              OR l.log_type = $2
          )
          AND ($3::uuid IS NULL OR l.equipment_id = $3)
        ORDER BY COALESCE(l.completed_at, l.started_at, l.reported_at, l.created_at) DESC,
                 l.created_at DESC, l.id DESC
        LIMIT $4 OFFSET $5
        "#,
    )
    .bind(tenant_id)
    .bind(&log_type_filter)
    .bind(query.equipment_id)
    .bind(limit)
    .bind(query.offset.unwrap_or_default().max(0))
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "list_lab_equipment_logs: lỗi đọc nhật ký toàn Lab");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    use sqlx::Row;
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let eq_status_raw: String = row.try_get("equipment_status").unwrap_or_default();
        let cost_raw: Option<f64> = row.try_get("cost_amount").unwrap_or(None);
        items.push(EquipmentLogWithDeviceDto {
            id: row.try_get("id").map_err(|_| ApiError::database_unavailable())?,
            tenant_id: row
                .try_get("tenant_id")
                .map_err(|_| ApiError::database_unavailable())?,
            equipment_id: row
                .try_get("equipment_id")
                .map_err(|_| ApiError::database_unavailable())?,
            equipment_code: row
                .try_get("equipment_code")
                .map_err(|_| ApiError::database_unavailable())?,
            equipment_name: row
                .try_get("equipment_name")
                .map_err(|_| ApiError::database_unavailable())?,
            equipment_model: row
                .try_get("equipment_model")
                .map_err(|_| ApiError::database_unavailable())?,
            equipment_serial_number: row
                .try_get("equipment_serial_number")
                .map_err(|_| ApiError::database_unavailable())?,
            equipment_department: row
                .try_get("equipment_department")
                .map_err(|_| ApiError::database_unavailable())?,
            equipment_status: parse_device_status(&eq_status_raw).unwrap_or(DeviceStatus::Active),
            log_type: row
                .try_get("log_type")
                .map_err(|_| ApiError::database_unavailable())?,
            reported_at: row
                .try_get("reported_at")
                .map_err(|_| ApiError::database_unavailable())?,
            started_at: row
                .try_get("started_at")
                .map_err(|_| ApiError::database_unavailable())?,
            completed_at: row
                .try_get("completed_at")
                .map_err(|_| ApiError::database_unavailable())?,
            downtime_minutes: row
                .try_get("downtime_minutes")
                .map_err(|_| ApiError::database_unavailable())?,
            cost_amount: if show_financial { cost_raw } else { None },
            performed_by: row
                .try_get("performed_by")
                .map_err(|_| ApiError::database_unavailable())?,
            notes: row
                .try_get("notes")
                .map_err(|_| ApiError::database_unavailable())?,
            details_json: row
                .try_get("details_json")
                .map_err(|_| ApiError::database_unavailable())?,
            created_by: row
                .try_get("created_by")
                .map_err(|_| ApiError::database_unavailable())?,
            created_at: row
                .try_get("created_at")
                .map_err(|_| ApiError::database_unavailable())?,
        });
    }
    let total = items.len();

    Ok(ApiResponse::ok(EquipmentLogsListResponse {
        tenant_id,
        items,
        total,
    }))
}

/// `POST /api/v1/equipment/{id}/maintenance-logs` — Ghi nhận Bảo trì, Hiệu chuẩn (BM.08),
/// Sự cố/Downtime (BM.04), Khử nhiễm (BM.11) hoặc Đề nghị thanh lý (BM.10).
/// Tự động tính `downtime_minutes`, đồng bộ trạng thái/hạn hiệu chuẩn/hồ sơ `qtql014_meta` và chặn ghi
/// `cost_amount` nếu thiếu cờ `VIEW_INVENTORY_FINANCIAL`.
async fn create_maintenance_log(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(equipment_id): Path<Uuid>,
    Json(req): Json<CreateMaintenanceLogRequest>,
) -> Result<(StatusCode, ApiResponse<MaintenanceLogDto>), ApiError> {
    require_write(&ctx)?;
    let show_financial = can_view_financial(&ctx);
    if req.cost_amount.is_some() && !show_financial {
        return Err(ApiError::forbidden());
    }

    let ip_addr = extract_client_ip(&headers);
    let log_type = normalize_log_type(&req.log_type)?;
    if log_type == "USAGE_LOG" {
        return Err(ApiError::validation(
            "Vui lòng sử dụng API lưu phiếu theo dõi sử dụng máy theo tháng (PUT /api/v1/equipment/{id}/usage-logs/{month}).",
        ));
    }
    if log_type == "DECOMMISSION" && !can_manage_equipment_lifecycle(&ctx) {
        return Err(ApiError::forbidden());
    }

    // Kiểm định thứ tự 3 mốc thời gian (Báo hỏng -> Bắt đầu xử lý -> Hoàn tất)
    if let (Some(rep), Some(st)) = (req.reported_at, req.started_at)
        && st < rep
    {
        return Err(ApiError::validation(
            "Thời điểm bắt đầu xử lý (`started_at`) không được sớm hơn thời điểm báo sự cố (`reported_at`).",
        ));
    }
    if let (Some(st), Some(done)) = (req.started_at, req.completed_at)
        && done < st
    {
        return Err(ApiError::validation(
            "Thời điểm hoàn tất (`completed_at`) không được sớm hơn thời điểm bắt đầu (`started_at`).",
        ));
    }
    if let (Some(rep), Some(done)) = (req.reported_at, req.completed_at)
        && done < rep
    {
        return Err(ApiError::validation(
            "Thời điểm hoàn tất (`completed_at`) không được sớm hơn thời điểm báo sự cố (`reported_at`).",
        ));
    }

    let computed_downtime = match req.downtime_minutes {
        Some(v) if v < 0 => {
            return Err(ApiError::validation(
                "Thời gian dừng máy (`downtime_minutes`) phải lớn hơn hoặc bằng 0.",
            ));
        }
        Some(v) => Some(v),
        None => {
            let start_anchor = req.reported_at.or(req.started_at);
            match (start_anchor, req.completed_at) {
                (Some(s), Some(e)) => {
                    let mins = (e - s).num_minutes().max(0);
                    i32::try_from(mins).ok()
                }
                _ => None,
            }
        }
    };

    let cost_str = match req.cost_amount {
        Some(c) => {
            if !c.is_finite() || c < 0.0 {
                return Err(ApiError::validation(
                    "Chi phí bảo trì/hiệu chuẩn (`cost_amount`) phải là số không âm hợp lệ.",
                ));
            }
            let rounded = (c * 100.0).round() / 100.0;
            if rounded > 999_999_999_999.99 {
                return Err(ApiError::validation(
                    "Chi phí bảo trì/hiệu chuẩn vượt quá giới hạn tối đa.",
                ));
            }
            Some(format!("{rounded:.2}"))
        }
        None => None,
    };

    let performed_by = match req.performed_by.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => {
            let v = validate_human_name(s, "Đơn vị / Người thực hiện", 1, 150)?;
            ensure_zero_pii_text(&v)?;
            Some(v)
        }
        _ => None,
    };
    let notes = match req.notes.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => {
            if s.chars().count() > 2000 {
                return Err(ApiError::validation("Ghi chú nhật ký tối đa 2000 ký tự."));
            }
            ensure_zero_pii_text(s)?;
            Some(s.to_owned())
        }
        _ => None,
    };

    let details_json = validate_log_details(&log_type, req.details_json)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    type EqLockRow = (
        String,
        String,
        Option<NaiveDate>,
        Option<NaiveDate>,
        serde_json::Value,
    );
    let eq_row: Option<EqLockRow> = sqlx::query_as(
        r#"
        SELECT code, status::text, last_maintenance_date, next_calibration_date, qtql014_meta
        FROM public.equipment
        WHERE id = $1 AND tenant_id = $2 AND is_deleted = false
        FOR UPDATE
        "#,
    )
    .bind(equipment_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %equipment_id, "create_maintenance_log: lỗi khóa thiết bị");
        ApiError::database_unavailable()
    })?;

    let Some((eq_code, eq_status_str, eq_last_maint, eq_next_cal, eq_qtql_meta)) = eq_row else {
        return Err(ApiError::not_found(
            "Không tìm thấy thiết bị trong phòng xét nghiệm.",
        ));
    };
    let current_status = parse_device_status(&eq_status_str).unwrap_or(DeviceStatus::Active);

    if let Some(target_status) = req.update_equipment_status
        && target_status != current_status
        && (target_status == DeviceStatus::Retired || current_status == DeviceStatus::Retired)
        && !can_manage_equipment_lifecycle(&ctx)
    {
        return Err(ApiError::forbidden());
    }

    type InsertedLogRow = (
        Uuid,
        Uuid,
        Uuid,
        String,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        Option<DateTime<Utc>>,
        Option<i32>,
        Option<f64>,
        Option<String>,
        Option<String>,
        serde_json::Value,
        Option<Uuid>,
        DateTime<Utc>,
    );

    let inserted: InsertedLogRow = sqlx::query_as(
        r#"
        INSERT INTO public.equipment_maintenance_logs (
            tenant_id, equipment_id, log_type, reported_at, started_at, completed_at,
            downtime_minutes, cost_amount, performed_by, notes, details_json, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8::numeric(14,2), $9, $10, $11, $12)
        RETURNING
            id, tenant_id, equipment_id, log_type, reported_at, started_at, completed_at,
            downtime_minutes, cost_amount::double precision, performed_by, notes,
            details_json, created_by, created_at
        "#,
    )
    .bind(tenant_id)
    .bind(equipment_id)
    .bind(&log_type)
    .bind(req.reported_at)
    .bind(req.started_at)
    .bind(req.completed_at)
    .bind(computed_downtime)
    .bind(&cost_str)
    .bind(&performed_by)
    .bind(&notes)
    .bind(&details_json)
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %equipment_id, "create_maintenance_log: lỗi INSERT");
        ApiError::database_unavailable()
    })?;

    // Tự động đồng bộ trạng thái & mốc bảo trì/hiệu chuẩn/khử nhiễm/thanh lý trên thiết bị cha
    let next_status = req.update_equipment_status.unwrap_or_else(|| {
        if current_status == DeviceStatus::Retired {
            DeviceStatus::Retired
        } else if log_type == "REPAIR" && req.completed_at.is_none() {
            DeviceStatus::Broken
        } else if log_type == "MAINTENANCE" && req.completed_at.is_none() {
            DeviceStatus::Maintenance
        } else if req.completed_at.is_some()
            && matches!(log_type.as_str(), "REPAIR" | "MAINTENANCE" | "CALIBRATION")
            && matches!(current_status, DeviceStatus::Broken | DeviceStatus::Maintenance)
        {
            DeviceStatus::Active
        } else {
            current_status
        }
    });

    let next_last_maint = if log_type == "MAINTENANCE" {
        req.completed_at
            .map(|dt| (dt + Duration::hours(7)).date_naive())
            .or(eq_last_maint)
    } else {
        eq_last_maint
    };
    let next_cal_date = req.next_calibration_date.or(eq_next_cal);

    let mut next_qtql_meta = eq_qtql_meta.clone();
    if log_type == "DECONTAMINATION" {
        let decon_time = req.completed_at.unwrap_or(inserted.13).to_rfc3339();
        let decon_patch = serde_json::json!({
            "last_decontamination_at": decon_time,
            "last_decontamination_reason": details_json.get("decon_reason").cloned().unwrap_or(serde_json::Value::Null),
            "last_decontamination_agent": details_json.get("decon_agent").cloned().unwrap_or(serde_json::Value::Null),
            "last_decontamination_post_status": details_json.get("post_status").cloned().unwrap_or(serde_json::Value::Null),
        });
        merge_json_objects(&mut next_qtql_meta, &decon_patch);
    } else if log_type == "DECOMMISSION" {
        let decom_date = (req.completed_at.unwrap_or(inserted.13) + Duration::hours(7))
            .date_naive()
            .to_string();
        let decom_patch = serde_json::json!({
            "decommission_log_id": inserted.0.to_string(),
            "decommission_date": decom_date,
            "decommission_reason": details_json.get("damage_status").cloned().unwrap_or(serde_json::Value::Null),
            "decommission_request": details_json.get("other_requests").cloned().unwrap_or(serde_json::Value::Null),
            "director_decision": details_json.get("director_decision").cloned().unwrap_or(serde_json::json!("PENDING")),
            "director_transfer_targets": details_json.get("director_transfer_targets").cloned().unwrap_or(serde_json::json!([])),
            "director_notes": details_json.get("director_notes").cloned().unwrap_or(serde_json::json!([])),
        });
        merge_json_objects(&mut next_qtql_meta, &decom_patch);
    }
    if next_status != current_status
        && matches!(next_status, DeviceStatus::Broken | DeviceStatus::Retired)
    {
        stamp_status_changed_date(&mut next_qtql_meta, vietnam_today(), true);
    }

    if next_status != current_status
        || next_last_maint != eq_last_maint
        || next_cal_date != eq_next_cal
        || next_qtql_meta != eq_qtql_meta
    {
        sqlx::query(
            r#"
            UPDATE public.equipment
            SET
                status = $3::public.device_status,
                last_maintenance_date = $4,
                next_calibration_date = $5,
                qtql014_meta = $6,
                version = version + 1
            WHERE id = $1 AND tenant_id = $2
            "#,
        )
        .bind(equipment_id)
        .bind(tenant_id)
        .bind(device_status_str(next_status))
        .bind(next_last_maint)
        .bind(next_cal_date)
        .bind(&next_qtql_meta)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, %equipment_id, "create_maintenance_log: lỗi cập nhật equipment");
            ApiError::database_unavailable()
        })?;
    }

    let audit_entry = AuditRecordInput {
        module_code: "MOD-014".to_owned(),
        action: "EQUIPMENT_MAINT_LOG_CREATE".to_owned(),
        is_high_risk: next_status == DeviceStatus::Broken
            || next_status == DeviceStatus::Retired
            || log_type == "DECOMMISSION",
        before_json: Some(serde_json::json!({
            "equipment_id": equipment_id,
            "equipment_code": eq_code,
            "status": current_status,
        })),
        after_json: Some(serde_json::json!({
            "log_id": inserted.0,
            "equipment_id": equipment_id,
            "equipment_code": eq_code,
            "log_type": log_type,
            "downtime_minutes": computed_downtime,
            "status_after": next_status,
            "next_calibration_date": next_cal_date,
        })),
        reason: notes.clone(),
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(MaintenanceLogDto {
            id: inserted.0,
            tenant_id: inserted.1,
            equipment_id: inserted.2,
            log_type: inserted.3,
            reported_at: inserted.4,
            started_at: inserted.5,
            completed_at: inserted.6,
            downtime_minutes: inserted.7,
            cost_amount: if show_financial { inserted.8 } else { None },
            performed_by: inserted.9,
            notes: inserted.10,
            details_json: inserted.11,
            created_by: inserted.12,
            created_at: inserted.13,
            evidence_files: Vec::new(),
        }),
    ))
}

// =============================================================================
// Handlers — BM.03 Phiếu theo dõi sử dụng máy theo tháng (YYYY-MM)
// =============================================================================

/// `GET /api/v1/equipment/{id}/usage-logs/{month}` — Tải bảng theo dõi sử dụng máy BM.03 của 1 tháng.
async fn get_equipment_usage_log(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path((equipment_id, month_raw)): Path<(Uuid, String)>,
) -> Result<ApiResponse<EquipmentUsageLogResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let (month, _max_days) = parse_and_validate_usage_month(&month_raw)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let eq_row: Option<(String, String)> = sqlx::query_as(
        "SELECT code, name FROM public.equipment WHERE id = $1 AND tenant_id = $2 AND is_deleted = false",
    )
    .bind(equipment_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let Some((eq_code, eq_name)) = eq_row else {
        return Err(ApiError::not_found(
            "Không tìm thấy thiết bị trong phòng xét nghiệm.",
        ));
    };

    let row: Option<(Uuid, serde_json::Value, DateTime<Utc>)> = sqlx::query_as(
        r#"
        SELECT id, details_json, updated_at
        FROM public.equipment_maintenance_logs
        WHERE tenant_id = $1
          AND equipment_id = $2
          AND log_type = 'USAGE_LOG'
          AND details_json->>'month' = $3
        LIMIT 1
        "#,
    )
    .bind(tenant_id)
    .bind(equipment_id)
    .bind(&month)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %equipment_id, %month, "get_equipment_usage_log: lỗi đọc BM.03");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let (exists, log_id, data, updated_at) = match row {
        Some((id, json_val, upd)) => (true, Some(id), json_val, Some(upd)),
        None => (
            false,
            None,
            serde_json::json!({
                "month": month,
                "daily": {},
                "weekly": {},
                "monthly": {},
            }),
            None,
        ),
    };

    Ok(ApiResponse::ok(EquipmentUsageLogResponse {
        equipment_id,
        equipment_code: eq_code,
        equipment_name: eq_name,
        month,
        exists,
        log_id,
        data,
        updated_at,
    }))
}

/// `PUT /api/v1/equipment/{id}/usage-logs/{month}` — Lưu/cập nhật bảng theo dõi sử dụng máy BM.03 (KTV & quản lý).
async fn upsert_equipment_usage_log(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path((equipment_id, month_raw)): Path<(Uuid, String)>,
    Json(req): Json<UpsertUsageLogRequest>,
) -> Result<ApiResponse<EquipmentUsageLogResponse>, ApiError> {
    require_write(&ctx)?;
    let ip_addr = extract_client_ip(&headers);
    let (month, max_days) = parse_and_validate_usage_month(&month_raw)?;

    let notes = match req.notes.as_deref().map(str::trim) {
        Some(s) if !s.is_empty() => {
            if s.chars().count() > 2000 {
                return Err(ApiError::validation("Ghi chú phiếu sử dụng tối đa 2000 ký tự."));
            }
            ensure_zero_pii_text(s)?;
            Some(s.to_owned())
        }
        _ => None,
    };

    let daily = validate_usage_daily(req.daily, max_days)?;
    let weekly = validate_usage_weekly(req.weekly)?;
    let monthly = validate_usage_monthly(req.monthly)?;
    let custom_labels = match req.custom_labels {
        Some(v) if !v.is_null() => Some(validate_json_object(v, "Nhãn dòng tùy chỉnh BM.03")?),
        _ => None,
    };

    let mut payload_obj = serde_json::Map::new();
    payload_obj.insert("month".to_owned(), serde_json::Value::String(month.clone()));
    payload_obj.insert("daily".to_owned(), daily);
    payload_obj.insert("weekly".to_owned(), weekly);
    payload_obj.insert("monthly".to_owned(), monthly);
    if let Some(labels) = custom_labels {
        payload_obj.insert("custom_labels".to_owned(), labels);
    }
    let details_json = serde_json::Value::Object(payload_obj);
    let serialized = serde_json::to_string(&details_json)
        .map_err(|_| ApiError::validation("Dữ liệu phiếu sử dụng BM.03 không hợp lệ."))?;
    if serialized.len() > 32 * 1024 {
        return Err(ApiError::validation("Dữ liệu phiếu sử dụng BM.03 tối đa 32 KB."));
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let eq_row: Option<(String, String)> = sqlx::query_as(
        r#"
        SELECT code, name
        FROM public.equipment
        WHERE id = $1 AND tenant_id = $2 AND is_deleted = false
        FOR UPDATE
        "#,
    )
    .bind(equipment_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let Some((eq_code, eq_name)) = eq_row else {
        return Err(ApiError::not_found(
            "Không tìm thấy thiết bị trong phòng xét nghiệm.",
        ));
    };

    let actor_name: Option<String> = sqlx::query_scalar(
        "SELECT full_name FROM public.users WHERE id = $1 AND tenant_id = $2",
    )
    .bind(ctx.user_id)
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .unwrap_or(None);

    let previous: Option<(Uuid, serde_json::Value, Option<String>, DateTime<Utc>)> = sqlx::query_as(
        r#"
        SELECT id, details_json, notes, updated_at
        FROM public.equipment_maintenance_logs
        WHERE tenant_id = $1
          AND equipment_id = $2
          AND log_type = 'USAGE_LOG'
          AND details_json->>'month' = $3
        "#,
    )
    .bind(tenant_id)
    .bind(equipment_id)
    .bind(&month)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    if previous.as_ref().map(|row| row.3) != req.expected_updated_at {
        return Err(ApiError::conflict("Phiếu BM.03 đã thay đổi. Hãy tải lại phiếu trước khi lưu."));
    }
    let notes = notes.or_else(|| previous.as_ref().and_then(|row| row.2.clone()));

    let (log_id, saved_json, updated_at): (Uuid, serde_json::Value, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO public.equipment_maintenance_logs (
            tenant_id, equipment_id, log_type, completed_at, performed_by, notes, details_json, created_by
        )
        VALUES ($1, $2, 'USAGE_LOG', now(), $3, $4, $5, $6)
        ON CONFLICT (tenant_id, equipment_id, (details_json->>'month'))
        WHERE log_type = 'USAGE_LOG' AND details_json ? 'month'
        DO UPDATE SET
            completed_at = now(),
            performed_by = EXCLUDED.performed_by,
            notes = EXCLUDED.notes,
            details_json = EXCLUDED.details_json,
            updated_at = clock_timestamp()
        RETURNING id, details_json, updated_at
        "#,
    )
    .bind(tenant_id)
    .bind(equipment_id)
    .bind(&actor_name)
    .bind(&notes)
    .bind(&details_json)
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %equipment_id, %month, "upsert_equipment_usage_log: lỗi upsert BM.03");
        ApiError::database_unavailable()
    })?;

    let audit_entry = AuditRecordInput {
        module_code: "MOD-014".to_owned(),
        action: "EQUIPMENT_USAGE_LOG_UPSERT".to_owned(),
        is_high_risk: false,
        before_json: previous.map(|(pid, before_details, before_notes, _)| {
            serde_json::json!({
                "log_id": pid,
                "details": before_details,
                "notes": before_notes,
                "equipment_id": equipment_id,
                "equipment_code": eq_code,
                "month": month,
            })
        }),
        after_json: Some(serde_json::json!({
            "log_id": log_id,
            "equipment_id": equipment_id,
            "equipment_code": eq_code,
            "month": month,
            "details": saved_json,
            "notes": notes,
        })),
        reason: notes,
        ip_addr,
        created_at: Utc::now(),
    };
    append_audit_log(&mut tx, &audit_entry).await?;

    tx.commit().await?;

    Ok(ApiResponse::ok(EquipmentUsageLogResponse {
        equipment_id,
        equipment_code: eq_code,
        equipment_name: eq_name,
        month,
        exists: true,
        log_id: Some(log_id),
        data: saved_json,
        updated_at: Some(updated_at),
    }))
}

// =============================================================================
// Validation & Mapping Helpers
// =============================================================================

fn normalize_equipment_code(raw: &str) -> Result<String, ApiError> {
    let code = raw.trim().to_ascii_uppercase();
    if code.len() < 2
        || code.len() > 64
        || !code
            .bytes()
            .all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || matches!(b, b'-' | b'_' | b'.'))
    {
        return Err(ApiError::validation(
            "Mã thiết bị phải dài 2–64 ký tự, chỉ gồm chữ in hoa, số, `.`, `-`, `_`.",
        ));
    }
    Ok(code)
}

fn normalize_group_type(raw: &str) -> Result<String, ApiError> {
    let g = raw.trim().to_ascii_uppercase();
    if ALLOWED_GROUP_TYPES.contains(&g.as_str()) {
        Ok(g)
    } else {
        Err(ApiError::validation(
            "Nhóm thiết bị không hợp lệ (chỉ hỗ trợ: MAIN_ANALYZER, SUPPORT_EQUIPMENT, MEASURING_TOOL, IT_INFRA).",
        ))
    }
}

fn normalize_department(raw: Option<&str>) -> Result<String, ApiError> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok("GENERAL".to_owned());
    };
    let clean = val.to_ascii_uppercase();
    if clean.len() > 64 || clean.chars().any(|c| c.is_control()) {
        return Err(ApiError::validation("Mã bộ phận không hợp lệ (tối đa 64 ký tự)."));
    }
    Ok(clean)
}

fn normalize_protocol(raw: Option<&str>) -> Result<String, ApiError> {
    let Some(val) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok("NONE".to_owned());
    };
    let p = val.to_ascii_uppercase();
    if ALLOWED_PROTOCOLS.contains(&p.as_str()) {
        Ok(p)
    } else {
        Err(ApiError::validation(
            "Giao thức LIS không hợp lệ (chỉ hỗ trợ: ASTM_1394, HL7_V2, RAW_ASCII, NONE).",
        ))
    }
}

fn normalize_log_type(raw: &str) -> Result<String, ApiError> {
    let t = raw.trim().to_ascii_uppercase();
    if ALLOWED_LOG_TYPES.contains(&t.as_str()) {
        Ok(t)
    } else {
        Err(ApiError::validation(
            "Loại nhật ký không hợp lệ (chỉ hỗ trợ: MAINTENANCE, CALIBRATION, REPAIR, USAGE_LOG, DECONTAMINATION, DECOMMISSION).",
        ))
    }
}

fn validate_optional_text(
    raw: Option<&str>,
    label: &str,
    max_len: usize,
) -> Result<Option<String>, ApiError> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if trimmed.chars().count() > max_len {
        return Err(ApiError::validation(format!(
            "{label} tối đa {max_len} ký tự."
        )));
    }
    if trimmed.chars().any(|c| c.is_control()) {
        return Err(ApiError::validation(format!(
            "{label} không được chứa ký tự điều khiển."
        )));
    }
    ensure_zero_pii_text(trimmed)?;
    Ok(Some(trimmed.to_owned()))
}

fn validate_optional_phone(raw: Option<&str>) -> Result<Option<String>, ApiError> {
    let Some(trimmed) = raw.map(str::trim).filter(|s| !s.is_empty()) else {
        return Ok(None);
    };
    if trimmed.len() > 32
        || !trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || matches!(c, ' ' | '+' | '-' | '.' | '(' | ')' | '/'))
    {
        return Err(ApiError::validation(
            "Số điện thoại liên lạc người quản lý thiết bị không hợp lệ (tối đa 32 ký tự, chỉ gồm chữ số và ký tự +, -, ., /, (), khoảng trắng).",
        ));
    }
    Ok(Some(trimmed.to_owned()))
}

fn validate_calibration_interval_months(val: Option<i32>) -> Result<Option<i32>, ApiError> {
    if let Some(m) = val
        && !(0..=120).contains(&m)
    {
        return Err(ApiError::validation(
            "Chu kỳ hiệu chuẩn (`calibration_interval_months`) phải từ 0 đến 120 tháng.",
        ));
    }
    Ok(val)
}

fn validate_json_object(
    val: serde_json::Value,
    label: &str,
) -> Result<serde_json::Value, ApiError> {
    if !val.is_object() {
        return Err(ApiError::validation(format!(
            "{label} phải là đối tượng JSON hợp lệ."
        )));
    }
    let serialized = serde_json::to_string(&val)
        .map_err(|_| ApiError::validation(format!("{label} không hợp lệ.")))?;
    if serialized.len() > 32 * 1024 {
        return Err(ApiError::validation(format!("{label} tối đa 32 KB.")));
    }
    ensure_zero_pii_json(&val)?;
    Ok(val)
}

fn meta_touches_decommission(val: &serde_json::Value) -> bool {
    let Some(map) = val.as_object() else {
        return false;
    };
    DECOMMISSION_META_KEYS.iter().any(|k| map.contains_key(*k))
}

fn merge_json_objects(base: &mut serde_json::Value, patch: &serde_json::Value) {
    if !base.is_object() {
        *base = serde_json::json!({});
    }
    if let (Some(base_map), Some(patch_map)) = (base.as_object_mut(), patch.as_object()) {
        for (k, v) in patch_map {
            if v.is_null() {
                base_map.remove(k);
            } else {
                base_map.insert(k.clone(), v.clone());
            }
        }
    }
}

fn stamp_status_changed_date(meta: &mut serde_json::Value, today: NaiveDate, overwrite: bool) {
    if !meta.is_object() {
        *meta = serde_json::json!({});
    }
    if let Some(map) = meta.as_object_mut()
        && (overwrite || !map.contains_key("status_changed_date"))
    {
        map.insert(
            "status_changed_date".to_owned(),
            serde_json::Value::String(today.to_string()),
        );
    }
}

fn validate_log_details(
    log_type: &str,
    raw: Option<serde_json::Value>,
) -> Result<serde_json::Value, ApiError> {
    let mut val = match raw {
        Some(v) if !v.is_null() => validate_json_object(v, "Chi tiết nghiệp vụ nhật ký")?,
        _ => serde_json::json!({}),
    };

    match log_type {
        "DECONTAMINATION" => {
            let map = val
                .as_object_mut()
                .ok_or_else(|| ApiError::validation("Chi tiết phiếu khử nhiễm BM.11 phải là JSON."))?;
            let reason = map
                .get("decon_reason")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_ascii_uppercase())
                .unwrap_or_default();
            if !ALLOWED_DECON_REASONS.contains(&reason.as_str()) {
                return Err(ApiError::validation(
                    "Lý do khử nhiễm (`decon_reason`) không hợp lệ (chỉ hỗ trợ: CALIBRATION, MAINTENANCE, REPAIR, LIQUIDATION).",
                ));
            }
            let agent = map
                .get("decon_agent")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or_default()
                .to_owned();
            if agent.is_empty() || agent.chars().count() > 200 {
                return Err(ApiError::validation(
                    "Vui lòng nhập vật liệu dùng khử nhiễm (`decon_agent`, tối đa 200 ký tự).",
                ));
            }
            let post_status = map
                .get("post_status")
                .and_then(|v| v.as_str())
                .map(|s| s.trim().to_ascii_uppercase())
                .unwrap_or_default();
            if !ALLOWED_DECON_POST_STATUSES.contains(&post_status.as_str()) {
                return Err(ApiError::validation(
                    "Tình trạng thiết bị sau khử nhiễm (`post_status`) không hợp lệ (chỉ hỗ trợ: NORMAL, SENT_CALIBRATION, SENT_REPAIR, LIQUIDATION).",
                ));
            }
            map.insert("decon_reason".to_owned(), serde_json::Value::String(reason));
            map.insert("decon_agent".to_owned(), serde_json::Value::String(agent));
            map.insert(
                "post_status".to_owned(),
                serde_json::Value::String(post_status),
            );
        }
        "DECOMMISSION" => {
            let map = val
                .as_object_mut()
                .ok_or_else(|| ApiError::validation("Chi tiết phiếu thanh lý BM.10 phải là JSON."))?;
            let damage = map
                .get("damage_status")
                .and_then(|v| v.as_str())
                .map(str::trim)
                .unwrap_or_default()
                .to_owned();
            if damage.chars().count() < 2 || damage.chars().count() > 2000 {
                return Err(ApiError::validation(
                    "Vui lòng mô tả tình trạng hư hỏng (`damage_status`, từ 2 đến 2000 ký tự) cho Phiếu đề nghị thanh lý BM.10.",
                ));
            }
            map.insert("damage_status".to_owned(), serde_json::Value::String(damage));

            if let Some(dec_val) = map.get("director_decision").and_then(|v| v.as_str()) {
                let dec = dec_val.trim().to_ascii_uppercase();
                if !ALLOWED_DIRECTOR_DECISIONS.contains(&dec.as_str()) {
                    return Err(ApiError::validation(
                        "Quyết định lãnh đạo BV (`director_decision`) chỉ hỗ trợ PENDING hoặc APPROVED_TRANSFER.",
                    ));
                }
                map.insert(
                    "director_decision".to_owned(),
                    serde_json::Value::String(dec),
                );
            }
            if let Some(targets_val) = map.get("director_transfer_targets") {
                let arr = targets_val.as_array().ok_or_else(|| {
                    ApiError::validation("Danh sách chuyển xử lý (`director_transfer_targets`) phải là mảng.")
                })?;
                let mut normalized = Vec::with_capacity(arr.len());
                for item in arr {
                    let s = item
                        .as_str()
                        .map(|t| t.trim().to_ascii_uppercase())
                        .unwrap_or_default();
                    if !ALLOWED_DIRECTOR_TARGETS.contains(&s.as_str()) {
                        return Err(ApiError::validation(
                            "Mục chuyển xử lý chỉ hỗ trợ: APPRAISAL, REPAIR, MAINTENANCE.",
                        ));
                    }
                    normalized.push(serde_json::Value::String(s));
                }
                map.insert(
                    "director_transfer_targets".to_owned(),
                    serde_json::Value::Array(normalized),
                );
            }
        }
        "CALIBRATION" => {
            if let Some(map) = val.as_object_mut() {
                for field in [
                    "certificate_no",
                    "manufacturer_spec",
                    "correction_factor",
                    "overall_result",
                    "reviewer_name",
                    "reviewed_at",
                ] {
                    if map.get(field).is_some_and(|value| !value.is_string()) {
                        return Err(ApiError::validation("Thông tin phiếu hiệu chuẩn phải là văn bản."));
                    }
                }
                if let Some(res_raw) = map.get("overall_result").and_then(|v| v.as_str()) {
                    let res = res_raw.trim().to_ascii_uppercase();
                    if !ALLOWED_CAL_RESULTS.contains(&res.as_str()) {
                        return Err(ApiError::validation(
                            "Kết quả xem xét hiệu chuẩn (`overall_result`) chỉ hỗ trợ: PASS, FAIL, PASS_WITH_CORRECTION.",
                        ));
                    }
                    map.insert(
                        "overall_result".to_owned(),
                        serde_json::Value::String(res),
                    );
                }
                if let Some(pts) = map.get("points") {
                    let arr = pts.as_array().ok_or_else(|| {
                        ApiError::validation("Danh sách điểm đo hiệu chuẩn (`points`) phải là mảng.")
                    })?;
                    if arr.len() > 50 {
                        return Err(ApiError::validation(
                            "Phiếu xem xét hiệu chuẩn BM.08 tối đa 50 điểm đo.",
                        ));
                    }
                    for item in arr {
                        let point = item.as_object().ok_or_else(|| {
                            ApiError::validation("Mỗi điểm đo hiệu chuẩn phải là đối tượng JSON.")
                        })?;
                        for field in ["standard_value", "indicated_value", "error_value", "note"] {
                            if point.get(field).is_some_and(|value| !value.is_string()) {
                                return Err(ApiError::validation("Giá trị và ghi chú điểm đo phải là văn bản."));
                            }
                        }
                        if point.get("passed").is_some_and(|value| !value.is_boolean()) {
                            return Err(ApiError::validation("Kết quả điểm đo phải là giá trị đúng hoặc sai."));
                        }
                    }
                }
            }
        }
        _ => {}
    }

    Ok(val)
}

fn days_in_month(year: i32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 => {
            let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
            if leap { 29 } else { 28 }
        }
        _ => 0,
    }
}

fn parse_and_validate_usage_month(raw: &str) -> Result<(String, u32), ApiError> {
    let trimmed = raw.trim();
    let bytes = trimmed.as_bytes();
    if bytes.len() != 7 || bytes[4] != b'-' {
        return Err(ApiError::validation(
            "Tháng theo dõi sử dụng phải có định dạng YYYY-MM (ví dụ: 2026-12).",
        ));
    }
    let year: i32 = trimmed[0..4]
        .parse()
        .map_err(|_| ApiError::validation("Năm theo dõi sử dụng không hợp lệ."))?;
    let month: u32 = trimmed[5..7]
        .parse()
        .map_err(|_| ApiError::validation("Tháng theo dõi sử dụng không hợp lệ (01..12)."))?;
    if !(2000..=2099).contains(&year) || !(1..=12).contains(&month) {
        return Err(ApiError::validation(
            "Tháng theo dõi sử dụng phải nằm trong khoảng 2000-01 đến 2099-12.",
        ));
    }
    let max_days = days_in_month(year, month);
    Ok((format!("{year:04}-{month:02}"), max_days))
}

fn validate_usage_daily(
    val: serde_json::Value,
    max_days: u32,
) -> Result<serde_json::Value, ApiError> {
    if val.is_null() {
        return Ok(serde_json::json!({}));
    }
    let obj = val.as_object().ok_or_else(|| {
        ApiError::validation("Dữ liệu theo dõi hằng ngày (`daily`) phải là đối tượng JSON.")
    })?;
    ensure_zero_pii_json(&val)?;
    for (k, v) in obj {
        let day: u32 = k.parse().map_err(|_| {
            ApiError::validation(format!("Ngày theo dõi `{k}` không hợp lệ (phải là số 1..{max_days})."))
        })?;
        if day < 1 || day > max_days {
            return Err(ApiError::validation(format!(
                "Ngày theo dõi `{day}` vượt quá số ngày hợp lệ của tháng (1..{max_days})."
            )));
        }
        if !v.is_object() {
            return Err(ApiError::validation("Mỗi ngày trong `daily` phải là đối tượng JSON."));
        }
    }
    Ok(val)
}

fn validate_usage_weekly(val: serde_json::Value) -> Result<serde_json::Value, ApiError> {
    if val.is_null() {
        return Ok(serde_json::json!({}));
    }
    let obj = val.as_object().ok_or_else(|| {
        ApiError::validation("Dữ liệu theo dõi hằng tuần (`weekly`) phải là đối tượng JSON.")
    })?;
    ensure_zero_pii_json(&val)?;
    for (k, v) in obj {
        let week: u32 = k.parse().map_err(|_| {
            ApiError::validation(format!("Tuần theo dõi `{k}` không hợp lệ (phải là 1..5)."))
        })?;
        if !(1..=5).contains(&week) {
            return Err(ApiError::validation("Tuần theo dõi chỉ hỗ trợ từ Tuần 1 đến Tuần 5."));
        }
        if !v.is_object() {
            return Err(ApiError::validation("Mỗi tuần trong `weekly` phải là đối tượng JSON."));
        }
    }
    Ok(val)
}

fn validate_usage_monthly(val: serde_json::Value) -> Result<serde_json::Value, ApiError> {
    if val.is_null() {
        return Ok(serde_json::json!({}));
    }
    if !val.is_object() {
        return Err(ApiError::validation(
            "Dữ liệu bảo dưỡng hằng tháng (`monthly`) phải là đối tượng JSON.",
        ));
    }
    ensure_zero_pii_json(&val)?;
    Ok(val)
}

fn is_valid_rfc1123_hostname(host: &str) -> bool {
    if host.is_empty() || host.len() > 253 || host.contains("..") {
        return false;
    }
    host.split('.').all(|label| {
        !label.is_empty()
            && label.len() <= 63
            && !label.starts_with('-')
            && !label.ends_with('-')
            && label
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-')
    })
}

fn is_valid_serial_port_name(port: &str) -> bool {
    let up = port.to_ascii_uppercase();
    if let Some(num) = up.strip_prefix("COM") {
        return !num.is_empty()
            && num.len() <= 3
            && !num.starts_with('0')
            && num.chars().all(|c| c.is_ascii_digit());
    }
    if let Some(rest) = port
        .strip_prefix("/dev/tty")
        .or_else(|| port.strip_prefix("/dev/cu"))
    {
        return !rest.is_empty()
            && !rest.contains("..")
            && !rest.contains('/')
            && rest
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-'));
    }
    false
}

fn validate_and_normalize_connection_config(
    protocol: &str,
    cfg: ConnectionType,
) -> Result<ConnectionType, ApiError> {
    match cfg {
        ConnectionType::None => Ok(ConnectionType::None),
        ConnectionType::TcpIp { ip, port } => {
            let trimmed = ip.trim();
            if trimmed.is_empty() || trimmed.len() > 253 {
                return Err(ApiError::validation(
                    "Địa chỉ IP / Hostname TCP/IP không hợp lệ.",
                ));
            }
            if let Ok(parsed_ip) = trimmed.parse::<IpAddr>() {
                let forbidden_ip = match parsed_ip {
                    IpAddr::V4(v4) => v4.is_unspecified() || v4.is_link_local(),
                    IpAddr::V6(v6) => {
                        v6.is_unspecified() || ((v6.segments()[0] & 0xffc0) == 0xfe80)
                    }
                };
                if forbidden_ip {
                    return Err(ApiError::validation(
                        "Không chấp nhận địa chỉ IP không xác định (0.0.0.0) hoặc link-local (169.254.x.x / fe80::).",
                    ));
                }
            } else if !is_valid_rfc1123_hostname(trimmed) {
                return Err(ApiError::validation(
                    "Địa chỉ IP / Hostname TCP/IP không hợp lệ (chỉ hỗ trợ IPv4/IPv6 hoặc hostname chuẩn RFC 1123).",
                ));
            }
            if port == 0 {
                return Err(ApiError::validation("Cổng TCP (`port`) phải từ 1 đến 65535."));
            }
            if protocol == "NONE" {
                return Err(ApiError::validation(
                    "Vui lòng chọn giao thức LIS (ASTM_1394, HL7_V2 hoặc RAW_ASCII) khi cấu hình kết nối TCP/IP.",
                ));
            }
            Ok(ConnectionType::TcpIp {
                ip: trimmed.to_owned(),
                port,
            })
        }
        ConnectionType::Serial {
            port_name,
            baud_rate,
            data_bits,
            parity,
        } => {
            let trimmed = port_name.trim();
            if !is_valid_serial_port_name(trimmed) {
                return Err(ApiError::validation(
                    "Tên cổng COM/RS-232 không hợp lệ (chỉ chấp nhận COM1..COM999 hoặc /dev/tty* / /dev/cu*).",
                ));
            }
            if !matches!(
                baud_rate,
                1200 | 2400 | 4800 | 9600 | 19200 | 38400 | 57600 | 115200
            ) {
                return Err(ApiError::validation(
                    "Tốc độ truyền (`baud_rate`) không thuộc chuẩn RS-232 (1200..115200).",
                ));
            }
            if !matches!(data_bits, 5..=8) {
                return Err(ApiError::validation(
                    "Số bit dữ liệu (`data_bits`) phải từ 5 đến 8.",
                ));
            }
            let p_upper = parity.trim().to_ascii_uppercase();
            if !ALLOWED_SERIAL_PARITIES.contains(&p_upper.as_str()) {
                return Err(ApiError::validation(
                    "Chế độ chẵn lẻ (`parity`) chỉ hỗ trợ N/NONE, E/EVEN, O/ODD.",
                ));
            }
            let canonical_parity = match p_upper.as_str() {
                "NONE" => "N".to_owned(),
                "EVEN" => "E".to_owned(),
                "ODD" => "O".to_owned(),
                other => other.to_owned(),
            };
            if protocol == "NONE" {
                return Err(ApiError::validation(
                    "Vui lòng chọn giao thức LIS (ASTM_1394, HL7_V2 hoặc RAW_ASCII) khi cấu hình cổng COM/RS-232.",
                ));
            }
            let canonical_port = if trimmed.to_ascii_uppercase().starts_with("COM") {
                trimmed.to_ascii_uppercase()
            } else {
                trimmed.to_owned()
            };
            Ok(ConnectionType::Serial {
                port_name: canonical_port,
                baud_rate,
                data_bits,
                parity: canonical_parity,
            })
        }
        ConnectionType::File { path } => {
            let trimmed = path.trim();
            let lower = trimmed.to_ascii_lowercase();
            let has_forbidden_chars = trimmed.chars().any(|c| {
                c.is_control() || matches!(c, ';' | '|' | '`' | '$' | '&' | '<' | '>' | '"' | '\'')
            });
            let is_unc_or_device = trimmed.starts_with(r"\\") || trimmed.starts_with("//");
            let is_uri = trimmed.contains("://");
            let is_system_dir = lower == "/etc"
                || lower.starts_with("/etc/")
                || lower == "/proc"
                || lower.starts_with("/proc/")
                || lower == "/sys"
                || lower.starts_with("/sys/")
                || lower.starts_with(r"c:\windows")
                || lower.starts_with("c:/windows");

            if trimmed.is_empty()
                || trimmed.len() > 512
                || trimmed.contains("..")
                || has_forbidden_chars
                || is_unc_or_device
                || is_uri
                || is_system_dir
            {
                return Err(ApiError::validation(
                    "Đường dẫn thư mục File Drop không hợp lệ (chỉ chấp nhận đường dẫn cục bộ an toàn, cấm UNC `\\\\...`, `..`, thư mục hệ thống và ký tự đặc biệt).",
                ));
            }
            ensure_zero_pii_text(trimmed)?;
            if protocol == "NONE" {
                return Err(ApiError::validation(
                    "Vui lòng chọn giao thức LIS khi cấu hình kết nối File Drop.",
                ));
            }
            Ok(ConnectionType::File {
                path: trimmed.to_owned(),
            })
        }
    }
}

pub(crate) fn escape_like(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

fn map_equipment_write_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        if db_err.code().as_deref() == Some("23505") {
            return ApiError::conflict(
                "Mã thiết bị đã tồn tại trong phòng xét nghiệm (quy tắc 1 thiết bị/dụng cụ = 1 mã duy nhất).",
            );
        }
        if db_err.code().as_deref() == Some("42501") {
            return ApiError::forbidden();
        }
        if db_err.code().as_deref() == Some("23514") {
            return ApiError::validation("Dữ liệu thiết bị không hợp lệ theo ràng buộc cơ sở dữ liệu.");
        }
    }
    tracing::error!(error = %err, "mod014_equipment: lỗi ghi CSDL");
    ApiError::database_unavailable()
}
