//! Operational records for XN.QTQL.020.
use super::*;
use chrono::{Datelike, Months};
use serde_json::{Value, json};

pub(super) fn router() -> Router<AppState> {
    Router::new()
        .route("/api/v1/inventory/workflow/{kind}", get(list).post(create))
        .route(
            "/api/v1/inventory/workflow/records/{id}/approve",
            post(approve),
        )
        .route("/api/v1/inventory/monthly-report", get(monthly_report))
        .route("/api/v1/inventory/warehouse-ledger", get(ledger))
}

#[derive(Clone, Copy, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
enum Kind {
    Receipt,
    Comparison,
    Preparation,
    Incident,
    Return,
}

impl Kind {
    fn as_str(self) -> &'static str {
        match self {
            Self::Receipt => "receipt",
            Self::Comparison => "comparison",
            Self::Preparation => "preparation",
            Self::Incident => "incident",
            Self::Return => "return",
        }
    }
}

#[derive(Serialize)]
struct Record {
    id: Uuid,
    kind: String,
    record_date: NaiveDate,
    source_id: Option<Uuid>,
    payload: Value,
    created_at: DateTime<Utc>,
    approved_by: Option<Uuid>,
    approved_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct NewRecord {
    record_date: NaiveDate,
    source_id: Option<Uuid>,
    payload: Value,
}

#[derive(Deserialize)]
struct RecordFilter {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    before: Option<DateTime<Utc>>,
    before_id: Option<Uuid>,
}

#[derive(Deserialize)]
struct Receipt {
    request_code: String,
    pharmacy_issue_code: String,
    inspector_name: String,
    deliverer_name: String,
    overall_passed: bool,
    lines: Vec<ReceiptLine>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum Transport {
    Cold,
    Ambient,
}

#[derive(Deserialize)]
struct ReceiptLine {
    item_id: Uuid,
    qty_requested: f64,
    qty_issued: f64,
    lot_number: String,
    expiry_date: NaiveDate,
    transport_temp_status: Transport,
    integrity_passed: bool,
    expiry_passed: bool,
    note: Option<String>,
}

#[derive(Deserialize)]
struct Comparison {
    new_lot_id: Uuid,
    old_lot_id: Uuid,
    equipment_id: Uuid,
    measurements: Vec<Measurement>,
    evaluator_name: String,
    conclusion: Option<String>,
}

#[derive(Deserialize)]
struct Measurement {
    parameter_name: String,
    unit: String,
    old_lot_result: f64,
    new_lot_result: f64,
    tea_pct: f64,
}

#[derive(Deserialize)]
struct Preparation {
    reagent_name: String,
    item_id: Option<Uuid>,
    formula_guide: String,
    volume_or_qty: String,
    prepared_by: String,
    checked_by: String,
    note: Option<String>,
}

#[derive(Deserialize)]
struct Incident {
    time: chrono::NaiveTime,
    council: Vec<CouncilMember>,
    lines: Vec<LotLine>,
    resolution: String,
    incident_type: IncidentType,
}

#[derive(Deserialize, Serialize)]
struct CouncilMember {
    name: String,
    position: String,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum IncidentType {
    Lost,
    Damaged,
    Broken,
    Expired,
}

#[derive(Deserialize)]
struct LotLine {
    lot_id: Uuid,
    qty: f64,
    note: Option<String>,
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
enum ReturnReason {
    FailedReceipt,
    Expired,
    Damaged,
    Other,
}

#[derive(Deserialize)]
struct Return {
    reason: ReturnReason,
    note: Option<String>,
    #[serde(default)]
    lines: Vec<LotLine>,
}

struct Item {
    sku_code: String,
    name: String,
    unit: String,
    country_of_origin: Option<String>,
    equipment_id: Option<Uuid>,
}

struct Lot {
    item_id: Uuid,
    lot_number: String,
    expiry_date: NaiveDate,
    qc_status: String,
    qty_on_hand: f64,
    open_expiry_date: Option<NaiveDate>,
    unit_price: Option<f64>,
}

impl<'r> FromRow<'r, PgRow> for Record {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            id: row.try_get("id")?,
            kind: row.try_get("kind")?,
            record_date: row.try_get("record_date")?,
            source_id: row.try_get("source_id")?,
            payload: row.try_get("payload")?,
            created_at: row.try_get("created_at")?,
            approved_by: row.try_get("approved_by")?,
            approved_at: row.try_get("approved_at")?,
        })
    }
}

impl<'r> FromRow<'r, PgRow> for Item {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            sku_code: row.try_get("sku_code")?,
            name: row.try_get("name")?,
            unit: row.try_get("unit")?,
            country_of_origin: row.try_get("country_of_origin")?,
            equipment_id: row.try_get("equipment_id")?,
        })
    }
}

impl<'r> FromRow<'r, PgRow> for Lot {
    fn from_row(row: &'r PgRow) -> Result<Self, sqlx::Error> {
        Ok(Self {
            item_id: row.try_get("item_id")?,
            lot_number: row.try_get("lot_number")?,
            expiry_date: row.try_get("expiry_date")?,
            qc_status: row.try_get("qc_status")?,
            qty_on_hand: row.try_get("qty_on_hand")?,
            open_expiry_date: row.try_get("open_expiry_date")?,
            unit_price: row.try_get("unit_price")?,
        })
    }
}

fn parse<T: serde::de::DeserializeOwned>(value: Value) -> Result<T, ApiError> {
    serde_json::from_value(value)
        .map_err(|_| ApiError::validation("Dữ liệu biểu mẫu không hợp lệ."))
}

fn db_error(error: sqlx::Error) -> ApiError {
    if let sqlx::Error::Database(err) = &error
        && err.code().as_deref() == Some("23505")
    {
        return ApiError::validation("Phiếu lĩnh hoặc phiếu trả liên kết đã tồn tại.");
    }
    tracing::error!(%error, "Inventory workflow database error");
    ApiError::database_unavailable()
}

fn quantity(qty: f64) -> Result<f64, ApiError> {
    validate_non_negative_qty(qty, "Số lượng")
}

fn note(value: Option<String>) -> Result<Option<String>, ApiError> {
    normalize_optional_text(value, 500, "Ghi chú")
}

fn check_count(len: usize, min: usize, max: usize) -> Result<(), ApiError> {
    if !(min..=max).contains(&len) {
        return Err(ApiError::validation(format!(
            "Vui lòng nhập từ {min} đến {max} dòng."
        )));
    }
    Ok(())
}

fn redacted(mut value: Value) -> Value {
    if let Some(lines) = value.get_mut("lines").and_then(Value::as_array_mut) {
        for line in lines {
            if let Some(fields) = line.as_object_mut() {
                fields.remove("unit_price");
                fields.remove("total_amount");
            }
        }
    }
    value
}

fn visible(mut record: Record, ctx: &TenantContext) -> Record {
    if !can_view_financial(ctx) {
        record.payload = redacted(record.payload);
    }
    record
}

async fn find_item(tx: &mut TenantTx<'_>, id: Uuid) -> Result<Item, ApiError> {
    sqlx::query_as(
        "SELECT sku_code, name, unit, country_of_origin, equipment_id
        FROM public.inventory_items WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(db_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy mặt hàng trong kho."))
}

async fn find_lot(tx: &mut TenantTx<'_>, id: Uuid) -> Result<Lot, ApiError> {
    sqlx::query_as(
        "SELECT item_id, lot_number, expiry_date, qc_status, open_expiry_date,
            qty_on_hand::float8, unit_price::float8 FROM public.inventory_lots
        WHERE tenant_id = $1 AND id = $2",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(db_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy lô trong kho."))
}

async fn receipt_payload(
    tx: &mut TenantTx<'_>,
    date: NaiveDate,
    receipt: Receipt,
) -> Result<Value, ApiError> {
    check_count(receipt.lines.len(), 1, 100)?;
    let mut lines = Vec::with_capacity(receipt.lines.len());
    let mut overall_passed = receipt.overall_passed;
    for line in receipt.lines {
        let item = find_item(tx, line.item_id).await?;
        let requested = quantity(line.qty_requested)?;
        let issued = quantity(line.qty_issued)?;
        if requested == 0.0 {
            return Err(ApiError::validation("Số lượng yêu cầu phải lớn hơn 0."));
        }
        let expiry_passed = line.expiry_passed && line.expiry_date >= date;
        overall_passed &= line.integrity_passed && expiry_passed && issued == requested;
        lines.push(json!({
            "item_id": line.item_id, "sku_code": item.sku_code, "item_name": item.name,
            "unit": item.unit, "qty_requested": requested, "qty_issued": issued,
            "lot_number": validate_non_empty(&line.lot_number, "Số lô", 100)?, "expiry_date": line.expiry_date,
            "transport_temp_status": line.transport_temp_status, "integrity_passed": line.integrity_passed,
            "expiry_passed": expiry_passed, "note": note(line.note)?
        }));
    }
    Ok(json!({
        "request_code": validate_non_empty(&receipt.request_code, "Số phiếu lĩnh", 64)?,
        "receipt_date": date,
        "pharmacy_issue_code": validate_non_empty(&receipt.pharmacy_issue_code, "Số phiếu Khoa Dược", 64)?,
        "inspector_name": validate_non_empty(&receipt.inspector_name, "Người kiểm tra", 150)?,
        "deliverer_name": validate_non_empty(&receipt.deliverer_name, "Người giao", 150)?,
        "overall_passed": overall_passed, "lines": lines,
    }))
}

fn evaluate_measurements(measurements: Vec<Measurement>) -> Result<Vec<Value>, ApiError> {
    check_count(measurements.len(), 3, 120)?;
    let mut groups = std::collections::BTreeMap::<(String, String), Vec<Measurement>>::new();
    for mut row in measurements {
        row.parameter_name = validate_non_empty(&row.parameter_name, "Thông số", 150)?;
        row.unit = validate_non_empty(&row.unit, "Đơn vị đo", 40)?;
        if !(0.0 < row.tea_pct && row.tea_pct <= 1000.0)
            || !row.old_lot_result.is_finite()
            || !row.new_lot_result.is_finite()
        {
            return Err(ApiError::validation("Kết quả đo hoặc TEa không hợp lệ."));
        }
        groups
            .entry((row.parameter_name.clone(), row.unit.clone()))
            .or_default()
            .push(row);
    }
    let mut result = Vec::new();
    for rows in groups.into_values() {
        check_count(rows.len(), 3, 120)?;
        let limit = rows[0].tea_pct * 0.5;
        if rows.iter().any(|row| row.tea_pct * 0.5 != limit) {
            return Err(ApiError::validation(
                "Các lần đo của cùng thông số phải có cùng TEa.",
            ));
        }
        let count = rows.len() as f64;
        let mean: f64 = rows.iter().map(|row| row.new_lot_result / count).sum();
        let squares: f64 = rows
            .iter()
            .map(|row| (row.new_lot_result - mean).powi(2))
            .sum();
        let cv = (squares / (count - 1.0)).sqrt() / mean * 100.0;
        if !cv.is_finite() || mean <= 0.0 {
            return Err(ApiError::validation(
                "Trung bình kết quả lô mới phải lớn hơn 0 và CV hữu hạn.",
            ));
        }
        for row in rows {
            result.push(json!({
                "parameter_name": row.parameter_name, "unit": row.unit,
                "old_lot_result": row.old_lot_result, "new_lot_result": row.new_lot_result,
                "tea_pct": row.tea_pct, "cv_lot_pct": cv, "tea_half_limit": limit, "passed": cv < limit,
            }));
        }
    }
    Ok(result)
}

async fn comparison_payload(
    tx: &mut TenantTx<'_>,
    comparison: Comparison,
) -> Result<Value, ApiError> {
    let new = find_lot(tx, comparison.new_lot_id).await?;
    let old = find_lot(tx, comparison.old_lot_id).await?;
    let today = vietnam_today();
    if comparison.new_lot_id == comparison.old_lot_id
        || new.item_id != old.item_id
        || old.qc_status != "ACCEPTED"
        || old.qty_on_hand <= 0.0
        || old.expiry_date < today
        || old.open_expiry_date.is_some_and(|date| date < today)
        || new.expiry_date < today
        || new.qc_status == "QUARANTINED"
    {
        return Err(ApiError::validation(
            "Chọn hai lô khác nhau của cùng mặt hàng. Lô cũ phải đang sử dụng được.",
        ));
    }
    let item = find_item(tx, new.item_id).await?;
    if item
        .equipment_id
        .is_some_and(|id| id != comparison.equipment_id)
    {
        return Err(ApiError::validation(
            "Thiết bị không khớp với danh mục hóa chất.",
        ));
    }
    let equipment_name: String = sqlx::query_scalar(
        "SELECT name FROM public.equipment WHERE tenant_id = $1 AND id = $2 AND NOT is_deleted",
    )
    .bind(tx.tenant_id())
    .bind(comparison.equipment_id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(db_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy thiết bị trong khoa."))?;
    let measurements = evaluate_measurements(comparison.measurements)?;
    let passed = measurements.iter().all(|row| row["passed"] == true);
    Ok(json!({
        "item_name": item.name, "equipment_id": comparison.equipment_id,
        "equipment_name": equipment_name, "new_lot_id": comparison.new_lot_id,
        "new_lot_number": new.lot_number, "new_expiry_date": new.expiry_date,
        "old_lot_id": comparison.old_lot_id, "old_lot_number": old.lot_number,
        "old_expiry_date": old.expiry_date, "measurements": measurements,
        "passed": passed, "conclusion": note(comparison.conclusion)?,
        "evaluator_name": validate_non_empty(&comparison.evaluator_name, "Người đánh giá", 150)?,
    }))
}

async fn preparation_payload(
    tx: &mut TenantTx<'_>,
    date: NaiveDate,
    preparation: Preparation,
) -> Result<Value, ApiError> {
    let reagent_name = match preparation.item_id {
        Some(id) => find_item(tx, id).await?.name,
        None => validate_non_empty(&preparation.reagent_name, "Tên hóa chất", 200)?,
    };
    Ok(json!({
        "prepared_date": date, "reagent_name": reagent_name, "item_id": preparation.item_id,
        "formula_guide": validate_non_empty(&preparation.formula_guide, "Công thức / hướng dẫn", 1500)?,
        "volume_or_qty": validate_non_empty(&preparation.volume_or_qty, "Thể tích / số lượng", 100)?,
        "prepared_by": validate_non_empty(&preparation.prepared_by, "Người pha", 150)?,
        "checked_by": validate_non_empty(&preparation.checked_by, "Người kiểm soát", 150)?,
        "note": note(preparation.note)?,
    }))
}

async fn lot_lines(tx: &mut TenantTx<'_>, entries: Vec<LotLine>) -> Result<Vec<Value>, ApiError> {
    check_count(entries.len(), 1, 100)?;
    let mut lines = Vec::with_capacity(entries.len());
    let mut ids = std::collections::HashSet::new();
    for line in entries {
        let qty = quantity(line.qty)?;
        if qty == 0.0 || !ids.insert(line.lot_id) {
            return Err(ApiError::validation(
                "Mỗi lô chỉ nhập một dòng với số lượng lớn hơn 0.",
            ));
        }
        let lot = find_lot(tx, line.lot_id).await?;
        if qty > lot.qty_on_hand {
            return Err(ApiError::validation("Số lượng vượt tồn kho của lô."));
        }
        let item = find_item(tx, lot.item_id).await?;
        lines.push(json!({
            "lot_id": line.lot_id, "item_id": lot.item_id, "sku_code": item.sku_code,
            "item_name": item.name, "unit": item.unit, "country_of_origin": item.country_of_origin,
            "lot_number": lot.lot_number, "expiry_date": lot.expiry_date,
            "qty": qty, "unit_price": lot.unit_price,
            "total_amount": lot.unit_price.map(|price| round2(qty * price)), "note": note(line.note)?,
        }));
    }
    Ok(lines)
}

async fn incident_payload(tx: &mut TenantTx<'_>, incident: Incident) -> Result<Value, ApiError> {
    check_count(incident.council.len(), 1, 5)?;
    let mut council = incident.council;
    for member in &mut council {
        member.name = validate_non_empty(&member.name, "Thành viên hội đồng", 150)?;
        member.position = validate_non_empty(&member.position, "Chức vụ", 100)?;
    }
    Ok(json!({
        "time": incident.time, "council": council, "incident_type": incident.incident_type,
        "resolution": validate_non_empty(&incident.resolution, "Biện pháp xử lý", 1000)?,
        "lines": lot_lines(tx, incident.lines).await?,
    }))
}

fn failed_receipt_line(line: &Value) -> bool {
    line["integrity_passed"] == false
        || line["expiry_passed"] == false
        || line["qty_requested"] != line["qty_issued"]
}

async fn return_payload(
    tx: &mut TenantTx<'_>,
    source: Option<Uuid>,
    data: Return,
) -> Result<Value, ApiError> {
    let lines = if let Some(id) = source {
        let record = find_record(tx, id).await?;
        let lines = record.payload["lines"]
            .as_array()
            .ok_or_else(|| ApiError::validation("Phiếu nguồn không có mặt hàng."))?;
        match record.kind.as_str() {
            "receipt"
                if record.payload["overall_passed"] == false
                    && matches!(data.reason, ReturnReason::FailedReceipt) =>
            {
                let has_failed_line = lines.iter().any(failed_receipt_line);
                lines
                    .iter()
                    .filter(|line| {
                        (!has_failed_line || failed_receipt_line(line))
                            && line["qty_issued"].as_f64().is_some_and(|qty| qty > 0.0)
                    })
                    .map(|line| {
                        let mut line = line.clone();
                        line["qty"] = line["qty_issued"].clone();
                        line
                    })
                    .collect()
            }
            "incident" if record.approved_at.is_some() => lines.clone(),
            _ => {
                return Err(ApiError::validation(
                    "Phiếu nguồn chưa đủ điều kiện lập phiếu trả.",
                ));
            }
        }
    } else {
        lot_lines(tx, data.lines).await?
    };
    check_count(lines.len(), 1, 100)?;
    Ok(json!({ "reason": data.reason, "note": note(data.note)?, "lines": lines }))
}

async fn find_record(tx: &mut TenantTx<'_>, id: Uuid) -> Result<Record, ApiError> {
    sqlx::query_as(
        "SELECT id, kind, record_date, source_id, payload, created_at, approved_by, approved_at FROM public.inventory_workflow_records WHERE tenant_id = $1 AND id = $2"
     ).bind(tx.tenant_id()).bind(id).fetch_optional(tx.tx_mut().as_mut()).await
    .map_err(db_error)?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy hồ sơ kho."))
}

async fn list(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(kind): Path<Kind>,
    Query(filter): Query<RecordFilter>,
) -> Result<ApiResponse<Vec<Record>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let records: Vec<Record> = sqlx::query_as(
        "SELECT id, kind, record_date, source_id, payload, created_at, approved_by, approved_at FROM public.inventory_workflow_records
         WHERE tenant_id = $1 AND kind = $2 AND ($3::date IS NULL OR record_date >= $3)
           AND ($4::date IS NULL OR record_date <= $4)
           AND ($5::timestamptz IS NULL OR created_at < $5 OR (created_at = $5 AND id < $6))
         ORDER BY created_at DESC, id DESC LIMIT 250"
     ).bind(tx.tenant_id()).bind(kind.as_str()).bind(filter.from).bind(filter.to)
      .bind(filter.before).bind(filter.before_id).fetch_all(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(
        records.into_iter().map(|row| visible(row, &ctx)).collect(),
    ))
}

async fn create(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(kind): Path<Kind>,
    headers: HeaderMap,
    Json(req): Json<NewRecord>,
) -> Result<(StatusCode, ApiResponse<Record>), ApiError> {
    require_write(&ctx)?;
    if !(1900..=9999).contains(&req.record_date.year())
        || (kind != Kind::Return && req.source_id.is_some())
    {
        return Err(ApiError::validation(
            "Ngày lập hoặc phiếu nguồn không hợp lệ.",
        ));
    }
    crate::routes::mod014_equipment::ensure_zero_pii_json(&req.payload)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let payload = match kind {
        Kind::Receipt => receipt_payload(&mut tx, req.record_date, parse(req.payload)?).await?,
        Kind::Comparison => comparison_payload(&mut tx, parse(req.payload)?).await?,
        Kind::Preparation => {
            preparation_payload(&mut tx, req.record_date, parse(req.payload)?).await?
        }
        Kind::Incident => incident_payload(&mut tx, parse(req.payload)?).await?,
        Kind::Return => return_payload(&mut tx, req.source_id, parse(req.payload)?).await?,
    };
    let record: Record = sqlx::query_as(
        "INSERT INTO public.inventory_workflow_records (tenant_id, kind, record_date, source_id, payload, created_by)
         VALUES ($1, $2, $3, $4, $5, $6) RETURNING id, kind, record_date, source_id, payload, created_at, approved_by, approved_at"
     ).bind(tx.tenant_id()).bind(kind.as_str()).bind(req.record_date).bind(req.source_id)
      .bind(payload).bind(ctx.user_id).fetch_one(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    write_audit(&mut tx, &headers, "CREATE", None, &record, None).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, ApiResponse::ok(visible(record, &ctx))))
}

#[derive(Deserialize)]
struct Approval {
    #[serde(default)]
    reduce_stock: bool,
}

async fn approve(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
    headers: HeaderMap,
    Json(req): Json<Approval>,
) -> Result<ApiResponse<Record>, ApiError> {
    require_write(&ctx)?;
    if !can_approve_lot(&ctx) {
        return Err(ApiError::forbidden());
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let before = find_record(&mut tx, id).await?;
    if before.approved_at.is_some() {
        return Ok(ApiResponse::ok(visible(before, &ctx)));
    }
    if !matches!(before.kind.as_str(), "comparison" | "incident")
        || (req.reduce_stock && before.kind != "incident")
    {
        return Err(ApiError::validation(
            "Hồ sơ này không hỗ trợ thao tác duyệt đã chọn.",
        ));
    }
    let approver_name: String =
        sqlx::query_scalar("SELECT full_name FROM public.users WHERE id = $1")
            .bind(ctx.user_id)
            .fetch_one(tx.tx_mut().as_mut())
            .await
            .map_err(db_error)?;
    let mut payload = before.payload.clone();
    payload["approver_name"] = json!(approver_name);
    if before.kind == "incident" {
        payload["stock_reduced"] = json!(req.reduce_stock);
    }
    // The conditional UPDATE claims this approval before any stock mutation.
    let after: Record = sqlx::query_as(
        "UPDATE public.inventory_workflow_records SET approved_by = $3, approved_at = now(), payload = $4
         WHERE tenant_id = $1 AND id = $2 AND approved_at IS NULL RETURNING id, kind, record_date, source_id, payload, created_at, approved_by, approved_at"
     ).bind(tx.tenant_id()).bind(id).bind(ctx.user_id).bind(payload)
      .fetch_optional(tx.tx_mut().as_mut()).await.map_err(db_error)?
      .ok_or_else(|| ApiError::validation("Hồ sơ vừa được duyệt. Vui lòng tải lại."))?;
    let stock_changes = if req.reduce_stock {
        Some(discard_incident_stock(&mut tx, &ctx, &after).await?)
    } else {
        None
    };
    write_audit(
        &mut tx,
        &headers,
        "APPROVE",
        Some(&before),
        &after,
        stock_changes,
    )
    .await?;
    tx.commit().await?;
    Ok(ApiResponse::ok(visible(after, &ctx)))
}

async fn discard_incident_stock(
    tx: &mut TenantTx<'_>,
    ctx: &TenantContext,
    record: &Record,
) -> Result<Vec<Value>, ApiError> {
    let mut lines: Vec<LotLine> = parse(record.payload["lines"].clone())?;
    // Sort lot locks across incidents to avoid deadlocks.
    lines.sort_by_key(|line| line.lot_id);
    let mut stock_changes = Vec::with_capacity(lines.len());
    for line in lines {
        let (transaction_id, balance): (Uuid, f64) = sqlx::query_as(
            "INSERT INTO public.inv_stock_transactions (tenant_id, lot_id, tx_type, qty_delta, actor_id, ref_code, reason)
             VALUES ($1, $2, 'DISCARD', $3::numeric, $4, $5, $6)
             RETURNING id, balance_after::float8",
        ).bind(tx.tenant_id()).bind(line.lot_id).bind(format!("{:.2}", -line.qty))
         .bind(ctx.user_id).bind(record.id.to_string()).bind(record.payload["resolution"].as_str())
         .fetch_one(tx.tx_mut().as_mut()).await.map_err(map_tx_write_err)?;
        stock_changes.push(json!({
            "transaction_id": transaction_id, "lot_id": line.lot_id,
            "before": round2(balance + line.qty), "after": balance,
        }));
    }
    Ok(stock_changes)
}

async fn write_audit(
    tx: &mut TenantTx<'_>,
    headers: &HeaderMap,
    action: &str,
    before: Option<&Record>,
    after: &Record,
    stock_changes: Option<Vec<Value>>,
) -> Result<(), ApiError> {
    fn safe_record(record: &Record) -> Value {
        json!({
            "id": record.id, "kind": record.kind, "source_id": record.source_id,
            "record_date": record.record_date, "payload": redacted(record.payload.clone()),
            "approved_by": record.approved_by, "approved_at": record.approved_at,
        })
    }
    let mut after_json = safe_record(after);
    let is_high_risk = stock_changes.is_some();
    if let Some(changes) = stock_changes {
        after_json["stock_changes"] = json!(changes);
    }
    append_audit_log(
        tx,
        &AuditRecordInput {
            module_code: "MOD-014".to_owned(),
            action: format!("INV_{}_{}", after.kind.to_uppercase(), action),
            is_high_risk,
            before_json: before.map(safe_record),
            after_json: Some(after_json),
            reason: None,
            ip_addr: extract_client_ip(headers),
            created_at: Utc::now(),
        },
    )
    .await?;
    Ok(())
}

#[derive(Deserialize)]
struct MonthQuery {
    year: i32,
    month: u32,
}

async fn monthly_report(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<MonthQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let start = NaiveDate::from_ymd_opt(query.year, query.month, 1)
        .filter(|date| (1900..9999).contains(&date.year()))
        .ok_or_else(|| ApiError::validation("Tháng hoặc năm không hợp lệ."))?;
    let end = start + Months::new(1);
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let rows = sqlx::query_scalar(
        r#"
        WITH bounds AS (
            SELECT $2::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh' AS first_day,
                   $3::timestamp AT TIME ZONE 'Asia/Ho_Chi_Minh' AS next_month
        ), lots AS (
            SELECT l.item_id,
                   CASE WHEN l.created_at < b.first_day THEN l.qty_on_hand - coalesce(sum(t.qty_delta), 0) ELSE 0 END
                       + coalesce(sum(t.qty_delta) FILTER (WHERE t.created_at < b.first_day), 0) AS opening,
                   CASE WHEN l.created_at >= b.first_day THEN l.qty_on_hand - coalesce(sum(t.qty_delta), 0) ELSE 0 END
                       + coalesce(sum(t.qty_delta) FILTER (WHERE t.created_at >= b.first_day AND t.created_at < b.next_month
                           AND (t.tx_type = 'IMPORT' OR (t.tx_type = 'ADJUST' AND t.qty_delta > 0))), 0) AS received,
                   -coalesce(sum(t.qty_delta) FILTER (WHERE t.created_at >= b.first_day AND t.created_at < b.next_month
                       AND t.tx_type IN ('EXPORT', 'OPEN_VIAL')), 0) AS used,
                   -coalesce(sum(t.qty_delta) FILTER (WHERE t.created_at >= b.first_day AND t.created_at < b.next_month
                       AND (t.tx_type = 'DISCARD' OR (t.tx_type = 'ADJUST' AND t.qty_delta < 0))), 0) AS discarded,
                   sum(-t.qty_delta * t.unit_price_snapshot) FILTER (WHERE t.created_at >= b.first_day
                       AND t.created_at < b.next_month AND t.tx_type IN ('EXPORT', 'OPEN_VIAL') AND t.qty_delta < 0) AS total_amount,
                   coalesce(bool_or(t.unit_price_snapshot IS NULL) FILTER (WHERE t.created_at >= b.first_day
                       AND t.created_at < b.next_month AND t.tx_type IN ('EXPORT', 'OPEN_VIAL') AND t.qty_delta < 0), false)
                       AS incomplete_price
            FROM public.inventory_lots l CROSS JOIN bounds b
            LEFT JOIN public.inv_stock_transactions t ON t.tenant_id = l.tenant_id AND t.lot_id = l.id
            WHERE l.tenant_id = $1 AND l.created_at < b.next_month
            GROUP BY l.id, b.first_day
        ), totals AS (
            SELECT item_id, sum(opening) AS opening, sum(received) AS received,
                   sum(used) AS used, sum(discarded) AS discarded,
                   CASE WHEN NOT bool_or(incomplete_price) THEN round(sum(total_amount), 2) END AS total_amount
            FROM lots GROUP BY item_id
        ), report AS (
            SELECT i.id AS item_id, i.name AS item_name, i.unit,
                   coalesce(i.warehouse_group, CASE
                       WHEN i.category IN ('REAGENT', 'CHEMICAL') THEN 'HOA_CHAT_XN'
                       WHEN i.category IN ('CALIBRATOR', 'IQC_MATERIAL') THEN 'SINH_PHAM'
                       ELSE 'VTTH' END) AS warehouse_group,
                   r.opening, r.received, r.opening + r.received AS total_received, r.used, r.discarded,
                   CASE WHEN $4 AND r.used > 0 THEN round(r.total_amount / r.used, 2) END AS unit_price,
                   CASE WHEN $4 THEN r.total_amount END AS total_amount,
                   r.opening + r.received - r.used - r.discarded AS closing,
                   greatest(r.used - (r.opening + r.received - r.used - r.discarded), 0) AS forecast
            FROM totals r JOIN public.inventory_items i ON i.tenant_id = $1 AND i.id = r.item_id
            WHERE r.opening <> 0 OR r.received <> 0 OR r.used <> 0 OR r.discarded <> 0
        )
        SELECT CASE WHEN $4 THEN to_jsonb(report) ELSE to_jsonb(report) - 'unit_price' - 'total_amount' END
        FROM report ORDER BY warehouse_group, item_name, item_id
        "#,
    )
    .bind(tx.tenant_id()).bind(start.and_time(chrono::NaiveTime::MIN))
    .bind(end.and_time(chrono::NaiveTime::MIN)).bind(can_view_financial(&ctx))
    .fetch_all(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    tx.commit().await?;
    Ok(ApiResponse::ok(rows))
}

#[derive(Deserialize)]
struct LedgerQuery {
    from: Option<NaiveDate>,
    to: Option<NaiveDate>,
    item_id: Option<Uuid>,
    register: Option<u8>,
}

async fn ledger(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Query(query): Query<LedgerQuery>,
) -> Result<ApiResponse<Vec<Value>>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let valid = match (query.register, query.from, query.to) {
        (None, None, None) => query.item_id.is_some(),
        (Some(3 | 4), Some(from), Some(to)) => from <= to && (to - from).num_days() <= 366,
        _ => false,
    };
    if !valid {
        return Err(ApiError::validation(
            "Chọn mặt hàng hoặc khoảng ngày hợp lệ tối đa 366 ngày.",
        ));
    }
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_mod014_enabled(&mut tx, &ctx).await?;
    let rows: Vec<Value> = sqlx::query_scalar(
        r#"
        WITH opening AS (
            SELECT l.item_id, l.created_at, l.qty_on_hand - coalesce(sum(t.qty_delta), 0) AS qty
            FROM public.inventory_lots l
            LEFT JOIN public.inv_stock_transactions t ON t.tenant_id = l.tenant_id AND t.lot_id = l.id
            WHERE l.tenant_id = $1 AND $5::smallint IS NULL AND l.item_id = $2
            GROUP BY l.id
        ), entries AS (
            SELECT t.id, t.created_at, t.document_number, t.reason, t.recipient_name, t.tx_type, t.qty_delta,
                   t.balance_after * sign(t.qty_delta) AS balance_order,
                   l.lot_number, l.expiry_date, l.open_date, l.open_expiry_date,
                   coalesce(l.open_date <= (t.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date
                       AND t.created_at >= coalesce(
                           min(t.created_at) FILTER (WHERE t.tx_type = 'OPEN_VIAL'
                               AND (t.created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date = l.open_date)
                               OVER (PARTITION BY l.id), '-infinity'::timestamptz), false) AS opened_at_transaction,
                   i.name AS item_name, i.sku_code, i.unit, i.manufacturer, i.country_of_origin,
                   e.name AS equipment_name, u.full_name AS actor_name,
                   CASE WHEN $6 THEN t.unit_price_snapshot END AS unit_price,
                   CASE WHEN $6 THEN abs(t.qty_delta) * t.unit_price_snapshot END AS total_amount,
                   CASE WHEN $5::smallint IS NULL THEN
                       sum(t.qty_delta) OVER (PARTITION BY i.id ORDER BY t.created_at, t.balance_after * sign(t.qty_delta), t.id)
                       + coalesce((SELECT sum(o.qty) FROM opening o WHERE o.item_id = i.id AND o.created_at <= t.created_at), 0)
                   END AS item_balance,
                   coalesce(i.warehouse_group, CASE
                       WHEN i.category IN ('REAGENT', 'CHEMICAL') THEN 'HOA_CHAT_XN'
                       WHEN i.category IN ('CALIBRATOR', 'IQC_MATERIAL') THEN 'SINH_PHAM'
                       ELSE 'VTTH' END) AS warehouse_group
            FROM public.inv_stock_transactions t
            JOIN public.inventory_lots l ON l.tenant_id = t.tenant_id AND l.id = t.lot_id
            JOIN public.inventory_items i ON i.tenant_id = l.tenant_id AND i.id = l.item_id
            LEFT JOIN public.equipment e ON e.tenant_id = i.tenant_id AND e.id = i.equipment_id
            LEFT JOIN public.users u ON u.id = t.actor_id
            WHERE t.tenant_id = $1 AND ($2::uuid IS NULL OR i.id = $2)
        )
        SELECT to_jsonb(entries) - 'balance_order' - CASE WHEN $6 THEN ARRAY[]::text[] ELSE ARRAY['unit_price', 'total_amount'] END
        FROM entries
        WHERE ($3::date IS NULL OR (created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date >= $3)
          AND ($4::date IS NULL OR (created_at AT TIME ZONE 'Asia/Ho_Chi_Minh')::date <= $4)
          AND ($5::smallint IS NULL
            OR ($5 = 3 AND warehouse_group <> 'VTTH' AND tx_type IN ('EXPORT', 'OPEN_VIAL'))
            OR ($5 = 4 AND warehouse_group = 'VTTH' AND tx_type = 'EXPORT'))
        ORDER BY created_at, balance_order, id LIMIT 10001
        "#,
    ).bind(tx.tenant_id()).bind(query.item_id).bind(query.from).bind(query.to)
     .bind(query.register.map(i16::from)).bind(can_view_financial(&ctx))
     .fetch_all(tx.tx_mut().as_mut()).await.map_err(db_error)?;
    tx.commit().await?;
    if rows.len() > 10_000 {
        return Err(ApiError::validation(
            "Sổ vượt 10.000 dòng. Vui lòng chọn khoảng ngày ngắn hơn.",
        ));
    }
    Ok(ApiResponse::ok(rows))
}
