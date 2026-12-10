//! Gói 2A — Tab 4: Lịch chạy IQC, Tình trạng tuân thủ lịch & Cơ chế Hard-Lock.
//!
//! Hỗ trợ:
//! - CRUD `iqc_schedules` (chỉ `LAB_ADMIN`/`QA`/`TRUONG_KHOA`/`SUPER_ADMIN`).
//! - Tổng hợp tuân thủ lịch (`PASS` / `WARNING` / `REJECT` / `OVERDUE` / `PENDING`).
//! - Khóa cứng tự động khi vi phạm `REJECT` (`maybe_auto_lock_on_reject`), khóa quá hạn
//!   (`evaluate-overdue`), khóa thủ công (`lock`), và gỡ khóa chuẩn (`PASS_RERUN` / `CAPA_LINKED`)
//!   hoặc gỡ khẩn cấp (`EMERGENCY`, bắt buộc cờ `EMERGENCY_UNLOCK_HARDLOCK`).
//! - Mọi sự kiện khóa/gỡ khóa ghi bất biến vào `iqc_hard_lock_events` và `Audit Hash Chain`.

use std::collections::HashMap;

use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Datelike, Duration, NaiveDate, NaiveTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, PermissionFlag, TenantContext};

use crate::auth::require_flag;
use crate::routes::mod011_capa::ensure_capa_zero_pii_json;
use crate::routes::mod014_equipment::vietnam_today;
use crate::state::AppState;

use super::analytics::ensure_entity_exists;
use super::evaluation::GradedPoint;
use super::reads::Chain;
use super::{
    Status, audit_with_risk, begin, begin_read, database_error, lock_operations, require_manage,
    validate_clean_text, validate_clinical_date, validate_single_line_text,
};

const MAX_GRACE_MINUTES: i32 = 1440;
const MAX_SHIFTS_PER_RULE: usize = 12;

fn default_frequency() -> String {
    "DAILY".to_owned()
}

fn default_shift_rule() -> Value {
    json!({})
}

fn default_grace() -> i32 {
    30
}

fn default_true() -> bool {
    true
}

fn validate_frequency(freq: &str) -> Result<&'static str, ApiError> {
    match freq.trim() {
        "PER_SHIFT" => Ok("PER_SHIFT"),
        "DAILY" => Ok("DAILY"),
        "WEEKLY" => Ok("WEEKLY"),
        "CUSTOM" => Ok("CUSTOM"),
        _ => Err(ApiError::validation(
            "Tần suất lịch IQC phải là PER_SHIFT, DAILY, WEEKLY hoặc CUSTOM.",
        )),
    }
}

fn validate_grace(grace: i32) -> Result<i32, ApiError> {
    if !(0..=MAX_GRACE_MINUTES).contains(&grace) {
        return Err(ApiError::validation(
            "Thời gian ân hạn (grace_minutes) phải từ 0 đến 1440 phút.",
        ));
    }
    Ok(grace)
}

fn parse_hhmm(raw: &str) -> Result<NaiveTime, ApiError> {
    NaiveTime::parse_from_str(raw.trim(), "%H:%M")
        .map_err(|_| ApiError::validation("Mốc giờ ca chạy trong shift_rule phải theo dạng HH:MM."))
}

fn validate_shift_rule(rule: &Value) -> Result<(), ApiError> {
    let Some(obj) = rule.as_object() else {
        return Err(ApiError::validation("shift_rule phải là đối tượng JSON."));
    };
    ensure_capa_zero_pii_json(rule)?;
    if let Some(shifts) = obj.get("shifts") {
        let Some(arr) = shifts.as_array() else {
            return Err(ApiError::validation(
                "shift_rule.shifts phải là mảng giờ HH:MM.",
            ));
        };
        if arr.len() > MAX_SHIFTS_PER_RULE {
            return Err(ApiError::validation("Tối đa 12 mốc ca chạy mỗi ngày."));
        }
        for item in arr {
            let Some(s) = item.as_str() else {
                return Err(ApiError::validation(
                    "Mỗi phần tử shift_rule.shifts phải là chuỗi HH:MM.",
                ));
            };
            parse_hhmm(s)?;
        }
    }
    if let Some(weekdays) = obj.get("weekdays") {
        let Some(arr) = weekdays.as_array() else {
            return Err(ApiError::validation(
                "shift_rule.weekdays phải là mảng số thứ từ 1 đến 7.",
            ));
        };
        if arr.len() > 7 {
            return Err(ApiError::validation("shift_rule.weekdays tối đa 7 ngày."));
        }
        for item in arr {
            let Some(day) = item.as_u64() else {
                return Err(ApiError::validation(
                    "shift_rule.weekdays phải chứa số nguyên 1..=7.",
                ));
            };
            if !(1..=7).contains(&day) {
                return Err(ApiError::validation(
                    "shift_rule.weekdays phải nằm trong 1..=7 (Thứ 2..Chủ nhật).",
                ));
            }
        }
    }
    Ok(())
}

fn extract_shift_times(rule: &Value) -> Vec<NaiveTime> {
    let mut times: Vec<NaiveTime> = rule
        .get("shifts")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(Value::as_str)
                .filter_map(|s| NaiveTime::parse_from_str(s.trim(), "%H:%M").ok())
                .collect()
        })
        .unwrap_or_default();
    if times.is_empty() {
        times.push(NaiveTime::from_hms_opt(8, 0, 0).expect("valid 08:00"));
    }
    times.sort_unstable();
    times.dedup();
    times
}

fn applies_on_weekday(rule: &Value, day: NaiveDate) -> bool {
    let Some(arr) = rule.get("weekdays").and_then(Value::as_array) else {
        return true;
    };
    if arr.is_empty() {
        return true;
    }
    let iso_day = u64::from(day.weekday().number_from_monday());
    arr.iter().any(|v| v.as_u64() == Some(iso_day))
}

#[derive(Serialize)]
pub(super) struct ScheduleItemDto {
    id: Uuid,
    equipment_id: Uuid,
    equipment_code: String,
    equipment_name: String,
    chain_id: Uuid,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    department: String,
    qc_lot_id: Uuid,
    lot_number: String,
    level_no: i16,
    frequency: String,
    shift_rule: Value,
    grace_minutes: i32,
    is_active: bool,
    hard_lock_enabled: bool,
    auto_lock_on_reject: bool,
    auto_lock_on_overdue: bool,
    hard_lock_active: bool,
    hard_locked_at: Option<DateTime<Utc>>,
    hard_lock_reason: Option<String>,
    hard_lock_trigger: Option<String>,
    hard_lock_run_id: Option<Uuid>,
    hard_locked_by: Option<Uuid>,
    hard_locked_by_name: Option<String>,
    last_unlocked_at: Option<DateTime<Utc>>,
    last_unlocked_by: Option<Uuid>,
    last_unlocked_by_name: Option<String>,
    last_unlock_mode: Option<String>,
    last_unlock_reason: Option<String>,
    last_unlock_run_id: Option<Uuid>,
    last_unlock_capa_id: Option<Uuid>,
    emergency_unlocked_by: Option<Uuid>,
    emergency_unlock_reason: Option<String>,
    emergency_unlocked_at: Option<DateTime<Utc>>,
    notes: Option<String>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

#[derive(Serialize)]
pub(super) struct HardLockEventDto {
    id: Uuid,
    schedule_id: Uuid,
    equipment_id: Uuid,
    equipment_name: String,
    chain_id: Uuid,
    test_code: String,
    level_no: i16,
    event_type: String,
    reason: String,
    trigger_run_id: Option<Uuid>,
    resolution_run_id: Option<Uuid>,
    capa_ticket_id: Option<Uuid>,
    actor_id: Uuid,
    actor_name: Option<String>,
    created_at: DateTime<Utc>,
}

fn map_schedule_row(r: &sqlx::postgres::PgRow) -> ScheduleItemDto {
    ScheduleItemDto {
        id: r.get("id"),
        equipment_id: r.get("equipment_id"),
        equipment_code: r.get("equipment_code"),
        equipment_name: r.get("equipment_name"),
        chain_id: r.get("chain_id"),
        test_id: r.get("test_id"),
        test_code: r.get("test_code"),
        test_name: r.get("test_name"),
        department: r.get("department"),
        qc_lot_id: r.get("qc_lot_id"),
        lot_number: r.get("lot_number"),
        level_no: r.get("level_no"),
        frequency: r.get("frequency"),
        shift_rule: r.get("shift_rule"),
        grace_minutes: r.get("grace_minutes"),
        is_active: r.get("is_active"),
        hard_lock_enabled: r.get("hard_lock_enabled"),
        auto_lock_on_reject: r.get("auto_lock_on_reject"),
        auto_lock_on_overdue: r.get("auto_lock_on_overdue"),
        hard_lock_active: r.get("hard_lock_active"),
        hard_locked_at: r.get("hard_locked_at"),
        hard_lock_reason: r.get("hard_lock_reason"),
        hard_lock_trigger: r.get("hard_lock_trigger"),
        hard_lock_run_id: r.get("hard_lock_run_id"),
        hard_locked_by: r.get("hard_locked_by"),
        hard_locked_by_name: r.get("hard_locked_by_name"),
        last_unlocked_at: r.get("last_unlocked_at"),
        last_unlocked_by: r.get("last_unlocked_by"),
        last_unlocked_by_name: r.get("last_unlocked_by_name"),
        last_unlock_mode: r.get("last_unlock_mode"),
        last_unlock_reason: r.get("last_unlock_reason"),
        last_unlock_run_id: r.get("last_unlock_run_id"),
        last_unlock_capa_id: r.get("last_unlock_capa_id"),
        emergency_unlocked_by: r.get("emergency_unlocked_by"),
        emergency_unlock_reason: r.get("emergency_unlock_reason"),
        emergency_unlocked_at: r.get("emergency_unlocked_at"),
        notes: r.get("notes"),
        created_at: r.get("created_at"),
        updated_at: r.get("updated_at"),
    }
}

async fn load_schedule_by_id(
    tx: &mut TenantTx<'_>,
    schedule_id: Uuid,
) -> Result<Option<ScheduleItemDto>, ApiError> {
    let row = sqlx::query(
        "SELECT s.id, s.equipment_id, e.code AS equipment_code, e.name AS equipment_name,
                s.chain_id, c.test_id, t.code AS test_code, t.name AS test_name, t.department,
                c.qc_lot_id, l.lot_number, c.level_no,
                s.frequency, s.shift_rule, s.grace_minutes, s.is_active,
                s.hard_lock_enabled, s.auto_lock_on_reject, s.auto_lock_on_overdue,
                s.hard_lock_active, s.hard_locked_at, s.hard_lock_reason, s.hard_lock_trigger,
                s.hard_lock_run_id, s.hard_locked_by, u_lk.full_name AS hard_locked_by_name,
                s.last_unlocked_at, s.last_unlocked_by, u_ul.full_name AS last_unlocked_by_name,
                s.last_unlock_mode, s.last_unlock_reason, s.last_unlock_run_id, s.last_unlock_capa_id,
                s.emergency_unlocked_by, s.emergency_unlock_reason, s.emergency_unlocked_at,
                s.notes, s.created_at, s.updated_at
         FROM public.iqc_schedules s
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
         JOIN public.equipment e ON (e.tenant_id, e.id) = (s.tenant_id, s.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         LEFT JOIN public.users u_lk ON u_lk.id = s.hard_locked_by
         LEFT JOIN public.users u_ul ON u_ul.id = s.last_unlocked_by
         WHERE s.tenant_id = $1 AND s.id = $2",
    )
    .bind(tx.tenant_id())
    .bind(schedule_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    Ok(row.as_ref().map(map_schedule_row))
}

async fn load_event_by_id(
    tx: &mut TenantTx<'_>,
    event_id: Uuid,
) -> Result<HardLockEventDto, ApiError> {
    let r = sqlx::query(
        "SELECT ev.id, ev.schedule_id, ev.equipment_id, e.name AS equipment_name,
                ev.chain_id, t.code AS test_code, c.level_no,
                ev.event_type, ev.reason, ev.trigger_run_id, ev.resolution_run_id,
                ev.capa_ticket_id, ev.actor_id, u.full_name AS actor_name, ev.created_at
         FROM public.iqc_hard_lock_events ev
         JOIN public.equipment e ON (e.tenant_id, e.id) = (ev.tenant_id, ev.equipment_id)
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (ev.tenant_id, ev.chain_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         LEFT JOIN public.users u ON u.id = ev.actor_id
         WHERE ev.tenant_id = $1 AND ev.id = $2",
    )
    .bind(tx.tenant_id())
    .bind(event_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    Ok(HardLockEventDto {
        id: r.get("id"),
        schedule_id: r.get("schedule_id"),
        equipment_id: r.get("equipment_id"),
        equipment_name: r.get("equipment_name"),
        chain_id: r.get("chain_id"),
        test_code: r.get("test_code"),
        level_no: r.get("level_no"),
        event_type: r.get("event_type"),
        reason: r.get("reason"),
        trigger_run_id: r.get("trigger_run_id"),
        resolution_run_id: r.get("resolution_run_id"),
        capa_ticket_id: r.get("capa_ticket_id"),
        actor_id: r.get("actor_id"),
        actor_name: r.get("actor_name"),
        created_at: r.get("created_at"),
    })
}

#[derive(Serialize)]
pub(super) struct HardLockPolicyDto {
    enabled: bool,
    reason: Option<String>,
    updated_by: Option<Uuid>,
    updated_by_name: Option<String>,
    updated_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateHardLockPolicyRequest {
    enabled: bool,
    reason: Option<String>,
}

async fn is_tenant_hard_lock_enabled(tx: &mut TenantTx<'_>) -> Result<bool, ApiError> {
    let enabled: Option<bool> = sqlx::query_scalar(
        "SELECT enabled FROM public.iqc_hard_lock_policies WHERE tenant_id = $1",
    )
    .bind(tx.tenant_id())
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    Ok(enabled.unwrap_or(true))
}

async fn load_hard_lock_policy(tx: &mut TenantTx<'_>) -> Result<HardLockPolicyDto, ApiError> {
    let row = sqlx::query(
        "SELECT p.enabled, p.reason, p.updated_by, u.full_name AS updated_by_name, p.updated_at
         FROM public.iqc_hard_lock_policies p
         LEFT JOIN public.users u ON u.id = p.updated_by
         WHERE p.tenant_id = $1",
    )
    .bind(tx.tenant_id())
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    Ok(match row {
        Some(r) => HardLockPolicyDto {
            enabled: r.get("enabled"),
            reason: r.get("reason"),
            updated_by: r.get("updated_by"),
            updated_by_name: r.get("updated_by_name"),
            updated_at: Some(r.get("updated_at")),
        },
        None => HardLockPolicyDto {
            enabled: true,
            reason: None,
            updated_by: None,
            updated_by_name: None,
            updated_at: None,
        },
    })
}

pub(super) async fn get_hard_lock_policy(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<HardLockPolicyDto>, ApiError> {
    let mut tx = begin_read(&state, &ctx).await?;
    let policy = load_hard_lock_policy(&mut tx).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(policy))
}

pub(super) async fn update_hard_lock_policy(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<UpdateHardLockPolicyRequest>,
) -> Result<ApiResponse<HardLockPolicyDto>, ApiError> {
    require_manage(&ctx)?;
    let reason = match req.reason.as_deref() {
        Some(raw) if !raw.trim().is_empty() => Some(validate_clean_text(
            raw,
            "Lý do thay đổi chế độ Khóa cứng",
            1,
            1000,
        )?),
        _ => None,
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let before = load_hard_lock_policy(&mut tx).await?;

    if before.enabled == req.enabled && before.reason == reason {
        tx.commit().await?;
        return Ok(ApiResponse::ok(before));
    }

    let now = Utc::now();
    sqlx::query(
        "INSERT INTO public.iqc_hard_lock_policies (
           tenant_id, enabled, reason, updated_by, created_at, updated_at
         ) VALUES ($1, $2, $3, $4, $5, $5)
         ON CONFLICT (tenant_id) DO UPDATE
         SET enabled = EXCLUDED.enabled,
             reason = EXCLUDED.reason,
             updated_by = EXCLUDED.updated_by,
             updated_at = EXCLUDED.updated_at",
    )
    .bind(tx.tenant_id())
    .bind(req.enabled)
    .bind(reason.as_deref())
    .bind(ctx.user_id)
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let after = load_hard_lock_policy(&mut tx).await?;
    let audit_reason = reason.clone().or_else(|| {
        Some(if req.enabled {
            "Bật chế độ Khóa cứng (Hard-Lock) toàn phòng xét nghiệm.".to_owned()
        } else {
            "Tắt chế độ Khóa cứng (Hard-Lock) toàn phòng xét nghiệm.".to_owned()
        })
    });

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_HARD_LOCK_POLICY_UPDATE",
        true,
        audit_reason,
        Some(json!({
            "enabled": before.enabled,
            "reason": before.reason,
            "updated_by": before.updated_by,
            "updated_at": before.updated_at,
        })),
        json!({
            "enabled": after.enabled,
            "reason": after.reason,
            "updated_by": after.updated_by,
            "updated_at": after.updated_at,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(after))
}

// =============================================================================
// Hook tự động Hard-Lock khi `iqc::persist_run` ghi nhận điểm REJECT
// =============================================================================

pub(super) async fn maybe_auto_lock_on_reject(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    chain: &Chain,
    point: &GradedPoint,
) -> Result<(), ApiError> {
    if point.status() != Status::Reject {
        return Ok(());
    }
    if !is_tenant_hard_lock_enabled(tx).await? {
        return Ok(());
    }
    let tenant_id = tx.tenant_id();
    let actor_id = tx.user_id();

    let schedule: Option<(Uuid, bool, bool, bool, bool)> = sqlx::query_as(
        "SELECT id, is_active, hard_lock_enabled, auto_lock_on_reject, hard_lock_active
         FROM public.iqc_schedules
         WHERE tenant_id = $1 AND chain_id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(chain.id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let Some((schedule_id, is_active, hard_lock_enabled, auto_lock_on_reject, hard_lock_active)) =
        schedule
    else {
        return Ok(());
    };

    if !is_active || !hard_lock_enabled || !auto_lock_on_reject || hard_lock_active {
        return Ok(());
    }

    let mut rules: Vec<&str> = point.violations.iter().map(|v| v.rule_code).collect();
    rules.sort_unstable();
    rules.dedup();
    let reason = if rules.is_empty() {
        "Tự động Hard-Lock do kết quả nội kiểm đạt mức REJECT.".to_owned()
    } else {
        format!(
            "Tự động Hard-Lock do vi phạm mức REJECT ({}).",
            rules.join(", ")
        )
    };
    let now = Utc::now();

    let updated = sqlx::query(
        "UPDATE public.iqc_schedules
         SET hard_lock_active = true, hard_locked_at = $3, hard_lock_reason = $4,
             hard_lock_trigger = 'REJECT', hard_lock_run_id = $5,
             hard_locked_by = $6, updated_at = $3
         WHERE tenant_id = $1 AND id = $2 AND NOT hard_lock_active",
    )
    .bind(tenant_id)
    .bind(schedule_id)
    .bind(now)
    .bind(&reason)
    .bind(point.id)
    .bind(actor_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .rows_affected();

    if updated == 0 {
        return Ok(());
    }

    let event_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO public.iqc_hard_lock_events (
           id, tenant_id, schedule_id, equipment_id, chain_id,
           event_type, reason, trigger_run_id, actor_id, created_at
         ) VALUES ($1, $2, $3, $4, $5, 'LOCKED_AUTO_REJECT', $6, $7, $8, $9)",
    )
    .bind(event_id)
    .bind(tenant_id)
    .bind(schedule_id)
    .bind(chain.equipment_id)
    .bind(chain.id)
    .bind(&reason)
    .bind(point.id)
    .bind(actor_id)
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    audit_with_risk(
        tx,
        headers,
        "IQC_HARD_LOCK_AUTO_REJECT",
        true,
        Some(reason.clone()),
        Some(json!({ "schedule_id": schedule_id, "hard_lock_active": false })),
        json!({
            "schedule_id": schedule_id,
            "event_id": event_id,
            "equipment_id": chain.equipment_id,
            "chain_id": chain.id,
            "trigger_run_id": point.id,
            "reason": reason,
        }),
    )
    .await?;

    Ok(())
}

// =============================================================================
// 1) GET /api/v1/iqc/schedules
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ListSchedulesQuery {
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    chain_id: Option<Uuid>,
    department: Option<String>,
    is_active: Option<bool>,
    hard_lock_active: Option<bool>,
}

#[derive(Serialize)]
pub(super) struct ListSchedulesResponse {
    items: Vec<ScheduleItemDto>,
}

pub(super) async fn list_schedules(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<ListSchedulesQuery>,
) -> Result<ApiResponse<ListSchedulesResponse>, ApiError> {
    let department = match req.department.as_deref() {
        Some(raw) => Some(validate_single_line_text(raw, "Khoa/phòng", 1, 64)?),
        None => None,
    };

    let mut tx = begin_read(&state, &ctx).await?;
    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    if let Some(id) = req.test_id {
        ensure_entity_exists(&mut tx, "test_catalogs", id, "Không tìm thấy xét nghiệm.").await?;
    }
    if let Some(id) = req.chain_id {
        ensure_entity_exists(&mut tx, "iqc_chains", id, "Không tìm thấy chuỗi IQC.").await?;
    }

    let rows = sqlx::query(
        "SELECT s.id, s.equipment_id, e.code AS equipment_code, e.name AS equipment_name,
                s.chain_id, c.test_id, t.code AS test_code, t.name AS test_name, t.department,
                c.qc_lot_id, l.lot_number, c.level_no,
                s.frequency, s.shift_rule, s.grace_minutes, s.is_active,
                s.hard_lock_enabled, s.auto_lock_on_reject, s.auto_lock_on_overdue,
                s.hard_lock_active, s.hard_locked_at, s.hard_lock_reason, s.hard_lock_trigger,
                s.hard_lock_run_id, s.hard_locked_by, u_lk.full_name AS hard_locked_by_name,
                s.last_unlocked_at, s.last_unlocked_by, u_ul.full_name AS last_unlocked_by_name,
                s.last_unlock_mode, s.last_unlock_reason, s.last_unlock_run_id, s.last_unlock_capa_id,
                s.emergency_unlocked_by, s.emergency_unlock_reason, s.emergency_unlocked_at,
                s.notes, s.created_at, s.updated_at
         FROM public.iqc_schedules s
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
         JOIN public.equipment e ON (e.tenant_id, e.id) = (s.tenant_id, s.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         LEFT JOIN public.users u_lk ON u_lk.id = s.hard_locked_by
         LEFT JOIN public.users u_ul ON u_ul.id = s.last_unlocked_by
         WHERE s.tenant_id = $1
           AND NOT c.is_deleted
           AND ($2::uuid IS NULL OR s.equipment_id = $2)
           AND ($3::uuid IS NULL OR c.test_id = $3)
           AND ($4::uuid IS NULL OR s.chain_id = $4)
           AND ($5::text IS NULL OR t.department = $5 OR l.department = $5)
           AND ($6::bool IS NULL OR s.is_active = $6)
           AND ($7::bool IS NULL OR s.hard_lock_active = $7)
         ORDER BY s.hard_lock_active DESC, e.name ASC, t.code ASC, c.level_no ASC",
    )
    .bind(tx.tenant_id())
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(req.chain_id)
    .bind(department.as_deref())
    .bind(req.is_active)
    .bind(req.hard_lock_active)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    tx.commit().await?;

    let items = rows.iter().map(map_schedule_row).collect();
    Ok(ApiResponse::ok(ListSchedulesResponse { items }))
}

// =============================================================================
// 2) POST /api/v1/iqc/schedules
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CreateScheduleRequest {
    chain_id: Uuid,
    #[serde(default = "default_frequency")]
    frequency: String,
    #[serde(default = "default_shift_rule")]
    shift_rule: Value,
    #[serde(default = "default_grace")]
    grace_minutes: i32,
    #[serde(default)]
    hard_lock_enabled: bool,
    #[serde(default = "default_true")]
    auto_lock_on_reject: bool,
    #[serde(default)]
    auto_lock_on_overdue: bool,
    #[serde(default = "default_true")]
    is_active: bool,
    notes: Option<String>,
}

pub(super) async fn create_schedule(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<CreateScheduleRequest>,
) -> Result<(StatusCode, ApiResponse<ScheduleItemDto>), ApiError> {
    require_manage(&ctx)?;
    let frequency = validate_frequency(&req.frequency)?;
    let grace_minutes = validate_grace(req.grace_minutes)?;
    validate_shift_rule(&req.shift_rule)?;
    let notes = match req.notes.as_deref() {
        Some(raw) if !raw.trim().is_empty() => {
            Some(validate_clean_text(raw, "Ghi chú lịch", 1, 1000)?)
        }
        _ => None,
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    let equipment_id: Uuid = sqlx::query_scalar(
        "SELECT equipment_id FROM public.iqc_chains
         WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted",
    )
    .bind(tenant_id)
    .bind(req.chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC."))?;

    let existing: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM public.iqc_schedules WHERE tenant_id = $1 AND chain_id = $2)",
    )
    .bind(tenant_id)
    .bind(req.chain_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if existing {
        return Err(ApiError::conflict("Chuỗi IQC này đã có lịch chạy."));
    }

    let id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO public.iqc_schedules (
           id, tenant_id, equipment_id, chain_id, frequency, shift_rule,
           grace_minutes, hard_lock_enabled, auto_lock_on_reject,
           auto_lock_on_overdue, is_active, notes
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
    )
    .bind(id)
    .bind(tenant_id)
    .bind(equipment_id)
    .bind(req.chain_id)
    .bind(frequency)
    .bind(&req.shift_rule)
    .bind(grace_minutes)
    .bind(req.hard_lock_enabled)
    .bind(req.auto_lock_on_reject)
    .bind(req.auto_lock_on_overdue)
    .bind(req.is_active)
    .bind(notes.as_deref())
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let item = load_schedule_by_id(&mut tx, id)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_SCHEDULE_CREATE",
        false,
        None,
        None,
        json!({
            "schedule_id": id,
            "chain_id": req.chain_id,
            "equipment_id": equipment_id,
            "frequency": frequency,
            "grace_minutes": grace_minutes,
            "hard_lock_enabled": req.hard_lock_enabled,
            "auto_lock_on_reject": req.auto_lock_on_reject,
            "auto_lock_on_overdue": req.auto_lock_on_overdue,
            "is_active": req.is_active,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok((StatusCode::CREATED, ApiResponse::ok(item)))
}

// =============================================================================
// 3) PATCH /api/v1/iqc/schedules/{id}
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UpdateScheduleRequest {
    frequency: Option<String>,
    shift_rule: Option<Value>,
    grace_minutes: Option<i32>,
    hard_lock_enabled: Option<bool>,
    auto_lock_on_reject: Option<bool>,
    auto_lock_on_overdue: Option<bool>,
    is_active: Option<bool>,
    notes: Option<String>,
}

pub(super) async fn update_schedule(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<UpdateScheduleRequest>,
) -> Result<ApiResponse<ScheduleItemDto>, ApiError> {
    require_manage(&ctx)?;
    let freq = match req.frequency.as_deref() {
        Some(f) => Some(validate_frequency(f)?),
        None => None,
    };
    let grace = match req.grace_minutes {
        Some(g) => Some(validate_grace(g)?),
        None => None,
    };
    if let Some(ref sr) = req.shift_rule {
        validate_shift_rule(sr)?;
    }
    let notes_update = match req.notes.as_deref() {
        Some(raw) if raw.trim().is_empty() => Some(None),
        Some(raw) => Some(Some(validate_clean_text(raw, "Ghi chú lịch", 1, 1000)?)),
        None => None,
    };

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    type ScheduleUpdateRow = (
        String,
        Value,
        i32,
        bool,
        bool,
        bool,
        bool,
        bool,
        Option<String>,
    );
    let current: Option<ScheduleUpdateRow> = sqlx::query_as(
        "SELECT s.frequency, s.shift_rule, s.grace_minutes, s.hard_lock_enabled,
                s.auto_lock_on_reject, s.auto_lock_on_overdue, s.is_active,
                s.hard_lock_active, s.notes
         FROM public.iqc_schedules s
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
         WHERE s.tenant_id = $1 AND s.id = $2 AND NOT c.is_deleted FOR UPDATE OF s",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let (
        cur_freq,
        cur_shift,
        cur_grace,
        cur_hl_enabled,
        cur_auto_rej,
        cur_auto_ovd,
        cur_active,
        cur_hl_active,
        cur_notes,
    ) = current.ok_or_else(|| ApiError::not_found("Không tìm thấy lịch chạy IQC."))?;

    let next_active = req.is_active.unwrap_or(cur_active);
    let next_hl_enabled = req.hard_lock_enabled.unwrap_or(cur_hl_enabled);
    if cur_hl_active && (!next_active || !next_hl_enabled) {
        return Err(ApiError::conflict(
            "Không thể tắt lịch hoặc tắt chế độ Hard-Lock khi chuỗi đang bị khóa cứng.",
        ));
    }

    let next_freq = freq.map(str::to_owned).unwrap_or_else(|| cur_freq.clone());
    let next_shift = req.shift_rule.unwrap_or_else(|| cur_shift.clone());
    let next_grace = grace.unwrap_or(cur_grace);
    let next_auto_rej = req.auto_lock_on_reject.unwrap_or(cur_auto_rej);
    let next_auto_ovd = req.auto_lock_on_overdue.unwrap_or(cur_auto_ovd);
    let next_notes = match notes_update {
        Some(v) => v,
        None => cur_notes.clone(),
    };

    sqlx::query(
        "UPDATE public.iqc_schedules
         SET frequency = $3, shift_rule = $4, grace_minutes = $5,
             hard_lock_enabled = $6, auto_lock_on_reject = $7,
             auto_lock_on_overdue = $8, is_active = $9, notes = $10,
             updated_at = now()
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant_id)
    .bind(id)
    .bind(&next_freq)
    .bind(&next_shift)
    .bind(next_grace)
    .bind(next_hl_enabled)
    .bind(next_auto_rej)
    .bind(next_auto_ovd)
    .bind(next_active)
    .bind(next_notes.as_deref())
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let item = load_schedule_by_id(&mut tx, id)
        .await?
        .ok_or_else(ApiError::internal)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_SCHEDULE_UPDATE",
        false,
        None,
        Some(json!({
            "frequency": cur_freq,
            "shift_rule": cur_shift,
            "grace_minutes": cur_grace,
            "hard_lock_enabled": cur_hl_enabled,
            "auto_lock_on_reject": cur_auto_rej,
            "auto_lock_on_overdue": cur_auto_ovd,
            "is_active": cur_active,
            "notes": cur_notes,
        })),
        json!({
            "schedule_id": id,
            "frequency": next_freq,
            "shift_rule": next_shift,
            "grace_minutes": next_grace,
            "hard_lock_enabled": next_hl_enabled,
            "auto_lock_on_reject": next_auto_rej,
            "auto_lock_on_overdue": next_auto_ovd,
            "is_active": next_active,
            "notes": next_notes,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(item))
}

// =============================================================================
// 4) DELETE /api/v1/iqc/schedules/{id}
// =============================================================================

#[derive(Serialize)]
pub(super) struct DeleteScheduleResponse {
    deleted_id: Uuid,
}

pub(super) async fn delete_schedule(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<ApiResponse<DeleteScheduleResponse>, ApiError> {
    require_manage(&ctx)?;
    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    let row: Option<(Uuid, Uuid, bool)> = sqlx::query_as(
        "SELECT equipment_id, chain_id, hard_lock_active
         FROM public.iqc_schedules
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let (equipment_id, chain_id, hard_lock_active) =
        row.ok_or_else(|| ApiError::not_found("Không tìm thấy lịch chạy IQC."))?;

    if hard_lock_active {
        return Err(ApiError::conflict(
            "Không thể xóa lịch IQC đang ở trạng thái Hard-Lock.",
        ));
    }

    let has_events: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM public.iqc_hard_lock_events WHERE tenant_id = $1 AND schedule_id = $2)",
    )
    .bind(tenant_id)
    .bind(id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if has_events {
        return Err(ApiError::conflict(
            "Không thể xóa lịch IQC đã phát sinh lịch sử Hard-Lock. Hãy chuyển sang ngừng kích hoạt.",
        ));
    }

    sqlx::query("DELETE FROM public.iqc_schedules WHERE tenant_id = $1 AND id = $2")
        .bind(tenant_id)
        .bind(id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_SCHEDULE_DELETE",
        false,
        None,
        Some(json!({ "schedule_id": id, "equipment_id": equipment_id, "chain_id": chain_id })),
        json!({ "deleted_id": id }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(DeleteScheduleResponse { deleted_id: id }))
}

// =============================================================================
// 5) GET /api/v1/iqc/schedules/compliance
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ComplianceQuery {
    on: Option<NaiveDate>,
    department: Option<String>,
    equipment_id: Option<Uuid>,
}

#[derive(Serialize)]
pub(super) struct ComplianceItemDto {
    schedule_id: Uuid,
    equipment_id: Uuid,
    equipment_code: String,
    equipment_name: String,
    chain_id: Uuid,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    department: String,
    lot_number: String,
    level_no: i16,
    frequency: String,
    grace_minutes: i32,
    hard_lock_enabled: bool,
    hard_lock_active: bool,
    required_runs: usize,
    due_runs_by_now: usize,
    completed_runs: usize,
    compliance_status: &'static str,
    latest_run_id: Option<Uuid>,
    latest_run_status: Option<String>,
    latest_measured_at: Option<DateTime<Utc>>,
    next_due_time: Option<String>,
}

#[derive(Serialize)]
pub(super) struct ComplianceSummary {
    total: usize,
    pass: usize,
    warning: usize,
    reject: usize,
    overdue: usize,
    pending: usize,
    hard_locked: usize,
}

#[derive(Serialize)]
pub(super) struct ComplianceResponse {
    on: NaiveDate,
    evaluated_at: DateTime<Utc>,
    summary: ComplianceSummary,
    items: Vec<ComplianceItemDto>,
}

struct ScheduleEvalRow {
    schedule_id: Uuid,
    equipment_id: Uuid,
    equipment_code: String,
    equipment_name: String,
    chain_id: Uuid,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    department: String,
    lot_number: String,
    level_no: i16,
    frequency: String,
    shift_rule: Value,
    grace_minutes: i32,
    hard_lock_enabled: bool,
    auto_lock_on_overdue: bool,
    hard_lock_active: bool,
    created_date_vn: NaiveDate,
}

fn evaluate_schedule_compliance(
    s: &ScheduleEvalRow,
    runs: &[(Uuid, String, DateTime<Utc>)],
    on: NaiveDate,
    now_utc: DateTime<Utc>,
) -> (usize, usize, &'static str, Option<String>) {
    let (required_runs, due_runs_by_now, next_due) = if s.frequency == "WEEKLY" {
        let week_end = on + Duration::days(6 - i64::from(on.weekday().num_days_from_monday()));
        let base_time = extract_shift_times(&s.shift_rule)
            .into_iter()
            .last()
            .unwrap_or_else(|| NaiveTime::from_hms_opt(17, 0, 0).expect("valid 17:00"));
        let deadline_vn =
            week_end.and_time(base_time) + Duration::minutes(i64::from(s.grace_minutes));
        let deadline_utc = deadline_vn.and_utc() - Duration::hours(7);
        let due = usize::from(now_utc >= deadline_utc);
        (
            1,
            due,
            Some(format!("{week_end} {}", base_time.format("%H:%M"))),
        )
    } else if !applies_on_weekday(&s.shift_rule, on) {
        (0, 0, None)
    } else {
        let shifts = extract_shift_times(&s.shift_rule);
        let req = shifts.len();
        let grace = Duration::minutes(i64::from(s.grace_minutes));
        let mut due_count = 0usize;
        let mut next_str = None;
        for t in &shifts {
            let deadline_vn = on.and_time(*t) + grace;
            let deadline_utc = deadline_vn.and_utc() - Duration::hours(7);
            if now_utc >= deadline_utc {
                due_count += 1;
            } else if next_str.is_none() {
                next_str = Some(t.format("%H:%M").to_string());
            }
        }
        (req, due_count, next_str)
    };

    let completed = runs.len();
    let latest_status = runs.first().map(|r| r.1.as_str());

    let compliance_status = if latest_status == Some("REJECT") {
        "REJECT"
    } else if completed < due_runs_by_now {
        "OVERDUE"
    } else if latest_status == Some("WARNING") {
        "WARNING"
    } else if (completed > 0 && latest_status == Some("PASS")) || required_runs == 0 {
        "PASS"
    } else {
        "PENDING"
    };

    (required_runs, due_runs_by_now, compliance_status, next_due)
}

async fn load_active_schedules_and_runs(
    tx: &mut TenantTx<'_>,
    on: NaiveDate,
    department: Option<&str>,
    equipment_id: Option<Uuid>,
    schedule_id: Option<Uuid>,
) -> Result<
    (
        Vec<ScheduleEvalRow>,
        HashMap<Uuid, Vec<(Uuid, String, DateTime<Utc>)>>,
    ),
    ApiError,
> {
    let tenant_id = tx.tenant_id();
    let rows = sqlx::query(
        "SELECT s.id AS schedule_id, s.equipment_id, e.code AS equipment_code, e.name AS equipment_name,
                s.chain_id, c.test_id, t.code AS test_code, t.name AS test_name, t.department,
                l.lot_number, c.level_no, s.frequency, s.shift_rule, s.grace_minutes,
                s.hard_lock_enabled, s.auto_lock_on_overdue, s.hard_lock_active,
                (s.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date AS created_date_vn
         FROM public.iqc_schedules s
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
         JOIN public.equipment e ON (e.tenant_id, e.id) = (s.tenant_id, s.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE s.tenant_id = $1
           AND s.is_active
           AND NOT c.is_deleted
           AND ($2::text IS NULL OR t.department = $2 OR l.department = $2)
           AND ($3::uuid IS NULL OR s.equipment_id = $3)
           AND ($4::uuid IS NULL OR s.id = $4)
         ORDER BY e.name ASC, t.code ASC, c.level_no ASC",
    )
    .bind(tenant_id)
    .bind(department)
    .bind(equipment_id)
    .bind(schedule_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let schedules: Vec<ScheduleEvalRow> = rows
        .into_iter()
        .map(|r| ScheduleEvalRow {
            schedule_id: r.get("schedule_id"),
            equipment_id: r.get("equipment_id"),
            equipment_code: r.get("equipment_code"),
            equipment_name: r.get("equipment_name"),
            chain_id: r.get("chain_id"),
            test_id: r.get("test_id"),
            test_code: r.get("test_code"),
            test_name: r.get("test_name"),
            department: r.get("department"),
            lot_number: r.get("lot_number"),
            level_no: r.get("level_no"),
            frequency: r.get("frequency"),
            shift_rule: r.get("shift_rule"),
            grace_minutes: r.get("grace_minutes"),
            hard_lock_enabled: r.get("hard_lock_enabled"),
            auto_lock_on_overdue: r.get("auto_lock_on_overdue"),
            hard_lock_active: r.get("hard_lock_active"),
            created_date_vn: r.get("created_date_vn"),
        })
        .collect();

    if schedules.is_empty() {
        return Ok((schedules, HashMap::new()));
    }

    let chain_ids: Vec<Uuid> = schedules.iter().map(|s| s.chain_id).collect();
    let week_start = on - Duration::days(i64::from(on.weekday().num_days_from_monday()));
    let week_end_excl = week_start + Duration::days(7);
    let day_start_utc = on.and_hms_opt(0, 0, 0).expect("midnight").and_utc() - Duration::hours(7);
    let day_end_utc = (on + Duration::days(1))
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_utc()
        - Duration::hours(7);
    let week_start_utc =
        week_start.and_hms_opt(0, 0, 0).expect("midnight").and_utc() - Duration::hours(7);
    let week_end_utc = week_end_excl
        .and_hms_opt(0, 0, 0)
        .expect("midnight")
        .and_utc()
        - Duration::hours(7);

    let run_rows: Vec<(Uuid, Uuid, String, DateTime<Utc>)> = sqlx::query_as(
        "SELECT id, chain_id, status, measured_at
         FROM public.iqc_runs
         WHERE tenant_id = $1 AND chain_id = ANY($2)
           AND NOT is_excluded
           AND status <> 'PENDING'
           AND measured_at >= $3 AND measured_at < $4
         ORDER BY measured_at DESC, created_at DESC, id DESC",
    )
    .bind(tenant_id)
    .bind(&chain_ids)
    .bind(week_start_utc)
    .bind(week_end_utc)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let freq_by_chain: HashMap<Uuid, &str> = schedules
        .iter()
        .map(|s| (s.chain_id, s.frequency.as_str()))
        .collect();
    let mut runs_by_chain: HashMap<Uuid, Vec<(Uuid, String, DateTime<Utc>)>> = HashMap::new();
    for (run_id, cid, status, measured_at) in run_rows {
        let is_weekly = freq_by_chain.get(&cid).copied() == Some("WEEKLY");
        if is_weekly || (measured_at >= day_start_utc && measured_at < day_end_utc) {
            runs_by_chain
                .entry(cid)
                .or_default()
                .push((run_id, status, measured_at));
        }
    }

    Ok((schedules, runs_by_chain))
}

pub(super) async fn compliance(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<ComplianceQuery>,
) -> Result<ApiResponse<ComplianceResponse>, ApiError> {
    let on = req.on.unwrap_or_else(vietnam_today);
    validate_clinical_date(on)?;
    if on > vietnam_today() {
        return Err(ApiError::validation(
            "Không thể đánh giá quá hạn Hard-Lock cho ngày ở tương lai.",
        ));
    }
    let department = match req.department.as_deref() {
        Some(raw) => Some(validate_single_line_text(raw, "Khoa/phòng", 1, 64)?),
        None => None,
    };

    let mut tx = begin_read(&state, &ctx).await?;
    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    let (schedules, runs_by_chain) =
        load_active_schedules_and_runs(&mut tx, on, department.as_deref(), req.equipment_id, None)
            .await?;
    tx.commit().await?;

    let now = Utc::now();
    let mut summary = ComplianceSummary {
        total: schedules.len(),
        pass: 0,
        warning: 0,
        reject: 0,
        overdue: 0,
        pending: 0,
        hard_locked: 0,
    };
    let mut items = Vec::with_capacity(schedules.len());

    for s in &schedules {
        let runs = runs_by_chain
            .get(&s.chain_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let (required_runs, due_runs_by_now, compliance_status, next_due_time) =
            evaluate_schedule_compliance(s, runs, on, now);
        match compliance_status {
            "PASS" => summary.pass += 1,
            "WARNING" => summary.warning += 1,
            "REJECT" => summary.reject += 1,
            "OVERDUE" => summary.overdue += 1,
            _ => summary.pending += 1,
        }
        if s.hard_lock_active {
            summary.hard_locked += 1;
        }
        let latest = runs.first();
        items.push(ComplianceItemDto {
            schedule_id: s.schedule_id,
            equipment_id: s.equipment_id,
            equipment_code: s.equipment_code.clone(),
            equipment_name: s.equipment_name.clone(),
            chain_id: s.chain_id,
            test_id: s.test_id,
            test_code: s.test_code.clone(),
            test_name: s.test_name.clone(),
            department: s.department.clone(),
            lot_number: s.lot_number.clone(),
            level_no: s.level_no,
            frequency: s.frequency.clone(),
            grace_minutes: s.grace_minutes,
            hard_lock_enabled: s.hard_lock_enabled,
            hard_lock_active: s.hard_lock_active,
            required_runs,
            due_runs_by_now,
            completed_runs: runs.len(),
            compliance_status,
            latest_run_id: latest.map(|r| r.0),
            latest_run_status: latest.map(|r| r.1.clone()),
            latest_measured_at: latest.map(|r| r.2),
            next_due_time,
        });
    }

    Ok(ApiResponse::ok(ComplianceResponse {
        on,
        evaluated_at: now,
        summary,
        items,
    }))
}

// =============================================================================
// 6) GET /api/v1/iqc/hard-locks
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ListHardLocksQuery {
    equipment_id: Option<Uuid>,
    chain_id: Option<Uuid>,
    only_active: Option<bool>,
    include_events: Option<bool>,
    events_limit: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct HardLocksResponse {
    active_count: usize,
    locks: Vec<ScheduleItemDto>,
    recent_events: Vec<HardLockEventDto>,
}

pub(super) async fn list_hard_locks(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<ListHardLocksQuery>,
) -> Result<ApiResponse<HardLocksResponse>, ApiError> {
    let only_active = req.only_active.unwrap_or(false);
    let include_events = req.include_events.unwrap_or(true);
    let events_limit = req.events_limit.unwrap_or(50);
    if !(1..=200).contains(&events_limit) {
        return Err(ApiError::validation(
            "Giới hạn sự kiện Hard-Lock từ 1 đến 200.",
        ));
    }

    let mut tx = begin_read(&state, &ctx).await?;
    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    if let Some(id) = req.chain_id {
        ensure_entity_exists(&mut tx, "iqc_chains", id, "Không tìm thấy chuỗi IQC.").await?;
    }

    let rows = sqlx::query(
        "SELECT s.id, s.equipment_id, e.code AS equipment_code, e.name AS equipment_name,
                s.chain_id, c.test_id, t.code AS test_code, t.name AS test_name, t.department,
                c.qc_lot_id, l.lot_number, c.level_no,
                s.frequency, s.shift_rule, s.grace_minutes, s.is_active,
                s.hard_lock_enabled, s.auto_lock_on_reject, s.auto_lock_on_overdue,
                s.hard_lock_active, s.hard_locked_at, s.hard_lock_reason, s.hard_lock_trigger,
                s.hard_lock_run_id, s.hard_locked_by, u_lk.full_name AS hard_locked_by_name,
                s.last_unlocked_at, s.last_unlocked_by, u_ul.full_name AS last_unlocked_by_name,
                s.last_unlock_mode, s.last_unlock_reason, s.last_unlock_run_id, s.last_unlock_capa_id,
                s.emergency_unlocked_by, s.emergency_unlock_reason, s.emergency_unlocked_at,
                s.notes, s.created_at, s.updated_at
         FROM public.iqc_schedules s
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
         JOIN public.equipment e ON (e.tenant_id, e.id) = (s.tenant_id, s.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         LEFT JOIN public.users u_lk ON u_lk.id = s.hard_locked_by
         LEFT JOIN public.users u_ul ON u_ul.id = s.last_unlocked_by
         WHERE s.tenant_id = $1
           AND NOT c.is_deleted
           AND ($2::uuid IS NULL OR s.equipment_id = $2)
           AND ($3::uuid IS NULL OR s.chain_id = $3)
           AND (NOT $4::bool OR s.hard_lock_active)
           AND (s.hard_lock_enabled OR s.hard_lock_active)
         ORDER BY s.hard_lock_active DESC, s.hard_locked_at DESC NULLS LAST, e.name ASC",
    )
    .bind(tx.tenant_id())
    .bind(req.equipment_id)
    .bind(req.chain_id)
    .bind(only_active)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let locks: Vec<ScheduleItemDto> = rows.iter().map(map_schedule_row).collect();
    let active_count = locks.iter().filter(|l| l.hard_lock_active).count();

    let recent_events = if include_events {
        let ev_rows = sqlx::query(
            "SELECT ev.id, ev.schedule_id, ev.equipment_id, e.name AS equipment_name,
                    ev.chain_id, t.code AS test_code, c.level_no,
                    ev.event_type, ev.reason, ev.trigger_run_id, ev.resolution_run_id,
                    ev.capa_ticket_id, ev.actor_id, u.full_name AS actor_name, ev.created_at
             FROM public.iqc_hard_lock_events ev
             JOIN public.equipment e ON (e.tenant_id, e.id) = (ev.tenant_id, ev.equipment_id)
             JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (ev.tenant_id, ev.chain_id)
             JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
             LEFT JOIN public.users u ON u.id = ev.actor_id
             WHERE ev.tenant_id = $1
               AND ($2::uuid IS NULL OR ev.equipment_id = $2)
               AND ($3::uuid IS NULL OR ev.chain_id = $3)
             ORDER BY ev.created_at DESC, ev.id DESC
             LIMIT $4",
        )
        .bind(tx.tenant_id())
        .bind(req.equipment_id)
        .bind(req.chain_id)
        .bind(events_limit)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        ev_rows
            .into_iter()
            .map(|r| HardLockEventDto {
                id: r.get("id"),
                schedule_id: r.get("schedule_id"),
                equipment_id: r.get("equipment_id"),
                equipment_name: r.get("equipment_name"),
                chain_id: r.get("chain_id"),
                test_code: r.get("test_code"),
                level_no: r.get("level_no"),
                event_type: r.get("event_type"),
                reason: r.get("reason"),
                trigger_run_id: r.get("trigger_run_id"),
                resolution_run_id: r.get("resolution_run_id"),
                capa_ticket_id: r.get("capa_ticket_id"),
                actor_id: r.get("actor_id"),
                actor_name: r.get("actor_name"),
                created_at: r.get("created_at"),
            })
            .collect()
    } else {
        Vec::new()
    };
    tx.commit().await?;

    Ok(ApiResponse::ok(HardLocksResponse {
        active_count,
        locks,
        recent_events,
    }))
}

// =============================================================================
// 7) POST /api/v1/iqc/hard-locks/lock
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct ManualHardLockRequest {
    schedule_id: Option<Uuid>,
    chain_id: Option<Uuid>,
    reason: String,
    trigger_run_id: Option<Uuid>,
}

#[derive(Serialize)]
pub(super) struct HardLockActionResponse {
    schedule: ScheduleItemDto,
    event: HardLockEventDto,
}

pub(super) async fn manual_lock(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<ManualHardLockRequest>,
) -> Result<ApiResponse<HardLockActionResponse>, ApiError> {
    require_manage(&ctx)?;
    if req.schedule_id.is_some() == req.chain_id.is_some() {
        return Err(ApiError::validation(
            "Cần truyền đúng một trong hai trường schedule_id hoặc chain_id.",
        ));
    }
    let reason = validate_clean_text(&req.reason, "Lý do khóa Hard-Lock", 5, 1000)?;

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    if !is_tenant_hard_lock_enabled(&mut tx).await? {
        return Err(ApiError::conflict(
            "Chế độ Khóa cứng (Hard-Lock) toàn phòng xét nghiệm đang tắt. Vui lòng bật lại trước khi khóa thủ công.",
        ));
    }
    let tenant_id = tx.tenant_id();

    let row: Option<(Uuid, Uuid, Uuid, bool, bool)> = if let Some(sid) = req.schedule_id {
        sqlx::query_as(
            "SELECT s.id, s.equipment_id, s.chain_id, s.is_active, s.hard_lock_active
             FROM public.iqc_schedules s
             JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
             WHERE s.tenant_id = $1 AND s.id = $2 AND NOT c.is_deleted FOR UPDATE OF s",
        )
        .bind(tenant_id)
        .bind(sid)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
    } else {
        sqlx::query_as(
            "SELECT s.id, s.equipment_id, s.chain_id, s.is_active, s.hard_lock_active
             FROM public.iqc_schedules s
             JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
             WHERE s.tenant_id = $1 AND s.chain_id = $2 AND NOT c.is_deleted FOR UPDATE OF s",
        )
        .bind(tenant_id)
        .bind(req.chain_id.expect("checked xor"))
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
    };

    let (schedule_id, equipment_id, chain_id, is_active, hard_lock_active) =
        row.ok_or_else(|| ApiError::not_found("Không tìm thấy lịch chạy IQC để bật Hard-Lock."))?;

    if !is_active {
        return Err(ApiError::conflict(
            "Lịch IQC đang ngừng kích hoạt, vui lòng bật lại trước khi khóa Hard-Lock.",
        ));
    }
    if hard_lock_active {
        return Err(ApiError::conflict(
            "Lịch IQC này đang ở trạng thái Hard-Lock.",
        ));
    }

    if let Some(run_id) = req.trigger_run_id {
        let run_chain: Option<Uuid> = sqlx::query_scalar(
            "SELECT chain_id FROM public.iqc_runs WHERE tenant_id = $1 AND id = $2",
        )
        .bind(tenant_id)
        .bind(run_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        match run_chain {
            None => {
                return Err(ApiError::not_found(
                    "Không tìm thấy lượt chạy IQC tham chiếu.",
                ));
            }
            Some(cid) if cid != chain_id => {
                return Err(ApiError::validation(
                    "Lượt chạy tham chiếu không thuộc chuỗi IQC của lịch này.",
                ));
            }
            Some(_) => {}
        }
    }

    let now = Utc::now();
    let affected = sqlx::query(
        "UPDATE public.iqc_schedules
         SET hard_lock_enabled = true, hard_lock_active = true,
             hard_locked_at = $3, hard_lock_reason = $4,
             hard_lock_trigger = 'MANUAL', hard_lock_run_id = $5,
             hard_locked_by = $6, updated_at = $3
         WHERE tenant_id = $1 AND id = $2 AND NOT hard_lock_active",
    )
    .bind(tenant_id)
    .bind(schedule_id)
    .bind(now)
    .bind(&reason)
    .bind(req.trigger_run_id)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .rows_affected();
    if affected != 1 {
        return Err(ApiError::conflict(
            "Lịch IQC vừa được khóa bởi thao tác khác.",
        ));
    }

    let event_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO public.iqc_hard_lock_events (
           id, tenant_id, schedule_id, equipment_id, chain_id,
           event_type, reason, trigger_run_id, actor_id, created_at
         ) VALUES ($1,$2,$3,$4,$5,'LOCKED_MANUAL',$6,$7,$8,$9)",
    )
    .bind(event_id)
    .bind(tenant_id)
    .bind(schedule_id)
    .bind(equipment_id)
    .bind(chain_id)
    .bind(&reason)
    .bind(req.trigger_run_id)
    .bind(ctx.user_id)
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let schedule = load_schedule_by_id(&mut tx, schedule_id)
        .await?
        .ok_or_else(ApiError::internal)?;
    let event = load_event_by_id(&mut tx, event_id).await?;

    audit_with_risk(
        &mut tx,
        &headers,
        "IQC_HARD_LOCK_MANUAL",
        true,
        Some(reason.clone()),
        Some(json!({ "schedule_id": schedule_id, "hard_lock_active": false })),
        json!({
            "schedule_id": schedule_id,
            "event_id": event_id,
            "equipment_id": equipment_id,
            "chain_id": chain_id,
            "reason": reason,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(HardLockActionResponse { schedule, event }))
}

// =============================================================================
// 8) POST /api/v1/iqc/hard-locks/evaluate-overdue
// =============================================================================

#[derive(Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct EvaluateOverdueRequest {
    on: Option<NaiveDate>,
    equipment_id: Option<Uuid>,
    schedule_id: Option<Uuid>,
}

#[derive(Serialize)]
pub(super) struct EvaluateOverdueResponse {
    on: NaiveDate,
    evaluated_at: DateTime<Utc>,
    locked_count: usize,
    locked_schedule_ids: Vec<Uuid>,
    events: Vec<HardLockEventDto>,
}

pub(super) async fn evaluate_overdue(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    payload: Option<axum::Json<EvaluateOverdueRequest>>,
) -> Result<ApiResponse<EvaluateOverdueResponse>, ApiError> {
    require_manage(&ctx)?;
    let req = payload.map(|p| p.0).unwrap_or_default();
    let on = req.on.unwrap_or_else(vietnam_today);
    validate_clinical_date(on)?;
    if on > vietnam_today() {
        return Err(ApiError::validation(
            "Không thể đánh giá quá hạn Hard-Lock cho ngày ở tương lai.",
        ));
    }

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    if let Some(sid) = req.schedule_id {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM public.iqc_schedules WHERE tenant_id = $1 AND id = $2)",
        )
        .bind(tenant_id)
        .bind(sid)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        if !exists {
            return Err(ApiError::not_found("Không tìm thấy lịch chạy IQC."));
        }
    }

    if !is_tenant_hard_lock_enabled(&mut tx).await? {
        tx.commit().await?;
        return Ok(ApiResponse::ok(EvaluateOverdueResponse {
            on,
            evaluated_at: Utc::now(),
            locked_count: 0,
            locked_schedule_ids: Vec::new(),
            events: Vec::new(),
        }));
    }

    let (schedules, runs_by_chain) =
        load_active_schedules_and_runs(&mut tx, on, None, req.equipment_id, req.schedule_id)
            .await?;

    let now = Utc::now();
    let mut locked_schedule_ids = Vec::new();
    let mut events = Vec::new();

    for s in &schedules {
        if !s.hard_lock_enabled
            || !s.auto_lock_on_overdue
            || s.hard_lock_active
            || s.created_date_vn > on
        {
            continue;
        }
        let runs = runs_by_chain
            .get(&s.chain_id)
            .map(Vec::as_slice)
            .unwrap_or(&[]);
        let (_, due, status, _) = evaluate_schedule_compliance(s, runs, on, now);
        if status != "OVERDUE" {
            continue;
        }
        let reason = format!(
            "Tự động Hard-Lock do quá hạn lịch chạy IQC ngày {on} (đạt {}/{due} lượt).",
            runs.len()
        );
        let affected = sqlx::query(
            "UPDATE public.iqc_schedules
             SET hard_lock_active = true, hard_locked_at = $3, hard_lock_reason = $4,
                 hard_lock_trigger = 'OVERDUE', hard_lock_run_id = NULL,
                 hard_locked_by = $5, updated_at = $3
             WHERE tenant_id = $1 AND id = $2 AND NOT hard_lock_active",
        )
        .bind(tenant_id)
        .bind(s.schedule_id)
        .bind(now)
        .bind(&reason)
        .bind(ctx.user_id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
        .rows_affected();
        if affected != 1 {
            continue;
        }
        let event_id = Uuid::new_v4();
        sqlx::query(
            "INSERT INTO public.iqc_hard_lock_events (
               id, tenant_id, schedule_id, equipment_id, chain_id,
               event_type, reason, actor_id, created_at
             ) VALUES ($1,$2,$3,$4,$5,'LOCKED_AUTO_OVERDUE',$6,$7,$8)",
        )
        .bind(event_id)
        .bind(tenant_id)
        .bind(s.schedule_id)
        .bind(s.equipment_id)
        .bind(s.chain_id)
        .bind(&reason)
        .bind(ctx.user_id)
        .bind(now)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;

        let ev = load_event_by_id(&mut tx, event_id).await?;
        audit_with_risk(
            &mut tx,
            &headers,
            "IQC_HARD_LOCK_OVERDUE",
            true,
            Some(reason.clone()),
            Some(json!({ "schedule_id": s.schedule_id, "hard_lock_active": false })),
            json!({
                "schedule_id": s.schedule_id,
                "event_id": event_id,
                "equipment_id": s.equipment_id,
                "chain_id": s.chain_id,
                "on": on,
                "reason": reason,
            }),
        )
        .await?;
        locked_schedule_ids.push(s.schedule_id);
        events.push(ev);
    }

    tx.commit().await?;
    Ok(ApiResponse::ok(EvaluateOverdueResponse {
        on,
        evaluated_at: now,
        locked_count: locked_schedule_ids.len(),
        locked_schedule_ids,
        events,
    }))
}

// =============================================================================
// 9) POST /api/v1/iqc/hard-lock/unlock
// =============================================================================

#[derive(Clone, Copy, Debug, Default, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum UnlockMode {
    #[default]
    Standard,
    Emergency,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct UnlockHardLockRequest {
    schedule_id: Uuid,
    #[serde(default)]
    mode: UnlockMode,
    reason: String,
    resolution_run_id: Option<Uuid>,
    capa_ticket_id: Option<Uuid>,
}

pub(super) async fn unlock_hard_lock(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    axum::Json(req): axum::Json<UnlockHardLockRequest>,
) -> Result<ApiResponse<HardLockActionResponse>, ApiError> {
    require_manage(&ctx)?;
    if req.mode == UnlockMode::Emergency {
        require_flag(&ctx, PermissionFlag::EmergencyUnlockHardlock)?;
    }
    let reason = validate_clean_text(&req.reason, "Lý do gỡ Hard-Lock", 5, 1000)?;

    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant_id = tx.tenant_id();

    type UnlockTargetRow = (
        Uuid,
        Uuid,
        bool,
        Option<DateTime<Utc>>,
        Option<String>,
        Option<Uuid>,
    );
    let row: Option<UnlockTargetRow> = sqlx::query_as(
        "SELECT equipment_id, chain_id, hard_lock_active, hard_locked_at,
                hard_lock_trigger, hard_lock_run_id
         FROM public.iqc_schedules
         WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant_id)
    .bind(req.schedule_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let (
        equipment_id,
        chain_id,
        hard_lock_active,
        hard_locked_at,
        hard_lock_trigger,
        trigger_run_id,
    ) = row.ok_or_else(|| ApiError::not_found("Không tìm thấy lịch chạy IQC."))?;

    if !hard_lock_active {
        return Err(ApiError::conflict(
            "Chuỗi/lịch IQC hiện không ở trạng thái Hard-Lock.",
        ));
    }
    let locked_since = hard_locked_at.unwrap_or_else(Utc::now);

    let (unlock_mode_code, event_type, resolved_run_id, resolved_capa_id): (
        &'static str,
        &'static str,
        Option<Uuid>,
        Option<Uuid>,
    ) = if req.mode == UnlockMode::Emergency {
        ("EMERGENCY", "UNLOCKED_EMERGENCY", None, None)
    } else {
        let trigger_measured_at: Option<DateTime<Utc>> = if let Some(tr_id) = trigger_run_id {
            sqlx::query_scalar(
                "SELECT measured_at FROM public.iqc_runs WHERE tenant_id = $1 AND id = $2",
            )
            .bind(tenant_id)
            .bind(tr_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?
        } else {
            None
        };

        // Kiểm tra điều kiện khắc phục chuẩn: có lượt chạy lại PASS sau thời điểm khóa HOẶC có phiếu SKPH hợp lệ.
        let mut verified_pass_run: Option<Uuid> = None;
        if let Some(run_id) = req.resolution_run_id {
            type PassRunRow = (Uuid, String, bool, DateTime<Utc>, DateTime<Utc>);
            let run_row: Option<PassRunRow> = sqlx::query_as(
                "SELECT chain_id, status, is_excluded, measured_at, created_at
                 FROM public.iqc_runs WHERE tenant_id = $1 AND id = $2",
            )
            .bind(tenant_id)
            .bind(run_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
            let Some((r_chain, r_status, r_excl, r_at, r_created)) = run_row else {
                return Err(ApiError::not_found("Không tìm thấy lượt chạy lại IQC."));
            };
            let is_after_lock = r_at > locked_since
                || trigger_measured_at.is_some_and(|tm| r_at > tm && r_created > locked_since);
            if r_chain != chain_id || r_status != "PASS" || r_excl || !is_after_lock {
                return Err(ApiError::conflict(
                    "Lượt chạy lại IQC không hợp lệ: phải thuộc đúng chuỗi, đạt PASS, không bị loại trừ và chạy lại sau sự cố Hard-Lock.",
                ));
            }
            verified_pass_run = Some(run_id);
        }

        let mut verified_capa_id: Option<Uuid> = None;
        if let Some(capa_id) = req.capa_ticket_id {
            type CapaUnlockRow = (String, String, Value, DateTime<Utc>);
            let capa_row: Option<CapaUnlockRow> = sqlx::query_as(
                "SELECT source_type, status, part_a_json, created_at
                 FROM public.capa_tickets
                 WHERE tenant_id = $1 AND id = $2",
            )
            .bind(tenant_id)
            .bind(capa_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
            let Some((c_source, c_status, c_part_a, c_created)) = capa_row else {
                return Err(ApiError::not_found("Không tìm thấy phiếu SKPH (/capa)."));
            };
            if c_source != "IQC" {
                return Err(ApiError::conflict(
                    "Phiếu SKPH dùng để gỡ Hard-Lock phải có nguồn IQC.",
                ));
            }
            let linked_to_trigger = if let Some(tr_id) = trigger_run_id {
                sqlx::query_scalar::<_, bool>(
                    "SELECT EXISTS(
                       SELECT 1 FROM public.iqc_violations
                       WHERE tenant_id = $1 AND run_id = $2 AND capa_ticket_id = $3
                     )",
                )
                .bind(tenant_id)
                .bind(tr_id)
                .bind(capa_id)
                .fetch_one(tx.tx_mut().as_mut())
                .await
                .map_err(database_error)?
            } else {
                false
            };
            let already_consumed: bool = sqlx::query_scalar(
                "SELECT EXISTS(
                   SELECT 1 FROM public.iqc_hard_lock_events
                   WHERE tenant_id = $1 AND schedule_id = $2
                     AND capa_ticket_id = $3
                     AND event_type IN ('UNLOCKED_CAPA', 'UNLOCKED_PASS_RERUN')
                 )",
            )
            .bind(tenant_id)
            .bind(req.schedule_id)
            .bind(capa_id)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
            let eq_matches = c_part_a
                .get("equipment_id")
                .and_then(Value::as_str)
                .is_some_and(|v| v == equipment_id.to_string());
            let valid_for_lock = if linked_to_trigger {
                !already_consumed
            } else {
                eq_matches && c_created >= locked_since && c_status != "CLOSED" && !already_consumed
            };
            if !valid_for_lock {
                return Err(ApiError::conflict(
                    "Phiếu SKPH không hợp lệ cho lần Hard-Lock này: phải gắn vi phạm gốc hoặc là phiếu SKPH IQC mới tạo sau thời điểm khóa cho đúng thiết bị và chưa từng dùng để gỡ khóa.",
                ));
            }
            verified_capa_id = Some(capa_id);
        }

        // Nếu không truyền rõ run/capa, tự động phát hiện lượt PASS sau khóa hoặc SKPH gắn từ vi phạm gốc (chỉ khi trigger là REJECT).
        if verified_pass_run.is_none() {
            verified_pass_run = sqlx::query_scalar(
                "SELECT id FROM public.iqc_runs
                 WHERE tenant_id = $1 AND chain_id = $2
                   AND status = 'PASS' AND NOT is_excluded
                   AND (
                     measured_at > $3
                     OR ($4::timestamptz IS NOT NULL AND measured_at > $4 AND created_at > $3)
                   )
                 ORDER BY measured_at DESC, id DESC LIMIT 1",
            )
            .bind(tenant_id)
            .bind(chain_id)
            .bind(locked_since)
            .bind(trigger_measured_at)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
        }

        if verified_capa_id.is_none()
            && hard_lock_trigger.as_deref() == Some("REJECT")
            && let Some(tr_id) = trigger_run_id
        {
            verified_capa_id = sqlx::query_scalar(
                "SELECT v.capa_ticket_id FROM public.iqc_violations v
                 WHERE v.tenant_id = $1 AND v.run_id = $2 AND v.capa_ticket_id IS NOT NULL
                   AND NOT EXISTS (
                     SELECT 1 FROM public.iqc_hard_lock_events e
                     WHERE e.tenant_id = v.tenant_id
                       AND e.schedule_id = $3
                       AND e.capa_ticket_id = v.capa_ticket_id
                       AND e.event_type IN ('UNLOCKED_CAPA', 'UNLOCKED_PASS_RERUN')
                   )
                 LIMIT 1",
            )
            .bind(tenant_id)
            .bind(tr_id)
            .bind(req.schedule_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
        }

        if let Some(pass_id) = verified_pass_run {
            (
                "PASS_RERUN",
                "UNLOCKED_PASS_RERUN",
                Some(pass_id),
                verified_capa_id,
            )
        } else if let Some(capa_id) = verified_capa_id {
            ("CAPA_LINKED", "UNLOCKED_CAPA", None, Some(capa_id))
        } else {
            return Err(ApiError::conflict(
                "Không thể gỡ Hard-Lock chuẩn: cần có lượt chạy lại IQC đạt PASS sau thời điểm khóa hoặc liên kết phiếu SKPH (/capa).",
            ));
        }
    };

    let now = Utc::now();
    let is_emergency = req.mode == UnlockMode::Emergency;
    let affected = sqlx::query(
        "UPDATE public.iqc_schedules
         SET hard_lock_active = false,
             last_unlocked_at = $3,
             last_unlocked_by = $4,
             last_unlock_mode = $5,
             last_unlock_reason = $6,
             last_unlock_run_id = $7,
             last_unlock_capa_id = $8,
             emergency_unlocked_by = CASE WHEN $9 THEN $4 ELSE emergency_unlocked_by END,
             emergency_unlock_reason = CASE WHEN $9 THEN $6 ELSE emergency_unlock_reason END,
             emergency_unlocked_at = CASE WHEN $9 THEN $3 ELSE emergency_unlocked_at END,
             updated_at = $3
         WHERE tenant_id = $1 AND id = $2 AND hard_lock_active = true",
    )
    .bind(tenant_id)
    .bind(req.schedule_id)
    .bind(now)
    .bind(ctx.user_id)
    .bind(unlock_mode_code)
    .bind(&reason)
    .bind(resolved_run_id)
    .bind(resolved_capa_id)
    .bind(is_emergency)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .rows_affected();

    if affected != 1 {
        return Err(ApiError::conflict(
            "Hard-Lock vừa được gỡ bởi một giao dịch khác.",
        ));
    }

    let event_id = Uuid::new_v4();
    sqlx::query(
        "INSERT INTO public.iqc_hard_lock_events (
           id, tenant_id, schedule_id, equipment_id, chain_id,
           event_type, reason, trigger_run_id, resolution_run_id,
           capa_ticket_id, actor_id, created_at
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)",
    )
    .bind(event_id)
    .bind(tenant_id)
    .bind(req.schedule_id)
    .bind(equipment_id)
    .bind(chain_id)
    .bind(event_type)
    .bind(&reason)
    .bind(trigger_run_id)
    .bind(resolved_run_id)
    .bind(resolved_capa_id)
    .bind(ctx.user_id)
    .bind(now)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let schedule = load_schedule_by_id(&mut tx, req.schedule_id)
        .await?
        .ok_or_else(ApiError::internal)?;
    let event = load_event_by_id(&mut tx, event_id).await?;

    audit_with_risk(
        &mut tx,
        &headers,
        if is_emergency {
            "IQC_HARD_LOCK_EMERGENCY_UNLOCK"
        } else {
            "IQC_HARD_LOCK_UNLOCK"
        },
        true,
        Some(reason.clone()),
        Some(json!({
            "schedule_id": req.schedule_id,
            "hard_lock_active": true,
            "hard_locked_at": hard_locked_at,
        })),
        json!({
            "schedule_id": req.schedule_id,
            "event_id": event_id,
            "mode": unlock_mode_code,
            "resolution_run_id": resolved_run_id,
            "capa_ticket_id": resolved_capa_id,
            "reason": reason,
        }),
    )
    .await?;
    tx.commit().await?;

    Ok(ApiResponse::ok(HardLockActionResponse { schedule, event }))
}
