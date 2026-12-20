//! Binary exports for MOD-015 quality plans and monthly calendars.
#![forbid(unsafe_code)]

use axum::{
    Extension, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{HeaderValue, Response, header},
    routing::get,
};
use chrono::NaiveDate;
use serde::Deserialize;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};
use vietqora_reports::{
    MonthlyCalendarEvent, MonthlyCalendarInput, QualityAnnualPlanInput, ReportError,
    render_annual_plan_docx, render_annual_plan_xlsx, render_monthly_calendar_docx,
};
#[path = "plan_items.rs"]
mod plan_items;
use plan_items::parse_plan_items;

use crate::state::AppState;

use super::alerts::gate;

const FOOTER: &str = "VIETQORA · MOD-015";

#[derive(Debug, Deserialize)]
struct FormatQuery {
    format: Option<String>,
}
#[derive(Debug, Deserialize)]
struct MonthQuery {
    year: i32,
    month: u8,
}

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/calendar/annual-plans/{year}/export",
            get(export_plan),
        )
        .route("/api/v1/calendar/monthly/export", get(export_month))
}

async fn export_plan(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i16>,
    Query(query): Query<FormatQuery>,
) -> Result<Response<Body>, ApiError> {
    let format = query.format.as_deref().unwrap_or("docx");
    if !matches!(format, "docx" | "xlsx") || !(2000..=2200).contains(&year) {
        return Err(ApiError::validation(
            "Năm hoặc định dạng xuất không hợp lệ.",
        ));
    }
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let row = sqlx::query("SELECT coalesce(nullif(btrim(t.organization_name),''),t.name) AS organization_name,p.title,p.items_json,p.status,p.sha256 FROM public.quality_annual_plans p JOIN public.tenants t ON t.id=p.tenant_id WHERE p.tenant_id=$1 AND p.plan_year=$2")
        .bind(ctx.tenant_id).bind(year).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let row = row.ok_or_else(|| ApiError::not_found("Không tìm thấy kế hoạch chất lượng năm."))?;
    let items_json: serde_json::Value = row.get("items_json");
    let items = parse_plan_items(items_json)?;
    let input = QualityAnnualPlanInput {
        organization_name: row.get("organization_name"),
        department_name: String::new(),
        plan_year: i32::from(year),
        title: row.get("title"),
        sop_footer_code: FOOTER.to_owned(),
        status_label: row.get("status"),
        locked_sha256: row.get("sha256"),
        items,
    };
    tx.commit().await?;
    let (bytes, content_type, filename) = match format {
        "xlsx" => (
            render_annual_plan_xlsx(&input),
            "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
            format!("annual-plan-{year}.xlsx"),
        ),
        _ => (
            render_annual_plan_docx(&input),
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            format!("annual-plan-{year}.docx"),
        ),
    };
    binary_response(content_type, &filename, bytes.map_err(map_report_error)?)
}

async fn export_month(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<MonthQuery>,
) -> Result<Response<Body>, ApiError> {
    if !(2000..=2200).contains(&query.year) || !(1..=12).contains(&query.month) {
        return Err(ApiError::validation("Năm hoặc tháng không hợp lệ."));
    }
    let first = NaiveDate::from_ymd_opt(query.year, u32::from(query.month), 1)
        .ok_or_else(|| ApiError::validation("Năm hoặc tháng không hợp lệ."))?;
    let next = if query.month == 12 {
        NaiveDate::from_ymd_opt(
            query
                .year
                .checked_add(1)
                .ok_or_else(|| ApiError::validation("Năm hoặc tháng không hợp lệ."))?,
            1,
            1,
        )
    } else {
        NaiveDate::from_ymd_opt(query.year, u32::from(query.month + 1), 1)
    }
    .ok_or_else(|| ApiError::validation("Năm hoặc tháng không hợp lệ."))?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    gate(&mut tx, &ctx).await?;
    let lab_name: String = sqlx::query_scalar("SELECT name FROM public.tenants WHERE id=$1")
        .bind(ctx.tenant_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    let rows = sqlx::query("SELECT title,start_at,status FROM public.calendar_events WHERE tenant_id=$1 AND start_at >= $2::date AND start_at < $3::date ORDER BY start_at")
        .bind(ctx.tenant_id).bind(first).bind(next).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let events = rows
        .iter()
        .map(|row| {
            let starts_at: chrono::DateTime<chrono::Utc> = row.get("start_at");
            MonthlyCalendarEvent {
                event_label: row.get("title"),
                event_date: starts_at.format("%Y-%m-%d %H:%M UTC").to_string(),
                owner: String::new(),
                status: row.get("status"),
            }
        })
        .collect();
    let notes = sqlx::query("SELECT notes FROM public.shift_handovers WHERE tenant_id=$1 AND handover_date >= $2 AND handover_date < $3 AND confirmed_at IS NULL AND notes IS NOT NULL ORDER BY handover_date")
        .bind(ctx.tenant_id).bind(first).bind(next).fetch_all(tx.tx_mut().as_mut()).await.map_err(|_| ApiError::database_unavailable())?;
    let input = MonthlyCalendarInput {
        organization_name: lab_name,
        department_name: String::new(),
        year: query.year,
        month: query.month,
        sop_footer_code: FOOTER.to_owned(),
        events,
        open_handover_notes: notes.iter().map(|r| r.get("notes")).collect(),
    };
    tx.commit().await?;
    let bytes = render_monthly_calendar_docx(&input).map_err(map_report_error)?;
    binary_response(
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        &format!("calendar-{}-{:02}.docx", query.year, query.month),
        bytes,
    )
}

fn map_report_error(error: ReportError) -> ApiError {
    match error {
        ReportError::ZeroPiiViolation(detail) => ApiError::pii_rejected(detail),
        ReportError::InvalidInput(detail) => ApiError::validation(detail),
        other => {
            tracing::error!(error = %other, "MOD-015 calendar export failed");
            ApiError::internal()
        }
    }
}

fn binary_response(
    content_type: &str,
    filename: &str,
    bytes: Vec<u8>,
) -> Result<Response<Body>, ApiError> {
    let disposition = HeaderValue::from_str(&format!("attachment; filename=\"{filename}\""))
        .map_err(|_| ApiError::internal())?;
    Response::builder()
        .header(header::CONTENT_TYPE, content_type)
        .header(header::CONTENT_DISPOSITION, disposition)
        .header(header::CACHE_CONTROL, "no-store")
        .header("X-Content-Type-Options", "nosniff")
        .body(Body::from(bytes))
        .map_err(|_| ApiError::internal())
}
