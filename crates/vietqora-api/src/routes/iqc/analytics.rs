//! Gói 2A — Thống kê chuyên sâu Tab 3 (`Six Sigma`, `CUSUM`, `Youden Plot`, `OPSpecs`).
//!
//! Mọi endpoint trong tệp này chỉ đọc (`TenantTx::begin_repeatable_read`), tái sử dụng
//! thuần toán học từ `vietqora-calc-engine`, tự động loại trừ điểm `is_excluded = true`
//! và `status = 'PENDING'`, tuyệt đối không trả về `NaN`/`Infinity`.

use std::collections::{BTreeMap, HashMap};

use axum::extract::{Extension, Query, State};
use chrono::{DateTime, Datelike, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::CalcError;
use vietqora_calc_engine::iqc::{
    bias, charts, cusum, descriptive, sigma, sigma_rules, total_error,
};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::routes::mod014_equipment::vietnam_today;
use crate::state::AppState;

use super::evaluation::rule_code;
use super::{
    begin_read, database_error, validate_clinical_date, validate_period_ym,
    validate_single_line_text,
};

const MAX_RANGE_DAYS: i64 = 366;
const DEFAULT_SERIES_LIMIT: i64 = 500;
const MAX_SERIES_LIMIT: i64 = 2000;

#[derive(Clone, Debug)]
pub(super) struct DateWindow {
    pub from: NaiveDate,
    pub to: NaiveDate,
    pub period_ym: Option<String>,
}

impl DateWindow {
    pub(super) fn start_utc(&self) -> DateTime<Utc> {
        self.from
            .and_hms_opt(0, 0, 0)
            .expect("valid midnight")
            .and_utc()
            - Duration::hours(7)
    }

    pub(super) fn end_exclusive_utc(&self) -> DateTime<Utc> {
        (self.to + Duration::days(1))
            .and_hms_opt(0, 0, 0)
            .expect("valid midnight")
            .and_utc()
            - Duration::hours(7)
    }
}

pub(super) fn resolve_date_window(
    period_ym: Option<&str>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
) -> Result<DateWindow, ApiError> {
    if let Some(period) = period_ym {
        if from.is_some() || to.is_some() {
            return Err(ApiError::validation(
                "Không truyền đồng thời period_ym và from/to.",
            ));
        }
        let trimmed = period.trim();
        let (first, last) = validate_period_ym(trimmed)?;
        return Ok(DateWindow {
            from: first,
            to: last,
            period_ym: Some(trimmed.to_owned()),
        });
    }

    if from.is_some() || to.is_some() {
        let end = to.unwrap_or_else(vietnam_today);
        let start = from.unwrap_or_else(|| end - Duration::days(29));
        validate_clinical_date(start)?;
        validate_clinical_date(end)?;
        if start > end {
            return Err(ApiError::validation(
                "Ngày bắt đầu không được lớn hơn ngày kết thúc.",
            ));
        }
        if (end - start).num_days() > MAX_RANGE_DAYS {
            return Err(ApiError::validation(
                "Khoảng thời gian thống kê tối đa là 366 ngày.",
            ));
        }
        return Ok(DateWindow {
            from: start,
            to: end,
            period_ym: None,
        });
    }

    let today = vietnam_today();
    let period = format!("{:04}-{:02}", today.year(), today.month());
    let (first, last) = validate_period_ym(&period)?;
    Ok(DateWindow {
        from: first,
        to: last,
        period_ym: Some(period),
    })
}

fn finite_opt(val: Option<f64>) -> Option<f64> {
    val.filter(|v| v.is_finite())
}

fn positive_finite_opt(val: Option<f64>) -> Option<f64> {
    val.filter(|v| v.is_finite() && *v > 0.0)
}

pub(super) fn sigma_tier_code(tier: sigma::SigmaTier) -> &'static str {
    match tier {
        sigma::SigmaTier::WorldClass => "WORLD_CLASS",
        sigma::SigmaTier::Excellent => "EXCELLENT",
        sigma::SigmaTier::Good => "GOOD",
        sigma::SigmaTier::Marginal => "MARGINAL",
        sigma::SigmaTier::Unacceptable => "UNACCEPTABLE",
    }
}

fn sigma_reason_message(code: &str) -> &'static str {
    match code {
        "NON_QUANTITATIVE" => "Chỉ số Six Sigma chỉ áp dụng cho xét nghiệm định lượng.",
        "INSUFFICIENT_DATA_N_LT_2" => {
            "Chưa đủ dữ liệu để tính độ lệch chuẩn (cần tối thiểu 2 điểm hợp lệ)."
        }
        "MISSING_TARGET_VALUE" => "Chuỗi IQC chưa có giá trị đích (Target Mean).",
        "ZERO_TARGET_VALUE" => "Giá trị đích (Target Mean) bằng 0 nên không thể tính Bias%.",
        "ZERO_OBSERVED_MEAN" => "Giá trị trung bình quan sát bằng 0 nên không thể tính CV%.",
        "ZERO_CV" => {
            "Hệ số biến thiên CV% bằng 0 (các điểm đo giống hệt nhau) nên không thể chia tính Sigma."
        }
        "MISSING_TEA" => "Xét nghiệm chưa khai báo sai số toàn phần cho phép (TEa%).",
        "NON_FINITE_RESULT" => "Kết quả Six Sigma vượt ngưỡng biểu diễn hữu hạn.",
        _ => "Không thể tính chỉ số Six Sigma từ bộ dữ liệu hiện tại.",
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct SigmaRecommendationDto {
    pub rules: Vec<String>,
    pub qc_levels_per_run: Option<(u8, u8)>,
    pub max_patient_samples_between_qc: Option<u32>,
    pub frequency_note: &'static str,
    pub confidence: sigma_rules::Confidence,
    pub method_inadequate: bool,
    pub missing_input: bool,
}

impl From<sigma_rules::Recommendation> for SigmaRecommendationDto {
    fn from(rec: sigma_rules::Recommendation) -> Self {
        Self {
            rules: rec
                .rules
                .into_iter()
                .map(|rule| rule_code(rule).to_owned())
                .collect(),
            qc_levels_per_run: rec.qc_levels_per_run,
            max_patient_samples_between_qc: rec.max_patient_samples_between_qc,
            frequency_note: rec.frequency_note,
            confidence: rec.confidence,
            method_inadequate: rec.method_inadequate,
            missing_input: rec.missing_input,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
pub(super) struct ChainSigmaMetrics {
    pub chain_id: Uuid,
    pub equipment_id: Uuid,
    pub equipment_name: String,
    pub test_id: Uuid,
    pub test_code: String,
    pub test_name: String,
    pub department: String,
    pub unit: Option<String>,
    pub qc_lot_id: Uuid,
    pub lot_number: String,
    pub level_no: i16,
    pub method_name: Option<String>,
    pub data_type: String,
    pub n: usize,
    pub n_excluded: usize,
    pub n_warning: usize,
    pub n_reject: usize,
    pub low_n_warning: bool,
    pub insufficient_data: bool,
    pub target_mean: Option<f64>,
    pub target_sd: Option<f64>,
    pub observed_mean: Option<f64>,
    pub observed_sd: Option<f64>,
    pub cv_percent: Option<f64>,
    pub bias_abs: Option<f64>,
    pub bias_percent: Option<f64>,
    pub tea_percent: Option<f64>,
    pub te_percent: Option<f64>,
    pub meets_tea: Option<bool>,
    pub sigma: Option<f64>,
    pub sigma_tier: Option<String>,
    pub sigma_reason: Option<String>,
    pub sigma_reason_message: Option<String>,
    pub recommendation: SigmaRecommendationDto,
}

#[derive(Clone, Debug)]
pub(super) struct ChainMetaRow {
    pub chain_id: Uuid,
    pub equipment_id: Uuid,
    pub equipment_name: String,
    pub test_id: Uuid,
    pub test_code: String,
    pub test_name: String,
    pub department: String,
    pub unit: Option<String>,
    pub qc_lot_id: Uuid,
    pub lot_number: String,
    pub level_no: i16,
    pub method_name: Option<String>,
    pub data_type: String,
    pub test_tea_percent: Option<f64>,
    pub default_target_mean: Option<f64>,
    pub default_target_sd: Option<f64>,
    pub default_limit_tea: Option<f64>,
}

#[derive(Clone, Debug)]
pub(super) struct AnalyticsRunSample {
    pub chain_id: Uuid,
    pub value: Option<f64>,
    pub z_score: Option<f64>,
    pub status: String,
    pub is_excluded: bool,
    pub limit_target_mean: Option<f64>,
    pub limit_target_sd: Option<f64>,
    pub limit_tea_percent: Option<f64>,
}

pub(super) fn calculate_chain_sigma_pure(
    chain: &ChainMetaRow,
    samples: &[AnalyticsRunSample],
) -> ChainSigmaMetrics {
    let mut values = Vec::with_capacity(samples.len());
    let mut n_excluded = 0usize;
    let mut n_warning = 0usize;
    let mut n_reject = 0usize;

    let mut latest_target_mean = finite_opt(chain.default_target_mean);
    let mut latest_target_sd = positive_finite_opt(chain.default_target_sd);
    let mut latest_limit_tea = positive_finite_opt(chain.default_limit_tea);

    for sample in samples {
        if sample.is_excluded {
            n_excluded += 1;
            continue;
        }
        if sample.status == "WARNING" {
            n_warning += 1;
        } else if sample.status == "REJECT" {
            n_reject += 1;
        }
        if let Some(v) = finite_opt(sample.value) {
            values.push(v);
            if let Some(tm) = finite_opt(sample.limit_target_mean) {
                latest_target_mean = Some(tm);
                latest_target_sd = positive_finite_opt(sample.limit_target_sd);
                latest_limit_tea = positive_finite_opt(sample.limit_tea_percent);
            }
        }
    }

    let tea_percent = latest_limit_tea.or_else(|| positive_finite_opt(chain.test_tea_percent));

    if chain.data_type != "QUANT" {
        let valid_count = samples.iter().filter(|s| !s.is_excluded).count();
        let reason = "NON_QUANTITATIVE";
        return ChainSigmaMetrics {
            chain_id: chain.chain_id,
            equipment_id: chain.equipment_id,
            equipment_name: chain.equipment_name.clone(),
            test_id: chain.test_id,
            test_code: chain.test_code.clone(),
            test_name: chain.test_name.clone(),
            department: chain.department.clone(),
            unit: chain.unit.clone(),
            qc_lot_id: chain.qc_lot_id,
            lot_number: chain.lot_number.clone(),
            level_no: chain.level_no,
            method_name: chain.method_name.clone(),
            data_type: chain.data_type.clone(),
            n: valid_count,
            n_excluded,
            n_warning,
            n_reject,
            low_n_warning: valid_count < descriptive::MIN_RECOMMENDED_N,
            insufficient_data: valid_count < 2,
            target_mean: None,
            target_sd: None,
            observed_mean: None,
            observed_sd: None,
            cv_percent: None,
            bias_abs: None,
            bias_percent: None,
            tea_percent: None,
            te_percent: None,
            meets_tea: None,
            sigma: None,
            sigma_tier: None,
            sigma_reason: Some(reason.to_owned()),
            sigma_reason_message: Some(sigma_reason_message(reason).to_owned()),
            recommendation: sigma_rules::recommend(None, valid_count).into(),
        };
    }

    let desc = descriptive::describe(&values);
    let observed_mean = finite_opt(desc.mean);
    let observed_sd = finite_opt(desc.sd);
    let cv_percent = finite_opt(desc.cv_pct);

    let (bias_abs, bias_percent) = match (observed_mean, latest_target_mean) {
        (Some(mean_obs), Some(tv)) => match bias::bias(mean_obs, Some(tv)) {
            Ok(b) => (finite_opt(Some(b.bias_abs)), finite_opt(b.bias_pct)),
            Err(_) => (None, None),
        },
        _ => (None, None),
    };

    let (te_percent, meets_tea) = match (bias_percent, cv_percent) {
        (Some(bp), Some(cv)) => {
            match total_error::total_error(bp, cv, total_error::DEFAULT_Z, tea_percent) {
                Ok(te) => (finite_opt(Some(te.te_pct)), te.meets_tea),
                Err(_) => (None, None),
            }
        }
        _ => (None, None),
    };

    let (sigma_val, sigma_tier, sigma_reason): (Option<f64>, Option<String>, Option<&'static str>) =
        if desc.n < 2 {
            (None, None, Some("INSUFFICIENT_DATA_N_LT_2"))
        } else if latest_target_mean.is_none() {
            (None, None, Some("MISSING_TARGET_VALUE"))
        } else if bias_percent.is_none() {
            (None, None, Some("ZERO_TARGET_VALUE"))
        } else if observed_mean == Some(0.0) {
            (None, None, Some("ZERO_OBSERVED_MEAN"))
        } else {
            let bp = bias_percent.unwrap_or(0.0);
            match sigma::sigma_metric(tea_percent, bp, cv_percent) {
                Ok(metric) if metric.sigma.is_finite() => (
                    Some(metric.sigma),
                    Some(sigma_tier_code(metric.tier).to_owned()),
                    None,
                ),
                Ok(_) => (None, None, Some("NON_FINITE_RESULT")),
                Err(CalcError::ZeroOrMissingCv) => (None, None, Some("ZERO_CV")),
                Err(CalcError::MissingTea) => (None, None, Some("MISSING_TEA")),
                Err(_) => (None, None, Some("CALCULATION_ERROR")),
            }
        };

    let recommendation = sigma_rules::recommend(sigma_val, desc.n).into();

    ChainSigmaMetrics {
        chain_id: chain.chain_id,
        equipment_id: chain.equipment_id,
        equipment_name: chain.equipment_name.clone(),
        test_id: chain.test_id,
        test_code: chain.test_code.clone(),
        test_name: chain.test_name.clone(),
        department: chain.department.clone(),
        unit: chain.unit.clone(),
        qc_lot_id: chain.qc_lot_id,
        lot_number: chain.lot_number.clone(),
        level_no: chain.level_no,
        method_name: chain.method_name.clone(),
        data_type: chain.data_type.clone(),
        n: desc.n,
        n_excluded,
        n_warning,
        n_reject,
        low_n_warning: desc.low_n_warning,
        insufficient_data: desc.insufficient_data,
        target_mean: latest_target_mean,
        target_sd: latest_target_sd,
        observed_mean,
        observed_sd,
        cv_percent,
        bias_abs,
        bias_percent,
        tea_percent,
        te_percent,
        meets_tea,
        sigma: sigma_val,
        sigma_tier,
        sigma_reason: sigma_reason.map(str::to_owned),
        sigma_reason_message: sigma_reason.map(|code| sigma_reason_message(code).to_owned()),
        recommendation,
    }
}

pub(super) async fn ensure_entity_exists(
    tx: &mut TenantTx<'_>,
    table: &str,
    id: Uuid,
    not_found_msg: &str,
) -> Result<(), ApiError> {
    let sql = match table {
        "equipment" => {
            "SELECT EXISTS(SELECT 1 FROM public.equipment WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)"
        }
        "test_catalogs" => {
            "SELECT EXISTS(SELECT 1 FROM public.test_catalogs WHERE tenant_id = $1 AND id = $2)"
        }
        "qc_lots" => {
            "SELECT EXISTS(SELECT 1 FROM public.qc_lots WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)"
        }
        "iqc_chains" => {
            "SELECT EXISTS(SELECT 1 FROM public.iqc_chains WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted)"
        }
        "iqc_aliquot_batches" => {
            "SELECT EXISTS(SELECT 1 FROM public.iqc_aliquot_batches WHERE tenant_id = $1 AND id = $2)"
        }
        _ => return Err(ApiError::internal()),
    };
    let exists: bool = sqlx::query_scalar(sql)
        .bind(tx.tenant_id())
        .bind(id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
    if !exists {
        return Err(ApiError::not_found(not_found_msg));
    }
    Ok(())
}

#[allow(clippy::too_many_arguments)]
pub(super) async fn load_chain_sigma_metrics(
    tx: &mut TenantTx<'_>,
    window: &DateWindow,
    department: Option<&str>,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    chain_id: Option<Uuid>,
    include_non_quant: bool,
) -> Result<(Vec<ChainSigmaMetrics>, HashMap<Uuid, Vec<f64>>), ApiError> {
    let start_utc = window.start_utc();
    let end_utc = window.end_exclusive_utc();
    let tenant_id = tx.tenant_id();

    let rows = sqlx::query(
        "SELECT c.id AS chain_id, c.equipment_id, e.name AS equipment_name,
                c.test_id, t.code AS test_code, t.name AS test_name,
                t.department, t.unit, c.qc_lot_id, l.lot_number,
                c.level_no, c.method_name, t.data_type, t.tea_percent AS test_tea_percent,
                lim.target_mean AS default_target_mean,
                lim.target_sd AS default_target_sd,
                lim.tea_percent AS default_limit_tea
         FROM public.iqc_chains c
         JOIN public.equipment e ON (e.tenant_id, e.id) = (c.tenant_id, c.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         LEFT JOIN LATERAL (
           SELECT m.target_mean, m.target_sd, m.tea_percent
           FROM public.iqc_control_limits m
           WHERE (m.tenant_id, m.chain_id) = (c.tenant_id, c.id)
             AND m.step_target IS NULL
             AND m.effective_from <= $2
           ORDER BY (m.effective_to IS NULL OR m.effective_to >= $2) DESC,
                    m.effective_from DESC, m.created_at DESC, m.id DESC
           LIMIT 1
         ) lim ON true
         WHERE c.tenant_id = $1
           AND NOT c.is_deleted
           AND ($3::text IS NULL OR t.department = $3 OR l.department = $3)
           AND ($4::uuid IS NULL OR c.equipment_id = $4)
           AND ($5::uuid IS NULL OR c.test_id = $5)
           AND ($6::uuid IS NULL OR c.qc_lot_id = $6)
           AND ($7::uuid IS NULL OR c.id = $7)
           AND ($8::bool OR t.data_type = 'QUANT')
         ORDER BY e.name ASC, t.code ASC, c.level_no ASC, l.lot_number ASC, c.id ASC",
    )
    .bind(tenant_id)
    .bind(window.to)
    .bind(department)
    .bind(equipment_id)
    .bind(test_id)
    .bind(qc_lot_id)
    .bind(chain_id)
    .bind(include_non_quant)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let chains: Vec<ChainMetaRow> = rows
        .into_iter()
        .map(|row| ChainMetaRow {
            chain_id: row.get("chain_id"),
            equipment_id: row.get("equipment_id"),
            equipment_name: row.get("equipment_name"),
            test_id: row.get("test_id"),
            test_code: row.get("test_code"),
            test_name: row.get("test_name"),
            department: row.get("department"),
            unit: row.get("unit"),
            qc_lot_id: row.get("qc_lot_id"),
            lot_number: row.get("lot_number"),
            level_no: row.get("level_no"),
            method_name: row.get("method_name"),
            data_type: row.get("data_type"),
            test_tea_percent: row.get("test_tea_percent"),
            default_target_mean: row.get("default_target_mean"),
            default_target_sd: row.get("default_target_sd"),
            default_limit_tea: row.get("default_limit_tea"),
        })
        .collect();

    if chains.is_empty() {
        return Ok((Vec::new(), HashMap::new()));
    }

    let chain_ids: Vec<Uuid> = chains.iter().map(|c| c.chain_id).collect();
    let run_rows = sqlx::query(
        "SELECT r.chain_id, r.value, r.z_score, r.status, r.is_excluded,
                m.target_mean AS limit_target_mean,
                m.target_sd AS limit_target_sd,
                m.tea_percent AS limit_tea_percent
         FROM public.iqc_runs r
         LEFT JOIN public.iqc_control_limits m
           ON (m.tenant_id, m.id) = (r.tenant_id, r.control_limit_id)
         WHERE r.tenant_id = $1
           AND r.chain_id = ANY($2)
           AND r.status <> 'PENDING'
           AND r.measured_at >= $3
           AND r.measured_at < $4
         ORDER BY r.chain_id ASC, r.measured_at ASC, r.created_at ASC, r.id ASC",
    )
    .bind(tenant_id)
    .bind(&chain_ids)
    .bind(start_utc)
    .bind(end_utc)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    let mut samples_by_chain: HashMap<Uuid, Vec<AnalyticsRunSample>> =
        HashMap::with_capacity(chains.len());
    let mut z_by_chain: HashMap<Uuid, Vec<f64>> = HashMap::with_capacity(chains.len());

    for row in run_rows {
        let sample = AnalyticsRunSample {
            chain_id: row.get("chain_id"),
            value: row.get("value"),
            z_score: row.get("z_score"),
            status: row.get("status"),
            is_excluded: row.get("is_excluded"),
            limit_target_mean: row.get("limit_target_mean"),
            limit_target_sd: row.get("limit_target_sd"),
            limit_tea_percent: row.get("limit_tea_percent"),
        };
        if !sample.is_excluded
            && let Some(z) = finite_opt(sample.z_score)
        {
            z_by_chain.entry(sample.chain_id).or_default().push(z);
        }
        samples_by_chain
            .entry(sample.chain_id)
            .or_default()
            .push(sample);
    }

    let metrics = chains
        .iter()
        .map(|chain| {
            let samples = samples_by_chain
                .get(&chain.chain_id)
                .map(Vec::as_slice)
                .unwrap_or(&[]);
            calculate_chain_sigma_pure(chain, samples)
        })
        .collect();

    Ok((metrics, z_by_chain))
}

// =============================================================================
// 1) GET /api/v1/iqc/analytics/six-sigma
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct SixSigmaQuery {
    period_ym: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    department: Option<String>,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    chain_id: Option<Uuid>,
}

#[derive(Serialize)]
pub(super) struct SixSigmaSummary {
    pub total_chains: usize,
    pub evaluated_chains: usize,
    pub world_class: usize,
    pub excellent: usize,
    pub good: usize,
    pub marginal: usize,
    pub unacceptable: usize,
    pub uncomputable: usize,
}

impl SixSigmaSummary {
    pub(super) fn from_items(items: &[ChainSigmaMetrics]) -> Self {
        let mut s = Self {
            total_chains: items.len(),
            evaluated_chains: 0,
            world_class: 0,
            excellent: 0,
            good: 0,
            marginal: 0,
            unacceptable: 0,
            uncomputable: 0,
        };
        for item in items {
            match item.sigma_tier.as_deref() {
                Some("WORLD_CLASS") => {
                    s.evaluated_chains += 1;
                    s.world_class += 1;
                }
                Some("EXCELLENT") => {
                    s.evaluated_chains += 1;
                    s.excellent += 1;
                }
                Some("GOOD") => {
                    s.evaluated_chains += 1;
                    s.good += 1;
                }
                Some("MARGINAL") => {
                    s.evaluated_chains += 1;
                    s.marginal += 1;
                }
                Some("UNACCEPTABLE") => {
                    s.evaluated_chains += 1;
                    s.unacceptable += 1;
                }
                _ => {
                    s.uncomputable += 1;
                }
            }
        }
        s
    }
}

#[derive(Serialize)]
pub(super) struct SixSigmaResponse {
    from: NaiveDate,
    to: NaiveDate,
    period_ym: Option<String>,
    summary: SixSigmaSummary,
    items: Vec<ChainSigmaMetrics>,
}

pub(super) async fn six_sigma(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<SixSigmaQuery>,
) -> Result<ApiResponse<SixSigmaResponse>, ApiError> {
    let window = resolve_date_window(req.period_ym.as_deref(), req.from, req.to)?;
    let department = match req.department.as_deref() {
        Some(raw) => Some(validate_single_line_text(raw, "Khoa/phòng", 1, 64)?),
        None => None,
    };

    let mut tx = begin_read(&state, &ctx).await?;
    if let Some(id) = req.equipment_id {
        ensure_entity_exists(&mut tx, "equipment", id, "Không tìm thấy thiết bị.").await?;
    }
    if let Some(id) = req.test_id {
        ensure_entity_exists(&mut tx, "test_catalogs", id, "Không tìm thấy xét nghiệm.").await?;
    }
    if let Some(id) = req.qc_lot_id {
        ensure_entity_exists(&mut tx, "qc_lots", id, "Không tìm thấy lô QC.").await?;
    }
    if let Some(id) = req.chain_id {
        ensure_entity_exists(&mut tx, "iqc_chains", id, "Không tìm thấy chuỗi IQC.").await?;
    }

    let (items, _) = load_chain_sigma_metrics(
        &mut tx,
        &window,
        department.as_deref(),
        req.equipment_id,
        req.test_id,
        req.qc_lot_id,
        req.chain_id,
        req.chain_id.is_some(),
    )
    .await?;
    tx.commit().await?;

    let summary = SixSigmaSummary::from_items(&items);
    Ok(ApiResponse::ok(SixSigmaResponse {
        from: window.from,
        to: window.to,
        period_ym: window.period_ym,
        summary,
        items,
    }))
}

// =============================================================================
// 2) GET /api/v1/iqc/analytics/cusum
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct CusumQuery {
    chain_id: Uuid,
    period_ym: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    k: Option<f64>,
    h: Option<f64>,
    limit: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct CusumPointDto {
    run_id: Uuid,
    measured_at: DateTime<Utc>,
    value: Option<f64>,
    z_score: f64,
    s_h: f64,
    s_l: f64,
    pos_shift: bool,
    neg_shift: bool,
    signal: Option<&'static str>,
}

#[derive(Serialize)]
pub(super) struct CusumResponse {
    chain_id: Uuid,
    equipment_name: String,
    test_code: String,
    test_name: String,
    lot_number: String,
    level_no: i16,
    from: NaiveDate,
    to: NaiveDate,
    period_ym: Option<String>,
    k: f64,
    h: f64,
    total_points: usize,
    pos_shift_count: usize,
    neg_shift_count: usize,
    max_s_h: f64,
    max_s_l: f64,
    has_signal: bool,
    points: Vec<CusumPointDto>,
}

pub(super) async fn cusum_chart(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<CusumQuery>,
) -> Result<ApiResponse<CusumResponse>, ApiError> {
    let window = resolve_date_window(req.period_ym.as_deref(), req.from, req.to)?;
    let k = req.k.unwrap_or(cusum::DEFAULT_K);
    let h = req.h.unwrap_or(cusum::DEFAULT_H);
    if !k.is_finite() || !(0.0..=10.0).contains(&k) {
        return Err(ApiError::validation(
            "Tham số CUSUM k phải hữu hạn trong khoảng [0, 10].",
        ));
    }
    if !h.is_finite() || h <= 0.0 || h > 50.0 {
        return Err(ApiError::validation(
            "Ngưỡng CUSUM h phải hữu hạn trong khoảng (0, 50].",
        ));
    }
    let limit = req.limit.unwrap_or(DEFAULT_SERIES_LIMIT);
    if !(1..=MAX_SERIES_LIMIT).contains(&limit) {
        return Err(ApiError::validation(
            "Giới hạn số điểm CUSUM phải từ 1 đến 2000.",
        ));
    }

    let mut tx = begin_read(&state, &ctx).await?;
    let tenant_id = tx.tenant_id();
    let meta = sqlx::query(
        "SELECT e.name AS equipment_name, t.code AS test_code, t.name AS test_name,
                t.data_type, l.lot_number, c.level_no
         FROM public.iqc_chains c
         JOIN public.equipment e ON (e.tenant_id, e.id) = (c.tenant_id, c.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE c.tenant_id = $1 AND c.id = $2 AND NOT c.is_deleted",
    )
    .bind(tenant_id)
    .bind(req.chain_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC."))?;

    let data_type: String = meta.get("data_type");
    if data_type != "QUANT" {
        return Err(ApiError::validation(
            "Biểu đồ CUSUM chỉ áp dụng cho xét nghiệm định lượng.",
        ));
    }

    let rows = sqlx::query(
        "SELECT id, measured_at, value, z_score
         FROM public.iqc_runs
         WHERE tenant_id = $1 AND chain_id = $2
           AND NOT is_excluded
           AND status <> 'PENDING'
           AND z_score IS NOT NULL
           AND abs(z_score) < 'Infinity'::float8
           AND measured_at >= $3 AND measured_at < $4
         ORDER BY measured_at ASC, created_at ASC, id ASC
         LIMIT $5",
    )
    .bind(tenant_id)
    .bind(req.chain_id)
    .bind(window.start_utc())
    .bind(window.end_exclusive_utc())
    .bind(limit)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    tx.commit().await?;

    let mut z_scores = Vec::with_capacity(rows.len());
    let mut raw_points = Vec::with_capacity(rows.len());
    for row in rows {
        let z: f64 = row.get("z_score");
        if z.is_finite() {
            z_scores.push(z);
            raw_points.push((
                row.get::<Uuid, _>("id"),
                row.get::<DateTime<Utc>, _>("measured_at"),
                finite_opt(row.get("value")),
            ));
        }
    }

    let computed = cusum::tabular_cusum(&z_scores, k, h)
        .map_err(|_| ApiError::validation("Không thể tính chuỗi CUSUM với tham số đã chọn."))?;

    let mut pos_shift_count = 0usize;
    let mut neg_shift_count = 0usize;
    let mut max_s_h = 0.0_f64;
    let mut max_s_l = 0.0_f64;
    let mut points = Vec::with_capacity(computed.len());

    for ((run_id, measured_at, value), pt) in raw_points.into_iter().zip(computed) {
        if !pt.s_pos.is_finite() || !pt.s_neg.is_finite() || !pt.z.is_finite() {
            continue;
        }
        if pt.pos_shift {
            pos_shift_count += 1;
        }
        if pt.neg_shift {
            neg_shift_count += 1;
        }
        if pt.s_pos > max_s_h {
            max_s_h = pt.s_pos;
        }
        if pt.s_neg > max_s_l {
            max_s_l = pt.s_neg;
        }
        let signal = match (pt.pos_shift, pt.neg_shift) {
            (true, true) => Some("CUSUM_BOTH_SHIFT"),
            (true, false) => Some("CUSUM_POS_SHIFT"),
            (false, true) => Some("CUSUM_NEG_SHIFT"),
            (false, false) => None,
        };
        points.push(CusumPointDto {
            run_id,
            measured_at,
            value,
            z_score: pt.z,
            s_h: pt.s_pos,
            s_l: pt.s_neg,
            pos_shift: pt.pos_shift,
            neg_shift: pt.neg_shift,
            signal,
        });
    }

    Ok(ApiResponse::ok(CusumResponse {
        chain_id: req.chain_id,
        equipment_name: meta.get("equipment_name"),
        test_code: meta.get("test_code"),
        test_name: meta.get("test_name"),
        lot_number: meta.get("lot_number"),
        level_no: meta.get("level_no"),
        from: window.from,
        to: window.to,
        period_ym: window.period_ym,
        k,
        h,
        total_points: points.len(),
        pos_shift_count,
        neg_shift_count,
        max_s_h,
        max_s_l,
        has_signal: pos_shift_count > 0 || neg_shift_count > 0,
        points,
    }))
}

// =============================================================================
// 3) GET /api/v1/iqc/analytics/youden
// =============================================================================

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum YoudenPairing {
    #[default]
    Auto,
    Batch,
    Day,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct YoudenQuery {
    chain_x_id: Uuid,
    chain_y_id: Uuid,
    period_ym: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    #[serde(default)]
    pairing: YoudenPairing,
    limit: Option<i64>,
}

#[derive(Serialize)]
pub(super) struct YoudenChainInfo {
    chain_id: Uuid,
    equipment_id: Uuid,
    equipment_name: String,
    test_id: Uuid,
    test_code: String,
    test_name: String,
    lot_number: String,
    level_no: i16,
}

#[derive(Serialize)]
pub(super) struct YoudenPointDto {
    run_x_id: Uuid,
    run_y_id: Uuid,
    batch_id: Option<Uuid>,
    measured_at: DateTime<Utc>,
    pair_mode: &'static str,
    value_x: Option<f64>,
    value_y: Option<f64>,
    z_x: f64,
    z_y: f64,
    within_2sd: bool,
    within_3sd: bool,
    diagonal_distance: f64,
}

#[derive(Serialize)]
pub(super) struct YoudenSummary {
    total_pairs: usize,
    within_2sd_count: usize,
    within_3sd_count: usize,
    outside_3sd_count: usize,
    mean_x: Option<f64>,
    mean_y: Option<f64>,
    mean_abs_diagonal_distance: Option<f64>,
    dominant_error: &'static str,
}

#[derive(Serialize)]
pub(super) struct YoudenResponse {
    chain_x: YoudenChainInfo,
    chain_y: YoudenChainInfo,
    pairing: YoudenPairing,
    from: NaiveDate,
    to: NaiveDate,
    period_ym: Option<String>,
    summary: YoudenSummary,
    points: Vec<YoudenPointDto>,
}

#[derive(Clone)]
struct YoudenRawRun {
    id: Uuid,
    batch_id: Option<Uuid>,
    measured_at: DateTime<Utc>,
    local_day: NaiveDate,
    value: Option<f64>,
    z_score: f64,
}

pub(super) async fn youden_plot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<YoudenQuery>,
) -> Result<ApiResponse<YoudenResponse>, ApiError> {
    if req.chain_x_id == req.chain_y_id {
        return Err(ApiError::validation(
            "Biểu đồ Youden cần 2 chuỗi IQC khác nhau (ví dụ Mức 1 và Mức 2).",
        ));
    }
    let window = resolve_date_window(req.period_ym.as_deref(), req.from, req.to)?;
    let limit = req.limit.unwrap_or(DEFAULT_SERIES_LIMIT);
    if !(1..=MAX_SERIES_LIMIT).contains(&limit) {
        return Err(ApiError::validation(
            "Giới hạn số cặp điểm Youden phải từ 1 đến 2000.",
        ));
    }

    let mut tx = begin_read(&state, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let pair_ids = [req.chain_x_id, req.chain_y_id];
    let meta_rows = sqlx::query(
        "SELECT c.id AS chain_id, c.equipment_id, e.name AS equipment_name,
                c.test_id, t.code AS test_code, t.name AS test_name,
                t.data_type, l.lot_number, c.level_no
         FROM public.iqc_chains c
         JOIN public.equipment e ON (e.tenant_id, e.id) = (c.tenant_id, c.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
         WHERE c.tenant_id = $1 AND c.id = ANY($2) AND NOT c.is_deleted",
    )
    .bind(tenant_id)
    .bind(pair_ids)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;

    // Chặn IDOR hỗn hợp: cả 2 chuỗi đều phải tồn tại trong đúng tenant.
    if meta_rows.len() != 2 {
        return Err(ApiError::not_found(
            "Không tìm thấy đủ 2 chuỗi IQC hợp lệ để dựng biểu đồ Youden.",
        ));
    }

    let mut info_map: HashMap<Uuid, (YoudenChainInfo, String)> = HashMap::with_capacity(2);
    for row in meta_rows {
        let cid: Uuid = row.get("chain_id");
        let data_type: String = row.get("data_type");
        info_map.insert(
            cid,
            (
                YoudenChainInfo {
                    chain_id: cid,
                    equipment_id: row.get("equipment_id"),
                    equipment_name: row.get("equipment_name"),
                    test_id: row.get("test_id"),
                    test_code: row.get("test_code"),
                    test_name: row.get("test_name"),
                    lot_number: row.get("lot_number"),
                    level_no: row.get("level_no"),
                },
                data_type,
            ),
        );
    }

    let (chain_x, dt_x) = info_map
        .remove(&req.chain_x_id)
        .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC trục X."))?;
    let (chain_y, dt_y) = info_map
        .remove(&req.chain_y_id)
        .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC trục Y."))?;

    if dt_x != "QUANT" || dt_y != "QUANT" {
        return Err(ApiError::validation(
            "Biểu đồ Youden chỉ áp dụng cho xét nghiệm định lượng.",
        ));
    }
    if chain_x.test_id != chain_y.test_id {
        return Err(ApiError::validation(
            "Hai chuỗi trên biểu đồ Youden phải cùng một xét nghiệm.",
        ));
    }

    let run_rows = sqlx::query(
        "SELECT id, chain_id, batch_id, measured_at,
                (measured_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date AS local_day,
                value, z_score
         FROM public.iqc_runs
         WHERE tenant_id = $1 AND chain_id = ANY($2)
           AND NOT is_excluded
           AND status <> 'PENDING'
           AND z_score IS NOT NULL
           AND abs(z_score) < 'Infinity'::float8
           AND measured_at >= $3 AND measured_at < $4
         ORDER BY measured_at ASC, created_at ASC, id ASC",
    )
    .bind(tenant_id)
    .bind(pair_ids)
    .bind(window.start_utc())
    .bind(window.end_exclusive_utc())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    tx.commit().await?;

    let mut runs_x = Vec::new();
    let mut runs_y = Vec::new();
    for row in run_rows {
        let z: f64 = row.get("z_score");
        if !z.is_finite() {
            continue;
        }
        let item = YoudenRawRun {
            id: row.get("id"),
            batch_id: row.get("batch_id"),
            measured_at: row.get("measured_at"),
            local_day: row.get("local_day"),
            value: finite_opt(row.get("value")),
            z_score: z,
        };
        let cid: Uuid = row.get("chain_id");
        if cid == req.chain_x_id {
            runs_x.push(item);
        } else {
            runs_y.push(item);
        }
    }

    let mut matched: Vec<(YoudenRawRun, YoudenRawRun, &'static str)> = Vec::new();
    let mut used_x: HashMap<Uuid, bool> = HashMap::new();
    let mut used_y: HashMap<Uuid, bool> = HashMap::new();

    if matches!(req.pairing, YoudenPairing::Batch | YoudenPairing::Auto) {
        let mut y_by_batch: HashMap<Uuid, YoudenRawRun> = HashMap::new();
        for ry in &runs_y {
            if let Some(bid) = ry.batch_id {
                y_by_batch.insert(bid, ry.clone());
            }
        }
        for rx in &runs_x {
            if let Some(bid) = rx.batch_id
                && let Some(ry) = y_by_batch.remove(&bid)
            {
                used_x.insert(rx.id, true);
                used_y.insert(ry.id, true);
                matched.push((rx.clone(), ry, "BATCH"));
            }
        }
    }

    if matches!(req.pairing, YoudenPairing::Day | YoudenPairing::Auto) {
        let mut x_by_day: BTreeMap<NaiveDate, YoudenRawRun> = BTreeMap::new();
        let mut y_by_day: BTreeMap<NaiveDate, YoudenRawRun> = BTreeMap::new();
        for rx in &runs_x {
            if !used_x.contains_key(&rx.id) {
                x_by_day.insert(rx.local_day, rx.clone());
            }
        }
        for ry in &runs_y {
            if !used_y.contains_key(&ry.id) {
                y_by_day.insert(ry.local_day, ry.clone());
            }
        }
        for (day, rx) in x_by_day {
            if let Some(ry) = y_by_day.remove(&day) {
                matched.push((rx, ry, "DAY"));
            }
        }
    }

    matched.sort_by_key(|(rx, ry, _)| rx.measured_at.max(ry.measured_at));
    if matched.len() > limit as usize {
        let keep_from = matched.len() - limit as usize;
        matched.drain(0..keep_from);
    }

    let raw_pairs: Vec<(f64, f64)> = matched
        .iter()
        .map(|(rx, ry, _)| (rx.z_score, ry.z_score))
        .collect();
    let calc_points = charts::youden_points(&raw_pairs);

    let mut within_2sd_count = 0usize;
    let mut within_3sd_count = 0usize;
    let mut outside_3sd_count = 0usize;
    let mut sum_x = 0.0_f64;
    let mut sum_y = 0.0_f64;
    let mut sum_abs_diag = 0.0_f64;
    let mut systematic_outliers = 0usize;
    let mut random_outliers = 0usize;

    let mut points = Vec::with_capacity(calc_points.len());
    for ((rx, ry, mode), yp) in matched.into_iter().zip(calc_points) {
        if !yp.diagonal_distance.is_finite() || !yp.x.is_finite() || !yp.y.is_finite() {
            continue;
        }
        if yp.within_2sd {
            within_2sd_count += 1;
        } else if yp.diagonal_distance.abs() <= 1.5 && (yp.x * yp.y) > 0.0 {
            systematic_outliers += 1;
        } else {
            random_outliers += 1;
        }
        if yp.within_3sd {
            within_3sd_count += 1;
        } else {
            outside_3sd_count += 1;
        }
        sum_x += yp.x;
        sum_y += yp.y;
        sum_abs_diag += yp.diagonal_distance.abs();
        points.push(YoudenPointDto {
            run_x_id: rx.id,
            run_y_id: ry.id,
            batch_id: if mode == "BATCH" { rx.batch_id } else { None },
            measured_at: rx.measured_at.max(ry.measured_at),
            pair_mode: mode,
            value_x: rx.value,
            value_y: ry.value,
            z_x: yp.x,
            z_y: yp.y,
            within_2sd: yp.within_2sd,
            within_3sd: yp.within_3sd,
            diagonal_distance: yp.diagonal_distance,
        });
    }

    let total_pairs = points.len();
    let dominant_error = match (systematic_outliers, random_outliers) {
        (0, 0) => "NONE",
        (s, 0) if s > 0 => "SYSTEMATIC",
        (0, r) if r > 0 => "RANDOM",
        _ => "MIXED",
    };

    let summary = YoudenSummary {
        total_pairs,
        within_2sd_count,
        within_3sd_count,
        outside_3sd_count,
        mean_x: finite_opt((total_pairs > 0).then(|| sum_x / total_pairs as f64)),
        mean_y: finite_opt((total_pairs > 0).then(|| sum_y / total_pairs as f64)),
        mean_abs_diagonal_distance: finite_opt(
            (total_pairs > 0).then(|| sum_abs_diag / total_pairs as f64),
        ),
        dominant_error,
    };

    Ok(ApiResponse::ok(YoudenResponse {
        chain_x,
        chain_y,
        pairing: req.pairing,
        from: window.from,
        to: window.to,
        period_ym: window.period_ym,
        summary,
        points,
    }))
}

// =============================================================================
// 4) GET /api/v1/iqc/analytics/opspecs
// =============================================================================

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct OpSpecsQuery {
    chain_id: Uuid,
    period_ym: Option<String>,
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
}

#[derive(Serialize)]
pub(super) struct OpSpecsLine {
    sigma_level: f64,
    label: &'static str,
    cv_intercept: f64,
    bias_intercept: f64,
    points: [(f64, f64); 2],
}

#[derive(Serialize)]
pub(super) struct OpSpecsPoint {
    cv_percent: f64,
    bias_abs_percent: f64,
    sigma: f64,
    sigma_tier: String,
    bias_limit_at_6_sigma: f64,
    within_6_sigma: bool,
}

#[derive(Serialize)]
pub(super) struct OpSpecsResponse {
    chain_id: Uuid,
    equipment_name: String,
    test_code: String,
    test_name: String,
    lot_number: String,
    level_no: i16,
    from: NaiveDate,
    to: NaiveDate,
    period_ym: Option<String>,
    n: usize,
    n_excluded: usize,
    low_n_warning: bool,
    cv_percent: Option<f64>,
    bias_percent: Option<f64>,
    tea_percent: Option<f64>,
    sigma: Option<f64>,
    sigma_tier: Option<String>,
    sigma_reason: Option<String>,
    sigma_reason_message: Option<String>,
    axis_cv_max: Option<f64>,
    axis_bias_max: Option<f64>,
    operating_point: Option<OpSpecsPoint>,
    sigma_lines: Vec<OpSpecsLine>,
    recommendation: SigmaRecommendationDto,
}

fn build_opspecs_lines(tea_pct: f64) -> Vec<OpSpecsLine> {
    [
        (6.0, "6 Sigma (World Class)"),
        (5.0, "5 Sigma (Excellent)"),
        (4.0, "4 Sigma (Good)"),
        (3.0, "3 Sigma (Marginal)"),
    ]
    .into_iter()
    .map(|(m, label)| {
        let cv_intercept = tea_pct / m;
        let bias_at_zero = charts::opspecs_bias_limit(tea_pct, m, 0.0);
        let bias_at_intercept = charts::opspecs_bias_limit(tea_pct, m, cv_intercept).max(0.0);
        OpSpecsLine {
            sigma_level: m,
            label,
            cv_intercept,
            bias_intercept: bias_at_zero,
            points: [(0.0, bias_at_zero), (cv_intercept, bias_at_intercept)],
        }
    })
    .collect()
}

pub(super) async fn opspecs_chart(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<OpSpecsQuery>,
) -> Result<ApiResponse<OpSpecsResponse>, ApiError> {
    let window = resolve_date_window(req.period_ym.as_deref(), req.from, req.to)?;
    let mut tx = begin_read(&state, &ctx).await?;
    ensure_entity_exists(
        &mut tx,
        "iqc_chains",
        req.chain_id,
        "Không tìm thấy chuỗi IQC.",
    )
    .await?;

    let (mut items, _) = load_chain_sigma_metrics(
        &mut tx,
        &window,
        None,
        None,
        None,
        None,
        Some(req.chain_id),
        true,
    )
    .await?;
    tx.commit().await?;

    let metrics = items
        .pop()
        .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC."))?;

    let sigma_lines = metrics
        .tea_percent
        .map(build_opspecs_lines)
        .unwrap_or_default();

    let mut axis_cv_max = metrics.tea_percent.map(|t| t / 2.0);
    let mut axis_bias_max = metrics.tea_percent;
    let mut operating_point = None;
    let mut recommendation = metrics.recommendation.clone();

    if let (Some(tea), Some(bp), Some(cv)) = (
        metrics.tea_percent,
        metrics.bias_percent,
        metrics.cv_percent,
    ) && cv > 0.0
        && let Ok(eval) = charts::opspecs_evaluate(tea, bp, cv)
        && eval.sigma.is_finite()
        && eval.cv_pct.is_finite()
        && eval.bias_abs_pct.is_finite()
        && eval.bias_limit_at_6_sigma.is_finite()
        && eval.axis_cv_max.is_finite()
        && eval.axis_bias_max.is_finite()
    {
        axis_cv_max = Some(eval.axis_cv_max);
        axis_bias_max = Some(eval.axis_bias_max);
        operating_point = Some(OpSpecsPoint {
            cv_percent: eval.cv_pct,
            bias_abs_percent: eval.bias_abs_pct,
            sigma: eval.sigma,
            sigma_tier: sigma_tier_code(eval.tier).to_owned(),
            bias_limit_at_6_sigma: eval.bias_limit_at_6_sigma,
            within_6_sigma: eval.within_6_sigma,
        });
        // Tôn trọng n thực tế để cờ PROVISIONAL (n < 20) chính xác theo CLSI C24.
        recommendation = sigma_rules::recommend(Some(eval.sigma), metrics.n).into();
    }

    Ok(ApiResponse::ok(OpSpecsResponse {
        chain_id: metrics.chain_id,
        equipment_name: metrics.equipment_name,
        test_code: metrics.test_code,
        test_name: metrics.test_name,
        lot_number: metrics.lot_number,
        level_no: metrics.level_no,
        from: window.from,
        to: window.to,
        period_ym: window.period_ym,
        n: metrics.n,
        n_excluded: metrics.n_excluded,
        low_n_warning: metrics.low_n_warning,
        cv_percent: metrics.cv_percent,
        bias_percent: metrics.bias_percent,
        tea_percent: metrics.tea_percent,
        sigma: metrics.sigma,
        sigma_tier: metrics.sigma_tier,
        sigma_reason: metrics.sigma_reason,
        sigma_reason_message: metrics.sigma_reason_message,
        axis_cv_max,
        axis_bias_max,
        operating_point,
        sigma_lines,
        recommendation,
    }))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_chain(tea: Option<f64>, target_mean: Option<f64>) -> ChainMetaRow {
        ChainMetaRow {
            chain_id: Uuid::new_v4(),
            equipment_id: Uuid::new_v4(),
            equipment_name: "Cobas c311".into(),
            test_id: Uuid::new_v4(),
            test_code: "GLU".into(),
            test_name: "Glucose".into(),
            department: "SINH_HOA".into(),
            unit: Some("mmol/L".into()),
            qc_lot_id: Uuid::new_v4(),
            lot_number: "LOT-01".into(),
            level_no: 1,
            method_name: None,
            data_type: "QUANT".into(),
            test_tea_percent: tea,
            default_target_mean: target_mean,
            default_target_sd: Some(2.0),
            default_limit_tea: tea,
        }
    }

    fn run_sample(chain_id: Uuid, value: f64, excluded: bool) -> AnalyticsRunSample {
        AnalyticsRunSample {
            chain_id,
            value: Some(value),
            z_score: Some((value - 100.0) / 2.0),
            status: "PASS".into(),
            is_excluded: excluded,
            limit_target_mean: Some(100.0),
            limit_target_sd: Some(2.0),
            limit_tea_percent: None,
        }
    }

    #[test]
    fn six_sigma_returns_missing_tea_without_nan() {
        let chain = sample_chain(None, Some(100.0));
        let samples = vec![
            run_sample(chain.chain_id, 99.0, false),
            run_sample(chain.chain_id, 101.0, false),
            run_sample(chain.chain_id, 100.5, false),
        ];
        let m = calculate_chain_sigma_pure(&chain, &samples);
        assert_eq!(m.sigma, None);
        assert_eq!(m.sigma_reason.as_deref(), Some("MISSING_TEA"));
        assert!(m.recommendation.missing_input);
    }

    #[test]
    fn six_sigma_returns_zero_cv_for_identical_points() {
        let chain = sample_chain(Some(10.0), Some(100.0));
        let samples = vec![
            run_sample(chain.chain_id, 100.0, false),
            run_sample(chain.chain_id, 100.0, false),
            run_sample(chain.chain_id, 100.0, false),
        ];
        let m = calculate_chain_sigma_pure(&chain, &samples);
        assert_eq!(m.cv_percent, Some(0.0));
        assert_eq!(m.sigma, None);
        assert_eq!(m.sigma_reason.as_deref(), Some("ZERO_CV"));
    }

    #[test]
    fn six_sigma_skips_excluded_points_and_flags_provisional_under_20() {
        let chain = sample_chain(Some(10.0), Some(100.0));
        let mut samples = vec![
            run_sample(chain.chain_id, 99.0, false),
            run_sample(chain.chain_id, 101.0, false),
            run_sample(chain.chain_id, 100.0, false),
            run_sample(chain.chain_id, 500.0, true),
        ];
        let m = calculate_chain_sigma_pure(&chain, &samples);
        assert_eq!(m.n, 3);
        assert_eq!(m.n_excluded, 1);
        assert!(m.low_n_warning);
        assert_eq!(
            m.recommendation.confidence,
            sigma_rules::Confidence::Provisional
        );
        assert!(m.sigma.is_some_and(f64::is_finite));

        for i in 0..17 {
            samples.push(run_sample(
                chain.chain_id,
                if i % 2 == 0 { 99.5 } else { 100.5 },
                false,
            ));
        }
        let m20 = calculate_chain_sigma_pure(&chain, &samples);
        assert_eq!(m20.n, 20);
        assert!(!m20.low_n_warning);
        assert_eq!(
            m20.recommendation.confidence,
            sigma_rules::Confidence::Standard
        );
    }
}
