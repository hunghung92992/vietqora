//! Management Review request validation, report construction, and persistence helpers.
#![forbid(unsafe_code)]

use axum::{
    body::Body,
    http::{HeaderValue, Response, header},
};
use chrono::Utc;
use serde::Deserialize;
use serde_json::json;
use sqlx::Row;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, AuditRecordInput, RoleCode, TenantContext};
use vietqora_reports::{
    BiClusterSummary, CapaSummary, EqaSummary, EquipmentSummary, InventoryFefoSummary,
    IqcSigmaSummary, ManagementReviewInput, ReportError, ValidationLisAlertsSummary,
    build_management_review_zip, render_management_review_docx, render_management_review_xlsx,
};

use super::super::{Metrics, can_view_financial};

#[path = "management_review_ooxml.rs"]
mod management_review_ooxml;

const DOCX: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const XLSX: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

#[derive(Debug, Deserialize)]
pub(super) struct ReviewRequest {
    pub period_label: String,
    pub format: String,
    #[serde(default)]
    pub lock: bool,
}

pub(super) fn validate_request(req: &ReviewRequest) -> Result<(), ApiError> {
    if !matches!(req.format.as_str(), "docx" | "xlsx" | "zip")
        || req.period_label.trim().is_empty()
        || req.period_label.len() > 64
    {
        return Err(ApiError::validation(
            "Nhãn kỳ hoặc định dạng gói xem xét không hợp lệ.",
        ));
    }
    Ok(())
}

pub(super) fn build_input(
    ctx: &TenantContext,
    period: &str,
    financial: bool,
    m: &Metrics,
    lab: &sqlx::postgres::PgRow,
) -> Result<ManagementReviewInput, ApiError> {
    let inventory_value = if financial && can_view_financial(ctx) {
        m.inventory_value
    } else {
        None
    };
    Ok(ManagementReviewInput {
        organization_name: lab
            .try_get("organization_name")
            .map_err(|_| ApiError::database_unavailable())?,
        department_name: lab
            .try_get("department_name")
            .map_err(|_| ApiError::database_unavailable())?,
        period_label: period.to_owned(),
        sop_footer_code: "VIETQORA · MOD-016".into(),
        prepared_by: "VIETQORA".into(),
        include_financial: financial,
        is_super_admin: ctx.role == RoleCode::SuperAdmin,
        locked_sha256: None,
        iqc_sigma: IqcSigmaSummary {
            pass_rate_pct: ratio(m.iqc_passed, m.iqc_total),
            processes_ge_6_sigma: 0,
            processes_3_to_6_sigma: 0,
            processes_lt_3_sigma: 0,
            hard_lock_count: to_u32(m.hard_locks),
            excluded_points: 0,
        },
        eqa: EqaSummary {
            valid_rounds: to_u32(m.eqa_total),
            pass_rate_pct: ratio(m.eqa_passed, m.eqa_total),
            deviations_requiring_capa: to_u32(m.capa_open),
        },
        capa: CapaSummary {
            open_count: to_u32(m.capa_open),
            overdue_count: to_u32(m.capa_overdue),
            closed_on_time_pct: 0.0,
        },
        equipment: EquipmentSummary {
            active_count: to_u32(m.equipment_active),
            uptime_pct: 0.0,
            overdue_calibration_count: to_u32(m.calibration_overdue),
        },
        inventory_fefo: InventoryFefoSummary {
            expiring_lots: to_u32(m.expiring_lots),
            waste_rate_pct: 0.0,
            inventory_value_vnd: inventory_value,
            waste_cost_vnd: None,
            procurement_spend_vnd: None,
        },
        validation_lis_alerts: ValidationLisAlertsSummary {
            xngtsd_coverage_pct: 0.0,
            lis_disconnect_over_5m: 0,
            alert_sla_on_time_pct: 0.0,
        },
        bi_clusters: management_clusters(m),
        multi_lab_rows: None,
    })
}

fn management_clusters(m: &Metrics) -> Vec<BiClusterSummary> {
    [
        (
            "Nội–Ngoại kiểm",
            format!(
                "{} lượt IQC, {} đạt, {} vi phạm, {} đợt EQA đạt trên {} đợt hợp lệ",
                m.iqc_total, m.iqc_passed, m.violations, m.eqa_passed, m.eqa_total
            ),
        ),
        (
            "Thiết bị–Kho FEFO–LIS",
            format!(
                "{} thiết bị hoạt động, {} không sẵn sàng, {} lô cận hạn, {} lô hết hạn",
                m.equipment_active, m.equipment_offline, m.expiring_lots, m.expired_lots
            ),
        ),
        (
            "QLCL–XNGTSD–2429",
            format!(
                "{} CAPA đang mở ({} quá hạn), {} hồ sơ xác nhận đang mở và {} đã khóa",
                m.capa_open, m.capa_overdue, m.validation_open, m.validation_locked
            ),
        ),
        (
            "Vận hành–Cảnh báo–Kiểm toán",
            format!(
                "{} cảnh báo mở, {} chưa xác nhận",
                m.alerts_open, m.alerts_unacknowledged
            ),
        ),
        (
            "Đào tạo Liên tục CME",
            format!(
                "{} lượt tự luyện, {} xác nhận tài liệu",
                m.cme_practice_count, m.cme_ack_count
            ),
        ),
    ]
    .into_iter()
    .map(|(label, item)| BiClusterSummary {
        cluster_label: label.into(),
        items: vec![item],
    })
    .collect()
}

pub(super) fn render(input: &ManagementReviewInput, format: &str) -> Result<Vec<u8>, ApiError> {
    let result = match format {
        "docx" => render_management_review_docx(input),
        "xlsx" => render_management_review_xlsx(input),
        _ => build_management_review_zip(input).map(|bundle| bundle.0),
    };
    let bytes = result.map_err(map_report_error)?;
    let Some(sha) = input.locked_sha256.as_deref() else {
        return Ok(bytes);
    };
    match format {
        "xlsx" => {
            management_review_ooxml::patch_xlsx_lock_banner(&bytes, sha).map_err(map_report_error)
        }
        "zip" => management_review_ooxml::patch_review_zip(&bytes, sha).map_err(map_report_error),
        _ => Ok(bytes),
    }
}

pub(super) async fn save_locked_report(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    req: &ReviewRequest,
    financial: bool,
    sha: &str,
) -> Result<(), ApiError> {
    sqlx::query("INSERT INTO public.saved_reports(tenant_id,report_type,period_label,params_json,sha256,locked_at,created_by) VALUES($1,'MANAGEMENT_REVIEW',$2,$3,$4,now(),$5)")
        .bind(ctx.tenant_id).bind(&req.period_label).bind(json!({"format":req.format,"include_financial":financial})).bind(sha).bind(ctx.user_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    append_audit_log(tx, &AuditRecordInput { module_code: "MOD-016".into(), action: "LOCK_MANAGEMENT_REVIEW".into(), is_high_risk: true, before_json: None,
        after_json: Some(json!({"period_label":req.period_label,"sha256":sha,"report_type":"MANAGEMENT_REVIEW"})), reason: Some("Management review pack locked".into()), ip_addr: None, created_at: Utc::now() }).await?;
    Ok(())
}

pub(super) fn binary_response(
    format: &str,
    filename: &str,
    bytes: Vec<u8>,
    sha: String,
) -> Result<Response<Body>, ApiError> {
    let kind = match format {
        "docx" => DOCX,
        "xlsx" => XLSX,
        _ => "application/zip",
    };
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .map_err(|_| ApiError::internal())?;
    Response::builder()
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .header("X-Report-Sha256", sha)
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())
}

pub(super) fn safe_filename(value: &str) -> String {
    value
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '_'
            }
        })
        .take(64)
        .collect()
}

fn ratio(n: i64, d: i64) -> f64 {
    if d > 0 {
        n as f64 / d as f64 * 100.0
    } else {
        0.0
    }
}
fn to_u32(value: i64) -> u32 {
    u32::try_from(value).unwrap_or(u32::MAX)
}

fn map_report_error(error: ReportError) -> ApiError {
    match error {
        ReportError::ZeroPiiViolation(detail) => ApiError::pii_rejected(detail),
        ReportError::InvalidInput(detail) => ApiError::validation(detail),
        other => {
            tracing::error!(error=%other,"MOD-016 management review export failed");
            ApiError::internal()
        }
    }
}
