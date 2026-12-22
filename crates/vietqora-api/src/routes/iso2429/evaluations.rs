use super::support::{
    audit, clean_text, constraint_error, db_error, edit_gate, module_gate, parse_sub_items,
    status_value, write_gate,
};
use crate::routes::validation::ensure_validation_zero_pii_json;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::patch,
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::{
    CriterionEvalInput, CriterionStatus, StarLevel, criterion_by_code, score_cabinet,
};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Debug, Deserialize)]
struct EvaluationPatch {
    status: String,
    #[serde(default)]
    #[allow(dead_code)]
    star_level: Option<i16>,
    sub_items_json: Value,
    comment: Option<String>,
    live_links_json: Option<Value>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/api/v1/iso2429/evaluations/{id}", patch(patch_evaluation))
}

async fn patch_evaluation(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
    Json(req): Json<EvaluationPatch>,
) -> Result<ApiResponse<Value>, ApiError> {
    write_gate(&ctx)?;
    let status = status_value(&req.status)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let row = sqlx::query("SELECT cabinet_id,chapter_no,criterion_code,status,sub_items_json,comment,live_links_json FROM public.iso2429_evaluations WHERE tenant_id=$1 AND id=$2 FOR UPDATE")
        .bind(tx.tenant_id())
        .bind(id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "load evaluation"))?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy tiêu chí 2429-BYT trong Lab."))?;
    let cabinet_id: Uuid = row
        .try_get("cabinet_id")
        .map_err(|e| db_error(e, "cabinet id"))?;
    let chapter: i16 = row
        .try_get("chapter_no")
        .map_err(|e| db_error(e, "chapter"))?;
    let criterion_code: String = row
        .try_get("criterion_code")
        .map_err(|e| db_error(e, "criterion code"))?;
    let old_status: Option<String> = row.try_get("status").ok();
    let locked: bool = sqlx::query_scalar(
        "SELECT status='LOCKED' FROM public.iso2429_cabinets WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tx.tenant_id())
    .bind(cabinet_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "cabinet lock"))?;
    if locked {
        return Err(ApiError::record_locked(
            "Tủ hồ sơ 2429-BYT đã LOCKED, không thể sửa tiêu chí.",
        ));
    }
    edit_gate(
        &ctx,
        u8::try_from(chapter).map_err(|_| ApiError::validation("Chương không hợp lệ."))?,
    )?;
    let def = criterion_by_code(&criterion_code)
        .map_err(|_| ApiError::validation("Mã tiêu chí không thuộc bộ 169 tiêu chí 2429-BYT."))?;
    let star_level: i16 = match def.star_level {
        StarLevel::None => 0,
        StarLevel::Star1 => 1,
        StarLevel::Star3 => 3,
    };
    let sub_items = parse_sub_items(&req.sub_items_json)?;
    let comment = match req.comment.as_deref() {
        Some(text) if !text.trim().is_empty() => Some(clean_text(text, "Nhận xét", 1, 4000)?),
        _ => None,
    };
    let scored = score_cabinet(&[CriterionEvalInput {
        criterion_code: criterion_code.clone(),
        status,
        sub_items,
        note: comment.clone(),
    }])
    .map_err(|e| ApiError::validation(format!("Dữ liệu chấm điểm không hợp lệ: {e}")))?;
    let earned = scored
        .traces
        .iter()
        .find(|t| t.criterion_code == criterion_code)
        .map_or(0.0, |t| t.earned);
    let links = match req.live_links_json {
        Some(val) => {
            ensure_validation_zero_pii_json(&val)?;
            val
        }
        None => row
            .try_get("live_links_json")
            .unwrap_or_else(|_| serde_json::json!([])),
    };
    sqlx::query("UPDATE public.iso2429_evaluations SET status=$3,star_level=$4,sub_items_json=$5,score=$6,comment=$7,live_links_json=$8,updated_at=now() WHERE tenant_id=$1 AND id=$2")
        .bind(tx.tenant_id())
        .bind(id)
        .bind(status_code(&status))
        .bind(star_level)
        .bind(&req.sub_items_json)
        .bind(earned)
        .bind(&comment)
        .bind(&links)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(constraint_error)?;
    audit(
        &mut tx,
        &headers,
        "UPDATE_ISO2429_EVALUATION",
        id,
        Some(serde_json::json!({"status": old_status})),
        serde_json::json!({"status": status_code(&status), "chapter_no": chapter, "score": earned}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({
        "id": id,
        "status": status_code(&status),
        "chapter_no": chapter,
        "cabinet_id": cabinet_id,
        "score": earned,
        "star_level": star_level
    })))
}

fn status_code(status: &CriterionStatus) -> &'static str {
    match status {
        CriterionStatus::Dat => "D",
        CriterionStatus::MotPhan => "MP",
        CriterionStatus::KhongDat => "K",
        CriterionStatus::KhongApDung => "KAD",
    }
}
