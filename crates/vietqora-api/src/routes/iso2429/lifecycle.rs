use super::support::{
    audit, clean_text, constraint_error, db_error, lock_gate, module_gate, reopen_gate,
    score_for_cabinet,
};
use crate::state::AppState;
use axum::{
    Extension, Json, Router,
    extract::{Path, State},
    http::HeaderMap,
    routing::post,
};
use serde::Deserialize;
use serde_json::Value;
use sqlx::Row;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::{
    CabinetSnapshotPayload, PinnedEvidenceEntry, SnapshotVerifyStatus, build_pinned_snapshot,
    verify_cabinet_snapshot,
};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Debug, Deserialize)]
struct ReopenRequest {
    reason: String,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/iso2429/cabinets/{year}/lock", post(lock))
        .route("/api/v1/iso2429/cabinets/{year}/verify", post(verify))
        .route("/api/v1/iso2429/cabinets/{year}/reopen", post(reopen))
}

async fn lock(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(year): Path<i32>,
) -> Result<ApiResponse<Value>, ApiError> {
    lock_gate(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    let row = sqlx::query("SELECT id,status FROM public.iso2429_cabinets WHERE tenant_id=$1 AND fiscal_year=$2 FOR UPDATE")
        .bind(tenant).bind(year).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "lock cabinet"))?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy tủ hồ sơ 2429-BYT."))?;
    let cabinet: Uuid = row.try_get("id").map_err(|e| db_error(e, "cabinet id"))?;
    if row
        .try_get::<String, _>("status")
        .map_err(|e| db_error(e, "cabinet status"))?
        == "LOCKED"
    {
        return Err(ApiError::record_locked("Tủ hồ sơ 2429-BYT đã LOCKED."));
    }
    let missing: i64 = sqlx::query_scalar("SELECT count(*) FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND cabinet_id=$2 AND evidence_scope='ANNUAL' AND status='MISSING'")
        .bind(tenant).bind(cabinet).fetch_one(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "missing annual"))?;
    if missing > 0 {
        return Err(ApiError::conflict(
            "Chưa đủ bằng chứng ANNUAL bắt buộc để khóa tủ hồ sơ.",
        ));
    }
    let score = score_for_cabinet(&mut tx, cabinet).await?;
    let rows = sqlx::query("SELECT id,chapter_no,criterion_code,file_name_snapshot,sha256,evidence_scope,source_kind FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND status='ACTIVE' AND ((cabinet_id=$2 AND evidence_scope='ANNUAL') OR (cabinet_id IS NULL AND evidence_scope='MULTI_YEAR' AND valid_from_year <= $3 AND (valid_until_year IS NULL OR valid_until_year >= $3)))")
        .bind(tenant).bind(cabinet).bind(year).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "snapshot evidence"))?;
    let mut pinned = Vec::with_capacity(rows.len());
    for row in rows {
        pinned.push(PinnedEvidenceEntry {
            id: row
                .try_get::<Uuid, _>("id")
                .map_err(|e| db_error(e, "evidence id"))?
                .to_string(),
            chapter_no: u8::try_from(
                row.try_get::<i16, _>("chapter_no")
                    .map_err(|e| db_error(e, "chapter"))?,
            )
            .map_err(|_| ApiError::validation("Chương không hợp lệ."))?,
            criterion_code: row
                .try_get("criterion_code")
                .map_err(|e| db_error(e, "criterion"))?,
            file_name: row
                .try_get("file_name_snapshot")
                .map_err(|e| db_error(e, "file name"))?,
            sha256: row.try_get("sha256").map_err(|e| db_error(e, "sha"))?,
            evidence_scope: row
                .try_get("evidence_scope")
                .map_err(|e| db_error(e, "scope"))?,
            source_kind: row
                .try_get("source_kind")
                .map_err(|e| db_error(e, "source"))?,
            sop_version: None,
            valid_at_lock: true,
        });
    }
    let (payload, hash) =
        build_pinned_snapshot(year, cabinet.to_string(), score.clone(), pinned)
            .map_err(|e| ApiError::validation(format!("Không thể tạo snapshot tủ hồ sơ: {e}")))?;
    let snapshot = serde_json::to_value(&payload).map_err(|_| ApiError::internal())?;
    sqlx::query("UPDATE public.iso2429_cabinets SET status='LOCKED',locked_by=$3,locked_at=now(),pinned_evidence_snapshot_json=$4,integrity_hash=$5,total_score=$6,applied_max_score=$7,achieved_level=$8,updated_at=now() WHERE tenant_id=$1 AND id=$2")
        .bind(tenant).bind(cabinet).bind(ctx.user_id).bind(snapshot).bind(&hash).bind(score.earned).bind(score.applied_max).bind(level_number(&score.final_level)).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &headers,
        "LOCK_ISO2429_CABINET",
        cabinet,
        None,
        serde_json::json!({"fiscal_year": year, "integrity_hash": hash}),
        true,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"cabinet_id": cabinet, "status": "LOCKED", "integrity_hash": hash}),
    ))
}

async fn verify(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<ApiResponse<Value>, ApiError> {
    ctx.ensure_lab_active()?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let row = sqlx::query("SELECT id,status,integrity_hash,pinned_evidence_snapshot_json FROM public.iso2429_cabinets WHERE tenant_id=$1 AND fiscal_year=$2")
        .bind(tx.tenant_id()).bind(year).fetch_optional(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "verify cabinet"))?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy tủ hồ sơ 2429-BYT."))?;
    let status: String = row.try_get("status").map_err(|e| db_error(e, "status"))?;
    if status != "LOCKED" {
        tx.commit().await?;
        return Ok(ApiResponse::ok(serde_json::json!({"status": "NOT_LOCKED"})));
    }
    let payload: CabinetSnapshotPayload = serde_json::from_value(
        row.try_get("pinned_evidence_snapshot_json")
            .map_err(|e| db_error(e, "snapshot"))?,
    )
    .map_err(|_| ApiError::validation("Snapshot tủ hồ sơ không hợp lệ."))?;
    let hash: String = row
        .try_get("integrity_hash")
        .map_err(|e| db_error(e, "hash"))?;
    let result = verify_cabinet_snapshot(&payload, &hash)
        .map_err(|e| ApiError::validation(format!("Không thể xác minh snapshot: {e}")))?;
    let outcome = match result {
        SnapshotVerifyStatus::Valid => serde_json::json!({"status": "VALID", "hash": hash}),
        SnapshotVerifyStatus::Tampered { expected, actual } => {
            serde_json::json!({"status": "TAMPERED", "expected": expected, "actual": actual})
        }
    };
    tx.commit().await?;
    Ok(ApiResponse::ok(outcome))
}

async fn reopen(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(year): Path<i32>,
    Json(req): Json<ReopenRequest>,
) -> Result<ApiResponse<Value>, ApiError> {
    reopen_gate(&ctx)?;
    let reason = clean_text(&req.reason, "Lý do mở khóa", 20, 4000)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let row = sqlx::query(
        "SELECT id,status FROM public.iso2429_cabinets WHERE tenant_id=$1 AND fiscal_year=$2 FOR UPDATE",
    )
    .bind(tx.tenant_id())
    .bind(year)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "reopen cabinet"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy tủ hồ sơ 2429-BYT."))?;
    let id: Uuid = row.try_get("id").map_err(|e| db_error(e, "cabinet id"))?;
    let status: String = row.try_get("status").map_err(|e| db_error(e, "status"))?;
    if status != "LOCKED" {
        return Err(ApiError::conflict(
            "Tủ hồ sơ 2429-BYT hiện không ở trạng thái LOCKED.",
        ));
    }
    sqlx::query("UPDATE public.iso2429_cabinets SET status='OPEN',updated_at=now() WHERE tenant_id=$1 AND id=$2")
        .bind(tx.tenant_id()).bind(id).execute(tx.tx_mut().as_mut()).await.map_err(constraint_error)?;
    audit(
        &mut tx,
        &headers,
        "REOPEN_ISO2429_CABINET",
        id,
        Some(serde_json::json!({"status": "LOCKED"})),
        serde_json::json!({"status": "OPEN", "fiscal_year": year, "reason": reason}),
        true,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        serde_json::json!({"cabinet_id": id, "status": "OPEN"}),
    ))
}

fn level_number(level: &vietqora_calc_engine::iso2429::QualityLevel) -> i16 {
    match level {
        vietqora_calc_engine::iso2429::QualityLevel::ChuaXepMuc => 0,
        vietqora_calc_engine::iso2429::QualityLevel::Muc1 => 1,
        vietqora_calc_engine::iso2429::QualityLevel::Muc2 => 2,
        vietqora_calc_engine::iso2429::QualityLevel::Muc3 => 3,
        vietqora_calc_engine::iso2429::QualityLevel::Muc4 => 4,
        vietqora_calc_engine::iso2429::QualityLevel::Muc5 => 5,
    }
}
