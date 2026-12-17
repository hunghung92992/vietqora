//! Endpoint chỉ đọc kéo dữ liệu sống MU (`POST /api/v1/validation/dossiers/{id}/mu/pull-iqc-eqa`).
//!
//! Dùng `TenantTx::begin_repeatable_read`, tuyệt đối không sửa dữ liệu IQC hay EQA.

use axum::extract::{Path, State};
use axum::routing::post;
use axum::{Extension, Json, Router};
use chrono::{Datelike, Duration, NaiveDate};
use serde_json::json;
use uuid::Uuid;

use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::routes::mod014_equipment::vietnam_today;
use crate::state::AppState;

use super::dto::MuPullRequest;
use super::mu_aggregate::{EqaPullRow, IqcPullRow, MuPullResponse, aggregate_eqa, aggregate_iqc};
use super::{ensure_validation_enabled, ensure_write, map_db};

const DEFAULT_LOOKBACK_DAYS: i64 = 180;
const MAX_LOOKBACK_DAYS: i64 = 1825;
const MIN_YEAR: i32 = 1970;
const MAX_YEAR: i32 = 2100;
const MAX_PULL_ROWS: i64 = 50_000;

pub(super) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/validation/dossiers/{id}/mu/pull-iqc-eqa",
        post(pull_iqc_eqa),
    )
}

fn validate_operational_date(d: NaiveDate, label: &str) -> Result<(), ApiError> {
    if !(MIN_YEAR..=MAX_YEAR).contains(&d.year()) {
        return Err(ApiError::validation(format!(
            "{label} phải nằm trong khoảng năm {MIN_YEAR} đến {MAX_YEAR}."
        )));
    }
    Ok(())
}

async fn pull_iqc_eqa(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(dossier_id): Path<Uuid>,
    Json(req): Json<MuPullRequest>,
) -> Result<ApiResponse<MuPullResponse>, ApiError> {
    ensure_write(&ctx)?;
    let unit_mode = match req
        .unit_mode
        .as_deref()
        .map(|s| s.trim().to_ascii_uppercase())
    {
        None => "ABSOLUTE".to_owned(),
        Some(m) if m == "ABSOLUTE" || m == "PERCENT" => m,
        Some(_) => {
            return Err(ApiError::validation(
                "unit_mode phải là ABSOLUTE hoặc PERCENT.",
            ));
        }
    };

    let to_date = req.to_date.unwrap_or_else(vietnam_today);
    validate_operational_date(to_date, "to_date")?;
    let from_date = match req.from_date {
        Some(d) => {
            validate_operational_date(d, "from_date")?;
            d
        }
        None => to_date
            .checked_sub_signed(Duration::days(DEFAULT_LOOKBACK_DAYS))
            .ok_or_else(|| ApiError::validation("Khoảng thời gian kéo MU không hợp lệ."))?,
    };
    if from_date > to_date || (to_date - from_date).num_days() > MAX_LOOKBACK_DAYS {
        return Err(ApiError::validation(
            "Khoảng thời gian kéo MU không hợp lệ (tối đa 5 năm và from_date <= to_date).",
        ));
    }

    let next_day = to_date
        .checked_add_signed(Duration::days(1))
        .ok_or_else(|| ApiError::validation("Ngày kết thúc vượt giới hạn hỗ trợ."))?;
    let start_utc = from_date
        .and_hms_opt(0, 0, 0)
        .ok_or_else(ApiError::internal)?
        .and_utc()
        .checked_sub_signed(Duration::hours(7))
        .ok_or_else(|| ApiError::validation("Ngày bắt đầu vượt giới hạn hỗ trợ."))?;
    let end_utc = next_day
        .and_hms_opt(0, 0, 0)
        .ok_or_else(ApiError::internal)?
        .and_utc()
        .checked_sub_signed(Duration::hours(7))
        .ok_or_else(|| ApiError::validation("Ngày kết thúc vượt giới hạn hỗ trợ."))?;

    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let dossier_refs: Option<(Option<Uuid>, Option<Uuid>)> = sqlx::query_as(
        "SELECT test_id, equipment_id FROM public.validation_dossiers WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tid)
    .bind(dossier_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "mu pull load dossier"))?;

    let Some((d_test, d_eq)) = dossier_refs else {
        return Err(ApiError::not_found(
            "Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm.",
        ));
    };

    let test_id = req.test_id.or(d_test).ok_or_else(|| {
        ApiError::validation("Cần chỉ định test_id trên hồ sơ hoặc yêu cầu để kéo dữ liệu MU.")
    })?;
    let eq_overridden = req.equipment_id.is_some() && req.equipment_id != d_eq;
    let equipment_id = req.equipment_id.or(d_eq);

    let test_ok: bool = sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM public.test_catalogs WHERE tenant_id = $1 AND id = $2)",
    )
    .bind(tid)
    .bind(test_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "mu pull check test"))?;
    if !test_ok {
        return Err(ApiError::not_found(
            "Không tìm thấy chỉ tiêu xét nghiệm trong phòng xét nghiệm.",
        ));
    }

    if let Some(eid) = equipment_id {
        let sql = if eq_overridden {
            "SELECT EXISTS(SELECT 1 FROM public.equipment WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)"
        } else {
            "SELECT EXISTS(SELECT 1 FROM public.equipment WHERE tenant_id = $1 AND id = $2)"
        };
        let eq_ok: bool = sqlx::query_scalar(sql)
            .bind(tid)
            .bind(eid)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(|e| map_db(e, "mu pull check equipment"))?;
        if !eq_ok {
            return Err(ApiError::not_found(
                "Không tìm thấy thiết bị trong phòng xét nghiệm.",
            ));
        }
    }

    let iqc_rows: Vec<IqcPullRow> = sqlx::query_as(
        r#"
        SELECT r.qc_lot_id, l.lot_number, r.level_no, r.value
        FROM public.iqc_runs r
        JOIN public.qc_lots l ON (l.tenant_id, l.id) = (r.tenant_id, r.qc_lot_id)
        WHERE r.tenant_id = $1
          AND r.test_id = $2
          AND ($3::uuid IS NULL OR r.equipment_id = $3)
          AND r.is_excluded = false
          AND r.status <> 'PENDING'
          AND r.value IS NOT NULL
          AND r.measured_at >= $4
          AND r.measured_at < $5
        ORDER BY r.qc_lot_id ASC, r.level_no ASC, r.measured_at ASC, r.id ASC
        LIMIT $6
        "#,
    )
    .bind(tid)
    .bind(test_id)
    .bind(equipment_id)
    .bind(start_utc)
    .bind(end_utc)
    .bind(MAX_PULL_ROWS)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "mu pull iqc_runs"))?;

    let eqa_rows: Vec<EqaPullRow> = sqlx::query_as(
        r#"
        SELECT e.id, e.round_id, r.round_code, r.phase, e.sample_code, e.peer_tier,
               e.equipment_id, e.lab_value, e.peer_mean, e.assigned_value, e.bias_pct,
               e.u_bias, e.u_ref, e.u_peer
        FROM public.eqa_results e
        JOIN public.eqa_rounds r ON (r.tenant_id, r.id) = (e.tenant_id, e.round_id)
        WHERE e.tenant_id = $1
          AND e.test_id = $2
          AND ($3::uuid IS NULL OR e.equipment_id IS NULL OR e.equipment_id = $3)
          AND r.phase IN ('PHASE_B_EVAL', 'LOCKED')
          AND e.assessment_type = 'QUANT'
          AND e.is_assessable = true
          AND COALESCE(
                r.analyzed_date,
                r.report_received_date,
                r.due_date,
                (e.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
              ) BETWEEN $4 AND $5
        ORDER BY r.due_date DESC, e.sample_code ASC, e.id ASC
        LIMIT $6
        "#,
    )
    .bind(tid)
    .bind(test_id)
    .bind(equipment_id)
    .bind(from_date)
    .bind(to_date)
    .bind(MAX_PULL_ROWS)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "mu pull eqa_results"))?;

    tx.commit().await?;

    let iqc_truncated = iqc_rows.len() as i64 >= MAX_PULL_ROWS;
    let eqa_truncated = eqa_rows.len() as i64 >= MAX_PULL_ROWS;
    let (iqc_groups, iqc_n_points, u_rw_abs, u_rw_pct) = aggregate_iqc(&iqc_rows);
    let (eqa_sources, eqa_n_points, u_bias_abs, u_bias_pct, has_unassigned_eq) =
        aggregate_eqa(&eqa_rows);

    let (u_rw, u_bias) = if unit_mode == "PERCENT" {
        (u_rw_pct, u_bias_pct)
    } else {
        (u_rw_abs, u_bias_abs)
    };

    let mut warnings = Vec::new();
    if iqc_n_points == 0 {
        warnings.push("NO_IQC_DATA");
    } else if iqc_n_points < 30 {
        warnings.push("SHORT_TERM_DATA_ONLY");
    }
    if iqc_n_points > 0 && u_rw.is_none() {
        warnings.push("U_RW_UNAVAILABLE");
    }
    if iqc_truncated {
        warnings.push("IQC_DATA_TRUNCATED");
    }
    if eqa_n_points == 0 {
        warnings.push("NO_EQA_DATA");
    }
    if eqa_truncated {
        warnings.push("EQA_DATA_TRUNCATED");
    }
    if equipment_id.is_some() && has_unassigned_eq {
        warnings.push("EQA_UNASSIGNED_EQUIPMENT_INCLUDED");
    }

    let suggested_mu_input = json!({
        "unit_mode": unit_mode,
        "u_rw": u_rw,
        "u_bias": u_bias,
        "k_cov": 2.0,
        "iqc_n_points": iqc_n_points,
    });

    Ok(ApiResponse::ok(MuPullResponse {
        dossier_id,
        test_id,
        equipment_id,
        from_date,
        to_date,
        unit_mode,
        u_rw,
        u_rw_abs,
        u_rw_pct,
        iqc_n_points,
        iqc_groups,
        u_bias,
        u_bias_abs,
        u_bias_pct,
        eqa_n_points,
        eqa_sources,
        excluded_void_eqa_rounds: true,
        warnings,
        suggested_mu_input,
    }))
}
