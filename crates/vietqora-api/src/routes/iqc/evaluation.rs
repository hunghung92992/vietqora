use chrono::{DateTime, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use uuid::Uuid;
use vietqora_calc_engine::iqc::{sdi, sigma_selection, westgard, westgard_ext};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, RuleSeverity, WestgardRule as Rule};

use crate::routes::mod003_catalogs::extract_westgard_rules;
use crate::routes::mod011_capa::ensure_capa_zero_pii_text;

use super::reads::{Chain, Target};
use super::{InputPoint, Status, StepTarget, database_error};

const WITHIN: &str = "WITHIN_LEVEL";
const ACROSS: &str = "ACROSS_LEVEL";

/// Giới hạn biên giá trị số định lượng & Z-score (`[-10^12, 10^12]`), đồng bộ với
/// `mod003_catalogs` và ngăn số lớn `>= 1e16` đổi dạng khoa học khi qua PostgreSQL `jsonb`.
const MAX_QUANT_MAGNITUDE: f64 = 1e12;

/// Số điểm lịch sử tối đa trước điểm hiện tại cho bộ luật Westgard (11 + 1 = 12 cho `12x`).
const WESTGARD_HISTORY_LIMIT: i64 = 11;

#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum ViolationSeverity {
    Warning,
    Reject,
}

impl ViolationSeverity {
    pub(super) fn code(self) -> &'static str {
        match self {
            Self::Warning => "WARNING",
            Self::Reject => "REJECT",
        }
    }

    fn as_status(self) -> Status {
        match self {
            Self::Warning => Status::Warning,
            Self::Reject => Status::Reject,
        }
    }
}

#[derive(Serialize)]
pub(super) struct Violation {
    pub id: Uuid,
    pub rule_code: &'static str,
    pub severity: ViolationSeverity,
    pub scope: &'static str,
}

#[derive(Serialize)]
pub(super) struct GradedPoint {
    pub id: Uuid,
    chain_id: Uuid,
    level_no: i16,
    pub target: Target,
    pub value: Option<f64>,
    pub qual_value: Option<String>,
    pub z_score: Option<f64>,
    status: Status,
    pub violations: Vec<Violation>,
    #[serde(skip)]
    enabled_rules: Vec<Rule>,
    #[serde(skip)]
    across_level_enabled: bool,
    sigma_frequency_warning: bool,
}

impl GradedPoint {
    pub(super) fn review_payload(&self) -> Value {
        json!({
            "chain_id": self.chain_id,
            "target": self.target,
            "value": self.value,
            "qual_value": self.qual_value,
            "z_score": self.z_score,
            "status": self.status,
            "violations": self.violations.iter().map(|v| (v.rule_code, v.scope, v.severity))
                .collect::<Vec<_>>(),
            "enabled_rules": self.enabled_rules,
            "sigma_frequency_warning": self.sigma_frequency_warning,
        })
    }

    pub(super) fn status(&self) -> Status {
        self.status
    }

    pub(super) fn enabled_rules(&self) -> &[Rule] {
        &self.enabled_rules
    }

    fn add_rule(&mut self, rule: Rule, scope: &'static str) {
        let severity = match rule.severity() {
            RuleSeverity::Warning => ViolationSeverity::Warning,
            RuleSeverity::Rejection => ViolationSeverity::Reject,
        };
        self.add_violation(rule_code(rule), severity, scope);
    }

    fn add_violation(
        &mut self,
        rule_code: &'static str,
        severity: ViolationSeverity,
        scope: &'static str,
    ) {
        if self
            .violations
            .iter()
            .any(|v| v.rule_code == rule_code && v.scope == scope)
        {
            return;
        }
        self.status = self.status.max(severity.as_status());
        self.violations.push(Violation {
            id: Uuid::new_v4(),
            rule_code,
            severity,
            scope,
        });
    }
}

// M05 stores clinical notation; catalog config uses the enum's canonical keys.
pub(super) fn rule_code(rule: Rule) -> &'static str {
    match rule {
        Rule::R1_2s => "1-2s",
        Rule::R1_3s => "1-3s",
        Rule::R2_2s => "2-2s",
        Rule::R4s => "R-4s",
        Rule::R2of3_2s => "2of3-2s",
        Rule::R3_1s => "3-1s",
        Rule::R4_1s => "4-1s",
        Rule::R6x => "6x",
        Rule::R8x => "8x",
        Rule::R9x => "9x",
        Rule::R10x => "10x",
        Rule::R12x => "12x",
        Rule::Trend7T => "7T",
    }
}

impl StepTarget {
    pub(super) fn validate(&self, data_type: &str) -> Result<(), ApiError> {
        let levels = &self.levels;
        if !matches!(data_type, "QUAL" | "SEMI_QUANT")
            || !(2..=32).contains(&levels.len())
            || !levels.contains(&self.expected)
            || self.tolerance_steps > usize::from(data_type == "SEMI_QUANT")
        {
            return Err(ApiError::validation(
                "Thang bậc, đích hoặc dung sai IQC không hợp lệ.",
            ));
        }
        let mut seen = std::collections::HashSet::new();
        for level in levels {
            if level.is_empty()
                || level.trim() != level
                || level.chars().count() > 32
                || level.chars().any(char::is_control)
                || !seen.insert(level)
            {
                return Err(ApiError::validation(
                    "Các nhãn bậc IQC phải hợp lệ và khác nhau.",
                ));
            }
            ensure_capa_zero_pii_text(level)?;
        }
        Ok(())
    }
}

pub(super) async fn grade(
    tx: &mut TenantTx<'_>,
    chain: &Chain,
    target: &Target,
    measured_at: DateTime<Utc>,
    input: &InputPoint,
) -> Result<GradedPoint, ApiError> {
    let mut point = GradedPoint {
        id: Uuid::new_v4(),
        chain_id: chain.id,
        level_no: chain.level_no,
        target: target.clone(),
        value: None,
        qual_value: None,
        z_score: None,
        status: Status::Pass,
        violations: Vec::new(),
        enabled_rules: Vec::new(),
        across_level_enabled: chain.across_level_enabled,
        sigma_frequency_warning: false,
    };
    if chain.data_type != "QUANT" {
        grade_step(&mut point, input, &chain.data_type)?;
        return Ok(point);
    }

    let value = input
        .value
        .filter(|v| v.is_finite() && v.abs() <= MAX_QUANT_MAGNITUDE && input.qual_value.is_none())
        .ok_or_else(|| {
            ApiError::validation(
                "Điểm IQC định lượng cần đúng một giá trị số hữu hạn trong khoảng [-10^12, 10^12].",
            )
        })?;
    let (Some(mean), Some(sd)) = (target.target_mean, target.target_sd) else {
        return Err(ApiError::conflict("Mốc IQC định lượng thiếu Mean hoặc SD."));
    };
    if !mean.is_finite() || !sd.is_finite() || sd <= 0.0 {
        return Err(ApiError::conflict(
            "Mốc IQC định lượng có giá trị Mean hoặc SD không hợp lệ.",
        ));
    }
    let z = sdi::sdi(value, mean, sd)
        .ok()
        .map(|s| s.sdi)
        .filter(|z| z.is_finite() && z.abs() <= MAX_QUANT_MAGNITUDE)
        .ok_or_else(|| {
            ApiError::validation("Không thể tính Z-score IQC hữu hạn trong biên cho phép.")
        })?;
    point.value = Some(value);
    point.z_score = Some(z);

    let (enabled, frequency_warning) = configured_rules(tx, chain, measured_at).await?;
    let mut history = recent_z_scores(tx, chain, target.id, measured_at).await?;
    history.reverse();
    history.push(z);
    grade_within_level(&mut point, &history, &enabled);
    if enabled.contains(&Rule::Trend7T) {
        let hit_7t = if chain.reset_on_lot_change {
            let mut values: Vec<f64> = sqlx::query_scalar(
                "SELECT value FROM public.iqc_runs
                 WHERE tenant_id = $1 AND chain_id = $2 AND control_limit_id = $3
                   AND level_no = $4 AND measured_at < $5 AND NOT is_excluded
                   AND status <> 'PENDING' AND qual_value IS NULL
                   AND abs(value) < 'Infinity'::float8
                 ORDER BY measured_at DESC, created_at DESC, id DESC LIMIT $6",
            )
            .bind(tx.tenant_id())
            .bind(chain.id)
            .bind(target.id)
            .bind(chain.level_no)
            .bind(measured_at)
            .bind((westgard_ext::TREND_LEN - 1) as i64)
            .fetch_all(tx.tx_mut().as_mut())
            .await
            .map_err(database_error)?;
            values.reverse();
            values.push(value);
            westgard_ext::trend_7t(&values)
        } else {
            // Khi nối tiếp qua đổi lô/đổi mốc Mean-SD, chuẩn hóa xu hướng 7T theo chuỗi Z-score liên tục.
            westgard_ext::trend_7t(&history)
        };
        if hit_7t {
            point.add_rule(Rule::Trend7T, WITHIN);
        }
    }
    point.enabled_rules = enabled;
    point.sigma_frequency_warning = frequency_warning;
    Ok(point)
}

fn grade_step(
    point: &mut GradedPoint,
    input: &InputPoint,
    data_type: &str,
) -> Result<(), ApiError> {
    let target = point
        .target
        .step_target
        .as_ref()
        .ok_or_else(|| ApiError::conflict("Mốc IQC thiếu mục tiêu theo bậc."))?;
    target.validate(data_type)?;
    let observed = input
        .qual_value
        .as_deref()
        .map(str::trim)
        .filter(|_| input.value.is_none())
        .ok_or_else(|| ApiError::validation("Điểm IQC theo bậc cần đúng một nhãn kết quả."))?;
    let ordinal = target
        .levels
        .iter()
        .position(|l| l == observed)
        .ok_or_else(|| ApiError::validation("Kết quả IQC không thuộc thang bậc đang hiệu lực."))?;
    let expected = target
        .levels
        .iter()
        .position(|l| *l == target.expected)
        .ok_or_else(|| ApiError::conflict("Mốc IQC theo bậc có giá trị đích không hợp lệ."))?;
    let rejected = ordinal.abs_diff(expected) > target.tolerance_steps;
    point.value = Some(ordinal as f64);
    point.qual_value = Some(observed.into());
    if rejected {
        point.add_violation("STEP_TARGET", ViolationSeverity::Reject, WITHIN);
    }
    Ok(())
}

async fn configured_rules(
    tx: &mut TenantTx<'_>,
    chain: &Chain,
    measured_at: DateTime<Utc>,
) -> Result<(Vec<Rule>, bool), ApiError> {
    if chain.auto_sigma_mode {
        // Lấy bản ghi Six Sigma đã khóa gần nhất trước tháng hiện tại; nếu bản ghi gần nhất
        // thiếu sigma_val (NULL/không hữu hạn) thì quay về bộ luật cấu hình thay vì dùng tháng cũ hơn.
        let latest_locked: Option<Option<f64>> = sqlx::query_scalar(
            "SELECT sigma_val FROM public.iqc_sigma_snapshots
             WHERE tenant_id = $1 AND chain_id = $2 AND approval_status = 'LOCKED'
               AND period_ym < to_char($3::timestamptz AT TIME ZONE 'Asia/Ho_Chi_Minh', 'YYYY-MM')::char(7)
               AND locked_at <= $3
             ORDER BY period_ym DESC LIMIT 1",
        )
        .bind(tx.tenant_id())
        .bind(chain.id)
        .bind(measured_at)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        if let Some(Some(sigma)) = latest_locked
            && sigma.is_finite()
        {
            let selection = sigma_selection::select(sigma);
            return Ok((selection.rules, selection.increase_qc_frequency_warning));
        }
    }
    Ok((
        chain
            .rules_json
            .as_ref()
            .map_or_else(|| Rule::ALL.to_vec(), extract_westgard_rules),
        false,
    ))
}

async fn recent_z_scores(
    tx: &mut TenantTx<'_>,
    chain: &Chain,
    limit_id: Uuid,
    measured_at: DateTime<Utc>,
) -> Result<Vec<f64>, ApiError> {
    sqlx::query_scalar(
        "SELECT r.z_score FROM public.iqc_runs r
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (r.tenant_id, r.chain_id)
         WHERE r.tenant_id = $1 AND r.equipment_id = $2 AND r.test_id = $3
           AND r.level_no = $4 AND r.measured_at < $5 AND NOT r.is_excluded
           AND r.status <> 'PENDING' AND r.qual_value IS NULL
           AND abs(r.z_score) < 'Infinity'::float8
           AND c.method_name IS NOT DISTINCT FROM $6
           AND (NOT $9 OR (r.chain_id = $7 AND r.control_limit_id = $8))
         ORDER BY r.measured_at DESC, r.created_at DESC, r.id DESC LIMIT $10",
    )
    .bind(tx.tenant_id())
    .bind(chain.equipment_id)
    .bind(chain.test_id)
    .bind(chain.level_no)
    .bind(measured_at)
    .bind(&chain.method_name)
    .bind(chain.id)
    .bind(limit_id)
    .bind(chain.reset_on_lot_change)
    .bind(WESTGARD_HISTORY_LIMIT)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)
}

fn grade_within_level(point: &mut GradedPoint, history: &[f64], enabled: &[Rule]) {
    let series: Vec<_> = history
        .iter()
        .enumerate()
        .map(|(index, &sdi)| westgard::QcPoint {
            run_key: index as u64,
            level_no: point.level_no as u8,
            lot_key: String::new(),
            sdi,
            excluded: false,
        })
        .collect();
    let config = westgard::WestgardConfig {
        enabled_rules: enabled.to_vec(),
        scope_mode: westgard::ScopeMode::WithinLevelOnly,
        // History selection already applies the chain's lot change setting.
        reset_on_lot_change: false,
    };
    if let Some(result) = westgard::evaluate(&series, &config).last() {
        for &rule in result.warnings.iter().chain(&result.rejections) {
            point.add_rule(rule, WITHIN);
        }
    }
}

pub(super) fn grade_across_levels(points: &mut [GradedPoint]) {
    for index in 0..points.len() {
        let (head, tail) = points.split_at_mut(index + 1);
        let first = &mut head[index];
        for second in tail {
            if let (Some(a), Some(b)) = (first.z_score, second.z_score)
                && first.across_level_enabled
                && second.across_level_enabled
            {
                for rule in
                    westgard_ext::across_level_within_run(&[a, b], westgard_ext::R4sMode::default())
                {
                    if first.enabled_rules.contains(&rule) {
                        first.add_rule(rule, ACROSS);
                    }
                    if second.enabled_rules.contains(&rule) {
                        second.add_rule(rule, ACROSS);
                    }
                }
            }
        }
    }
}
