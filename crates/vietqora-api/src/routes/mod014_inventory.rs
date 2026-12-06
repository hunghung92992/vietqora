//! Phân hệ `MOD-014` — Cụm Kho Vật tư & Hóa chất FEFO 2429-BYT
//! (`inventory_items`, `inventory_lots`, `inv_stock_transactions`, liên thông `qc_lots`).
//!
//! Quy tắc bảo mật & toàn vẹn (`WEB_SPEC.md v3.0-RS §1.4 & §3.2`, `M03`, `M13`):
//! - 100% truy vấn CSDL đi qua [`vietqora_db::TenantTx`] (`SET LOCAL ROLE vietqora_api` + RLS)
//!   kèm điều kiện `tenant_id = $x` tường minh và kiểm `tenants.enabled_modules` (`MOD-014`).
//! - Zero-PII tuyệt đối trên mọi đầu vào văn bản (`422 PII_REJECTED`).
//! - Nghiệm thu lô đầu vào chuẩn 2429-BYT (`PENDING_ACCEPTANCE` -> `ACCEPTED` / `QUARANTINED`).
//! - Chặn `LAB_STAFF` sửa siêu dữ liệu / HSD / `open_vial_days` / `validation_dossier_id` của lô;
//!   khóa cứng sửa HSD sau khi đã `ACCEPTED` hoặc mở nắp trừ khi có cờ `REOPEN_LOCKED_PERIOD`.
//! - Sổ giao dịch `inv_stock_transactions` bất biến 3 lớp (`INSERT`-only), phối hợp khóa hàng
//!   `inventory_lots FOR UPDATE` + trigger FEFO tầng DB theo ngày chuẩn Việt Nam (`Asia/Ho_Chi_Minh`).
//! - Khóa Tài chính 2 lớp (`VIEW_INVENTORY_FINANCIAL`) và Khóa `VIEWER` 2 lớp.

use std::collections::HashMap;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, patch, post};
use axum::{Extension, Json, Router};
use chrono::{DateTime, Days, Duration, NaiveDate, Utc};
use serde::{Deserialize, Serialize};
use sqlx::{FromRow, Row, postgres::PgRow};
use uuid::Uuid;

use vietqora_db::{TenantTx, append_audit_log};
use vietqora_domain::{
    ApiError, ApiResponse, AuditRecordInput, PermissionFlag, RoleCode, TenantContext,
};

use crate::auth::require_write;
use crate::routes::auth::extract_client_ip;
use crate::routes::mod014_equipment::{
    can_view_financial, deserialize_double_option, ensure_lab_read_access, ensure_mod014_enabled,
    ensure_zero_pii_text, escape_like, vietnam_today,
};
use crate::state::AppState;

#[path = "mod014_inventory_procurement.rs"]
mod procurement;
#[path = "mod014_inventory_workflow.rs"]
mod workflow;

const ALLOWED_ITEM_CATEGORIES: [&str; 6] = [
    "REAGENT",
    "CALIBRATOR",
    "IQC_MATERIAL",
    "CONSUMABLE",
    "CHEMICAL",
    "OTHER",
];

const ALLOWED_WARN_MODES: [&str; 2] = ["FIXED_DAYS", "LIFESPAN_PCT"];
const ALLOWED_QC_STATUSES: [&str; 3] = ["PENDING_ACCEPTANCE", "ACCEPTED", "QUARANTINED"];
const ALLOWED_QC_LEVELS: [&str; 3] = ["L1", "L2", "L3"];

const MAX_QTY_NUMERIC_12_2: f64 = 9_999_999_999.99;
const MAX_PRICE_NUMERIC_14_2: f64 = 999_999_999_999.99;
const DEFAULT_EXPIRY_WARN_DAYS: i64 = 30;
const DEFAULT_OPEN_VIAL_WARN_DAYS: i64 = 3;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/inventory/summary", get(get_inventory_summary))
        .route(
            "/api/v1/inventory/items",
            get(list_inventory_items).post(create_inventory_item),
        )
        .route("/api/v1/inventory/items/{id}", patch(update_inventory_item))
        .route(
            "/api/v1/inventory/lots",
            get(list_inventory_lots).post(create_inventory_lot),
        )
        .route("/api/v1/inventory/lots/{id}", patch(update_inventory_lot))
        .route(
            "/api/v1/inventory/lots/{id}/push-to-qc-lot",
            post(push_lot_to_qc_lot),
        )
        .route(
            "/api/v1/inventory/transactions",
            get(list_stock_transactions).post(create_stock_transaction),
        )
        .merge(workflow::router())
        .merge(procurement::router())
}

/// Kiểm tra quyền duyệt nghiệm thu lô / cách ly / sửa thông tin lô / điều chỉnh kiểm kê / đẩy LOT QC.
fn can_approve_lot(ctx: &TenantContext) -> bool {
    !ctx.is_viewer()
        && (matches!(
            ctx.role,
            RoleCode::SuperAdmin | RoleCode::LabAdmin | RoleCode::TruongKhoa | RoleCode::Qa
        ) || ctx.has_flag(PermissionFlag::ApproveValidationDossier))
}

fn round2(val: f64) -> f64 {
    (val * 100.0).round() / 100.0
}

fn compute_expiry_info(
    mfg_date: Option<NaiveDate>,
    expiry_date: NaiveDate,
    open_vial_days: Option<i32>,
    open_expiry_date: Option<NaiveDate>,
    warn_mode: &str,
    warn_value: i32,
    today: NaiveDate,
) -> (NaiveDate, i64, &'static str) {
    let effective = match open_expiry_date {
        Some(od) if od < expiry_date => od,
        _ => expiry_date,
    };
    let days_left = (effective - today).num_days();

    if effective < today {
        return (effective, days_left, "EXPIRED");
    }

    let warn_val = i64::from(warn_value.max(0));
    let is_expiring_soon = if warn_mode == "LIFESPAN_PCT" {
        let closed_soon = match mfg_date {
            Some(mfg) if expiry_date > mfg => {
                let total_days = (expiry_date - mfg).num_days();
                let rem_days = (expiry_date - today).num_days();
                rem_days * 100 <= total_days * warn_val
            }
            // Không nhầm % tuổi thọ thành số ngày khi thiếu MFG: dùng mốc mặc định 30 ngày
            _ => (expiry_date - today).num_days() <= DEFAULT_EXPIRY_WARN_DAYS,
        };
        let open_soon = open_expiry_date
            .map(|od| {
                let rem_open = (od - today).num_days();
                match open_vial_days {
                    Some(ov) if ov > 0 => rem_open * 100 <= i64::from(ov) * warn_val,
                    _ => rem_open <= DEFAULT_OPEN_VIAL_WARN_DAYS,
                }
            })
            .unwrap_or(false);
        closed_soon || open_soon
    } else {
        days_left <= warn_val
    };

    if is_expiring_soon {
        (effective, days_left, "EXPIRING_SOON")
    } else {
        (effective, days_left, "OK")
    }
}

// =============================================================================
// DTOs — Summary, Items, Lots, Transactions, Push-to-QC
// =============================================================================

#[derive(Debug, Serialize)]
pub struct InventorySummaryDto {
    pub total_items: usize,
    pub active_items: usize,
    pub low_stock_items: usize,
    pub total_active_lots: usize,
    pub pending_acceptance_lots: usize,
    pub quarantined_lots: usize,
    pub expiring_soon_lots: usize,
    pub expired_lots: usize,
    pub financial_visible: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub total_stock_value: Option<f64>,
}

#[derive(Debug, Deserialize)]
pub struct ListInventoryItemsQuery {
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub is_iqc_material: Option<bool>,
    #[serde(default)]
    pub is_active: Option<bool>,
    #[serde(default)]
    pub low_stock_only: Option<bool>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Clone, Default, Serialize)]
pub struct WarehouseItemMetadata {
    warehouse_group: Option<String>,
    barcode: Option<String>,
    country_of_origin: Option<String>,
    manufacturer: Option<String>,
    equipment_id: Option<Uuid>,
}

impl<'r> FromRow<'r, PgRow> for WarehouseItemMetadata {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            warehouse_group: row.try_get("warehouse_group")?,
            barcode: row.try_get("barcode")?,
            country_of_origin: row.try_get("country_of_origin")?,
            manufacturer: row.try_get("manufacturer")?,
            equipment_id: row.try_get("equipment_id")?,
        })
    }
}

#[derive(Debug, Default, Deserialize)]
pub struct WarehouseItemMetadataPatch {
    #[serde(default, deserialize_with = "deserialize_double_option")]
    warehouse_group: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    barcode: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    country_of_origin: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    manufacturer: Option<Option<String>>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    equipment_id: Option<Option<Uuid>>,
}

impl WarehouseItemMetadataPatch {
    fn apply(self, existing: WarehouseItemMetadata) -> Result<WarehouseItemMetadata, ApiError> {
        let warehouse_group = self.warehouse_group.unwrap_or(existing.warehouse_group);
        if warehouse_group
            .as_deref()
            .is_some_and(|group| !matches!(group, "HOA_CHAT_XN" | "SINH_PHAM" | "VTTH"))
        {
            return Err(ApiError::validation("Nhóm hàng hóa không hợp lệ."));
        }
        Ok(WarehouseItemMetadata {
            warehouse_group,
            barcode: normalize_optional_text(
                self.barcode.unwrap_or(existing.barcode),
                64,
                "Mã vạch",
            )?,
            country_of_origin: normalize_optional_text(
                self.country_of_origin.unwrap_or(existing.country_of_origin),
                100,
                "Nước sản xuất",
            )?,
            manufacturer: normalize_optional_text(
                self.manufacturer.unwrap_or(existing.manufacturer),
                200,
                "Hãng sản xuất",
            )?,
            equipment_id: self.equipment_id.unwrap_or(existing.equipment_id),
        })
    }
}

#[derive(Debug, Serialize)]
pub struct InventoryItemDto {
    #[serde(flatten)]
    pub warehouse: WarehouseItemMetadata,
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub sku_code: String,
    pub name: String,
    pub category: String,
    pub unit: String,
    pub min_stock_qty: f64,
    pub expiry_warn_mode: String,
    pub expiry_warn_value: i32,
    pub default_open_vial_days: Option<i32>,
    pub is_iqc_material: bool,
    pub is_active: bool,
    pub total_qty_on_hand: f64,
    pub usable_qty_on_hand: f64,
    pub active_lots_count: i64,
    pub pending_lots_count: i64,
    pub is_low_stock: bool,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateInventoryItemRequest {
    #[serde(flatten)]
    pub warehouse: WarehouseItemMetadataPatch,
    pub sku_code: String,
    pub name: String,
    #[serde(default = "default_category")]
    pub category: String,
    pub unit: String,
    #[serde(default)]
    pub min_stock_qty: f64,
    #[serde(default = "default_warn_mode")]
    pub expiry_warn_mode: String,
    #[serde(default = "default_warn_value")]
    pub expiry_warn_value: i32,
    #[serde(default)]
    pub default_open_vial_days: Option<i32>,
    #[serde(default)]
    pub is_iqc_material: bool,
    #[serde(default = "default_true")]
    pub is_active: bool,
}

fn default_category() -> String {
    "REAGENT".to_string()
}

fn default_warn_mode() -> String {
    "FIXED_DAYS".to_string()
}

fn default_warn_value() -> i32 {
    30
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Deserialize)]
pub struct UpdateInventoryItemRequest {
    #[serde(flatten)]
    pub warehouse: WarehouseItemMetadataPatch,
    #[serde(default)]
    pub sku_code: Option<String>,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub category: Option<String>,
    #[serde(default)]
    pub unit: Option<String>,
    #[serde(default)]
    pub min_stock_qty: Option<f64>,
    #[serde(default)]
    pub expiry_warn_mode: Option<String>,
    #[serde(default)]
    pub expiry_warn_value: Option<i32>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub default_open_vial_days: Option<Option<i32>>,
    #[serde(default)]
    pub is_iqc_material: Option<bool>,
    #[serde(default)]
    pub is_active: Option<bool>,
}

#[derive(Debug, Deserialize)]
pub struct ListInventoryLotsQuery {
    #[serde(default)]
    pub item_id: Option<Uuid>,
    #[serde(default)]
    pub qc_status: Option<String>,
    #[serde(default)]
    pub fefo_only: Option<bool>,
    #[serde(default)]
    pub expiry_state: Option<String>,
    #[serde(default)]
    pub include_empty: Option<bool>,
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Debug, Serialize, Clone)]
pub struct LotEvidenceFileDto {
    pub id: Uuid,
    pub file_name: String,
    pub mime_type: String,
    pub file_size_bytes: i64,
    pub sha256: String,
    pub uploaded_at: DateTime<Utc>,
}

#[derive(Debug, Serialize, Clone)]
pub struct PushedQcLotSummary {
    pub id: Uuid,
    pub lot_number: String,
    pub level: String,
    pub department: String,
    pub is_active: bool,
}

#[derive(Debug, Serialize)]
pub struct InventoryLotDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub item_id: Uuid,
    pub sku_code: String,
    pub item_name: String,
    pub item_category: String,
    pub item_unit: String,
    pub is_iqc_material: bool,
    pub lot_number: String,
    pub mfg_date: Option<NaiveDate>,
    pub expiry_date: NaiveDate,
    pub open_date: Option<NaiveDate>,
    pub open_vial_days: Option<i32>,
    pub open_expiry_date: Option<NaiveDate>,
    pub effective_expiry_date: NaiveDate,
    pub days_until_expiry: i64,
    pub expiry_status: &'static str,
    pub qty_on_hand: f64,
    pub qc_status: String,
    pub can_export: bool,
    pub fefo_rank: Option<usize>,
    pub validation_dossier_id: Option<Uuid>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_price: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub line_total_value: Option<f64>,
    pub pushed_qc_lots: Vec<PushedQcLotSummary>,
    pub evidence_files: Vec<LotEvidenceFileDto>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

#[derive(Debug, Deserialize)]
pub struct CreateInventoryLotRequest {
    pub item_id: Uuid,
    pub lot_number: String,
    #[serde(default)]
    pub mfg_date: Option<NaiveDate>,
    pub expiry_date: NaiveDate,
    #[serde(default)]
    pub open_vial_days: Option<i32>,
    #[serde(default)]
    pub initial_qty: f64,
    #[serde(default)]
    pub unit_price: Option<f64>,
    #[serde(default)]
    pub qc_status: Option<String>,
    #[serde(default)]
    pub ref_code: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct UpdateInventoryLotRequest {
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub mfg_date: Option<Option<NaiveDate>>,
    #[serde(default)]
    pub expiry_date: Option<NaiveDate>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub open_vial_days: Option<Option<i32>>,
    #[serde(default)]
    pub unit_price: Option<f64>,
    #[serde(default)]
    pub qc_status: Option<String>,
    #[serde(default, deserialize_with = "deserialize_double_option")]
    pub validation_dossier_id: Option<Option<Uuid>>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Deserialize)]
pub struct PushToQcLotRequest {
    #[serde(default = "default_qc_level")]
    pub level: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default = "default_qc_department")]
    pub department: String,
    #[serde(default)]
    pub manufacturer: Option<String>,
}

fn default_qc_level() -> String {
    "L1".to_string()
}

fn default_qc_department() -> String {
    "BIOCHEMISTRY".to_string()
}

#[derive(Debug, Serialize)]
pub struct PushToQcLotResponse {
    pub qc_lot_id: Uuid,
    pub inventory_lot_id: Uuid,
    pub lot_number: String,
    pub name: String,
    pub level: String,
    pub department: String,
    pub closed_expiry_date: NaiveDate,
    pub open_date: Option<NaiveDate>,
    pub open_expiry_date: Option<NaiveDate>,
}

#[derive(Debug, Deserialize)]
pub struct ListStockTransactionsQuery {
    #[serde(default)]
    pub lot_id: Option<Uuid>,
    #[serde(default)]
    pub item_id: Option<Uuid>,
    #[serde(default)]
    pub tx_type: Option<String>,
    #[serde(default)]
    pub from: Option<NaiveDate>,
    #[serde(default)]
    pub to: Option<NaiveDate>,
    #[serde(default)]
    pub sort: Option<String>,
    #[serde(default = "default_page")]
    pub page: i64,
    #[serde(default = "default_per_page")]
    pub per_page: i64,
}

fn default_page() -> i64 {
    1
}

fn default_per_page() -> i64 {
    50
}

#[derive(Debug, Serialize)]
pub struct StockTransactionDto {
    pub id: Uuid,
    pub tenant_id: Uuid,
    pub lot_id: Uuid,
    pub lot_number: String,
    pub item_id: Uuid,
    pub sku_code: String,
    pub item_name: String,
    pub item_unit: String,
    pub tx_type: String,
    pub qty_delta: f64,
    pub balance_after: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub unit_price_snapshot: Option<f64>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tx_total_value: Option<f64>,
    pub ref_code: Option<String>,
    pub document_number: Option<String>,
    pub actor_id: Uuid,
    pub actor_name: String,
    pub actor_employee_code: Option<String>,
    pub reason: Option<String>,
    pub created_at: DateTime<Utc>,
}

#[derive(Debug, Serialize)]
pub struct StockTransactionsListResponse {
    pub items: Vec<StockTransactionDto>,
    pub total: i64,
    pub page: i64,
    pub per_page: i64,
}

#[derive(Debug, Deserialize)]
pub struct CreateStockTransactionRequest {
    pub lot_id: Uuid,
    pub tx_type: String,
    pub qty_delta: f64,
    #[serde(default)]
    pub unit_price_snapshot: Option<f64>,
    #[serde(default)]
    pub open_vial_days_override: Option<i32>,
    #[serde(default)]
    #[serde(alias = "document_number")]
    pub ref_code: Option<String>,
    pub recipient_name: Option<String>,
    #[serde(default)]
    pub reason: Option<String>,
}

#[derive(Debug, Serialize)]
pub struct CreateStockTransactionResponse {
    pub transaction: StockTransactionDto,
    pub lot_qty_on_hand: f64,
    pub lot_open_date: Option<NaiveDate>,
    pub lot_open_expiry_date: Option<NaiveDate>,
}

// =============================================================================
// Internal SQL rows (manual FromRow)
// =============================================================================

struct ItemRow {
    warehouse: WarehouseItemMetadata,
    id: Uuid,
    tenant_id: Uuid,
    sku_code: String,
    name: String,
    category: String,
    unit: String,
    min_stock_qty: f64,
    expiry_warn_mode: String,
    expiry_warn_value: i32,
    default_open_vial_days: Option<i32>,
    is_iqc_material: bool,
    is_active: bool,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
}

impl<'r> FromRow<'r, PgRow> for ItemRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            warehouse: WarehouseItemMetadata::from_row(row)?,
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            sku_code: row.try_get("sku_code")?,
            name: row.try_get("name")?,
            category: row.try_get("category")?,
            unit: row.try_get("unit")?,
            min_stock_qty: row.try_get("min_stock_qty")?,
            expiry_warn_mode: row.try_get("expiry_warn_mode")?,
            expiry_warn_value: row.try_get("expiry_warn_value")?,
            default_open_vial_days: row.try_get("default_open_vial_days")?,
            is_iqc_material: row.try_get("is_iqc_material")?,
            is_active: row.try_get("is_active")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
        })
    }
}

struct LotJoinedRow {
    id: Uuid,
    tenant_id: Uuid,
    item_id: Uuid,
    sku_code: String,
    item_name: String,
    item_category: String,
    item_unit: String,
    is_iqc_material: bool,
    expiry_warn_mode: String,
    expiry_warn_value: i32,
    lot_number: String,
    mfg_date: Option<NaiveDate>,
    expiry_date: NaiveDate,
    open_date: Option<NaiveDate>,
    open_vial_days: Option<i32>,
    open_expiry_date: Option<NaiveDate>,
    qty_on_hand: f64,
    unit_price: Option<f64>,
    qc_status: String,
    validation_dossier_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    updated_at: DateTime<Utc>,
    fefo_rank: Option<i64>,
}

impl<'r> FromRow<'r, PgRow> for LotJoinedRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            item_id: row.try_get("item_id")?,
            sku_code: row.try_get("sku_code")?,
            item_name: row.try_get("item_name")?,
            item_category: row.try_get("item_category")?,
            item_unit: row.try_get("item_unit")?,
            is_iqc_material: row.try_get("is_iqc_material")?,
            expiry_warn_mode: row.try_get("expiry_warn_mode")?,
            expiry_warn_value: row.try_get("expiry_warn_value")?,
            lot_number: row.try_get("lot_number")?,
            mfg_date: row.try_get("mfg_date")?,
            expiry_date: row.try_get("expiry_date")?,
            open_date: row.try_get("open_date")?,
            open_vial_days: row.try_get("open_vial_days")?,
            open_expiry_date: row.try_get("open_expiry_date")?,
            qty_on_hand: row.try_get("qty_on_hand")?,
            unit_price: row.try_get("unit_price")?,
            qc_status: row.try_get("qc_status")?,
            validation_dossier_id: row.try_get("validation_dossier_id")?,
            created_at: row.try_get("created_at")?,
            updated_at: row.try_get("updated_at")?,
            fefo_rank: row.try_get("fefo_rank").ok().flatten(),
        })
    }
}

struct TxJoinedRow {
    id: Uuid,
    tenant_id: Uuid,
    lot_id: Uuid,
    lot_number: String,
    item_id: Uuid,
    sku_code: String,
    item_name: String,
    item_unit: String,
    tx_type: String,
    qty_delta: f64,
    balance_after: f64,
    unit_price_snapshot: Option<f64>,
    ref_code: Option<String>,
    actor_id: Uuid,
    actor_name: String,
    actor_employee_code: Option<String>,
    reason: Option<String>,
    created_at: DateTime<Utc>,
}

impl<'r> FromRow<'r, PgRow> for TxJoinedRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            tenant_id: row.try_get("tenant_id")?,
            lot_id: row.try_get("lot_id")?,
            lot_number: row.try_get("lot_number")?,
            item_id: row.try_get("item_id")?,
            sku_code: row.try_get("sku_code")?,
            item_name: row.try_get("item_name")?,
            item_unit: row.try_get("item_unit")?,
            tx_type: row.try_get("tx_type")?,
            qty_delta: row.try_get("qty_delta")?,
            balance_after: row.try_get("balance_after")?,
            unit_price_snapshot: row.try_get("unit_price_snapshot")?,
            ref_code: row.try_get("ref_code")?,
            actor_id: row.try_get("actor_id")?,
            actor_name: row.try_get("actor_name")?,
            actor_employee_code: row.try_get("actor_employee_code")?,
            reason: row.try_get("reason")?,
            created_at: row.try_get("created_at")?,
        })
    }
}

struct LotEvidenceRow {
    owner_id: Uuid,
    id: Uuid,
    file_name: String,
    mime_type: String,
    file_size_bytes: i64,
    sha256: String,
    uploaded_at: DateTime<Utc>,
}

impl<'r> FromRow<'r, PgRow> for LotEvidenceRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            owner_id: row.try_get("owner_id")?,
            id: row.try_get("id")?,
            file_name: row.try_get("file_name")?,
            mime_type: row.try_get("mime_type")?,
            file_size_bytes: row.try_get("file_size_bytes")?,
            sha256: row.try_get("sha256")?,
            uploaded_at: row.try_get("uploaded_at")?,
        })
    }
}

struct PushedQcLotRow {
    inventory_lot_id: Uuid,
    id: Uuid,
    lot_number: String,
    level: String,
    department: String,
    is_active: bool,
}

impl<'r> FromRow<'r, PgRow> for PushedQcLotRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            inventory_lot_id: row.try_get("inventory_lot_id")?,
            id: row.try_get("id")?,
            lot_number: row.try_get("lot_number")?,
            level: row.try_get("level")?,
            department: row.try_get("department")?,
            is_active: row.try_get("is_active")?,
        })
    }
}

struct LotStockAggRow {
    item_id: Uuid,
    total_qty: f64,
    usable_qty: f64,
    active_lots: i64,
    pending_lots: i64,
}

impl<'r> FromRow<'r, PgRow> for LotStockAggRow {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            item_id: row.try_get("item_id")?,
            total_qty: row.try_get("total_qty")?,
            usable_qty: row.try_get("usable_qty")?,
            active_lots: row.try_get("active_lots")?,
            pending_lots: row.try_get("pending_lots")?,
        })
    }
}

struct LockedLotInfo {
    id: Uuid,
    lot_number: String,
    item_id: Uuid,
    sku_code: String,
    item_name: String,
    item_unit: String,
    item_is_active: bool,
    default_open_vial_days: Option<i32>,
    expiry_date: NaiveDate,
    open_date: Option<NaiveDate>,
    open_vial_days: Option<i32>,
    open_expiry_date: Option<NaiveDate>,
    qty_on_hand: f64,
    qc_status: String,
}

impl<'r> FromRow<'r, PgRow> for LockedLotInfo {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            lot_number: row.try_get("lot_number")?,
            item_id: row.try_get("item_id")?,
            sku_code: row.try_get("sku_code")?,
            item_name: row.try_get("item_name")?,
            item_unit: row.try_get("item_unit")?,
            item_is_active: row.try_get("item_is_active")?,
            default_open_vial_days: row.try_get("default_open_vial_days")?,
            expiry_date: row.try_get("expiry_date")?,
            open_date: row.try_get("open_date")?,
            open_vial_days: row.try_get("open_vial_days")?,
            open_expiry_date: row.try_get("open_expiry_date")?,
            qty_on_hand: row.try_get("qty_on_hand")?,
            qc_status: row.try_get("qc_status")?,
        })
    }
}

// =============================================================================
// 1. GET /api/v1/inventory/summary
// =============================================================================

async fn get_inventory_summary(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
) -> Result<ApiResponse<InventorySummaryDto>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let show_financial = can_view_financial(&ctx);
    let today = vietnam_today();

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let items: Vec<(Uuid, f64, bool)> = sqlx::query_as(
        r#"
        SELECT id, min_stock_qty::double precision, is_active
        FROM public.inventory_items
        WHERE tenant_id = $1
        "#,
    )
    .bind(tenant_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi tải items cho summary");
        ApiError::database_unavailable()
    })?;

    // Chỉ nạp các lô còn tồn kho hoặc đang chờ nghiệm thu (bỏ qua lịch sử lô đã xuất hết)
    let lots: Vec<LotJoinedRow> = sqlx::query_as(
        r#"
        SELECT l.id, l.tenant_id, l.item_id,
               i.sku_code, i.name AS item_name, i.category AS item_category,
               i.unit AS item_unit, i.is_iqc_material,
               i.expiry_warn_mode, i.expiry_warn_value,
               l.lot_number, l.mfg_date, l.expiry_date, l.open_date,
               l.open_vial_days, l.open_expiry_date,
               l.qty_on_hand::double precision AS qty_on_hand,
               l.unit_price::double precision AS unit_price,
               l.qc_status, l.validation_dossier_id,
               l.created_at, l.updated_at,
               NULL::bigint AS fefo_rank
        FROM public.inventory_lots l
        INNER JOIN public.inventory_items i
          ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        WHERE l.tenant_id = $1
          AND (l.qty_on_hand > 0 OR l.qc_status = 'PENDING_ACCEPTANCE')
        "#,
    )
    .bind(tenant_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi tải lots cho summary");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let mut usable_by_item: HashMap<Uuid, f64> = HashMap::new();
    let mut total_active_lots = 0usize;
    let mut pending_acceptance_lots = 0usize;
    let mut quarantined_lots = 0usize;
    let mut expiring_soon_lots = 0usize;
    let mut expired_lots = 0usize;
    let mut total_value = 0.0_f64;

    for lot in &lots {
        let (_, _, exp_status) = compute_expiry_info(
            lot.mfg_date,
            lot.expiry_date,
            lot.open_vial_days,
            lot.open_expiry_date,
            &lot.expiry_warn_mode,
            lot.expiry_warn_value,
            today,
        );

        if lot.qc_status == "PENDING_ACCEPTANCE" {
            pending_acceptance_lots += 1;
        } else if lot.qc_status == "QUARANTINED" && lot.qty_on_hand > 0.0 {
            quarantined_lots += 1;
        }

        if lot.qty_on_hand > 0.0 {
            total_active_lots += 1;
            if exp_status == "EXPIRED" {
                expired_lots += 1;
            } else if exp_status == "EXPIRING_SOON" {
                expiring_soon_lots += 1;
            }

            if lot.qc_status == "ACCEPTED" && exp_status != "EXPIRED" {
                *usable_by_item.entry(lot.item_id).or_insert(0.0) += lot.qty_on_hand;
            }

            if show_financial && let Some(price) = lot.unit_price {
                total_value += lot.qty_on_hand * price;
            }
        }
    }

    let total_items = items.len();
    let active_items = items.iter().filter(|(_, _, active)| *active).count();
    let low_stock_items = items
        .iter()
        .filter(|(id, min_qty, active)| {
            *active && *min_qty > 0.0 && usable_by_item.get(id).copied().unwrap_or(0.0) < *min_qty
        })
        .count();

    Ok(ApiResponse::ok(InventorySummaryDto {
        total_items,
        active_items,
        low_stock_items,
        total_active_lots,
        pending_acceptance_lots,
        quarantined_lots,
        expiring_soon_lots,
        expired_lots,
        financial_visible: show_financial,
        total_stock_value: if show_financial {
            Some(round2(total_value))
        } else {
            None
        },
    }))
}

// =============================================================================
// 2. GET / POST / PATCH /api/v1/inventory/items
// =============================================================================

async fn list_inventory_items(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListInventoryItemsQuery>,
) -> Result<ApiResponse<Vec<InventoryItemDto>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let today = vietnam_today();

    let category_filter = query
        .category
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_category)
        .transpose()?;

    let search_pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like(s)));

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let items: Vec<ItemRow> = sqlx::query_as(
        r#"
        SELECT id, tenant_id, sku_code, name, category, unit, warehouse_group, barcode, country_of_origin, manufacturer, equipment_id,
               min_stock_qty::double precision AS min_stock_qty,
               expiry_warn_mode, expiry_warn_value, default_open_vial_days,
               is_iqc_material, is_active, created_at, updated_at
        FROM public.inventory_items
        WHERE tenant_id = $1
          AND ($2::text IS NULL OR category = $2)
          AND ($3::bool IS NULL OR is_iqc_material = $3)
          AND ($4::bool IS NULL OR is_active = $4)
          AND ($5::text IS NULL OR sku_code ILIKE $5 ESCAPE '\' OR name ILIKE $5 ESCAPE '\')
        ORDER BY is_active DESC, sku_code ASC
        LIMIT 500
        "#,
    )
    .bind(tenant_id)
    .bind(category_filter)
    .bind(query.is_iqc_material)
    .bind(query.is_active)
    .bind(search_pattern)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi truy vấn danh mục vật tư");
        ApiError::database_unavailable()
    })?;

    let item_ids: Vec<Uuid> = items.iter().map(|i| i.id).collect();
    let mut agg: HashMap<Uuid, (f64, f64, i64, i64)> = HashMap::new();

    if !item_ids.is_empty() {
        let agg_rows: Vec<LotStockAggRow> = sqlx::query_as(
            r#"
            SELECT
                item_id,
                COALESCE(SUM(qty_on_hand), 0)::double precision AS total_qty,
                COALESCE(SUM(qty_on_hand) FILTER (
                    WHERE qty_on_hand > 0
                      AND qc_status = 'ACCEPTED'
                      AND LEAST(expiry_date, COALESCE(open_expiry_date, expiry_date)) >= $3
                ), 0)::double precision AS usable_qty,
                COUNT(*) FILTER (WHERE qty_on_hand > 0)::bigint AS active_lots,
                COUNT(*) FILTER (WHERE qc_status = 'PENDING_ACCEPTANCE')::bigint AS pending_lots
            FROM public.inventory_lots
            WHERE tenant_id = $1 AND item_id = ANY($2)
            GROUP BY item_id
            "#,
        )
        .bind(tenant_id)
        .bind(&item_ids)
        .bind(today)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi tổng hợp tồn kho theo item");
            ApiError::database_unavailable()
        })?;

        for row in agg_rows {
            agg.insert(
                row.item_id,
                (
                    row.total_qty,
                    row.usable_qty,
                    row.active_lots,
                    row.pending_lots,
                ),
            );
        }
    }

    tx.commit().await?;

    let mut result: Vec<InventoryItemDto> = items
        .into_iter()
        .map(|i| {
            let (total_qty, usable_qty, active_lots, pending_lots) =
                agg.get(&i.id).copied().unwrap_or((0.0, 0.0, 0, 0));
            let is_low_stock = i.is_active && i.min_stock_qty > 0.0 && usable_qty < i.min_stock_qty;
            InventoryItemDto {
                warehouse: i.warehouse,
                id: i.id,
                tenant_id: i.tenant_id,
                sku_code: i.sku_code,
                name: i.name,
                category: i.category,
                unit: i.unit,
                min_stock_qty: round2(i.min_stock_qty),
                expiry_warn_mode: i.expiry_warn_mode,
                expiry_warn_value: i.expiry_warn_value,
                default_open_vial_days: i.default_open_vial_days,
                is_iqc_material: i.is_iqc_material,
                is_active: i.is_active,
                total_qty_on_hand: round2(total_qty),
                usable_qty_on_hand: round2(usable_qty),
                active_lots_count: active_lots,
                pending_lots_count: pending_lots,
                is_low_stock,
                created_at: i.created_at,
                updated_at: i.updated_at,
            }
        })
        .collect();

    if query.low_stock_only == Some(true) {
        result.retain(|i| i.is_low_stock);
    }

    Ok(ApiResponse::ok(result))
}

async fn create_inventory_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateInventoryItemRequest>,
) -> Result<(StatusCode, ApiResponse<InventoryItemDto>), ApiError> {
    require_write(&ctx)?;

    let sku_code = validate_code(&req.sku_code, "Mã vật tư / SKU", 64)?;
    let name = validate_non_empty(&req.name, "Tên vật tư / hóa chất", 200)?;
    let category = normalize_category(&req.category)?;
    let unit = validate_non_empty(&req.unit, "Đơn vị tính", 32)?;
    let min_stock_qty = validate_non_negative_qty(req.min_stock_qty, "Ngưỡng tồn kho tối thiểu")?;
    let warn_mode = normalize_warn_mode(&req.expiry_warn_mode)?;
    validate_warn_value(&warn_mode, req.expiry_warn_value)?;
    if let Some(days) = req.default_open_vial_days {
        validate_open_vial_days(days)?;
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let warehouse = req.warehouse.apply(WarehouseItemMetadata::default())?;
    let row: ItemRow = sqlx::query_as(
        r#"
        INSERT INTO public.inventory_items (
            tenant_id, sku_code, name, category, unit,
            min_stock_qty, expiry_warn_mode, expiry_warn_value,
            default_open_vial_days, is_iqc_material, is_active,
            warehouse_group, barcode, country_of_origin, manufacturer, equipment_id
        )
        VALUES ($1, $2, $3, $4, $5, $6::numeric(12,2), $7, $8, $9, $10, $11, $12, $13, $14, $15, $16)
        RETURNING id, tenant_id, sku_code, name, category, unit, warehouse_group, barcode, country_of_origin, manufacturer, equipment_id,
                  min_stock_qty::double precision AS min_stock_qty,
                  expiry_warn_mode, expiry_warn_value, default_open_vial_days,
                  is_iqc_material, is_active, created_at, updated_at
        "#,
    )
    .bind(tenant_id)
    .bind(&sku_code)
    .bind(&name)
    .bind(&category)
    .bind(&unit)
    .bind(format!("{min_stock_qty:.2}"))
    .bind(&warn_mode)
    .bind(req.expiry_warn_value)
    .bind(req.default_open_vial_days)
    .bind(req.is_iqc_material)
    .bind(req.is_active)
    .bind(&warehouse.warehouse_group)
    .bind(&warehouse.barcode)
    .bind(&warehouse.country_of_origin)
    .bind(&warehouse.manufacturer)
    .bind(warehouse.equipment_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_inventory_write_err)?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-014".to_owned(),
            action: "INV_ITEM_CREATE".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({
                "item_id": row.id,
                "sku_code": row.sku_code,
                "name": row.name,
                "category": row.category,
                "warehouse": row.warehouse,
                "unit": row.unit,
                "min_stock_qty": row.min_stock_qty,
                "expiry_warn_mode": row.expiry_warn_mode,
                "expiry_warn_value": row.expiry_warn_value,
                "default_open_vial_days": row.default_open_vial_days,
                "is_iqc_material": row.is_iqc_material,
                "is_active": row.is_active,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    let is_low_stock = row.is_active && row.min_stock_qty > 0.0;
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(InventoryItemDto {
            warehouse: row.warehouse,
            id: row.id,
            tenant_id: row.tenant_id,
            sku_code: row.sku_code,
            name: row.name,
            category: row.category,
            unit: row.unit,
            min_stock_qty: round2(row.min_stock_qty),
            expiry_warn_mode: row.expiry_warn_mode,
            expiry_warn_value: row.expiry_warn_value,
            default_open_vial_days: row.default_open_vial_days,
            is_iqc_material: row.is_iqc_material,
            is_active: row.is_active,
            total_qty_on_hand: 0.0,
            usable_qty_on_hand: 0.0,
            active_lots_count: 0,
            pending_lots_count: 0,
            is_low_stock,
            created_at: row.created_at,
            updated_at: row.updated_at,
        }),
    ))
}

async fn update_inventory_item(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(item_id): Path<Uuid>,
    Json(req): Json<UpdateInventoryItemRequest>,
) -> Result<ApiResponse<InventoryItemDto>, ApiError> {
    require_write(&ctx)?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let existing: Option<ItemRow> = sqlx::query_as(
        r#"
        SELECT id, tenant_id, sku_code, name, category, unit, warehouse_group, barcode, country_of_origin, manufacturer, equipment_id,
               min_stock_qty::double precision AS min_stock_qty,
               expiry_warn_mode, expiry_warn_value, default_open_vial_days,
               is_iqc_material, is_active, created_at, updated_at
        FROM public.inventory_items
        WHERE tenant_id = $1 AND id = $2
        FOR UPDATE
        "#,
    )
    .bind(tenant_id)
    .bind(item_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %item_id, "mod014_inventory: lỗi khóa inventory_item");
        ApiError::database_unavailable()
    })?;

    let existing = existing
        .ok_or_else(|| ApiError::not_found("Không tìm thấy mặt hàng vật tư/hóa chất yêu cầu."))?;

    let new_sku = match req.sku_code {
        Some(v) => validate_code(&v, "Mã vật tư / SKU", 64)?,
        None => existing.sku_code.clone(),
    };
    let new_name = match req.name {
        Some(v) => validate_non_empty(&v, "Tên vật tư / hóa chất", 200)?,
        None => existing.name.clone(),
    };
    let new_category = match req.category {
        Some(v) => normalize_category(&v)?,
        None => existing.category.clone(),
    };
    let new_unit = match req.unit {
        Some(v) => validate_non_empty(&v, "Đơn vị tính", 32)?,
        None => existing.unit.clone(),
    };
    let new_min_stock = match req.min_stock_qty {
        Some(v) => validate_non_negative_qty(v, "Ngưỡng tồn kho tối thiểu")?,
        None => existing.min_stock_qty,
    };
    let new_warn_mode = match req.expiry_warn_mode {
        Some(v) => normalize_warn_mode(&v)?,
        None => existing.expiry_warn_mode.clone(),
    };
    let new_warn_value = req.expiry_warn_value.unwrap_or(existing.expiry_warn_value);
    validate_warn_value(&new_warn_mode, new_warn_value)?;

    let new_open_days = match req.default_open_vial_days {
        Some(Some(d)) => {
            validate_open_vial_days(d)?;
            Some(d)
        }
        Some(None) => None,
        None => existing.default_open_vial_days,
    };
    let new_is_iqc = req.is_iqc_material.unwrap_or(existing.is_iqc_material);
    let new_is_active = req.is_active.unwrap_or(existing.is_active);

    let warehouse = req.warehouse.apply(existing.warehouse.clone())?;
    let updated: ItemRow = sqlx::query_as(
        r#"
        UPDATE public.inventory_items
        SET sku_code = $3,
            name = $4,
            category = $5,
            unit = $6,
            min_stock_qty = $7::numeric(12,2),
            expiry_warn_mode = $8,
            expiry_warn_value = $9,
            default_open_vial_days = $10,
            is_iqc_material = $11,
            is_active = $12,
            warehouse_group = $13, barcode = $14, country_of_origin = $15, manufacturer = $16, equipment_id = $17
        WHERE tenant_id = $1 AND id = $2
        RETURNING id, tenant_id, sku_code, name, category, unit, warehouse_group, barcode, country_of_origin, manufacturer, equipment_id,
                  min_stock_qty::double precision AS min_stock_qty,
                  expiry_warn_mode, expiry_warn_value, default_open_vial_days,
                  is_iqc_material, is_active, created_at, updated_at
        "#,
    )
    .bind(tenant_id)
    .bind(item_id)
    .bind(&new_sku)
    .bind(&new_name)
    .bind(&new_category)
    .bind(&new_unit)
    .bind(format!("{new_min_stock:.2}"))
    .bind(&new_warn_mode)
    .bind(new_warn_value)
    .bind(new_open_days)
    .bind(new_is_iqc)
    .bind(new_is_active)
    .bind(&warehouse.warehouse_group)
    .bind(&warehouse.barcode)
    .bind(&warehouse.country_of_origin)
    .bind(&warehouse.manufacturer)
    .bind(warehouse.equipment_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_inventory_write_err)?;

    if updated.name != existing.name {
        sqlx::query(
            "UPDATE public.inventory_lots SET item_name = $3 WHERE tenant_id = $1 AND item_id = $2",
        )
        .bind(tenant_id)
        .bind(item_id)
        .bind(&updated.name)
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(map_inventory_write_err)?;
    }

    let today = vietnam_today();
    let agg_row: Option<LotStockAggRow> = sqlx::query_as(
        r#"
        SELECT
            item_id,
            COALESCE(SUM(qty_on_hand), 0)::double precision AS total_qty,
            COALESCE(SUM(qty_on_hand) FILTER (
                WHERE qty_on_hand > 0
                  AND qc_status = 'ACCEPTED'
                  AND LEAST(expiry_date, COALESCE(open_expiry_date, expiry_date)) >= $3
            ), 0)::double precision AS usable_qty,
            COUNT(*) FILTER (WHERE qty_on_hand > 0)::bigint AS active_lots,
            COUNT(*) FILTER (WHERE qc_status = 'PENDING_ACCEPTANCE')::bigint AS pending_lots
        FROM public.inventory_lots
        WHERE tenant_id = $1 AND item_id = $2
        GROUP BY item_id
        "#,
    )
    .bind(tenant_id)
    .bind(item_id)
    .bind(today)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %item_id, "mod014_inventory: lỗi đọc tồn lô của item");
        ApiError::database_unavailable()
    })?;

    let (total_qty, usable_qty, active_lots, pending_lots) = agg_row
        .map(|a| (a.total_qty, a.usable_qty, a.active_lots, a.pending_lots))
        .unwrap_or((0.0, 0.0, 0, 0));

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-014".to_owned(),
            action: "INV_ITEM_UPDATE".to_owned(),
            is_high_risk: false,
            before_json: Some(serde_json::json!({
                "item_id": existing.id,
                "sku_code": existing.sku_code,
                "name": existing.name,
                "category": existing.category,
                "warehouse": existing.warehouse,
                "unit": existing.unit,
                "min_stock_qty": existing.min_stock_qty,
                "expiry_warn_mode": existing.expiry_warn_mode,
                "expiry_warn_value": existing.expiry_warn_value,
                "default_open_vial_days": existing.default_open_vial_days,
                "is_iqc_material": existing.is_iqc_material,
                "is_active": existing.is_active,
            })),
            after_json: Some(serde_json::json!({
                "item_id": updated.id,
                "sku_code": updated.sku_code,
                "name": updated.name,
                "category": updated.category,
                "warehouse": updated.warehouse,
                "unit": updated.unit,
                "min_stock_qty": updated.min_stock_qty,
                "expiry_warn_mode": updated.expiry_warn_mode,
                "expiry_warn_value": updated.expiry_warn_value,
                "default_open_vial_days": updated.default_open_vial_days,
                "is_iqc_material": updated.is_iqc_material,
                "is_active": updated.is_active,
            })),
            reason: None,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    let is_low_stock =
        updated.is_active && updated.min_stock_qty > 0.0 && usable_qty < updated.min_stock_qty;

    Ok(ApiResponse::ok(InventoryItemDto {
        warehouse: updated.warehouse,
        id: updated.id,
        tenant_id: updated.tenant_id,
        sku_code: updated.sku_code,
        name: updated.name,
        category: updated.category,
        unit: updated.unit,
        min_stock_qty: round2(updated.min_stock_qty),
        expiry_warn_mode: updated.expiry_warn_mode,
        expiry_warn_value: updated.expiry_warn_value,
        default_open_vial_days: updated.default_open_vial_days,
        is_iqc_material: updated.is_iqc_material,
        is_active: updated.is_active,
        total_qty_on_hand: round2(total_qty),
        usable_qty_on_hand: round2(usable_qty),
        active_lots_count: active_lots,
        pending_lots_count: pending_lots,
        is_low_stock,
        created_at: updated.created_at,
        updated_at: updated.updated_at,
    }))
}

// =============================================================================
// 3. GET / POST / PATCH /api/v1/inventory/lots + push-to-qc-lot
// =============================================================================

async fn list_inventory_lots(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListInventoryLotsQuery>,
) -> Result<ApiResponse<Vec<InventoryLotDto>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let show_financial = can_view_financial(&ctx);
    let today = vietnam_today();

    let qc_status_filter = query
        .qc_status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_qc_status)
        .transpose()?;

    let expiry_state_filter = query
        .expiry_state
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| {
            let up = s.to_ascii_uppercase();
            if matches!(up.as_str(), "OK" | "EXPIRING_SOON" | "EXPIRED") {
                Ok(up)
            } else {
                Err(ApiError::validation(
                    "Trạng thái hạn dùng không hợp lệ (chỉ hỗ trợ: OK, EXPIRING_SOON, EXPIRED).",
                ))
            }
        })
        .transpose()?;

    let search_pattern = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| format!("%{}%", escape_like(s)));

    let fefo_only = query.fefo_only.unwrap_or(false);
    let include_empty = query.include_empty.unwrap_or(!fefo_only);

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    // Tính `fefo_rank` chuẩn bằng SQL Window Function trên toàn tập lô khả dụng của từng item TRƯỚC khi lọc `q`/`expiry_state`!
    let rows: Vec<LotJoinedRow> = sqlx::query_as(
        r#"
        WITH ranked_fefo AS (
            SELECT
                id,
                ROW_NUMBER() OVER (
                    PARTITION BY item_id
                    ORDER BY LEAST(expiry_date, COALESCE(open_expiry_date, expiry_date)) ASC,
                             created_at ASC
                )::bigint AS fefo_rank
            FROM public.inventory_lots
            WHERE tenant_id = $1
              AND qc_status = 'ACCEPTED'
              AND qty_on_hand > 0
              AND LEAST(expiry_date, COALESCE(open_expiry_date, expiry_date)) >= $6
        )
        SELECT l.id, l.tenant_id, l.item_id,
               i.sku_code, i.name AS item_name, i.category AS item_category,
               i.unit AS item_unit, i.is_iqc_material,
               i.expiry_warn_mode, i.expiry_warn_value,
               l.lot_number, l.mfg_date, l.expiry_date, l.open_date,
               l.open_vial_days, l.open_expiry_date,
               l.qty_on_hand::double precision AS qty_on_hand,
               l.unit_price::double precision AS unit_price,
               l.qc_status, l.validation_dossier_id,
               l.created_at, l.updated_at,
               rf.fefo_rank
        FROM public.inventory_lots l
        INNER JOIN public.inventory_items i
          ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        LEFT JOIN ranked_fefo rf ON rf.id = l.id
        WHERE l.tenant_id = $1
          AND ($2::uuid IS NULL OR l.item_id = $2)
          AND ($3::text IS NULL OR l.qc_status = $3)
          AND ($4::bool OR l.qty_on_hand > 0)
          AND ($5::text IS NULL
               OR l.lot_number ILIKE $5 ESCAPE '\'
               OR i.sku_code ILIKE $5 ESCAPE '\'
               OR i.name ILIKE $5 ESCAPE '\')
          AND (NOT $7::bool OR rf.fefo_rank IS NOT NULL)
        ORDER BY LEAST(l.expiry_date, COALESCE(l.open_expiry_date, l.expiry_date)) ASC,
                 l.created_at ASC
        LIMIT 500
        "#,
    )
    .bind(tenant_id)
    .bind(query.item_id)
    .bind(qc_status_filter)
    .bind(include_empty)
    .bind(search_pattern)
    .bind(today)
    .bind(fefo_only)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi truy vấn danh sách lô kho");
        ApiError::database_unavailable()
    })?;

    // Áp bộ lọc `expiry_state` trước khi tải COA/qc_lots để tránh truy vấn dư
    let matched_rows: Vec<(LotJoinedRow, NaiveDate, i64, &'static str)> = rows
        .into_iter()
        .filter_map(|r| {
            let (eff_exp, days_left, exp_status) = compute_expiry_info(
                r.mfg_date,
                r.expiry_date,
                r.open_vial_days,
                r.open_expiry_date,
                &r.expiry_warn_mode,
                r.expiry_warn_value,
                today,
            );
            if let Some(ref wanted) = expiry_state_filter
                && exp_status != wanted.as_str()
            {
                return None;
            }
            Some((r, eff_exp, days_left, exp_status))
        })
        .collect();

    let lot_ids: Vec<Uuid> = matched_rows.iter().map(|(r, _, _, _)| r.id).collect();
    let mut files_by_lot: HashMap<Uuid, Vec<LotEvidenceFileDto>> = HashMap::new();
    let mut qc_lots_by_lot: HashMap<Uuid, Vec<PushedQcLotSummary>> = HashMap::new();

    if !lot_ids.is_empty() {
        let ev_rows: Vec<LotEvidenceRow> = sqlx::query_as(
            r#"
            SELECT owner_id, id, file_name, mime_type, file_size_bytes, sha256, uploaded_at
            FROM public.evidence_files
            WHERE tenant_id = $1
              AND owner_module = 'MOD-014'
              AND status = 'COMMITTED'
              AND owner_id = ANY($2)
            ORDER BY uploaded_at DESC
            "#,
        )
        .bind(tenant_id)
        .bind(&lot_ids)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi tải COA của lô");
            ApiError::database_unavailable()
        })?;

        for f in ev_rows {
            files_by_lot
                .entry(f.owner_id)
                .or_default()
                .push(LotEvidenceFileDto {
                    id: f.id,
                    file_name: f.file_name,
                    mime_type: f.mime_type,
                    file_size_bytes: f.file_size_bytes,
                    sha256: f.sha256,
                    uploaded_at: f.uploaded_at,
                });
        }

        let qc_rows: Vec<PushedQcLotRow> = sqlx::query_as(
            r#"
            SELECT inventory_lot_id, id, lot_number, level, department, is_active
            FROM public.qc_lots
            WHERE tenant_id = $1
              AND inventory_lot_id = ANY($2)
              AND NOT is_deleted
            ORDER BY level ASC, created_at DESC
            "#,
        )
        .bind(tenant_id)
        .bind(&lot_ids)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi kiểm tra liên kết qc_lots");
            ApiError::database_unavailable()
        })?;

        for q in qc_rows {
            qc_lots_by_lot
                .entry(q.inventory_lot_id)
                .or_default()
                .push(PushedQcLotSummary {
                    id: q.id,
                    lot_number: q.lot_number,
                    level: q.level,
                    department: q.department,
                    is_active: q.is_active,
                });
        }
    }

    tx.commit().await?;

    let dtos: Vec<InventoryLotDto> = matched_rows
        .into_iter()
        .map(|(r, eff_exp, days_left, exp_status)| {
            let can_export =
                r.qc_status == "ACCEPTED" && r.qty_on_hand > 0.0 && exp_status != "EXPIRED";
            let fefo_rank = r
                .fefo_rank
                .and_then(|n| usize::try_from(n).ok())
                .filter(|_| can_export);
            let (unit_price, line_total_value) = if show_financial {
                let up = r.unit_price.map(round2);
                let total = up.map(|p| round2(p * r.qty_on_hand));
                (up, total)
            } else {
                (None, None)
            };
            let pushed_qc_lots = qc_lots_by_lot.remove(&r.id).unwrap_or_default();
            let evidence_files = files_by_lot.remove(&r.id).unwrap_or_default();

            InventoryLotDto {
                id: r.id,
                tenant_id: r.tenant_id,
                item_id: r.item_id,
                sku_code: r.sku_code,
                item_name: r.item_name,
                item_category: r.item_category,
                item_unit: r.item_unit,
                is_iqc_material: r.is_iqc_material,
                lot_number: r.lot_number,
                mfg_date: r.mfg_date,
                expiry_date: r.expiry_date,
                open_date: r.open_date,
                open_vial_days: r.open_vial_days,
                open_expiry_date: r.open_expiry_date,
                effective_expiry_date: eff_exp,
                days_until_expiry: days_left,
                expiry_status: exp_status,
                qty_on_hand: round2(r.qty_on_hand),
                qc_status: r.qc_status,
                can_export,
                fefo_rank,
                validation_dossier_id: r.validation_dossier_id,
                unit_price,
                line_total_value,
                pushed_qc_lots,
                evidence_files,
                created_at: r.created_at,
                updated_at: r.updated_at,
            }
        })
        .collect();

    Ok(ApiResponse::ok(dtos))
}

async fn create_inventory_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateInventoryLotRequest>,
) -> Result<(StatusCode, ApiResponse<InventoryLotDto>), ApiError> {
    require_write(&ctx)?;

    let show_financial = can_view_financial(&ctx);
    if req.unit_price.is_some() && !show_financial {
        return Err(ApiError::forbidden());
    }

    let unit_price = match req.unit_price {
        Some(price) => Some(validate_non_negative_price(price, "Đơn giá")?),
        None => None,
    };

    let lot_number = validate_code(&req.lot_number, "Số lô (Lot Number)", 64)?;
    let initial_qty = validate_non_negative_qty(req.initial_qty, "Số lượng nhập ban đầu")?;
    if let Some(mfg) = req.mfg_date
        && mfg > req.expiry_date
    {
        return Err(ApiError::validation(
            "Ngày sản xuất (MFG) không thể lớn hơn hạn sử dụng (EXP).",
        ));
    }
    if let Some(days) = req.open_vial_days {
        validate_open_vial_days(days)?;
    }

    let requested_status = match req
        .qc_status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => normalize_qc_status(s)?,
        None => "PENDING_ACCEPTANCE".to_string(),
    };
    if requested_status != "PENDING_ACCEPTANCE" && !can_approve_lot(&ctx) {
        return Err(ApiError::forbidden());
    }

    let ref_code = normalize_optional_text(req.ref_code, 64, "Số chứng từ / phiếu nhập")?;
    let reason = normalize_optional_text(req.reason, 500, "Ghi chú nhập lô")?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let item: Option<ItemRow> = sqlx::query_as(
        r#"
        SELECT id, tenant_id, sku_code, name, category, unit, warehouse_group, barcode, country_of_origin, manufacturer, equipment_id,
               min_stock_qty::double precision AS min_stock_qty,
               expiry_warn_mode, expiry_warn_value, default_open_vial_days,
               is_iqc_material, is_active, created_at, updated_at
        FROM public.inventory_items
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(req.item_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, item_id = %req.item_id, "mod014_inventory: lỗi tra cứu item khi nhập lô");
        ApiError::database_unavailable()
    })?;

    let item = item.ok_or_else(|| {
        ApiError::not_found("Không tìm thấy mặt hàng vật tư/hóa chất trong danh mục.")
    })?;

    if !item.is_active {
        return Err(ApiError::validation(
            "Mặt hàng vật tư/hóa chất đang ở trạng thái ngừng sử dụng, không thể nhập lô mới.",
        ));
    }

    let open_vial_days = req.open_vial_days.or(item.default_open_vial_days);
    let price_str = unit_price.map(|p| format!("{p:.2}"));

    let lot_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO public.inventory_lots (
            tenant_id, item_id, item_name, lot_number,
            mfg_date, expiry_date, open_vial_days,
            qty_on_hand, unit_price, qc_status
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, 0, $8::numeric(14,2), $9)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(item.id)
    .bind(&item.name)
    .bind(&lot_number)
    .bind(req.mfg_date)
    .bind(req.expiry_date)
    .bind(open_vial_days)
    .bind(&price_str)
    .bind(&requested_status)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_inventory_write_err)?;

    if initial_qty > 0.0 {
        sqlx::query(
            r#"
            INSERT INTO public.inv_stock_transactions (
                tenant_id, lot_id, tx_type, qty_delta,
                unit_price_snapshot, ref_code, actor_id, reason
            )
            VALUES ($1, $2, 'IMPORT'::public.inv_tx_type, $3::numeric(12,2), $4::numeric(14,2), $5, $6, $7)
            "#,
        )
        .bind(tenant_id)
        .bind(lot_id)
        .bind(format!("{initial_qty:.2}"))
        .bind(&price_str)
        .bind(&ref_code)
        .bind(ctx.user_id)
        .bind(
            reason
                .as_deref()
                .unwrap_or("Nhập lô mới vào kho (2429-BYT)"),
        )
        .execute(tx.tx_mut().as_mut())
        .await
        .map_err(map_tx_write_err)?;
    }

    let created = fetch_lot_joined(&mut tx, tenant_id, lot_id).await?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-014".to_owned(),
            action: "INV_LOT_CREATE".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({
                "lot_id": lot_id,
                "item_id": created.item_id,
                "sku_code": created.sku_code,
                "lot_number": created.lot_number,
                "expiry_date": created.expiry_date,
                "open_vial_days": created.open_vial_days,
                "qty_on_hand": created.qty_on_hand,
                "qc_status": created.qc_status,
                "ref_code": ref_code,
            })),
            reason,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    let today = vietnam_today();
    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(build_lot_dto(
            created,
            today,
            show_financial,
            Vec::new(),
            Vec::new(),
            None,
        )),
    ))
}

async fn update_inventory_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(lot_id): Path<Uuid>,
    Json(req): Json<UpdateInventoryLotRequest>,
) -> Result<ApiResponse<InventoryLotDto>, ApiError> {
    require_write(&ctx)?;
    // Chặn tuyệt đối LAB_STAFF sửa siêu dữ liệu / HSD / trạng thái nghiệm thu lô (chống lách khóa FEFO)
    if !can_approve_lot(&ctx) {
        return Err(ApiError::forbidden());
    }

    let show_financial = can_view_financial(&ctx);
    if req.unit_price.is_some() && !show_financial {
        return Err(ApiError::forbidden());
    }
    let validated_price = match req.unit_price {
        Some(price) => Some(validate_non_negative_price(price, "Đơn giá")?),
        None => None,
    };

    let reason = normalize_optional_text(req.reason, 500, "Lý do cập nhật / nghiệm thu")?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let existing_opt: Option<LotJoinedRow> = sqlx::query_as(
        r#"
        SELECT l.id, l.tenant_id, l.item_id,
               i.sku_code, i.name AS item_name, i.category AS item_category,
               i.unit AS item_unit, i.is_iqc_material,
               i.expiry_warn_mode, i.expiry_warn_value,
               l.lot_number, l.mfg_date, l.expiry_date, l.open_date,
               l.open_vial_days, l.open_expiry_date,
               l.qty_on_hand::double precision AS qty_on_hand,
               l.unit_price::double precision AS unit_price,
               l.qc_status, l.validation_dossier_id,
               l.created_at, l.updated_at,
               NULL::bigint AS fefo_rank
        FROM public.inventory_lots l
        INNER JOIN public.inventory_items i
          ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        WHERE l.tenant_id = $1 AND l.id = $2
        FOR UPDATE OF l
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %lot_id, "mod014_inventory: lỗi khóa lô kho");
        ApiError::database_unavailable()
    })?;

    let existing =
        existing_opt.ok_or_else(|| ApiError::not_found("Không tìm thấy lô vật tư/hóa chất."))?;

    let new_qc_status = match req
        .qc_status
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        Some(s) => normalize_qc_status(s)?,
        None => existing.qc_status.clone(),
    };
    let status_changed = new_qc_status != existing.qc_status;

    let new_mfg_date = match req.mfg_date {
        Some(v) => v,
        None => existing.mfg_date,
    };
    let new_expiry_date = req.expiry_date.unwrap_or(existing.expiry_date);
    if let Some(mfg) = new_mfg_date
        && mfg > new_expiry_date
    {
        return Err(ApiError::validation(
            "Ngày sản xuất (MFG) không thể lớn hơn hạn sử dụng (EXP).",
        ));
    }

    let new_open_days = match req.open_vial_days {
        Some(Some(d)) => {
            validate_open_vial_days(d)?;
            Some(d)
        }
        Some(None) => None,
        None => existing.open_vial_days,
    };

    let new_validation_dossier_id = match req.validation_dossier_id {
        Some(v) => v,
        None => existing.validation_dossier_id,
    };

    let expiry_or_open_changed =
        new_expiry_date != existing.expiry_date || new_open_days != existing.open_vial_days;
    let dossier_changed = new_validation_dossier_id != existing.validation_dossier_id;

    // Khóa cứng sửa HSD / hạn mở nắp sau khi lô đã ACCEPTED hoặc đã mở nắp (chỉ mở khi có REOPEN_LOCKED_PERIOD)
    if expiry_or_open_changed
        && (existing.qc_status == "ACCEPTED" || existing.open_date.is_some())
        && !ctx.has_flag(PermissionFlag::ReopenLockedPeriod)
    {
        return Err(ApiError::forbidden());
    }

    let high_risk_change = status_changed || expiry_or_open_changed || dossier_changed;
    if high_risk_change && reason.as_deref().map(|s| s.chars().count()).unwrap_or(0) < 3 {
        return Err(ApiError::validation(
            "Vui lòng nhập lý do/kết luận rõ ràng (tối thiểu 3 ký tự) khi thay đổi trạng thái nghiệm thu, HSD hoặc liên kết hồ sơ thẩm định.",
        ));
    }

    // Xác minh sớm `validation_dossier_id` tồn tại trong Lab (tránh lỗi Deferred FK 503 khi commit)
    if let Some(dossier_id) = new_validation_dossier_id
        && dossier_changed
    {
        let exists: bool = sqlx::query_scalar(
            "SELECT EXISTS (SELECT 1 FROM public.validation_dossiers WHERE tenant_id = $1 AND id = $2)",
        )
        .bind(tenant_id)
        .bind(dossier_id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, %dossier_id, "mod014_inventory: lỗi kiểm validation_dossiers");
            ApiError::database_unavailable()
        })?;
        if !exists {
            return Err(ApiError::validation(
                "Hồ sơ xác nhận giá trị sử dụng (`validation_dossier_id`) không tồn tại trong phòng xét nghiệm.",
            ));
        }
    }

    let new_open_expiry = match existing.open_date {
        Some(open_dt) => match new_open_days {
            Some(d) => {
                let candidate = open_dt
                    .checked_add_days(Days::new(u64::try_from(d).unwrap_or(0)))
                    .ok_or_else(|| {
                        ApiError::validation("Ngày hết hạn sau mở nắp vượt quá giới hạn lịch.")
                    })?;
                Some(if candidate < new_expiry_date {
                    candidate
                } else {
                    new_expiry_date
                })
            }
            None => Some(new_expiry_date),
        },
        None => existing.open_expiry_date,
    };

    let unit_price_changed =
        validated_price.is_some() && validated_price.map(round2) != existing.unit_price.map(round2);
    let new_unit_price = validated_price.or(existing.unit_price);
    let new_unit_price_str = new_unit_price.map(|p| format!("{p:.2}"));

    sqlx::query(
        r#"
        UPDATE public.inventory_lots
        SET mfg_date = $3,
            expiry_date = $4,
            open_vial_days = $5,
            open_expiry_date = $6,
            unit_price = $7::numeric(14,2),
            qc_status = $8,
            validation_dossier_id = $9
        WHERE tenant_id = $1 AND id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .bind(new_mfg_date)
    .bind(new_expiry_date)
    .bind(new_open_days)
    .bind(new_open_expiry)
    .bind(&new_unit_price_str)
    .bind(&new_qc_status)
    .bind(new_validation_dossier_id)
    .execute(tx.tx_mut().as_mut())
    .await
    .map_err(map_inventory_write_err)?;

    let updated = fetch_lot_joined(&mut tx, tenant_id, lot_id).await?;

    let audit_action = if status_changed {
        match updated.qc_status.as_str() {
            "ACCEPTED" => "INV_LOT_ACCEPT",
            "QUARANTINED" => "INV_LOT_QUARANTINE",
            _ => "INV_LOT_REOPEN_PENDING",
        }
    } else {
        "INV_LOT_UPDATE"
    };

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-014".to_owned(),
            action: audit_action.to_owned(),
            is_high_risk: high_risk_change,
            before_json: Some(serde_json::json!({
                "lot_id": existing.id,
                "lot_number": existing.lot_number,
                "mfg_date": existing.mfg_date,
                "expiry_date": existing.expiry_date,
                "open_vial_days": existing.open_vial_days,
                "open_expiry_date": existing.open_expiry_date,
                "qc_status": existing.qc_status,
                "validation_dossier_id": existing.validation_dossier_id,
            })),
            after_json: Some(serde_json::json!({
                "lot_id": updated.id,
                "lot_number": updated.lot_number,
                "mfg_date": updated.mfg_date,
                "expiry_date": updated.expiry_date,
                "open_vial_days": updated.open_vial_days,
                "open_expiry_date": updated.open_expiry_date,
                "qc_status": updated.qc_status,
                "validation_dossier_id": updated.validation_dossier_id,
                "unit_price_changed": unit_price_changed,
            })),
            reason,
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    let ev_rows: Vec<LotEvidenceRow> = sqlx::query_as(
        r#"
        SELECT owner_id, id, file_name, mime_type, file_size_bytes, sha256, uploaded_at
        FROM public.evidence_files
        WHERE tenant_id = $1
          AND owner_module = 'MOD-014'
          AND status = 'COMMITTED'
          AND owner_id = $2
        ORDER BY uploaded_at DESC
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %lot_id, "update_inventory_lot: lỗi tải evidence_files");
        ApiError::database_unavailable()
    })?;

    let qc_rows: Vec<PushedQcLotRow> = sqlx::query_as(
        r#"
        SELECT inventory_lot_id, id, lot_number, level, department, is_active
        FROM public.qc_lots
        WHERE tenant_id = $1 AND inventory_lot_id = $2 AND NOT is_deleted
        ORDER BY level ASC
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %lot_id, "update_inventory_lot: lỗi tải qc_lots");
        ApiError::database_unavailable()
    })?;

    tx.commit().await?;

    let files = ev_rows
        .into_iter()
        .map(|f| LotEvidenceFileDto {
            id: f.id,
            file_name: f.file_name,
            mime_type: f.mime_type,
            file_size_bytes: f.file_size_bytes,
            sha256: f.sha256,
            uploaded_at: f.uploaded_at,
        })
        .collect();

    let pushed = qc_rows
        .into_iter()
        .map(|q| PushedQcLotSummary {
            id: q.id,
            lot_number: q.lot_number,
            level: q.level,
            department: q.department,
            is_active: q.is_active,
        })
        .collect();

    let today = vietnam_today();
    Ok(ApiResponse::ok(build_lot_dto(
        updated,
        today,
        show_financial,
        pushed,
        files,
        None,
    )))
}

async fn push_lot_to_qc_lot(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Path(lot_id): Path<Uuid>,
    Json(req): Json<PushToQcLotRequest>,
) -> Result<(StatusCode, ApiResponse<PushToQcLotResponse>), ApiError> {
    require_write(&ctx)?;
    if !can_approve_lot(&ctx) {
        return Err(ApiError::forbidden());
    }

    let level = req.level.trim().to_ascii_uppercase();
    if !ALLOWED_QC_LEVELS.contains(&level.as_str()) {
        return Err(ApiError::validation(
            "Mức nồng độ QC (`level`) không hợp lệ (chỉ hỗ trợ: L1, L2, L3).",
        ));
    }
    let department =
        validate_non_empty(&req.department, "Khoa / Bộ phận", 64)?.to_ascii_uppercase();
    let manufacturer = normalize_optional_text(req.manufacturer, 200, "Hãng sản xuất")?;

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let lot_opt: Option<LotJoinedRow> = sqlx::query_as(
        r#"
        SELECT l.id, l.tenant_id, l.item_id,
               i.sku_code, i.name AS item_name, i.category AS item_category,
               i.unit AS item_unit, i.is_iqc_material,
               i.expiry_warn_mode, i.expiry_warn_value,
               l.lot_number, l.mfg_date, l.expiry_date, l.open_date,
               l.open_vial_days, l.open_expiry_date,
               l.qty_on_hand::double precision AS qty_on_hand,
               l.unit_price::double precision AS unit_price,
               l.qc_status, l.validation_dossier_id,
               l.created_at, l.updated_at,
               NULL::bigint AS fefo_rank
        FROM public.inventory_lots l
        INNER JOIN public.inventory_items i
          ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        WHERE l.tenant_id = $1 AND l.id = $2
        FOR UPDATE OF l
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %lot_id, "push_lot_to_qc_lot: lỗi khóa lô");
        ApiError::database_unavailable()
    })?;

    let lot = lot_opt.ok_or_else(|| ApiError::not_found("Không tìm thấy lô vật tư trong kho."))?;

    if !lot.is_iqc_material {
        return Err(ApiError::validation(
            "Chỉ các mặt hàng được đánh dấu là Vật liệu nội kiểm (is_iqc_material) mới có thể đẩy sang Danh mục LOT QC.",
        ));
    }
    if lot.qc_status != "ACCEPTED" {
        return Err(ApiError::validation(
            "Lô vật liệu nội kiểm phải đạt trạng thái ĐÃ NGHIỆM THU (ACCEPTED) trước khi đẩy sang Danh mục LOT QC.",
        ));
    }

    let today = vietnam_today();
    let eff_exp = match lot.open_expiry_date {
        Some(od) if od < lot.expiry_date => od,
        _ => lot.expiry_date,
    };
    if eff_exp < today {
        return Err(ApiError::validation(
            "Lô vật liệu nội kiểm đã hết hạn sử dụng, không thể đẩy sang Danh mục LOT QC.",
        ));
    }

    let dup_exists: bool = sqlx::query_scalar(
        r#"
        SELECT EXISTS (
            SELECT 1 FROM public.qc_lots
            WHERE tenant_id = $1
              AND inventory_lot_id = $2
              AND level = $3
              AND NOT is_deleted
        )
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .bind(&level)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %lot_id, "push_lot_to_qc_lot: lỗi kiểm trùng qc_lots");
        ApiError::database_unavailable()
    })?;

    if dup_exists {
        return Err(ApiError::conflict(format!(
            "Lô {} mức {} đã được đẩy sang Danh mục LOT QC trước đó.",
            lot.lot_number, level
        )));
    }

    let qc_name = match req.name {
        Some(n) if !n.trim().is_empty() => validate_non_empty(&n, "Tên LOT QC", 200)?,
        _ => format!("{} ({})", lot.item_name, level),
    };

    let qc_lot_id: Uuid = sqlx::query_scalar(
        r#"
        INSERT INTO public.qc_lots (
            tenant_id, inventory_lot_id, lot_number, name, department,
            manufacturer, level, closed_expiry_date, open_date, open_expiry_date
        )
        VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)
        RETURNING id
        "#,
    )
    .bind(tenant_id)
    .bind(lot.id)
    .bind(&lot.lot_number)
    .bind(&qc_name)
    .bind(&department)
    .bind(&manufacturer)
    .bind(&level)
    .bind(lot.expiry_date)
    .bind(lot.open_date)
    .bind(lot.open_expiry_date)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_inventory_write_err)?;

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-014".to_owned(),
            action: "INV_LOT_PUSH_TO_QC".to_owned(),
            is_high_risk: false,
            before_json: None,
            after_json: Some(serde_json::json!({
                "qc_lot_id": qc_lot_id,
                "inventory_lot_id": lot.id,
                "lot_number": lot.lot_number,
                "name": qc_name,
                "level": level,
                "department": department,
                "closed_expiry_date": lot.expiry_date,
                "open_date": lot.open_date,
                "open_expiry_date": lot.open_expiry_date,
            })),
            reason: Some(
                "Đẩy lô vật liệu nội kiểm đã nghiệm thu từ Kho sang Danh mục LOT QC".to_string(),
            ),
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(PushToQcLotResponse {
            qc_lot_id,
            inventory_lot_id: lot.id,
            lot_number: lot.lot_number,
            name: qc_name,
            level,
            department,
            closed_expiry_date: lot.expiry_date,
            open_date: lot.open_date,
            open_expiry_date: lot.open_expiry_date,
        }),
    ))
}

// =============================================================================
// 4. GET / POST /api/v1/inventory/transactions (Bất biến 3 lớp + FEFO)
// =============================================================================

async fn list_stock_transactions(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<ListStockTransactionsQuery>,
) -> Result<ApiResponse<StockTransactionsListResponse>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let show_financial = can_view_financial(&ctx);

    let tx_type_filter = query
        .tx_type
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(normalize_tx_type)
        .transpose()?;

    let page = query.page.max(1);
    let per_page = query.per_page.clamp(1, 200);
    let offset = (page - 1) * per_page;
    let sort_asc = matches!(
        query.sort.as_deref().map(str::trim),
        Some(s) if s.eq_ignore_ascii_case("asc")
    );

    // Chuyển ngày lọc theo múi giờ chuẩn VN (UTC+7): 00:00 VN = 17:00 UTC ngày hôm trước
    let vn_offset = Duration::hours(7);
    let from_ts: Option<DateTime<Utc>> = query
        .from
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|dt| dt.and_utc() - vn_offset);
    let to_ts: Option<DateTime<Utc>> = query
        .to
        .and_then(|d| d.checked_add_days(Days::new(1)))
        .and_then(|d| d.and_hms_opt(0, 0, 0))
        .map(|dt| dt.and_utc() - vn_offset);

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let total: i64 = sqlx::query_scalar(
        r#"
        SELECT COUNT(*)
        FROM public.inv_stock_transactions t
        INNER JOIN public.inventory_lots l
          ON l.tenant_id = t.tenant_id AND l.id = t.lot_id
        WHERE t.tenant_id = $1
          AND ($2::uuid IS NULL OR t.lot_id = $2)
          AND ($3::uuid IS NULL OR l.item_id = $3)
          AND ($4::text IS NULL OR t.tx_type::text = $4)
          AND ($5::timestamptz IS NULL OR t.created_at >= $5)
          AND ($6::timestamptz IS NULL OR t.created_at < $6)
        "#,
    )
    .bind(tenant_id)
    .bind(query.lot_id)
    .bind(query.item_id)
    .bind(&tx_type_filter)
    .bind(from_ts)
    .bind(to_ts)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi đếm sổ giao dịch kho");
        ApiError::database_unavailable()
    })?;

    let sql: &'static str = if sort_asc {
        r#"
        SELECT t.id, t.tenant_id, t.lot_id, l.lot_number,
               l.item_id, i.sku_code, i.name AS item_name, i.unit AS item_unit,
               t.tx_type::text AS tx_type,
               t.qty_delta::double precision AS qty_delta,
               t.balance_after::double precision AS balance_after,
               t.unit_price_snapshot::double precision AS unit_price_snapshot,
               t.ref_code, t.actor_id,
               COALESCE(u.full_name, 'Hệ thống') AS actor_name,
               u.employee_code AS actor_employee_code,
               t.reason, t.created_at
        FROM public.inv_stock_transactions t
        INNER JOIN public.inventory_lots l
          ON l.tenant_id = t.tenant_id AND l.id = t.lot_id
        INNER JOIN public.inventory_items i
          ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        LEFT JOIN public.users u ON u.id = t.actor_id
        WHERE t.tenant_id = $1
          AND ($2::uuid IS NULL OR t.lot_id = $2)
          AND ($3::uuid IS NULL OR l.item_id = $3)
          AND ($4::text IS NULL OR t.tx_type::text = $4)
          AND ($5::timestamptz IS NULL OR t.created_at >= $5)
          AND ($6::timestamptz IS NULL OR t.created_at < $6)
        ORDER BY t.created_at ASC, t.id ASC
        LIMIT $7 OFFSET $8
        "#
    } else {
        r#"
        SELECT t.id, t.tenant_id, t.lot_id, l.lot_number,
               l.item_id, i.sku_code, i.name AS item_name, i.unit AS item_unit,
               t.tx_type::text AS tx_type,
               t.qty_delta::double precision AS qty_delta,
               t.balance_after::double precision AS balance_after,
               t.unit_price_snapshot::double precision AS unit_price_snapshot,
               t.ref_code, t.actor_id,
               COALESCE(u.full_name, 'Hệ thống') AS actor_name,
               u.employee_code AS actor_employee_code,
               t.reason, t.created_at
        FROM public.inv_stock_transactions t
        INNER JOIN public.inventory_lots l
          ON l.tenant_id = t.tenant_id AND l.id = t.lot_id
        INNER JOIN public.inventory_items i
          ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        LEFT JOIN public.users u ON u.id = t.actor_id
        WHERE t.tenant_id = $1
          AND ($2::uuid IS NULL OR t.lot_id = $2)
          AND ($3::uuid IS NULL OR l.item_id = $3)
          AND ($4::text IS NULL OR t.tx_type::text = $4)
          AND ($5::timestamptz IS NULL OR t.created_at >= $5)
          AND ($6::timestamptz IS NULL OR t.created_at < $6)
        ORDER BY t.created_at DESC, t.id DESC
        LIMIT $7 OFFSET $8
        "#
    };

    let rows: Vec<TxJoinedRow> = sqlx::query_as(sql)
        .bind(tenant_id)
        .bind(query.lot_id)
        .bind(query.item_id)
        .bind(&tx_type_filter)
        .bind(from_ts)
        .bind(to_ts)
        .bind(per_page)
        .bind(offset)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, "mod014_inventory: lỗi truy vấn sổ giao dịch kho");
            ApiError::database_unavailable()
        })?;

    tx.commit().await?;

    let items = rows
        .into_iter()
        .map(|r| build_tx_dto(r, show_financial))
        .collect();

    Ok(ApiResponse::ok(StockTransactionsListResponse {
        items,
        total,
        page,
        per_page,
    }))
}

async fn create_stock_transaction(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    headers: HeaderMap,
    Json(req): Json<CreateStockTransactionRequest>,
) -> Result<(StatusCode, ApiResponse<CreateStockTransactionResponse>), ApiError> {
    require_write(&ctx)?;
    let show_financial = can_view_financial(&ctx);

    if req.unit_price_snapshot.is_some() && !show_financial {
        return Err(ApiError::forbidden());
    }
    let validated_price = match req.unit_price_snapshot {
        Some(price) => Some(validate_non_negative_price(price, "Đơn giá giao dịch")?),
        None => None,
    };

    let tx_type = normalize_tx_type(&req.tx_type)?;

    if !req.qty_delta.is_finite() {
        return Err(ApiError::validation("Số lượng giao dịch không hợp lệ."));
    }
    let qty_delta = round2(req.qty_delta);
    if qty_delta.abs() > MAX_QTY_NUMERIC_12_2 {
        return Err(ApiError::validation(
            "Số lượng giao dịch vượt quá giới hạn lưu trữ tối đa.",
        ));
    }

    match tx_type.as_str() {
        "IMPORT" if qty_delta <= 0.0 => {
            return Err(ApiError::validation(
                "Giao dịch NHẬP KHO (IMPORT) phải có số lượng > 0 (tối thiểu 0.01).",
            ));
        }
        "DISCARD" if !can_approve_lot(&ctx) => return Err(ApiError::forbidden()),
        "EXPORT" | "DISCARD" if qty_delta >= 0.0 => {
            return Err(ApiError::validation(
                "Giao dịch XUẤT KHO (EXPORT) hoặc HỦY (DISCARD) phải có qty_delta <= -0.01.",
            ));
        }
        "OPEN_VIAL" if qty_delta > 0.0 => {
            return Err(ApiError::validation(
                "Giao dịch MỞ NẮP LỌ (OPEN_VIAL) phải có qty_delta <= 0.",
            ));
        }
        "ADJUST" => {
            if !can_approve_lot(&ctx) {
                return Err(ApiError::forbidden());
            }
            if qty_delta == 0.0 {
                return Err(ApiError::validation(
                    "Giao dịch điều chỉnh kiểm kê (ADJUST) phải có |qty_delta| >= 0.01.",
                ));
            }
        }
        _ => {}
    }

    let ref_code = normalize_optional_text(req.ref_code, 64, "Số chứng từ / phiếu")?;
    let recipient_name = normalize_optional_text(req.recipient_name, 150, "Người nhận")?;
    let reason = normalize_optional_text(req.reason, 500, "Lý do giao dịch")?;
    if matches!(tx_type.as_str(), "DISCARD" | "ADJUST")
        && reason.as_deref().map(|s| s.chars().count()).unwrap_or(0) < 3
    {
        return Err(ApiError::validation(
            "Vui lòng nhập lý do rõ ràng (tối thiểu 3 ký tự) cho giao dịch HỦY (DISCARD) hoặc ĐIỀU CHỈNH (ADJUST).",
        ));
    }

    if let Some(days) = req.open_vial_days_override {
        validate_open_vial_days(days)?;
    }

    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let tenant_id = tx.tenant_id();

    let lot_opt: Option<LockedLotInfo> = sqlx::query_as(
        r#"
        SELECT l.id, l.lot_number, l.item_id,
               i.sku_code, i.name AS item_name, i.unit AS item_unit,
               i.is_active AS item_is_active,
               i.default_open_vial_days,
               l.expiry_date, l.open_date, l.open_vial_days, l.open_expiry_date,
               l.qty_on_hand::double precision AS qty_on_hand,
               l.qc_status
        FROM public.inventory_lots l
        INNER JOIN public.inventory_items i
          ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        WHERE l.tenant_id = $1 AND l.id = $2
        FOR UPDATE OF l
        "#,
    )
    .bind(tenant_id)
    .bind(req.lot_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, lot_id = %req.lot_id, "mod014_inventory: lỗi khóa lô trước khi tạo giao dịch");
        ApiError::database_unavailable()
    })?;

    let lot = lot_opt.ok_or_else(|| ApiError::not_found("Không tìm thấy lô vật tư/hóa chất."))?;
    let today = vietnam_today();

    if tx_type == "IMPORT" {
        if !lot.item_is_active {
            return Err(ApiError::validation(
                "Mặt hàng đang ở trạng thái ngừng sử dụng, không thể nhập bổ sung vào lô này.",
            ));
        }
        if lot.qc_status == "QUARANTINED" {
            return Err(ApiError::validation(
                "Không thể nhập thêm tồn kho vào lô đang bị CÁCH LY (QUARANTINED).",
            ));
        }
    }

    if tx_type == "OPEN_VIAL" {
        if lot.qc_status != "ACCEPTED" {
            return Err(ApiError::validation(format!(
                "Chặn mở nắp: lô {} đang ở trạng thái {} (phải được nghiệm thu ĐẠT / ACCEPTED trước khi mở nắp sử dụng).",
                lot.lot_number, lot.qc_status
            )));
        }
        if lot.expiry_date < today {
            return Err(ApiError::validation(format!(
                "Chặn mở nắp: lô {} đã hết hạn sử dụng đóng nắp ({}).",
                lot.lot_number, lot.expiry_date
            )));
        }
        if let Some(od) = lot.open_expiry_date
            && od < today
        {
            return Err(ApiError::validation(format!(
                "Chặn mở nắp: lô {} đã hết hạn sử dụng sau mở nắp ({}).",
                lot.lot_number, od
            )));
        }
        if lot.qty_on_hand <= 0.0 {
            return Err(ApiError::validation(format!(
                "Chặn mở nắp: lô {} đã hết tồn kho khả dụng (tồn = 0).",
                lot.lot_number
            )));
        }
        if lot.open_date.is_some() && qty_delta == 0.0 {
            return Err(ApiError::validation(format!(
                "Lô {} đã được ghi nhận mở nắp trước đó (ngày {}); nếu mở thêm lọ mới vui lòng ghi rõ số lượng xuất âm (< 0).",
                lot.lot_number,
                lot.open_date.unwrap_or(today)
            )));
        }
        if lot.open_date.is_some() && req.open_vial_days_override.is_some() {
            return Err(ApiError::validation(
                "Lô đã mở nắp trước đó, không thể ghi đè hạn dùng sau mở nắp tại phiếu OPEN_VIAL.",
            ));
        }

        // Chặn KTV tự nới rộng hạn mở nắp dài hơn mức chuẩn đã thiết lập
        if let Some(override_days) = req.open_vial_days_override {
            let baseline = lot.open_vial_days.or(lot.default_open_vial_days);
            if let Some(base) = baseline
                && override_days > base
                && !can_approve_lot(&ctx)
            {
                return Err(ApiError::forbidden());
            }
        }

        let desired_open_days = req
            .open_vial_days_override
            .or(lot.open_vial_days)
            .or(lot.default_open_vial_days);
        if lot.open_date.is_none() && desired_open_days != lot.open_vial_days {
            sqlx::query(
                "UPDATE public.inventory_lots SET open_vial_days = $3 WHERE tenant_id = $1 AND id = $2",
            )
            .bind(tenant_id)
            .bind(lot.id)
            .bind(desired_open_days)
            .execute(tx.tx_mut().as_mut())
            .await
            .map_err(map_inventory_write_err)?;
        }
    }

    let price_str = validated_price.map(|p| format!("{p:.2}"));

    let inserted: (Uuid, f64, Option<f64>, DateTime<Utc>) = sqlx::query_as(
        r#"
        INSERT INTO public.inv_stock_transactions (
            tenant_id, lot_id, tx_type, qty_delta,
            unit_price_snapshot, ref_code, actor_id, reason, recipient_name
        )
        VALUES ($1, $2, $3::public.inv_tx_type, $4::numeric(12,2), $5::numeric(14,2), $6, $7, $8, $9)
        RETURNING id,
                  balance_after::double precision AS balance_after,
                  unit_price_snapshot::double precision AS unit_price_snapshot,
                  created_at
        "#,
    )
    .bind(tenant_id)
    .bind(lot.id)
    .bind(&tx_type)
    .bind(format!("{qty_delta:.2}"))
    .bind(&price_str)
    .bind(&ref_code)
    .bind(ctx.user_id)
    .bind(&reason)
    .bind(&recipient_name)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(map_tx_write_err)?;

    let (after_qty, after_open_date, after_open_expiry): (f64, Option<NaiveDate>, Option<NaiveDate>) =
        sqlx::query_as(
            r#"
            SELECT qty_on_hand::double precision AS qty_on_hand,
                   open_date, open_expiry_date
            FROM public.inventory_lots
            WHERE tenant_id = $1 AND id = $2
            "#,
        )
        .bind(tenant_id)
        .bind(lot.id)
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|err| {
            tracing::error!(error = %err, %tenant_id, lot_id = %lot.id, "create_stock_transaction: lỗi đọc lại lot sau INSERT");
            ApiError::database_unavailable()
        })?;

    let actor_info: Option<(String, Option<String>)> =
        sqlx::query_as("SELECT full_name, employee_code FROM public.users WHERE id = $1")
            .bind(ctx.user_id)
            .fetch_optional(tx.tx_mut().as_mut())
            .await
            .map_err(|err| {
                tracing::error!(error = %err, user_id = %ctx.user_id, "create_stock_transaction: lỗi đọc actor");
                ApiError::database_unavailable()
            })?;
    let (actor_name, actor_employee_code) =
        actor_info.unwrap_or_else(|| ("Người dùng".to_string(), None));

    append_audit_log(
        &mut tx,
        &AuditRecordInput {
            module_code: "MOD-014".to_owned(),
            action: format!("INV_TX_{tx_type}"),
            is_high_risk: matches!(tx_type.as_str(), "DISCARD" | "ADJUST"),
            before_json: Some(serde_json::json!({
                "lot_id": lot.id,
                "lot_number": lot.lot_number,
                "qty_on_hand": lot.qty_on_hand,
                "open_date": lot.open_date,
                "open_expiry_date": lot.open_expiry_date,
            })),
            after_json: Some(serde_json::json!({
                "tx_id": inserted.0,
                "lot_id": lot.id,
                "lot_number": lot.lot_number,
                "tx_type": tx_type,
                "qty_delta": qty_delta,
                "balance_after": round2(inserted.1),
                "open_date": after_open_date,
                "open_expiry_date": after_open_expiry,
                "ref_code": ref_code,
                "recipient_name": recipient_name,
            })),
            reason: reason.clone(),
            ip_addr: extract_client_ip(&headers),
            created_at: Utc::now(),
        },
    )
    .await?;

    tx.commit().await?;

    let tx_dto = build_tx_dto(
        TxJoinedRow {
            id: inserted.0,
            tenant_id,
            lot_id: lot.id,
            lot_number: lot.lot_number,
            item_id: lot.item_id,
            sku_code: lot.sku_code,
            item_name: lot.item_name,
            item_unit: lot.item_unit,
            tx_type,
            qty_delta,
            balance_after: inserted.1,
            unit_price_snapshot: inserted.2,
            ref_code,
            actor_id: ctx.user_id,
            actor_name,
            actor_employee_code,
            reason,
            created_at: inserted.3,
        },
        show_financial,
    );

    Ok((
        StatusCode::CREATED,
        ApiResponse::ok(CreateStockTransactionResponse {
            transaction: tx_dto,
            lot_qty_on_hand: round2(after_qty),
            lot_open_date: after_open_date,
            lot_open_expiry_date: after_open_expiry,
        }),
    ))
}

// =============================================================================
// Helpers & Error mapping
// =============================================================================

async fn fetch_lot_joined(
    tx: &mut TenantTx<'_>,
    tenant_id: Uuid,
    lot_id: Uuid,
) -> Result<LotJoinedRow, ApiError> {
    sqlx::query_as(
        r#"
        SELECT l.id, l.tenant_id, l.item_id,
               i.sku_code, i.name AS item_name, i.category AS item_category,
               i.unit AS item_unit, i.is_iqc_material,
               i.expiry_warn_mode, i.expiry_warn_value,
               l.lot_number, l.mfg_date, l.expiry_date, l.open_date,
               l.open_vial_days, l.open_expiry_date,
               l.qty_on_hand::double precision AS qty_on_hand,
               l.unit_price::double precision AS unit_price,
               l.qc_status, l.validation_dossier_id,
               l.created_at, l.updated_at,
               NULL::bigint AS fefo_rank
        FROM public.inventory_lots l
        INNER JOIN public.inventory_items i
          ON i.tenant_id = l.tenant_id AND i.id = l.item_id
        WHERE l.tenant_id = $1 AND l.id = $2
        "#,
    )
    .bind(tenant_id)
    .bind(lot_id)
    .fetch_one(tx.tx_mut().as_mut())
    .await
    .map_err(|err| {
        tracing::error!(error = %err, %tenant_id, %lot_id, "mod014_inventory: lỗi đọc lại inventory_lot");
        ApiError::database_unavailable()
    })
}

fn build_lot_dto(
    r: LotJoinedRow,
    today: NaiveDate,
    show_financial: bool,
    pushed_qc_lots: Vec<PushedQcLotSummary>,
    evidence_files: Vec<LotEvidenceFileDto>,
    fefo_rank: Option<usize>,
) -> InventoryLotDto {
    let (eff_exp, days_left, exp_status) = compute_expiry_info(
        r.mfg_date,
        r.expiry_date,
        r.open_vial_days,
        r.open_expiry_date,
        &r.expiry_warn_mode,
        r.expiry_warn_value,
        today,
    );
    let can_export = r.qc_status == "ACCEPTED" && r.qty_on_hand > 0.0 && exp_status != "EXPIRED";
    let (unit_price, line_total_value) = if show_financial {
        let up = r.unit_price.map(round2);
        let total = up.map(|p| round2(p * r.qty_on_hand));
        (up, total)
    } else {
        (None, None)
    };

    InventoryLotDto {
        id: r.id,
        tenant_id: r.tenant_id,
        item_id: r.item_id,
        sku_code: r.sku_code,
        item_name: r.item_name,
        item_category: r.item_category,
        item_unit: r.item_unit,
        is_iqc_material: r.is_iqc_material,
        lot_number: r.lot_number,
        mfg_date: r.mfg_date,
        expiry_date: r.expiry_date,
        open_date: r.open_date,
        open_vial_days: r.open_vial_days,
        open_expiry_date: r.open_expiry_date,
        effective_expiry_date: eff_exp,
        days_until_expiry: days_left,
        expiry_status: exp_status,
        qty_on_hand: round2(r.qty_on_hand),
        qc_status: r.qc_status,
        can_export,
        fefo_rank,
        validation_dossier_id: r.validation_dossier_id,
        unit_price,
        line_total_value,
        pushed_qc_lots,
        evidence_files,
        created_at: r.created_at,
        updated_at: r.updated_at,
    }
}

fn build_tx_dto(r: TxJoinedRow, show_financial: bool) -> StockTransactionDto {
    let (unit_price_snapshot, tx_total_value) = if show_financial {
        let up = r.unit_price_snapshot.map(round2);
        let total = up.map(|p| round2(p * r.qty_delta.abs()));
        (up, total)
    } else {
        (None, None)
    };

    StockTransactionDto {
        id: r.id,
        tenant_id: r.tenant_id,
        lot_id: r.lot_id,
        lot_number: r.lot_number,
        item_id: r.item_id,
        sku_code: r.sku_code,
        item_name: r.item_name,
        item_unit: r.item_unit,
        tx_type: r.tx_type,
        qty_delta: round2(r.qty_delta),
        balance_after: round2(r.balance_after),
        unit_price_snapshot,
        tx_total_value,
        document_number: r.ref_code.clone(),
        ref_code: r.ref_code,
        actor_id: r.actor_id,
        actor_name: r.actor_name,
        actor_employee_code: r.actor_employee_code,
        reason: r.reason,
        created_at: r.created_at,
    }
}

fn validate_code(raw: &str, label: &str, max_len: usize) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > max_len {
        return Err(ApiError::validation(format!(
            "{label} không hợp lệ (độ dài 1..{max_len} ký tự)."
        )));
    }
    if trimmed.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(ApiError::validation(format!(
            "{label} không được chứa khoảng trắng hoặc ký tự điều khiển."
        )));
    }
    ensure_zero_pii_text(trimmed)?;
    Ok(trimmed.to_string())
}

fn validate_non_empty(raw: &str, label: &str, max_len: usize) -> Result<String, ApiError> {
    let trimmed = raw.trim();
    let count = trimmed.chars().count();
    if count == 0 || count > max_len {
        return Err(ApiError::validation(format!(
            "{label} không hợp lệ (độ dài 1..{max_len} ký tự)."
        )));
    }
    if trimmed.chars().any(|c| c.is_control() && c != '\n') {
        return Err(ApiError::validation(format!(
            "{label} chứa ký tự điều khiển không hợp lệ."
        )));
    }
    ensure_zero_pii_text(trimmed)?;
    Ok(trimmed.to_string())
}

fn normalize_optional_text(
    raw: Option<String>,
    max_len: usize,
    label: &str,
) -> Result<Option<String>, ApiError> {
    match raw {
        None => Ok(None),
        Some(v) => {
            let trimmed = v.trim();
            if trimmed.is_empty() {
                return Ok(None);
            }
            if trimmed.chars().count() > max_len {
                return Err(ApiError::validation(format!(
                    "{label} tối đa {max_len} ký tự."
                )));
            }
            if trimmed
                .chars()
                .any(|c| c.is_control() && c != '\n' && c != '\r')
            {
                return Err(ApiError::validation(format!(
                    "{label} chứa ký tự điều khiển không hợp lệ."
                )));
            }
            ensure_zero_pii_text(trimmed)?;
            Ok(Some(trimmed.to_string()))
        }
    }
}

fn validate_non_negative_qty(val: f64, label: &str) -> Result<f64, ApiError> {
    if !val.is_finite() || val < 0.0 {
        return Err(ApiError::validation(format!(
            "{label} phải là số không âm hợp lệ."
        )));
    }
    let rounded = round2(val);
    if rounded > MAX_QTY_NUMERIC_12_2 {
        return Err(ApiError::validation(format!(
            "{label} vượt quá giới hạn tối đa cho phép."
        )));
    }
    Ok(rounded)
}

fn validate_non_negative_price(val: f64, label: &str) -> Result<f64, ApiError> {
    if !val.is_finite() || val < 0.0 {
        return Err(ApiError::validation(format!(
            "{label} phải là số không âm hợp lệ."
        )));
    }
    let rounded = round2(val);
    if rounded > MAX_PRICE_NUMERIC_14_2 {
        return Err(ApiError::validation(format!(
            "{label} vượt quá giới hạn tối đa cho phép."
        )));
    }
    Ok(rounded)
}

fn validate_open_vial_days(days: i32) -> Result<(), ApiError> {
    if !(1..=3650).contains(&days) {
        return Err(ApiError::validation(
            "Hạn dùng sau mở nắp (số ngày) phải từ 1 đến 3650 ngày.",
        ));
    }
    Ok(())
}

fn normalize_category(raw: &str) -> Result<String, ApiError> {
    let up = raw.trim().to_ascii_uppercase();
    if ALLOWED_ITEM_CATEGORIES.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(ApiError::validation(
            "Nhóm vật tư/hóa chất không hợp lệ (chỉ hỗ trợ: REAGENT, CALIBRATOR, IQC_MATERIAL, CONSUMABLE, CHEMICAL, OTHER).",
        ))
    }
}

fn normalize_warn_mode(raw: &str) -> Result<String, ApiError> {
    let up = raw.trim().to_ascii_uppercase();
    if ALLOWED_WARN_MODES.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(ApiError::validation(
            "Chế độ cảnh báo cận hạn không hợp lệ (chỉ hỗ trợ: FIXED_DAYS, LIFESPAN_PCT).",
        ))
    }
}

fn validate_warn_value(mode: &str, value: i32) -> Result<(), ApiError> {
    if value < 0 {
        return Err(ApiError::validation("Giá trị cảnh báo cận hạn phải >= 0."));
    }
    if mode == "LIFESPAN_PCT" && !(1..=100).contains(&value) {
        return Err(ApiError::validation(
            "Chế độ cảnh báo theo phần trăm tuổi thọ (LIFESPAN_PCT) yêu cầu giá trị từ 1 đến 100 (%).",
        ));
    }
    if mode == "FIXED_DAYS" && value > 3650 {
        return Err(ApiError::validation(
            "Số ngày cảnh báo cận hạn tối đa 3650 ngày.",
        ));
    }
    Ok(())
}

fn normalize_qc_status(raw: &str) -> Result<String, ApiError> {
    let up = raw.trim().to_ascii_uppercase();
    if ALLOWED_QC_STATUSES.contains(&up.as_str()) {
        Ok(up)
    } else {
        Err(ApiError::validation(
            "Trạng thái nghiệm thu lô không hợp lệ (chỉ hỗ trợ: PENDING_ACCEPTANCE, ACCEPTED, QUARANTINED).",
        ))
    }
}

fn normalize_tx_type(raw: &str) -> Result<String, ApiError> {
    match raw.trim().to_ascii_uppercase().as_str() {
        "IMPORT" | "IN" => Ok("IMPORT".to_string()),
        "EXPORT" | "OUT" => Ok("EXPORT".to_string()),
        "OPEN_VIAL" => Ok("OPEN_VIAL".to_string()),
        "DISCARD" | "DISPOSE" => Ok("DISCARD".to_string()),
        "ADJUST" => Ok("ADJUST".to_string()),
        _ => Err(ApiError::validation(
            "Loại giao dịch kho không hợp lệ (chỉ hỗ trợ: IMPORT, EXPORT, OPEN_VIAL, DISCARD, ADJUST).",
        )),
    }
}

fn map_inventory_write_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        match db_err.code().as_deref() {
            Some("23505") => {
                return ApiError::conflict(
                    "Mã vật tư (SKU), cặp (Mặt hàng + Số lô) hoặc mức LOT QC đã tồn tại trong phòng xét nghiệm.",
                );
            }
            Some("42501") => return ApiError::forbidden(),
            Some("22003") => {
                return ApiError::validation("Giá trị số vượt quá giới hạn lưu trữ cơ sở dữ liệu.");
            }
            Some("23503") => {
                return ApiError::validation(
                    "Tham chiếu vật tư / lô hàng không tồn tại trong phạm vi phòng xét nghiệm.",
                );
            }
            Some("23514") => {
                return ApiError::validation(
                    "Dữ liệu kho không hợp lệ theo ràng buộc toàn vẹn cơ sở dữ liệu.",
                );
            }
            _ => {}
        }
    }
    tracing::error!(error = %err, "mod014_inventory: lỗi ghi CSDL");
    ApiError::database_unavailable()
}

fn map_tx_write_err(err: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(db_err) = &err {
        let code = db_err.code();
        let msg = db_err.message();
        match code.as_deref() {
            Some("P0001") => {
                if msg.contains("trang thai") || msg.contains("ACCEPTED") {
                    return ApiError::validation(
                        "Chặn xuất kho (2429-BYT): Lô hàng chưa được nghiệm thu ĐẠT (ACCEPTED) hoặc đang bị cách ly (QUARANTINED).",
                    );
                }
                if msg.contains("sau mo nap") {
                    return ApiError::validation(
                        "Chặn xuất kho FEFO: Lô hàng đã hết hạn sử dụng sau mở nắp (OPEN_VIAL).",
                    );
                }
                if msg.contains("het han su dung") {
                    return ApiError::validation(
                        "Chặn xuất kho FEFO: Lô hàng đã hết hạn sử dụng (HSD đóng nắp).",
                    );
                }
                if msg.contains("het ton kho") {
                    return ApiError::validation(
                        "Chặn mở nắp: Lô hàng đã hết tồn kho khả dụng (tồn = 0).",
                    );
                }
                if msg.contains("xuat am kho") {
                    return ApiError::validation(
                        "Chặn xuất âm kho: Số lượng yêu cầu vượt quá tồn kho khả dụng của lô.",
                    );
                }
                return ApiError::validation(msg.to_string());
            }
            Some("22023") => {
                return ApiError::validation(
                    "Số lượng giao dịch không đúng dấu quy định cho loại phiếu (IMPORT > 0, EXPORT/DISCARD < 0, OPEN_VIAL <= 0, ADJUST != 0).",
                );
            }
            Some("22003") => {
                return ApiError::validation(
                    "Số lượng hoặc đơn giá giao dịch vượt quá giới hạn lưu trữ cho phép.",
                );
            }
            Some("23503") => {
                return ApiError::not_found(
                    "Không tìm thấy lô kho thuộc phòng xét nghiệm hiện tại.",
                );
            }
            Some("23514") => {
                return ApiError::validation("Giao dịch kho vi phạm ràng buộc tồn kho không âm.");
            }
            Some("42501") => return ApiError::forbidden(),
            _ => {}
        }
    }
    tracing::error!(error = %err, "mod014_inventory: lỗi ghi giao dịch kho");
    ApiError::database_unavailable()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expiry_info_handles_fixed_days_lifespan_pct_and_open_vial() {
        let today = NaiveDate::from_ymd_opt(2026, 6, 1).unwrap();
        let mfg = NaiveDate::from_ymd_opt(2026, 1, 1).unwrap();
        let exp = NaiveDate::from_ymd_opt(2026, 12, 31).unwrap();

        // FIXED_DAYS = 30, còn > 200 ngày -> OK
        let (_, _, st) = compute_expiry_info(Some(mfg), exp, None, None, "FIXED_DAYS", 30, today);
        assert_eq!(st, "OK");

        // LIFESPAN_PCT = 20%, thiếu MFG, còn 25 ngày -> dùng fallback 30 ngày -> EXPIRING_SOON
        let exp_25 = NaiveDate::from_ymd_opt(2026, 6, 26).unwrap();
        let (_, _, st_no_mfg) =
            compute_expiry_info(None, exp_25, None, None, "LIFESPAN_PCT", 20, today);
        assert_eq!(st_no_mfg, "EXPIRING_SOON");

        // OPEN_VIAL 14 ngày, mới mở hôm nay (còn 14/14 ngày = 100%) -> KHÔNG báo cận hạn nhầm
        let open_exp = NaiveDate::from_ymd_opt(2026, 6, 15).unwrap();
        let (_, _, st_open_fresh) = compute_expiry_info(
            Some(mfg),
            exp,
            Some(14),
            Some(open_exp),
            "LIFESPAN_PCT",
            20,
            today,
        );
        assert_eq!(st_open_fresh, "OK");

        // Quá hạn mở nắp -> EXPIRED
        let past_open = NaiveDate::from_ymd_opt(2026, 5, 31).unwrap();
        let (eff, days, st_exp) = compute_expiry_info(
            Some(mfg),
            exp,
            Some(14),
            Some(past_open),
            "FIXED_DAYS",
            30,
            today,
        );
        assert_eq!(eff, past_open);
        assert_eq!(days, -1);
        assert_eq!(st_exp, "EXPIRED");
    }
}
