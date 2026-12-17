//! Công cụ đọc dữ liệu sống IQC Hard-Lock & cảnh báo Westgard (`get_hard_locks_and_iqc_alerts`).

use chrono::Utc;
use serde_json::json;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;

pub use super::tools_ops_inventory::{
    InventoryLotAlertInput, build_inventory_lot_json, execute_get_inventory_alerts,
};

use super::dto::Citation;
use super::quota::db_unavailable;
use super::tools::ToolExecution;

const MAX_TOOL_ROWS: i64 = 20;
const MAX_DEPT_CHARS: usize = 64;

/// Tool 2: Máy đang Hard-Lock & cảnh báo vi phạm Westgard/IQC hôm nay.
pub async fn execute_get_hard_locks_and_iqc_alerts(
    tx: &mut TenantTx<'_>,
    department: Option<&str>,
) -> Result<ToolExecution, ApiError> {
    let tenant_id = tx.tenant_id();
    let dept_owned: Option<String> = department
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.chars().take(MAX_DEPT_CHARS).collect());
    let dept = dept_owned.as_deref();

    let lock_rows = sqlx::query(
        r#"
        SELECT e.code AS equipment_code, e.name AS equipment_name, e.department,
               t.code AS test_code, t.name AS test_name, c.level_no,
               s.hard_locked_at, s.hard_lock_reason, s.hard_lock_trigger
        FROM public.iqc_schedules s
        JOIN public.equipment e ON e.tenant_id = s.tenant_id AND e.id = s.equipment_id
        JOIN public.iqc_chains c ON c.tenant_id = s.tenant_id AND c.id = s.chain_id
        JOIN public.test_catalogs t ON t.tenant_id = c.tenant_id AND t.id = c.test_id
        WHERE s.tenant_id = $1
          AND s.hard_lock_active = true
          AND s.is_active = true
          AND NOT c.is_deleted
          AND NOT e.is_deleted
          AND ($2::text IS NULL OR upper(e.department) = upper($2) OR upper(t.department) = upper($2))
        ORDER BY s.hard_locked_at DESC NULLS LAST
        LIMIT $3
        "#,
    )
    .bind(tenant_id)
    .bind(dept)
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_hard_locks", e))?;

    let mut hard_locks = Vec::with_capacity(lock_rows.len());
    for row in lock_rows {
        let locked_at: Option<chrono::DateTime<Utc>> = row
            .try_get("hard_locked_at")
            .map_err(|_| ApiError::internal())?;
        hard_locks.push(json!({
            "equipment_code": row.try_get::<String, _>("equipment_code").map_err(|_| ApiError::internal())?,
            "equipment_name": row.try_get::<String, _>("equipment_name").map_err(|_| ApiError::internal())?,
            "department": row.try_get::<String, _>("department").map_err(|_| ApiError::internal())?,
            "test_code": row.try_get::<String, _>("test_code").map_err(|_| ApiError::internal())?,
            "test_name": row.try_get::<String, _>("test_name").map_err(|_| ApiError::internal())?,
            "level_no": row.try_get::<i16, _>("level_no").map_err(|_| ApiError::internal())?,
            "trigger": row.try_get::<Option<String>, _>("hard_lock_trigger").map_err(|_| ApiError::internal())?,
            "reason": row.try_get::<Option<String>, _>("hard_lock_reason").map_err(|_| ApiError::internal())?,
            "hard_locked_at": locked_at.map(|ts| ts.to_rfc3339()),
        }));
    }

    let alert_rows = sqlx::query(
        r#"
        SELECT e.code AS equipment_code, e.name AS equipment_name, e.department,
               t.code AS test_code, t.name AS test_name, r.level_no,
               r.value, r.z_score, r.westgard_rules, r.status, r.measured_at
        FROM public.iqc_runs r
        JOIN public.equipment e ON e.tenant_id = r.tenant_id AND e.id = r.equipment_id
        JOIN public.test_catalogs t ON t.tenant_id = r.tenant_id AND t.id = r.test_id
        WHERE r.tenant_id = $1
          AND r.is_excluded = false
          AND r.status IN ('WARNING', 'REJECT')
          AND (
            (r.measured_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
              = (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
            OR EXISTS (
              SELECT 1 FROM public.iqc_violations v
              WHERE v.tenant_id = r.tenant_id AND v.run_id = r.id AND v.resolved_at IS NULL
            )
          )
          AND ($2::text IS NULL OR upper(e.department) = upper($2) OR upper(t.department) = upper($2))
        ORDER BY r.measured_at DESC
        LIMIT $3
        "#,
    )
    .bind(tenant_id)
    .bind(dept)
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_iqc_alerts", e))?;

    let mut iqc_alerts = Vec::with_capacity(alert_rows.len());
    for row in alert_rows {
        let measured_at: chrono::DateTime<Utc> = row
            .try_get("measured_at")
            .map_err(|_| ApiError::internal())?;
        iqc_alerts.push(json!({
            "equipment_code": row.try_get::<String, _>("equipment_code").map_err(|_| ApiError::internal())?,
            "equipment_name": row.try_get::<String, _>("equipment_name").map_err(|_| ApiError::internal())?,
            "department": row.try_get::<String, _>("department").map_err(|_| ApiError::internal())?,
            "test_code": row.try_get::<String, _>("test_code").map_err(|_| ApiError::internal())?,
            "test_name": row.try_get::<String, _>("test_name").map_err(|_| ApiError::internal())?,
            "level_no": row.try_get::<i16, _>("level_no").map_err(|_| ApiError::internal())?,
            "value": row.try_get::<Option<f64>, _>("value").map_err(|_| ApiError::internal())?,
            "z_score": row.try_get::<Option<f64>, _>("z_score").map_err(|_| ApiError::internal())?,
            "westgard_rules": row.try_get::<Vec<String>, _>("westgard_rules").map_err(|_| ApiError::internal())?,
            "status": row.try_get::<String, _>("status").map_err(|_| ApiError::internal())?,
            "measured_at": measured_at.to_rfc3339(),
        }));
    }

    Ok(ToolExecution {
        tool_name: "get_hard_locks_and_iqc_alerts",
        summary_json: json!({
            "department_filter": dept,
            "hard_locks_count": hard_locks.len(),
            "hard_locks": hard_locks,
            "iqc_alerts_count": iqc_alerts.len(),
            "iqc_alerts": iqc_alerts,
        }),
        citation: Citation {
            source_type: "LIVE_DB".to_owned(),
            label: "IQC Hard-Lock & Cảnh báo Westgard".to_owned(),
            reference: dept.map(|d| format!("Khoa: {d}")),
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}
