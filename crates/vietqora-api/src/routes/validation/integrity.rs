//! Băm toàn vẹn `SHA-256` xác định (canonical JSON) và `GET /api/v1/validation/dossiers/{id}/verify-hash`.

use axum::extract::{Path, State};
use axum::routing::get;
use axum::{Extension, Router};
use chrono::{DateTime, SecondsFormat, Utc};
use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use sqlx::{Row, postgres::PgRow};
use subtle::ConstantTimeEq;
use uuid::Uuid;

use vietqora_db::{TenantTx, canonical_json, normalize_audit_timestamp};
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::state::AppState;

use super::{MODULE, STATUS_LOCKED, ensure_read, ensure_validation_enabled, map_db};

pub(super) fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/validation/dossiers/{id}/verify-hash",
        get(verify_dossier_hash),
    )
}

pub(super) struct HashDossierFields {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub dossier_code: String,
    pub target_type: String,
    pub equipment_id: Option<Uuid>,
    pub test_id: Option<Uuid>,
    pub inventory_lot_id: Option<Uuid>,
    pub template_code: Option<String>,
    pub title: String,
    pub notes: Option<String>,
    pub overall_verdict: Option<String>,
    pub capa_ticket_id: Option<Uuid>,
    pub approved_by: Option<Uuid>,
    pub approved_at: Option<DateTime<Utc>>,
}

pub(super) struct HashComputeOutput {
    pub hash: String,
    pub study_count: usize,
    pub evidence_count: usize,
}

#[derive(Debug, Serialize)]
pub struct VerifyHashResponse {
    pub dossier_id: Uuid,
    pub status: String,
    pub valid: bool,
    pub stored_hash: Option<String>,
    pub computed_hash: String,
    pub study_count: usize,
    pub evidence_count: usize,
}

type StudyHashRow = (
    Uuid,
    String,
    String,
    Option<String>,
    i32,
    bool,
    Value,
    Value,
    Value,
    Option<String>,
);
type EvidenceHashRow = (Uuid, Option<String>, String, String, i64, String);

/// Tính `SHA-256` xác định từ hồ sơ (gồm chữ ký `approved_by`/`approved_at`) + toàn bộ studies + bằng chứng `COMMITTED`.
pub(super) async fn compute_hash_for_fields(
    tx: &mut TenantTx<'_>,
    fields: &HashDossierFields,
) -> Result<HashComputeOutput, ApiError> {
    let studies: Vec<StudyHashRow> = sqlx::query_as(
        r#"
        SELECT id, protocol_code, protocol_version, engine_version, display_order,
               is_sample_data, input_payload, result_payload, cross_links_json, verdict
        FROM public.validation_studies
        WHERE tenant_id = $1 AND dossier_id = $2
        ORDER BY display_order ASC, upper(protocol_code) ASC, id ASC
        "#,
    )
    .bind(fields.tenant_id)
    .bind(fields.id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "integrity load studies"))?;

    let evidence: Vec<EvidenceHashRow> = sqlx::query_as(
        r#"
        SELECT id, slot_code, file_name, mime_type, file_size_bytes, sha256
        FROM public.evidence_files
        WHERE tenant_id = $1
          AND owner_module = $2
          AND owner_id = $3
          AND status = 'COMMITTED'
        ORDER BY COALESCE(slot_code, '') ASC, sha256 ASC, id ASC
        "#,
    )
    .bind(fields.tenant_id)
    .bind(MODULE)
    .bind(fields.id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "integrity load evidence"))?;

    let study_count = studies.len();
    let evidence_count = evidence.len();

    let studies_json: Vec<Value> = studies
        .into_iter()
        .map(|s| {
            json!({
                "id": s.0,
                "protocol_code": s.1,
                "protocol_version": s.2,
                "engine_version": s.3,
                "display_order": s.4,
                "is_sample_data": s.5,
                "input_payload": s.6,
                "result_payload": s.7,
                "cross_links_json": s.8,
                "verdict": s.9,
            })
        })
        .collect();

    let evidence_json: Vec<Value> = evidence
        .into_iter()
        .map(|f| {
            json!({
                "id": f.0,
                "slot_code": f.1,
                "file_name": f.2,
                "mime_type": f.3,
                "file_size_bytes": f.4,
                "sha256": f.5,
            })
        })
        .collect();

    let approved_at_iso = fields
        .approved_at
        .map(|dt| normalize_audit_timestamp(dt).to_rfc3339_opts(SecondsFormat::Micros, true));

    let payload = json!({
        "schema_version": 1,
        "dossier": {
            "id": fields.id,
            "tenant_id": fields.tenant_id,
            "dossier_code": fields.dossier_code,
            "target_type": fields.target_type,
            "equipment_id": fields.equipment_id,
            "test_id": fields.test_id,
            "inventory_lot_id": fields.inventory_lot_id,
            "template_code": fields.template_code,
            "title": fields.title,
            "notes": fields.notes,
            "overall_verdict": fields.overall_verdict,
            "capa_ticket_id": fields.capa_ticket_id,
            "approved_by": fields.approved_by,
            "approved_at": approved_at_iso,
        },
        "studies": studies_json,
        "evidence_files": evidence_json,
    });

    let canonical = canonical_json(Some(&payload));
    let mut hasher = Sha256::new();
    hasher.update(canonical.as_bytes());
    let hash = hex::encode(hasher.finalize());

    Ok(HashComputeOutput {
        hash,
        study_count,
        evidence_count,
    })
}

/// So sánh 2 chuỗi hex `SHA-256` theo thời gian hằng (`subtle::ConstantTimeEq`).
pub(super) fn hashes_match_ct(stored: Option<&str>, computed: &str) -> bool {
    let Some(s) = stored.map(str::trim) else {
        return false;
    };
    s.len() == computed.len() && bool::from(s.as_bytes().ct_eq(computed.as_bytes()))
}

async fn verify_dossier_hash(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<VerifyHashResponse>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let cur: PgRow = sqlx::query(
        r#"
        SELECT dossier_code, target_type, equipment_id, test_id, inventory_lot_id,
               template_code, title, notes, status, overall_verdict, capa_ticket_id,
               approved_by, approved_at, btrim(integrity_hash) AS integrity_hash
        FROM public.validation_dossiers
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tid)
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "verify hash load dossier"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm."))?;

    let status: String = cur.get("status");
    let stored_hash: Option<String> = cur.get("integrity_hash");
    let fields = HashDossierFields {
        id,
        tenant_id: tid,
        dossier_code: cur.get("dossier_code"),
        target_type: cur.get("target_type"),
        equipment_id: cur.get("equipment_id"),
        test_id: cur.get("test_id"),
        inventory_lot_id: cur.get("inventory_lot_id"),
        template_code: cur.get("template_code"),
        title: cur.get("title"),
        notes: cur.get("notes"),
        overall_verdict: cur.get("overall_verdict"),
        capa_ticket_id: cur.get("capa_ticket_id"),
        approved_by: cur.get("approved_by"),
        approved_at: cur.get("approved_at"),
    };
    let out = compute_hash_for_fields(&mut tx, &fields).await?;
    tx.commit().await?;

    let valid = status == STATUS_LOCKED && hashes_match_ct(stored_hash.as_deref(), &out.hash);
    Ok(ApiResponse::ok(VerifyHashResponse {
        dossier_id: id,
        status,
        valid,
        stored_hash,
        computed_hash: out.hash,
        study_count: out.study_count,
        evidence_count: out.evidence_count,
    }))
}
