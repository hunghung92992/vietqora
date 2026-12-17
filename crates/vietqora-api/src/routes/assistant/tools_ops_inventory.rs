//! Công cụ đọc cảnh báo Kho hóa chất & Vật tư (`get_inventory_alerts`).
//!
//! Tuyệt đối loại bỏ mọi trường tài chính (`unit_price`, `estimated_value`, `cost_amount`)
//! khi `can_view_financial(ctx) == false`.

use chrono::{NaiveDate, Utc};
use serde_json::{Map, Value, json};
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

use crate::routes::mod014_equipment::can_view_financial;

use super::dto::Citation;
use super::quota::db_unavailable;
use super::tools::ToolExecution;

const MAX_TOOL_ROWS: i64 = 20;

/// Tham số thuần dựng JSON cảnh báo lô kho.
pub struct InventoryLotAlertInput<'a> {
    pub sku_code: &'a str,
    pub item_name: &'a str,
    pub lot_number: &'a str,
    pub unit: &'a str,
    pub expiry_date: NaiveDate,
    pub open_expiry_date: Option<NaiveDate>,
    pub qty_on_hand: f64,
    pub qc_status: &'a str,
    pub unit_price: Option<f64>,
}

/// Helper thuần dựng JSON một lô kho, tuyệt đối bỏ hoàn toàn trường tài chính khi thiếu cờ quyền.
pub fn build_inventory_lot_json(
    input: &InventoryLotAlertInput<'_>,
    include_financial: bool,
) -> Value {
    let effective_expiry = input
        .open_expiry_date
        .map(|d| d.min(input.expiry_date))
        .unwrap_or(input.expiry_date);
    let mut obj = Map::new();
    obj.insert("sku_code".to_owned(), json!(input.sku_code));
    obj.insert("item_name".to_owned(), json!(input.item_name));
    obj.insert("lot_number".to_owned(), json!(input.lot_number));
    obj.insert("unit".to_owned(), json!(input.unit));
    obj.insert(
        "expiry_date".to_owned(),
        json!(input.expiry_date.to_string()),
    );
    if let Some(open_exp) = input.open_expiry_date {
        obj.insert("open_expiry_date".to_owned(), json!(open_exp.to_string()));
    }
    obj.insert(
        "effective_expiry_date".to_owned(),
        json!(effective_expiry.to_string()),
    );
    obj.insert("qty_on_hand".to_owned(), json!(input.qty_on_hand));
    obj.insert("qc_status".to_owned(), json!(input.qc_status));

    if include_financial && let Some(price) = input.unit_price {
        obj.insert("unit_price".to_owned(), json!(price));
        obj.insert(
            "estimated_value".to_owned(),
            json!((input.qty_on_hand * price).round()),
        );
    }
    Value::Object(obj)
}

/// Tool 3: Cảnh báo kho hóa chất/vật tư (hết/cận HSD, tồn dưới tối thiểu, chờ nghiệm thu).
pub async fn execute_get_inventory_alerts(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    days_ahead: Option<i64>,
) -> Result<ToolExecution, ApiError> {
    let tenant_id = tx.tenant_id();
    let days = days_ahead.unwrap_or(30).clamp(1, 365) as i32;
    let include_financial = can_view_financial(ctx);

    let lot_rows = sqlx::query(
        r#"
        SELECT i.sku_code, l.item_name, l.lot_number, i.unit,
               l.expiry_date, l.open_expiry_date,
               l.qty_on_hand::double precision AS qty_on_hand,
               l.qc_status,
               CASE WHEN $3::bool THEN l.unit_price::double precision ELSE NULL END AS unit_price
        FROM public.inventory_lots l
        JOIN public.inventory_items i ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        WHERE l.tenant_id = $1
          AND l.qty_on_hand > 0
          AND (
            LEAST(l.expiry_date, COALESCE(l.open_expiry_date, l.expiry_date))
              <= ((now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date + $2::int)
            OR l.qc_status IN ('PENDING_ACCEPTANCE', 'QUARANTINED')
          )
        ORDER BY LEAST(l.expiry_date, COALESCE(l.open_expiry_date, l.expiry_date)) ASC
        LIMIT $4
        "#,
    )
    .bind(tenant_id)
    .bind(days)
    .bind(include_financial)
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_inventory_lot_alerts", e))?;

    let mut lot_alerts = Vec::with_capacity(lot_rows.len());
    for row in lot_rows {
        let sku: String = row.try_get("sku_code").map_err(|_| ApiError::internal())?;
        let name: String = row.try_get("item_name").map_err(|_| ApiError::internal())?;
        let lot_no: String = row
            .try_get("lot_number")
            .map_err(|_| ApiError::internal())?;
        let unit: String = row.try_get("unit").map_err(|_| ApiError::internal())?;
        let exp: NaiveDate = row
            .try_get("expiry_date")
            .map_err(|_| ApiError::internal())?;
        let open_exp: Option<NaiveDate> = row
            .try_get("open_expiry_date")
            .map_err(|_| ApiError::internal())?;
        let qty: f64 = row
            .try_get("qty_on_hand")
            .map_err(|_| ApiError::internal())?;
        let qc_status: String = row.try_get("qc_status").map_err(|_| ApiError::internal())?;
        let unit_price: Option<f64> = if include_financial {
            row.try_get("unit_price")
                .map_err(|_| ApiError::internal())?
        } else {
            None
        };
        lot_alerts.push(build_inventory_lot_json(
            &InventoryLotAlertInput {
                sku_code: &sku,
                item_name: &name,
                lot_number: &lot_no,
                unit: &unit,
                expiry_date: exp,
                open_expiry_date: open_exp,
                qty_on_hand: qty,
                qc_status: &qc_status,
                unit_price,
            },
            include_financial,
        ));
    }

    let low_rows = sqlx::query(
        r#"
        SELECT i.sku_code, i.name, i.unit,
               i.min_stock_qty::double precision AS min_stock_qty,
               COALESCE(SUM(l.qty_on_hand), 0)::double precision AS available_qty
        FROM public.inventory_items i
        LEFT JOIN public.inventory_lots l
          ON l.tenant_id = i.tenant_id
         AND l.item_id = i.id
         AND l.qc_status = 'ACCEPTED'
         AND l.qty_on_hand > 0
         AND LEAST(l.expiry_date, COALESCE(l.open_expiry_date, l.expiry_date))
             >= (now() AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
        WHERE i.tenant_id = $1 AND i.is_active = true AND i.min_stock_qty > 0
        GROUP BY i.id, i.sku_code, i.name, i.unit, i.min_stock_qty
        HAVING COALESCE(SUM(l.qty_on_hand), 0) < i.min_stock_qty
        ORDER BY (i.min_stock_qty - COALESCE(SUM(l.qty_on_hand), 0)) DESC
        LIMIT $2
        "#,
    )
    .bind(tenant_id)
    .bind(MAX_TOOL_ROWS)
    .fetch_all(&mut **tx.tx_mut())
    .await
    .map_err(|e| db_unavailable("get_inventory_low_stock", e))?;

    let mut low_stock = Vec::with_capacity(low_rows.len());
    for row in low_rows {
        low_stock.push(json!({
            "sku_code": row.try_get::<String, _>("sku_code").map_err(|_| ApiError::internal())?,
            "name": row.try_get::<String, _>("name").map_err(|_| ApiError::internal())?,
            "unit": row.try_get::<String, _>("unit").map_err(|_| ApiError::internal())?,
            "min_stock_qty": row.try_get::<f64, _>("min_stock_qty").map_err(|_| ApiError::internal())?,
            "available_qty": row.try_get::<f64, _>("available_qty").map_err(|_| ApiError::internal())?,
        }));
    }

    Ok(ToolExecution {
        tool_name: "get_inventory_alerts",
        summary_json: json!({
            "days_ahead": days,
            "lot_alerts_count": lot_alerts.len(),
            "lot_alerts": lot_alerts,
            "low_stock_count": low_stock.len(),
            "low_stock_items": low_stock,
        }),
        citation: Citation {
            source_type: "LIVE_DB".to_owned(),
            label: "Cảnh báo Kho Hóa chất & Vật tư (FEFO)".to_owned(),
            reference: Some(format!("Cửa sổ {days} ngày")),
            queried_at: Some(Utc::now().to_rfc3339()),
        },
    })
}
