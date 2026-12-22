use super::support::{
    audit, constraint_error, db_error, edit_gate, inherit_gate, module_gate, write_gate,
};
use crate::state::AppState;
use axum::{
    Extension, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::post,
};
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::{
    AnnualSlotKey, EvidenceLifecycleStatus, EvidenceRecord, EvidenceScope, EvidenceSourceKind,
    plan_year_transition,
};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/iso2429/cabinets/{year}/inherit-multi-year",
            post(inherit),
        )
        .route(
            "/api/v1/iso2429/evidence/{id}/supersede",
            post(supersede_evidence),
        )
}

async fn inherit(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(year): Path<i32>,
) -> Result<ApiResponse<Value>, ApiError> {
    inherit_gate(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    let cabinet: Uuid = sqlx::query_scalar(
        "SELECT id FROM public.iso2429_cabinets WHERE tenant_id=$1 AND fiscal_year=$2",
    )
    .bind(tenant)
    .bind(year)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "inherit cabinet"))?
    .ok_or_else(|| ApiError::not_found("Chưa có tủ hồ sơ của năm đích."))?;
    let previous: Option<Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.iso2429_cabinets WHERE tenant_id=$1 AND fiscal_year=$2",
    )
    .bind(tenant)
    .bind(year - 1)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "previous cabinet"))?;
    let multi_rows = sqlx::query("SELECT id,chapter_no,criterion_code,source_kind,sha256,valid_from_year,valid_until_year,status FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND cabinet_id IS NULL AND evidence_scope='MULTI_YEAR'")
        .bind(tenant).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "multi-year evidence"))?;
    let mut prev_items = Vec::with_capacity(multi_rows.len());
    for row in multi_rows {
        let ch: i16 = row
            .try_get("chapter_no")
            .map_err(|e| db_error(e, "chapter"))?;
        let st: String = row.try_get("status").map_err(|e| db_error(e, "status"))?;
        let sk: String = row
            .try_get("source_kind")
            .map_err(|e| db_error(e, "source"))?;
        prev_items.push(EvidenceRecord {
            source_id: row
                .try_get::<Uuid, _>("id")
                .map_err(|e| db_error(e, "id"))?
                .to_string(),
            chapter_no: u8::try_from(ch)
                .map_err(|_| ApiError::validation("Chương không hợp lệ."))?,
            criterion_code: row
                .try_get("criterion_code")
                .map_err(|e| db_error(e, "code"))?,
            evidence_scope: EvidenceScope::MultiYear,
            status: match st.as_str() {
                "ACTIVE" => EvidenceLifecycleStatus::Active,
                "SUPERSEDED" => EvidenceLifecycleStatus::Superseded,
                "ARCHIVED" => EvidenceLifecycleStatus::Archived,
                _ => EvidenceLifecycleStatus::Missing,
            },
            source_kind: match sk.as_str() {
                "SOP" => EvidenceSourceKind::Sop,
                "LIVE_LINK" => EvidenceSourceKind::LiveLink,
                _ => EvidenceSourceKind::S3,
            },
            s3_key: None,
            sha256: row.try_get("sha256").ok(),
            valid_from_year: row
                .try_get("valid_from_year")
                .map_err(|e| db_error(e, "valid_from"))?,
            valid_until_year: row.try_get("valid_until_year").ok(),
        });
    }
    let mut annual_keys = Vec::new();
    if let Some(prev_id) = previous {
        let prev_annual = sqlx::query("SELECT DISTINCT ON (criterion_code) criterion_code,chapter_no FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND cabinet_id=$2 AND evidence_scope='ANNUAL' ORDER BY criterion_code,id")
            .bind(tenant).bind(prev_id).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "annual slots"))?;
        for row in prev_annual {
            let ch: i16 = row
                .try_get("chapter_no")
                .map_err(|e| db_error(e, "chapter"))?;
            annual_keys.push(AnnualSlotKey {
                chapter_no: u8::try_from(ch)
                    .map_err(|_| ApiError::validation("Chương không hợp lệ."))?,
                criterion_code: row
                    .try_get("criterion_code")
                    .map_err(|e| db_error(e, "criterion"))?,
            });
        }
    }
    let plan = plan_year_transition(year, &prev_items, &annual_keys)
        .map_err(|e| ApiError::validation(format!("Không thể lập kế hoạch chuyển năm: {e}")))?;
    let mut inserted_missing = 0u32;
    for slot in &plan.annual_missing {
        let affected = sqlx::query("INSERT INTO public.iso2429_evidence_items(id,tenant_id,cabinet_id,criterion_code,chapter_no,evidence_scope,fiscal_year,valid_from_year,valid_until_year,status,source_kind,file_name_snapshot,sha256,created_by) SELECT $1,$2,$3,$4,$5,'ANNUAL',$6,$6,$6,'MISSING','S3','',repeat('0',64),$7 WHERE NOT EXISTS (SELECT 1 FROM public.iso2429_evidence_items WHERE tenant_id=$2 AND cabinet_id=$3 AND criterion_code=$4 AND evidence_scope='ANNUAL')")
            .bind(Uuid::new_v4()).bind(tenant).bind(cabinet).bind(&slot.criterion_code).bind(i16::from(slot.chapter_no)).bind(year).bind(ctx.user_id)
            .execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?.rows_affected();
        inserted_missing += u32::try_from(affected).unwrap_or(0);
    }
    audit(
        &mut tx,
        &headers,
        "INHERIT_ISO2429_MULTI_YEAR",
        cabinet,
        None,
        serde_json::json!({"fiscal_year": year, "inherited": plan.inherited.len(), "annual_missing": inserted_missing, "cloned_s3_objects": plan.cloned_s3_objects}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(serde_json::json!({
        "cabinet_id": cabinet,
        "inherited": plan.inherited.len(),
        "annual_missing": inserted_missing,
        "cloned_s3_objects": plan.cloned_s3_objects,
        "previous_cabinet_id": previous
    })))
}

async fn supersede_evidence(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<Value>, ApiError> {
    write_gate(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let row = sqlx::query(
        "SELECT chapter_no,status FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND id=$2 FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load evidence"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy bằng chứng trong Lab."))?;
    let ch: i16 = row
        .try_get("chapter_no")
        .map_err(|e| db_error(e, "chapter"))?;
    let status: String = row.try_get("status").map_err(|e| db_error(e, "status"))?;
    edit_gate(
        &ctx,
        u8::try_from(ch).map_err(|_| ApiError::validation("Chương không hợp lệ."))?,
    )?;
    if status != "ACTIVE" {
        return Err(ApiError::conflict(
            "Chỉ có thể đánh dấu SUPERSEDED cho bằng chứng đang ACTIVE.",
        ));
    }
    sqlx::query(
        "UPDATE public.iso2429_evidence_items SET status='SUPERSEDED',updated_at=now() WHERE tenant_id=$1 AND id=$2",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(constraint_error)?;
    audit(
        &mut tx,
        &headers,
        "SUPERSEDE_ISO2429_EVIDENCE",
        id,
        Some(serde_json::json!({"status": "ACTIVE"})),
        serde_json::json!({"status": "SUPERSEDED", "chapter_no": ch}),
        false,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"id": id, "status": "SUPERSEDED"}),
    ))
}
