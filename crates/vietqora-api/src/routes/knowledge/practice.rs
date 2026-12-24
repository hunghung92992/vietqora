use super::guard::{MODULES, validate_content};
use crate::{routes::mod014_equipment::ensure_module_enabled, state::AppState};
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    routing::{get, post},
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use sqlx::FromRow;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, RoleCode, TenantContext, knowledge_mod_to_page_key};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/knowledge/items/{id}/practice",
            post(submit_practice),
        )
        .route("/api/v1/knowledge/practice/me", get(my_practice))
        .route("/api/v1/knowledge/practice/lab-summary", get(lab_summary))
}
#[derive(Debug, Deserialize)]
struct PracticeInput {
    score_pct: Option<f64>,
    answers_json: Value,
}
#[derive(Debug, FromRow, Serialize)]
struct PracticeLog {
    id: Uuid,
    module_code: String,
    item_id: Uuid,
    score_pct: f64,
    answers_json: Value,
    completed_at: DateTime<Utc>,
}
#[derive(Debug, FromRow)]
struct PracticeItem {
    tenant_id: Option<Uuid>,
    module_code: String,
    content_json: Value,
    status: String,
}

async fn submit_practice(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    Json(input): Json<PracticeInput>,
) -> Result<ApiResponse<PracticeLog>, ApiError> {
    ctx.ensure_lab_active()?;
    validate_content(&input.answers_json)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    // Không dùng FOR SHARE vì PostgreSQL áp dụng policy FOR UPDATE (chặn VIEWER & chặn non-super trên bài Global);
    // FK ON DELETE RESTRICT + trigger knowledge_practice_logs_guard_item_tenant đảm bảo toàn vẹn.
    let item = sqlx::query_as::<_, PracticeItem>(
        "SELECT tenant_id,module_code,content_json,status FROM public.knowledge_items WHERE id=$1",
    )
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(db_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy nội dung tri thức."))?;
    if item.tenant_id.is_some_and(|tenant| tenant != ctx.tenant_id) || item.status != "PUBLISHED" {
        return Err(ApiError::not_found(
            "Không tìm thấy nội dung tri thức đã xuất bản.",
        ));
    }
    if !MODULES.contains(&item.module_code.as_str()) {
        return Err(ApiError::forbidden());
    }
    if let Some(page_key) = knowledge_mod_to_page_key(&item.module_code)
        && !ctx.can_view_page(page_key)
    {
        return Err(ApiError::forbidden());
    }
    ensure_module_enabled(&mut tx, &ctx, &item.module_code).await?;
    let score = grade_quiz(&item.content_json, &input.answers_json)?
        .or(input.score_pct)
        .ok_or_else(|| ApiError::validation("Cần cung cấp điểm số hoặc đáp án quiz hợp lệ."))?;
    if !score.is_finite() || !(0.0..=100.0).contains(&score) {
        return Err(ApiError::validation(
            "score_pct phải nằm trong khoảng 0 đến 100.",
        ));
    }
    let row=sqlx::query_as::<_,PracticeLog>("INSERT INTO public.knowledge_practice_logs(tenant_id,user_id,module_code,item_id,score_pct,answers_json) VALUES($1,$2,$3,$4,$5,$6) RETURNING id,module_code,item_id,score_pct::float8 AS score_pct,answers_json,completed_at").bind(ctx.tenant_id).bind(ctx.user_id).bind(&item.module_code).bind(id).bind(score).bind(&input.answers_json).fetch_one(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(row))
}
fn grade_quiz(content: &Value, answers: &Value) -> Result<Option<f64>, ApiError> {
    let Some(quiz) = content.get("quiz").and_then(Value::as_array) else {
        return Ok(None);
    };
    if quiz.is_empty() {
        return Ok(None);
    }
    let submitted = answers
        .get("answers")
        .and_then(Value::as_array)
        .ok_or_else(|| ApiError::validation("answers_json.answers phải là danh sách đáp án."))?;
    if submitted.len() != quiz.len() {
        return Err(ApiError::validation("Số đáp án không khớp quiz."));
    }
    let correct = quiz
        .iter()
        .zip(submitted)
        .filter(|(question, answer)| {
            question
                .get("answer")
                .is_some_and(|expected| expected == *answer)
        })
        .count();
    Ok(Some((correct as f64 * 100.0) / (quiz.len() as f64)))
}
async fn my_practice(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<PracticeLog>>, ApiError> {
    ctx.ensure_lab_active()?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let rows=sqlx::query_as::<_,PracticeLog>("SELECT id,module_code,item_id,score_pct::float8 AS score_pct,answers_json,completed_at FROM public.knowledge_practice_logs WHERE tenant_id=$1 AND user_id=$2 ORDER BY completed_at DESC LIMIT 200").bind(ctx.tenant_id).bind(ctx.user_id).fetch_all(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(rows))
}
#[derive(Debug, Serialize, FromRow)]
struct LabStats {
    module_code: String,
    completed: i64,
    eligible_users: i64,
    completion_pct: f64,
    average_score_pct: Option<f64>,
}
async fn lab_summary(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<LabStats>>, ApiError> {
    ctx.ensure_lab_active()?;
    if !matches!(
        ctx.role,
        RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::Qa
    ) {
        return Err(ApiError::forbidden());
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    let rows=sqlx::query_as::<_,LabStats>("WITH eligible AS (SELECT count(*)::bigint AS users FROM public.users WHERE tenant_id=$1 AND is_active), per_module AS (SELECT logs.module_code,count(*)::bigint AS completed,count(DISTINCT logs.user_id)::bigint AS learners,avg(logs.score_pct)::float8 AS average_score_pct FROM public.knowledge_practice_logs AS logs JOIN public.users AS active_users ON active_users.id=logs.user_id AND active_users.tenant_id=logs.tenant_id AND active_users.is_active WHERE logs.tenant_id=$1 GROUP BY logs.module_code) SELECT modules.module_code,COALESCE(per_module.completed,0)::bigint AS completed,eligible.users AS eligible_users,CASE WHEN eligible.users=0 THEN 0::float8 ELSE 100.0*COALESCE(per_module.learners,0)::float8/eligible.users::float8 END AS completion_pct,per_module.average_score_pct FROM unnest($2::text[]) AS modules(module_code) CROSS JOIN eligible LEFT JOIN per_module ON per_module.module_code=modules.module_code ORDER BY modules.module_code").bind(ctx.tenant_id).bind(&MODULES[..]).fetch_all(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(rows))
}
fn db_error(e: sqlx::Error) -> ApiError {
    if let Some(db) = e.as_database_error() {
        if db.code().as_deref() == Some("42501") {
            return ApiError::forbidden();
        }
        if db.code().as_deref() == Some("23514") {
            return ApiError::validation("Dữ liệu tự luyện không hợp lệ.");
        }
    }
    tracing::error!(error=%e,"knowledge practice database error");
    ApiError::database_unavailable()
}
