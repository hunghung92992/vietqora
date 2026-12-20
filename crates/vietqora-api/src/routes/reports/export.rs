//! MOD-016 safe exports.
#![forbid(unsafe_code)]
use super::raw_csv::csv;
use super::{can_view_financial, gate, load_metrics};
use crate::{auth::require_flag, state::AppState};
use axum::{
    Extension, Router,
    body::Body,
    extract::{Query, State},
    http::{HeaderValue, Response, header},
    routing::get,
};
use serde::Deserialize;
use serde_json::{Value, json};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, PermissionFlag, TenantContext};
#[derive(Debug, Deserialize)]
struct RawQuery {
    format: Option<String>,
}
pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/reports/raw", get(raw))
}

async fn raw(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<RawQuery>,
) -> Result<Response<Body>, ApiError> {
    require_flag(&ctx, PermissionFlag::ExportRawBiData)?;
    let format = q.format.as_deref().unwrap_or("json");
    if !matches!(format, "json" | "csv") {
        return Err(ApiError::validation(
            "Định dạng raw chỉ nhận csv hoặc json.",
        ));
    }
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let m = load_metrics(&mut tx, &ctx).await?;
    tx.commit().await?;
    let mut data = json!({"iqc":{"runs":m.iqc_total,"passed":m.iqc_passed,"open_violations":m.violations,"hard_locks":m.hard_locks},"eqa":{"open_rounds":m.eqa_open,"valid_rounds":m.eqa_total,"passed_rounds":m.eqa_passed},"capa":{"open":m.capa_open,"overdue":m.capa_overdue},"equipment":{"active":m.equipment_active,"offline":m.equipment_offline,"overdue_calibration":m.calibration_overdue},"inventory":{"expiring_lots":m.expiring_lots,"expired_lots":m.expired_lots,"inventory_value_vnd":m.inventory_value},"validation":{"open":m.validation_open,"locked":m.validation_locked},"alerts":{"open":m.alerts_open,"unacknowledged":m.alerts_unacknowledged},"cme":{"practice_completions":m.cme_practice_count,"document_acknowledgements":m.cme_ack_count}});
    if !can_view_financial(&ctx) {
        if let Some(inv) = data.get_mut("inventory").and_then(Value::as_object_mut) {
            inv.remove("inventory_value_vnd");
        }
    }
    let (body, kind, name) = if format == "csv" {
        (csv(&data), "text/csv; charset=utf-8", "reports.csv")
    } else {
        (
            serde_json::to_vec(&data).map_err(|_| ApiError::internal())?,
            "application/json",
            "reports.json",
        )
    };
    binary_response(kind, name, body)
}
fn binary_response(kind: &str, name: &str, bytes: Vec<u8>) -> Result<Response<Body>, ApiError> {
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{name}\""))
        .map_err(|_| ApiError::internal())?;
    Response::builder()
        .header(header::CONTENT_TYPE, kind)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())
}
