#![forbid(unsafe_code)]

//! Export routes: 5-sheet XLSX, 8-folder ZIP bundle, and 13 auto-filled MOH `.docx` templates.

use axum::extract::{Path, State};
use axum::response::Response;
use axum::routing::get;
use axum::{Extension, Router};
use serde_json::Value;
use sqlx::Row;
use vietqora_domain::{ApiError, TenantContext};
use vietqora_reports::{
    HivBoxExportRow, HivDossierExportInput, HivEvalExportRow, HivEvidenceExportRow,
    HivStrategyExportRow, build_hiv_dossier_zip, find_hiv_template, render_hiv_dossier_xlsx,
    render_hiv_template_docx,
};

use crate::state::AppState;

use super::cabinet::ensure_cabinet_row;
use super::catalog::{HIV_CHECKLIST_ITEMS, find_drawer};
use super::support::{begin_hiv_tx, binary_download_response, db_error, map_report_err};

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/hiv-dossier/cabinets/{year}/export/xlsx",
            get(export_xlsx),
        )
        .route(
            "/api/v1/hiv-dossier/cabinets/{year}/export/zip",
            get(export_zip),
        )
        .route(
            "/api/v1/hiv-dossier/templates/{code}/docx",
            get(export_template_docx),
        )
}

async fn load_export_input(
    state: &AppState,
    ctx: &TenantContext,
    year: i32,
) -> Result<HivDossierExportInput, ApiError> {
    if !(2020..=2100).contains(&year) {
        return Err(ApiError::validation("Năm xuất tủ hồ sơ HIV không hợp lệ."));
    }
    let mut tx = begin_hiv_tx(&state.db, ctx).await?;
    let org_name: String = sqlx::query_scalar(
        "SELECT coalesce(nullif(btrim(organization_name), ''), name) \
           FROM public.tenants WHERE id = $1",
    )
    .bind(tx.tenant_id())
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load tenant org for HIV export"))?;

    let cab = ensure_cabinet_row(&mut tx, year, false).await?;
    let eval_rows: Vec<(String, Option<String>, String)> = if cab.id.is_nil() {
        Vec::new()
    } else {
        sqlx::query_as(
            "SELECT item_code, status, comment FROM public.hiv_evaluations \
             WHERE tenant_id = $1 AND cabinet_id = $2",
        )
        .bind(tx.tenant_id())
        .bind(cab.id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "load hiv evals for export"))?
    };

    let ev_rows = sqlx::query(
        "SELECT drawer_no, item_code, related_item_codes, evidence_scope, valid_from_year, \
                valid_to_year, status, file_name_snapshot, description, sha256 \
           FROM public.hiv_evidence_items \
          WHERE tenant_id = $1 AND status <> 'ARCHIVED' \
          ORDER BY drawer_no, item_code, created_at DESC",
    )
    .bind(tx.tenant_id())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load hiv evidences for export"))?;

    let mut evidences = Vec::with_capacity(ev_rows.len());
    let mut active_links: Vec<(String, Vec<String>)> = Vec::new();
    for r in &ev_rows {
        let drawer_no: i16 = r.try_get("drawer_no").map_err(|_| ApiError::internal())?;
        let item_code: String = r.try_get("item_code").map_err(|_| ApiError::internal())?;
        let rel: Vec<String> = r
            .try_get("related_item_codes")
            .map_err(|_| ApiError::internal())?;
        let scope: String = r
            .try_get("evidence_scope")
            .map_err(|_| ApiError::internal())?;
        let vf: i32 = r
            .try_get("valid_from_year")
            .map_err(|_| ApiError::internal())?;
        let vt: Option<i32> = r
            .try_get("valid_to_year")
            .map_err(|_| ApiError::internal())?;
        let status: String = r.try_get("status").map_err(|_| ApiError::internal())?;
        if status == "ACTIVE" && vf <= year && vt.is_none_or(|y| y >= year) {
            active_links.push((item_code.clone(), rel));
        }
        let valid_range = match vt {
            Some(y) => format!("{vf}-{y}"),
            None => format!("{vf}+"),
        };
        evidences.push(HivEvidenceExportRow {
            drawer_no: drawer_no as u8,
            item_code,
            title: r
                .try_get("file_name_snapshot")
                .map_err(|_| ApiError::internal())?,
            scope,
            valid_range,
            status,
            description: r.try_get("description").map_err(|_| ApiError::internal())?,
            sha256: r.try_get("sha256").map_err(|_| ApiError::internal())?,
        });
    }

    let evaluations: Vec<HivEvalExportRow> = HIV_CHECKLIST_ITEMS
        .iter()
        .map(|def| {
            let found = eval_rows.iter().find(|(c, _, _)| c == def.item_code);
            let ev_cnt = active_links
                .iter()
                .filter(|(c, rel)| c == def.item_code || rel.iter().any(|x| x == def.item_code))
                .count();
            HivEvalExportRow {
                drawer_no: def.drawer_no as u8,
                drawer_title: find_drawer(def.drawer_no)
                    .map(|d| d.title.to_owned())
                    .unwrap_or_default(),
                item_code: def.item_code.to_owned(),
                item_title: def.title.to_owned(),
                status: found
                    .and_then(|(_, s, _)| s.clone())
                    .unwrap_or_else(|| "CHUA_CHAM".to_owned()),
                comment: found.map(|(_, _, c)| c.clone()).unwrap_or_default(),
                evidence_count: ev_cnt,
            }
        })
        .collect();

    let strat_rows = sqlx::query(
        "SELECT panel_code, status, effective_from::text AS ef, sp1_name, sp1_principle, \
                sp2_name, sp2_principle, sp3_name, sp3_principle, algorithm_note \
           FROM public.hiv_strategy_panels WHERE tenant_id = $1 ORDER BY effective_from DESC",
    )
    .bind(tx.tenant_id())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load hiv strategies for export"))?;
    let mut strategies = Vec::with_capacity(strat_rows.len());
    for r in &strat_rows {
        let s1n: String = r.try_get("sp1_name").map_err(|_| ApiError::internal())?;
        let s1p: String = r
            .try_get("sp1_principle")
            .map_err(|_| ApiError::internal())?;
        let s2n: String = r.try_get("sp2_name").map_err(|_| ApiError::internal())?;
        let s2p: String = r
            .try_get("sp2_principle")
            .map_err(|_| ApiError::internal())?;
        let s3n: String = r.try_get("sp3_name").map_err(|_| ApiError::internal())?;
        let s3p: String = r
            .try_get("sp3_principle")
            .map_err(|_| ApiError::internal())?;
        strategies.push(HivStrategyExportRow {
            panel_code: r.try_get("panel_code").map_err(|_| ApiError::internal())?,
            status: r.try_get("status").map_err(|_| ApiError::internal())?,
            effective_from: r.try_get("ef").map_err(|_| ApiError::internal())?,
            sp1: format!("{s1n} ({s1p})"),
            sp2: format!("{s2n} ({s2p})"),
            sp3: format!("{s3n} ({s3p})"),
            algorithm_note: r
                .try_get("algorithm_note")
                .map_err(|_| ApiError::internal())?,
        });
    }

    let box_rows = sqlx::query(
        "SELECT freezer_code, rack_code, box_code, temperature_c::text AS tc, \
                rows_count, cols_count, status, slots_json \
           FROM public.hiv_storage_boxes WHERE tenant_id = $1 ORDER BY started_date DESC",
    )
    .bind(tx.tenant_id())
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load hiv boxes for export"))?;
    let mut storage_boxes = Vec::with_capacity(box_rows.len());
    for r in &box_rows {
        let rc: i16 = r.try_get("rows_count").map_err(|_| ApiError::internal())?;
        let cc: i16 = r.try_get("cols_count").map_err(|_| ApiError::internal())?;
        let slots: Value = r.try_get("slots_json").map_err(|_| ApiError::internal())?;
        let occ = slots.as_array().map(Vec::len).unwrap_or(0);
        storage_boxes.push(HivBoxExportRow {
            freezer_code: r
                .try_get("freezer_code")
                .map_err(|_| ApiError::internal())?,
            rack_code: r.try_get("rack_code").map_err(|_| ApiError::internal())?,
            box_code: r.try_get("box_code").map_err(|_| ApiError::internal())?,
            temperature_c: r.try_get("tc").map_err(|_| ApiError::internal())?,
            occupied_slots: occ,
            total_slots: (rc as usize) * (cc as usize),
            status: r.try_get("status").map_err(|_| ApiError::internal())?,
        });
    }

    tx.commit().await?;
    Ok(HivDossierExportInput {
        organization_name: org_name,
        fiscal_year: year,
        cabinet_status: cab.status,
        integrity_hash: cab.integrity_hash,
        evaluations,
        strategies,
        evidences,
        storage_boxes,
    })
}

async fn export_xlsx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<Response, ApiError> {
    let input = load_export_input(&state, &ctx, year).await?;
    let bytes = render_hiv_dossier_xlsx(&input).map_err(map_report_err)?;
    binary_download_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet",
        &format!("vietqora_hiv_dossier_{year}.xlsx"),
    )
}

async fn export_zip(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<Response, ApiError> {
    let input = load_export_input(&state, &ctx, year).await?;
    let bytes = build_hiv_dossier_zip(&input).map_err(map_report_err)?;
    binary_download_response(
        bytes,
        "application/zip",
        &format!("vietqora_hiv_dossier_{year}.zip"),
    )
}

async fn export_template_docx(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(code): Path<String>,
) -> Result<Response, ApiError> {
    let meta = find_hiv_template(&code)
        .ok_or_else(|| ApiError::not_found("Không tìm thấy mẫu biểu mẫu HIV yêu cầu."))?;
    let mut tx = begin_hiv_tx(&state.db, &ctx).await?;
    let org_name: String = sqlx::query_scalar(
        "SELECT coalesce(nullif(btrim(organization_name), ''), name) \
           FROM public.tenants WHERE id = $1",
    )
    .bind(tx.tenant_id())
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|e| db_error(e, "load org name for HIV template"))?;
    tx.commit().await?;
    let bytes = render_hiv_template_docx(meta.code, &org_name, "KHOA XÉT NGHIỆM")
        .map_err(map_report_err)?;
    binary_download_response(
        bytes,
        "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
        &format!("{}.docx", meta.file_slug),
    )
}
