//! XN.QTQL.017 procurement. Prices have their own RLS policy and never enter shared payloads.

use std::collections::{HashMap, HashSet};

use axum::{
    Extension, Json, Router,
    extract::{Path, Query, State},
    http::HeaderMap,
    routing::{get, put},
};
use chrono::{DateTime, NaiveDate, Utc};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use serde_json::{Value, json};
use sqlx::{AssertSqlSafe, FromRow, Row, postgres::PgRow};
use uuid::Uuid;
use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{ApiError, ApiResponse, AuditRecordInput, TenantContext};

use super::{can_approve_lot, round2};
use crate::{
    auth::require_write,
    routes::{
        auth::extract_client_ip,
        mod014_equipment::{
            can_view_financial, ensure_lab_read_access, ensure_mod014_enabled, ensure_zero_pii_json,
        },
    },
    state::AppState,
};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route(
            "/api/v1/inventory/procurement/suppliers",
            get(suppliers).post(save_supplier),
        )
        .route("/api/v1/inventory/procurement/catalog", get(catalog))
        .route("/api/v1/inventory/procurement/catalog/{id}", put(save_item))
        .route("/api/v1/inventory/procurement/sources", get(sources))
        .route(
            "/api/v1/inventory/procurement/records/{kind}",
            get(records).post(save_record),
        )
}

async fn begin<'a>(
    state: &'a AppState,
    ctx: &TenantContext,
    write: bool,
) -> Result<TenantTx<'a>, ApiError> {
    ensure_lab_read_access(ctx)?;
    if write {
        require_write(ctx)?;
        if !can_approve_lot(ctx) {
            return Err(ApiError::forbidden());
        }
    } else if !ctx.is_viewer() && !can_approve_lot(ctx) {
        return Err(ApiError::forbidden());
    }
    let mut tx = TenantTx::begin(&state.db, ctx).await?;
    ensure_mod014_enabled(&mut tx, ctx).await?;
    Ok(tx)
}

fn db_error(error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(err) = &error {
        match err.code().as_deref() {
            Some("23505") => {
                return ApiError::conflict("Mã hồ sơ hoặc tên nhà cung cấp đã tồn tại.");
            }
            Some("23503") => {
                return ApiError::validation(
                    "Hồ sơ liên kết không hợp lệ trong phòng xét nghiệm này.",
                );
            }
            Some("42501") => return ApiError::forbidden(),
            _ => {}
        }
    }
    tracing::error!(%error, "Procurement database error");
    ApiError::database_unavailable()
}

async fn audit(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    entity: &str,
    before: Option<Value>,
    after: Value,
) -> Result<(), ApiError> {
    let action = if before.is_some() { "UPDATE" } else { "CREATE" };
    append_audit_log(
        tx,
        &AuditRecordInput {
            module_code: "MOD-014".into(),
            action: format!("PROCUREMENT_{entity}_{action}"),
            is_high_risk: false,
            before_json: before,
            after_json: Some(after),
            reason: None,
            ip_addr: extract_client_ip(headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    Ok(())
}

fn validate_text(value: &str, max: usize, required: bool) -> Result<(), ApiError> {
    if (required && value.trim().is_empty()) || value.chars().count() > max {
        return Err(ApiError::validation(format!(
            "Kiểm tra trường bắt buộc và giới hạn {max} ký tự."
        )));
    }
    Ok(())
}

fn bounded(value: f64, max: f64) -> Result<f64, ApiError> {
    if !(0.0..=max).contains(&value) {
        return Err(ApiError::validation(
            "Số lượng, thời gian giao hàng hoặc đơn giá ngoài giới hạn.",
        ));
    }
    Ok(value)
}

#[derive(Serialize, Deserialize)]
struct Supplier {
    name: String,
    address: String,
    phone: String,
    supplied_categories: String,
    support_engineer_name: String,
    support_engineer_phone: String,
    is_active: bool,
}

#[derive(Deserialize)]
struct SupplierInput {
    id: Option<Uuid>,
    updated_at: Option<DateTime<Utc>>,
    #[serde(flatten)]
    supplier: Supplier,
}

async fn suppliers(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&state, &ctx, false).await?;
    let rows = sqlx::query_scalar(
        "SELECT to_jsonb(s) - 'tenant_id' FROM public.inventory_suppliers s WHERE tenant_id = $1 ORDER BY name, id",
    ).bind(tx.tenant_id()).fetch_all(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(rows))
}

async fn save_supplier(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(input): Json<SupplierInput>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&state, &ctx, true).await?;
    let mut s = input.supplier;
    s.name = s.name.trim().to_owned();
    for (value, max, required) in [
        (&s.name, 200, true),
        (&s.address, 500, false),
        (&s.phone, 64, false),
        (&s.supplied_categories, 500, false),
        (&s.support_engineer_name, 150, false),
        (&s.support_engineer_phone, 64, false),
    ] {
        validate_text(value, max, required)?;
    }
    ensure_zero_pii_json(&json!(s))?;
    let tenant = tx.tenant_id();
    let before = if let Some(id) = input.id {
        let (row, updated_at): (Value, DateTime<Utc>) = sqlx::query_as(
            "SELECT to_jsonb(s) - 'tenant_id', updated_at FROM public.inventory_suppliers s
             WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
        )
        .bind(tenant)
        .bind(id)
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(db_error)?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy nhà cung cấp."))?;
        if input.updated_at != Some(updated_at) {
            return Err(ApiError::conflict("Hồ sơ đã thay đổi. Vui lòng tải lại."));
        }
        Some(row)
    } else {
        None
    };
    let after: Value = sqlx::query_scalar(
        "INSERT INTO public.inventory_suppliers AS s
          (tenant_id, id, name, address, phone, supplied_categories, support_engineer_name, support_engineer_phone, is_active)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
         ON CONFLICT (tenant_id,id) DO UPDATE SET name = excluded.name, address = excluded.address,
           phone = excluded.phone, supplied_categories = excluded.supplied_categories,
           support_engineer_name = excluded.support_engineer_name, support_engineer_phone = excluded.support_engineer_phone,
           is_active = excluded.is_active
         RETURNING to_jsonb(s) - 'tenant_id'",
    ).bind(tenant).bind(input.id.unwrap_or_else(Uuid::new_v4)).bind(s.name).bind(s.address)
        .bind(s.phone).bind(s.supplied_categories).bind(s.support_engineer_name)
        .bind(s.support_engineer_phone).bind(s.is_active)
        .fetch_one(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    audit(&mut tx, &headers, "SUPPLIER", before, after.clone()).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(after))
}

#[derive(Serialize)]
struct Item {
    id: Uuid,
    sku_code: String,
    name: String,
    unit: String,
    warehouse_group: Option<String>,
    manufacturer: Option<String>,
    equipment_name: Option<String>,
    trade_name: Option<String>,
    bid_decision: Option<String>,
    supplier_id: Option<Uuid>,
    supplier_name: Option<String>,
    lead_time_months: Option<f64>,
    avg_monthly_usage: Option<f64>,
    stock: f64,
    updated_at: DateTime<Utc>,
}

impl FromRow<'_, PgRow> for Item {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            sku_code: row.try_get("sku_code")?,
            name: row.try_get("name")?,
            unit: row.try_get("unit")?,
            warehouse_group: row.try_get("warehouse_group")?,
            manufacturer: row.try_get("manufacturer")?,
            equipment_name: row.try_get("equipment_name")?,
            trade_name: row.try_get("trade_name")?,
            bid_decision: row.try_get("bid_decision")?,
            supplier_id: row.try_get("supplier_id")?,
            supplier_name: row.try_get("supplier_name")?,
            lead_time_months: row.try_get("lead_time_months")?,
            avg_monthly_usage: row.try_get("avg_monthly_usage")?,
            stock: row.try_get("stock")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

const ITEM_QUERY: &str = "SELECT i.id, i.sku_code, i.name, i.unit,
    coalesce(i.warehouse_group, CASE
      WHEN i.category IN ('REAGENT', 'CHEMICAL') THEN 'HOA_CHAT_XN'
      WHEN i.category IN ('CALIBRATOR', 'IQC_MATERIAL') THEN 'SINH_PHAM'
      ELSE 'VTTH' END) AS warehouse_group,
    i.manufacturer, e.name AS equipment_name, i.trade_name, i.bid_decision,
    i.supplier_id, s.name AS supplier_name, i.lead_time_months::float8, i.avg_monthly_usage::float8,
    coalesce(l.stock, 0)::float8 AS stock, i.updated_at
    FROM public.inventory_items i
    LEFT JOIN public.equipment e ON e.tenant_id = i.tenant_id AND e.id = i.equipment_id
    LEFT JOIN public.inventory_suppliers s ON s.tenant_id = i.tenant_id AND s.id = i.supplier_id
    LEFT JOIN (
      SELECT tenant_id, item_id, sum(qty_on_hand) AS stock FROM public.inventory_lots
      WHERE tenant_id = $1 AND qc_status = 'ACCEPTED'
        AND least(expiry_date, open_expiry_date) >= (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
      GROUP BY tenant_id, item_id
    ) l ON l.tenant_id = i.tenant_id AND l.item_id = i.id
    WHERE i.tenant_id = $1";

fn suggestion(lead: f64, usage: f64, needed: f64, stock: f64) -> (f64, f64) {
    let minimum = lead * usage;
    (minimum, (minimum + needed - stock).max(0.0))
}

fn item_json(item: &Item, needed: f64) -> Value {
    let mut value = json!(item);
    let (minimum, suggested) = suggestion(
        item.lead_time_months.unwrap_or_default(),
        item.avg_monthly_usage.unwrap_or_default(),
        needed,
        item.stock,
    );
    value["minimum_stock"] = json!(minimum);
    value["suggested_qty"] = json!(suggested);
    value
}

async fn catalog(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&state, &ctx, false).await?;
    let tenant = tx.tenant_id();
    let items: Vec<Item> = sqlx::query_as(AssertSqlSafe(format!(
        "{ITEM_QUERY} AND i.is_active ORDER BY i.name, i.id"
    )))
    .bind(tenant)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(db_error)?;
    let equipment: Vec<Value> = sqlx::query_scalar(
        "SELECT jsonb_build_object('id', id, 'name', name, 'model', model)
           FROM public.equipment WHERE tenant_id = $1 AND NOT is_deleted AND status <> 'RETIRED'
           ORDER BY name, id",
    )
    .bind(tenant)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(json!({
        "items": items.iter().map(|item| item_json(item, item.avg_monthly_usage.unwrap_or_default())).collect::<Vec<_>>(),
        "equipment": equipment,
    })))
}

#[derive(Deserialize, Serialize)]
#[serde(deny_unknown_fields)]
struct ItemInput {
    updated_at: DateTime<Utc>,
    trade_name: Option<String>,
    bid_decision: Option<String>,
    supplier_id: Option<Uuid>,
    lead_time_months: Option<f64>,
    avg_monthly_usage: Option<f64>,
    warehouse_group: Option<Group>,
}

#[derive(Clone, Copy, Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Group {
    HoaChatXn,
    SinhPham,
    Vtth,
}

async fn save_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(input): Json<ItemInput>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&state, &ctx, true).await?;
    for value in [&input.trade_name, &input.bid_decision]
        .into_iter()
        .flatten()
    {
        validate_text(value, 200, false)?;
    }
    ensure_zero_pii_json(&json!(input))?;
    let lead = input
        .lead_time_months
        .map(|n| bounded(n, 9999.9999))
        .transpose()?;
    let usage = input
        .avg_monthly_usage
        .map(|n| bounded(n, 99_999_999.999_9))
        .transpose()?;
    let tenant = tx.tenant_id();
    let (before, updated_at): (Value, DateTime<Utc>) = sqlx::query_as(
        "SELECT jsonb_build_object('id',id,'trade_name',trade_name,'bid_decision',bid_decision,
            'supplier_id',supplier_id,'lead_time_months',lead_time_months,'avg_monthly_usage',avg_monthly_usage,
            'warehouse_group',warehouse_group), updated_at
         FROM public.inventory_items WHERE tenant_id = $1 AND id = $2 FOR UPDATE",
    ).bind(tenant).bind(id).fetch_optional(tx.tx_mut().as_mut()).await.map_err(db_error)?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy mặt hàng."))?;
    if input.updated_at != updated_at {
        return Err(ApiError::conflict(
            "Mặt hàng đã thay đổi. Vui lòng tải lại.",
        ));
    }
    let after: Value = sqlx::query_scalar(
        "UPDATE public.inventory_items SET trade_name = $3, bid_decision = $4, supplier_id = $5,
            lead_time_months = $6::text::numeric, avg_monthly_usage = $7::text::numeric,
            warehouse_group = $8
         WHERE tenant_id = $1 AND id = $2
         RETURNING jsonb_build_object('id',id,'trade_name',trade_name,'bid_decision',bid_decision,
            'supplier_id',supplier_id,'lead_time_months',lead_time_months,'avg_monthly_usage',avg_monthly_usage,
            'warehouse_group',warehouse_group)",
    ).bind(tenant).bind(id).bind(input.trade_name).bind(input.bid_decision).bind(input.supplier_id)
        .bind(lead.map(|n| format!("{n:.4}"))).bind(usage.map(|n| format!("{n:.4}")))
        .bind(input.warehouse_group.map(|g| json!(g).as_str().unwrap_or_default().to_owned()))
        .fetch_one(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    audit(&mut tx, &headers, "ITEM", Some(before), after.clone()).await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(after))
}

const FAILED_SOURCE: &str = "((kind = 'receipt' AND payload->'overall_passed' = 'false'::jsonb)
    OR (kind = 'comparison' AND payload->'passed' = 'false'::jsonb))";

async fn sources(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    let mut tx = begin(&state, &ctx, true).await?;
    let rows = sqlx::query_scalar(AssertSqlSafe(format!(
        "SELECT jsonb_build_object('id', id, 'kind', kind, 'record_date', record_date, 'code', payload->>'request_code',
           'lot_number', payload->>'new_lot_number', 'expiry_date', payload->>'new_expiry_date',
           'lines', coalesce((SELECT jsonb_agg(jsonb_build_object('lot_number', line->>'lot_number',
             'expiry_date', line->>'expiry_date', 'item_name', line->>'item_name', 'warehouse_group', line->>'warehouse_group'))
             FROM jsonb_array_elements(CASE WHEN kind = 'receipt' THEN payload->'lines' ELSE '[]'::jsonb END) AS line
             WHERE line->'integrity_passed' = 'false'::jsonb OR line->'expiry_passed' = 'false'::jsonb
               OR line->'qty_requested' IS DISTINCT FROM line->'qty_issued'), '[]'::jsonb))
         FROM public.inventory_workflow_records
         WHERE tenant_id = $1 AND {FAILED_SOURCE} ORDER BY record_date DESC, id LIMIT 250"
    ))).bind(tx.tenant_id()).fetch_all(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(rows))
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Feedback,
    Evaluation,
    Estimate,
    Annual,
}

impl Kind {
    fn key(self) -> &'static str {
        match self {
            Self::Feedback => "feedback",
            Self::Evaluation => "evaluation",
            Self::Estimate => "estimate",
            Self::Annual => "annual",
        }
    }
}

#[derive(Serialize)]
struct Record {
    id: Uuid,
    kind: String,
    code: String,
    record_date: NaiveDate,
    supplier_id: Option<Uuid>,
    source_id: Option<Uuid>,
    payload: Value,
    version: i32,
}

impl FromRow<'_, PgRow> for Record {
    fn from_row(row: &PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            kind: row.try_get("kind")?,
            code: row.try_get("code")?,
            record_date: row.try_get("record_date")?,
            supplier_id: row.try_get("supplier_id")?,
            source_id: row.try_get("source_id")?,
            payload: row.try_get("payload")?,
            version: row.try_get("version")?,
        })
    }
}

const RECORD_COLUMNS: &str =
    "id, kind, code, record_date, supplier_id, source_id, payload, version";

#[derive(Deserialize)]
struct RecordFilter {
    #[serde(default)]
    page: u32,
}

async fn records(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(kind): Path<Kind>,
    Query(filter): Query<RecordFilter>,
) -> Result<ApiResponse<Value>, ApiError> {
    let mut tx = begin(&state, &ctx, false).await?;
    let mut rows: Vec<Record> = sqlx::query_as(
        "SELECT id, kind, code, record_date, supplier_id, source_id, version,
           CASE WHEN kind = 'estimate' AND $4 THEN app.procurement_estimate_financial(tenant_id, id, payload)
             ELSE payload END AS payload
         FROM public.inventory_procurement_records
         WHERE tenant_id = $1 AND kind = $2 ORDER BY record_date DESC, id LIMIT 51 OFFSET $3",
    )
    .bind(tx.tenant_id())
    .bind(kind.key())
    .bind(i64::from(filter.page) * 50)
    .bind(can_view_financial(&ctx))
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(db_error)?;
    let has_more = rows.len() > 50;
    rows.truncate(50);
    tx.commit().await?;
    Ok(ApiResponse::ok(
        json!({ "records": rows, "has_more": has_more }),
    ))
}

#[derive(Deserialize)]
struct RecordInput {
    id: Option<Uuid>,
    version: Option<i32>,
    code: String,
    record_date: NaiveDate,
    supplier_id: Option<Uuid>,
    source_id: Option<Uuid>,
    payload: Value,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Feedback {
    item_category: String,
    lot_and_expiry: String,
    criteria: [String; 7],
    remediation_request: String,
    remediation_deadline: Option<NaiveDate>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Criterion {
    passed: bool,
    note: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Recommendation {
    Continue,
    Remind,
    Stop,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Evaluation {
    evaluation_year: i32,
    supplied_categories: String,
    criteria: [Criterion; 7],
    overall_passed: bool,
    recommendation: Recommendation,
    specific_comments: String,
}

#[derive(Deserialize, Serialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum PlanType {
    Monthly,
    Supplemental,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct EstimateLine {
    item_id: Uuid,
    monthly_needed: f64,
    qty: f64,
    unit_price: Option<f64>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Estimate {
    plan_type: PlanType,
    period_month: u32,
    period_year: i32,
    reason: String,
    lines: Vec<EstimateLine>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AppendixLine {
    name: String,
    packaging: String,
    model: String,
    manufacturer: String,
    equipment: String,
    specifications: String,
    qty: f64,
    note: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct AnnualPlan {
    plan_year: i32,
    notes: String,
    appendix_1: Vec<AppendixLine>,
    appendix_2: Vec<AppendixLine>,
    appendix_3: Vec<AppendixLine>,
}

fn parse<T: DeserializeOwned>(input: Value) -> Result<T, ApiError> {
    serde_json::from_value(input)
        .map_err(|_| ApiError::validation("Dữ liệu biểu mẫu chưa đầy đủ hoặc không hợp lệ."))
}

fn year(value: i32) -> Result<(), ApiError> {
    if !(1900..=9999).contains(&value) {
        return Err(ApiError::validation("Năm ngoài khoảng 1900–9999."));
    }
    Ok(())
}

fn normalize_annual(plan: AnnualPlan) -> Result<Value, ApiError> {
    year(plan.plan_year)?;
    validate_text(&plan.notes, 2000, false)?;
    for section in [&plan.appendix_1, &plan.appendix_2, &plan.appendix_3] {
        if section.len() > 150 {
            return Err(ApiError::validation("Mỗi phụ lục tối đa 150 dòng."));
        }
        for line in section {
            validate_text(&line.name, 200, true)?;
            for value in [
                &line.packaging,
                &line.model,
                &line.manufacturer,
                &line.equipment,
                &line.specifications,
                &line.note,
            ] {
                validate_text(value, 500, false)?;
            }
            bounded(line.qty, 9_999_999_999.99)?;
        }
    }
    Ok(json!(plan))
}

struct Price {
    line_id: Uuid,
    item_id: Uuid,
    value: f64,
}

async fn normalize_estimate(
    tx: &mut TenantTx<'_>,
    estimate: Estimate,
    before: Option<&Record>,
    financial: bool,
) -> Result<(Value, Vec<Price>), ApiError> {
    year(estimate.period_year)?;
    if !(1..=12).contains(&estimate.period_month) || !(1..=250).contains(&estimate.lines.len()) {
        return Err(ApiError::validation(
            "Kiểm tra tháng và số dòng dự trù (1–250).",
        ));
    }
    validate_text(
        &estimate.reason,
        500,
        matches!(estimate.plan_type, PlanType::Supplemental),
    )?;
    let ids: Vec<_> = estimate.lines.iter().map(|line| line.item_id).collect();
    let distinct: HashSet<_> = ids.iter().collect();
    if distinct.len() != ids.len() {
        return Err(ApiError::validation(
            "Mỗi mặt hàng chỉ xuất hiện một lần trong đợt dự trù.",
        ));
    }
    let items: Vec<Item> =
        sqlx::query_as(AssertSqlSafe(format!("{ITEM_QUERY} AND i.id = ANY($2)")))
            .bind(tx.tenant_id())
            .bind(&ids)
            .fetch_all(tx.tx_mut().as_mut())
            .await
            .map_err(db_error)?;
    let items: HashMap<_, _> = items.into_iter().map(|item| (item.id, item)).collect();
    let previous: HashMap<Uuid, Uuid> = before
        .and_then(|record| record.payload["lines"].as_array())
        .into_iter()
        .flatten()
        .filter_map(|line| {
            Some((
                Uuid::parse_str(line["id"].as_str()?).ok()?,
                Uuid::parse_str(line["line_id"].as_str()?).ok()?,
            ))
        })
        .collect();
    let mut lines = Vec::new();
    let mut prices = Vec::new();
    for line in estimate.lines {
        let item = items
            .get(&line.item_id)
            .filter(|item| item.warehouse_group.is_some())
            .ok_or_else(|| {
                ApiError::validation("Mặt hàng không tồn tại hoặc chưa phân nhóm mua sắm.")
            })?;
        let line_id = previous
            .get(&line.item_id)
            .copied()
            .unwrap_or_else(Uuid::new_v4);
        let needed = bounded(line.monthly_needed, 9_999_999_999.99)?;
        let qty = round2(bounded(line.qty, 9_999_999_999.99)?);
        let mut snapshot = item_json(item, needed);
        snapshot["line_id"] = json!(line_id);
        snapshot["monthly_needed"] = json!(needed);
        snapshot["qty"] = json!(qty);
        lines.push(snapshot);
        if let Some(price) = line.unit_price {
            if !financial {
                return Err(ApiError::forbidden());
            }
            prices.push(Price {
                line_id,
                item_id: line.item_id,
                value: bounded(price, 999_999_999_999.99)?,
            });
        }
    }
    Ok((
        json!({
            "plan_type": estimate.plan_type, "period_month": estimate.period_month,
            "period_year": estimate.period_year, "reason": estimate.reason, "lines": lines
        }),
        prices,
    ))
}

async fn save_record(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(kind): Path<Kind>,
    headers: HeaderMap,
    Json(input): Json<RecordInput>,
) -> Result<ApiResponse<Record>, ApiError> {
    let mut tx = begin(&state, &ctx, true).await?;
    let tenant = tx.tenant_id();
    let code = input.code.trim();
    validate_text(code, 64, true)?;
    ensure_zero_pii_json(&json!({"code": code, "payload": input.payload}))?;
    year(chrono::Datelike::year(&input.record_date))?;
    if input.supplier_id.is_some() != matches!(kind, Kind::Feedback | Kind::Evaluation)
        || (input.source_id.is_some() && !matches!(kind, Kind::Feedback))
    {
        return Err(ApiError::validation(
            "Kiểm tra liên kết nhà cung cấp và hồ sơ đầu vào.",
        ));
    }
    if let Some(source) = input.source_id {
        let valid: bool = sqlx::query_scalar(AssertSqlSafe(format!(
            "SELECT EXISTS(SELECT 1 FROM public.inventory_workflow_records
              WHERE tenant_id = $1 AND id = $2 AND {FAILED_SOURCE})",
        )))
        .bind(tenant)
        .bind(source)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(db_error)?;
        if !valid {
            return Err(ApiError::validation(
                "Chỉ liên kết hồ sơ đầu vào không đạt của phòng xét nghiệm này.",
            ));
        }
    }
    let before: Option<Record> = if let Some(id) = input.id {
        let row: Record = sqlx::query_as(AssertSqlSafe(format!(
            "SELECT {RECORD_COLUMNS} FROM public.inventory_procurement_records
             WHERE tenant_id = $1 AND id = $2 AND kind = $3 FOR UPDATE",
        )))
        .bind(tenant)
        .bind(id)
        .bind(kind.key())
        .fetch_optional(tx.tx_mut().as_mut())
        .await
        .map_err(db_error)?
        .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ mua sắm."))?;
        if input.version != Some(row.version) {
            return Err(ApiError::conflict("Hồ sơ đã thay đổi. Vui lòng tải lại."));
        }
        Some(row)
    } else {
        None
    };
    let financial = can_view_financial(&ctx);
    let mut prices = Vec::new();
    let payload = match kind {
        Kind::Feedback => {
            let p: Feedback = parse(input.payload)?;
            validate_text(&p.item_category, 200, true)?;
            validate_text(&p.lot_and_expiry, 200, false)?;
            validate_text(&p.remediation_request, 2000, false)?;
            for detail in &p.criteria {
                validate_text(detail, 500, false)?;
            }
            if let Some(deadline) = p.remediation_deadline {
                year(chrono::Datelike::year(&deadline))?;
                if deadline < input.record_date {
                    return Err(ApiError::validation(
                        "Hạn khắc phục phải từ ngày phản hồi trở đi.",
                    ));
                }
            }
            json!(p)
        }
        Kind::Evaluation => {
            let p: Evaluation = parse(input.payload)?;
            year(p.evaluation_year)?;
            validate_text(&p.supplied_categories, 500, true)?;
            validate_text(&p.specific_comments, 2000, false)?;
            for criterion in &p.criteria {
                validate_text(&criterion.note, 500, false)?;
            }
            json!(p)
        }
        Kind::Estimate => {
            let result =
                normalize_estimate(&mut tx, parse(input.payload)?, before.as_ref(), financial)
                    .await?;
            prices = result.1;
            result.0
        }
        Kind::Annual => normalize_annual(parse(input.payload)?)?,
    };
    let mut after: Record = sqlx::query_as(AssertSqlSafe(format!(
        "INSERT INTO public.inventory_procurement_records AS r
           (tenant_id,id,kind,code,record_date,supplier_id,source_id,payload,created_by)
         VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)
         ON CONFLICT (tenant_id,id) DO UPDATE SET code = excluded.code, record_date = excluded.record_date,
           supplier_id = excluded.supplier_id, source_id = excluded.source_id, payload = excluded.payload,
           version = r.version + 1 RETURNING {RECORD_COLUMNS}"
    ))).bind(tenant).bind(input.id.unwrap_or_else(Uuid::new_v4)).bind(kind.key()).bind(code)
        .bind(input.record_date).bind(input.supplier_id).bind(input.source_id).bind(payload).bind(ctx.user_id)
        .fetch_one(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    let mut price_changed_line_ids = HashSet::new();
    if matches!(kind, Kind::Estimate) && financial {
        let existing: Vec<(Uuid, String)> = sqlx::query_as(
            "SELECT line_id, unit_price::text FROM public.inventory_procurement_prices
             WHERE tenant_id = $1 AND plan_id = $2",
        )
        .bind(tenant)
        .bind(after.id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(db_error)?;
        let existing: HashMap<_, _> = existing.into_iter().collect();
        let requested: HashMap<_, _> = prices
            .iter()
            .map(|p| (p.line_id, format!("{:.2}", p.value)))
            .collect();
        price_changed_line_ids.extend(
            existing
                .keys()
                .chain(requested.keys())
                .filter(|id| existing.get(id) != requested.get(id))
                .copied(),
        );
        sqlx::query(
            "DELETE FROM public.inventory_procurement_prices WHERE tenant_id = $1 AND plan_id = $2",
        )
        .bind(tenant)
        .bind(after.id)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(db_error)?;
        for price in prices {
            sqlx::query("INSERT INTO public.inventory_procurement_prices
                (tenant_id,plan_id,line_id,item_id,unit_price) VALUES ($1,$2,$3,$4,$5::text::numeric)")
                .bind(tenant).bind(after.id).bind(price.line_id).bind(price.item_id).bind(format!("{:.2}", price.value))
                .execute(tx.tx_mut().as_mut()).await.map_err(db_error)?;
        }
    }
    // Audit viewers can read shared snapshots. Price fields must never enter them.
    let mut audit_after = json!(after);
    if !price_changed_line_ids.is_empty() {
        let mut ids: Vec<_> = price_changed_line_ids.into_iter().collect();
        ids.sort_unstable();
        audit_after["price_changed_line_ids"] = json!(ids);
    }
    audit(
        &mut tx,
        &headers,
        &kind.key().to_uppercase(),
        before.as_ref().map(|r| json!(r)),
        audit_after,
    )
    .await?;
    if matches!(kind, Kind::Estimate) && financial {
        after.payload = sqlx::query_scalar("SELECT app.procurement_estimate_financial($1, $2, $3)")
            .bind(tenant)
            .bind(after.id)
            .bind(&after.payload)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(db_error)?;
    }
    tx.commit().await?;
    Ok(ApiResponse::ok(after))
}

#[cfg(test)]
mod tests {
    use super::suggestion;

    #[test]
    fn minimum_and_suggested_quantity_follow_sop() {
        assert_eq!(suggestion(1.5, 20.0, 25.0, 12.0), (30.0, 43.0));
        assert_eq!(suggestion(1.5, 20.0, 25.0, 60.0), (30.0, 0.0));
    }
}
