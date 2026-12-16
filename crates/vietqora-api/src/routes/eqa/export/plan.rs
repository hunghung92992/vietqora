//! Kế hoạch thực hiện ngoại kiểm năm (`KH.XN`, `.docx` A4).
use super::super::{ensure_eqa_enabled, map_db};
use super::docx::{doc, p, response, table};
use crate::{
    routes::mod014_equipment::{can_view_financial, ensure_lab_read_access},
    state::AppState,
};
use axum::{
    Extension, Router,
    body::Body,
    extract::{Path, State},
    http::Response,
};
use serde_json::Value;
use sqlx::Row;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};
#[cfg(test)]
use vietqora_domain::{PermissionFlag, RoleCode};
const CALC_OVERFLOW: &str = "Kinh phí kế hoạch EQA vượt giới hạn tính toán.";
struct PlanLine {
    name: String,
    standard: String,
    reagent: String,
    frequency: String,
    qty: i64,
    price: i64,
}
fn text(v: &Value, keys: &[&str]) -> String {
    keys.iter()
        .find_map(|k| v.get(*k).and_then(Value::as_str))
        .unwrap_or_default()
        .trim()
        .to_owned()
}
fn cents(v: Option<&Value>) -> Result<i64, ApiError> {
    let Some(number) = v.and_then(Value::as_f64) else {
        return Ok(0);
    };
    if !number.is_finite() || number < 0.0 {
        return Ok(0);
    }
    let rounded = (number * 100.0).round();
    if !rounded.is_finite() || rounded >= i64::MAX as f64 {
        return Err(ApiError::validation(CALC_OVERFLOW));
    }
    Ok(rounded as i64)
}
fn quantity(v: Option<&Value>) -> Result<i64, ApiError> {
    let Some(value) = v else { return Ok(0) };
    if let Some(number) = value.as_i64() {
        return Ok(number.max(0));
    }
    let Some(number) = value.as_f64() else {
        return Err(ApiError::validation("Số lượng kế hoạch không hợp lệ."));
    };
    if !number.is_finite() {
        return Err(ApiError::validation("Số lượng kế hoạch không hợp lệ."));
    }
    if number < 0.0 {
        return Ok(0);
    }
    let rounded = number.round();
    if rounded >= i64::MAX as f64 {
        return Err(ApiError::validation("Số lượng kế hoạch vượt giới hạn."));
    }
    Ok(rounded as i64)
}
fn money(c: i64) -> String {
    format!("{}.{:02}", c / 100, c.rem_euclid(100))
}
fn financial_value(show: bool, value: String) -> String {
    if show { value } else { "-".to_owned() }
}
fn amount(line: &PlanLine) -> Result<i64, ApiError> {
    line.qty
        .checked_mul(line.price)
        .ok_or_else(|| ApiError::validation(CALC_OVERFLOW))
}
fn plan_lines(meta: &Value, fallback: &str) -> Result<Vec<PlanLine>, ApiError> {
    let arr = meta
        .get("items")
        .or_else(|| meta.get("indicators"))
        .or_else(|| meta.get("planned_indicators"))
        .and_then(Value::as_array);
    let values: Vec<&Value> = arr.map_or_else(|| vec![meta], |a| a.iter().collect());
    values
        .into_iter()
        .map(|v| {
            let name = text(v, &["name", "test_name", "analyte"]);
            Ok(PlanLine {
                name: if name.is_empty() {
                    fallback.to_owned()
                } else {
                    name
                },
                standard: text(v, &["standard", "unit_standard", "provider"]),
                reagent: text(v, &["reagent", "sample_reagent", "material"]),
                frequency: text(v, &["frequency", "participation_frequency"]),
                qty: quantity(
                    v.get("annual_quantity")
                        .or_else(|| v.get("quantity_per_year"))
                        .or_else(|| v.get("quantity")),
                )?,
                price: cents(v.get("unit_price").or_else(|| v.get("price")))?,
            })
        })
        .collect()
}
async fn tenant(tx: &mut TenantTx<'_>) -> Result<(String, String), ApiError> {
    let row = sqlx::query("SELECT name,organization_name FROM public.tenants WHERE id=$1")
        .bind(tx.tenant_id())
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "plan tenant"))?;
    let name: String = row.try_get("name").map_err(|e| map_db(e, "tenant name"))?;
    let org: Option<String> = row
        .try_get("organization_name")
        .map_err(|e| map_db(e, "tenant organization"))?;
    Ok((
        org.filter(|v| !v.trim().is_empty()).unwrap_or(name),
        "Khoa Xét nghiệm".to_owned(),
    ))
}
pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/eqa/plans/{year}/export/docx",
        axum::routing::get(handler),
    )
}
async fn handler(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(year): Path<i16>,
) -> Result<Response<Body>, ApiError> {
    if !(2000..=2100).contains(&year) {
        return Err(ApiError::validation(
            "Năm kế hoạch (year) phải nằm trong khoảng 2000..=2100.",
        ));
    }
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let (org, dept) = tenant(&mut tx).await?;
    let show_financial = can_view_financial(&ctx);
    let rows = sqlx::query("SELECT program_name,provider_name,plan_meta_json FROM public.eqa_programs WHERE tenant_id=$1 AND cycle_year=$2 AND is_active ORDER BY program_name").bind(tx.tenant_id()).bind(year).fetch_all(tx.tx_mut().as_mut()).await.map_err(|e| map_db(e, "annual plan"))?;
    let mut lines = Vec::new();
    let mut fee = 0i64;
    for row in rows {
        let program: String = row
            .try_get("program_name")
            .map_err(|e| map_db(e, "plan program"))?;
        let provider: String = row
            .try_get("provider_name")
            .map_err(|e| map_db(e, "plan provider"))?;
        let meta: Value = row
            .try_get("plan_meta_json")
            .map_err(|e| map_db(e, "plan metadata"))?;
        for mut line in plan_lines(&meta, &program)? {
            if line.standard.is_empty() {
                line.standard = provider.clone();
            }
            lines.push(line);
        }
        fee = fee
            .checked_add(cents(
                meta.get("participation_fee").or_else(|| meta.get("fee")),
            )?)
            .ok_or_else(|| ApiError::validation(CALC_OVERFLOW))?;
    }
    let mut body = p("CỘNG HÒA XÃ HỘI CHỦ NGHĨA VIỆT NAM", true);
    body.push_str(&p(&org, true));
    body.push_str(&p(&dept, true));
    body.push_str(&p(
        &format!("Số: ....../KH.XN · KẾ HOẠCH Thực hiện ngoại kiểm {year}"),
        true,
    ));
    body.push_str(&p(
        "1. Các chỉ tiêu dự kiến tham gia, đơn vị kiểm chuẩn, hóa chất/sinh phẩm mẫu",
        true,
    ));
    for line in &lines {
        body.push_str(&p(
            &format!(
                "- {} · Đơn vị kiểm chuẩn: {} · Hóa chất/sinh phẩm mẫu: {}",
                line.name, line.standard, line.reagent
            ),
            false,
        ));
    }
    body.push_str(&p("2. Kinh phí dự kiến", true));
    let mut rows = vec![vec![
        "STT".into(),
        "Ngoại kiểm".into(),
        "Tần suất".into(),
        "Số lượng sử dụng (hộp)/năm".into(),
        "Đơn giá dự kiến".into(),
        "Thành tiền dự kiến".into(),
    ]];
    let mut total = fee;
    for (i, line) in lines.iter().enumerate() {
        let amount = amount(line)?;
        total = total
            .checked_add(amount)
            .ok_or_else(|| ApiError::validation(CALC_OVERFLOW))?;
        rows.push(vec![
            (i + 1).to_string(),
            line.name.clone(),
            line.frequency.clone(),
            line.qty.to_string(),
            financial_value(show_financial, money(line.price)),
            financial_value(show_financial, money(amount)),
        ]);
    }
    rows.push(vec![
        String::new(),
        "Phí tham gia".into(),
        String::new(),
        String::new(),
        financial_value(show_financial, money(fee)),
        financial_value(show_financial, money(fee)),
    ]);
    rows.push(vec![
        String::new(),
        "Tổng".into(),
        String::new(),
        String::new(),
        String::new(),
        financial_value(show_financial, money(total)),
    ]);
    body.push_str(&table(&rows));
    body.push_str(&p(
        "3. Người thực hiện: Theo phân công của Khoa Xét nghiệm.",
        true,
    ));
    body.push_str(&p(
        "4. Thời gian thực hiện: Theo lịch của từng chương trình; nơi lưu: hồ sơ EQA của đơn vị.",
        true,
    ));
    body.push_str(&p(
        "THỦ TRƯỞNG ĐƠN VỊ                                      TRƯỞNG KHOA",
        true,
    ));
    body.push_str(&p(
        "(Ký, ghi rõ họ tên)                                      (Ký, ghi rõ họ tên)",
        false,
    ));
    tx.commit().await?;
    response(&format!("ke-hoach-ngoai-kiem-{year}.docx"), doc(body)?)
}
#[cfg(test)]
mod tests {
    use super::*;
    fn context(role: RoleCode, flags: Vec<PermissionFlag>) -> TenantContext {
        TenantContext {
            tenant_id: uuid::Uuid::nil(),
            user_id: uuid::Uuid::nil(),
            role,
            lab_status: vietqora_domain::LabStatus::Active,
            is_active: true,
            permission_flags: flags,
            scoped_permissions: Default::default(),
            super_session_id: None,
        }
    }
    #[test]
    fn negative_quantity_is_clamped_and_overflow_is_rejected() {
        assert_eq!(
            quantity(Some(&serde_json::json!(-1))).expect("negative quantity is clamped"),
            0
        );
        let line = PlanLine {
            name: String::new(),
            standard: String::new(),
            reagent: String::new(),
            frequency: String::new(),
            qty: 2,
            price: i64::MAX,
        };
        let error = amount(&line).expect_err("multiplication must reject overflow");
        assert_eq!(error.detail, CALC_OVERFLOW);
    }
    #[test]
    fn financial_columns_follow_mod014_visibility() {
        let flag = PermissionFlag::ViewInventoryFinancial;
        assert!(!can_view_financial(&context(RoleCode::Viewer, vec![flag])));
        assert!(!can_view_financial(&context(RoleCode::LabStaff, vec![])));
        assert!(can_view_financial(&context(RoleCode::LabAdmin, Vec::new())));
        assert_eq!(financial_value(false, "850000.00".to_owned()), "-");
        assert_eq!(financial_value(true, "850000.00".to_owned()), "850000.00");
    }
}
