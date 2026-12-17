//! 3/6 công cụ đọc dữ liệu sống còn lại (`TenantTx::begin_repeatable_read`):
//! `get_eqa_overview` (bắt buộc `r.phase <> 'VOID'`), `get_open_capas`, `get_lab_shift_summary`.

use chrono::{NaiveDate, Utc};
use serde_json::json;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;

use super::dto::Citation;
use super::quota::db_unavailable;
use super::tools::ToolExecution;

const MAX_TOOL_ROWS: i64 = 20;

/// Tool 5: Tổng quan Ngoại kiểm EQA (bắt buộc JOIN `eqa_rounds` với `r.phase <> 'VOID'`).
pub async fn execute_get_eqa_overview(
    tx: &mut TenantTx<'_>,
    days_ahead: Option<i64>,
) -> Result<ToolExecution, ApiError> {
    let tenant_id = tx.tenant_id();
    let days = days_ahead.unwrap_or(30).clamp(1, 365) as i32;

    let round_rows = sqlx::query(
        r#"
        SELECT r.round_code, r.program_name, r.phase, r.received_date, r.due_date,
               p.provider_name, p.department
        FROM public.eqa_rounds r
        LEFT JOIN public.eqa_programs p ON p.tenant_id = r.tenant_id AND p.id = r.program_id
        WHERE r.tenant_id = $1
          AND r.phase <> 'VOID'
          AND r.phase IN ('PHASE_A_SUBMIT', 'PHASE_B_EVAL')
          AND (r.due_date IS NULL OR r.due_date <= ((now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date + $2::int))
        ORDER BY r.due_date ASC NULLS LAST
        LIMIT $3
        "#,
    )
    .bind(tenant_id)
    .bind(days)
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_eqa_rounds", e))?;

    let mut upcoming_rounds = Vec::with_capacity(round_rows.len());
    for row in round_rows {
        let received: Option<NaiveDate> = row
            .try_get("received_date")
            .map_err(|_| ApiError::internal())?;
        let due: Option<NaiveDate> = row.try_get("due_date").map_err(|_| ApiError::internal())?;
        upcoming_rounds.push(json!({
            "round_code": row.try_get::<String, _>("round_code").map_err(|_| ApiError::internal())?,
            "program_name": row.try_get::<String, _>("program_name").map_err(|_| ApiError::internal())?,
            "provider_name": row.try_get::<Option<String>, _>("provider_name").map_err(|_| ApiError::internal())?,
            "department": row.try_get::<Option<String>, _>("department").map_err(|_| ApiError::internal())?,
            "phase": row.try_get::<String, _>("phase").map_err(|_| ApiError::internal())?,
            "received_date": received.map(|d| d.to_string()),
            "due_date": due.map(|d| d.to_string()),
        }));
    }

    let result_rows = sqlx::query(
        r#"
        SELECT r.round_code, r.program_name, r.phase,
               t.code AS test_code, t.name AS test_name,
               res.sample_code, res.assessment_type,
               res.z_score, res.sdi, res.bias_pct, res.en_score, res.verdict
        FROM public.eqa_results res
        JOIN public.eqa_rounds r ON r.tenant_id = res.tenant_id AND r.id = res.round_id
        LEFT JOIN public.test_catalogs t ON t.tenant_id = res.tenant_id AND t.id = res.test_id
        WHERE res.tenant_id = $1
          AND r.phase <> 'VOID'
          AND res.verdict IN ('WARNING', 'FAIL')
        ORDER BY res.created_at DESC
        LIMIT $2
        "#,
    )
    .bind(tenant_id)
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_eqa_results", e))?;

    let mut failed_or_warning = Vec::with_capacity(result_rows.len());
    for row in result_rows {
        failed_or_warning.push(json!({
            "round_code": row.try_get::<String, _>("round_code").map_err(|_| ApiError::internal())?,
            "program_name": row.try_get::<String, _>("program_name").map_err(|_| ApiError::internal())?,
            "phase": row.try_get::<String, _>("phase").map_err(|_| ApiError::internal())?,
            "test_code": row.try_get::<Option<String>, _>("test_code").map_err(|_| ApiError::internal())?,
            "test_name": row.try_get::<Option<String>, _>("test_name").map_err(|_| ApiError::internal())?,
            "sample_code": row.try_get::<Option<String>, _>("sample_code").map_err(|_| ApiError::internal())?,
            "assessment_type": row.try_get::<Option<String>, _>("assessment_type").map_err(|_| ApiError::internal())?,
            "z_score": row.try_get::<Option<f64>, _>("z_score").map_err(|_| ApiError::internal())?,
            "sdi": row.try_get::<Option<f64>, _>("sdi").map_err(|_| ApiError::internal())?,
            "bias_pct": row.try_get::<Option<f64>, _>("bias_pct").map_err(|_| ApiError::internal())?,
            "en_score": row.try_get::<Option<f64>, _>("en_score").map_err(|_| ApiError::internal())?,
            "verdict": row.try_get::<String, _>("verdict").map_err(|_| ApiError::internal())?,
        }));
    }

    Ok(ToolExecution {
        tool_name: "get_eqa_overview",
        summary_json: json!({
            "days_ahead": days,
            "upcoming_rounds_count": upcoming_rounds.len(),
            "upcoming_rounds": upcoming_rounds,
            "flagged_results_count": failed_or_warning.len(),
            "flagged_results": failed_or_warning,
        }),
        citation: Citation {
            source_type: "LIVE_DB".to_owned(),
            label: "Ngoại kiểm EQA (loại trừ đợt VOID)".to_owned(),
            reference: Some(format!("Cửa sổ {days} ngày")),
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}

/// Tool 6: Phiếu SKPH/CAPA đang mở và đầu việc hành động quá hạn.
pub async fn execute_get_open_capas(
    tx: &mut TenantTx<'_>,
    risk_level: Option<&str>,
) -> Result<ToolExecution, ApiError> {
    let tenant_id = tx.tenant_id();
    let risk_norm = match risk_level.map(|s| s.trim().to_ascii_uppercase()) {
        None => None,
        Some(s) if s.is_empty() => None,
        Some(s) if matches!(s.as_str(), "LOW" | "MEDIUM" | "HIGH" | "CRITICAL") => Some(s),
        Some(_) => {
            return Err(ApiError::validation(
                "Mức rủi ro CAPA chỉ nhận: LOW, MEDIUM, HIGH, CRITICAL.",
            ));
        }
    };

    let ticket_rows = sqlx::query(
        r#"
        SELECT ticket_code, source_type, risk_level, status,
               left(coalesce(part_a_json->>'title', ''), 160) AS title,
               coalesce(part_a_json->>'department', '') AS department,
               created_at
        FROM public.capa_tickets
        WHERE tenant_id = $1
          AND status <> 'CLOSED'
          AND ($2::text IS NULL OR risk_level = $2)
        ORDER BY
          CASE risk_level WHEN 'CRITICAL' THEN 1 WHEN 'HIGH' THEN 2 WHEN 'MEDIUM' THEN 3 ELSE 4 END,
          created_at DESC
        LIMIT $3
        "#,
    )
    .bind(tenant_id)
    .bind(risk_norm.as_deref())
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_open_capa_tickets", e))?;

    let mut open_tickets = Vec::with_capacity(ticket_rows.len());
    for row in ticket_rows {
        let created: chrono::DateTime<Utc> = row
            .try_get("created_at")
            .map_err(|_| ApiError::internal())?;
        open_tickets.push(json!({
            "ticket_code": row.try_get::<String, _>("ticket_code").map_err(|_| ApiError::internal())?,
            "source_type": row.try_get::<String, _>("source_type").map_err(|_| ApiError::internal())?,
            "risk_level": row.try_get::<String, _>("risk_level").map_err(|_| ApiError::internal())?,
            "status": row.try_get::<String, _>("status").map_err(|_| ApiError::internal())?,
            "title": row.try_get::<String, _>("title").map_err(|_| ApiError::internal())?,
            "department": row.try_get::<String, _>("department").map_err(|_| ApiError::internal())?,
            "created_at": created.to_rfc3339(),
        }));
    }

    let action_rows = sqlx::query(
        r#"
        SELECT t.ticket_code, t.risk_level, a.action_type,
               left(a.description, 160) AS description, a.due_date
        FROM public.capa_actions a
        JOIN public.capa_tickets t ON t.tenant_id = a.tenant_id AND t.id = a.capa_id
        WHERE a.tenant_id = $1
          AND t.status <> 'CLOSED'
          AND a.completed_at IS NULL
          AND a.due_date < (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
          AND ($2::text IS NULL OR t.risk_level = $2)
        ORDER BY a.due_date ASC
        LIMIT $3
        "#,
    )
    .bind(tenant_id)
    .bind(risk_norm.as_deref())
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_overdue_capa_actions", e))?;

    let mut overdue_actions = Vec::with_capacity(action_rows.len());
    for row in action_rows {
        let due: Option<NaiveDate> = row.try_get("due_date").map_err(|_| ApiError::internal())?;
        overdue_actions.push(json!({
            "ticket_code": row.try_get::<String, _>("ticket_code").map_err(|_| ApiError::internal())?,
            "risk_level": row.try_get::<String, _>("risk_level").map_err(|_| ApiError::internal())?,
            "action_type": row.try_get::<String, _>("action_type").map_err(|_| ApiError::internal())?,
            "description": row.try_get::<String, _>("description").map_err(|_| ApiError::internal())?,
            "due_date": due.map(|d| d.to_string()),
        }));
    }

    Ok(ToolExecution {
        tool_name: "get_open_capas",
        summary_json: json!({
            "risk_level_filter": risk_norm,
            "open_tickets_count": open_tickets.len(),
            "open_tickets": open_tickets,
            "overdue_actions_count": overdue_actions.len(),
            "overdue_actions": overdue_actions,
        }),
        citation: Citation {
            source_type: "LIVE_DB".to_owned(),
            label: "Phiếu SKPH & Hành động CAPA đang mở".to_owned(),
            reference: risk_norm,
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}

/// Tool 8: Tổng hợp nhanh chỉ số ca trực trong một ảnh chụp MVCC nhất quán.
pub async fn execute_get_lab_shift_summary(
    tx: &mut TenantTx<'_>,
) -> Result<ToolExecution, ApiError> {
    let tenant_id = tx.tenant_id();
    let row = sqlx::query(
        r#"
        SELECT
          (SELECT count(*)::bigint FROM public.iqc_schedules s
           JOIN public.equipment e ON e.tenant_id = s.tenant_id AND e.id = s.equipment_id
           JOIN public.iqc_chains c ON c.tenant_id = s.tenant_id AND c.id = s.chain_id
           WHERE s.tenant_id = $1 AND s.hard_lock_active = true AND s.is_active = true
             AND NOT c.is_deleted AND NOT e.is_deleted)
            AS hard_lock_count,
          (SELECT count(*)::bigint FROM public.iqc_runs
           WHERE tenant_id = $1 AND is_excluded = false
             AND status IN ('WARNING', 'REJECT')
             AND (measured_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
                 = (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date)
            AS iqc_alerts_today,
          (SELECT count(*)::bigint FROM public.inventory_lots
           WHERE tenant_id = $1 AND qty_on_hand > 0
             AND LEAST(expiry_date, COALESCE(open_expiry_date, expiry_date))
                 <= ((now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date + 30))
            AS inventory_expiring_lots,
          (SELECT count(*)::bigint FROM public.equipment
           WHERE tenant_id = $1 AND is_deleted = false
             AND status::text IN ('BROKEN', 'MAINTENANCE'))
            AS equipment_unavailable,
          (SELECT count(*)::bigint FROM public.capa_tickets
           WHERE tenant_id = $1 AND status <> 'CLOSED')
            AS open_capas,
          (SELECT count(*)::bigint FROM public.eqa_rounds
           WHERE tenant_id = $1 AND phase <> 'VOID'
             AND phase IN ('PHASE_A_SUBMIT', 'PHASE_B_EVAL')
             AND due_date IS NOT NULL
             AND due_date <= ((now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date + 14))
            AS eqa_due_soon
        "#,
    )
    .bind(tenant_id)
    .fetch_one(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_lab_shift_summary", e))?;

    Ok(ToolExecution {
        tool_name: "get_lab_shift_summary",
        summary_json: json!({
            "hard_lock_count": row.try_get::<i64, _>("hard_lock_count").map_err(|_| ApiError::internal())?,
            "iqc_alerts_today": row.try_get::<i64, _>("iqc_alerts_today").map_err(|_| ApiError::internal())?,
            "inventory_expiring_lots_30d": row.try_get::<i64, _>("inventory_expiring_lots").map_err(|_| ApiError::internal())?,
            "equipment_unavailable": row.try_get::<i64, _>("equipment_unavailable").map_err(|_| ApiError::internal())?,
            "open_capas": row.try_get::<i64, _>("open_capas").map_err(|_| ApiError::internal())?,
            "eqa_due_soon_14d": row.try_get::<i64, _>("eqa_due_soon").map_err(|_| ApiError::internal())?,
        }),
        citation: Citation {
            source_type: "LIVE_DB".to_owned(),
            label: "Tổng hợp chỉ số ca trực phòng xét nghiệm".to_owned(),
            reference: None,
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}
