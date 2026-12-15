use super::dto::{CreateResultRequest, ListResultsQuery};
use super::{ResultDto, VOID, ensure_eqa_enabled, ensure_read, map_calc, map_db};
use crate::state::AppState;
use axum::{
    Extension, Router,
    extract::{Path, Query, State},
};
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;
use vietqora_calc_engine::eqa::{AssessmentType, EqaAssessmentInput, PeerTier, assess};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/eqa/rounds/{round_id}/results",
        axum::routing::get(list),
    )
}

/// Bộ chuyển đổi loại đánh giá EQA (`QUANT` / `SEMI_QUANT` / `QUAL`).
pub(crate) fn assess_type(value: &str) -> Result<AssessmentType, ApiError> {
    match value {
        "QUANT" => Ok(AssessmentType::Quant),
        "SEMI_QUANT" => Ok(AssessmentType::SemiQuant),
        "QUAL" => Ok(AssessmentType::Qual),
        _ => Err(ApiError::validation(
            "assessment_type phải là QUANT, SEMI_QUANT hoặc QUAL.",
        )),
    }
}

/// Bộ chuyển đổi tầng Peer Group (`ALL_METHODS` / `SAME_INSTRUMENT`).
pub(crate) fn peer_tier(value: &str) -> Result<PeerTier, ApiError> {
    match value {
        "ALL_METHODS" => Ok(PeerTier::AllMethods),
        "SAME_INSTRUMENT" => Ok(PeerTier::SameInstrument),
        _ => Err(ApiError::validation("peer_tier không hợp lệ.")),
    }
}

/// Chặn `NaN`/`Inf` trước khi ghi xuống CSDL (`422 NON_FINITE_NUMBER`).
pub(crate) fn ensure_finite(value: Option<f64>, name: &str) -> Result<(), ApiError> {
    if value.is_some_and(|x| !x.is_finite()) {
        Err(ApiError::validation(format!("NON_FINITE_NUMBER: {name}.")))
    } else {
        Ok(())
    }
}

/// Kết quả đánh giá ISO 13528 đã chuẩn hóa để ghi xuống CSDL.
pub(crate) struct ComputedMetrics {
    pub z_score: Option<f64>,
    pub sdi: Option<f64>,
    pub bias_pct: Option<f64>,
    pub en_score: Option<f64>,
    pub verdict: String,
    pub is_assessable: bool,
}

pub(crate) fn compute(req: &CreateResultRequest) -> Result<ComputedMetrics, ApiError> {
    let assessment = assess(&EqaAssessmentInput {
        assessment_type: assess_type(&req.assessment_type)?,
        sample_code: req.sample_code.clone(),
        lab_value: req.lab_value,
        peer_mean: req.peer_mean,
        peer_sd: req.peer_sd,
        assigned_value: req.assigned_value,
        u_lab: req.u_lab,
        u_ref: req.u_ref,
        peer_qualitative: req.qualitative_expected.clone(),
        lab_qualitative: req.qualitative_reported.clone(),
        semi_quant_lab: req.semi_quant_lab,
        semi_quant_peer: req.semi_quant_peer,
        peer_tier: peer_tier(&req.peer_tier)?,
    })
    .map_err(map_calc)?;
    let verdict = format!("{:?}", assessment.verdict).to_ascii_uppercase();
    let (z_score, sdi, bias_pct, en_score) = match assessment.metrics {
        Some(m) => (Some(m.z_score), Some(m.sdi), m.bias_pct, m.en_score),
        None => (None, None, None, None),
    };
    Ok(ComputedMetrics {
        z_score,
        sdi,
        bias_pct,
        en_score,
        verdict,
        is_assessable: assessment.is_assessable,
    })
}

/// Đọc 1 kết quả EQA kèm trạng thái đợt cha (dùng cho list & analytics).
pub(crate) async fn read_result(tx: &mut TenantTx<'_>, id: Uuid) -> Result<ResultDto, ApiError> {
    let r: PgRow = sqlx::query("SELECT e.id,e.round_id,e.test_id,e.equipment_id,e.sample_code,e.assessment_type,e.peer_tier,e.lab_value,e.peer_mean,e.peer_sd,e.z_score,e.sdi,e.bias_pct,e.en_score,e.verdict,e.is_assessable,e.assigned_value,e.u_lab,e.u_ref,e.qualitative_expected,e.qualitative_reported,(to_jsonb(e)->>'semi_quant_lab')::integer AS semi_quant_lab,(to_jsonb(e)->>'semi_quant_peer')::integer AS semi_quant_peer,e.unit,e.note,e.capa_ticket_id,r.phase FROM public.eqa_results e JOIN public.eqa_rounds r ON r.tenant_id=e.tenant_id AND r.id=e.round_id WHERE e.tenant_id=$1 AND e.id=$2")
        .bind(tx.tenant_id())
        .bind(id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "read result"))?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy kết quả EQA."))?;
    let phase: String = r.get("phase");
    Ok(ResultDto {
        id: r.get("id"),
        round_id: r.get("round_id"),
        test_id: r.get("test_id"),
        equipment_id: r.get("equipment_id"),
        sample_code: r.get("sample_code"),
        assessment_type: r.get("assessment_type"),
        peer_tier: r.get("peer_tier"),
        lab_value: r.get("lab_value"),
        peer_mean: r.get("peer_mean"),
        peer_sd: r.get("peer_sd"),
        z_score: r.get("z_score"),
        sdi: r.get("sdi"),
        bias_pct: r.get("bias_pct"),
        en_score: r.get("en_score"),
        verdict: r.get("verdict"),
        is_assessable: r.get("is_assessable"),
        assigned_value: r.get("assigned_value"),
        u_lab: r.get("u_lab"),
        u_ref: r.get("u_ref"),
        qualitative_expected: r.get("qualitative_expected"),
        qualitative_reported: r.get("qualitative_reported"),
        semi_quant_lab: r.get("semi_quant_lab"),
        semi_quant_peer: r.get("semi_quant_peer"),
        unit: r.get("unit"),
        note: r.get("note"),
        capa_ticket_id: r.get("capa_ticket_id"),
        excluded_from_statistics: phase == VOID,
    })
}

async fn list(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(round_id): Path<Uuid>,
    Query(q): Query<ListResultsQuery>,
) -> Result<ApiResponse<Vec<ResultDto>>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let ids = sqlx::query_scalar::<_, Uuid>("SELECT e.id FROM public.eqa_results e JOIN public.eqa_rounds r ON r.tenant_id=e.tenant_id AND r.id=e.round_id WHERE e.tenant_id=$1 AND e.round_id=$2 AND ($3::text IS NULL OR e.sample_code=$3) AND ($4::uuid IS NULL OR e.test_id=$4) AND ($5::text IS NULL OR e.peer_tier=$5) AND ($6::bool OR r.phase<>$7) ORDER BY e.sample_code,e.created_at")
        .bind(tx.tenant_id())
        .bind(round_id)
        .bind(q.sample_code.as_deref())
        .bind(q.test_id)
        .bind(q.peer_tier.as_deref())
        .bind(q.include_void.unwrap_or(false))
        .bind(VOID)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "list results"))?;
    let mut out = Vec::with_capacity(ids.len());
    for id in ids {
        out.push(read_result(&mut tx, id).await?);
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}
