use super::personnel::access;
use super::personnel_dossiers::{ANNUAL, MULTI};
use super::support::{db_error, module_gate};
use crate::state::AppState;
use axum::{
    Extension, Router,
    extract::{Query, State},
    routing::get,
};
use chrono::{Datelike, Utc};
use serde::Deserialize;
use serde_json::{Value, json};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

#[derive(Deserialize)]
struct MatrixQuery {
    year: Option<i32>,
}

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/api/v1/iso2429/personnel/matrix", get(matrix))
}

async fn matrix(
    State(s): State<AppState>,
    Extension(c): Extension<TenantContext>,
    Query(q): Query<MatrixQuery>,
) -> Result<ApiResponse<Value>, ApiError> {
    access(&c)?;
    let year = q.year.unwrap_or_else(|| Utc::now().year());
    let mut tx = TenantTx::begin(&s.db, &c).await?;
    module_gate(&mut tx, &c).await?;
    let profiles = sqlx::query("SELECT id,full_name_display,position_title,department FROM public.personnel_profiles WHERE tenant_id=$1 AND is_active ORDER BY full_name_display,id")
        .bind(tx.tenant_id()).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "matrix profiles"))?;
    let recs = sqlx::query("SELECT personnel_id,record_kind,status FROM public.personnel_dossier_records WHERE tenant_id=$1 AND ((evidence_scope='ANNUAL' AND fiscal_year=$2) OR (evidence_scope='MULTI_YEAR' AND valid_from_year<=$2 AND (valid_until_year IS NULL OR valid_until_year>=$2))) ORDER BY updated_at DESC")
        .bind(tx.tenant_id()).bind(year).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| db_error(e, "matrix records"))?;
    let mut by_key = std::collections::HashMap::<(Uuid, String), String>::new();
    for r in recs {
        let pid: Uuid = r.try_get("personnel_id").map_err(|e| db_error(e, "pid"))?;
        let kind: String = r.try_get("record_kind").map_err(|e| db_error(e, "kind"))?;
        let st: String = r.try_get("status").map_err(|e| db_error(e, "status"))?;
        by_key.entry((pid, kind)).or_insert(st);
    }
    let all_kinds: Vec<&str> = MULTI.iter().chain(ANNUAL.iter()).copied().collect();
    let (mut rows_out, mut verified_total) = (Vec::with_capacity(profiles.len()), 0usize);
    for p in &profiles {
        let pid: Uuid = p.try_get("id").map_err(|e| db_error(e, "pid"))?;
        let mut cells = serde_json::Map::new();
        let mut verified = 0usize;
        for &k in &all_kinds {
            let st = by_key
                .get(&(pid, k.to_owned()))
                .cloned()
                .unwrap_or_else(|| "MISSING".to_owned());
            if st == "VERIFIED" {
                verified += 1;
            }
            cells.insert(k.to_owned(), Value::String(st));
        }
        verified_total += verified;
        rows_out.push(json!({
            "id": pid,
            "full_name_display": p.try_get::<String, _>("full_name_display").map_err(|e| db_error(e, "name"))?,
            "position_title": p.try_get::<String, _>("position_title").map_err(|e| db_error(e, "pos"))?,
            "department": p.try_get::<String, _>("department").map_err(|e| db_error(e, "dep"))?,
            "records": Value::Object(cells),
            "verified_count": verified,
            "total_required": all_kinds.len()
        }));
    }
    let total_req = profiles.len() * all_kinds.len();
    let pct = if total_req == 0 {
        0.0
    } else {
        (verified_total as f64) * 100.0 / (total_req as f64)
    };
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({"fiscal_year": year, "personnel": rows_out, "verified_count": verified_total, "total_required": total_req, "completion_pct": pct}),
    ))
}
