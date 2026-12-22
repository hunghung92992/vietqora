use super::support::{db_error, is_level1_manager, module_gate, read_gate, score_for_cabinet};
use crate::state::AppState;
use axum::routing::get;
use axum::{
    Extension, Router,
    extract::{Path, State},
};
use chrono::{DateTime, Utc};
use serde::Serialize;
use sqlx::Row;
use std::collections::HashMap;
use uuid::Uuid;
use vietqora_calc_engine::iso2429::{StarLevel, load_manifest};
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Debug, Serialize)]
struct SubItemDefDto {
    code: String,
    title: String,
}

#[derive(Debug, Serialize)]
struct EvaluationSummaryDto {
    id: Uuid,
    chapter_no: i16,
    criterion_code: String,
    title: String,
    max_score: u16,
    star_level: i16,
    status: Option<String>,
    score: Option<f64>,
    comment: Option<String>,
    sub_items_json: serde_json::Value,
    sub_item_defs: Vec<SubItemDefDto>,
}

#[derive(Debug, Serialize)]
struct CabinetResponse {
    id: Uuid,
    fiscal_year: i32,
    status: String,
    lab_info_json: serde_json::Value,
    total_score: Option<f64>,
    applied_max_score: Option<f64>,
    achieved_level: Option<i16>,
    integrity_hash: Option<String>,
    locked_at: Option<DateTime<Utc>>,
    score: vietqora_calc_engine::iso2429::CabinetScoreResult,
    evaluations: Vec<EvaluationSummaryDto>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/api/v1/iso2429/cabinets/{year}", get(get_cabinet))
}

async fn get_cabinet(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i32>,
) -> Result<ApiResponse<CabinetResponse>, ApiError> {
    read_gate(&ctx)?;
    if !(2020..=2100).contains(&year) {
        return Err(ApiError::validation(
            "Năm tài chính phải nằm trong khoảng 2020..=2100.",
        ));
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    module_gate(&mut tx, &ctx).await?;
    let tenant = tx.tenant_id();
    let select_sql = "SELECT id,fiscal_year,status,lab_info_json,total_score::double precision AS total_score,applied_max_score::double precision AS applied_max_score,achieved_level,integrity_hash,locked_at FROM public.iso2429_cabinets WHERE tenant_id=$1 AND fiscal_year=$2";
    let row = sqlx::query(select_sql)
        .bind(tenant)
        .bind(year)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "load cabinet"))?;
    let row = match row {
        Some(row) => row,
        None => {
            if !is_level1_manager(&ctx) {
                return Err(ApiError::not_found(
                    "Chưa có tủ hồ sơ 2429-BYT cho năm tài chính này.",
                ));
            }
            let id = Uuid::new_v4();
            sqlx::query(
                "INSERT INTO public.iso2429_cabinets(id,tenant_id,fiscal_year) VALUES($1,$2,$3)",
            )
            .bind(id)
            .bind(tenant)
            .bind(year)
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(super::support::constraint_error)?;
            seed_cabinet_evaluations(&mut tx, id).await?;
            sqlx::query(select_sql)
                .bind(tenant)
                .bind(year)
                .fetch_one(tx.tx_mut().as_mut())
                .await
                .map_err(|e| db_error(e, "reload cabinet"))?
        }
    };
    let id: Uuid = row.try_get("id").map_err(|e| db_error(e, "cabinet id"))?;
    let score = score_for_cabinet(&mut tx, id).await?;
    let evaluations = load_evaluations(&mut tx, id).await?;
    let response = CabinetResponse {
        id,
        fiscal_year: row
            .try_get("fiscal_year")
            .map_err(|e| db_error(e, "year"))?,
        status: row.try_get("status").map_err(|e| db_error(e, "status"))?,
        lab_info_json: row
            .try_get("lab_info_json")
            .map_err(|e| db_error(e, "lab info"))?,
        total_score: row.try_get("total_score").ok(),
        applied_max_score: row.try_get("applied_max_score").ok(),
        achieved_level: row.try_get("achieved_level").ok(),
        integrity_hash: row.try_get("integrity_hash").ok(),
        locked_at: row.try_get("locked_at").ok(),
        score,
        evaluations,
    };
    tx.commit().await?;
    Ok(ApiResponse::ok(response))
}

async fn seed_cabinet_evaluations(tx: &mut TenantTx<'_>, cabinet_id: Uuid) -> Result<(), ApiError> {
    let manifest = load_manifest().map_err(|_| ApiError::internal())?;
    let tenant = tx.tenant_id();
    for ch in &manifest.chapters {
        for crit in &ch.criteria {
            let star: i16 = match crit.star_level {
                StarLevel::None => 0,
                StarLevel::Star1 => 1,
                StarLevel::Star3 => 3,
            };
            sqlx::query("INSERT INTO public.iso2429_evaluations(id,tenant_id,cabinet_id,chapter_no,criterion_code,star_level) VALUES($1,$2,$3,$4,$5,$6) ON CONFLICT (tenant_id,cabinet_id,criterion_code) DO NOTHING")
                .bind(Uuid::new_v4())
                .bind(tenant)
                .bind(cabinet_id)
                .bind(i16::from(ch.chapter_no))
                .bind(&crit.code)
                .bind(star)
                .execute(tx.tx_mut().as_mut())
                .await
                .map_err(super::support::constraint_error)?;
        }
    }
    Ok(())
}

async fn load_evaluations(
    tx: &mut TenantTx<'_>,
    cabinet_id: Uuid,
) -> Result<Vec<EvaluationSummaryDto>, ApiError> {
    let manifest = load_manifest().map_err(|_| ApiError::internal())?;
    let mut order_meta = HashMap::with_capacity(manifest.criteria_count());
    let mut ord = 0usize;
    for ch in &manifest.chapters {
        for crit in &ch.criteria {
            order_meta.insert(crit.code.as_str(), (ord, crit));
            ord += 1;
        }
    }
    let rows = sqlx::query("SELECT id,chapter_no,criterion_code,star_level,status,score::double precision AS score,comment,sub_items_json FROM public.iso2429_evaluations WHERE tenant_id=$1 AND cabinet_id=$2")
        .bind(tx.tenant_id())
        .bind(cabinet_id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|e| db_error(e, "load evaluations"))?;
    let mut keyed = Vec::with_capacity(rows.len());
    for row in rows {
        let code: String = row
            .try_get("criterion_code")
            .map_err(|e| db_error(e, "eval code"))?;
        let (rank, title, max_score, sub_item_defs) =
            if let Some((idx, def)) = order_meta.get(code.as_str()) {
                let subs = def
                    .sub_items
                    .iter()
                    .map(|s| SubItemDefDto {
                        code: s.code.clone(),
                        title: s.title.clone(),
                    })
                    .collect();
                (*idx, def.title.clone(), def.max_score, subs)
            } else {
                (usize::MAX, code.clone(), 0, Vec::new())
            };
        keyed.push((
            rank,
            EvaluationSummaryDto {
                id: row.try_get("id").map_err(|e| db_error(e, "eval id"))?,
                chapter_no: row
                    .try_get("chapter_no")
                    .map_err(|e| db_error(e, "eval chapter"))?,
                criterion_code: code,
                title,
                max_score,
                star_level: row
                    .try_get("star_level")
                    .map_err(|e| db_error(e, "eval star"))?,
                status: row.try_get("status").ok(),
                score: row.try_get("score").ok(),
                comment: row.try_get("comment").ok(),
                sub_items_json: row
                    .try_get("sub_items_json")
                    .map_err(|e| db_error(e, "eval subitems"))?,
                sub_item_defs,
            },
        ));
    }
    keyed.sort_by_key(|(rank, _)| *rank);
    Ok(keyed.into_iter().map(|(_, dto)| dto).collect())
}
