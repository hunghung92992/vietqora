use super::dto::ChartQuery;
use super::{VOID, ensure_eqa_enabled, ensure_read, map_db};
use crate::state::AppState;
use axum::{
    Extension, Router,
    extract::{Path, Query, State},
};
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::eqa::{QcLevels, TrendConfig, evaluate_trend};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/eqa/rounds/{id}/statistics",
            axum::routing::get(statistics),
        )
        .route("/api/v1/eqa/rounds/{id}/charts", axum::routing::get(charts))
        .route(
            "/api/v1/eqa/rounds/{id}/review-form",
            axum::routing::get(review_form),
        )
        .route(
            "/api/v1/eqa/results/{id}/mu-bias",
            axum::routing::get(mu_bias),
        )
}

#[derive(Debug, serde::Serialize)]
pub struct Statistics {
    pub round_id: Uuid,
    pub results: Vec<super::ResultDto>,
    pub peer_groups: Vec<PeerGroupSummary>,
    pub fail_count: i64,
    pub warning_count: i64,
    pub excluded_void_rounds: bool,
}

#[derive(Debug, serde::Serialize)]
pub struct PeerGroupSummary {
    pub peer_tier: String,
    pub sample_code: String,
    pub result_count: i64,
    pub fail_count: i64,
}

async fn statistics(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<Statistics>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let phase: Option<String> =
        sqlx::query_scalar("SELECT phase FROM public.eqa_rounds WHERE tenant_id=$1 AND id=$2")
            .bind(tx.tenant_id())
            .bind(id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(|e| map_db(e, "statistics phase"))?;
    if phase.is_none() {
        return Err(ApiError::not_found("Không tìm thấy đợt EQA."));
    }
    let ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT e.id FROM public.eqa_results e JOIN public.eqa_rounds r ON r.tenant_id=e.tenant_id AND r.id=e.round_id WHERE e.tenant_id=$1 AND e.round_id=$2 AND r.phase<>$3 ORDER BY e.sample_code",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(VOID)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "statistics results"))?;
    let mut results = Vec::with_capacity(ids.len());
    for rid in ids {
        results.push(super::results::read_result(&mut tx, rid).await?);
    }
    let fail = results
        .iter()
        .filter(|r| r.verdict.as_deref() == Some("FAIL"))
        .count() as i64;
    let warning = results
        .iter()
        .filter(|r| r.verdict.as_deref() == Some("WARNING"))
        .count() as i64;
    let peer_groups = peer_group_summaries(&results);
    tx.commit().await?;
    Ok(ApiResponse::ok(Statistics {
        round_id: id,
        results,
        peer_groups,
        fail_count: fail,
        warning_count: warning,
        excluded_void_rounds: phase.as_deref() == Some(VOID),
    }))
}

/// Tổng hợp theo cặp `(peer_tier, sample_code)` — không gộp nhầm các mức mẫu.
fn peer_group_summaries(results: &[super::ResultDto]) -> Vec<PeerGroupSummary> {
    let mut groups: Vec<PeerGroupSummary> = Vec::new();
    for item in results {
        let found = groups
            .iter_mut()
            .find(|g| g.peer_tier == item.peer_tier && g.sample_code == item.sample_code);
        match found {
            Some(group) => {
                group.result_count += 1;
                if item.verdict.as_deref() == Some("FAIL") {
                    group.fail_count += 1;
                }
            }
            None => groups.push(PeerGroupSummary {
                peer_tier: item.peer_tier.clone(),
                sample_code: item.sample_code.clone(),
                result_count: 1,
                fail_count: i64::from(item.verdict.as_deref() == Some("FAIL")),
            }),
        }
    }
    groups
}

/// Điểm biểu đồ: Shewhart / Z-score theo mức / J-chart / tương quan, kèm 7 quy tắc chuỗi.
/// Mọi đợt `phase = 'VOID'` bị loại khỏi chuỗi và khỏi số liệu trả về.
async fn charts(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    Query(q): Query<ChartQuery>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let rows = sqlx::query_as::<_, (String,String,String,Option<f64>,Option<f64>,Option<String>)>(
        "SELECT e.sample_code,e.assessment_type,e.peer_tier,e.z_score,e.bias_pct,e.verdict FROM public.eqa_results e JOIN public.eqa_rounds r ON r.tenant_id=e.tenant_id AND r.id=e.round_id WHERE e.tenant_id=$1 AND e.round_id=$2 AND r.phase<>$3 AND ($4::uuid IS NULL OR e.test_id=$4) AND ($5::text IS NULL OR e.sample_code=$5) AND ($6::text IS NULL OR e.peer_tier=$6) ORDER BY e.sample_code,e.created_at",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(VOID)
    .bind(q.test_id)
    .bind(q.sample_code.as_deref())
    .bind(q.peer_tier.as_deref())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "chart data"))?;
    tx.commit().await?;

    let series: Vec<serde_json::Value> = rows
        .iter()
        .map(|r| {
            serde_json::json!({
                "sample_code": r.0,
                "assessment_type": r.1,
                "peer_tier": r.2,
                "z_score": r.3,
                "bias_pct": r.4,
                "verdict": r.5,
            })
        })
        .collect();

    // Chuỗi `Z-score` theo `sample_code` để đánh giá 7 quy tắc `CALC-029`.
    let mut z_values: Vec<f64> = Vec::new();
    for row in &rows {
        if let Some(z) = row.3 {
            z_values.push(z);
        }
    }
    let trend_hits = evaluate_trend(&z_values, &TrendConfig::default())
        .unwrap_or_default()
        .iter()
        .map(|hit| {
            serde_json::json!({
                "rule": hit.rule.code(),
                "from_index": hit.from_index,
                "to_index": hit.to_index,
            })
        })
        .collect::<Vec<_>>();

    Ok(ApiResponse::ok(serde_json::json!({
        "chart_type": q.chart_type.unwrap_or_else(|| "SHEWHART".to_owned()),
        "round_id": id,
        "series": series,
        "excluded_void_rounds": true,
        "trend_rules": trend_hits,
        "trend_rule_catalog": trend_rule_catalog(),
        "qc_levels": match QcLevels::default() { QcLevels::Two => "TWO", QcLevels::Three => "THREE" },
    })))
}

/// Danh mục 7 quy tắc chuỗi EQA (`XN.QTQL.016-BM.01` mục 5.3.6).
fn trend_rule_catalog() -> Vec<&'static str> {
    vec![
        "1_3s", "2of3_2s", "4of5_1s", "6T", "9_x", "8x_10x", "14T_alt",
    ]
}

/// Dữ liệu JSON phiếu xem xét `XN.QTQL.016-BM.01` kèm mã băm toàn vẹn.
async fn review_form(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let row = sqlx::query(
        r#"
        SELECT COALESCE(r.review_form_json, '{}'::jsonb) AS review_form_json,
               r.phase, r.integrity_hash::text AS integrity_hash,
               r.round_code, r.received_date, r.analyzed_date, r.report_received_date,
               r.assigned_to, u_to.full_name AS assigned_to_name,
               u_to.employee_code AS assigned_to_code,
               r.assigned_by, u_by.full_name AS assigned_by_name, r.assigned_at
        FROM public.eqa_rounds r
        LEFT JOIN public.users u_to
          ON u_to.tenant_id = r.tenant_id AND u_to.id = r.assigned_to
        LEFT JOIN public.users u_by
          ON u_by.tenant_id = r.tenant_id AND u_by.id = r.assigned_by
        WHERE r.tenant_id = $1 AND r.id = $2
        "#,
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "review form"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy đợt EQA."))?;
    let ids = sqlx::query_scalar::<_, Uuid>(
        "SELECT e.id FROM public.eqa_results e JOIN public.eqa_rounds r ON r.tenant_id=e.tenant_id AND r.id=e.round_id WHERE e.tenant_id=$1 AND e.round_id=$2 AND r.phase<>$3 ORDER BY e.sample_code",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(VOID)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "review form results"))?;
    let mut results = Vec::with_capacity(ids.len());
    for rid in ids {
        results.push(super::results::read_result(&mut tx, rid).await?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({
        "form_code": "XN.QTQL.016-BM.01",
        "round_id": id,
        "round_code": row.get::<String, _>("round_code"),
        "phase": row.get::<String, _>("phase"),
        "received_date": row.get::<Option<chrono::NaiveDate>, _>("received_date"),
        "analyzed_date": row.get::<Option<chrono::NaiveDate>, _>("analyzed_date"),
        "report_received_date": row.get::<Option<chrono::NaiveDate>, _>("report_received_date"),
        "assigned_to": row.get::<Option<Uuid>, _>("assigned_to"),
        "assigned_to_name": row.get::<Option<String>, _>("assigned_to_name"),
        "assigned_to_code": row.get::<Option<String>, _>("assigned_to_code"),
        "assigned_by": row.get::<Option<Uuid>, _>("assigned_by"),
        "assigned_by_name": row.get::<Option<String>, _>("assigned_by_name"),
        "assigned_at": row.get::<Option<chrono::DateTime<chrono::Utc>>, _>("assigned_at"),
        "review_form": row.get::<serde_json::Value, _>("review_form_json"),
        "results": results,
        "integrity_hash": row.get::<Option<String>, _>("integrity_hash"),
    })))
}

/// Kéo `u_bias` cho hồ sơ XNGTSD (`MOD-002`); đợt `VOID` không được kéo.
async fn mu_bias(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<serde_json::Value>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let row = sqlx::query_as::<_, (Option<f64>,Uuid,String,String)>(
        "SELECT e.u_bias,e.round_id,e.sample_code,e.peer_tier FROM public.eqa_results e JOIN public.eqa_rounds r ON r.tenant_id=e.tenant_id AND r.id=e.round_id WHERE e.tenant_id=$1 AND e.id=$2 AND r.phase<>$3",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .bind(VOID)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "mu bias"))?
    .ok_or_else(|| ApiError::not_found("Không có u_bias hợp lệ."))?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({
        "u_bias": row.0,
        "source_round_id": row.1,
        "source_sample_code": row.2,
        "peer_tier": row.3,
    })))
}
