//! Phân hệ `MOD-011` (`/capa`) — Quản lý Sự cố, Sự không phù hợp (SKPH) & Hành động Khắc phục
//! Phòng ngừa CAPA (`XN.QTQL.025-BM.01`, `WEB_SPEC.md v3.0-RS §3.7`, `M07`).
//!
//! Quy tắc bảo mật & toàn vẹn bắt buộc:
//! - 100% truy vấn qua [`vietqora_db::TenantTx`] (`SET LOCAL ROLE vietqora_api` + RLS)
//!   kèm `tenant_id = $x` tường minh và kiểm `tenants.enabled_modules` (`MOD-011` / `MOD-012`).
//! - Cưỡng chế **Zero-PII** (`422 PII_REJECTED`) đệ quy cho mọi văn bản & JSONB (CCCD 12 số,
//!   SĐT Việt Nam 10 số / `+84`, HL7 `PID|`, ASTM `P|`, từ khóa bệnh nhân).
//! - Khóa `VIEWER` 2 lớp (`403 Forbidden` mọi thao tác ghi).
//! - `LAB_STAFF` (KTV) được báo sự cố mới trong ca (`POST /api/v1/capa/incidents`), cập nhật
//!   thực hiện đầu việc được giao, nhưng bị chặn `403` khi cố phê duyệt / đánh giá hiệu quả / đóng phiếu.
//! - Chuyển trạng thái qua `SELECT ... FOR UPDATE` chống race condition, cấm nhảy cóc trạng thái
//!   (`409 Conflict`), khóa cứng phiếu + bằng chứng kèm `SHA-256` khi `CLOSED`, và mở khóa ngược
//!   chỉ dành cho người có quyền phê duyệt + cờ `REOPEN_LOCKED_PERIOD` + lý do bắt buộc & audit.

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch, post};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Datelike, NaiveDate, SecondsFormat, Utc};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log, canonical_json, normalize_audit_timestamp};
use vietqora_domain::{
    ApiError, ApiResponse, AuditRecordInput, PermissionFlag, RoleCode, TenantContext,
};

use crate::auth::require_write;
use crate::routes::auth::extract_client_ip;
use crate::routes::mod014_equipment::{
    deserialize_double_option, ensure_lab_read_access, ensure_module_enabled, ensure_zero_pii_text,
    escape_like, vietnam_today,
};
use crate::state::AppState;

const ALLOWED_SOURCE_TYPES: [&str; 7] = [
    "IQC",
    "EQA",
    "EQUIPMENT",
    "INVENTORY",
    "ANALYTICAL",
    "CLINICAL_2429",
    "BIOSAFETY_OTHER",
];
const ALLOWED_SUB_SOURCES: [&str; 3] = ["PRE_ANALYTICAL", "ANALYTICAL", "POST_ANALYTICAL"];
const ALLOWED_RISK_LEVELS: [&str; 4] = ["LOW", "MEDIUM", "HIGH", "CRITICAL"];
const ALLOWED_STATUSES: [&str; 5] = ["NEW", "ANALYZING", "IN_PROGRESS", "VERIFYING", "CLOSED"];
const ALLOWED_EFFECTIVENESS: [&str; 3] = ["PENDING", "EFFECTIVE", "INEFFECTIVE"];
const ALLOWED_ACTION_TYPES: [&str; 3] = ["CORRECTION", "CORRECTIVE", "PREVENTIVE"];
const MAX_TITLE_LEN: usize = 200;
const MAX_TEXT_LEN: usize = 4000;
const MAX_SHORT_LEN: usize = 120;
const MIN_REOPEN_REASON_LEN: usize = 10;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/capa/summary", get(get_capa_summary))
        .route("/api/v1/capa/assignees", get(list_capa_assignees))
        .route(
            "/api/v1/capa/incidents",
            get(list_capa_incidents).post(create_capa_incident),
        )
        .route(
            "/api/v1/capa/incidents/{id}",
            get(get_capa_incident).patch(update_capa_incident),
        )
        .route(
            "/api/v1/capa/incidents/{id}/transition",
            post(transition_capa_incident),
        )
        .route(
            "/api/v1/capa/incidents/{id}/actions",
            post(create_capa_action),
        )
        .route(
            "/api/v1/capa/incidents/{id}/actions/{action_id}",
            patch(update_capa_action).delete(delete_capa_action),
        )
}

pub(crate) async fn ensure_capa_enabled(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
) -> Result<(), ApiError> {
    ensure_module_enabled(tx, ctx, "MOD-011").await
}

/// Vai trò quản lý chất lượng / phê duyệt CAPA (`QA`, `TRUONG_KHOA`, `LAB_ADMIN`, `SUPER_ADMIN`).
fn can_manage_capa_approval(ctx: &TenantContext) -> bool {
    !ctx.is_viewer()
        && matches!(
            ctx.role,
            RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::Qa
        )
}

/// Kiểm tra chuỗi có chứa SĐT di động Việt Nam (`03/05/07/08/09 + 8 số`, `+84` hoặc `84 + 3/5/7/8/9 + 8 số`)
/// kể cả khi ngăn cách bằng dấu chấm, gạch ngang, dấu ngoặc, dấu gạch chéo hoặc khoảng trắng.
fn contains_vietnam_phone_pii(value: &str) -> bool {
    let bytes = value.as_bytes();
    let len = bytes.len();
    let mut i = 0usize;
    while i < len {
        let prev_is_digit = i > 0 && bytes[i - 1].is_ascii_digit();
        let starts_plus84 =
            bytes[i] == b'+' && i + 2 < len && bytes[i + 1] == b'8' && bytes[i + 2] == b'4';
        let starts_84 = !prev_is_digit && bytes[i] == b'8' && i + 1 < len && bytes[i + 1] == b'4';
        let starts_zero = !prev_is_digit && bytes[i] == b'0';
        if starts_plus84 || starts_84 || starts_zero {
            let mut j = if starts_plus84 {
                i + 3
            } else if starts_84 {
                i + 2
            } else {
                i + 1
            };
            let mut digits = Vec::with_capacity(11);
            while j < len && digits.len() <= 10 {
                let b = bytes[j];
                if b.is_ascii_digit() {
                    digits.push(b);
                    j += 1;
                } else if matches!(b, b' ' | b'.' | b'-' | b'/' | b')' | b'(')
                    && j + 1 < len
                    && (bytes[j + 1].is_ascii_digit()
                        || matches!(bytes[j + 1], b' ' | b'-' | b'.' | b'('))
                {
                    j += 1;
                } else {
                    break;
                }
            }
            let trailing_digit = j < len && bytes[j].is_ascii_digit();
            if !trailing_digit
                && digits.len() == 9
                && matches!(digits[0], b'3' | b'5' | b'7' | b'8' | b'9')
            {
                return true;
            }
        }
        i += 1;
    }
    false
}

/// Kiểm tra bổ sung các mẫu PII phổ biến tại PXN Việt Nam (không phân biệt hoa/thường cho `PID|`/`P|`,
/// từ khóa bệnh nhân tiếng Việt và SĐT Việt Nam).
pub(crate) fn ensure_capa_zero_pii_text(value: &str) -> Result<(), ApiError> {
    ensure_zero_pii_text(value)?;

    // Kiểm tra không phân biệt hoa/thường cho phân đoạn HL7 `PID|` hoặc ASTM `P|`
    for line in value.lines() {
        let upper = line.trim_start().to_ascii_uppercase();
        if upper.starts_with("PID|") || upper.starts_with("P|") {
            return Err(ApiError::pii_rejected(
                "Từ chối dữ liệu chứa phân đoạn thông tin bệnh nhân HL7/ASTM (Zero-PII).",
            ));
        }
    }

    // Kiểm tra từ khóa PII tiếng Việt
    let lower = value.to_lowercase();
    for marker in [
        "họ tên bệnh nhân",
        "ho ten benh nhan",
        "bệnh nhân:",
        "benh nhan:",
        "số cccd",
        "so cccd",
        "số cmnd",
        "so cmnd",
    ] {
        if lower.contains(marker) {
            return Err(ApiError::pii_rejected(
                "Từ chối dữ liệu chứa từ khóa định danh bệnh nhân (Zero-PII).",
            ));
        }
    }

    if contains_vietnam_phone_pii(value) {
        return Err(ApiError::pii_rejected(
            "Từ chối dữ liệu chứa số điện thoại cá nhân (Zero-PII).",
        ));
    }
    Ok(())
}

pub(crate) fn ensure_capa_zero_pii_json(val: &serde_json::Value) -> Result<(), ApiError> {
    match val {
        serde_json::Value::String(s) => {
            // UUID định danh hệ thống (thiết bị, lô kho, nhân sự) không phải văn bản tự do/CCCD
            if Uuid::parse_str(s.trim()).is_ok() {
                return Ok(());
            }
            ensure_capa_zero_pii_text(s)
        }
        serde_json::Value::Number(n) => ensure_capa_zero_pii_text(&n.to_string()),
        serde_json::Value::Array(arr) => {
            for item in arr {
                ensure_capa_zero_pii_json(item)?;
            }
            Ok(())
        }
        serde_json::Value::Object(map) => {
            for (k, v) in map {
                ensure_capa_zero_pii_text(k)?;
                ensure_capa_zero_pii_json(v)?;
            }
            Ok(())
        }
        _ => Ok(()),
    }
}

fn validate_non_empty_text(raw: &str, label: &str, max_len: usize) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err(ApiError::validation(format!("Vui lòng nhập {label}.")));
    }
    if trimmed.chars().count() > max_len {
        return Err(ApiError::validation(format!(
            "{label} không được vượt quá {max_len} ký tự."
        )));
    }
    ensure_capa_zero_pii_text(trimmed)?;
    Ok(trimmed.to_owned())
}

fn validate_optional_text(
    raw: Option<String>,
    label: &str,
    max_len: usize,
) -> Result<Option<String>, ApiError> {
    let Some(s) = raw else {
        return Ok(None);
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    if trimmed.chars().count() > max_len {
        return Err(ApiError::validation(format!(
            "{label} không được vượt quá {max_len} ký tự."
        )));
    }
    ensure_capa_zero_pii_text(trimmed)?;
    Ok(Some(trimmed.to_owned()))
}

fn validate_enum_str<'a>(raw: &str, allowed: &[&'a str], label: &str) -> Result<&'a str, ApiError> {
    let upper = raw.trim().to_ascii_uppercase();
    allowed
        .iter()
        .copied()
        .find(|v| *v == upper)
        .ok_or_else(|| {
            ApiError::validation(format!(
                "{label} không hợp lệ (`{raw}`). Giá trị cho phép: {}.",
                allowed.join(", ")
            ))
        })
}

fn parse_optional_date(raw: Option<String>, label: &str) -> Result<Option<NaiveDate>, ApiError> {
    let Some(s) = raw else {
        return Ok(None);
    };
    let trimmed = s.trim();
    if trimmed.is_empty() {
        return Ok(None);
    }
    NaiveDate::parse_from_str(trimmed, "%Y-%m-%d")
        .map(Some)
        .map_err(|_| ApiError::validation(format!("{label} phải theo định dạng YYYY-MM-DD.")))
}

fn parse_uuid_from_json(obj: &serde_json::Value, key: &str) -> Option<Uuid> {
    obj.get(key)
        .and_then(|v| v.as_str())
        .and_then(|s| Uuid::parse_str(s).ok())
}

fn parse_date_from_json(obj: &serde_json::Value, key: &str) -> Option<NaiveDate> {
    obj.get(key)
        .and_then(|v| v.as_str())
        .and_then(|s| NaiveDate::parse_from_str(s, "%Y-%m-%d").ok())
}

fn parse_str_from_json(obj: &serde_json::Value, key: &str) -> Option<String> {
    obj.get(key)
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(ToOwned::to_owned)
}

fn compute_is_overdue(status: &str, due_date: Option<NaiveDate>, today: NaiveDate) -> bool {
    if status == "CLOSED" {
        return false;
    }
    due_date.is_some_and(|d| d < today)
}

fn has_valid_rca(part_b: &Option<serde_json::Value>) -> bool {
    let Some(obj) = part_b.as_ref().and_then(|v| v.as_object()) else {
        return false;
    };
    let summary_ok = obj
        .get("root_cause_summary")
        .and_then(|v| v.as_str())
        .is_some_and(|s| !s.trim().is_empty());
    let five_why_ok = obj
        .get("five_why")
        .and_then(|v| v.as_array())
        .is_some_and(|arr| {
            arr.iter()
                .any(|item| item.as_str().is_some_and(|s| !s.trim().is_empty()))
        });
    summary_ok || five_why_ok
}

struct CapaHashInput<'a> {
    tenant_id: Uuid,
    ticket_id: Uuid,
    ticket_code: &'a str,
    source_type: &'a str,
    risk_level: &'a str,
    part_a_json: &'a serde_json::Value,
    part_b_json: &'a Option<serde_json::Value>,
    effectiveness_status: &'a str,
    closed_at: DateTime<Utc>,
    action_digests: &'a [(Uuid, String, String, Option<DateTime<Utc>>)],
    evidence_hashes: &'a [String],
}

fn compute_capa_integrity_hash(input: &CapaHashInput<'_>) -> String {
    let closed_norm = normalize_audit_timestamp(input.closed_at);
    let trimmed_evidence: Vec<&str> = input.evidence_hashes.iter().map(|s| s.trim()).collect();
    let canonical = serde_json::json!({
        "tenant_id": input.tenant_id,
        "id": input.ticket_id,
        "ticket_code": input.ticket_code,
        "source_type": input.source_type,
        "risk_level": input.risk_level,
        "part_a_json": input.part_a_json,
        "part_b_root_cause_json": input.part_b_json,
        "effectiveness_status": input.effectiveness_status,
        "closed_at": closed_norm.to_rfc3339_opts(SecondsFormat::Micros, true),
        "actions": input.action_digests,
        "evidence_sha256": trimmed_evidence,
    });
    let mut hasher = Sha256::new();
    hasher.update(canonical_json(Some(&canonical)).as_bytes());
    hex::encode(hasher.finalize())
}

// =============================================================================
// DTOs
// =============================================================================

#[derive(Debug, Serialize)]
pub struct CapaStatusCounts {
    pub new: i64,
    pub analyzing: i64,
    pub in_progress: i64,
    pub verifying: i64,
    pub closed: i64,
}

#[derive(Debug, Serialize)]
pub struct CapaRiskCounts {
    pub low: i64,
    pub medium: i64,
    pub high: i64,
    pub critical: i64,
}

#[derive(Debug, Serialize)]
pub struct CapaSummaryDto {
    pub total_open: i64,
    pub overdue_count: i64,
    pub waiting_verification: i64,
    pub closed_this_month: i64,
    pub by_status: CapaStatusCounts,
    pub by_risk: CapaRiskCounts,
}

#[derive(Debug, Serialize)]
pub struct CapaAssigneeOptionDto {
    pub id: Uuid,
    pub full_name: String,
    pub employee_code: Option<String>,
    pub role: String,
}

#[derive(Debug, Serialize)]
pub struct CapaEvidenceDto {
    pub id: Uuid,
    pub slot_code: Option<String>,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub sha256: String,
    pub is_locked: bool,
    pub uploaded_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct CapaActionDto {
    pub id: Uuid,
    pub capa_id: Uuid,
    pub action_type: String,
    pub description: String,
    pub assignee_id: Option<Uuid>,
    pub assignee_name: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub completed_at: Option<DateTime<Utc>>,
    pub is_overdue: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct CapaIncidentDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub ticket_code: String,
    pub title: String,
    pub department: Option<String>,
    pub source_type: String,
    pub sub_source: Option<String>,
    pub source_ref_id: Option<Uuid>,
    pub equipment_id: Option<Uuid>,
    pub equipment_code: Option<String>,
    pub equipment_name: Option<String>,
    pub inventory_lot_id: Option<Uuid>,
    pub inventory_lot_number: Option<String>,
    pub qc_lot_id: Option<Uuid>,
    pub risk_level: String,
    pub status: String,
    pub description: String,
    pub immediate_action: Option<String>,
    pub occurred_at: Option<String>,
    pub assignee_id: Option<Uuid>,
    pub assignee_name: Option<String>,
    pub due_date: Option<NaiveDate>,
    pub is_overdue: bool,
    pub part_a_json: serde_json::Value,
    pub part_b_root_cause_json: Option<serde_json::Value>,
    pub effectiveness_status: Option<String>,
    pub followup_ticket_id: Option<Uuid>,
    pub closed_at: Option<DateTime<Utc>>,
    pub integrity_hash: Option<String>,
    pub created_by: Option<Uuid>,
    pub created_by_name: Option<String>,
    pub actions_count: i64,
    pub completed_actions_count: i64,
    pub evidence_count: i64,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct CapaIncidentDetailDto {
    #[serde(flatten)]
    pub incident: CapaIncidentDto,
    pub actions: Vec<CapaActionDto>,
    pub evidence_files: Vec<CapaEvidenceDto>,
}

#[derive(Debug, Serialize)]
pub struct CapaIncidentsListResponse {
    pub items: Vec<CapaIncidentDto>,
    pub total: usize,
    pub summary: CapaSummaryDto,
}

#[derive(Debug, Deserialize)]
pub struct ListCapaIncidentsQuery {
    #[serde(default)]
    pub status: Option<String>,
    #[serde(default)]
    pub risk_level: Option<String>,
    #[serde(default)]
    pub source_type: Option<String>,
    #[serde(default)]
    pub assignee_id: Option<Uuid>,
    #[serde(default)]
    pub overdue_only: Option<bool>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCapaIncidentRequest {
    pub title: String,
    pub source_type: String,
    #[serde(default)]
    pub sub_source: Option<String>,
    #[serde(default)]
    pub department: Option<String>,
    #[serde(default)]
    pub risk_level: Option<String>,
    pub description: String,
    #[serde(default)]
    pub immediate_action: Option<String>,
    #[serde(default)]
    pub occurred_at: Option<String>,
    #[serde(default)]
    pub equipment_id: Option<Uuid>,
    #[serde(default)]
    pub inventory_lot_id: Option<Uuid>,
    #[serde(default)]
    pub qc_lot_id: Option<Uuid>,
    #[serde(default)]
    pub assignee_id: Option<Uuid>,
    #[serde(default)]
    pub due_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCapaIncidentRequest {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub source_type: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub sub_source: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub department: Option<Option<String>>,
    #[serde(default)]
    pub risk_level: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub immediate_action: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub equipment_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub inventory_lot_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub qc_lot_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub assignee_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub due_date: Option<Option<String>>,
    #[serde(default)]
    pub part_b_root_cause_json: Option<serde_json::Value>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub effectiveness_status: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub followup_ticket_id: Option<Option<Uuid>>,
}

#[derive(Debug, Deserialize)]
pub struct TransitionCapaRequest {
    pub target_status: String,
    #[serde(default)]
    pub effectiveness_status: Option<String>,
    #[serde(default)]
    pub effectiveness_note: Option<String>,
    #[serde(default)]
    pub recurrence_check: Option<String>,
    #[serde(default)]
    pub reopen_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateCapaActionRequest {
    pub action_type: String,
    pub description: String,
    #[serde(default)]
    pub assignee_id: Option<Uuid>,
    #[serde(default)]
    pub due_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCapaActionRequest {
    #[serde(default)]
    pub action_type: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub assignee_id: Option<Option<Uuid>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub due_date: Option<Option<String>>,
    #[serde(default)]
    pub completed: Option<bool>,
}

// =============================================================================
// DB Row Models & Validation Helpers
// =============================================================================

fn map_ticket_pg_row(row: PgRow, today: NaiveDate) -> CapaIncidentDto {
    let id: Uuid = row.get("id");
    let tenant_id: Uuid = row.get("tenant_id");
    let ticket_code: String = row.get("ticket_code");
    let source_type: String = row.get("source_type");
    let source_ref_id: Option<Uuid> = row.get("source_ref_id");
    let risk_level: String = row.get("risk_level");
    let status: String = row.get("status");
    let part_a_json: serde_json::Value = row.get("part_a_json");
    let part_b_root_cause_json: Option<serde_json::Value> = row.get("part_b_root_cause_json");
    let effectiveness_status: Option<String> = row.get("effectiveness_status");
    let followup_ticket_id: Option<Uuid> = row.get("followup_ticket_id");
    let closed_at: Option<DateTime<Utc>> = row.get("closed_at");
    let integrity_hash: Option<String> = row.get("integrity_hash");
    let created_by: Option<Uuid> = row.get("created_by");
    let created_at: DateTime<Utc> = row.get("created_at");
    let updated_at: DateTime<Utc> = row.get("updated_at");
    let created_by_name: Option<String> = row.get("created_by_name");
    let assignee_name: Option<String> = row.get("assignee_name");
    let equipment_code: Option<String> = row.get("equipment_code");
    let equipment_name: Option<String> = row.get("equipment_name");
    let inventory_lot_number: Option<String> = row.get("inventory_lot_number");
    let actions_count: i64 = row.get("actions_count");
    let completed_actions_count: i64 = row.get("completed_actions_count");
    let evidence_count: i64 = row.get("evidence_count");

    let title = parse_str_from_json(&part_a_json, "title").unwrap_or_else(|| ticket_code.clone());
    let description = parse_str_from_json(&part_a_json, "description").unwrap_or_default();
    let immediate_action = parse_str_from_json(&part_a_json, "immediate_action");
    let department = parse_str_from_json(&part_a_json, "department");
    let sub_source = parse_str_from_json(&part_a_json, "sub_source");
    let occurred_at = parse_str_from_json(&part_a_json, "occurred_at");
    let equipment_id = parse_uuid_from_json(&part_a_json, "equipment_id");
    let inventory_lot_id = parse_uuid_from_json(&part_a_json, "inventory_lot_id");
    let qc_lot_id = parse_uuid_from_json(&part_a_json, "qc_lot_id");
    let assignee_id = parse_uuid_from_json(&part_a_json, "assignee_id");
    let due_date = parse_date_from_json(&part_a_json, "due_date");
    let is_overdue = compute_is_overdue(&status, due_date, today);

    CapaIncidentDto {
        id,
        tenant_id,
        ticket_code,
        title,
        department,
        source_type,
        sub_source,
        source_ref_id,
        equipment_id,
        equipment_code,
        equipment_name,
        inventory_lot_id,
        inventory_lot_number,
        qc_lot_id,
        risk_level,
        status,
        description,
        immediate_action,
        occurred_at,
        assignee_id,
        assignee_name,
        due_date,
        is_overdue,
        part_a_json,
        part_b_root_cause_json,
        effectiveness_status,
        followup_ticket_id,
        closed_at,
        integrity_hash: integrity_hash.map(|h| h.trim().to_owned()),
        created_by,
        created_by_name,
        actions_count,
        completed_actions_count,
        evidence_count,
        created_at,
        updated_at,
    }
}

#[derive(Default)]
struct TenantRefChecks {
    equipment_id: Option<Uuid>,
    inventory_lot_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    assignee_id: Option<Uuid>,
    followup_ticket_id: Option<Uuid>,
    self_ticket_id: Option<Uuid>,
}

type LockedTicketUpdateRow = (
    String,
    String,
    Option<Uuid>,
    String,
    String,
    serde_json::Value,
    Option<serde_json::Value>,
    Option<String>,
    Option<Uuid>,
    Option<DateTime<Utc>>,
    Option<Uuid>,
);

type LockedTicketTransitionRow = (
    String,
    String,
    String,
    String,
    serde_json::Value,
    Option<serde_json::Value>,
    Option<String>,
    Option<DateTime<Utc>>,
    Option<String>,
);

type LockedActionRow = (
    String,
    String,
    Option<Uuid>,
    Option<NaiveDate>,
    Option<DateTime<Utc>>,
);

async fn verify_tenant_references(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    refs: &TenantRefChecks,
) -> Result<(), ApiError> {
    if let Some(eq_id) = refs.equipment_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.equipment WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)",
        )
        .bind(tenant_id)
        .bind(eq_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        if !ok {
            return Err(ApiError::not_found(
                "Không tìm thấy thiết bị liên kết trong phòng xét nghiệm.",
            ));
        }
    }
    if let Some(lot_id) = refs.inventory_lot_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.inventory_lots WHERE tenant_id = $1 AND id = $2)",
        )
        .bind(tenant_id)
        .bind(lot_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        if !ok {
            return Err(ApiError::not_found(
                "Không tìm thấy lô vật tư / hóa chất liên kết trong phòng xét nghiệm.",
            ));
        }
    }
    if let Some(qc_id) = refs.qc_lot_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.qc_lots WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)",
        )
        .bind(tenant_id)
        .bind(qc_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        if !ok {
            return Err(ApiError::not_found(
                "Không tìm thấy lô QC liên kết trong phòng xét nghiệm.",
            ));
        }
    }
    if let Some(uid) = refs.assignee_id {
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.users WHERE tenant_id = $1 AND id = $2 AND is_active = true AND role <> 'VIEWER')",
        )
        .bind(tenant_id)
        .bind(uid)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        if !ok {
            return Err(ApiError::not_found(
                "Không tìm thấy nhân sự phụ trách (có quyền thao tác) đang hoạt động trong phòng xét nghiệm.",
            ));
        }
    }
    if let Some(fu_id) = refs.followup_ticket_id {
        if refs.self_ticket_id.is_some_and(|sid| sid == fu_id) {
            return Err(ApiError::validation(
                "Phiếu nối tiếp không thể trỏ vào chính phiếu hiện tại.",
            ));
        }
        let ok: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.capa_tickets WHERE tenant_id = $1 AND id = $2)",
        )
        .bind(tenant_id)
        .bind(fu_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
        if !ok {
            return Err(ApiError::not_found(
                "Không tìm thấy phiếu SKPH nối tiếp trong phòng xét nghiệm.",
            ));
        }
    }
    Ok(())
}

pub(crate) async fn next_ticket_code(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
) -> Result<String, ApiError> {
    let year = vietnam_today().year();
    let lock_key = format!("capa_code:{tenant_id}:{year}");
    sqlx::query("SELECT pg_advisory_xact_lock(hashtextextended($1, 0))")
        .bind(&lock_key)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(|e| {
            tracing::error!(error = %e, %tenant_id, "next_ticket_code: lỗi pg_advisory_xact_lock");
            ApiError::database_unavailable()
        })?;

    let prefix = format!("SKPH-{year}-");
    let like_pattern = format!("{prefix}%");
    let existing_codes: Vec<String> = sqlx::query_scalar(
        r#"
        SELECT ticket_code
        FROM public.capa_tickets
        WHERE tenant_id = $1 AND ticket_code LIKE $2
        "#,
    )
    .bind(tenant_id)
    .bind(&like_pattern)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "next_ticket_code: lỗi đọc mã phiếu");
        ApiError::database_unavailable()
    })?;

    let max_seq = existing_codes
        .iter()
        .filter_map(|c| c.strip_prefix(&prefix))
        .filter_map(|s| s.parse::<u32>().ok())
        .max()
        .unwrap_or(0);

    Ok(format!("{prefix}{:03}", max_seq + 1))
}

async fn fetch_capa_summary_in_tx(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
) -> Result<CapaSummaryDto, ApiError> {
    let today = vietnam_today();
    let month_start = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap_or(today);

    let row: PgRow = sqlx::query(
        r#"
        SELECT
            COUNT(*) FILTER (WHERE status <> 'CLOSED')::bigint AS total_open,
            COUNT(*) FILTER (
                WHERE status <> 'CLOSED'
                  AND (part_a_json->>'due_date') ~ '^\d{4}-\d{2}-\d{2}$'
                  AND (part_a_json->>'due_date')::date < $2
            )::bigint AS overdue_count,
            COUNT(*) FILTER (WHERE status = 'VERIFYING')::bigint AS waiting_verification,
            COUNT(*) FILTER (
                WHERE status = 'CLOSED'
                  AND closed_at IS NOT NULL
                  AND ((closed_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date >= $3)
            )::bigint AS closed_this_month,
            COUNT(*) FILTER (WHERE status = 'NEW')::bigint AS st_new,
            COUNT(*) FILTER (WHERE status = 'ANALYZING')::bigint AS st_analyzing,
            COUNT(*) FILTER (WHERE status = 'IN_PROGRESS')::bigint AS st_in_progress,
            COUNT(*) FILTER (WHERE status = 'VERIFYING')::bigint AS st_verifying,
            COUNT(*) FILTER (WHERE status = 'CLOSED')::bigint AS st_closed,
            COUNT(*) FILTER (WHERE risk_level = 'LOW')::bigint AS rk_low,
            COUNT(*) FILTER (WHERE risk_level = 'MEDIUM')::bigint AS rk_medium,
            COUNT(*) FILTER (WHERE risk_level = 'HIGH')::bigint AS rk_high,
            COUNT(*) FILTER (WHERE risk_level = 'CRITICAL')::bigint AS rk_critical
        FROM public.capa_tickets
        WHERE tenant_id = $1
        "#,
    )
    .bind(tenant_id)
    .bind(today)
    .bind(month_start)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "fetch_capa_summary_in_tx: lỗi tổng hợp capa_tickets");
        ApiError::database_unavailable()
    })?;

    Ok(CapaSummaryDto {
        total_open: row.get("total_open"),
        overdue_count: row.get("overdue_count"),
        waiting_verification: row.get("waiting_verification"),
        closed_this_month: row.get("closed_this_month"),
        by_status: CapaStatusCounts {
            new: row.get("st_new"),
            analyzing: row.get("st_analyzing"),
            in_progress: row.get("st_in_progress"),
            verifying: row.get("st_verifying"),
            closed: row.get("st_closed"),
        },
        by_risk: CapaRiskCounts {
            low: row.get("rk_low"),
            medium: row.get("rk_medium"),
            high: row.get("rk_high"),
            critical: row.get("rk_critical"),
        },
    })
}

async fn fetch_ticket_detail_in_tx(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    ticket_id: Uuid,
) -> Result<CapaIncidentDetailDto, ApiError> {
    let today = vietnam_today();
    let row: PgRow = sqlx::query(
        r#"
        SELECT
            t.id,
            t.tenant_id,
            t.ticket_code,
            t.source_type,
            t.source_ref_id,
            t.risk_level,
            t.status,
            t.part_a_json,
            t.part_b_root_cause_json,
            t.effectiveness_status,
            t.followup_ticket_id,
            t.closed_at,
            t.integrity_hash::text AS integrity_hash,
            t.created_by,
            t.created_at,
            t.updated_at,
            cu.full_name AS created_by_name,
            au.full_name AS assignee_name,
            eq.code AS equipment_code,
            eq.name AS equipment_name,
            il.lot_number AS inventory_lot_number,
            COALESCE((SELECT COUNT(*)::bigint FROM public.capa_actions a WHERE a.tenant_id = t.tenant_id AND a.capa_id = t.id), 0) AS actions_count,
            COALESCE((SELECT COUNT(*)::bigint FROM public.capa_actions a WHERE a.tenant_id = t.tenant_id AND a.capa_id = t.id AND a.completed_at IS NOT NULL), 0) AS completed_actions_count,
            COALESCE((SELECT COUNT(*)::bigint FROM public.evidence_files f WHERE f.tenant_id = t.tenant_id AND f.owner_module IN ('MOD-011', 'MOD-012') AND f.owner_id = t.id AND f.status = 'COMMITTED'), 0) AS evidence_count
        FROM public.capa_tickets t
        LEFT JOIN public.users cu ON cu.id = t.created_by AND cu.tenant_id = t.tenant_id
        LEFT JOIN public.users au ON au.id = NULLIF(t.part_a_json->>'assignee_id', '')::uuid AND au.tenant_id = t.tenant_id
        LEFT JOIN public.equipment eq ON eq.id = NULLIF(t.part_a_json->>'equipment_id', '')::uuid AND eq.tenant_id = t.tenant_id AND NOT eq.is_deleted
        LEFT JOIN public.inventory_lots il ON il.id = NULLIF(t.part_a_json->>'inventory_lot_id', '')::uuid AND il.tenant_id = t.tenant_id
        WHERE t.tenant_id = $1 AND t.id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(ticket_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %ticket_id, "fetch_ticket_detail_in_tx: lỗi đọc ticket");
        ApiError::database_unavailable()
    })?
    .ok_or_else(|| {
        ApiError::not_found("Không tìm thấy phiếu Sự cố / SKPH trong phòng xét nghiệm.")
    })?;

    let incident = map_ticket_pg_row(row, today);

    let action_rows: Vec<PgRow> = sqlx::query(
        r#"
        SELECT
            a.id, a.capa_id, a.action_type, a.description,
            a.assignee_id, u.full_name AS assignee_name,
            a.due_date, a.completed_at, a.created_at, a.updated_at
        FROM public.capa_actions a
        LEFT JOIN public.users u ON u.id = a.assignee_id AND u.tenant_id = a.tenant_id
        WHERE a.tenant_id = $1 AND a.capa_id = $2
        ORDER BY a.created_at ASC
        "#,
    )
    .bind(tenant_id)
    .bind(ticket_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %ticket_id, "fetch_ticket_detail_in_tx: lỗi đọc capa_actions");
        ApiError::database_unavailable()
    })?;

    let actions: Vec<CapaActionDto> = action_rows
        .into_iter()
        .map(|r| {
            let due_date: Option<NaiveDate> = r.get("due_date");
            let completed_at: Option<DateTime<Utc>> = r.get("completed_at");
            let is_overdue = completed_at.is_none() && due_date.is_some_and(|d| d < today);
            CapaActionDto {
                id: r.get("id"),
                capa_id: r.get("capa_id"),
                action_type: r.get("action_type"),
                description: r.get("description"),
                assignee_id: r.get("assignee_id"),
                assignee_name: r.get("assignee_name"),
                due_date,
                completed_at,
                is_overdue,
                created_at: r.get("created_at"),
                updated_at: r.get("updated_at"),
            }
        })
        .collect();

    let ev_rows: Vec<PgRow> = sqlx::query(
        r#"
        SELECT id, slot_code, file_name, mime_type, file_size_bytes, sha256::text AS sha256, is_locked, uploaded_at
        FROM public.evidence_files
        WHERE tenant_id = $1
          AND owner_module IN ('MOD-011', 'MOD-012')
          AND owner_id = $2
          AND status = 'COMMITTED'
        ORDER BY uploaded_at DESC
        "#,
    )
    .bind(tenant_id)
    .bind(ticket_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %ticket_id, "fetch_ticket_detail_in_tx: lỗi đọc evidence_files");
        ApiError::database_unavailable()
    })?;

    let evidence_files: Vec<CapaEvidenceDto> = ev_rows
        .into_iter()
        .map(|r| CapaEvidenceDto {
            id: r.get("id"),
            slot_code: r.get("slot_code"),
            file_name: r.get("file_name"),
            mime_type: r.get("mime_type"),
            file_size_bytes: r.get("file_size_bytes"),
            sha256: r.get::<String, _>("sha256").trim().to_owned(),
            is_locked: r.get("is_locked"),
            uploaded_at: r.get("uploaded_at"),
        })
        .collect();

    Ok(CapaIncidentDetailDto {
        incident,
        actions,
        evidence_files,
    })
}

// =============================================================================
// Handlers
// =============================================================================

/// `GET /api/v1/capa/summary` — Thống kê nhanh cho đầu trang CAPA và `/dashboard`.
async fn get_capa_summary(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<CapaSummaryDto>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    let summary = fetch_capa_summary_in_tx(&mut tx, tenant_id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(summary))
}

/// `GET /api/v1/capa/assignees` — Danh sách nhân sự hoạt động trong Lab để phân công CAPA.
async fn list_capa_assignees(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<CapaAssigneeOptionDto>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    let rows: Vec<(Uuid, String, Option<String>, String)> = sqlx::query_as(
        r#"
        SELECT id, full_name, employee_code, role
        FROM public.users
        WHERE tenant_id = $1 AND is_active = true AND role <> 'VIEWER'
        ORDER BY full_name ASC
        "#,
    )
    .bind(tenant_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "list_capa_assignees: lỗi đọc users");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;
    let items = rows
        .into_iter()
        .map(
            |(id, full_name, employee_code, role)| CapaAssigneeOptionDto {
                id,
                full_name,
                employee_code,
                role,
            },
        )
        .collect();
    Ok(ApiResponse::ok(items))
}

/// `GET /api/v1/capa/incidents` — Danh sách phiếu Sự cố / SKPH & CAPA kèm bộ lọc & thống kê.
async fn list_capa_incidents(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListCapaIncidentsQuery>,
) -> Result<ApiResponse<CapaIncidentsListResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;

    let status_filter = match query
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => Some(validate_enum_str(s, &ALLOWED_STATUSES, "Trạng thái phiếu")?.to_owned()),
        None => None,
    };
    let risk_filter = match query
        .risk_level
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => Some(validate_enum_str(s, &ALLOWED_RISK_LEVELS, "Mức độ rủi ro")?.to_owned()),
        None => None,
    };
    let source_filter = match query
        .source_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => Some(validate_enum_str(s, &ALLOWED_SOURCE_TYPES, "Nguồn phát sinh")?.to_owned()),
        None => None,
    };
    let search_pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like(s)));

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    let today = vietnam_today();
    let overdue_only = query.overdue_only.unwrap_or(false);
    let rows: Vec<PgRow> = sqlx::query(
        r#"
        SELECT
            t.id,
            t.tenant_id,
            t.ticket_code,
            t.source_type,
            t.source_ref_id,
            t.risk_level,
            t.status,
            t.part_a_json,
            t.part_b_root_cause_json,
            t.effectiveness_status,
            t.followup_ticket_id,
            t.closed_at,
            t.integrity_hash::text AS integrity_hash,
            t.created_by,
            t.created_at,
            t.updated_at,
            cu.full_name AS created_by_name,
            au.full_name AS assignee_name,
            eq.code AS equipment_code,
            eq.name AS equipment_name,
            il.lot_number AS inventory_lot_number,
            COALESCE(ac.actions_count, 0)::bigint AS actions_count,
            COALESCE(ac.completed_actions_count, 0)::bigint AS completed_actions_count,
            COALESCE(ec.evidence_count, 0)::bigint AS evidence_count
        FROM public.capa_tickets t
        LEFT JOIN public.users cu ON cu.id = t.created_by AND cu.tenant_id = t.tenant_id
        LEFT JOIN public.users au ON au.id = NULLIF(t.part_a_json->>'assignee_id', '')::uuid AND au.tenant_id = t.tenant_id
        LEFT JOIN public.equipment eq ON eq.id = NULLIF(t.part_a_json->>'equipment_id', '')::uuid AND eq.tenant_id = t.tenant_id AND NOT eq.is_deleted
        LEFT JOIN public.inventory_lots il ON il.id = NULLIF(t.part_a_json->>'inventory_lot_id', '')::uuid AND il.tenant_id = t.tenant_id
        LEFT JOIN (
            SELECT
                capa_id,
                COUNT(*)::bigint AS actions_count,
                COUNT(*) FILTER (WHERE completed_at IS NOT NULL)::bigint AS completed_actions_count
            FROM public.capa_actions
            WHERE tenant_id = $1
            GROUP BY capa_id
        ) ac ON ac.capa_id = t.id
        LEFT JOIN (
            SELECT
                owner_id,
                COUNT(*)::bigint AS evidence_count
            FROM public.evidence_files
            WHERE tenant_id = $1
              AND owner_module IN ('MOD-011', 'MOD-012')
              AND status = 'COMMITTED'
            GROUP BY owner_id
        ) ec ON ec.owner_id = t.id
        WHERE t.tenant_id = $1
          AND ($2::text IS NULL OR t.status = $2)
          AND ($3::text IS NULL OR t.risk_level = $3)
          AND ($4::text IS NULL OR t.source_type = $4)
          AND ($5::uuid IS NULL OR NULLIF(t.part_a_json->>'assignee_id', '')::uuid = $5)
          AND (
            $6::text IS NULL
            OR t.ticket_code ILIKE $6 ESCAPE '\'
            OR COALESCE(t.part_a_json->>'title', '') ILIKE $6 ESCAPE '\'
            OR COALESCE(t.part_a_json->>'description', '') ILIKE $6 ESCAPE '\'
          )
          AND (
            NOT $7::boolean
            OR (
              t.status <> 'CLOSED'
              AND (t.part_a_json->>'due_date') ~ '^\d{4}-\d{2}-\d{2}$'
              AND (t.part_a_json->>'due_date')::date < $8
            )
          )
        ORDER BY
          CASE WHEN t.status = 'CLOSED' THEN 1 ELSE 0 END ASC,
          t.created_at DESC
        LIMIT 300
        "#,
    )
    .bind(tenant_id)
    .bind(status_filter.as_deref())
    .bind(risk_filter.as_deref())
    .bind(source_filter.as_deref())
    .bind(query.assignee_id)
    .bind(search_pattern.as_deref())
    .bind(overdue_only)
    .bind(today)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "list_capa_incidents: lỗi đọc danh sách CAPA");
        ApiError::database_unavailable()
    })?;

    let summary = fetch_capa_summary_in_tx(&mut tx, tenant_id).await?;
    tx.commit().await?;

    let items: Vec<CapaIncidentDto> = rows
        .into_iter()
        .map(|r| map_ticket_pg_row(r, today))
        .collect();
    let total = items.len();

    Ok(ApiResponse::ok(CapaIncidentsListResponse {
        items,
        total,
        summary,
    }))
}

/// `GET /api/v1/capa/incidents/{id}` — Chi tiết phiếu CAPA kèm danh sách hành động & bằng chứng.
async fn get_capa_incident(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<CapaIncidentDetailDto>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    let detail = fetch_ticket_detail_in_tx(&mut tx, tenant_id, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}

/// `POST /api/v1/capa/incidents` — Ghi nhận Sự cố / SKPH mới (cho phép cả `LAB_STAFF` trong ca).
async fn create_capa_incident(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateCapaIncidentRequest>,
) -> Result<(StatusCode, ApiResponse<CapaIncidentDetailDto>), ApiError> {
    require_write(&ctx)?;
    ensure_lab_read_access(&ctx)?;

    let title = validate_non_empty_text(&req.title, "Tiêu đề sự cố", MAX_TITLE_LEN)?;
    let description = validate_non_empty_text(&req.description, "Mô tả sự cố", MAX_TEXT_LEN)?;
    let immediate_action = validate_optional_text(
        req.immediate_action,
        "Hành động xử lý tức thời",
        MAX_TEXT_LEN,
    )?;
    let department = validate_optional_text(req.department, "Khoa / Bộ phận", MAX_SHORT_LEN)?;
    let source_type =
        validate_enum_str(&req.source_type, &ALLOWED_SOURCE_TYPES, "Nguồn phát sinh")?;
    let sub_source = match req
        .sub_source
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => Some(validate_enum_str(
            s,
            &ALLOWED_SUB_SOURCES,
            "Giai đoạn xét nghiệm",
        )?),
        None => None,
    };
    let risk_level = match req
        .risk_level
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => validate_enum_str(s, &ALLOWED_RISK_LEVELS, "Mức độ nghiêm trọng")?,
        None => "MEDIUM",
    };
    let occurred_at = validate_optional_text(req.occurred_at, "Thời điểm phát sinh", 64)?;
    let due_date = parse_optional_date(req.due_date, "Hạn xử lý")?;

    // Chỉ quản lý/QA mới được chỉ định assignee ngay lúc tạo; KTV tạo phiếu mặc định để trống hoặc tự nhận
    let assignee_id = if can_manage_capa_approval(&ctx) {
        req.assignee_id
    } else {
        req.assignee_id.filter(|uid| *uid == ctx.user_id)
    };

    let source_ref_id = req.equipment_id.or(req.inventory_lot_id).or(req.qc_lot_id);

    let part_a_json = serde_json::json!({
        "title": title,
        "department": department,
        "sub_source": sub_source,
        "occurred_at": occurred_at,
        "description": description,
        "immediate_action": immediate_action,
        "equipment_id": req.equipment_id,
        "inventory_lot_id": req.inventory_lot_id,
        "qc_lot_id": req.qc_lot_id,
        "assignee_id": assignee_id,
        "due_date": due_date.map(|d| d.format("%Y-%m-%d").to_string()),
    });
    ensure_capa_zero_pii_json(&part_a_json)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    verify_tenant_references(
        &mut tx,
        tenant_id,
        &TenantRefChecks {
            equipment_id: req.equipment_id,
            inventory_lot_id: req.inventory_lot_id,
            qc_lot_id: req.qc_lot_id,
            assignee_id,
            ..Default::default()
        },
    )
    .await?;

    let ticket_code = next_ticket_code(&mut tx, tenant_id).await?;
    let new_id = Uuid::new_v4();

    sqlx::query(
        r#"
        INSERT INTO public.capa_tickets (
            id, tenant_id, ticket_code, source_type, source_ref_id,
            risk_level, status, part_a_json, created_by
        )
        VALUES ($1, $2, $3, $4, $5, $6, 'NEW', $7, $8)
        "#,
    )
    .bind(new_id)
    .bind(tenant_id)
    .bind(&ticket_code)
    .bind(source_type)
    .bind(source_ref_id)
    .bind(risk_level)
    .bind(&part_a_json)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, "create_capa_incident: lỗi INSERT capa_tickets");
        ApiError::database_unavailable()
    })?;

    let detail = fetch_ticket_detail_in_tx(&mut tx, tenant_id, new_id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-011".to_owned(),
            action: "CAPA_CREATE".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({
                "ticket_id": new_id,
                "ticket_code": detail.incident.ticket_code,
                "title": detail.incident.title,
                "source_type": detail.incident.source_type,
                "risk_level": detail.incident.risk_level,
                "status": detail.incident.status,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(detail)))
}

/// `PATCH /api/v1/capa/incidents/{id}` — Cập nhật phân loại, phân công, RCA 5-Why / 5M.
async fn update_capa_incident(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<UpdateCapaIncidentRequest>,
) -> Result<ApiResponse<CapaIncidentDetailDto>, ApiError> {
    require_write(&ctx)?;
    ensure_lab_read_access(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    // Khóa hàng FOR UPDATE chống ghi đè đồng thời & kiểm trạng thái đóng bất biến
    let locked: Option<LockedTicketUpdateRow> = sqlx::query_as(
        r#"
        SELECT ticket_code, source_type, source_ref_id, risk_level, status,
               part_a_json, part_b_root_cause_json, effectiveness_status,
               followup_ticket_id, closed_at, created_by
        FROM public.capa_tickets
        WHERE tenant_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %id, "update_capa_incident: lỗi khóa dòng");
        ApiError::database_unavailable()
    })?;

    let Some((
        ticket_code,
        cur_source_type,
        cur_source_ref_id,
        cur_risk_level,
        cur_status,
        cur_part_a,
        cur_part_b,
        cur_eff,
        cur_followup,
        closed_at,
        created_by,
    )) = locked
    else {
        return Err(ApiError::not_found(
            "Không tìm thấy phiếu Sự cố / SKPH trong phòng xét nghiệm.",
        ));
    };

    if closed_at.is_some() || cur_status == "CLOSED" {
        return Err(ApiError::record_locked(
            "Phiếu Sự cố / SKPH đã đóng bất biến, không thể chỉnh sửa.",
        ));
    }

    let is_approver = can_manage_capa_approval(&ctx);
    if !is_approver {
        // KTV không được sửa RCA/đánh giá hiệu quả/phân công người khác/phiếu không do mình tạo khi đã qua NEW
        if req.effectiveness_status.is_some()
            || req.part_b_root_cause_json.is_some()
            || req.assignee_id.is_some()
            || req.followup_ticket_id.is_some()
        {
            return Err(ApiError::forbidden());
        }
        if cur_status != "NEW" || created_by != Some(ctx.user_id) {
            return Err(ApiError::forbidden());
        }
    }

    let before_snapshot = serde_json::json!({
        "ticket_code": ticket_code,
        "source_type": cur_source_type,
        "source_ref_id": cur_source_ref_id,
        "risk_level": cur_risk_level,
        "status": cur_status,
        "part_a_json": cur_part_a,
        "part_b_root_cause_json": cur_part_b,
        "effectiveness_status": cur_eff,
        "followup_ticket_id": cur_followup,
    });

    let mut next_part_a = cur_part_a.clone();
    if !next_part_a.is_object() {
        next_part_a = serde_json::json!({});
    }
    let part_a_map = next_part_a.as_object_mut().ok_or_else(ApiError::internal)?;

    if let Some(t) = req.title {
        let valid = validate_non_empty_text(&t, "Tiêu đề sự cố", MAX_TITLE_LEN)?;
        part_a_map.insert("title".to_owned(), serde_json::Value::String(valid));
    }
    if let Some(d) = req.description {
        let valid = validate_non_empty_text(&d, "Mô tả sự cố", MAX_TEXT_LEN)?;
        part_a_map.insert("description".to_owned(), serde_json::Value::String(valid));
    }
    if let Some(opt_imm) = req.immediate_action {
        let valid = validate_optional_text(opt_imm, "Hành động xử lý tức thời", MAX_TEXT_LEN)?;
        part_a_map.insert(
            "immediate_action".to_owned(),
            valid.map_or(serde_json::Value::Null, serde_json::Value::String),
        );
    }
    if let Some(opt_dept) = req.department {
        let valid = validate_optional_text(opt_dept, "Khoa / Bộ phận", MAX_SHORT_LEN)?;
        part_a_map.insert(
            "department".to_owned(),
            valid.map_or(serde_json::Value::Null, serde_json::Value::String),
        );
    }
    if let Some(opt_sub) = req.sub_source {
        let val = match opt_sub.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
            Some(s) => serde_json::Value::String(
                validate_enum_str(s, &ALLOWED_SUB_SOURCES, "Giai đoạn xét nghiệm")?.to_owned(),
            ),
            None => serde_json::Value::Null,
        };
        part_a_map.insert("sub_source".to_owned(), val);
    }

    let mut check_eq: Option<Uuid> = None;
    let mut check_lot: Option<Uuid> = None;
    let mut check_qc: Option<Uuid> = None;
    let mut check_assignee: Option<Uuid> = None;
    let has_link_patch =
        req.equipment_id.is_some() || req.inventory_lot_id.is_some() || req.qc_lot_id.is_some();

    if let Some(opt_eq) = req.equipment_id {
        check_eq = opt_eq;
        part_a_map.insert(
            "equipment_id".to_owned(),
            opt_eq.map_or(serde_json::Value::Null, |u| {
                serde_json::Value::String(u.to_string())
            }),
        );
    }
    if let Some(opt_lot) = req.inventory_lot_id {
        check_lot = opt_lot;
        part_a_map.insert(
            "inventory_lot_id".to_owned(),
            opt_lot.map_or(serde_json::Value::Null, |u| {
                serde_json::Value::String(u.to_string())
            }),
        );
    }
    if let Some(opt_qc) = req.qc_lot_id {
        check_qc = opt_qc;
        part_a_map.insert(
            "qc_lot_id".to_owned(),
            opt_qc.map_or(serde_json::Value::Null, |u| {
                serde_json::Value::String(u.to_string())
            }),
        );
    }
    if let Some(opt_assignee) = req.assignee_id {
        check_assignee = opt_assignee;
        part_a_map.insert(
            "assignee_id".to_owned(),
            opt_assignee.map_or(serde_json::Value::Null, |u| {
                serde_json::Value::String(u.to_string())
            }),
        );
    }
    if let Some(opt_due) = req.due_date {
        let parsed = parse_optional_date(opt_due, "Hạn xử lý")?;
        part_a_map.insert(
            "due_date".to_owned(),
            parsed.map_or(serde_json::Value::Null, |d| {
                serde_json::Value::String(d.format("%Y-%m-%d").to_string())
            }),
        );
    }

    let iqc_batch_linked =
        cur_source_type == "IQC" && parse_uuid_from_json(&cur_part_a, "iqc_batch_id").is_some();

    let next_source_type = match req.source_type {
        Some(s) => {
            let validated = validate_enum_str(&s, &ALLOWED_SOURCE_TYPES, "Nguồn phát sinh")?;
            if iqc_batch_linked && validated != "IQC" {
                return Err(ApiError::conflict(
                    "Không thể đổi nguồn phát sinh của phiếu SKPH liên kết từ lượt nội kiểm IQC.",
                ));
            }
            validated.to_owned()
        }
        None => cur_source_type,
    };
    let next_risk_level = match req.risk_level {
        Some(r) => validate_enum_str(&r, &ALLOWED_RISK_LEVELS, "Mức độ nghiêm trọng")?.to_owned(),
        None => cur_risk_level,
    };

    let next_part_b = match req.part_b_root_cause_json {
        Some(val) => {
            if !val.is_object() {
                return Err(ApiError::validation(
                    "Nội dung phân tích nguyên nhân gốc (RCA) phải là đối tượng JSON.",
                ));
            }
            let serialized = serde_json::to_string(&val)
                .map_err(|_| ApiError::validation("JSON phân tích RCA không hợp lệ."))?;
            if serialized.len() > 32 * 1024 {
                return Err(ApiError::validation(
                    "Nội dung phân tích RCA vượt quá giới hạn 32 KB.",
                ));
            }
            ensure_capa_zero_pii_json(&val)?;
            // Khóa các trường hệ thống quản trị (reopen_history, approved_by, approved_at):
            // luôn xóa giá trị do client gửi và chỉ khôi phục giá trị đã tồn tại từ DB.
            let mut merged = val;
            if let Some(new_obj) = merged.as_object_mut() {
                for protected_key in ["reopen_history", "approved_by", "approved_at"] {
                    new_obj.remove(protected_key);
                    if let Some(old_val) = cur_part_b
                        .as_ref()
                        .and_then(|b| b.get(protected_key))
                        .cloned()
                    {
                        new_obj.insert(protected_key.to_owned(), old_val);
                    }
                }
            }
            let wrapped = Some(merged);
            if matches!(cur_status.as_str(), "IN_PROGRESS" | "VERIFYING")
                && !has_valid_rca(&wrapped)
            {
                return Err(ApiError::validation(
                    "Không thể xóa trống Phân tích nguyên nhân gốc (RCA) khi phiếu đã ở bước Đang thực hiện hoặc Chờ đánh giá.",
                ));
            }
            wrapped
        }
        None => cur_part_b,
    };

    let next_eff = match req.effectiveness_status {
        Some(opt) => {
            if cur_status != "VERIFYING" {
                return Err(ApiError::validation(
                    "Chỉ được cập nhật kết luận đánh giá hiệu quả khi phiếu ở trạng thái Chờ đánh giá (`VERIFYING`).",
                ));
            }
            match opt {
                Some(s) => Some(
                    validate_enum_str(&s, &ALLOWED_EFFECTIVENESS, "Đánh giá hiệu quả")?.to_owned(),
                ),
                None => None,
            }
        }
        None => cur_eff,
    };

    let next_followup = match req.followup_ticket_id {
        Some(v) => v,
        None => cur_followup,
    };

    let linked_source_ref = parse_uuid_from_json(&next_part_a, "equipment_id")
        .or_else(|| parse_uuid_from_json(&next_part_a, "inventory_lot_id"))
        .or_else(|| parse_uuid_from_json(&next_part_a, "qc_lot_id"));
    let next_source_ref = if iqc_batch_linked {
        cur_source_ref_id.or_else(|| parse_uuid_from_json(&cur_part_a, "iqc_batch_id"))
    } else if has_link_patch {
        linked_source_ref
    } else {
        linked_source_ref.or(cur_source_ref_id)
    };

    ensure_capa_zero_pii_json(&next_part_a)?;
    verify_tenant_references(
        &mut tx,
        tenant_id,
        &TenantRefChecks {
            equipment_id: check_eq,
            inventory_lot_id: check_lot,
            qc_lot_id: check_qc,
            assignee_id: check_assignee,
            followup_ticket_id: next_followup,
            self_ticket_id: Some(id),
        },
    )
    .await?;

    sqlx::query(
        r#"
        UPDATE public.capa_tickets
        SET source_type = $1,
            source_ref_id = $2,
            risk_level = $3,
            part_a_json = $4,
            part_b_root_cause_json = $5,
            effectiveness_status = $6,
            followup_ticket_id = $7
        WHERE tenant_id = $8 AND id = $9
        "#,
    )
    .bind(&next_source_type)
    .bind(next_source_ref)
    .bind(&next_risk_level)
    .bind(&next_part_a)
    .bind(&next_part_b)
    .bind(next_eff.as_deref())
    .bind(next_followup)
    .bind(tenant_id)
    .bind(id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        if let sqlx::Error::Database(db_err) = &e
            && db_err.code().as_deref() == Some("23505")
        {
            return ApiError::conflict("Dữ liệu phiếu SKPH bị trùng khóa liên kết.");
        }
        tracing::error!(error = %e, %tenant_id, %id, "update_capa_incident: lỗi UPDATE");
        ApiError::database_unavailable()
    })?;

    let detail = fetch_ticket_detail_in_tx(&mut tx, tenant_id, id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-011".to_owned(),
            action: "CAPA_UPDATE".to_owned(),
            is_high_risk: false,
            before_json: Some(before_snapshot),
            after_json: Some(serde_json::json!({
                "ticket_id": id,
                "ticket_code": detail.incident.ticket_code,
                "source_type": detail.incident.source_type,
                "source_ref_id": detail.incident.source_ref_id,
                "risk_level": detail.incident.risk_level,
                "status": detail.incident.status,
                "part_a_json": detail.incident.part_a_json,
                "part_b_root_cause_json": detail.incident.part_b_root_cause_json,
                "effectiveness_status": detail.incident.effectiveness_status,
                "followup_ticket_id": detail.incident.followup_ticket_id,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}

/// `POST /api/v1/capa/incidents/{id}/transition` — Máy trạng thái chặt (FOR UPDATE) + Khóa SHA-256 / Mở lại.
async fn transition_capa_incident(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<TransitionCapaRequest>,
) -> Result<ApiResponse<CapaIncidentDetailDto>, ApiError> {
    require_write(&ctx)?;
    ensure_lab_read_access(&ctx)?;

    let target = validate_enum_str(&req.target_status, &ALLOWED_STATUSES, "Trạng thái đích")?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    let locked: Option<LockedTicketTransitionRow> = sqlx::query_as(
        r#"
        SELECT ticket_code, source_type, risk_level, status,
               part_a_json, part_b_root_cause_json, effectiveness_status,
               closed_at, integrity_hash::text AS integrity_hash
        FROM public.capa_tickets
        WHERE tenant_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %id, "transition_capa_incident: lỗi khóa dòng");
        ApiError::database_unavailable()
    })?;

    let Some((
        ticket_code,
        source_type,
        risk_level,
        cur_status,
        part_a_json,
        cur_part_b,
        cur_eff,
        cur_closed_at,
        cur_hash,
    )) = locked
    else {
        return Err(ApiError::not_found(
            "Không tìm thấy phiếu Sự cố / SKPH trong phòng xét nghiệm.",
        ));
    };

    if cur_status == target {
        return Err(ApiError::conflict("Phiếu đã ở trạng thái này."));
    }

    let before_json = serde_json::json!({
        "ticket_code": ticket_code,
        "status": cur_status,
        "effectiveness_status": cur_eff,
        "closed_at": cur_closed_at,
        "integrity_hash": cur_hash.as_deref().map(str::trim),
    });

    let is_approver = can_manage_capa_approval(&ctx);
    let mut next_part_b = cur_part_b.clone();
    let mut next_eff = cur_eff.clone();
    let mut next_closed_at = cur_closed_at;
    let mut next_hash = cur_hash.clone();
    let audit_action: &str;
    let mut audit_reason: Option<String> = None;

    let is_reopen_transition =
        cur_status == "CLOSED" && matches!(target, "ANALYZING" | "IN_PROGRESS");
    if !is_reopen_transition
        && req
            .reopen_reason
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
    {
        return Err(ApiError::validation(
            "Chỉ được truyền lý do mở lại (`reopen_reason`) khi thực hiện mở lại phiếu đã đóng.",
        ));
    }

    match (cur_status.as_str(), target) {
        // 1) Mở phiếu -> Điều tra / Phân tích RCA
        ("NEW", "ANALYZING") => {
            if !is_approver {
                return Err(ApiError::forbidden());
            }
            audit_action = "CAPA_TRANSITION";
        }
        // 2) Phân tích RCA -> Thực hiện khắc phục
        ("ANALYZING", "IN_PROGRESS") => {
            if !is_approver {
                return Err(ApiError::forbidden());
            }
            if !has_valid_rca(&next_part_b) {
                return Err(ApiError::validation(
                    "Vui lòng hoàn thành Phân tích nguyên nhân gốc (5-Why hoặc Tóm tắt RCA) trước khi chuyển sang Đang thực hiện.",
                ));
            }
            audit_action = "CAPA_TRANSITION";
        }
        // 3) Đang thực hiện -> Chờ đánh giá hiệu quả (không bắt buộc tệp bằng chứng theo WEB_SPEC §3.7)
        ("IN_PROGRESS", "VERIFYING") => {
            let assigned_to_actor = parse_uuid_from_json(&part_a_json, "assignee_id")
                .is_some_and(|uid| uid == ctx.user_id);
            if !is_approver && !assigned_to_actor {
                return Err(ApiError::forbidden());
            }
            let actions_count: i64 = sqlx::query_scalar(
                "SELECT COUNT(*)::bigint FROM public.capa_actions WHERE tenant_id = $1 AND capa_id = $2",
            )
            .bind(tenant_id)
            .bind(id)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(|_| ApiError::database_unavailable())?;
            if actions_count == 0 {
                return Err(ApiError::validation(
                    "Cần tối thiểu 01 hành động khắc phục / phòng ngừa trước khi chuyển sang Chờ đánh giá hiệu quả.",
                ));
            }
            if next_eff.is_none() {
                next_eff = Some("PENDING".to_owned());
            }
            audit_action = "CAPA_TRANSITION";
        }
        // 4) Trả về bước thực hiện để bổ sung khắc phục
        ("VERIFYING", "IN_PROGRESS") => {
            if !is_approver {
                return Err(ApiError::forbidden());
            }
            audit_action = "CAPA_TRANSITION";
        }
        // 5) Đánh giá hiệu quả & Đóng phiếu bất biến (SHA-256 + khóa bằng chứng)
        ("VERIFYING", "CLOSED") => {
            if !is_approver {
                return Err(ApiError::forbidden());
            }
            if !has_valid_rca(&next_part_b) {
                return Err(ApiError::validation(
                    "Thiếu Phân tích nguyên nhân gốc (RCA) hợp lệ nên không thể đóng phiếu CAPA.",
                ));
            }
            let eff_raw = req
                .effectiveness_status
                .as_deref()
                .or(cur_eff.as_deref())
                .ok_or_else(|| {
                    ApiError::validation(
                        "Vui lòng chọn kết luận đánh giá hiệu quả (`EFFECTIVE` hoặc `INEFFECTIVE`) trước khi đóng phiếu.",
                    )
                })?;
            let eff =
                validate_enum_str(eff_raw, &["EFFECTIVE", "INEFFECTIVE"], "Đánh giá hiệu quả")?;
            let eff_note = validate_non_empty_text(
                req.effectiveness_note.as_deref().unwrap_or(""),
                "Nhận xét đánh giá hiệu quả",
                MAX_TEXT_LEN,
            )?;
            let recurrence_check = validate_optional_text(
                req.recurrence_check,
                "Đánh giá không lặp lại",
                MAX_TEXT_LEN,
            )?;

            // Tập hợp digest hành động & kiểm tính toàn vẹn trước khi đóng phiếu
            let action_digests: Vec<(Uuid, String, String, Option<DateTime<Utc>>)> =
                sqlx::query_as(
                    r#"
                    SELECT id, action_type, description, completed_at
                    FROM public.capa_actions
                    WHERE tenant_id = $1 AND capa_id = $2
                    ORDER BY created_at ASC, id ASC
                    "#,
                )
                .bind(tenant_id)
                .bind(id)
                .fetch_all(tx.tx_mut().as_mut())
                .await
                .map_err(|_| ApiError::database_unavailable())?;

            if action_digests.is_empty() {
                return Err(ApiError::validation(
                    "Phiếu CAPA cần có tối thiểu 01 hành động khắc phục / phòng ngừa trước khi đóng.",
                ));
            }
            if eff == "EFFECTIVE"
                && action_digests
                    .iter()
                    .any(|(_, _, _, completed_at)| completed_at.is_none())
            {
                return Err(ApiError::validation(
                    "Vẫn còn hành động CAPA chưa hoàn thành. Vui lòng hoàn tất tất cả hành động trước khi đóng phiếu với kết luận Đạt hiệu quả.",
                ));
            }

            let now = normalize_audit_timestamp(Utc::now());
            let mut pb = next_part_b.unwrap_or_else(|| serde_json::json!({}));
            if !pb.is_object() {
                pb = serde_json::json!({});
            }
            if let Some(obj) = pb.as_object_mut() {
                obj.insert(
                    "effectiveness_note".to_owned(),
                    serde_json::Value::String(eff_note),
                );
                if let Some(rec) = recurrence_check {
                    obj.insert(
                        "recurrence_check".to_owned(),
                        serde_json::Value::String(rec),
                    );
                }
                obj.insert(
                    "approved_by".to_owned(),
                    serde_json::Value::String(ctx.user_id.to_string()),
                );
                obj.insert(
                    "approved_at".to_owned(),
                    serde_json::Value::String(now.to_rfc3339_opts(SecondsFormat::Micros, true)),
                );
            }
            ensure_capa_zero_pii_json(&pb)?;

            let evidence_hashes: Vec<String> = sqlx::query_scalar(
                r#"
                SELECT TRIM(sha256::text)
                FROM public.evidence_files
                WHERE tenant_id = $1
                  AND owner_module IN ('MOD-011', 'MOD-012')
                  AND owner_id = $2
                  AND status = 'COMMITTED'
                ORDER BY uploaded_at ASC, id ASC
                "#,
            )
            .bind(tenant_id)
            .bind(id)
            .fetch_all(tx.tx_mut().as_mut())
            .await
            .map_err(|_| ApiError::database_unavailable())?;

            let digest = compute_capa_integrity_hash(&CapaHashInput {
                tenant_id,
                ticket_id: id,
                ticket_code: &ticket_code,
                source_type: &source_type,
                risk_level: &risk_level,
                part_a_json: &part_a_json,
                part_b_json: &Some(pb.clone()),
                effectiveness_status: eff,
                closed_at: now,
                action_digests: &action_digests,
                evidence_hashes: &evidence_hashes,
            });

            // Khóa bất biến các tệp bằng chứng đã COMMITTED của phiếu này
            sqlx::query(
                r#"
                UPDATE public.evidence_files
                SET is_locked = true
                WHERE tenant_id = $1
                  AND owner_module IN ('MOD-011', 'MOD-012')
                  AND owner_id = $2
                  AND status = 'COMMITTED'
                  AND is_locked = false
                "#,
            )
            .bind(tenant_id)
            .bind(id)
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(|e| {
                tracing::error!(error = %e, %tenant_id, %id, "transition_capa_incident: lỗi khóa evidence_files");
                ApiError::database_unavailable()
            })?;

            next_part_b = Some(pb);
            next_eff = Some(eff.to_owned());
            next_closed_at = Some(now);
            next_hash = Some(digest);
            audit_action = "CAPA_CLOSE";
        }
        // 6) Mở lại phiếu đã đóng (yêu cầu quyền duyệt + cờ REOPEN_LOCKED_PERIOD + lý do bắt buộc)
        ("CLOSED", "ANALYZING" | "IN_PROGRESS") => {
            if !is_approver || !ctx.has_flag(PermissionFlag::ReopenLockedPeriod) {
                return Err(ApiError::forbidden());
            }
            let reason = validate_non_empty_text(
                req.reopen_reason.as_deref().unwrap_or(""),
                "Lý do mở lại phiếu CAPA đã đóng",
                MAX_TEXT_LEN,
            )?;
            if reason.chars().count() < MIN_REOPEN_REASON_LEN {
                return Err(ApiError::validation(format!(
                    "Lý do mở lại phiếu đã đóng phải có ít nhất {MIN_REOPEN_REASON_LEN} ký tự."
                )));
            }

            let now = normalize_audit_timestamp(Utc::now());
            let mut pb = next_part_b.unwrap_or_else(|| serde_json::json!({}));
            if !pb.is_object() {
                pb = serde_json::json!({});
            }
            if let Some(obj) = pb.as_object_mut() {
                let mut hist = obj
                    .get("reopen_history")
                    .and_then(|v| v.as_array())
                    .cloned()
                    .unwrap_or_default();
                hist.push(serde_json::json!({
                    "reopened_at": now.to_rfc3339_opts(SecondsFormat::Micros, true),
                    "reopened_by": ctx.user_id,
                    "reopened_role": ctx.role.as_str(),
                    "target_status": target,
                    "reason": &reason,
                }));
                obj.insert("reopen_history".to_owned(), serde_json::Value::Array(hist));
            }
            audit_reason = Some(reason);
            next_part_b = Some(pb);
            next_eff = Some("PENDING".to_owned());
            next_closed_at = None;
            next_hash = None;
            audit_action = "CAPA_REOPEN";
        }
        // Các bước nhảy cóc không hợp lệ đều bị chặn 409 Conflict
        _ => {
            return Err(ApiError::conflict(format!(
                "Không thể chuyển trạng thái phiếu từ `{cur_status}` sang `{target}` (vi phạm quy trình vòng đời CAPA)."
            )));
        }
    }

    sqlx::query(
        r#"
        UPDATE public.capa_tickets
        SET status = $1,
            part_b_root_cause_json = $2,
            effectiveness_status = $3,
            closed_at = $4,
            integrity_hash = $5
        WHERE tenant_id = $6 AND id = $7
        "#,
    )
    .bind(target)
    .bind(&next_part_b)
    .bind(next_eff.as_deref())
    .bind(next_closed_at)
    .bind(next_hash.as_deref())
    .bind(tenant_id)
    .bind(id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %id, "transition_capa_incident: lỗi UPDATE trạng thái");
        ApiError::database_unavailable()
    })?;

    let detail = fetch_ticket_detail_in_tx(&mut tx, tenant_id, id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-011".to_owned(),
            action: audit_action.to_owned(),
            is_high_risk: matches!(audit_action, "CAPA_CLOSE" | "CAPA_REOPEN"),
            before_json: Some(before_json),
            after_json: Some(serde_json::json!({
                "ticket_id": id,
                "ticket_code": detail.incident.ticket_code,
                "status": detail.incident.status,
                "effectiveness_status": detail.incident.effectiveness_status,
                "effectiveness_note": detail
                    .incident
                    .part_b_root_cause_json
                    .as_ref()
                    .and_then(|v| v.get("effectiveness_note")),
                "recurrence_check": detail
                    .incident
                    .part_b_root_cause_json
                    .as_ref()
                    .and_then(|v| v.get("recurrence_check")),
                "closed_at": detail.incident.closed_at,
                "integrity_hash": detail.incident.integrity_hash,
            })),
            reason: audit_reason,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}

/// `POST /api/v1/capa/incidents/{id}/actions` — Thêm đầu việc khắc phục / phòng ngừa.
async fn create_capa_action(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<CreateCapaActionRequest>,
) -> Result<(StatusCode, ApiResponse<CapaActionDto>), ApiError> {
    require_write(&ctx)?;
    ensure_lab_read_access(&ctx)?;
    if !can_manage_capa_approval(&ctx) {
        return Err(ApiError::forbidden());
    }

    let action_type = validate_enum_str(&req.action_type, &ALLOWED_ACTION_TYPES, "Loại hành động")?;
    let description =
        validate_non_empty_text(&req.description, "Nội dung hành động", MAX_TEXT_LEN)?;
    let due_date = parse_optional_date(req.due_date, "Hạn hoàn thành hành động")?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    let ticket_row: Option<(String, String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT ticket_code, status, closed_at FROM public.capa_tickets WHERE tenant_id = $1 AND id = $2 FOR SHARE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let Some((ticket_code, ticket_status, closed_at)) = ticket_row else {
        return Err(ApiError::not_found(
            "Không tìm thấy phiếu Sự cố / SKPH trong phòng xét nghiệm.",
        ));
    };
    if closed_at.is_some() || ticket_status == "CLOSED" {
        return Err(ApiError::record_locked(
            "Phiếu Sự cố / SKPH đã đóng bất biến, không thể thêm hành động.",
        ));
    }

    verify_tenant_references(
        &mut tx,
        tenant_id,
        &TenantRefChecks {
            assignee_id: req.assignee_id,
            ..Default::default()
        },
    )
    .await?;

    let action_id = Uuid::new_v4();
    sqlx::query(
        r#"
        INSERT INTO public.capa_actions (
            id, tenant_id, capa_id, action_type, description, assignee_id, due_date
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7)
        "#,
    )
    .bind(action_id)
    .bind(tenant_id)
    .bind(id)
    .bind(action_type)
    .bind(&description)
    .bind(req.assignee_id)
    .bind(due_date)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|e| {
        tracing::error!(error = %e, %tenant_id, %id, "create_capa_action: lỗi INSERT capa_actions");
        ApiError::database_unavailable()
    })?;

    let row: PgRow = sqlx::query(
        r#"
        SELECT a.id, a.capa_id, a.action_type, a.description,
               a.assignee_id, u.full_name AS assignee_name,
               a.due_date, a.completed_at, a.created_at, a.updated_at
        FROM public.capa_actions a
        LEFT JOIN public.users u ON u.id = a.assignee_id AND u.tenant_id = a.tenant_id
        WHERE a.tenant_id = $1 AND a.id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(action_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let today = vietnam_today();
    let dto = CapaActionDto {
        id: row.get("id"),
        capa_id: row.get("capa_id"),
        action_type: row.get("action_type"),
        description: row.get("description"),
        assignee_id: row.get("assignee_id"),
        assignee_name: row.get("assignee_name"),
        due_date: row.get("due_date"),
        completed_at: row.get("completed_at"),
        is_overdue: due_date.is_some_and(|d| d < today),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    };

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-011".to_owned(),
            action: "CAPA_ACTION_CREATE".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({
                "action_id": action_id,
                "ticket_code": ticket_code,
                "capa_id": id,
                "action_type": dto.action_type,
                "description": dto.description,
                "assignee_id": dto.assignee_id,
                "due_date": dto.due_date,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(dto)))
}

/// `PATCH /api/v1/capa/incidents/{id}/actions/{action_id}` — Cập nhật hoặc xác nhận hoàn thành đầu việc.
/// `LAB_STAFF` được phép tick hoàn thành (`completed`) cho đầu việc được giao cho mình khi phiếu đang mở.
async fn update_capa_action(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path((id, action_id)): Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateCapaActionRequest>,
) -> Result<ApiResponse<CapaActionDto>, ApiError> {
    require_write(&ctx)?;
    ensure_lab_read_access(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    let ticket_closed: Option<(String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT status, closed_at FROM public.capa_tickets WHERE tenant_id = $1 AND id = $2 FOR SHARE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let Some((ticket_status, closed_at)) = ticket_closed else {
        return Err(ApiError::not_found(
            "Không tìm thấy phiếu Sự cố / SKPH trong phòng xét nghiệm.",
        ));
    };
    if closed_at.is_some() || ticket_status == "CLOSED" {
        return Err(ApiError::record_locked(
            "Phiếu Sự cố / SKPH đã đóng bất biến, không thể cập nhật hành động.",
        ));
    }

    let cur: Option<LockedActionRow> = sqlx::query_as(
        r#"
            SELECT action_type, description, assignee_id, due_date, completed_at
            FROM public.capa_actions
            WHERE tenant_id = $1 AND capa_id = $2 AND id = $3
            FOR UPDATE
            "#,
    )
    .bind(tenant_id)
    .bind(id)
    .bind(action_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let Some((cur_type, cur_desc, cur_assignee, cur_due, cur_completed)) = cur else {
        return Err(ApiError::not_found(
            "Không tìm thấy hành động CAPA tương ứng.",
        ));
    };

    let is_approver = can_manage_capa_approval(&ctx);
    if !is_approver {
        // KTV chỉ được đánh dấu hoàn thành / bỏ hoàn thành cho đầu việc được phân công cho chính mình
        // và không được sửa khi phiếu đã chuyển sang Chờ đánh giá (VERIFYING)
        if ticket_status == "VERIFYING"
            || cur_assignee != Some(ctx.user_id)
            || req.action_type.is_some()
            || req.description.is_some()
            || req.assignee_id.is_some()
            || req.due_date.is_some()
        {
            return Err(ApiError::forbidden());
        }
    }

    let before_json = serde_json::json!({
        "action_type": cur_type,
        "description": cur_desc,
        "assignee_id": cur_assignee,
        "due_date": cur_due,
        "completed_at": cur_completed,
    });

    let next_type = match req.action_type {
        Some(t) => validate_enum_str(&t, &ALLOWED_ACTION_TYPES, "Loại hành động")?.to_owned(),
        None => cur_type,
    };
    let next_desc = match req.description {
        Some(d) => validate_non_empty_text(&d, "Nội dung hành động", MAX_TEXT_LEN)?,
        None => cur_desc,
    };
    let mut check_assignee = None;
    let next_assignee = match req.assignee_id {
        Some(v) => {
            check_assignee = v;
            v
        }
        None => cur_assignee,
    };
    let next_due = match req.due_date {
        Some(opt) => parse_optional_date(opt, "Hạn hoàn thành hành động")?,
        None => cur_due,
    };
    let next_completed = match req.completed {
        Some(true) => cur_completed.or_else(|| Some(Utc::now())),
        Some(false) => None,
        None => cur_completed,
    };

    verify_tenant_references(
        &mut tx,
        tenant_id,
        &TenantRefChecks {
            assignee_id: check_assignee,
            ..Default::default()
        },
    )
    .await?;

    sqlx::query(
        r#"
        UPDATE public.capa_actions
        SET action_type = $1,
            description = $2,
            assignee_id = $3,
            due_date = $4,
            completed_at = $5
        WHERE tenant_id = $6 AND capa_id = $7 AND id = $8
        "#,
    )
    .bind(&next_type)
    .bind(&next_desc)
    .bind(next_assignee)
    .bind(next_due)
    .bind(next_completed)
    .bind(tenant_id)
    .bind(id)
    .bind(action_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let row: PgRow = sqlx::query(
        r#"
        SELECT a.id, a.capa_id, a.action_type, a.description,
               a.assignee_id, u.full_name AS assignee_name,
               a.due_date, a.completed_at, a.created_at, a.updated_at
        FROM public.capa_actions a
        LEFT JOIN public.users u ON u.id = a.assignee_id AND u.tenant_id = a.tenant_id
        WHERE a.tenant_id = $1 AND a.id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(action_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let today = vietnam_today();
    let dto = CapaActionDto {
        id: row.get("id"),
        capa_id: row.get("capa_id"),
        action_type: row.get("action_type"),
        description: row.get("description"),
        assignee_id: row.get("assignee_id"),
        assignee_name: row.get("assignee_name"),
        due_date: row.get("due_date"),
        completed_at: row.get("completed_at"),
        is_overdue: next_completed.is_none() && next_due.is_some_and(|d| d < today),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
    };

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-011".to_owned(),
            action: "CAPA_ACTION_UPDATE".to_owned(),
            is_high_risk: false,
            before_json: Some(before_json),
            after_json: Some(serde_json::json!({
                "action_id": action_id,
                "capa_id": id,
                "action_type": dto.action_type,
                "description": dto.description,
                "assignee_id": dto.assignee_id,
                "due_date": dto.due_date,
                "completed_at": dto.completed_at,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(dto))
}

/// `DELETE /api/v1/capa/incidents/{id}/actions/{action_id}` — Xóa đầu việc trên phiếu CAPA chưa đóng.
async fn delete_capa_action(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path((id, action_id)): Path<(Uuid, Uuid)>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    require_write(&ctx)?;
    ensure_lab_read_access(&ctx)?;
    if !can_manage_capa_approval(&ctx) {
        return Err(ApiError::forbidden());
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let tenant_id = tx.tenant_id();
    ensure_capa_enabled(&mut tx, &ctx).await?;

    let ticket_closed: Option<(String, Option<DateTime<Utc>>)> = sqlx::query_as(
        "SELECT status, closed_at FROM public.capa_tickets WHERE tenant_id = $1 AND id = $2 FOR SHARE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let Some((ticket_status, closed_at)) = ticket_closed else {
        return Err(ApiError::not_found(
            "Không tìm thấy phiếu Sự cố / SKPH trong phòng xét nghiệm.",
        ));
    };
    if closed_at.is_some() || ticket_status == "CLOSED" {
        return Err(ApiError::record_locked(
            "Phiếu Sự cố / SKPH đã đóng bất biến, không thể xóa hành động.",
        ));
    }
    if ticket_status == "VERIFYING" {
        return Err(ApiError::conflict(
            "Phiếu đang ở bước Chờ đánh giá hiệu quả. Vui lòng trả về Đang thực hiện nếu cần xóa hành động.",
        ));
    }

    let deleted: Option<LockedActionRow> = sqlx::query_as(
        r#"
        DELETE FROM public.capa_actions
        WHERE tenant_id = $1 AND capa_id = $2 AND id = $3
        RETURNING action_type, description, assignee_id, due_date, completed_at
        "#,
    )
    .bind(tenant_id)
    .bind(id)
    .bind(action_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let Some((action_type, description, assignee_id, due_date, completed_at)) = deleted else {
        return Err(ApiError::not_found(
            "Không tìm thấy hành động CAPA tương ứng.",
        ));
    };

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-011".to_owned(),
            action: "CAPA_ACTION_DELETE".to_owned(),
            is_high_risk: false,
            before_json: Some(serde_json::json!({
                "action_id": action_id,
                "capa_id": id,
                "action_type": action_type,
                "description": description,
                "assignee_id": assignee_id,
                "due_date": due_date,
                "completed_at": completed_at,
            })),
            after_json: None,
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({ "deleted": true, "id": action_id }),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vietnam_phone_pii_detection_works_and_avoids_false_positives() {
        assert!(contains_vietnam_phone_pii(
            "Goi BN 0912345678 de lay lai mau"
        ));
        assert!(contains_vietnam_phone_pii("SDT: 0912.345.678"));
        assert!(contains_vietnam_phone_pii("Lien he +84 987-654-321"));
        assert!(!contains_vietnam_phone_pii(
            "Ma lo QC-20260401 va SKPH-2026-001"
        ));
        assert!(!contains_vietnam_phone_pii("So serial 202600012345678"));
        assert!(!contains_vietnam_phone_pii(
            "Ket qua 0.0555 mmol/L, CV 1.25%"
        ));
    }
}
