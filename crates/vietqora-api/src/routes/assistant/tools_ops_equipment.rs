//! Công cụ đọc tình trạng Thiết bị & Hiệu chuẩn (`get_equipment_status`).

use chrono::{NaiveDate, Utc};
use serde_json::json;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;

use crate::routes::mod014_equipment::vietnam_today;

use super::dto::Citation;
use super::quota::db_unavailable;
use super::tools::ToolExecution;

const MAX_TOOL_ROWS: i64 = 20;

/// Tool 4: Trạng thái thiết bị (`BROKEN`, `MAINTENANCE`, quá hạn/sắp hạn hiệu chuẩn).
pub async fn execute_get_equipment_status(
    tx: &mut TenantTx<'_>,
    status: Option<&str>,
) -> Result<ToolExecution, ApiError> {
    let tenant_id = tx.tenant_id();
    let status_norm = match status.map(|s| s.trim().to_ascii_uppercase()) {
        None => None,
        Some(s) if s.is_empty() => None,
        Some(s) if matches!(s.as_str(), "ACTIVE" | "MAINTENANCE" | "BROKEN" | "RETIRED") => Some(s),
        Some(_) => {
            return Err(ApiError::validation(
                "Trạng thái thiết bị chỉ nhận: ACTIVE, MAINTENANCE, BROKEN, RETIRED.",
            ));
        }
    };

    let rows = sqlx::query(
        r#"
        SELECT code, name, department, group_type, model,
               status::text AS status,
               last_maintenance_date, next_calibration_date, requires_calibration
        FROM public.equipment
        WHERE tenant_id = $1
          AND is_deleted = false
          AND (
            ($2::text IS NOT NULL AND status::text = $2)
            OR (
              $2::text IS NULL AND (
                status::text IN ('BROKEN', 'MAINTENANCE')
                OR (
                  requires_calibration = true
                  AND next_calibration_date IS NOT NULL
                  AND next_calibration_date <= ((now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date + 30)
                )
              )
            )
          )
        ORDER BY
          CASE status::text WHEN 'BROKEN' THEN 1 WHEN 'MAINTENANCE' THEN 2 ELSE 3 END,
          next_calibration_date ASC NULLS LAST
        LIMIT $3
        "#,
    )
    .bind(tenant_id)
    .bind(status_norm.as_deref())
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_equipment_status", e))?;

    let today = vietnam_today();
    let mut items = Vec::with_capacity(rows.len());
    for row in rows {
        let next_cal: Option<NaiveDate> = row
            .try_get("next_calibration_date")
            .map_err(|_| ApiError::internal())?;
        let last_maint: Option<NaiveDate> = row
            .try_get("last_maintenance_date")
            .map_err(|_| ApiError::internal())?;
        let requires_cal: bool = row
            .try_get("requires_calibration")
            .map_err(|_| ApiError::internal())?;
        let status_val: String = row.try_get("status").map_err(|_| ApiError::internal())?;
        let cal_state = if !requires_cal || status_val == "RETIRED" {
            "NONE"
        } else {
            match next_cal {
                None => "NONE",
                Some(d) if d < today => "OVERDUE",
                Some(d) if (d - today).num_days() <= 30 => "DUE_SOON",
                Some(_) => "OK",
            }
        };
        items.push(json!({
            "code": row.try_get::<String, _>("code").map_err(|_| ApiError::internal())?,
            "name": row.try_get::<String, _>("name").map_err(|_| ApiError::internal())?,
            "department": row.try_get::<String, _>("department").map_err(|_| ApiError::internal())?,
            "group_type": row.try_get::<String, _>("group_type").map_err(|_| ApiError::internal())?,
            "model": row.try_get::<Option<String>, _>("model").map_err(|_| ApiError::internal())?,
            "status": status_val,
            "last_maintenance_date": last_maint.map(|d| d.to_string()),
            "next_calibration_date": next_cal.map(|d| d.to_string()),
            "calibration_state": cal_state,
        }));
    }

    Ok(ToolExecution {
        tool_name: "get_equipment_status",
        summary_json: json!({
            "status_filter": status_norm,
            "count": items.len(),
            "equipment": items,
        }),
        citation: Citation {
            source_type: "LIVE_DB".to_owned(),
            label: "Tình trạng Thiết bị & Hiệu chuẩn".to_owned(),
            reference: status_norm,
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}
