//! Phiếu xem xét kết quả ngoại kiểm `XN.QTQL.016-BM.01` (`.docx` A4).
use axum::{
    Extension, Router,
    body::Body,
    extract::{Path, State},
    http::Response,
};
use chrono::{Duration, NaiveDate, Utc};
use sqlx::Row;
use uuid::Uuid;
use vietqora_db::TenantTx;
use vietqora_domain::{ApiError, TenantContext};

use super::super::{VOID, ensure_eqa_enabled, format_assignee_label, map_db};
use super::docx::{doc, p, response, table};
use crate::{routes::mod014_equipment::ensure_lab_read_access, state::AppState};

fn date(v: Option<NaiveDate>) -> String {
    v.map(|d| d.format("%d/%m/%Y").to_string())
        .unwrap_or_default()
}
fn num(v: Option<f64>) -> String {
    v.filter(|x| x.is_finite())
        .map(|x| {
            format!("{x:.4}")
                .trim_end_matches('0')
                .trim_end_matches('.')
                .to_owned()
        })
        .unwrap_or_default()
}
fn verdict(v: Option<&str>) -> &'static str {
    match v.unwrap_or("") {
        "PASS" | "ACCEPT" | "OK" => "Phù hợp",
        "FAIL" | "REJECT" => "Không phù hợp",
        "WARNING" => "Cảnh báo",
        _ => "Chưa đánh giá",
    }
}
fn vietnam_today() -> NaiveDate {
    (Utc::now() + Duration::hours(7)).date_naive()
}
async fn tenant(tx: &mut TenantTx<'_>) -> Result<(String, String), ApiError> {
    let r = sqlx::query("SELECT name,organization_name FROM public.tenants WHERE id=$1")
        .bind(tx.tenant_id())
        .fetch_one(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "review tenant"))?;
    let name: String = r.try_get("name").map_err(|e| map_db(e, "tenant name"))?;
    let org: Option<String> = r
        .try_get("organization_name")
        .map_err(|e| map_db(e, "tenant organization"))?;
    Ok((
        org.filter(|v| !v.trim().is_empty()).unwrap_or(name),
        "Khoa Xét nghiệm".to_owned(),
    ))
}

pub fn router() -> Router<AppState> {
    Router::new().route(
        "/api/v1/eqa/rounds/{id}/export/review-docx",
        axum::routing::get(handler),
    )
}

async fn handler(
    State(state): State<AppState>,
    Extension(ctx): Extension<TenantContext>,
    Path(id): Path<Uuid>,
) -> Result<Response<Body>, ApiError> {
    ensure_lab_read_access(&ctx)?;
    let mut tx = TenantTx::begin(&state.db, &ctx).await?;
    ensure_eqa_enabled(&mut tx, &ctx).await?;
    let (org, dept) = tenant(&mut tx).await?;
    let r = sqlx::query(
        r#"
        SELECT r.program_name, r.round_code, r.phase,
               r.received_date, r.analyzed_date, r.report_received_date,
               u.full_name AS assigned_to_name, u.employee_code AS assigned_to_code
        FROM public.eqa_rounds r
        LEFT JOIN public.users u
          ON u.tenant_id = r.tenant_id AND u.id = r.assigned_to
        WHERE r.tenant_id = $1 AND r.id = $2
        "#,
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_optional(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "review round"))?
    .ok_or_else(|| ApiError::not_found("Không tìm thấy đợt EQA."))?;
    let phase: String = r.try_get("phase").map_err(|e| map_db(e, "phase"))?;
    if phase == VOID {
        return Err(ApiError::conflict(
            "Không thể xuất phiếu xem xét cho đợt EQA đã VOID.",
        ));
    }
    let program: String = r
        .try_get("program_name")
        .map_err(|e| map_db(e, "program"))?;
    let code: String = r.try_get("round_code").map_err(|e| map_db(e, "code"))?;
    let assignee_name: Option<String> = r
        .try_get("assigned_to_name")
        .map_err(|e| map_db(e, "review assignee name"))?;
    let assignee_code: Option<String> = r
        .try_get("assigned_to_code")
        .map_err(|e| map_db(e, "review assignee code"))?;
    let performer = format_assignee_label(assignee_name.as_deref(), assignee_code.as_deref())
        .unwrap_or_else(|| "Chưa phân công".to_owned());
    let dates = (
        r.try_get("received_date").ok(),
        r.try_get("analyzed_date").ok(),
        r.try_get("report_received_date").ok(),
    );
    let machines: Vec<String> = sqlx::query_scalar(
        "SELECT DISTINCT COALESCE(e.name,e.code) FROM public.eqa_results r JOIN public.equipment e ON e.tenant_id=r.tenant_id AND e.id=r.equipment_id WHERE r.tenant_id=$1 AND r.round_id=$2 ORDER BY 1",
    )
    .bind(tx.tenant_id())
    .bind(id)
    .fetch_all(tx.tx_mut().as_mut())
    .await
    .map_err(|e| map_db(e, "review machines"))?;
    let rows = sqlx::query("SELECT COALESCE(tc.name,tc.code),r.sample_code,r.lab_value,r.assigned_value,r.peer_mean,r.z_score,r.sdi,r.qualitative_reported,r.verdict,r.unit FROM public.eqa_results r JOIN public.test_catalogs tc ON tc.tenant_id=r.tenant_id AND tc.id=r.test_id WHERE r.tenant_id=$1 AND r.round_id=$2 ORDER BY r.sample_code,tc.name,r.created_at")
        .bind(tx.tenant_id())
        .bind(id)
        .fetch_all(tx.tx_mut().as_mut())
        .await
        .map_err(|e| map_db(e, "review results"))?;

    let mut body = p("PHIẾU XEM XÉT KẾT QUẢ NGOẠI KIỂM (EQAS)", true);
    body.push_str(&p(&format!("{org} · {dept}"), false));
    body.push_str(&p(
        "Phiếu xem xét kết quả ngoại kiểm · XN.QTQL.016-BM.01",
        true,
    ));
    body.push_str(&p(
        &format!("Chương trình: {program} · Chu kỳ ngoại kiểm: {code}"),
        false,
    ));
    body.push_str(&p(
        &format!(
            "Máy xét nghiệm: {}",
            if machines.is_empty() {
                "—".to_owned()
            } else {
                machines.join(", ")
            }
        ),
        false,
    ));
    body.push_str(&p(&format!("Người thực hiện: {performer}"), false));
    body.push_str(&p(
        &format!(
            "Ngày nhận mẫu: {}    Ngày thực hiện XN: {}    Ngày nhận báo cáo: {}",
            date(dates.0),
            date(dates.1),
            date(dates.2)
        ),
        false,
    ));
    let mut t = vec![vec![
        "Chỉ tiêu".into(),
        "Kết quả đơn vị".into(),
        "Giá trị ấn định".into(),
        "Z-score/SDI".into(),
        "Đánh giá".into(),
    ]];
    let (mut pass, mut fail) = (0, 0);
    for x in rows {
        let name: String = x.try_get(0).map_err(|e| map_db(e, "test"))?;
        let sample: String = x.try_get(1).map_err(|e| map_db(e, "sample"))?;
        let lab: Option<f64> = x.try_get(2).map_err(|e| map_db(e, "lab"))?;
        let assigned: Option<f64> = x.try_get(3).map_err(|e| map_db(e, "assigned"))?;
        let peer: Option<f64> = x.try_get(4).map_err(|e| map_db(e, "peer"))?;
        let z: Option<f64> = x.try_get(5).map_err(|e| map_db(e, "z"))?;
        let sdi: Option<f64> = x.try_get(6).map_err(|e| map_db(e, "sdi"))?;
        let qual: Option<String> = x.try_get(7).map_err(|e| map_db(e, "qual"))?;
        let v: Option<String> = x.try_get(8).map_err(|e| map_db(e, "verdict"))?;
        let unit: Option<String> = x.try_get(9).map_err(|e| map_db(e, "unit"))?;
        let vt = verdict(v.as_deref());
        if vt == "Phù hợp" {
            pass += 1
        } else if vt == "Không phù hợp" {
            fail += 1
        }
        let result = qual.filter(|s| !s.is_empty()).unwrap_or_else(|| {
            format!("{} {}", num(lab), unit.unwrap_or_default())
                .trim()
                .to_owned()
        });
        t.push(vec![
            format!("{name} ({sample})"),
            result,
            num(assigned.or(peer)),
            format!("Z={} / SDI={}", num(z), num(sdi)),
            vt.into(),
        ]);
    }
    body.push_str(&table(&t));
    body.push_str(&p(
        &format!("Kết quả phân tích: Phù hợp: {pass} · Không phù hợp: {fail}"),
        true,
    ));
    for line in [
        "Nhận xét: ................................................................................................",
        "Đề xuất: ................................................................................................",
        "Kết quả (theo dõi khi có đề xuất): ................................................................",
        "Người xem xét: ........................................",
        "Ý kiến Trưởng/phó khoa: ........................................................................",
        "Phê duyệt: ........................................",
    ] {
        let keep = line.starts_with("Ý kiến") || line.starts_with("Phê duyệt");
        body.push_str(&p(line, keep));
    }
    body.push_str(&p(
        &format!(
            "Phiên bản: 01 · Ngày hiệu lực: {}",
            vietnam_today().format("%d/%m/%Y")
        ),
        false,
    ));
    tx.commit().await?;
    response(&format!("phieu-xem-xet-eqa-{code}.docx"), doc(body)?)
}
