//! Gói 1A + Gói 2A — Lõi vận hành MOD-003 (/iqc): Nhập/tra cứu, Biểu đồ,
//! Thống kê chuyên sâu (Six Sigma/CUSUM/Youden/OPSpecs), Chốt sổ tháng, Lịch & Hard-Lock,
//! Tách chiết mẫu nội kiểm (Aliquoting) & Đánh giá IQC Định tính (Vạch C/T).

mod analytics;
mod evaluation;
mod export;
mod history;
mod monthly_lock;
mod qualitative;
mod reads;
mod schedule_lock;
mod staging;

use std::collections::HashSet;

use axum::extract::{Extension, Path, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch, post};
use axum::{Json, Router};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::types::Json as DbJson;
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, RoleCode, TenantContext};

use crate::auth::require_write;
use crate::routes::auth::extract_client_ip;
use crate::routes::mod011_capa::{
    ensure_capa_enabled, ensure_capa_zero_pii_json, ensure_capa_zero_pii_text, next_ticket_code,
};
use crate::routes::mod014_equipment::{ensure_lab_read_access, ensure_module_enabled};
use crate::state::AppState;

use self::evaluation::{GradedPoint, grade, grade_across_levels};
use self::reads::{Chain, Target, active_chains, chart, list_chains};

const MAX_NOTE_CHARS: usize = 1000;
const MIN_CLINICAL_YEAR: i32 = 2000;
const MAX_CLINICAL_YEAR: i32 = 2100;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/iqc/chains", get(list_chains))
        .route(
            "/api/v1/iqc/chains/{id}/step-targets",
            post(create_step_target),
        )
        .route("/api/v1/iqc/runs", get(history::list).post(record_run))
        .route("/api/v1/iqc/runs/preview", post(preview_run))
        .route("/api/v1/iqc/runs/batch", post(record_worklist))
        .route("/api/v1/iqc/runs/batch/preview", post(preview_worklist))
        .route("/api/v1/iqc/staging", get(staging::list))
        .route("/api/v1/iqc/staging/{id}/preview", post(staging::preview))
        .route("/api/v1/iqc/staging/{id}/approve", post(staging::approve))
        .route("/api/v1/iqc/runs/{id}", patch(update_note))
        .route("/api/v1/iqc/chart", get(chart))
        .route("/api/v1/iqc/runs/{id}/capa", post(capa_from_point))
        .route(
            "/api/v1/iqc/violations/{id}/capa",
            post(capa_from_violation),
        )
        // Gói 2A — Tab 3: Thống kê chuyên sâu & Chốt sổ tháng
        .route("/api/v1/iqc/analytics/six-sigma", get(analytics::six_sigma))
        .route("/api/v1/iqc/analytics/cusum", get(analytics::cusum_chart))
        .route("/api/v1/iqc/analytics/youden", get(analytics::youden_plot))
        .route(
            "/api/v1/iqc/analytics/opspecs",
            get(analytics::opspecs_chart),
        )
        .route("/api/v1/iqc/months/preview", get(monthly_lock::preview))
        .route("/api/v1/iqc/months/locks", get(monthly_lock::list_locks))
        .route("/api/v1/iqc/months/qa-check", post(monthly_lock::qa_check))
        .route("/api/v1/iqc/months/lock", post(monthly_lock::lock_month))
        .route(
            "/api/v1/iqc/months/reopen",
            post(monthly_lock::reopen_month),
        )
        // Gói 2A — Tab 4: Lịch chạy IQC & Hard-Lock
        .route(
            "/api/v1/iqc/schedules",
            get(schedule_lock::list_schedules).post(schedule_lock::create_schedule),
        )
        .route(
            "/api/v1/iqc/schedules/compliance",
            get(schedule_lock::compliance),
        )
        .route(
            "/api/v1/iqc/schedules/{id}",
            patch(schedule_lock::update_schedule).delete(schedule_lock::delete_schedule),
        )
        .route(
            "/api/v1/iqc/hard-locks",
            get(schedule_lock::list_hard_locks),
        )
        .route(
            "/api/v1/iqc/hard-locks/policy",
            get(schedule_lock::get_hard_lock_policy).patch(schedule_lock::update_hard_lock_policy),
        )
        .route(
            "/api/v1/iqc/hard-locks/lock",
            post(schedule_lock::manual_lock),
        )
        .route(
            "/api/v1/iqc/hard-locks/evaluate-overdue",
            post(schedule_lock::evaluate_overdue),
        )
        .route(
            "/api/v1/iqc/hard-lock/unlock",
            post(schedule_lock::unlock_hard_lock),
        )
        // Gói 2A — Tách chiết mẫu nội kiểm (Aliquoting) & IQC Định tính (Vạch C/T)
        .route(
            "/api/v1/iqc/aliquot-batches",
            get(qualitative::list_aliquot_batches).post(qualitative::create_aliquot_batch),
        )
        .route(
            "/api/v1/iqc/aliquot-batches/{id}",
            get(qualitative::get_aliquot_batch).patch(qualitative::update_aliquot_batch),
        )
        .route(
            "/api/v1/iqc/aliquot-batches/{id}/generate-tubes",
            post(qualitative::generate_aliquot_tubes),
        )
        .route(
            "/api/v1/iqc/aliquot-tubes",
            get(qualitative::list_aliquot_tubes),
        )
        .route(
            "/api/v1/iqc/aliquot-tubes/{id}/status",
            patch(qualitative::update_aliquot_tube_status),
        )
        .route(
            "/api/v1/iqc/qualitative",
            get(qualitative::list_qualitative).post(qualitative::create_qualitative),
        )
        .route(
            "/api/v1/iqc/qualitative/{id}",
            get(qualitative::get_qualitative).patch(qualitative::update_qualitative),
        )
        .route(
            "/api/v1/iqc/qualitative/{id}/approve",
            post(qualitative::approve_qualitative),
        )
        .route(
            "/api/v1/iqc/qualitative/{id}/capa",
            post(qualitative::capa_from_qualitative),
        )
        // Gói 1C-A — Xuất 4 nhóm phôi biểu mẫu IQC (.docx & .xlsx)
        .route(
            "/api/v1/iqc/exports/daily-ledger.docx",
            get(export::daily_ledger_docx),
        )
        .route(
            "/api/v1/iqc/exports/nonconforming.xlsx",
            get(export::nonconforming_xlsx),
        )
        .route(
            "/api/v1/iqc/exports/annual-plan.docx",
            get(export::annual_plan_docx),
        )
        .route(
            "/api/v1/iqc/exports/qualitative-log.docx",
            get(export::qualitative_log_docx),
        )
        .route(
            "/api/v1/iqc/exports/aliquot-batch/{id_docx}",
            get(export::aliquot_batch_docx),
        )
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RecordRun {
    measured_at: Option<DateTime<Utc>>,
    #[serde(default)]
    source: Source,
    #[serde(default = "default_across")]
    across_level: bool,
    points: Vec<InputPoint>,
    review_key: Option<String>,
    #[serde(skip)]
    staging_origin: Option<StagingOrigin>,
}

#[derive(Serialize)]
struct StagingOrigin {
    batch_id: Uuid,
    source_message_id: Uuid,
}

fn default_across() -> bool {
    true
}

#[derive(Clone, Copy, Default, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Source {
    #[default]
    Manual,
    Excel,
    #[serde(skip_deserializing)]
    LisAuto,
    #[serde(skip_deserializing)]
    AnalyzerAuto,
}

impl Source {
    fn code(&self) -> &'static str {
        match self {
            Self::Manual => "MANUAL",
            Self::Excel => "EXCEL",
            Self::LisAuto => "LIS",
            Self::AnalyzerAuto => "EDGE",
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct InputPoint {
    chain_id: Uuid,
    value: Option<f64>,
    qual_value: Option<String>,
}

/// Dữ liệu mục tiêu theo bậc đọc từ JSONB / trả ra API (không đặt `deny_unknown_fields`
/// để an toàn tương thích ngược nếu JSONB bổ sung metadata trong tương lai).
#[derive(Clone, Debug, Deserialize, Serialize)]
struct StepTarget {
    levels: Vec<String>,
    expected: String,
    #[serde(default)]
    tolerance_steps: usize,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StepTargetInput {
    levels: Vec<String>,
    expected: String,
    #[serde(default)]
    tolerance_steps: usize,
}

impl From<StepTargetInput> for StepTarget {
    fn from(input: StepTargetInput) -> Self {
        Self {
            levels: input.levels,
            expected: input.expected,
            tolerance_steps: input.tolerance_steps,
        }
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CreateStepTarget {
    effective_from: NaiveDate,
    effective_to: Option<NaiveDate>,
    target: StepTargetInput,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Status {
    Pass,
    Warning,
    Reject,
}

impl Status {
    fn code(self) -> &'static str {
        match self {
            Self::Pass => "PASS",
            Self::Warning => "WARNING",
            Self::Reject => "REJECT",
        }
    }
}

#[derive(Serialize)]
struct RunResult {
    batch_id: Uuid,
    status: Status,
    measured_at: DateTime<Utc>,
    points: Vec<GradedPoint>,
    review_key: String,
}

#[derive(Serialize)]
struct UpdateNoteResponse {
    id: Uuid,
    corrective_note: String,
}

fn validate_clinical_date(day: NaiveDate) -> Result<(), ApiError> {
    if !(MIN_CLINICAL_YEAR..=MAX_CLINICAL_YEAR).contains(&day.year()) {
        return Err(ApiError::validation(
            "Ngày nghiệp vụ IQC phải nằm trong khoảng năm 2000 đến 2100.",
        ));
    }
    Ok(())
}

fn validate_period_ym(period: &str) -> Result<(NaiveDate, NaiveDate), ApiError> {
    let bytes = period.as_bytes();
    if bytes.len() != 7
        || bytes[4] != b'-'
        || !bytes[0..4].iter().all(u8::is_ascii_digit)
        || !bytes[5..7].iter().all(u8::is_ascii_digit)
    {
        return Err(ApiError::validation(
            "Kỳ tháng (period_ym) phải đúng định dạng YYYY-MM.",
        ));
    }
    let year: i32 = period[0..4]
        .parse()
        .map_err(|_| ApiError::validation("Năm trong period_ym không hợp lệ."))?;
    let month: u32 = period[5..7]
        .parse()
        .map_err(|_| ApiError::validation("Tháng trong period_ym không hợp lệ."))?;
    if !(MIN_CLINICAL_YEAR..=MAX_CLINICAL_YEAR).contains(&year) || !(1..=12).contains(&month) {
        return Err(ApiError::validation(
            "Kỳ tháng (period_ym) phải nằm trong 2000-01 đến 2100-12.",
        ));
    }
    let first = NaiveDate::from_ymd_opt(year, month, 1)
        .ok_or_else(|| ApiError::validation("Kỳ tháng (period_ym) không hợp lệ."))?;
    let next_month = if month == 12 {
        NaiveDate::from_ymd_opt(year + 1, 1, 1)
    } else {
        NaiveDate::from_ymd_opt(year, month + 1, 1)
    }
    .ok_or_else(|| ApiError::validation("Kỳ tháng (period_ym) không hợp lệ."))?;
    let last = next_month
        .pred_opt()
        .ok_or_else(|| ApiError::validation("Kỳ tháng (period_ym) không hợp lệ."))?;
    Ok((first, last))
}

fn validate_clean_text(
    raw: &str,
    label: &str,
    min_chars: usize,
    max_chars: usize,
) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len < min_chars || len > max_chars {
        return Err(ApiError::validation(format!(
            "{label} phải có từ {min_chars} đến {max_chars} ký tự."
        )));
    }
    if trimmed
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(ApiError::validation(format!(
            "{label} chứa ký tự điều khiển không hợp lệ."
        )));
    }
    ensure_capa_zero_pii_text(trimmed)?;
    Ok(trimmed.to_owned())
}

fn validate_single_line_text(
    raw: &str,
    label: &str,
    min_chars: usize,
    max_chars: usize,
) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    let len = trimmed.chars().count();
    if len < min_chars || len > max_chars {
        return Err(ApiError::validation(format!(
            "{label} phải có từ {min_chars} đến {max_chars} ký tự."
        )));
    }
    if trimmed.chars().any(char::is_control) {
        return Err(ApiError::validation(format!(
            "{label} không được chứa ký tự điều khiển hoặc xuống dòng."
        )));
    }
    ensure_capa_zero_pii_text(trimmed)?;
    Ok(trimmed.to_owned())
}

async fn begin<'a>(state: &'a AppState, ctx: &TenantContext) -> Result<TenantTx<'a>, ApiError> {
    ensure_lab_read_access(ctx)?;
    let mut tx = TenantTx::begin(&state.db, ctx).await?;
    ensure_module_enabled(&mut tx, ctx, "MOD-003").await?;
    Ok(tx)
}

async fn begin_read<'a>(
    state: &'a AppState,
    ctx: &TenantContext,
) -> Result<TenantTx<'a>, ApiError> {
    ensure_lab_read_access(ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, ctx).await?;
    ensure_module_enabled(&mut tx, ctx, "MOD-003").await?;
    Ok(tx)
}

fn require_manage(ctx: &TenantContext) -> Result<(), ApiError> {
    require_write(ctx)?;
    match ctx.role {
        RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::Qa | RoleCode::TruongKhoa => Ok(()),
        _ => Err(ApiError::forbidden()),
    }
}

fn database_error(error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db) = &error {
        match db.code().as_deref() {
            Some("P0001")
                if db.message() == "Ky IQC da khoa"
                    || db.message().starts_with("Khong duoc doi khoa") =>
            {
                return locked();
            }
            Some("P0001") if db.message().starts_with("Khong duoc tat lich IQC") => {
                return ApiError::conflict("Không thể tắt lịch IQC khi đang bật Hard-Lock.");
            }
            Some("42501") if db.message().starts_with("Diem IQC thuoc ky thang da khoa") => {
                return locked();
            }
            Some("42501") if db.message().starts_with("Moc CLSI C24") => {
                return ApiError::conflict("Mốc IQC đã có điểm sử dụng ngoài khoảng hiệu lực mới.");
            }
            Some("42501") => {
                tracing::warn!(%error, "MOD-003 IQC database operation rejected (42501)");
                return ApiError::forbidden();
            }
            Some("23505" | "40P01" | "40001") => {
                tracing::warn!(%error, "MOD-003 IQC database conflict/serialization retry");
                return ApiError::conflict("Dữ liệu IQC vừa thay đổi. Vui lòng tải lại.");
            }
            Some("23503" | "23514") => {
                return ApiError::validation(
                    "Dữ liệu IQC không hợp lệ theo ràng buộc toàn vẹn cơ sở dữ liệu.",
                );
            }
            _ => {}
        }
    }
    tracing::error!(%error, "MOD-003 IQC database operation failed");
    ApiError::database_unavailable()
}

fn locked() -> ApiError {
    ApiError::record_locked("Kỳ nội kiểm IQC đã chốt sổ.")
}

fn run_not_found() -> ApiError {
    ApiError::not_found("Không tìm thấy điểm IQC.")
}

async fn lock_operations(tx: &mut TenantTx<'_>) -> Result<(), ApiError> {
    sqlx::query("SELECT app.lock_iqc_operations($1)")
        .bind(tx.tenant_id())
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
    Ok(())
}

async fn audit_with_risk(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    action: &str,
    is_high_risk: bool,
    reason: Option<String>,
    before_json: Option<Value>,
    after_json: Value,
) -> Result<(), ApiError> {
    append_audit_log(
        tx,
        &AuditRecordInput {
            module_code: "MOD-003".into(),
            action: action.into(),
            is_high_risk,
            before_json,
            after_json: Some(after_json),
            reason,
            ip_addr: extract_client_ip(headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    Ok(())
}

async fn audit(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    action: &str,
    before_json: Option<Value>,
    after_json: Value,
) -> Result<(), ApiError> {
    audit_with_risk(tx, headers, action, false, None, before_json, after_json).await
}

/// Route tương thích Gói 1A. Luồng nhập Tab 1 dùng batch với review_key bắt buộc.
async fn record_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<RecordRun>,
) -> Result<(StatusCode, ApiResponse<RunResult>), ApiError> {
    let mut results = record_runs(&state, &ctx, &headers, vec![req], false).await?;
    let result = results.pop().ok_or_else(ApiError::internal)?;
    Ok((StatusCode::CREATED, ApiResponse::ok(result)))
}

async fn preview_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<RecordRun>,
) -> Result<ApiResponse<RunResult>, ApiError> {
    require_write(&ctx)?;
    let run = PreparedRun::new(req, Utc::now())?;
    let mut tx = begin_read(&state, &ctx).await?;
    let evaluated = evaluate_run(&mut tx, &run, false).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(evaluated.result))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Worklist {
    runs: Vec<RecordRun>,
}

fn prepare_worklist(runs: Vec<RecordRun>) -> Result<Vec<PreparedRun>, ApiError> {
    if !(1..=250).contains(&runs.len()) {
        return Err(ApiError::validation("Mỗi mẻ cần từ 1 đến 250 lượt IQC."));
    }
    let now = Utc::now();
    runs.into_iter()
        .map(|run| PreparedRun::new(run, now))
        .collect()
}

#[derive(Serialize)]
#[serde(untagged)]
enum PreviewRow {
    Graded { result: Box<RunResult> },
    Invalid { error: String },
}

async fn preview_worklist(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(req): Json<Worklist>,
) -> Result<ApiResponse<Vec<PreviewRow>>, ApiError> {
    require_write(&ctx)?;
    let runs = prepare_worklist(req.runs)?;
    let mut tx = begin_read(&state, &ctx).await?;
    let mut items = Vec::with_capacity(runs.len());
    let mut streams = HashSet::new();
    for run in &runs {
        let result = evaluate_run(&mut tx, run, false)
            .await
            .and_then(|evaluated| {
                register_streams(&mut streams, &evaluated.chains)?;
                Ok(evaluated.result)
            });
        items.push(match result {
            Ok(result) => PreviewRow::Graded {
                result: Box::new(result),
            },
            Err(error) if matches!(error.status, 404 | 409 | 422 | 423) => PreviewRow::Invalid {
                error: error.detail,
            },
            Err(error) => return Err(error),
        });
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(items))
}

async fn record_worklist(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<Worklist>,
) -> Result<(StatusCode, ApiResponse<Vec<RunResult>>), ApiError> {
    let results = record_runs(&state, &ctx, &headers, req.runs, true).await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(results)))
}

async fn record_runs(
    state: &AppState,
    ctx: &TenantContext,
    headers: &HeaderMap,
    requests: Vec<RecordRun>,
    require_review: bool,
) -> Result<Vec<RunResult>, ApiError> {
    require_write(ctx)?;
    let runs = prepare_worklist(requests)?;
    let mut tx = begin(state, ctx).await?;
    lock_operations(&mut tx).await?;
    let mut ids: Vec<_> = runs
        .iter()
        .flat_map(|run| run.ids.iter().copied())
        .collect();
    ids.sort_unstable();
    ids.dedup();
    lock_chain_rows(&mut tx, &ids).await?;
    let mut results = Vec::with_capacity(runs.len());
    let mut streams = HashSet::new();
    for run in &runs {
        let evaluated = evaluate_run(&mut tx, run, true).await?;
        register_streams(&mut streams, &evaluated.chains)?;
        ensure_review(run, &evaluated.result, require_review)?;
        persist_run(&mut tx, headers, run, &evaluated).await?;
        results.push(evaluated.result);
    }
    tx.commit().await?;
    Ok(results)
}

type LevelStream = (Uuid, Uuid, Option<String>, i16);

fn register_streams(streams: &mut HashSet<LevelStream>, chains: &[Chain]) -> Result<(), ApiError> {
    let keys = chains.iter().map(|chain| {
        (
            chain.equipment_id,
            chain.test_id,
            chain.method_name.clone(),
            chain.level_no,
        )
    });
    if keys.clone().any(|key| streams.contains(&key)) {
        return Err(ApiError::validation(
            "Một mẻ không thể lặp cùng máy, xét nghiệm, phương pháp và mức.",
        ));
    }
    streams.extend(keys);
    Ok(())
}

struct PreparedRun {
    req: RecordRun,
    measured_at: DateTime<Utc>,
    day: NaiveDate,
    ids: Vec<Uuid>,
}

impl PreparedRun {
    fn new(req: RecordRun, now: DateTime<Utc>) -> Result<Self, ApiError> {
        let measured_at = req.measured_at.unwrap_or(now);
        let measured_at = DateTime::from_timestamp_micros(measured_at.timestamp_micros())
            .filter(|t| *t <= now)
            .ok_or_else(|| {
                ApiError::validation("Thời điểm chạy IQC không hợp lệ hoặc ở tương lai.")
            })?;
        let day = (measured_at + Duration::hours(7)).date_naive();
        validate_clinical_date(day)?;
        let mut ids: Vec<_> = req.points.iter().map(|p| p.chain_id).collect();
        ids.sort_unstable();
        ids.dedup();
        if !(1..=3).contains(&ids.len()) || ids.len() != req.points.len() {
            return Err(ApiError::validation(
                "Mỗi lượt cần từ 1 đến 3 chuỗi IQC khác nhau.",
            ));
        }
        Ok(Self {
            req,
            measured_at,
            day,
            ids,
        })
    }
}

struct EvaluatedRun {
    chains: Vec<Chain>,
    result: RunResult,
}

async fn evaluate_run(
    tx: &mut TenantTx<'_>,
    run: &PreparedRun,
    lock_targets: bool,
) -> Result<EvaluatedRun, ApiError> {
    if lock_targets {
        lock_effective_limits(tx, &run.ids, run.day).await?;
    }
    let chains = active_chains(tx, run.day, None, None, None, Some(&run.ids)).await?;
    validate_batch(&chains, run.ids.len())?;

    let mut points = Vec::with_capacity(chains.len());
    for chain in &chains {
        let target = chain.target.as_ref().ok_or_else(|| {
            ApiError::conflict("Chuỗi IQC chưa có mục tiêu hiệu lực tại ngày chạy.")
        })?;
        check_write_date(tx, chain, run.measured_at).await?;
        let input = run
            .req
            .points
            .iter()
            .find(|p| p.chain_id == chain.id)
            .ok_or_else(ApiError::internal)?;
        points.push(grade(tx, chain, target, run.measured_at, input).await?);
    }
    if run.req.across_level {
        grade_across_levels(&mut points);
    }

    let review_payload = json!({
        "tenant": tx.tenant_id(), "measured_at": run.measured_at,
        "source": run.req.source.code(), "across_level": run.req.across_level,
        "staging_origin": run.req.staging_origin,
        "points": chains.iter().zip(&points).map(|(chain, point)| json!({
            "equipment_id": chain.equipment_id, "test_id": chain.test_id,
            "qc_lot_id": chain.qc_lot_id, "level_no": chain.level_no, "method_name": chain.method_name,
            "across_level_enabled": chain.across_level_enabled,
            "reset_on_lot_change": chain.reset_on_lot_change,
            "auto_sigma_mode": chain.auto_sigma_mode,
            "evaluation": point.review_payload(),
        })).collect::<Vec<_>>(),
    });
    let result = RunResult {
        batch_id: Uuid::new_v4(),
        status: points
            .iter()
            .map(GradedPoint::status)
            .max()
            .unwrap_or(Status::Pass),
        measured_at: run.measured_at,
        review_key: hex::encode(Sha256::digest(review_payload.to_string())),
        points,
    };
    Ok(EvaluatedRun { chains, result })
}

fn ensure_review(run: &PreparedRun, result: &RunResult, required: bool) -> Result<(), ApiError> {
    match run.req.review_key.as_deref() {
        Some(key) if key == result.review_key => Ok(()),
        None if !required => Ok(()),
        _ => Err(ApiError::conflict(
            "Đánh giá IQC đã thay đổi hoặc chưa được xác nhận. Hãy kiểm tra lại trước khi lưu.",
        )),
    }
}

async fn persist_run(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    run: &PreparedRun,
    evaluated: &EvaluatedRun,
) -> Result<(), ApiError> {
    let EvaluatedRun { chains, result } = evaluated;
    for (chain, point) in chains.iter().zip(&result.points) {
        save_point(tx, chain, point, result, &run.req.source).await?;
        schedule_lock::maybe_auto_lock_on_reject(tx, headers, chain, point).await?;
    }
    let policies: Vec<_> = chains
        .iter()
        .zip(&result.points)
        .map(|(chain, point)| {
            json!({
                "chain_id": chain.id,
                "enabled_rules": point.enabled_rules(),
                "across_level_enabled": chain.across_level_enabled,
                "reset_on_lot_change": chain.reset_on_lot_change,
                "auto_sigma_mode": chain.auto_sigma_mode,
            })
        })
        .collect();
    let first = chains.first().ok_or_else(ApiError::internal)?;
    audit(
        tx,
        headers,
        "IQC_RECORD_RUN",
        None,
        json!({
            "run": result, "source": run.req.source.code(),
            "equipment_id": first.equipment_id, "test_id": first.test_id,
            "across_level_requested": run.req.across_level,
        "staging_origin": run.req.staging_origin,
            "evaluation_policies": policies,
        }),
    )
    .await
}

async fn lock_chain_rows(tx: &mut TenantTx<'_>, ids: &[Uuid]) -> Result<(), ApiError> {
    sqlx::query(
        "SELECT c.id FROM public.iqc_chains c
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.equipment e ON (e.tenant_id, e.id) = (c.tenant_id, c.equipment_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE c.tenant_id = $1 AND c.id = ANY($2)
         ORDER BY c.id FOR UPDATE OF c FOR SHARE OF t, e, l",
    )
    .bind(tx.tenant_id())
    .bind(ids)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    // Cấu hình Westgard hiện hữu có thể được sửa độc lập với dòng chuỗi.
    // Giữ cấu hình mà đánh giá đã đọc cho tới khi hoàn thành giao dịch lưu.
    sqlx::query(
        "SELECT id FROM public.iqc_westgard_configs
         WHERE tenant_id = $1 AND chain_id = ANY($2)
         ORDER BY chain_id FOR SHARE",
    )
    .bind(tx.tenant_id())
    .bind(ids)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    Ok(())
}

async fn lock_effective_limits(
    tx: &mut TenantTx<'_>,
    ids: &[Uuid],
    day: NaiveDate,
) -> Result<(), ApiError> {
    sqlx::query(
        "SELECT id FROM public.iqc_control_limits
         WHERE tenant_id = $1 AND chain_id = ANY($2) AND effective_from <= $3
           AND (effective_to IS NULL OR effective_to >= $3)
         ORDER BY id FOR SHARE",
    )
    .bind(tx.tenant_id())
    .bind(ids)
    .bind(day)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    Ok(())
}

fn validate_batch(chains: &[Chain], count: usize) -> Result<(), ApiError> {
    if chains.len() != count {
        return Err(ApiError::not_found(
            "Không tìm thấy chuỗi IQC đang hiệu lực cho ngày chạy.",
        ));
    }
    let Some(first) = chains.first() else {
        return Err(ApiError::validation(
            "Mỗi lượt cần từ 1 đến 3 chuỗi IQC khác nhau.",
        ));
    };
    let mut seen_levels = HashSet::with_capacity(chains.len());
    if chains.iter().any(|c| {
        c.equipment_id != first.equipment_id
            || c.test_id != first.test_id
            || c.method_name != first.method_name
            || !seen_levels.insert(c.level_no)
    }) {
        return Err(ApiError::validation(
            "Các điểm cùng lượt phải dùng cùng máy, xét nghiệm và phương pháp, với các mức khác nhau.",
        ));
    }
    Ok(())
}

async fn check_write_date(
    tx: &mut TenantTx<'_>,
    chain: &Chain,
    measured_at: DateTime<Utc>,
) -> Result<(), ApiError> {
    ensure_period_open(tx, chain.id, measured_at).await?;
    // Chặn chen ngược thời gian làm sai lệch quyết định Westgard đã ban hành.
    // Khi `reset_on_lot_change = true`, cho phép chạy song song hai lô (EP26-A crossover)
    // miễn không chen trước chuỗi nối tiếp (`reset_on_lot_change = false`) cùng luồng.
    let out_of_order: bool = sqlx::query_scalar(
        "SELECT EXISTS (
            SELECT 1 FROM public.iqc_runs r
            JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (r.tenant_id, r.chain_id)
            LEFT JOIN public.iqc_westgard_configs w
              ON (w.tenant_id, w.chain_id) = (r.tenant_id, r.chain_id)
            WHERE r.tenant_id = $1 AND r.equipment_id = $2 AND r.test_id = $3
              AND r.level_no = $4 AND c.method_name IS NOT DISTINCT FROM $5
              AND r.measured_at >= $6
              AND (NOT $8 OR r.chain_id = $7 OR NOT coalesce(w.reset_on_lot_change, true))
        )",
    )
    .bind(tx.tenant_id())
    .bind(chain.equipment_id)
    .bind(chain.test_id)
    .bind(chain.level_no)
    .bind(&chain.method_name)
    .bind(measured_at)
    .bind(chain.id)
    .bind(chain.reset_on_lot_change)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if out_of_order {
        return Err(ApiError::conflict(
            "Đã có điểm IQC cùng mức ở thời điểm này hoặc sau đó.",
        ));
    }
    Ok(())
}

async fn ensure_period_open(
    tx: &mut TenantTx<'_>,
    chain_id: Uuid,
    measured_at: DateTime<Utc>,
) -> Result<(), ApiError> {
    let is_locked: bool = sqlx::query_scalar("SELECT app.iqc_period_is_locked($1, $2, $3)")
        .bind(tx.tenant_id())
        .bind(chain_id)
        .bind(measured_at)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
    if is_locked {
        return Err(locked());
    }
    Ok(())
}

async fn save_point(
    tx: &mut TenantTx<'_>,
    chain: &Chain,
    point: &GradedPoint,
    result: &RunResult,
    source: &Source,
) -> Result<(), ApiError> {
    let tenant_id = tx.tenant_id();
    let actor_id = tx.user_id();
    let mut rules: Vec<_> = point
        .violations
        .iter()
        .map(|v| v.rule_code)
        .filter(|&code| code != "STEP_TARGET")
        .collect();
    rules.sort_unstable();
    rules.dedup();
    sqlx::query(
        "INSERT INTO public.iqc_runs (
          id, tenant_id, batch_id, equipment_id, test_id, qc_lot_id, chain_id, control_limit_id,
          level_no, value, qual_value, z_score, westgard_rules, status, source, measured_at, actor_id
         ) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17)",
    )
    .bind(point.id)
    .bind(tenant_id)
    .bind(result.batch_id)
    .bind(chain.equipment_id)
    .bind(chain.test_id)
    .bind(chain.qc_lot_id)
    .bind(chain.id)
    .bind(point.target.id)
    .bind(chain.level_no)
    .bind(point.value)
    .bind(&point.qual_value)
    .bind(point.z_score)
    .bind(rules)
    .bind(point.status().code())
    .bind(source.code())
    .bind(result.measured_at)
    .bind(actor_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    for violation in &point.violations {
        sqlx::query(
            "INSERT INTO public.iqc_violations
              (id, tenant_id, run_id, chain_id, rule_code, severity, scope)
             VALUES ($1,$2,$3,$4,$5,$6,$7)",
        )
        .bind(violation.id)
        .bind(tenant_id)
        .bind(point.id)
        .bind(chain.id)
        .bind(violation.rule_code)
        .bind(violation.severity.code())
        .bind(violation.scope)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
    }
    Ok(())
}

async fn create_step_target(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<CreateStepTarget>,
) -> Result<(StatusCode, ApiResponse<Target>), ApiError> {
    require_manage(&ctx)?;
    validate_clinical_date(req.effective_from)?;
    if let Some(end) = req.effective_to {
        validate_clinical_date(end)?;
        if end < req.effective_from {
            return Err(ApiError::validation(
                "Khoảng hiệu lực của mục tiêu không hợp lệ.",
            ));
        }
    }

    let step_target: StepTarget = req.target.into();
    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    lock_chain_rows(&mut tx, &[chain_id]).await?;
    let tenant = tx.tenant_id();
    let data_type: String = sqlx::query_scalar(
        "SELECT t.data_type FROM public.iqc_chains c
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         WHERE c.tenant_id = $1 AND c.id = $2 AND NOT c.is_deleted",
    )
    .bind(tenant)
    .bind(chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC."))?;
    step_target.validate(&data_type)?;

    let superseded: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.iqc_control_limits
         WHERE tenant_id = $1 AND chain_id = $2 AND effective_from < $3
           AND effective_to IS NULL AND step_target IS NOT NULL
         ORDER BY effective_from DESC LIMIT 1 FOR UPDATE",
    )
    .bind(tenant)
    .bind(chain_id)
    .bind(req.effective_from)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let overlaps: bool = sqlx::query_scalar(
        "SELECT EXISTS (
           SELECT 1 FROM public.iqc_control_limits
           WHERE tenant_id = $1 AND chain_id = $2
             AND daterange(effective_from, effective_to, '[]') && daterange($3, $4, '[]')
             AND id IS DISTINCT FROM $5
         )",
    )
    .bind(tenant)
    .bind(chain_id)
    .bind(req.effective_from)
    .bind(req.effective_to)
    .bind(superseded)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if overlaps {
        return Err(ApiError::conflict(
            "Khoảng hiệu lực chồng lấn mục tiêu IQC đã có.",
        ));
    }
    let target = Target {
        id: Uuid::new_v4(),
        effective_from: req.effective_from,
        effective_to: req.effective_to,
        target_mean: None,
        target_sd: None,
        tea_percent: None,
        step_target: Some(step_target),
    };
    sqlx::query(
        "INSERT INTO public.iqc_control_limits
         (id, tenant_id, chain_id, effective_from, effective_to, step_target, created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7)",
    )
    .bind(target.id)
    .bind(tenant)
    .bind(chain_id)
    .bind(target.effective_from)
    .bind(target.effective_to)
    .bind(DbJson(&target.step_target))
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    if let Some(prior_id) = superseded {
        sqlx::query(
            "UPDATE public.iqc_control_limits
             SET effective_to = $3::date - 1, superseded_by_id = $4, updated_at = now()
             WHERE tenant_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(prior_id)
        .bind(target.effective_from)
        .bind(target.id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
    }
    audit(
        &mut tx,
        &headers,
        "IQC_CREATE_STEP_TARGET",
        superseded.map(|id| json!({ "id": id, "effective_to": null })),
        json!({
            "chain_id": chain_id, "target": target, "superseded_id": superseded,
        }),
    )
    .await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(target)))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CorrectiveNote {
    corrective_note: String,
}

async fn update_note(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<CorrectiveNote>,
) -> Result<ApiResponse<UpdateNoteResponse>, ApiError> {
    require_manage(&ctx)?;
    let note = req.corrective_note.trim();
    if note.is_empty() || note.chars().count() > MAX_NOTE_CHARS {
        return Err(ApiError::validation(
            "Ghi chú xử lý phải có từ 1 đến 1000 ký tự.",
        ));
    }
    if note
        .chars()
        .any(|c| c.is_control() && !matches!(c, '\n' | '\r' | '\t'))
    {
        return Err(ApiError::validation(
            "Ghi chú xử lý chứa ký tự điều khiển không hợp lệ.",
        ));
    }
    ensure_capa_zero_pii_text(note)?;
    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant = tx.tenant_id();
    let (chain_id, measured_at, month_locked_at, current): (
        Uuid,
        DateTime<Utc>,
        Option<DateTime<Utc>>,
        Option<String>,
    ) = sqlx::query_as(
        "SELECT chain_id, measured_at, month_locked_at, corrective_note
         FROM public.iqc_runs WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    )
    .bind(tenant)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .ok_or_else(run_not_found)?;
    if month_locked_at.is_some() {
        return Err(locked());
    }
    ensure_period_open(&mut tx, chain_id, measured_at).await?;
    sqlx::query(
        "UPDATE public.iqc_runs SET corrective_note = $3, updated_at = now()
         WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tenant)
    .bind(id)
    .bind(note)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let response = UpdateNoteResponse {
        id,
        corrective_note: note.to_owned(),
    };
    audit(
        &mut tx,
        &headers,
        "IQC_UPDATE_NOTE",
        Some(json!({
            "id": id, "corrective_note": current,
        })),
        json!({
            "id": response.id, "corrective_note": response.corrective_note,
        }),
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(response))
}

#[derive(Serialize)]
struct CapaLink {
    id: Uuid,
    ticket_code: String,
    iqc_batch_id: Uuid,
}

type ViolationFindingRow = (
    Uuid,
    Uuid,
    Option<Uuid>,
    String,
    String,
    Uuid,
    i16,
    Uuid,
    DateTime<Utc>,
    Option<DateTime<Utc>>,
);

async fn capa_from_point(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<(StatusCode, ApiResponse<CapaLink>), ApiError> {
    create_capa(&state, &ctx, &headers, id, false).await
}

async fn capa_from_violation(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
) -> Result<(StatusCode, ApiResponse<CapaLink>), ApiError> {
    create_capa(&state, &ctx, &headers, id, true).await
}

async fn create_capa(
    state: &AppState,
    ctx: &TenantContext,
    headers: &HeaderMap,
    id: Uuid,
    by_violation: bool,
) -> Result<(StatusCode, ApiResponse<CapaLink>), ApiError> {
    require_write(ctx)?;
    let mut tx = begin(state, ctx).await?;
    ensure_capa_enabled(&mut tx, ctx).await?;
    lock_operations(&mut tx).await?;
    let tenant = tx.tenant_id();

    let run_id = if by_violation {
        sqlx::query_scalar(
            "SELECT run_id FROM public.iqc_violations WHERE tenant_id = $1 AND id = $2",
        )
        .bind(tenant)
        .bind(id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy vi phạm IQC."))?
    } else {
        id
    };

    let (batch, equipment, measured, department): (Option<Uuid>, Uuid, DateTime<Utc>, String) =
        sqlx::query_as(
            "SELECT r.batch_id, r.equipment_id, r.measured_at, t.department
             FROM public.iqc_runs r
             JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (r.tenant_id, r.test_id)
             WHERE r.tenant_id = $1 AND r.id = $2",
        )
        .bind(tenant)
        .bind(run_id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
        .ok_or_else(run_not_found)?;
    let batch_id = batch.unwrap_or(run_id);

    let findings: Vec<ViolationFindingRow> = if let Some(group_id) = batch {
        sqlx::query_as(
            "SELECT v.id, v.run_id, v.capa_ticket_id, v.rule_code, v.severity,
                    r.qc_lot_id, r.level_no, r.chain_id, r.measured_at, r.month_locked_at
             FROM public.iqc_violations v
             JOIN public.iqc_runs r ON (r.tenant_id, r.id) = (v.tenant_id, v.run_id)
             WHERE r.tenant_id = $1 AND r.batch_id = $2
             ORDER BY (v.severity = 'REJECT') DESC, r.level_no ASC, r.id ASC, v.id ASC",
        )
        .bind(tenant)
        .bind(group_id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
    } else {
        sqlx::query_as(
            "SELECT v.id, v.run_id, v.capa_ticket_id, v.rule_code, v.severity,
                    r.qc_lot_id, r.level_no, r.chain_id, r.measured_at, r.month_locked_at
             FROM public.iqc_violations v
             JOIN public.iqc_runs r ON (r.tenant_id, r.id) = (v.tenant_id, v.run_id)
             WHERE v.tenant_id = $1 AND v.run_id = $2
             ORDER BY (v.severity = 'REJECT') DESC, v.id ASC",
        )
        .bind(tenant)
        .bind(run_id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?
    };
    if findings.is_empty() {
        return Err(ApiError::conflict(
            "Lượt chạy này chưa có vi phạm IQC để chuyển SKPH.",
        ));
    }

    let existing_ticket: Option<(Uuid, String)> =
        if let Some(existing_id) = findings.iter().find_map(|entry| entry.2) {
            let ticket_code: String = sqlx::query_scalar(
                "SELECT ticket_code FROM public.capa_tickets WHERE tenant_id = $1 AND id = $2",
            )
            .bind(tenant)
            .bind(existing_id)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
            Some((existing_id, ticket_code))
        } else {
            sqlx::query_as(
                "SELECT id, ticket_code FROM public.capa_tickets
                 WHERE tenant_id = $1 AND source_type = 'IQC'
                   AND part_a_json->>'iqc_batch_id' = $2
                 LIMIT 1",
            )
            .bind(tenant)
            .bind(batch_id.to_string())
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?
        };

    if let Some((existing_id, ticket_code)) = existing_ticket {
        let unlinked_ids: Vec<Uuid> = findings
            .iter()
            .filter(|entry| entry.2.is_none())
            .map(|entry| entry.0)
            .collect();
        if !unlinked_ids.is_empty() {
            ensure_findings_period_open(&mut tx, &findings, true).await?;
            sqlx::query(
                "UPDATE public.iqc_violations SET capa_ticket_id = $3, updated_at = now()
                 WHERE tenant_id = $1 AND id = ANY($2) AND capa_ticket_id IS NULL",
            )
            .bind(tenant)
            .bind(&unlinked_ids)
            .bind(existing_id)
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
        }
        tx.commit().await?;
        return Ok((
            StatusCode::OK,
            ApiResponse::ok(CapaLink {
                id: existing_id,
                ticket_code,
                iqc_batch_id: batch_id,
            }),
        ));
    }

    ensure_findings_period_open(&mut tx, &findings, false).await?;

    let ticket_code = next_ticket_code(&mut tx, tenant).await?;
    let ticket = Uuid::new_v4();
    let violation_ids: Vec<Uuid> = findings.iter().map(|entry| entry.0).collect();
    let mut violating_run_ids: Vec<Uuid> = Vec::new();
    let mut violating_lot_ids: Vec<Uuid> = Vec::new();
    for entry in &findings {
        if !violating_run_ids.contains(&entry.1) {
            violating_run_ids.push(entry.1);
        }
        if !violating_lot_ids.contains(&entry.5) {
            violating_lot_ids.push(entry.5);
        }
    }
    let primary = findings.first().ok_or_else(ApiError::internal)?;
    let mut rule_codes: Vec<_> = findings.iter().map(|entry| &entry.3).collect();
    rule_codes.sort_unstable();
    rule_codes.dedup();
    let risk = if findings.iter().any(|entry| entry.4 == "REJECT") {
        "HIGH"
    } else {
        "MEDIUM"
    };
    let part_a = json!({
        "title": "Vi phạm nội kiểm IQC",
        "description": format!(
            "Lượt chạy IQC ghi nhận vi phạm {}.",
            rule_codes.into_iter().map(String::as_str).collect::<Vec<_>>().join(", ")
        ),
        "department": department,
        "sub_source": "ANALYTICAL",
        "equipment_id": equipment,
        "qc_lot_id": primary.5,
        "qc_lot_ids": violating_lot_ids,
        "occurred_at": measured,
        "iqc_batch_id": batch_id,
        "iqc_run_id": primary.1,
        "iqc_run_ids": violating_run_ids,
        "iqc_violation_ids": violation_ids,
    });
    ensure_capa_zero_pii_json(&part_a)?;
    sqlx::query(
        "INSERT INTO public.capa_tickets
          (id, tenant_id, ticket_code, source_type, source_ref_id, risk_level, part_a_json, created_by)
         VALUES ($1,$2,$3,'IQC',$4,$5,$6,$7)",
    )
    .bind(ticket)
    .bind(tenant)
    .bind(&ticket_code)
    .bind(batch_id)
    .bind(risk)
    .bind(&part_a)
    .bind(ctx.user_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    sqlx::query(
        "UPDATE public.iqc_violations SET capa_ticket_id = $3, updated_at = now()
         WHERE tenant_id = $1 AND id = ANY($2)",
    )
    .bind(tenant)
    .bind(&violation_ids)
    .bind(ticket)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    audit(
        &mut tx,
        headers,
        "IQC_CREATE_CAPA",
        None,
        json!({
            "ticket_id": ticket, "ticket_code": ticket_code, "risk_level": risk, "part_a": part_a,
        }),
    )
    .await?;
    tx.commit().await?;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(CapaLink {
            id: ticket,
            ticket_code,
            iqc_batch_id: batch_id,
        }),
    ))
}

async fn ensure_findings_period_open(
    tx: &mut TenantTx<'_>,
    findings: &[ViolationFindingRow],
    only_unlinked: bool,
) -> Result<(), ApiError> {
    let mut checked_chains = HashSet::new();
    for entry in findings {
        if only_unlinked && entry.2.is_some() {
            continue;
        }
        if entry.9.is_some() {
            return Err(locked());
        }
        if checked_chains.insert((entry.7, entry.8)) {
            ensure_period_open(tx, entry.7, entry.8).await?;
        }
    }
    Ok(())
}
