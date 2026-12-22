use super::records_ch04_07::{PLAIN_F, begin, committed_file, list_json, one_json};
use super::support::{audit, clean_text, constraint_error};
use crate::routes::validation::ensure_validation_zero_pii_json;
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::{get, patch},
};
use chrono::NaiveDate;
use serde::Deserialize;
use serde_json::{Value, json};
use uuid::Uuid;
use vietqora_calc_engine::iso2429::is_valid_sha256_hex;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

const REG_F: &str = "to_jsonb(t) - 'tenant_id' || jsonb_build_object('is_expiring_soon',(t.expires_at IS NOT NULL AND t.expires_at <= CURRENT_DATE + 60))";

#[derive(Deserialize)]
struct ReferralCreate {
    code: String,
    display_name: String,
    contact_json: Option<Value>,
}
#[derive(Deserialize)]
struct ReferralPatch {
    display_name: Option<String>,
    contact_json: Option<Value>,
    is_active: Option<bool>,
}
#[derive(Deserialize)]
struct RegulatoryCreate {
    inventory_item_id: Uuid,
    evidence_file_id: Option<Uuid>,
    doc_kind: String,
    expires_at: Option<NaiveDate>,
    sha256: String,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/iso2429/referral-labs",
            get(list_referrals).post(create_referral),
        )
        .route("/api/v1/iso2429/referral-labs/{id}", patch(patch_referral))
        .route(
            "/api/v1/iso2429/regulatory-docs",
            get(list_regulatory).post(create_regulatory),
        )
}

async fn list_referrals(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 4, false).await?;
    let v = list_json(&mut tx, "external_referral_labs", PLAIN_F, None).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(v))
}

async fn create_referral(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<ReferralCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 4, true).await?;
    let code = clean_text(&r.code, "Mã phòng xét nghiệm", 1, 64)?;
    let name = clean_text(&r.display_name, "Tên phòng xét nghiệm", 1, 255)?;
    let contact = r.contact_json.unwrap_or_else(|| json!({}));
    ensure_validation_zero_pii_json(&contact)?;
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.external_referral_labs(id,tenant_id,code,display_name,contact_json) VALUES($1,$2,$3,$4,$5)")
        .bind(id).bind(tx.tenant_id()).bind(&code).bind(&name).bind(&contact).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let out = one_json(&mut tx, "external_referral_labs", PLAIN_F, id).await?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_REFERRAL_LAB",
        id,
        None,
        json!({"code": code}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn patch_referral(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Path(id): Path<Uuid>,
    Json(r): Json<ReferralPatch>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 4, true).await?;
    let name = r
        .display_name
        .as_deref()
        .map(|v| clean_text(v, "Tên phòng xét nghiệm", 1, 255))
        .transpose()?;
    if let Some(ref v) = r.contact_json {
        ensure_validation_zero_pii_json(v)?;
    }
    let res = sqlx::query("UPDATE public.external_referral_labs SET display_name=COALESCE($3,display_name),contact_json=COALESCE($4,contact_json),is_active=COALESCE($5,is_active),updated_at=now() WHERE tenant_id=$1 AND id=$2")
        .bind(tx.tenant_id()).bind(id).bind(name).bind(r.contact_json).bind(r.is_active).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    if res.rows_affected() == 0 {
        return Err(ApiError::not_found(
            "Không tìm thấy phòng xét nghiệm chuyển gửi.",
        ));
    }
    let out = one_json(&mut tx, "external_referral_labs", PLAIN_F, id).await?;
    audit(
        &mut tx,
        &h,
        "UPDATE_ISO2429_REFERRAL_LAB",
        id,
        None,
        json!({"updated": true}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}

async fn list_regulatory(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&s, &c, 7, false).await?;
    let v = list_json(&mut tx, "inventory_item_regulatory_docs", REG_F, None).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(v))
}

async fn create_regulatory(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    h: HeaderMap,
    Json(r): Json<RegulatoryCreate>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&s, &c, 7, true).await?;
    if !matches!(r.doc_kind.as_str(), "LICENSE" | "CO" | "CQ") || !is_valid_sha256_hex(&r.sha256) {
        return Err(ApiError::validation(
            "Loại hoặc SHA-256 giấy tờ không hợp lệ.",
        ));
    }
    if let Some(fid) = r.evidence_file_id {
        committed_file(&mut tx, fid, Some(&r.sha256)).await?;
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO public.inventory_item_regulatory_docs(id,tenant_id,inventory_item_id,evidence_file_id,doc_kind,expires_at,sha256) VALUES($1,$2,$3,$4,$5,$6,$7)")
        .bind(id).bind(tx.tenant_id()).bind(r.inventory_item_id).bind(r.evidence_file_id).bind(&r.doc_kind).bind(r.expires_at).bind(&r.sha256).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    let out = one_json(&mut tx, "inventory_item_regulatory_docs", REG_F, id).await?;
    audit(
        &mut tx,
        &h,
        "CREATE_ISO2429_REGULATORY_DOC",
        id,
        None,
        json!({"doc_kind": r.doc_kind}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(out))
}
