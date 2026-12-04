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

const ALLOWED_LOG_TYPES: [&str; 3] = ["MAINTENANCE", "CALIBRATION", "REPAIR"];

const ALLOWED_SERIAL_PARITIES: [&str; 6] = ["N", "E", "O", "NONE", "EVEN", "ODD"];

const CALIBRATION_WARN_DAYS: i64 = 30;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/equipment", get(list_equipment).post(create_equipment))
        .route("/api/v1/equipment/{id}", patch(update_equipment))
        .route(
            "/api/v1/equipment/{id}/maintenance-logs",
            get(list_maintenance_logs).post(create_maintenance_log),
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
            RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::Qa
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
    /// Tùy chọn đồng bộ trạng thái thiết bị ngay khi ghi nhận sự cố / bảo trì / hoàn tất hiệu chuẩn.
    #[serde(default)]
    pub update_equipment_status: Option<DeviceStatus>,
    /// Tùy chọn cập nhật hạn hiệu chuẩn tiếp theo của thiết bị.
    #[serde(default)]
    pub next_calibration_date: Option<NaiveDate>,
}

struct RawEquipmentRow(
    Uuid,
    Uuid,
    String,
    String,
    String,
    String,
    String,
    Option<String>,
    String,
    serde_json::Value,
    Option<serde_json::Value>,
    i32,
    Option<NaiveDate>,
    Option<NaiveDate>,
    String,
    i64,
    DateTime<Utc>,
    DateTime<Utc>,
);

impl<'r> sqlx::FromRow<'r, sqlx::postgres::PgRow> for RawEquipmentRow {
    fn from_row(row: &'r sqlx::postgres::PgRow) -> Result<Self, sqlx::Error> {
        use sqlx::Row;
        Ok(Self(
            row.try_get(0)?,
            row.try_get(1)?,
            row.try_get(2)?,
            row.try_get(3)?,
            row.try_get(4)?,
            row.try_get(5)?,
            row.try_get(6)?,
            row.try_get(7)?,
            row.try_get(8)?,
            row.try_get(9)?,
            row.try_get(10)?,
            row.try_get(11)?,
            row.try_get(12)?,
            row.try_get(13)?,
            row.try_get(14)?,
            row.try_get(15)?,
            row.try_get(16)?,
            row.try_get(17)?,
        ))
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
    let status = parse_device_status(&r.14).unwrap_or(DeviceStatus::Active);
    let connection_config =
        serde_json::from_value::<ConnectionType>(r.9).unwrap_or(ConnectionType::None);
    let calibration_status = compute_calibration_status(status, r.13, today);

    EquipmentDto {
        id: r.0,
        tenant_id: r.1,
        code: r.2,
        name: r.3,
        department: r.4,
        group_type: r.5,
        model: r.6,
        serial_number: r.7,
        protocol: r.8,
        connection_config,
        lis_driver_profile: r.10,
        maintenance_interval_days: r.11,
        last_maintenance_date: r.12,
        next_calibration_date: r.13,
        status,
        calibration_status,
        version: r.15,
        created_at: r.16,
        updated_at: r.17,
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
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status::text, version,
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
    let conn_json = serde_json::to_value(&connection_config)
        .map_err(|_| ApiError::validation("Cấu hình kết nối LIS không hợp lệ."))?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let row: RawEquipmentRow = sqlx::query_as(
        r#"
        INSERT INTO public.equipment (
            tenant_id, code, name, department, group_type, model, serial_number,
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, $13, $14::public.device_status)
        RETURNING
            id, tenant_id, code, name, department, group_type, model, serial_number,
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status::text, version,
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
            "equipment_id": row.0,
            "code": code,
            "name": name,
            "department": department,
            "group_type": group_type,
            "serial_number": serial_number,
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
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status::text, version,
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

    let existing_status = parse_device_status(&existing.14).unwrap_or(DeviceStatus::Active);
    let existing_conn =
        serde_json::from_value::<ConnectionType>(existing.9.clone()).unwrap_or(ConnectionType::None);

    let before_snapshot = serde_json::json!({
        "equipment_id": existing.0,
        "code": existing.2,
        "name": existing.3,
        "department": existing.4,
        "group_type": existing.5,
        "model": existing.6,
        "serial_number": existing.7,
        "protocol": existing.8,
        "connection_config": existing.9,
        "lis_driver_profile": existing.10,
        "maintenance_interval_days": existing.11,
        "last_maintenance_date": existing.12,
        "next_calibration_date": existing.13,
        "status": existing_status,
    });

    let new_name = match req.name {
        Some(n) => {
            let v = validate_human_name(&n, "Tên thiết bị / dụng cụ", 2, 200)?;
            ensure_zero_pii_text(&v)?;
            v
        }
        None => existing.3,
    };
    let new_department = match req.department.as_deref() {
        Some(d) => normalize_department(Some(d))?,
        None => existing.4,
    };
    let new_group_type = match req.group_type.as_deref() {
        Some(g) => normalize_group_type(g)?,
        None => existing.5,
    };
    let new_model = match req.model {
        Some(m) => {
            let v = validate_human_name(&m, "Model thiết bị", 0, 150)?;
            ensure_zero_pii_text(&v)?;
            v
        }
        None => existing.6,
    };
    let new_serial = match req.serial_number {
        Some(Some(s)) if !s.trim().is_empty() => {
            let v = validate_human_name(&s, "Số serial / Mã hiệu chuẩn", 1, 128)?;
            ensure_zero_pii_text(&v)?;
            Some(v)
        }
        Some(_) => None,
        None => existing.7,
    };
    if new_group_type == "MEASURING_TOOL" && new_serial.is_none() {
        return Err(ApiError::validation(
            "Dụng cụ đo lường bắt buộc có Số serial / Mã hiệu chuẩn riêng biệt (quy tắc 1 chiếc = 1 dòng).",
        ));
    }

    let new_protocol = match req.protocol.as_deref() {
        Some(p) => normalize_protocol(Some(p))?,
        None => existing.8.clone(),
    };
    let new_conn = match req.connection_config {
        Some(c) => validate_and_normalize_connection_config(&new_protocol, c)?,
        None => validate_and_normalize_connection_config(&new_protocol, existing_conn.clone())?,
    };
    let new_conn_json = serde_json::to_value(&new_conn)
        .map_err(|_| ApiError::validation("Cấu hình kết nối LIS không hợp lệ."))?;

    let new_driver_profile = match req.lis_driver_profile {
        Some(v) => validate_lis_driver_profile(v)?,
        None => existing.10.clone(),
    };

    let lis_changed = new_protocol != existing.8
        || new_conn_json != existing.9
        || new_driver_profile != existing.10;
    if lis_changed && !ctx.has_flag(PermissionFlag::ManageLisBridgeSandbox) {
        return Err(ApiError::forbidden());
    }

    let new_interval = req.maintenance_interval_days.unwrap_or(existing.11);
    if !(0..=3650).contains(&new_interval) {
        return Err(ApiError::validation(
            "Chu kỳ bảo trì / hiệu chuẩn (`maintenance_interval_days`) phải từ 0 đến 3650 ngày.",
        ));
    }
    let new_last_maint = match req.last_maintenance_date {
        Some(v) => v,
        None => existing.12,
    };
    let new_next_cal = match req.next_calibration_date {
        Some(v) => v,
        None => existing.13,
    };
    let new_status = req.status.unwrap_or(existing_status);
    if new_status != existing_status
        && (new_status == DeviceStatus::Retired || existing_status == DeviceStatus::Retired)
        && !can_manage_equipment_lifecycle(&ctx)
    {
        return Err(ApiError::forbidden());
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
            protocol = $8,
            connection_config = $9,
            lis_driver_profile = $10,
            maintenance_interval_days = $11,
            last_maintenance_date = $12,
            next_calibration_date = $13,
            status = $14::public.device_status,
            version = version + 1
        WHERE id = $1 AND tenant_id = $2
        RETURNING
            id, tenant_id, code, name, department, group_type, model, serial_number,
            protocol, connection_config, lis_driver_profile, maintenance_interval_days,
            last_maintenance_date, next_calibration_date, status::text, version,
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
            "equipment_id": updated.0,
            "code": updated.2,
            "name": new_name,
            "department": new_department,
            "group_type": new_group_type,
            "model": new_model,
            "serial_number": new_serial,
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

/// `GET /api/v1/equipment/{id}/maintenance-logs` — Danh sách nhật ký BT/HC/Sửa chữa kèm chứng từ `MOD-014`.
/// Tự động ẩn hoàn toàn `cost_amount` khi phiên không có cờ `VIEW_INVENTORY_FINANCIAL`.
async fn list_maintenance_logs(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(equipment_id): Path<Uuid>,
) -> Result<ApiResponse<MaintenanceLogsListResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let show_financial = can_view_financial(&ctx);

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
        Option<Uuid>,
        DateTime<Utc>,
    );
    let rows: Vec<LogRow> = sqlx::query_as(
        r#"
        SELECT
            id, tenant_id, equipment_id, log_type, reported_at, started_at, completed_at,
            downtime_minutes, cost_amount::double precision, performed_by, notes,
            created_by, created_at
        FROM public.equipment_maintenance_logs
        WHERE tenant_id = $1 AND equipment_id = $2
        ORDER BY COALESCE(completed_at, started_at, reported_at, created_at) DESC, created_at DESC
        "#,
    )
    .bind(tenant_id)
    .bind(equipment_id)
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
                created_by: r.11,
                created_at: r.12,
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

/// `POST /api/v1/equipment/{id}/maintenance-logs` — Ghi nhận Bảo trì, Hiệu chuẩn hoặc Sự cố/Downtime.
/// Tự động tính `downtime_minutes`, đồng bộ trạng thái/hạn hiệu chuẩn thiết bị và chặn ghi `cost_amount`
/// nếu thiếu cờ `VIEW_INVENTORY_FINANCIAL`.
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

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let eq_row: Option<(String, String, Option<NaiveDate>, Option<NaiveDate>)> = sqlx::query_as(
        r#"
        SELECT code, status::text, last_maintenance_date, next_calibration_date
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

    let Some((eq_code, eq_status_str, eq_last_maint, eq_next_cal)) = eq_row else {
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
        Option<Uuid>,
        DateTime<Utc>,
    );

    let inserted: InsertedLogRow = sqlx::query_as(
        r#"
        INSERT INTO public.equipment_maintenance_logs (
            tenant_id, equipment_id, log_type, reported_at, started_at, completed_at,
            downtime_minutes, cost_amount, performed_by, notes, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8::numeric(14,2), $9, $10, $11)
        RETURNING
            id, tenant_id, equipment_id, log_type, reported_at, started_at, completed_at,
            downtime_minutes, cost_amount::double precision, performed_by, notes,
            created_by, created_at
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
    .bind(ctx.user_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %equipment_id, "create_maintenance_log: lỗi INSERT");
        ApiError::database_unavailable()
    })?;

    // Tự động đồng bộ trạng thái & mốc bảo trì/hiệu chuẩn trên thiết bị cha (không tự hồi sinh thiết bị RETIRED)
    let next_status = req.update_equipment_status.unwrap_or_else(|| {
        if current_status == DeviceStatus::Retired {
            DeviceStatus::Retired
        } else if log_type == "REPAIR" && req.completed_at.is_none() {
            DeviceStatus::Broken
        } else if log_type == "MAINTENANCE" && req.completed_at.is_none() {
            DeviceStatus::Maintenance
        } else if req.completed_at.is_some()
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

    if next_status != current_status
        || next_last_maint != eq_last_maint
        || next_cal_date != eq_next_cal
    {
        sqlx::query(
            r#"
            UPDATE public.equipment
            SET
                status = $3::public.device_status,
                last_maintenance_date = $4,
                next_calibration_date = $5,
                version = version + 1
            WHERE id = $1 AND tenant_id = $2
            "#,
        )
        .bind(equipment_id)
        .bind(tenant_id)
        .bind(device_status_str(next_status))
        .bind(next_last_maint)
        .bind(next_cal_date)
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
        is_high_risk: next_status == DeviceStatus::Broken,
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
            created_by: inserted.11,
            created_at: inserted.12,
            evidence_files: Vec::new(),
        }),
    ))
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
            "Loại nhật ký không hợp lệ (chỉ hỗ trợ: MAINTENANCE, CALIBRATION, REPAIR).",
        ))
    }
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
