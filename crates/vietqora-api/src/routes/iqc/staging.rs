use axum::Json;
use axum::extract::{Extension, Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use sqlx::types::Json as DbJson;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, ApiResponse, TenantContext};

use crate::{auth::require_write, state::AppState};

use super::{
    InputPoint, PreparedRun, RecordRun, RunResult, Source, StagingOrigin, begin, begin_read,
    database_error, ensure_review, evaluate_run, lock_chain_rows, lock_operations, persist_run,
    require_manage,
};

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum AutoSource {
    LisAuto,
    AnalyzerAuto,
}

impl AutoSource {
    fn code(self) -> &'static str {
        match self {
            Self::LisAuto => "LIS_AUTO",
            Self::AnalyzerAuto => "ANALYZER_AUTO",
        }
    }

    fn as_run_source(self) -> Source {
        match self {
            Self::LisAuto => Source::LisAuto,
            Self::AnalyzerAuto => Source::AnalyzerAuto,
        }
    }
}

#[derive(Deserialize)]
pub(super) struct InboxQuery {
    source: AutoSource,
    equipment_id: Option<Uuid>,
    test_id: Option<Uuid>,
    qc_lot_id: Option<Uuid>,
    after_at: Option<DateTime<Utc>>,
    after_id: Option<Uuid>,
}

#[derive(Deserialize, Serialize)]
struct StagedPoint {
    chain_id: Uuid,
    level_no: i16,
    lot_number: String,
    value: Option<f64>,
    qual_value: Option<String>,
}

#[derive(Deserialize, Serialize)]
struct StagedBatch {
    id: Uuid,
    source: AutoSource,
    equipment_name: String,
    test_code: String,
    test_name: String,
    method_name: Option<String>,
    measured_at: DateTime<Utc>,
    received_at: DateTime<Utc>,
    points: Vec<StagedPoint>,
}

#[derive(Serialize)]
pub(super) struct Inbox {
    connected: bool,
    items: Vec<StagedBatch>,
    next_cursor: Option<InboxCursor>,
}

#[derive(Serialize)]
struct InboxCursor {
    after_at: DateTime<Utc>,
    after_id: Uuid,
}

pub(super) async fn list(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(req): Query<InboxQuery>,
) -> Result<ApiResponse<Inbox>, ApiError> {
    require_write(&ctx)?;
    if req.after_at.is_some() != req.after_id.is_some() {
        return Err(ApiError::validation(
            "Tham số phân trang hàng chờ không hợp lệ.",
        ));
    }
    let mut tx = begin_read(&state, &ctx).await?;
    let tenant = tx.tenant_id();
    let connected = sqlx::query_scalar(
        "SELECT EXISTS (SELECT 1 FROM public.edge_sync_states
           WHERE tenant_id = $1 AND token_revoked_at IS NULL
             AND last_heartbeat_at BETWEEN now() - interval '5 minutes' AND now())",
    )
    .bind(tenant)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let mut items: Vec<DbJson<StagedBatch>> = sqlx::query_scalar(
        "WITH pending AS (
           SELECT s.batch_id, min(s.received_at) AS received_at
           FROM public.iqc_staged_points s
           JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
           WHERE s.tenant_id = $1 AND s.source = $2 AND s.approved_run_id IS NULL
             AND ($3::uuid IS NULL OR c.equipment_id = $3)
             AND ($4::uuid IS NULL OR c.test_id = $4)
             AND ($5::uuid IS NULL OR c.qc_lot_id = $5)
           GROUP BY s.batch_id
           HAVING ($6::timestamptz IS NULL OR (min(s.received_at), s.batch_id) > ($6, $7))
           ORDER BY received_at, s.batch_id LIMIT 51
         )
         SELECT jsonb_build_object(
           'id', p.batch_id, 'source', s.source, 'equipment_name', e.name,
           'test_code', t.code, 'test_name', t.name, 'method_name', c.method_name,
           'measured_at', s.measured_at, 'received_at', p.received_at, 'points', points.items)
         FROM pending p
         JOIN LATERAL (
           SELECT * FROM public.iqc_staged_points s
           WHERE s.tenant_id = $1 AND s.batch_id = p.batch_id AND s.source = $2
             AND s.approved_run_id IS NULL
           ORDER BY s.chain_id LIMIT 1
         ) s ON true
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
         JOIN public.equipment e ON (e.tenant_id, e.id) = (c.tenant_id, c.equipment_id)
         JOIN public.test_catalogs t ON (t.tenant_id, t.id) = (c.tenant_id, c.test_id)
         CROSS JOIN LATERAL (
           SELECT jsonb_agg(jsonb_build_object(
             'chain_id', q.chain_id, 'level_no', c.level_no, 'lot_number', l.lot_number,
             'value', q.value, 'qual_value', q.qual_value
           ) ORDER BY c.level_no, q.chain_id) AS items
           FROM public.iqc_staged_points q
           JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (q.tenant_id, q.chain_id)
           JOIN public.qc_lots l ON (l.tenant_id, l.id) = (c.tenant_id, c.qc_lot_id)
           WHERE q.tenant_id = $1 AND q.batch_id = p.batch_id AND q.source = $2
             AND q.approved_run_id IS NULL
         ) points
         ORDER BY p.received_at, p.batch_id",
    )
    .bind(tenant)
    .bind(req.source.code())
    .bind(req.equipment_id)
    .bind(req.test_id)
    .bind(req.qc_lot_id)
    .bind(req.after_at)
    .bind(req.after_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let next_cursor = if items.len() > 50 {
        items.pop();
        items.last().map(|row| InboxCursor {
            after_at: row.0.received_at,
            after_id: row.0.id,
        })
    } else {
        None
    };
    tx.commit().await?;
    Ok(ApiResponse::ok(Inbox {
        connected,
        next_cursor,
        items: items.into_iter().map(|row| row.0).collect(),
    }))
}

#[derive(Deserialize)]
struct PendingPoint {
    chain_id: Uuid,
    source: String,
    source_message_id: Uuid,
    mapped_message: bool,
    measured_at: DateTime<Utc>,
    value: Option<f64>,
    qual_value: Option<String>,
    approved_run_id: Option<Uuid>,
}

async fn load(
    tx: &mut TenantTx<'_>,
    id: Uuid,
    review_key: Option<String>,
) -> Result<PreparedRun, ApiError> {
    let rows: Vec<DbJson<PendingPoint>> = sqlx::query_scalar(
        "SELECT to_jsonb(s) || jsonb_build_object('mapped_message',
             c.equipment_id = m.equipment_id AND m.parse_status = 'PARSED')
         FROM public.iqc_staged_points s
         JOIN public.iqc_chains c ON (c.tenant_id, c.id) = (s.tenant_id, s.chain_id)
         JOIN public.lis_device_messages m ON (m.tenant_id, m.id) = (s.tenant_id, s.source_message_id)
         WHERE s.tenant_id = $1 AND s.batch_id = $2
         ORDER BY s.chain_id LIMIT 4",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(database_error)?;
    let rows: Vec<_> = rows.into_iter().map(|row| row.0).collect();
    let first = rows
        .first()
        .ok_or_else(|| ApiError::not_found("Không tìm thấy lượt IQC chờ duyệt."))?;
    if rows.iter().any(|row| row.approved_run_id.is_some()) {
        return Err(ApiError::conflict("Lượt IQC này đã được duyệt."));
    }
    if rows.iter().any(|row| {
        !row.mapped_message
            || row.source != first.source
            || row.source_message_id != first.source_message_id
            || row.measured_at != first.measured_at
    }) {
        return Err(ApiError::validation(
            "Bản tin nguồn, máy xét nghiệm hoặc thời điểm của lượt IQC không đồng nhất.",
        ));
    }
    let kind = match first.source.as_str() {
        "LIS_AUTO" => AutoSource::LisAuto,
        "ANALYZER_AUTO" => AutoSource::AnalyzerAuto,
        _ => return Err(ApiError::internal()),
    };
    let origin = StagingOrigin {
        batch_id: id,
        source_message_id: first.source_message_id,
    };
    PreparedRun::new(
        RecordRun {
            measured_at: Some(first.measured_at),
            source: kind.as_run_source(),
            across_level: true,
            points: rows
                .into_iter()
                .map(|row| InputPoint {
                    chain_id: row.chain_id,
                    value: row.value,
                    qual_value: row.qual_value,
                })
                .collect(),
            review_key,
            staging_origin: Some(origin),
        },
        Utc::now(),
    )
}

pub(super) async fn preview(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<ApiResponse<RunResult>, ApiError> {
    require_write(&ctx)?;
    let mut tx = begin_read(&state, &ctx).await?;
    let run = load(&mut tx, id, None).await?;
    let evaluated = evaluate_run(&mut tx, &run, false).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(evaluated.result))
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(super) struct Approval {
    review_key: String,
}

pub(super) async fn approve(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<Approval>,
) -> Result<(StatusCode, ApiResponse<RunResult>), ApiError> {
    require_manage(&ctx)?;
    let mut tx = begin(&state, &ctx).await?;
    lock_operations(&mut tx).await?;
    let run = load(&mut tx, id, Some(req.review_key)).await?;
    lock_chain_rows(&mut tx, &run.ids).await?;
    let evaluated = evaluate_run(&mut tx, &run, true).await?;
    ensure_review(&run, &evaluated.result, true)?;
    persist_run(&mut tx, &headers, &run, &evaluated).await?;
    for (chain, point) in evaluated.chains.iter().zip(&evaluated.result.points) {
        let updated = sqlx::query(
            "UPDATE public.iqc_staged_points SET approved_run_id = $4
             WHERE tenant_id = $1 AND batch_id = $2 AND chain_id = $3
               AND approved_run_id IS NULL",
        )
        .bind(tx.tenant_id())
        .bind(id)
        .bind(chain.id)
        .bind(point.id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(database_error)?;
        if updated.rows_affected() != 1 {
            return Err(ApiError::conflict(
                "Hàng chờ IQC vừa thay đổi. Vui lòng tải lại.",
            ));
        }
    }
    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(evaluated.result)))
}
