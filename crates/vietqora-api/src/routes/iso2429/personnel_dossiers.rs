use super::personnel::{access, own_profile};
use super::support::{audit, constraint_error, db_error, is_level1_manager, module_gate};
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, patch},
};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::is_valid_sha256_hex;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

pub(crate) const MULTI: [&str; 8] = [
    "DEGREE",
    "LICENSE",
    "APPOINTMENT",
    "JOB_DESCRIPTION",
    "PROBATION_ORIENTATION",
    "SIGN_AUTHORIZATION",
    "SIGNATURE_SPECIMEN",
    "FOUNDATION_TRAINING",
];
pub(crate) const ANNUAL: [&str; 4] = [
    "HEALTH_CHECK",
    "COMPETENCE_ASSESSMENT",
    "CME",
    "VACCINATION_EXPOSURE",
];

#[derive(Deserialize)]
struct DossierCreate {
    fiscal_year: Option<i32>,
    record_kind: String,
    evidence_scope: String,
    valid_from_year: i32,
    valid_until_year: Option<i32>,
    status: Option<String>,
    evidence_file_id: Option<Uuid>,
    sha256: Option<String>,
}
#[derive(Deserialize)]
struct DossierPatch {
    valid_until_year: Option<i32>,
    status: Option<String>,
    evidence_file_id: Option<Uuid>,
    sha256: Option<String>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/iso2429/personnel/{id}/dossiers",
            get(list_dossiers).post(create_dossier),
        )
        .route(
            "/api/v1/iso2429/personnel/{pid}/dossiers/{id}",
            patch(patch_dossier_nested),
        )
        .route(
            "/api/v1/iso2429/personnel/dossiers/{id}",
            patch(patch_dossier),
        )
}

fn parse_sha(v: Option<String>) -> Result<Option<String>, ApiError> {
    v.map(|s| {
        let low = s.trim().to_ascii_lowercase();
        if !is_valid_sha256_hex(&low) {
            return Err(ApiError::validation("SHA-256 không hợp lệ."));
        }
        Ok(low)
    })
    .transpose()
}

fn parse_status(v: Option<String>, default: &str) -> Result<String, ApiError> {
    let s = v.unwrap_or_else(|| default.to_owned()).to_ascii_uppercase();
    if ["MISSING", "SUBMITTED", "VERIFIED", "EXPIRED", "SUPERSEDED"].contains(&s.as_str()) {
        Ok(s)
    } else {
        Err(ApiError::validation("Trạng thái hồ sơ không hợp lệ."))
    }
}

fn check_scope(kind: &str, scope: &str, year: Option<i32>, from: i32) -> Result<(), ApiError> {
    let ok = (scope == "MULTI_YEAR" && MULTI.contains(&kind) && year.is_none())
        || (scope == "ANNUAL" && ANNUAL.contains(&kind) && year == Some(from));
    if ok {
        Ok(())
    } else {
        Err(ApiError::validation(
            "Loại hồ sơ và phạm vi năm không hợp lệ.",
        ))
    }
}

async fn verify_file(
    tx: &mut TenantTx<'_>,
    file_id: Uuid,
    expected: Option<&str>,
) -> Result<String, ApiError> {
    let actual: Option<String> = sqlx::query_scalar(
        "SELECT sha256 FROM public.evidence_files WHERE tenant_id=$1 AND id=$2 AND status='COMMITTED'",
    )
    .bind(tx.tenant_id())
    .bind(file_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "evidence file"))?;
    let Some(actual) = actual else {
        return Err(ApiError::not_found(
            "Tệp bằng chứng chưa COMMITTED hoặc không thuộc Lab.",
        ));
    };
    if expected.is_some_and(|s| s != actual) {
        return Err(ApiError::validation(
            "SHA-256 không khớp tệp bằng chứng đã COMMITTED.",
        ));
    }
    Ok(actual)
}

async fn list_dossiers(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Path(pid): Path<Uuid>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    access(&c)?;
    let mut tx = TenantTx::begin(&s.db, &c).await?;
    module_gate(&mut tx, &c).await?;
    own_profile(&mut tx, &c, pid).await?;
    let rows = sqlx::query(
        "SELECT to_jsonb(d) - 'tenant_id' AS item FROM public.personnel_dossier_records d WHERE d.tenant_id=$1 AND d.personnel_id=$2 ORDER BY d.valid_from_year,d.record_kind,d.id",
    )
    .bind(tx.tenant_id())
    .bind(pid)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "list dossiers"))?;
    let out = rows
        .into_iter()
        .map(|r| r.try_get("item").map_err(|e| db_error(e, "dossier row")))
        .collect::<Result<Vec<Value>, _>>()?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn create_dossier(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Path(pid): Path<Uuid>,
    Json(r): Json<DossierCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    access(&c)?;
    let kind = r.record_kind.trim().to_ascii_uppercase();
    let sc = r.evidence_scope.trim().to_ascii_uppercase();
    check_scope(&kind, &sc, r.fiscal_year, r.valid_from_year)?;
    if r.valid_until_year.is_some_and(|v| v < r.valid_from_year) {
        return Err(ApiError::validation("Năm kết thúc không hợp lệ."));
    }
    let st = parse_status(r.status, "MISSING")?;
    if st == "VERIFIED" && !is_level1_manager(&c) {
        return Err(ApiError::forbidden());
    }
    let mut digest = parse_sha(r.sha256)?;
    let mut tx = TenantTx::begin(&s.db, &c).await?;
    module_gate(&mut tx, &c).await?;
    own_profile(&mut tx, &c, pid).await?;
    if let Some(fid) = r.evidence_file_id {
        digest = Some(verify_file(&mut tx, fid, digest.as_deref()).await?);
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.personnel_dossier_records(id,tenant_id,personnel_id,fiscal_year,record_kind,evidence_scope,valid_from_year,valid_until_year,status,evidence_file_id,sha256,verified_by,verified_at) VALUES($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,CASE WHEN $9='VERIFIED' THEN $12 ELSE NULL END,CASE WHEN $9='VERIFIED' THEN now() ELSE NULL END)")
        .bind(id).bind(tx.tenant_id()).bind(pid).bind(r.fiscal_year).bind(&kind).bind(&sc).bind(r.valid_from_year).bind(r.valid_until_year).bind(&st).bind(r.evidence_file_id).bind(digest.as_deref()).bind(c.user_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "CREATE_PERSONNEL_DOSSIER",
        id,
        None,
        json!({"personnel_id": pid, "record_kind": &kind, "status": &st}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"id": id, "personnel_id": pid, "record_kind": kind, "status": st}),
    ))
}

async fn patch_dossier_nested(
    s: State<AppState>,
    c: Extension<TenantContext>,
    h: HeaderMap,
    Path((_pid, id)): Path<(Uuid, Uuid)>,
    r: Json<DossierPatch>,
) -> Result<ApiResponse<Value>, ApiError> {
    patch_dossier(s, c, h, Path(id), r).await
}

async fn patch_dossier(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(r): Json<DossierPatch>,
) -> Result<ApiResponse<Value>, ApiError> {
    access(&c)?;
    let st = r
        .status
        .map(|v| parse_status(Some(v), "MISSING"))
        .transpose()?;
    if st.as_deref() == Some("VERIFIED") && !is_level1_manager(&c) {
        return Err(ApiError::forbidden());
    }
    let mut digest = parse_sha(r.sha256)?;
    let mut tx = TenantTx::begin(&s.db, &c).await?;
    module_gate(&mut tx, &c).await?;
    let pid: Option<Uuid> = sqlx::query_scalar(
        "SELECT personnel_id FROM public.personnel_dossier_records WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "dossier access"))?;
    let Some(pid) = pid else {
        return Err(ApiError::not_found("Không tìm thấy hồ sơ nhân sự."));
    };
    own_profile(&mut tx, &c, pid).await?;
    if let Some(fid) = r.evidence_file_id {
        digest = Some(verify_file(&mut tx, fid, digest.as_deref()).await?);
    }
    sqlx::query("UPDATE public.personnel_dossier_records SET valid_until_year=COALESCE($3,valid_until_year),status=COALESCE($4,status),evidence_file_id=COALESCE($5,evidence_file_id),sha256=COALESCE($6,sha256),verified_by=CASE WHEN $4='VERIFIED' THEN $7 ELSE verified_by END,verified_at=CASE WHEN $4='VERIFIED' THEN now() ELSE verified_at END,updated_at=now() WHERE tenant_id=$1 AND id=$2")
        .bind(tx.tenant_id()).bind(id).bind(r.valid_until_year).bind(st.as_deref()).bind(r.evidence_file_id).bind(digest.as_deref()).bind(c.user_id)
        .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &h,
        "PATCH_PERSONNEL_DOSSIER",
        id,
        None,
        json!({"status": st}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({"id": id, "updated": true})))
}
