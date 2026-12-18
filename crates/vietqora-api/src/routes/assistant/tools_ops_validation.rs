#![forbid(unsafe_code)]

//! Công cụ đọc tóm tắt hồ sơ XNGTSD, giới hạn dữ liệu và phạm vi tenant.

use chrono::{DateTime, Utc};
use serde_json::{Value, json};
use sqlx::Row;
use vietqora_calc_engine::validation::ProtocolRegistry;
use vietqora_db::TenantTx;
use vietqora_domain::ApiError;

use super::dto::Citation;
use super::quota::db_unavailable;
use super::tools::ToolExecution;
use super::validation_sanitizer::sanitize_validation_title;

const MAX_ROWS: i64 = 20;
const ALLOWED_STATUSES: [&str; 5] = ["DRAFT", "REVIEW", "APPROVED", "LOCKED", "REJECTED"];

/// Tóm tắt dossier không chứa payload nghiên cứu, liên kết cá nhân hoặc dữ liệu tài chính.
pub async fn execute_get_validation_summary(
    tx: &mut TenantTx<'_>,
    status: Option<&str>,
    protocol_code: Option<&str>,
    limit: Option<i64>,
) -> Result<ToolExecution, ApiError> {
    let status = normalize_status(status)?;
    let protocol = normalize_protocol(protocol_code)?;
    let limit = limit.unwrap_or(10).clamp(1, MAX_ROWS);
    let tenant_id = tx.tenant_id();

    let enabled: Option<Vec<String>> = sqlx::query_scalar(
        "SELECT enabled_modules FROM public.tenants WHERE id = $1 AND deleted_at IS NULL",
    )
    .bind(tenant_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|error| db_unavailable("get_validation_module_state", error))?;
    let module_enabled = enabled
        .as_deref()
        .is_some_and(|modules| modules.iter().any(|module| module == "MOD-002"));

    let items = if module_enabled {
        load_summaries(tx, tenant_id, status.as_deref(), protocol.as_deref(), limit).await?
    } else {
        Vec::new()
    };

    Ok(ToolExecution {
        tool_name: "get_validation_summary",
        summary_json: json!({
            "module_enabled": module_enabled,
            "count": items.len(),
            "items": items,
        }),
        citation: Citation {
            source_type: "LIVE_DB".to_owned(),
            label: "Hồ sơ xác nhận phương pháp".to_owned(),
            reference: Some(if module_enabled {
                format!("Tối đa {limit} hồ sơ")
            } else {
                "Phân hệ hiện không khả dụng".to_owned()
            }),
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}

fn normalize_status(status: Option<&str>) -> Result<Option<String>, ApiError> {
    match status.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some(raw) => {
            let normalized = raw.to_ascii_uppercase();
            if ALLOWED_STATUSES.contains(&normalized.as_str()) {
                Ok(Some(normalized))
            } else {
                Err(ApiError::validation("Trạng thái hồ sơ không hợp lệ."))
            }
        }
    }
}

fn normalize_protocol(protocol: Option<&str>) -> Result<Option<String>, ApiError> {
    match protocol.map(str::trim).filter(|value| !value.is_empty()) {
        None => Ok(None),
        Some(raw) => {
            let normalized = raw.to_ascii_uppercase();
            let registry = ProtocolRegistry::with_all_22();
            registry
                .get(&normalized)
                .map(|protocol| Some(protocol.metadata().code.to_owned()))
                .ok_or_else(|| ApiError::validation("Mã chuẩn không hợp lệ."))
        }
    }
}

async fn load_summaries(
    tx: &mut TenantTx<'_>,
    tenant_id: uuid::Uuid,
    status: Option<&str>,
    protocol: Option<&str>,
    limit: i64,
) -> Result<Vec<Value>, ApiError> {
    let rows = sqlx::query(
        r#"
        SELECT d.dossier_code, d.title, d.template_code AS template_type, d.status,
               d.overall_verdict, d.integrity_hash, d.updated_at, d.approved_at,
               (SELECT COUNT(*)::bigint
                  FROM public.validation_studies s
                 WHERE s.tenant_id = $1 AND s.dossier_id = d.id) AS study_count,
               (SELECT COALESCE(array_agg(DISTINCT s.protocol_code ORDER BY s.protocol_code), ARRAY[]::text[])
                  FROM public.validation_studies s
                 WHERE s.tenant_id = $1 AND s.dossier_id = d.id) AS protocol_codes
        FROM public.validation_dossiers d
        WHERE d.tenant_id = $1
          AND ($2::text IS NULL OR d.status = $2)
          AND ($3::text IS NULL OR EXISTS (
              SELECT 1 FROM public.validation_studies fs
              WHERE fs.tenant_id = $1 AND fs.dossier_id = d.id AND fs.protocol_code = $3
          ))
        ORDER BY d.updated_at DESC, d.dossier_code ASC
        LIMIT $4
        "#,
    )
    .bind(tenant_id)
    .bind(status)
    .bind(protocol)
    .bind(limit)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|error| db_unavailable("get_validation_summary", error))?;

    rows.into_iter()
        .map(|row| {
            let current_status: String = row.try_get("status").map_err(|_| ApiError::internal())?;
            let updated_at: DateTime<Utc> =
                row.try_get("updated_at").map_err(|_| ApiError::internal())?;
            let approved_at: Option<DateTime<Utc>> =
                row.try_get("approved_at").map_err(|_| ApiError::internal())?;
            let hash: Option<String> =
                row.try_get("integrity_hash").map_err(|_| ApiError::internal())?;
            Ok(json!({
                "dossier_code": row.try_get::<String, _>("dossier_code").map_err(|_| ApiError::internal())?,
                "title": sanitize_validation_title(&row.try_get::<String, _>("title").map_err(|_| ApiError::internal())?),
                "template_type": row.try_get::<Option<String>, _>("template_type").map_err(|_| ApiError::internal())?,
                "status": current_status,
                "overall_verdict": row.try_get::<Option<String>, _>("overall_verdict").map_err(|_| ApiError::internal())?,
                "study_count": row.try_get::<i64, _>("study_count").map_err(|_| ApiError::internal())?,
                "protocol_codes": row.try_get::<Vec<String>, _>("protocol_codes").map_err(|_| ApiError::internal())?,
                "locked_at": if current_status == "LOCKED" { approved_at } else { None },
                "has_integrity_hash": hash.is_some(),
                "updated_at": updated_at,
            }))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::{normalize_protocol, normalize_status};

    #[test]
    fn accepts_review_status_and_registered_protocols_only() {
        assert_eq!(
            normalize_status(Some("REVIEW")).ok(),
            Some(Some("REVIEW".to_owned()))
        );
        assert_eq!(
            normalize_protocol(Some(" ep05_a3 ")).ok(),
            Some(Some("EP05_A3".to_owned()))
        );
        assert!(normalize_protocol(Some("MADE_UP_STANDARD")).is_err());
    }
}
