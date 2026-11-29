//! MOD-003 — Nội kiểm IQC Nâng cao (`CLSI C24`, 5 bước).
//!
//! Endpoint đầy đủ cho quy trình IQC:
//! 1. Danh mục: analyte, thiết bị, phương pháp, vật liệu QC, lô QC,
//!    chuỗi QC (`iqc_chains`), khoảng kiểm soát phiên bản hóa
//!    (`iqc_control_limits`).
//! 2. Cấu hình bộ quy tắc Westgard theo chuỗi (`iqc_westgard_configs`, JSONB).
//! 3. Vận hành: tạo lượt chạy (`iqc_runs`), nhập điểm QC
//!    (`iqc_measurements` — SDI tính bằng `CALC-002`, kẹp ±4 cho biểu đồ),
//!    đánh giá Westgard (`CALC-003`) lưu vi phạm `iqc_violations`.
//! 4. Vi phạm & khắc phục: danh sách vi phạm kèm thông tin điểm đo, ghi nhận
//!    CAPA nhanh (`corrective_note` trên `iqc_measurements`) hoặc CAPA chính
//!    thức qua `capa_incidents` (`source_type='IQC'`).
//!
//! Mọi truy vấn qua `TenantTx` (RLS role `vietqora_api` NOBYPASSRLS +
//! `app.current_tenant_id`). Phân quyền: đọc — mọi role xác thực; ghi —
//! `check_module_permission("MOD-003")` hoặc `SUPERADMIN`; Lab phải `LAB-04`.

use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use axum::routing::{delete, get, post, put};
use axum::{Extension, Json, Router};
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use vietqora_calc_engine::iqc::sdi as calc_sdi;
use vietqora_calc_engine::iqc::westgard::{self, QcPoint, ScopeMode, WestgardConfig};
use vietqora_shared::response::ApiResponse;
use vietqora_shared::roles::RoleCode;
use vietqora_shared::tenant::TenantContext;
use vietqora_shared::error::ErrorCode;
use vietqora_shared::{ApiError, RuleSeverity, WestgardRule};

use crate::auth::rbac;
use crate::auth::tenant_tx::begin_with_tenant;
use crate::state::AppState;

const MODULE_CODE: &str = "MOD-003";

pub fn router() -> Router<AppState> {
    Router::new()
        // Danh mục
        .route("/api/v1/iqc/analytes", get(list_analytes).post(create_analyte))
        .route("/api/v1/iqc/analytes/{id}", delete(delete_analyte))
        .route(
            "/api/v1/iqc/instruments",
            get(list_instruments).post(create_instrument),
        )
        .route("/api/v1/iqc/instruments/{id}", delete(delete_instrument))
        .route("/api/v1/iqc/methods", get(list_methods).post(create_method))
        .route("/api/v1/iqc/methods/{id}", delete(delete_method))
        .route(
            "/api/v1/iqc/materials",
            get(list_materials).post(create_material),
        )
        .route("/api/v1/iqc/materials/{id}", delete(delete_material))
        .route("/api/v1/iqc/lots", get(list_lots).post(create_lot))
        .route("/api/v1/iqc/lots/{id}", put(update_lot).delete(delete_lot))
        .route("/api/v1/iqc/chains", get(list_chains).post(create_chain))
        .route("/api/v1/iqc/chains/{id}", delete(delete_chain))
        // Cấu hình Westgard theo chuỗi
        .route(
            "/api/v1/iqc/chains/{id}/westgard-config",
            get(get_westgard_config)
                .put(upsert_westgard_config)
                .delete(delete_westgard_config),
        )
        // Khoảng kiểm soát phiên bản hóa
        .route(
            "/api/v1/iqc/chains/{id}/control-limits",
            get(list_control_limits).post(create_control_limit),
        )
        // Vận hành
        .route("/api/v1/iqc/runs", get(list_runs).post(create_run))
        .route(
            "/api/v1/iqc/chains/{id}/measurements",
            get(list_measurements).post(create_measurement),
        )
        .route("/api/v1/iqc/chains/{id}/evaluate", post(evaluate_chain))
        .route(
            "/api/v1/iqc/chains/{id}/measurements/{measurement_id}/corrective-note",
            put(update_corrective_note),
        )
        // Vi phạm + CAPA
        .route("/api/v1/iqc/violations", get(list_violations))
        .route(
            "/api/v1/iqc/violations/{id}/capa",
            post(create_violation_capa),
        )
}

// ============================ Validators ====================================

fn validate_non_empty(field: &str, value: &str, max: usize) -> Result<(), ApiError> {
    let v = value.trim();
    if v.is_empty() || v.chars().count() > max {
        return Err(ApiError::validation(format!(
            "{field} phải từ 1..{max} ký tự."
        )));
    }
    Ok(())
}

fn validate_date(field: &str, s: &str) -> Result<(), ApiError> {
    if chrono_like_date_valid(s) {
        Ok(())
    } else {
        Err(ApiError::validation(format!(
            "{field} phải có định dạng YYYY-MM-DD."
        )))
    }
}

fn chrono_like_date_valid(s: &str) -> bool {
    let b = s.as_bytes();
    if b.len() != 10 || b[4] != b'-' || b[7] != b'-' {
        return false;
    }
    if !b.iter().enumerate().all(|(i, c)| i == 4 || i == 7 || c.is_ascii_digit()) {
        return false;
    }
    let month: u32 = s[5..7].parse().unwrap_or(0);
    let day: u32 = s[8..10].parse().unwrap_or(0);
    (1..=12).contains(&month) && (1..=31).contains(&day)
}

// ============================ Analytes ======================================

type AnalyteRow = (
    Uuid,
    Uuid,
    String,
    String,
    Option<String>,
    Option<f64>,
    Option<f64>,
    Option<f64>,
    Option<String>,
    bool,
);

fn analyte_into_dto(r: AnalyteRow) -> AnalyteDto {
    let (
        id,
        lab_id,
        code,
        name,
        unit,
        tea_pct,
        allowable_bias_pct,
        allowable_cv_pct,
        quality_source,
        is_active,
    ) = r;
    AnalyteDto {
        id,
        lab_id,
        code,
        name,
        unit,
        tea_pct,
        allowable_bias_pct,
        allowable_cv_pct,
        quality_source,
        is_active,
    }
}

#[derive(Debug, Serialize)]
pub struct AnalyteDto {
    pub id: Uuid,
    pub lab_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit: Option<String>,
    pub tea_pct: Option<f64>,
    pub allowable_bias_pct: Option<f64>,
    pub allowable_cv_pct: Option<f64>,
    pub quality_source: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateAnalyteRequest {
    pub lab_id: Uuid,
    pub code: String,
    pub name: String,
    pub unit: Option<String>,
    pub tea_pct: Option<f64>,
    pub allowable_bias_pct: Option<f64>,
    pub allowable_cv_pct: Option<f64>,
    pub quality_source: Option<String>,
}

async fn list_analytes(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<Json<ApiResponse<Vec<AnalyteDto>>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows = sqlx::query_as::<_, AnalyteRow>(
        r#"
        select id, lab_id, code, name, unit, tea_pct::float8,
               allowable_bias_pct::float8, allowable_cv_pct::float8,
               quality_source, is_active
        from public.iqc_analytes
        where deleted_at is null
        order by code
        limit 500
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(analyte_into_dto).collect(),
    )))
}

async fn create_analyte(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateAnalyteRequest>,
) -> Result<(StatusCode, Json<ApiResponse<AnalyteDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;
    validate_non_empty("code", &body.code, 40)?;
    validate_non_empty("name", &body.name, 120)?;

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, AnalyteRow>(
        r#"
        insert into public.iqc_analytes (
            tenant_id, lab_id, code, name, unit, tea_pct,
            allowable_bias_pct, allowable_cv_pct, quality_source
        )
        values (app.current_tenant_id(), $1, $2, $3, $4, $5, $6, $7, $8)
        returning id, lab_id, code, name, unit, tea_pct::float8,
                  allowable_bias_pct::float8, allowable_cv_pct::float8,
                  quality_source, is_active
        "#,
    )
    .bind(body.lab_id)
    .bind(body.code.trim())
    .bind(body.name.trim())
    .bind(body.unit)
    .bind(body.tea_pct)
    .bind(body.allowable_bias_pct)
    .bind(body.allowable_cv_pct)
    .bind(body.quality_source)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique_violation("code đã tồn tại trong khu vực IQC này."))?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(analyte_into_dto(row)))))
}

async fn delete_analyte(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    soft_delete(&state, &ctx, CatalogTable::Analytes, id).await
}

// ============================ Instruments ===================================

#[derive(Debug, Serialize)]
pub struct InstrumentDto {
    pub id: Uuid,
    pub lab_id: Uuid,
    pub code: String,
    pub name: String,
    pub manufacturer: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateInstrumentRequest {
    pub lab_id: Uuid,
    pub code: String,
    pub name: String,
    pub manufacturer: Option<String>,
}

type InstrumentRow = (Uuid, Uuid, String, String, Option<String>, bool);

fn instrument_into_dto(r: InstrumentRow) -> InstrumentDto {
    let (id, lab_id, code, name, manufacturer, is_active) = r;
    InstrumentDto {
        id,
        lab_id,
        code,
        name,
        manufacturer,
        is_active,
    }
}

async fn list_instruments(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<Json<ApiResponse<Vec<InstrumentDto>>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows = sqlx::query_as::<_, InstrumentRow>(
        r#"
        select id, lab_id, code, name, manufacturer, is_active
        from public.iqc_instruments
        where deleted_at is null
        order by code
        limit 500
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(instrument_into_dto).collect(),
    )))
}

async fn create_instrument(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateInstrumentRequest>,
) -> Result<(StatusCode, Json<ApiResponse<InstrumentDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;
    validate_non_empty("code", &body.code, 40)?;
    validate_non_empty("name", &body.name, 120)?;

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, InstrumentRow>(
        r#"
        insert into public.iqc_instruments (tenant_id, lab_id, code, name, manufacturer)
        values (app.current_tenant_id(), $1, $2, $3, $4)
        returning id, lab_id, code, name, manufacturer, is_active
        "#,
    )
    .bind(body.lab_id)
    .bind(body.code.trim())
    .bind(body.name.trim())
    .bind(body.manufacturer)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique_violation("code thiết bị đã tồn tại trong khu vực IQC này."))?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(instrument_into_dto(row)))))
}

async fn delete_instrument(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    soft_delete(&state, &ctx, CatalogTable::Instruments, id).await
}

// ============================ Methods =======================================

#[derive(Debug, Serialize)]
pub struct MethodDto {
    pub id: Uuid,
    pub lab_id: Uuid,
    pub name: String,
    pub principle: Option<String>,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct CreateMethodRequest {
    pub lab_id: Uuid,
    pub name: String,
    pub principle: Option<String>,
}

type MethodRow = (Uuid, Uuid, String, Option<String>, bool);

fn method_into_dto(r: MethodRow) -> MethodDto {
    let (id, lab_id, name, principle, is_active) = r;
    MethodDto {
        id,
        lab_id,
        name,
        principle,
        is_active,
    }
}

async fn list_methods(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<Json<ApiResponse<Vec<MethodDto>>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows = sqlx::query_as::<_, MethodRow>(
        r#"
        select id, lab_id, name, principle, is_active
        from public.iqc_methods
        where deleted_at is null
        order by name
        limit 500
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(method_into_dto).collect(),
    )))
}

async fn create_method(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateMethodRequest>,
) -> Result<(StatusCode, Json<ApiResponse<MethodDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;
    validate_non_empty("name", &body.name, 120)?;

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, MethodRow>(
        r#"
        insert into public.iqc_methods (tenant_id, lab_id, name, principle)
        values (app.current_tenant_id(), $1, $2, $3)
        returning id, lab_id, name, principle, is_active
        "#,
    )
    .bind(body.lab_id)
    .bind(body.name.trim())
    .bind(body.principle)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique_violation("tên phương pháp đã tồn tại trong khu vực IQC này."))?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(method_into_dto(row)))))
}

async fn delete_method(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    soft_delete(&state, &ctx, CatalogTable::Methods, id).await
}

// ============================ QC Materials ==================================

#[derive(Debug, Serialize)]
pub struct MaterialDto {
    pub id: Uuid,
    pub lab_id: Uuid,
    pub name: String,
    pub manufacturer: Option<String>,
    pub levels_count: i16,
}

#[derive(Debug, Deserialize)]
pub struct CreateMaterialRequest {
    pub lab_id: Uuid,
    pub name: String,
    pub manufacturer: Option<String>,
    pub levels_count: Option<i16>,
}

type MaterialRow = (Uuid, Uuid, String, Option<String>, i16);

fn material_into_dto(r: MaterialRow) -> MaterialDto {
    let (id, lab_id, name, manufacturer, levels_count) = r;
    MaterialDto {
        id,
        lab_id,
        name,
        manufacturer,
        levels_count,
    }
}

async fn list_materials(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<Json<ApiResponse<Vec<MaterialDto>>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows = sqlx::query_as::<_, MaterialRow>(
        r#"
        select id, lab_id, name, manufacturer, levels_count
        from public.iqc_qc_materials
        where deleted_at is null
        order by name
        limit 500
        "#,
    )
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(material_into_dto).collect(),
    )))
}

async fn create_material(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateMaterialRequest>,
) -> Result<(StatusCode, Json<ApiResponse<MaterialDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;
    validate_non_empty("name", &body.name, 160)?;
    let levels_count = body.levels_count.unwrap_or(1);
    if !(1..=3).contains(&levels_count) {
        return Err(ApiError::validation("levels_count phải trong 1..3."));
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, MaterialRow>(
        r#"
        insert into public.iqc_qc_materials (tenant_id, lab_id, name, manufacturer, levels_count)
        values (app.current_tenant_id(), $1, $2, $3, $4)
        returning id, lab_id, name, manufacturer, levels_count
        "#,
    )
    .bind(body.lab_id)
    .bind(body.name.trim())
    .bind(body.manufacturer)
    .bind(levels_count)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique_violation("tên vật liệu QC đã tồn tại trong khu vực IQC này."))?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(material_into_dto(row)))))
}

async fn delete_material(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    soft_delete(&state, &ctx, CatalogTable::Materials, id).await
}

// ============================ QC Lots =======================================

#[derive(Debug, Serialize)]
pub struct LotDto {
    pub id: Uuid,
    pub qc_material_id: Uuid,
    pub lot_code: String,
    pub opened_date: Option<String>,
    pub closed_expiry_date: String,
    pub open_expiry_date: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateLotRequest {
    pub qc_material_id: Uuid,
    pub lot_code: String,
    pub closed_expiry_date: String,
    pub open_expiry_date: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateLotRequest {
    pub status: Option<String>,
    pub open_expiry_date: Option<String>,
}

type LotRow = (
    Uuid,
    Uuid,
    String,
    Option<String>,
    String,
    Option<String>,
    String,
);

fn lot_into_dto(r: LotRow) -> LotDto {
    let (id, qc_material_id, lot_code, opened_date, closed_expiry, open_expiry, status) = r;
    LotDto {
        id,
        qc_material_id,
        lot_code,
        opened_date,
        closed_expiry_date: closed_expiry,
        open_expiry_date: open_expiry,
        status,
    }
}

#[derive(Debug, Deserialize)]
pub struct ListLotsQuery {
    pub qc_material_id: Option<Uuid>,
}

async fn list_lots(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<ListLotsQuery>,
) -> Result<Json<ApiResponse<Vec<LotDto>>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows = sqlx::query_as::<_, LotRow>(
        r#"
        select id, qc_material_id, lot_code, opened_date::text,
               closed_expiry_date::text, open_expiry_date::text, status
        from public.iqc_qc_lots
        where deleted_at is null
          and ($1::uuid is null or qc_material_id = $1)
        order by closed_expiry_date desc
        limit 500
        "#,
    )
    .bind(q.qc_material_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(lot_into_dto).collect(),
    )))
}

async fn create_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateLotRequest>,
) -> Result<(StatusCode, Json<ApiResponse<LotDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;
    validate_non_empty("lot_code", &body.lot_code, 64)?;
    validate_date("closed_expiry_date", &body.closed_expiry_date)?;
    if let Some(d) = &body.open_expiry_date {
        validate_date("open_expiry_date", d)?;
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, LotRow>(
        r#"
        insert into public.iqc_qc_lots (tenant_id, qc_material_id, lot_code, closed_expiry_date, open_expiry_date)
        values (app.current_tenant_id(), $1, $2, $3::date, $4::date)
        returning id, qc_material_id, lot_code, opened_date::text,
                  closed_expiry_date::text, open_expiry_date::text, status
        "#,
    )
    .bind(body.qc_material_id)
    .bind(body.lot_code.trim())
    .bind(&body.closed_expiry_date)
    .bind(body.open_expiry_date)
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique_violation("lô QC với mã này đã tồn tại cho vật liệu."))?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(lot_into_dto(row)))))
}

async fn update_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    Json(body): Json<UpdateLotRequest>,
) -> Result<Json<ApiResponse<LotDto>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    if let Some(s) = &body.status {
        if !matches!(s.as_str(), "AVAILABLE" | "OPENED" | "EXPIRED" | "DEPLETED") {
            return Err(ApiError::validation(
                "status chỉ nhận AVAILABLE/OPENED/EXPIRED/DEPLETED.",
            ));
        }
    }
    if let Some(d) = &body.open_expiry_date {
        validate_date("open_expiry_date", d)?;
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, LotRow>(
        r#"
        update public.iqc_qc_lots
        set status = coalesce($2, status),
            open_expiry_date = coalesce($3::date, open_expiry_date)
        where id = $1 and deleted_at is null
        returning id, qc_material_id, lot_code, opened_date::text,
                  closed_expiry_date::text, open_expiry_date::text, status
        "#,
    )
    .bind(id)
    .bind(body.status)
    .bind(body.open_expiry_date)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy lô QC."))?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok(Json(ApiResponse::ok(lot_into_dto(row))))
}

async fn delete_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    soft_delete(&state, &ctx, CatalogTable::Lots, id).await
}

// ============================ Chains ========================================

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

type ChainRow = (Uuid, Uuid, Uuid, Uuid, Uuid, Uuid, Option<String>, bool);

fn chain_into_dto(r: ChainRow) -> ChainDto {
    let (id, lab_id, analyte_id, instrument_id, method_id, qc_material_id, display_color, is_active) = r;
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

async fn create_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateChainRequest>,
) -> Result<(StatusCode, Json<ApiResponse<ChainDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row = sqlx::query_as::<_, ChainRow>(
        r#"
        insert into public.iqc_chains (
            tenant_id, lab_id, analyte_id, instrument_id, method_id, qc_material_id, display_color
        )
        values (app.current_tenant_id(), $1, $2, $3, $4, $5, $6)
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
    .fetch_one(&mut *tx)
    .await
    .map_err(map_unique_violation("chuỗi QC trùng analyte/thiết bị/phương pháp/vật liệu đã tồn tại."))?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((StatusCode::CREATED, Json(ApiResponse::ok(chain_into_dto(row)))))
}

async fn delete_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    soft_delete(&state, &ctx, CatalogTable::Chains, id).await
}

// ======================= Westgard Config ====================================

#[derive(Debug, Serialize)]
pub struct WestgardConfigDto {
    pub id: Uuid,
    pub chain_id: Uuid,
    pub enabled_rules: Vec<String>,
    pub westgard_scope_mode: String,
    pub is_active: bool,
}

#[derive(Debug, Deserialize)]
pub struct UpsertWestgardConfigRequest {
    /// `None` = dùng đủ 12 quy tắc chuẩn.
    pub enabled_rules: Option<Vec<String>>,
    pub westgard_scope_mode: Option<String>,
}

async fn get_westgard_config(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
) -> Result<Json<ApiResponse<WestgardConfigDto>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row: Option<(Uuid, serde_json::Value, String, bool)> = sqlx::query_as(
        "select id, rules_json, westgard_scope_mode, is_active
         from public.iqc_westgard_configs
         where chain_id = $1 and is_active",
    )
    .bind(chain_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let (id, rules, scope, active) =
        row.unwrap_or((chain_id, serde_json::json!({}), "WITHIN_LEVEL".to_owned(), true));
    Ok(Json(ApiResponse::ok(WestgardConfigDto {
        id,
        chain_id,
        enabled_rules: parse_rules_json(&rules),
        westgard_scope_mode: scope,
        is_active: active,
    })))
}

fn parse_rules_json(v: &serde_json::Value) -> Vec<String> {
    v.as_array()
        .map(|arr| {
            arr.iter()
                .filter_map(|x| x.as_str().map(str::to_owned))
                .collect()
        })
        .unwrap_or_default()
}

async fn upsert_westgard_config(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
    Json(body): Json<UpsertWestgardConfigRequest>,
) -> Result<Json<ApiResponse<WestgardConfigDto>>, ApiError> {
    require_write_access(&state, &ctx).await?;

    let scope = body
        .westgard_scope_mode
        .clone()
        .unwrap_or_else(|| "WITHIN_LEVEL".to_owned());
    if !matches!(scope.as_str(), "WITHIN_LEVEL" | "ACROSS_LEVEL" | "BOTH") {
        return Err(ApiError::validation(
            "westgard_scope_mode chỉ nhận WITHIN_LEVEL/ACROSS_LEVEL/BOTH.",
        ));
    }
    // Xác thực từng mã quy tắc bằng `WestgardRule::from_code` (calc-engine).
    if let Some(rules) = &body.enabled_rules {
        if rules.is_empty() {
            return Err(ApiError::validation(
                "enabled_rules không được rỗng (dùng null để áp đủ 12 quy tắc chuẩn).",
            ));
        }
        for r in rules {
            if WestgardRule::from_code(r).is_none() {
                return Err(ApiError::validation(format!(
                    "mã quy tắc không hợp lệ: {r}"
                )));
            }
        }
    }

    let rules_json = match &body.enabled_rules {
        Some(rules) => serde_json::to_value(rules).unwrap_or(serde_json::json!({})),
        None => serde_json::json!({}),
    };

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row: (Uuid, serde_json::Value, String, bool) = sqlx::query_as(
        r#"
        insert into public.iqc_westgard_configs (tenant_id, chain_id, rules_json, westgard_scope_mode)
        values (app.current_tenant_id(), $1, $2, $3)
        on conflict (tenant_id, chain_id) do update
        set rules_json = excluded.rules_json,
            westgard_scope_mode = excluded.westgard_scope_mode,
            is_active = true,
            updated_at_utc = now()
        returning id, rules_json, westgard_scope_mode, is_active
        "#,
    )
    .bind(chain_id)
    .bind(&rules_json)
    .bind(&scope)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok(Json(ApiResponse::ok(WestgardConfigDto {
        id: row.0,
        chain_id,
        enabled_rules: parse_rules_json(&row.1),
        westgard_scope_mode: row.2,
        is_active: row.3,
    })))
}

async fn delete_westgard_config(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let result = sqlx::query("delete from public.iqc_westgard_configs where chain_id = $1")
        .bind(chain_id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;
    if result.rows_affected() == 0 {
        return Err(ApiError::not_found("Chuỗi chưa có cấu hình Westgard."));
    }
    Ok(Json(ApiResponse::ok(())))
}

// ======================= Control Limits =====================================

#[derive(Debug, Serialize)]
pub struct ControlLimitDto {
    pub id: Uuid,
    pub chain_id: Uuid,
    pub lot_id: Uuid,
    pub level_no: i16,
    pub mfg_mean: Option<f64>,
    pub mean: f64,
    pub sd: f64,
    pub effective_from: String,
    pub effective_to: Option<String>,
    pub status: String,
}

#[derive(Debug, Deserialize)]
pub struct CreateControlLimitRequest {
    pub lot_id: Uuid,
    pub level_no: i16,
    pub mfg_mean: Option<f64>,
    pub mean: f64,
    pub sd: f64,
    pub effective_from: String,
}

async fn list_control_limits(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
    Query(q): Query<ListLimitsQuery>,
) -> Result<Json<ApiResponse<Vec<ControlLimitDto>>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows: Vec<(Uuid, Uuid, i16, Option<f64>, f64, f64, String, Option<String>, String)> =
        sqlx::query_as(
            r#"
            select id, lot_id, level_no, mfg_mean::float8, mean::float8, sd::float8,
                   effective_from::text, effective_to::text, status
            from public.iqc_control_limits
            where chain_id = $1
              and ($2::uuid is null or lot_id = $2)
            order by level_no, effective_from desc
            limit 500
            "#,
        )
        .bind(chain_id)
        .bind(q.lot_id)
        .fetch_all(&mut *tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter()
            .map(
                |(id, lot_id, level_no, mfg_mean, mean, sd, from, to, status)| ControlLimitDto {
                    id,
                    chain_id,
                    lot_id,
                    level_no,
                    mfg_mean,
                    mean,
                    sd,
                    effective_from: from,
                    effective_to: to,
                    status,
                },
            )
            .collect(),
    )))
}

#[derive(Debug, Deserialize)]
pub struct ListLimitsQuery {
    pub lot_id: Option<Uuid>,
}

async fn create_control_limit(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
    Json(body): Json<CreateControlLimitRequest>,
) -> Result<(StatusCode, Json<ApiResponse<ControlLimitDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;
    validate_date("effective_from", &body.effective_from)?;
    if !(1..=3).contains(&body.level_no) {
        return Err(ApiError::validation("level_no phải trong 1..3."));
    }
    if body.sd <= 0.0 || !body.sd.is_finite() || !body.mean.is_finite() {
        return Err(ApiError::validation("mean/sd không hợp lệ (sd > 0)."));
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    // Đóng phiên bản cũ EFFECTIVE cho cùng (chain, lot, level) — phiên bản hóa.
    sqlx::query(
        r#"
        update public.iqc_control_limits
        set status = 'SUPERSEDED',
            effective_to = greatest(effective_from, $2::date - 1),
            updated_at_utc = now()
        where chain_id = $1 and lot_id = $3 and level_no = $4
          and status = 'EFFECTIVE'
        "#,
    )
    .bind(chain_id)
    .bind(&body.effective_from)
    .bind(body.lot_id)
    .bind(body.level_no)
    .execute(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let row: (Uuid, f64, f64, String) = sqlx::query_as(
        r#"
        insert into public.iqc_control_limits
            (tenant_id, chain_id, lot_id, level_no, mfg_mean, mean, sd, effective_from, created_by)
        values (app.current_tenant_id(), $1, $2, $3, $4, $5, $6, $7::date, $8)
        returning id, mean::float8, sd::float8, effective_from::text
        "#,
    )
    .bind(chain_id)
    .bind(body.lot_id)
    .bind(body.level_no)
    .bind(body.mfg_mean)
    .bind(body.mean)
    .bind(body.sd)
    .bind(&body.effective_from)
    .bind(ctx.user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(ControlLimitDto {
            id: row.0,
            chain_id,
            lot_id: body.lot_id,
            level_no: body.level_no,
            mfg_mean: body.mfg_mean,
            mean: row.1,
            sd: row.2,
            effective_from: row.3,
            effective_to: None,
            status: "EFFECTIVE".to_owned(),
        })),
    ))
}

// ============================ Runs ==========================================

#[derive(Debug, Serialize)]
pub struct RunDto {
    pub id: Uuid,
    pub lab_id: Uuid,
    pub run_date: String,
    pub run_index: i16,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateRunRequest {
    pub lab_id: Uuid,
    pub run_date: String,
    pub run_index: i16,
    pub notes: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListRunsQuery {
    pub lab_id: Option<Uuid>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
}

async fn list_runs(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<ListRunsQuery>,
) -> Result<Json<ApiResponse<Vec<RunDto>>>, ApiError> {
    if let Some(d) = &q.from_date {
        validate_date("from_date", d)?;
    }
    if let Some(d) = &q.to_date {
        validate_date("to_date", d)?;
    }
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows: Vec<(Uuid, Uuid, String, i16, Option<String>)> = sqlx::query_as(
        r#"
        select id, lab_id, run_date::text, run_index, notes
        from public.iqc_runs
        where ($1::uuid is null or lab_id = $1)
          and ($2::date is null or run_date >= $2::date)
          and ($3::date is null or run_date <= $3::date)
        order by run_date desc, run_index desc
        limit 500
        "#,
    )
    .bind(q.lab_id)
    .bind(q.from_date)
    .bind(q.to_date)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter()
            .map(|(id, lab_id, run_date, run_index, notes)| RunDto {
                id,
                lab_id,
                run_date,
                run_index,
                notes,
            })
            .collect(),
    )))
}

async fn create_run(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Json(body): Json<CreateRunRequest>,
) -> Result<(StatusCode, Json<ApiResponse<RunDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;
    validate_date("run_date", &body.run_date)?;
    if body.run_index < 1 {
        return Err(ApiError::validation("run_index phải >= 1."));
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row: (Uuid, String, i16) = sqlx::query_as(
        r#"
        insert into public.iqc_runs (tenant_id, lab_id, run_date, run_index, entered_by, notes)
        values (app.current_tenant_id(), $1, $2::date, $3, $4, $5)
        on conflict (lab_id, run_date, run_index) do update
        set notes = coalesce(excluded.notes, iqc_runs.notes),
            entered_by = excluded.entered_by,
            updated_at_utc = now()
        returning id, run_date::text, run_index
        "#,
    )
    .bind(body.lab_id)
    .bind(&body.run_date)
    .bind(body.run_index)
    .bind(ctx.user_id)
    .bind(body.notes.as_deref())
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(RunDto {
            id: row.0,
            lab_id: body.lab_id,
            run_date: row.1,
            run_index: row.2,
            notes: body.notes,
        })),
    ))
}

// ========================= Measurements =====================================

#[derive(Debug, Serialize)]
pub struct MeasurementDto {
    pub id: Uuid,
    pub run_id: Uuid,
    pub chain_id: Uuid,
    pub lot_id: Uuid,
    pub level_no: i16,
    pub measured_value: f64,
    pub sdi: f64,
    pub plot_sdi: f64,
    pub is_excluded_from_stats: bool,
    pub eval_status: String,
    pub corrective_note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct CreateMeasurementRequest {
    pub run_date: String,
    pub run_index: i16,
    pub lot_id: Uuid,
    pub level_no: i16,
    pub measured_value: f64,
    /// Đánh dấu loại khỏi thống kê (bắt buộc kèm `exclusion_reason`).
    pub is_excluded_from_stats: Option<bool>,
    pub exclusion_reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListMeasurementsQuery {
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub lot_id: Option<Uuid>,
    pub level_no: Option<i16>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateCorrectiveNoteRequest {
    pub corrective_note: String,
}

/// Điểm QC cho biểu đồ Levey-Jennings: kèm ngày/lượt chạy, mã lô và các quy
/// tắc Westgard đã ghi nhận (`iqc_violations`).
#[derive(Debug, Serialize)]
pub struct MeasurementPointDto {
    pub id: Uuid,
    pub run_id: Uuid,
    pub run_date: String,
    pub run_index: i16,
    pub lot_id: Uuid,
    pub lot_code: String,
    pub level_no: i16,
    pub measured_value: f64,
    pub sdi: f64,
    pub plot_sdi: f64,
    pub is_excluded_from_stats: bool,
    pub eval_status: String,
    pub rules: Vec<String>,
    pub corrective_note: Option<String>,
}

type MeasurementPointRow = (
    Uuid,
    Uuid,
    String,
    i16,
    Uuid,
    String,
    i16,
    f64,
    f64,
    bool,
    String,
    Vec<String>,
    Option<String>,
);

async fn list_measurements(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
    Query(q): Query<ListMeasurementsQuery>,
) -> Result<Json<ApiResponse<Vec<MeasurementPointDto>>>, ApiError> {
    if let Some(d) = &q.from_date {
        validate_date("from_date", d)?;
    }
    if let Some(d) = &q.to_date {
        validate_date("to_date", d)?;
    }
    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows: Vec<MeasurementPointRow> = sqlx::query_as(
        r#"
        select m.id, m.run_id, r.run_date::text, r.run_index, m.lot_id, l.lot_code,
               m.level_no, m.measured_value::float8, m.sdi::float8,
               m.is_excluded_from_stats, m.eval_status,
               coalesce(
                 (select array_agg(v.rule_code::text order by v.severity desc, v.rule_code)
                  from public.iqc_violations v where v.measurement_id = m.id),
                 '{}'::text[]
               ),
               m.corrective_note
        from public.iqc_measurements m
        join public.iqc_runs r on r.id = m.run_id
        join public.iqc_qc_lots l on l.id = m.lot_id
        where m.chain_id = $1 and m.deleted_at is null
          and ($2::date is null or r.run_date >= $2::date)
          and ($3::date is null or r.run_date <= $3::date)
          and ($4::uuid is null or m.lot_id = $4)
          and ($5::smallint is null or m.level_no = $5)
        order by r.run_date, r.run_index, m.level_no
        limit 1000
        "#,
    )
    .bind(chain_id)
    .bind(q.from_date)
    .bind(q.to_date)
    .bind(q.lot_id)
    .bind(q.level_no)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter()
            .map(
                |(
                    id,
                    run_id,
                    run_date,
                    run_index,
                    lot_id,
                    lot_code,
                    level_no,
                    measured_value,
                    sdi,
                    is_excluded_from_stats,
                    eval_status,
                    rules,
                    corrective_note,
                )| MeasurementPointDto {
                    id,
                    run_id,
                    run_date,
                    run_index,
                    lot_id,
                    lot_code,
                    level_no,
                    measured_value,
                    sdi,
                    plot_sdi: sdi.clamp(-calc_sdi::PLOT_CLAMP, calc_sdi::PLOT_CLAMP),
                    is_excluded_from_stats,
                    eval_status,
                    rules,
                    corrective_note,
                },
            )
            .collect(),
    )))
}

type MeasurementRow = (
    Uuid,
    Uuid,
    Uuid,
    Uuid,
    i16,
    f64,
    f64,
    bool,
    String,
    Option<String>,
);

fn measurement_into_dto(r: MeasurementRow) -> MeasurementDto {
    let (
        id,
        run_id,
        chain_id,
        lot_id,
        level_no,
        measured_value,
        sdi,
        is_excluded,
        eval_status,
        corrective_note,
    ) = r;
    MeasurementDto {
        id,
        run_id,
        chain_id,
        lot_id,
        level_no,
        measured_value,
        sdi,
        plot_sdi: sdi.clamp(-calc_sdi::PLOT_CLAMP, calc_sdi::PLOT_CLAMP),
        is_excluded_from_stats: is_excluded,
        eval_status,
        corrective_note,
    }
}

async fn create_measurement(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
    Json(body): Json<CreateMeasurementRequest>,
) -> Result<(StatusCode, Json<ApiResponse<MeasurementDto>>), ApiError> {
    require_write_access(&state, &ctx).await?;
    validate_date("run_date", &body.run_date)?;
    if body.run_index < 1 {
        return Err(ApiError::validation("run_index phải >= 1."));
    }
    if !(1..=3).contains(&body.level_no) {
        return Err(ApiError::validation("level_no phải trong 1..3."));
    }
    if !body.measured_value.is_finite() {
        return Err(ApiError::validation("measured_value phải là số hữu hạn."));
    }
    let excluded = body.is_excluded_from_stats.unwrap_or(false);
    if excluded && body.exclusion_reason.as_deref().unwrap_or("").trim().is_empty() {
        return Err(ApiError::validation(
            "exclusion_reason bắt buộc khi is_excluded_from_stats = true.",
        ));
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;

    // 1) Chuỗi phải tồn tại và đang hoạt động.
    let (chain_lab_id, chain_active): (Uuid, bool) = sqlx::query_as(
        "select lab_id, is_active from public.iqc_chains where id = $1 and deleted_at is null",
    )
    .bind(chain_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy chuỗi IQC."))?;
    if !chain_active {
        return Err(ApiError::new(
            ErrorCode::Conflict,
            "Chuỗi IQC đã ngưng hoạt động, không thể nhập điểm mới.",
        ));
    }

    // 2) Khoảng kiểm soát EFFECTIVE cho (chain, lot, level) áp dụng tại run_date.
    let (limit_id, mean, sd): (Uuid, f64, f64) = sqlx::query_as(
        r#"
        select id, mean::float8, sd::float8
        from public.iqc_control_limits
        where chain_id = $1 and lot_id = $2 and level_no = $3
          and status = 'EFFECTIVE' and effective_from <= $4::date
        order by effective_from desc
        limit 1
        "#,
    )
    .bind(chain_id)
    .bind(body.lot_id)
    .bind(body.level_no)
    .bind(&body.run_date)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| {
        ApiError::validation(
            "Chưa có khoảng kiểm soát EFFECTIVE cho (chuỗi, lô, mức) tại ngày chạy. Hãy tạo control limit trước.",
        )
    })?;

    // 3) Đảm bảo lượt chạy tồn tại (tạo mới nếu chưa có).
    let run_id: Uuid = sqlx::query_scalar(
        r#"
        insert into public.iqc_runs (tenant_id, lab_id, run_date, run_index, entered_by)
        values (app.current_tenant_id(), $1, $2::date, $3, $4)
        on conflict (lab_id, run_date, run_index) do update
        set entered_by = excluded.entered_by, updated_at_utc = now()
        returning id
        "#,
    )
    .bind(chain_lab_id)
    .bind(&body.run_date)
    .bind(body.run_index)
    .bind(ctx.user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    // 4) SDI bằng CALC-002 (kẹp ±4 cho plot).
    let sdi_calc = calc_sdi::sdi(body.measured_value, mean, sd)
        .map_err(|_| ApiError::new(ErrorCode::CalculationError, "Không tính được SDI."))?;

    // 5) Nhập điểm; chống nhập trùng (run, chain, level).
    let row: (Uuid, f64) = sqlx::query_as(
        r#"
        insert into public.iqc_measurements (
            tenant_id, run_id, chain_id, lot_id, control_limit_id, level_no,
            measured_value, sdi, is_excluded_from_stats, exclusion_reason,
            eval_status, created_by
        )
        values (app.current_tenant_id(), $1, $2, $3, $4, $5, $6, $7, $8, $9, 'PENDING', $10)
        on conflict (run_id, chain_id, level_no) where deleted_at is null do update
        set measured_value = excluded.measured_value,
            sdi = excluded.sdi,
            control_limit_id = excluded.control_limit_id,
            lot_id = excluded.lot_id,
            is_excluded_from_stats = excluded.is_excluded_from_stats,
            exclusion_reason = excluded.exclusion_reason,
            eval_status = 'PENDING',
            updated_at_utc = now()
        returning id, sdi::float8
        "#,
    )
    .bind(run_id)
    .bind(chain_id)
    .bind(body.lot_id)
    .bind(limit_id)
    .bind(body.level_no)
    .bind(body.measured_value)
    .bind(sdi_calc.sdi)
    .bind(excluded)
    .bind(body.exclusion_reason)
    .bind(ctx.user_id)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(MeasurementDto {
            id: row.0,
            run_id,
            chain_id,
            lot_id: body.lot_id,
            level_no: body.level_no,
            measured_value: body.measured_value,
            sdi: sdi_calc.sdi,
            plot_sdi: sdi_calc.plot_sdi,
            is_excluded_from_stats: excluded,
            eval_status: "PENDING".to_owned(),
            corrective_note: None,
        })),
    ))
}

async fn update_corrective_note(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path((chain_id, measurement_id)): Path<(Uuid, Uuid)>,
    Json(body): Json<UpdateCorrectiveNoteRequest>,
) -> Result<Json<ApiResponse<MeasurementDto>>, ApiError> {
    require_write_access(&state, &ctx).await?;
    let note = body.corrective_note.trim();
    if note.is_empty() || note.chars().count() > 4000 {
        return Err(ApiError::validation(
            "corrective_note phải 1..4000 ký tự.",
        ));
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let row: Option<MeasurementRow> = sqlx::query_as(
        r#"
        update public.iqc_measurements
        set corrective_note = $2, updated_at_utc = now()
        where id = $1 and chain_id = $3 and deleted_at is null
        returning id, run_id, chain_id, lot_id, level_no,
                  measured_value::float8, sdi::float8, is_excluded_from_stats,
                  eval_status, corrective_note
        "#,
    )
    .bind(measurement_id)
    .bind(note)
    .bind(chain_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    let row = row.ok_or_else(|| ApiError::not_found("Không tìm thấy điểm đo."))?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok(Json(ApiResponse::ok(measurement_into_dto(row))))
}

// ========================= Evaluate (CALC-003) ==============================

#[derive(Debug, Deserialize)]
pub struct EvaluateChainRequest {
    /// Ngày chạy `YYYY-MM-DD` — xác định lượt chạy cần đánh giá.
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

async fn evaluate_chain(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(chain_id): Path<Uuid>,
    Json(body): Json<EvaluateChainRequest>,
) -> Result<Json<ApiResponse<EvaluateChainResponse>>, ApiError> {
    rbac::check_module_permission(&state.db, &ctx, MODULE_CODE).await?;
    if !ctx.lab_status.allows_business_access() {
        return Err(ApiError::lab_not_active());
    }
    validate_date("run_date", &body.run_date)?;

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;

    // 1) Lượt chạy của chuỗi + cờ reset cửa sổ khi đổi lô của khu vực IQC.
    let (run_id, reset_on_lot_change): (Uuid, bool) = sqlx::query_as(
        r#"
        select r.id, l.reset_on_lot_change
        from public.iqc_runs r
        join public.iqc_chains c on c.id = $1 and c.lab_id = r.lab_id
        join public.iqc_labs l on l.id = c.lab_id
        where r.run_date = $2::date and r.run_index = $3
        "#,
    )
    .bind(chain_id)
    .bind(&body.run_date)
    .bind(body.run_index)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy lượt chạy IQC."))?;

    // 2) Cấu hình Westgard của chuỗi (rules JSONB + scope mode).
    let (rules_json, scope): (serde_json::Value, String) = sqlx::query_as(
        "select rules_json, westgard_scope_mode from public.iqc_westgard_configs
         where chain_id = $1 and is_active",
    )
    .bind(chain_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .unwrap_or_else(|| (serde_json::json!({}), "WITHIN_LEVEL".to_owned()));

    let enabled_rules: Vec<WestgardRule> = parse_rules_json(&rules_json)
        .iter()
        .filter_map(|c| WestgardRule::from_code(c))
        .collect();
    let config = WestgardConfig {
        enabled_rules: if enabled_rules.is_empty() {
            WestgardRule::STANDARD_12.to_vec()
        } else {
            enabled_rules
        },
        scope_mode: match scope.as_str() {
            "ACROSS_LEVEL" | "BOTH" => ScopeMode::WithinAndCrossLevel,
            _ => ScopeMode::WithinLevelOnly,
        },
        reset_on_lot_change,
    };

    // 3) Toàn bộ lịch sử điểm đo của chuỗi tính đến hết lượt đích, theo thời
    //    gian (run_date, run_index) — quy tắc liên lượt (2_2s, 4_1s, 10_x…)
    //    cần cửa sổ nhiều lượt chạy (CALC-003).
    let history: Vec<(Uuid, Uuid, i64, i16, f64, bool, String)> = sqlx::query_as(
        r#"
        select m.id, m.run_id,
               dense_rank() over (order by r.run_date, r.run_index) as run_key,
               m.level_no, m.sdi::float8, m.is_excluded_from_stats, m.lot_id::text
        from public.iqc_measurements m
        join public.iqc_runs r on r.id = m.run_id
        join public.iqc_runs target on target.id = $1
        where m.chain_id = $2 and m.deleted_at is null
          and (r.run_date, r.run_index) <= (target.run_date, target.run_index)
        order by r.run_date, r.run_index, m.level_no, m.created_at_utc
        "#,
    )
    .bind(run_id)
    .bind(chain_id)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let points: Vec<QcPoint> = history
        .iter()
        .map(|(_, _, run_key, level_no, sdi, excluded, lot)| QcPoint {
            run_key: *run_key as u64,
            level_no: *level_no as u8,
            lot_key: lot.clone(),
            sdi: *sdi,
            excluded: *excluded,
        })
        .collect();
    let evaluations = westgard::evaluate(&points, &config);

    // 4) Ghi trạng thái + thay bộ vi phạm chỉ cho điểm thuộc lượt đích
    //    (đánh giá lại ghi đè).
    let mut out = Vec::new();
    for ((mid, m_run_id, _, level_no, sdi, _, _), eval) in history.iter().zip(&evaluations) {
        if *m_run_id != run_id {
            continue;
        }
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

        sqlx::query("delete from public.iqc_violations where measurement_id = $1")
            .bind(mid)
            .execute(&mut *tx)
            .await
            .map_err(|_| ApiError::database_unavailable())?;

        let mut hits: Vec<(WestgardRule, RuleSeverity)> = Vec::new();
        for r in &eval.rejections {
            hits.push((*r, RuleSeverity::Rejection));
        }
        for r in &eval.warnings {
            hits.push((*r, RuleSeverity::Warning));
        }
        for (rule, severity) in hits {
            let scope_db = if eval.across_level.contains(&rule) {
                "ACROSS_LEVEL"
            } else {
                "WITHIN_LEVEL"
            };
            sqlx::query(
                "insert into public.iqc_violations (tenant_id, measurement_id, rule_code, severity, scope)
                 values (app.current_tenant_id(), $1, $2, $3, $4)",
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
                .map(|r| r.code().to_owned())
                .collect(),
            rejections: eval
                .rejections
                .iter()
                .map(|r| r.code().to_owned())
                .collect(),
            across_level: eval
                .across_level
                .iter()
                .map(|r| r.code().to_owned())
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

// ========================= Violations + CAPA ================================

#[derive(Debug, Serialize)]
pub struct ViolationDto {
    pub id: Uuid,
    pub measurement_id: Uuid,
    pub chain_id: Uuid,
    pub run_date: String,
    pub run_index: i16,
    pub level_no: i16,
    pub measured_value: f64,
    pub sdi: f64,
    pub rule_code: String,
    pub severity: String,
    pub scope: String,
    pub detected_at_utc: String,
    pub corrective_note: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct ListViolationsQuery {
    pub chain_id: Option<Uuid>,
    pub severity: Option<String>,
    pub from_date: Option<String>,
    pub to_date: Option<String>,
    pub limit: Option<i64>,
}

async fn list_violations(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<ListViolationsQuery>,
) -> Result<Json<ApiResponse<Vec<ViolationDto>>>, ApiError> {
    if let Some(d) = &q.from_date {
        validate_date("from_date", d)?;
    }
    if let Some(d) = &q.to_date {
        validate_date("to_date", d)?;
    }
    if let Some(s) = &q.severity {
        if !matches!(s.as_str(), "WARNING" | "REJECTION") {
            return Err(ApiError::validation("severity chỉ nhận WARNING/REJECTION."));
        }
    }
    let limit = q.limit.unwrap_or(200).clamp(1, 500);

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;
    let rows: Vec<ViolationRow> = sqlx::query_as(
        r#"
        select v.id, v.measurement_id, m.chain_id, r.run_date::text, r.run_index,
               m.level_no, m.measured_value::float8, m.sdi::float8,
               v.rule_code, v.severity, v.scope, v.detected_at_utc::text,
               m.corrective_note
        from public.iqc_violations v
        join public.iqc_measurements m on m.id = v.measurement_id
        join public.iqc_runs r on r.id = m.run_id
        where v.measurement_id in (select id from public.iqc_measurements where deleted_at is null)
          and ($1::uuid is null or m.chain_id = $1)
          and ($2 is null or v.severity = $2)
          and ($3::date is null or r.run_date >= $3::date)
          and ($4::date is null or r.run_date <= $4::date)
        order by v.detected_at_utc desc
        limit $5
        "#,
    )
    .bind(q.chain_id)
    .bind(q.severity)
    .bind(q.from_date)
    .bind(q.to_date)
    .bind(limit)
    .fetch_all(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    Ok(Json(ApiResponse::ok(
        rows.into_iter().map(violation_into_dto).collect(),
    )))
}

type ViolationRow = (
    Uuid,
    Uuid,
    Uuid,
    String,
    i16,
    i16,
    f64,
    f64,
    String,
    String,
    String,
    String,
    Option<String>,
);

fn violation_into_dto(r: ViolationRow) -> ViolationDto {
    let (
        id,
        measurement_id,
        chain_id,
        run_date,
        run_index,
        level_no,
        measured_value,
        sdi,
        rule_code,
        severity,
        scope,
        detected_at_utc,
        corrective_note,
    ) = r;
    ViolationDto {
        id,
        measurement_id,
        chain_id,
        run_date,
        run_index,
        level_no,
        measured_value,
        sdi,
        rule_code,
        severity,
        scope,
        detected_at_utc,
        corrective_note,
    }
}

#[derive(Debug, Deserialize)]
pub struct CreateViolationCapaRequest {
    pub summary: String,
    pub risk_level: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct ViolationCapaDto {
    pub capa_id: Uuid,
    pub incident_code: String,
    pub violation_id: Uuid,
}

/// Tạo CAPA chính thức cho vi phạm (D-01: `capa_incidents.source_type='IQC'`,
/// `source_ref_id` = measurement liên quan).
async fn create_violation_capa(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(violation_id): Path<Uuid>,
    Json(body): Json<CreateViolationCapaRequest>,
) -> Result<(StatusCode, Json<ApiResponse<ViolationCapaDto>>), ApiError> {
    rbac::check_may_approve(ctx.role)?;
    require_write_access(&state, &ctx).await?;
    let summary = body.summary.trim();
    if summary.is_empty() || summary.chars().count() > 2000 {
        return Err(ApiError::validation("summary phải 1..2000 ký tự."));
    }
    let risk_level = body.risk_level.unwrap_or_else(|| "MEDIUM".to_owned());
    if !matches!(risk_level.as_str(), "LOW" | "MEDIUM" | "HIGH" | "CRITICAL") {
        return Err(ApiError::validation(
            "risk_level chỉ nhận LOW/MEDIUM/HIGH/CRITICAL.",
        ));
    }

    let mut tx = begin_with_tenant(&state.db, &ctx).await?;

    // Vi phạm phải tồn tại; lấy measurement + lab để khóa liên kết CAPA.
    let (measurement_id, lab_id): (Uuid, Uuid) = sqlx::query_as(
        r#"
        select v.measurement_id, c.lab_id
        from public.iqc_violations v
        join public.iqc_measurements m on m.id = v.measurement_id
        join public.iqc_chains c on c.id = m.chain_id
        where v.id = $1
        "#,
    )
    .bind(violation_id)
    .fetch_optional(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy vi phạm."))?;

    // Mã CAPA tuần tự theo ngày: IQC-YYYYMMDD-nn (duy nhất theo tenant).
    let incident_code: String = sqlx::query_scalar(
        r#"
        with next_no as (
            select coalesce(max(substring(incident_code from '\d+$')::int), 0) + 1 as n
            from public.capa_incidents
            where source_type = 'IQC'
              and incident_code like 'IQC-' || to_char(now(), 'YYYYMMDD') || '-%'
              and tenant_id = app.current_tenant_id()
        )
        select 'IQC-' || to_char(now(), 'YYYYMMDD') || '-' || lpad(n::text, 2, '0') from next_no
        "#,
    )
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;

    let (capa_id, incident_code): (Uuid, String) = sqlx::query_as(
        r#"
        insert into public.capa_incidents
            (tenant_id, lab_id, incident_code, source_type, source_ref_id, risk_level, summary)
        values (app.current_tenant_id(), $1, $2, 'IQC', $3, $4, $5)
        returning id, incident_code
        "#,
    )
    .bind(lab_id)
    .bind(&incident_code)
    .bind(measurement_id)
    .bind(&risk_level)
    .bind(summary)
    .fetch_one(&mut *tx)
    .await
    .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    Ok((
        StatusCode::CREATED,
        Json(ApiResponse::ok(ViolationCapaDto {
            capa_id,
            incident_code,
            violation_id,
        })),
    ))
}

// ============================ Helpers =======================================

fn map_unique_violation(
    message: &'static str,
) -> impl Fn(sqlx::Error) -> ApiError {
    move |e| match &e {
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23505") => {
            ApiError::new(ErrorCode::Conflict, message)
        }
        sqlx::Error::Database(db) if db.code().as_deref() == Some("23503") => {
            ApiError::new(
                ErrorCode::ValidationFailed,
                "Tham chiếu không tồn tại (lab/analyte/lô/chuỗi không hợp lệ với Lab hiện tại).",
            )
        }
        _ => {
            tracing::error!(error = %e, "MOD-003: lỗi cơ sở dữ liệu không xác định");
            ApiError::database_unavailable()
        }
    }
}

/// Cấm ghi nếu Lab chưa `LAB-04` và không có quyền ghi module `MOD-003`.
async fn require_write_access(state: &AppState, ctx: &TenantContext) -> Result<(), ApiError> {
    if !ctx.lab_status.allows_business_access() {
        return Err(ApiError::lab_not_active());
    }
    if ctx.role != RoleCode::Superadmin {
        rbac::check_module_permission(&state.db, ctx, MODULE_CODE).await?;
    }
    Ok(())
}

#[derive(Clone, Copy)]
enum CatalogTable {
    Analytes,
    Instruments,
    Methods,
    Materials,
    Lots,
    Chains,
}

impl CatalogTable {
    const fn soft_delete_sql(self) -> &'static str {
        match self {
            Self::Analytes => "update public.iqc_analytes set deleted_at = now() where id = $1 and deleted_at is null",
            Self::Instruments => "update public.iqc_instruments set deleted_at = now() where id = $1 and deleted_at is null",
            Self::Methods => "update public.iqc_methods set deleted_at = now() where id = $1 and deleted_at is null",
            Self::Materials => "update public.iqc_qc_materials set deleted_at = now() where id = $1 and deleted_at is null",
            Self::Lots => "update public.iqc_qc_lots set deleted_at = now() where id = $1 and deleted_at is null",
            Self::Chains => "update public.iqc_chains set deleted_at = now() where id = $1 and deleted_at is null",
        }
    }

    const fn label(self) -> &'static str {
        match self {
            Self::Analytes => "xét nghiệm",
            Self::Instruments => "thiết bị",
            Self::Methods => "phương pháp",
            Self::Materials => "vật liệu QC",
            Self::Lots => "lô QC",
            Self::Chains => "chuỗi IQC",
        }
    }
}

/// Soft-delete dùng chung cho bảng danh mục IQC (RLS tự giới hạn tenant).
async fn soft_delete(
    state: &AppState,
    ctx: &TenantContext,
    table: CatalogTable,
    id: Uuid,
) -> Result<Json<ApiResponse<()>>, ApiError> {
    let mut tx = begin_with_tenant(&state.db, ctx).await?;
    let result = sqlx::query(table.soft_delete_sql())
        .bind(id)
        .execute(&mut *tx)
        .await
        .map_err(|_| ApiError::database_unavailable())?;
    tx.commit().await.map_err(|_| ApiError::internal())?;

    if result.rows_affected() == 0 {
        return Err(ApiError::not_found(format!("Không tìm thấy {}.", table.label())));
    }
    Ok(Json(ApiResponse::ok(())))
}
