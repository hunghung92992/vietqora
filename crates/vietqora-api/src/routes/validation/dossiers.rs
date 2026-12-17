//! Truy vấn chỉ đọc Hồ sơ XNGTSD (`GET /api/v1/validation/dossiers`, `GET .../dossiers/{id}`).

use axum::extract::{Path, Query, State};
use axum::routing::get;
use axum::{Extension, Router};
use sqlx::{Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::routes::mod014_equipment::escape_like;
use crate::state::AppState;

use super::dto::{
    DossierDetailDto, DossierListResponse, DossierSummaryDto, LinkedRefSummary, ListDossiersQuery,
    StudyDto,
};
use super::studies_compute::map_study_row;
use super::{
    MODULE, ensure_read, ensure_validation_enabled, map_db, validate_dossier_status_filter,
    validate_target_type,
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/validation/dossiers", get(list_dossiers))
        .route("/api/v1/validation/dossiers/{id}", get(get_dossier))
}

fn opt_link(
    id: Option<Uuid>,
    code: Option<String>,
    name: Option<String>,
    extra: Option<String>,
) -> Option<LinkedRefSummary> {
    Some(LinkedRefSummary {
        id: id?,
        code: code?,
        name: name?,
        extra,
    })
}

pub(super) async fn load_dossier_detail(
    tx: &mut TenantTx<'_>,
    id: Uuid,
) -> Result<DossierDetailDto, ApiError> {
    let tid = tx.tenant_id();
    let row: PgRow = sqlx::query(
        r#"
        SELECT d.id, d.dossier_code, d.target_type, d.title, d.notes, d.reopen_reason,
               d.template_code, d.equipment_id, d.test_id, d.inventory_lot_id, d.capa_ticket_id,
               d.status, d.overall_verdict, btrim(d.integrity_hash) AS integrity_hash,
               d.approved_by, d.approved_at, d.created_by, d.created_at, d.updated_at,
               eq.code AS eq_code, eq.name AS eq_name,
               tc.code AS test_code, tc.name AS test_name, tc.unit AS test_unit,
               il.lot_number AS lot_number, il.item_name AS lot_item_name, il.qc_status AS lot_qc_status,
               ct.ticket_code AS capa_code, ct.status AS capa_status,
               (SELECT COUNT(*)::bigint FROM public.evidence_files ef
                 WHERE ef.tenant_id = d.tenant_id AND ef.owner_module = $3
                   AND ef.owner_id = d.id AND ef.status = 'COMMITTED') AS evidence_count
        FROM public.validation_dossiers d
        LEFT JOIN public.equipment eq ON eq.tenant_id = d.tenant_id AND eq.id = d.equipment_id
        LEFT JOIN public.test_catalogs tc ON tc.tenant_id = d.tenant_id AND tc.id = d.test_id
        LEFT JOIN public.inventory_lots il ON il.tenant_id = d.tenant_id AND il.id = d.inventory_lot_id
        LEFT JOIN public.capa_tickets ct ON ct.tenant_id = d.tenant_id AND ct.id = d.capa_ticket_id
        WHERE d.tenant_id = $1 AND d.id = $2
        "#,
    )
    .bind(tid)
    .bind(id)
    .bind(MODULE)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "load dossier detail"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ XNGTSD trong phòng xét nghiệm."))?;

    let study_rows: Vec<PgRow> = sqlx::query(
        r#"
        SELECT id, dossier_id, protocol_code, protocol_version, engine_version, display_order,
               is_sample_data, input_payload, result_payload, cross_links_json, verdict,
               created_at, updated_at
        FROM public.validation_studies
        WHERE tenant_id = $1 AND dossier_id = $2
        ORDER BY display_order ASC, created_at ASC, id ASC
        "#,
    )
    .bind(tid)
    .bind(id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "load dossier studies"))?;

    let studies: Vec<StudyDto> = study_rows.iter().map(map_study_row).collect();
    let has_sample_data = studies.iter().any(|s| s.is_sample_data);
    let equipment_id: Option<Uuid> = row.get("equipment_id");
    let test_id: Option<Uuid> = row.get("test_id");
    let inventory_lot_id: Option<Uuid> = row.get("inventory_lot_id");
    let capa_ticket_id: Option<Uuid> = row.get("capa_ticket_id");

    Ok(DossierDetailDto {
        id: row.get("id"),
        dossier_code: row.get("dossier_code"),
        target_type: row.get("target_type"),
        title: row.get("title"),
        notes: row.get("notes"),
        reopen_reason: row.get("reopen_reason"),
        template_code: row.get("template_code"),
        equipment_id,
        test_id,
        inventory_lot_id,
        capa_ticket_id,
        status: row.get("status"),
        overall_verdict: row.get("overall_verdict"),
        integrity_hash: row.get("integrity_hash"),
        approved_by: row.get("approved_by"),
        approved_at: row.get("approved_at"),
        created_by: row.get("created_by"),
        created_at: row.get("created_at"),
        updated_at: row.get("updated_at"),
        has_sample_data,
        evidence_count: row.get("evidence_count"),
        equipment: opt_link(equipment_id, row.get("eq_code"), row.get("eq_name"), None),
        test: opt_link(
            test_id,
            row.get("test_code"),
            row.get("test_name"),
            row.get("test_unit"),
        ),
        inventory_lot: opt_link(
            inventory_lot_id,
            row.get("lot_number"),
            row.get("lot_item_name"),
            row.get("lot_qc_status"),
        ),
        capa_ticket: opt_link(
            capa_ticket_id,
            row.get("capa_code"),
            Some("Phiếu SKPH/CAPA".to_owned()),
            row.get("capa_status"),
        ),
        studies,
    })
}

async fn list_dossiers(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(q): Query<ListDossiersQuery>,
) -> Result<ApiResponse<DossierListResponse>, ApiError> {
    ensure_read(&ctx)?;
    let limit = q.limit.unwrap_or(50).clamp(1, 200);
    let offset = q.offset.unwrap_or(0).max(0);
    let status = q
        .status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(validate_dossier_status_filter)
        .transpose()?;
    let target_type = q
        .target_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(validate_target_type)
        .transpose()?;
    let pattern = match q.q.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
        None => None,
        Some(s) if s.chars().count() > 128 => {
            return Err(ApiError::validation(
                "Từ khóa tìm kiếm (`q`) không được vượt quá 128 ký tự.",
            ));
        }
        Some(s) => Some(format!("%{}%", escape_like(s))),
    };

    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let tid = tx.tenant_id();

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)::bigint FROM public.validation_dossiers d
        WHERE d.tenant_id = $1
          AND ($2::text IS NULL OR d.status = $2)
          AND ($3::text IS NULL OR d.target_type = $3)
          AND ($4::uuid IS NULL OR d.equipment_id = $4)
          AND ($5::uuid IS NULL OR d.test_id = $5)
          AND ($6::uuid IS NULL OR d.inventory_lot_id = $6)
          AND ($7::text IS NULL OR d.dossier_code ILIKE $7 ESCAPE '\' OR d.title ILIKE $7 ESCAPE '\')
        "#,
    )
    .bind(tid)
    .bind(status.as_deref())
    .bind(target_type.as_deref())
    .bind(q.equipment_id)
    .bind(q.test_id)
    .bind(q.inventory_lot_id)
    .bind(pattern.as_deref())
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "count dossiers"))?;

    let rows: Vec<PgRow> = sqlx::query(
        r#"
        SELECT d.id, d.dossier_code, d.target_type, d.title, d.template_code,
               d.equipment_id, d.test_id, d.inventory_lot_id, d.status, d.overall_verdict,
               btrim(d.integrity_hash) AS integrity_hash, d.capa_ticket_id,
               d.approved_by, d.approved_at, d.created_by, d.created_at, d.updated_at,
               (SELECT COUNT(*)::bigint FROM public.validation_studies s
                 WHERE s.tenant_id = d.tenant_id AND s.dossier_id = d.id) AS study_count,
               EXISTS(SELECT 1 FROM public.validation_studies s
                 WHERE s.tenant_id = d.tenant_id AND s.dossier_id = d.id AND s.is_sample_data) AS has_sample_data,
               (SELECT COUNT(*)::bigint FROM public.evidence_files ef
                 WHERE ef.tenant_id = d.tenant_id AND ef.owner_module = $8
                   AND ef.owner_id = d.id AND ef.status = 'COMMITTED') AS evidence_count
        FROM public.validation_dossiers d
        WHERE d.tenant_id = $1
          AND ($2::text IS NULL OR d.status = $2)
          AND ($3::text IS NULL OR d.target_type = $3)
          AND ($4::uuid IS NULL OR d.equipment_id = $4)
          AND ($5::uuid IS NULL OR d.test_id = $5)
          AND ($6::uuid IS NULL OR d.inventory_lot_id = $6)
          AND ($7::text IS NULL OR d.dossier_code ILIKE $7 ESCAPE '\' OR d.title ILIKE $7 ESCAPE '\')
        ORDER BY d.updated_at DESC, d.id DESC
        LIMIT $9 OFFSET $10
        "#,
    )
    .bind(tid)
    .bind(status.as_deref())
    .bind(target_type.as_deref())
    .bind(q.equipment_id)
    .bind(q.test_id)
    .bind(q.inventory_lot_id)
    .bind(pattern.as_deref())
    .bind(MODULE)
    .bind(limit)
    .bind(offset)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "list dossiers"))?;
    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(|r| DossierSummaryDto {
            id: r.get("id"),
            dossier_code: r.get("dossier_code"),
            target_type: r.get("target_type"),
            title: r.get("title"),
            template_code: r.get("template_code"),
            equipment_id: r.get("equipment_id"),
            test_id: r.get("test_id"),
            inventory_lot_id: r.get("inventory_lot_id"),
            status: r.get("status"),
            overall_verdict: r.get("overall_verdict"),
            integrity_hash: r.get("integrity_hash"),
            capa_ticket_id: r.get("capa_ticket_id"),
            study_count: r.get("study_count"),
            has_sample_data: r.get("has_sample_data"),
            evidence_count: r.get("evidence_count"),
            approved_by: r.get("approved_by"),
            approved_at: r.get("approved_at"),
            created_by: r.get("created_by"),
            created_at: r.get("created_at"),
            updated_at: r.get("updated_at"),
        })
        .collect();

    Ok(ApiResponse::ok(DossierListResponse {
        items,
        total,
        limit,
        offset,
    }))
}

async fn get_dossier(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<DossierDetailDto>, ApiError> {
    ensure_read(&ctx)?;
    let mut tx = TenantTx::begin_repeatable_read(&state.db, &ctx).await?;
    ensure_validation_enabled(&mut tx, &ctx).await?;
    let detail = load_dossier_detail(&mut tx, id).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(detail))
}
