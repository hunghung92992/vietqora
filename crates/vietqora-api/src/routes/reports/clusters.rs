//! Five MOD-016 report clusters, including live CME aggregation.
#![forbid(unsafe_code)]

use axum::{
    Extension, Router,
    extract::{Query, State},
    routing::get,
};
use serde::Deserialize;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use super::{can_view_financial, gate, load_metrics};
use crate::state::AppState;

#[derive(Debug, Deserialize)]
struct ClusterQuery {
    from: Option<String>,
    to: Option<String>,
}

pub fn router() -> Router<AppState> {
    Router::new().route("/api/v1/reports/clusters", get(clusters))
}

async fn clusters(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(filter): Query<ClusterQuery>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    if filter.from.is_some() != filter.to.is_some() {
        return Err(ApiError::validation("Cần truyền đồng thời from và to."));
    }
    if let (Some(from), Some(to)) = (&filter.from, &filter.to) {
        let start = chrono::NaiveDate::parse_from_str(from, "%Y-%m-%d")
            .map_err(|_| ApiError::validation("Ngày from không hợp lệ."))?;
        let end = chrono::NaiveDate::parse_from_str(to, "%Y-%m-%d")
            .map_err(|_| ApiError::validation("Ngày to không hợp lệ."))?;
        if start > end || (end - start).num_days() > 366 {
            return Err(ApiError::validation("Khoảng ngày không hợp lệ."));
        }
    }
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let m = load_metrics(&mut tx, &ctx).await?;
    let include_financial = can_view_financial(&ctx);
    tx.commit().await?;
    let mut equipment_inventory = serde_json::json!({"active_equipment":m.equipment_active,"unavailable_equipment":m.equipment_offline,"overdue_calibration":m.calibration_overdue,"expiring_lots":m.expiring_lots,"expired_lots":m.expired_lots});
    if include_financial {
        equipment_inventory["inventory_value_vnd"] = serde_json::json!(m.inventory_value);
    }
    let data = serde_json::json!({"clusters":[
        {"id":"quality-control","label":"Nội–Ngoại kiểm","modules":["MOD-003","MOD-011"],"iqc_runs":m.iqc_total,"iqc_passed":m.iqc_passed,"open_violations":m.violations,"open_eqa_rounds":m.eqa_open,"valid_eqa_rounds":m.eqa_total,"passed_eqa_rounds":m.eqa_passed},
        {"id":"operations-assets","label":"Thiết bị–Kho FEFO–LIS","modules":["MOD-013","MOD-014"],"metrics":equipment_inventory},
        {"id":"quality-management","label":"QLCL–XNGTSD–2429","modules":["MOD-002","MOD-004","MOD-012"],"validation_open":m.validation_open,"validation_locked":m.validation_locked,"capa_open":m.capa_open,"capa_overdue":m.capa_overdue},
        {"id":"operations-security","label":"Vận hành–Cảnh báo–Kiểm toán","modules":["MOD-001","MOD-015","MOD-016","MOD-017","MOD-018"],"alerts_open":m.alerts_open,"alerts_unacknowledged":m.alerts_unacknowledged},
        {"id":"continuous-learning","label":"Đào tạo Liên tục CME","modules":["MOD-005","MOD-006","MOD-007","MOD-008","MOD-009","MOD-010"],"practice_completions":m.cme_practice_count,"document_acknowledgements":m.cme_ack_count}
    ],"period":{"from":filter.from,"to":filter.to},"include_financial":include_financial});
    Ok(ApiResponse::ok(data))
}
