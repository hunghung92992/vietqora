//! MOD-003 — Nội kiểm IQC Nâng cao (`CLSI C24`, 5 bước).
//!
//! Boilerplate CRUD cho `iqc_chains` (Danh mục & Lô chuẩn — bước 1) và
//! đánh giá Westgard động cơ `vietqora-calc-engine` (bước 4) trên
//! `iqc_measurements` của một lượt chạy (`iqc_runs`), lưu vi phạm vào
//! `iqc_violations`. Toàn bộ truy vấn qua `TenantTx` (RLS).
//!
//! Phân quyền: đọc — mọi role; ghi — `check_module_permission("MOD-003")`
//! hoặc `SUPERADMIN`.

use axum::extract::{Path, State};
use axum::http::StatusCode;
use axum::routing::{get, post};
use axum::{Extension, Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vietqora_calc_engine::iqc::westgard::{self, QcPoint, ScopeMode, WestgardConfig};
use vietqora_shared::response::ApiResponse;
use vietqora_shared::roles::RoleCode;
use vietqora_shared::tenant::TenantContext;
use vietqora_shared::{ApiError, RuleSeverity};

use crate::auth::rbac;
use crate::auth::tenant_tx::begin_with_tenant;
use crate::state::AppState;

const MODULE_CODE: &str = "MOD-003";

pub fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/iqc/chains",
            get(list_chains).post(create_chain),
        )
        .route(
            "/api/v1/iqc/chains/{id}",
            get(get_chain).delete(delete_chain),
        )
        .route("/api/v1/iqc/chains/{id}/evaluate", post(evaluate_chain))
}

// ------------------------------- DTO ----------------------------------------

#[derive(Debug, Serialize)]
pub struct ChainDto {
    pub id: Uuid,
    pub lab_id: Uuid,
    pub analyte_id: Uuid,
    pub instrument_id: Uuid,
    pub method_id: Uuid,
    pub qc_material_id: Uuid,
    pub display_color: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateChainRequest {
    pub lab_id: Uuid,
    pub analyte_id: Uuid,
    pub instrument_id: Uuid,
    pub method_id: Uuid,
    pub qc_material_id: Uuid,
    pub display_color: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct EvaluateChainRequest {
    /// Ngày chạy dạng `YYYY-MM-DD` — truy `iqc_runs` (lab, run_date, run_index).
    pub run_date: String,
    pub run_index: i16,
}

#[derive(Debug, Serialize)]
pub struct MeasurementEvaluationDto {
    pub measurement_id: Uuid,
    pub level_no: i16,
    pub sdi: f64,
    pub eval_status: String,
    pub warnings: Vec<String>,
    pub rejections: Vec<String>,
    pub across_level: Vec<String>,
    pub stop_release_required: bool,
}

#[derive(Debug, Serialize)]
pub struct EvaluateChainResponse {
    pub run_id: Uuid,
    pub engine_version: String,
    pub evaluated: usize,
    pub evaluations: Vec<MeasurementEvaluationDto>,
}

type ChainRow = (
    Uuid, Uuid, Uuid, Uuid, Uuid, Uuid, Option<String>, bool,
);

fn chain_into_dto(row: ChainRow) -> ChainDto {
    let (id, lab_id, analyte_id, instrument_id, method_id, qc_material_id, display_color, is_active) =
        row;
    ChainDto {
        id,
        lab_id,
        analyte_id,
        instrument_id,
        method_id,
        qc_material_id,
        display_color,
        is_active,
    }
}

// ------------------------------ Handlers ------------------------------------

/// `GET /api/v1/iqc/chains` — danh sách chuỗi IQC của Lab hiện tại (RLS).
async fn list_chains(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<Json<ApiResponse<Vec<ChainDto>>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows = sqlx::query_as::<_, ChainRow>(
        r#"
        select id, lab_id, analyte_id, instrument_id, method_id, qc_material_id,
               display_color, is_active
        from public.iqc_chains
        where deleted_at is null
        order by created_at_utc desc
        limit 500
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(chain_into_dto).collect(),
    )))
}

/// `GET /api/v1/iqc/chains/:id` — chi tiết một chuỗi IQC.
async fn get_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<ChainDto>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, ChainRow>(
        r#"
        select id, lab_id, analyte_id, instrument_id, method_id, qc_material_id,
               display_color, is_active
        from public.iqc_chains
        where id = $1 and deleted_at is null
        "#,
    )
    .bind(id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC."))?;

    Ok(Json(ApiResponse::ok(chain_into_dto(row))))
}

/// `POST /api/v1/iqc/chains` — tạo chuỗi IQC mới (bước 1 CLSI C24).
async fn create_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateChainRequest>,
) -> Result<(StatusCode, Json<ApiResponse<ChainDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;

    let row = sqlx::query_as::<_, ChainRow>(
        r#"
        insert into public.iqc_chains (
            lab_id, analyte_id, instrument_id, method_id, qc_material_id, display_color
        )
        values ($1, $2, $3, $4, $5, $6)
        returning id, lab_id, analyte_id, instrument_id, method_id, qc_material_id,
                  display_color, is_active
        "#,
    )
    .bind(body.lab_id)
    .bind(body.analyte_id)
    .bind(body.instrument_id)
    .bind(body.method_id)
    .bind(body.qc_material_id)
    .bind(body.display_color)
    .fetch_one(&state.db)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(chain_into_dto(row)))))
}

/// `DELETE /api/v1/iqc/chains/:id` — soft-delete chuỗi IQC.
async fn delete_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    require_write_access(&state, &ctx).await?;

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let result = sqlx::query(
        "update public.iqc_chains set deleted_at = now() where id = $1 and deleted_at is null",
    )
    .bind(id)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Không tìm thấy chuỗi IQC."));
    }
    Ok(Json(ApiResponse::ok(())))
}

/// `POST /api/v1/iqc/chains/:id/evaluate` — bước 4 CLSI C24: chạy động cơ
/// Westgard (`CALC-003`) trên các điểm đo của lượt chạy, lưu vi phạm.
async fn evaluate_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
    Json(body): Json<EvaluateChainRequest>,
) -> Result<Json<ApiResponse<EvaluateChainResponse>>, ApiError> {
    rbac::check_module_permission(&state.db, &ctx, MODULE_CODE).await?;
    if !is_valid_run_date(&body.run_date) {
        return Err(ApiError::validation("run_date phải có định dạng YYYY-MM-DD."));
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;

    // 1) Tìm lượt chạy.
    let run_id: Uuid = sqlx::query_scalar(
        "select id from public.iqc_runs
         where lab_id = (select lab_id from public.iqc_chains where id = $1)
           and run_date = $2 and run_index = $3",
    )
    .bind(chain_id)
    .bind(body.run_date)
    .bind(body.run_index)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy lượt chạy IQC."))?;

    // 2) Cấu hình Westgard của chuỗi (scope mode).
    let scope: String = sqlx::query_scalar(
        "select westgard_scope_mode from public.iqc_westgard_configs
         where chain_id = $1 and is_active",
    )
    .bind(chain_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .unwrap_or_else(|| "WITHIN_LEVEL".to_owned());
    let scope_mode = match scope.as_str() {
        "ACROSS_LEVEL" | "BOTH" => ScopeMode::WithinAndCrossLevel,
        _ => ScopeMode::WithinLevelOnly,
    };

    // 3) Điểm đo QC của chuỗi trong lượt chạy, đã quy đổi SDI (CALC-002 lưu sẵn).
    let measurements: Vec<(Uuid, i16, f64, bool)> = sqlx::query_as(
        r#"
        select id, level_no, sdi, is_excluded_from_stats
        from public.iqc_measurements
        where run_id = $1 and chain_id = $2 and deleted_at is null
        order by run_id, level_no, created_at_utc
        "#,
    )
    .bind(run_id)
    .bind(chain_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    // `run_key` dùng chung 1 cho lượt chạy; thứ tự cửa sổ theo level_no.
    let points: Vec<QcPoint> = measurements
        .iter()
        .map(|(_id, level_no, sdi, excluded)| QcPoint {
            run_key: 1,
            level_no: *level_no as u8,
            lot_key: chain_id.to_string(),
            sdi: *sdi,
            excluded: *excluded,
        })
        .collect();
    let evaluations = westgard::evaluate(
        &points,
        &WestgardConfig {
            scope_mode,
            ..WestgardConfig::default()
        },
    );

    // 4) Lưu trạng thái đánh giá + vi phạm; ghi `engine_version` để truy vết.
    let mut out = Vec::with_capacity(measurements.len());
    for ((mid, level_no, sdi, _), eval) in measurements.iter().zip(&evaluations) {
        let status = if eval.stop_release_required {
            "REJECTION"
        } else if !eval.warnings.is_empty() {
            "WARNING"
        } else {
            "PASS"
        };
        sqlx::query(
            "update public.iqc_measurements
             set eval_status = $2, engine_version = $3, updated_at_utc = now()
             where id = $1",
        )
        .bind(mid)
        .bind(status)
        .bind(vietqora_calc_engine::ENGINE_VERSION)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;

        // Thay bộ vi phạm cũ của điểm đo (đánh giá lại ghi đè).
        sqlx::query("delete from public.iqc_violations where measurement_id = $1")
            .bind(mid)
            .execute(&mut *tx)
            .await
            .map_err(|_| ApiError::database_unavailable())?;

        for (rule, severity) in rule_hits(eval) {
            let scope_db = if eval.across_level.contains(&rule) {
                "ACROSS_LEVEL"
            } else {
                "WITHIN_LEVEL"
            };
            sqlx::query(
                r#"
                insert into public.iqc_violations (measurement_id, rule_code, severity, scope)
                values ($1, $2, $3, $4)
                "#,
            )
            .bind(mid)
            .bind(rule.code())
            .bind(match severity {
                RuleSeverity::Warning => "WARNING",
                RuleSeverity::Rejection => "REJECTION",
            })
            .bind(scope_db)
            .execute(&mut *tx)
            .await
            .map_err(|_| ApiError::database_unavailable())?;
        }

        out.push(MeasurementEvaluationDto {
            measurement_id: *mid,
            level_no: *level_no,
            sdi: *sdi,
            eval_status: status.to_owned(),
            warnings: eval
                .warnings
                .iter()
                .map(|r| serde_json::to_string(r).unwrap_or_default())
                .collect(),
            rejections: eval
                .rejections
                .iter()
                .map(|r| serde_json::to_string(r).unwrap_or_default())
                .collect(),
            across_level: eval
                .across_level
                .iter()
                .map(|r| serde_json::to_string(r).unwrap_or_default())
                .collect(),
            stop_release_required: eval.stop_release_required,
        });
    }

    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok(Json(ApiResponse::ok(EvaluateChainResponse {
        run_id,
        engine_version: vietqora_calc_engine::ENGINE_VERSION.to_owned(),
        evaluated: out.len(),
        evaluations: out,
    })))
}

// ------------------------------ Helpers -------------------------------------

/// Cấm ghi nếu Lab chưa `LAB-04` (`lab_not_active`) và không có quyền ghi
/// module `MOD-003`.
async fn require_write_access(state: &AppState, ctx: &TenantContext) -> Result<(), ApiError> {
    if !ctx.lab_status.allows_business_access() {
        return Err(ApiError::lab_not_active());
    }
    if ctx.role != RoleCode::Superadmin {
        rbac::check_module_permission(&state.db, ctx, MODULE_CODE).await?;
    }
    Ok(())
}

/// Các vi phạm của một điểm đánh giá: (quy tắc, mức độ).
fn rule_hits(eval: &westgard::PointEvaluation) -> Vec<(vietqora_shared::WestgardRule, RuleSeverity)> {
    let mut hits = Vec::new();
    for r in &eval.rejections {
        hits.push((*r, RuleSeverity::Rejection));
    }
    for r in &eval.warnings {
        hits.push((*r, RuleSeverity::Warning));
    }
    hits
}

fn is_valid_run_date(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() == 10
        && b[4] == b'-'
        && b[7] == b'-'
        && b.iter().enumerate().all(|(i, c)| {
            i == 4 || i == 7 || c.is_ascii_digit()
        })
}

