//! Kiểm thử tích hợp HTTP + PostgreSQL cho Gói 1C-A (`MOD-003 /iqc/exports/*`):
//! - Đủ 5 endpoint xuất `.docx` & `.xlsx` trả `200`, đúng `Content-Type`, `Content-Disposition` UTF-8.
//! - Giải nén ZIP/OOXML, xác minh CRC-32, nội dung tiếng Việt UTF-8, lọc XML an toàn,
//!   chặn Excel formula injection (`=`, `+`, `-`, `@`, `\t`, `\r`) và Zero-PII.
//! - Ca tách tờ tự động Phôi 1 khi máy có 18 xét nghiệm (> 14 cột/tờ) -> sinh đúng 2 tờ `Tờ 1/2` & `Tờ 2/2`.
//! - Quyền đọc đủ cho `LAB_ADMIN`, `LAB_STAFF`, `VIEWER` trong cùng tenant và chặn tuyệt đối IDOR chéo tenant (`404`).

use std::collections::HashMap;

use axum::Router;
use axum::body::{Body, Bytes, to_bytes};
use axum::http::{HeaderMap, Method, Request, StatusCode, header};
use chrono::{Datelike, Duration, NaiveDate, Utc};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use vietqora_api::{AppState, Config, build_router};

const EXPORT_BASE: &str = "/api/v1/iqc/exports";
const DOCX_MIME: &str = "application/vnd.openxmlformats-officedocument.wordprocessingml.document";
const XLSX_MIME: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet";

fn test_env() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("cấu hình Supabase cục bộ");
    let state = AppState::from_config(&cfg).unwrap();
    let app = build_router(state.clone(), &cfg.cors_allowed_origins);
    (app, state)
}

async fn request_json(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Value,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let req = if body.is_null() {
        builder.body(Body::empty())
    } else {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
    }
    .unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = to_bytes(res.into_body(), 4 * 1024 * 1024).await.unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or(Value::Null),
    )
}

async fn request_binary(
    app: &Router,
    uri: &str,
    token: Option<&str>,
) -> (StatusCode, HeaderMap, Bytes) {
    let mut builder = Request::builder().method(Method::GET).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let req = builder.body(Body::empty()).unwrap();
    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let headers = res.headers().clone();
    let bytes = to_bytes(res.into_body(), 10 * 1024 * 1024).await.unwrap();
    (status, headers, bytes)
}

async fn login(app: &Router, user: &str) -> String {
    let (status, body) = request_json(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        json!({ "identifier": user, "password": "VietqoraDemo#2026" }),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {user}: {body}");
    body["data"]["access_token"].as_str().unwrap().into()
}

fn vietnam_today() -> NaiveDate {
    (Utc::now() + Duration::hours(7)).date_naive()
}

fn crc32_ieee(data: &[u8]) -> u32 {
    let mut crc: u32 = 0xFFFF_FFFF;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            let mask = (crc & 1).wrapping_neg();
            crc = (crc >> 1) ^ (0xEDB8_8320 & mask);
        }
    }
    !crc
}

/// Giải nén tệp ZIP (STORE) thuần Rust, kiểm tra chữ ký PK, độ dài & CRC-32 từng entry.
fn unzip_ooxml_entries(bytes: &[u8]) -> HashMap<String, String> {
    assert!(bytes.len() > 22, "tệp ZIP quá ngắn");
    assert_eq!(
        &bytes[0..4],
        b"PK\x03\x04",
        "thiếu chữ ký Local File Header"
    );

    let mut pos = 0usize;
    let mut entries = HashMap::new();
    while pos + 4 <= bytes.len() && &bytes[pos..pos + 4] == b"PK\x03\x04" {
        let method = u16::from_le_bytes([bytes[pos + 8], bytes[pos + 9]]);
        assert_eq!(method, 0, "chỉ hỗ trợ STORE method 0 trong bộ kiểm thử");
        let expected_crc = u32::from_le_bytes([
            bytes[pos + 14],
            bytes[pos + 15],
            bytes[pos + 16],
            bytes[pos + 17],
        ]);
        let comp_size = u32::from_le_bytes([
            bytes[pos + 18],
            bytes[pos + 19],
            bytes[pos + 20],
            bytes[pos + 21],
        ]) as usize;
        let uncomp_size = u32::from_le_bytes([
            bytes[pos + 22],
            bytes[pos + 23],
            bytes[pos + 24],
            bytes[pos + 25],
        ]) as usize;
        assert_eq!(comp_size, uncomp_size);
        let name_len = u16::from_le_bytes([bytes[pos + 26], bytes[pos + 27]]) as usize;
        let extra_len = u16::from_le_bytes([bytes[pos + 28], bytes[pos + 29]]) as usize;

        let name_start = pos + 30;
        let name_end = name_start + name_len;
        let data_start = name_end + extra_len;
        let data_end = data_start + comp_size;

        let name = std::str::from_utf8(&bytes[name_start..name_end])
            .expect("tên entry UTF-8 hợp lệ")
            .to_owned();
        let data = &bytes[data_start..data_end];
        assert_eq!(
            crc32_ieee(data),
            expected_crc,
            "CRC-32 không khớp cho entry {name}"
        );
        let xml = std::str::from_utf8(data)
            .unwrap_or_else(|_| panic!("entry {name} không phải UTF-8 hợp lệ"))
            .to_owned();
        assert!(
            xml.starts_with("<?xml version=\"1.0\" encoding=\"UTF-8\""),
            "entry {name} thiếu khai báo XML"
        );
        entries.insert(name, xml);
        pos = data_end;
    }

    assert!(
        bytes[pos..].windows(4).any(|w| w == b"PK\x05\x06"),
        "thiếu End of Central Directory (EOCD)"
    );
    entries
}

fn assert_ooxml_headers(headers: &HeaderMap, expected_mime: &str, expected_ext: &str) {
    let ct = headers
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert_eq!(ct, expected_mime, "Content-Type không đúng");

    let cd = headers
        .get(header::CONTENT_DISPOSITION)
        .and_then(|v| v.to_str().ok())
        .unwrap_or("");
    assert!(
        cd.starts_with("attachment; filename=") && cd.contains("filename*=UTF-8''"),
        "Content-Disposition thiếu filename*=UTF-8'': {cd}"
    );
    assert!(
        cd.contains(expected_ext),
        "Content-Disposition thiếu phần mở rộng {expected_ext}: {cd}"
    );
}

#[tokio::test]
async fn iqc_exports_all_five_endpoints_rbac_idor_and_sanitization() {
    let (app, state) = test_env();
    let admin_a = login(&app, "LABA-ADM").await;
    let staff_a = login(&app, "LABA-KTV").await;
    let viewer_a = login(&app, "LABA-VWR").await;
    let admin_b = login(&app, "LABB-ADM").await;

    let today = vietnam_today();
    let period = format!("{:04}-{:02}", today.year(), today.month());
    let from_str = (today - Duration::days(7)).format("%Y-%m-%d").to_string();
    let to_str = today.format("%Y-%m-%d").to_string();
    let tag = &Uuid::new_v4().simple().to_string()[..8];
    let dept = format!("EXP-SH-{tag}");

    // Seed dữ liệu sạch, cô lập cho Lab A
    let (tenant_a, actor_a): (Uuid, Uuid) = sqlx::query_as(
        "SELECT tenant_id, id FROM public.users WHERE employee_code = 'LABA-ADM' LIMIT 1",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    let mut db = state.db.begin().await.unwrap();
    let eq_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.equipment (tenant_id, code, name, department, group_type)
         VALUES ($1, $2, $3, $4, 'MAIN_ANALYZER') RETURNING id",
    )
    .bind(tenant_a)
    .bind(format!("EQX-{tag}"))
    .bind(format!("Máy Sinh hóa Tự động <A&B> {tag}"))
    .bind(&dept)
    .fetch_one(&mut *db)
    .await
    .unwrap();

    let test_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.test_catalogs (tenant_id, code, name, department, data_type, unit, tea_percent)
         VALUES ($1, $2, $3, $4, 'QUANT', 'mmol/L', 10.0) RETURNING id",
    )
    .bind(tenant_a)
    .bind(format!("GLU-{tag}"))
    .bind(format!("Glucose Huyết thanh {tag}"))
    .bind(&dept)
    .fetch_one(&mut *db)
    .await
    .unwrap();

    let lot_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.qc_lots (tenant_id, lot_number, name, department, manufacturer, level, closed_expiry_date)
         VALUES ($1, $2, $3, $4, 'Bio-Rad', 'L1', $5) RETURNING id",
    )
    .bind(tenant_a)
    .bind(format!("LOTX-{tag}"))
    .bind(format!("Huyết thanh chuẩn L1 {tag}"))
    .bind(&dept)
    .bind(today + Duration::days(180))
    .fetch_one(&mut *db)
    .await
    .unwrap();

    let chain_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.iqc_chains (tenant_id, equipment_id, test_id, qc_lot_id, level_no, method_name, is_active)
         VALUES ($1, $2, $3, $4, 1, 'Hexokinase', TRUE) RETURNING id",
    )
    .bind(tenant_a)
    .bind(eq_id)
    .bind(test_id)
    .bind(lot_id)
    .fetch_one(&mut *db)
    .await
    .unwrap();

    let limit_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.iqc_control_limits
            (tenant_id, chain_id, effective_from, target_mean, target_sd, tea_percent, source_type, created_by)
         VALUES ($1, $2, $3, 5.50, 0.25, 10.0, 'LAB_CALC', $4) RETURNING id",
    )
    .bind(tenant_a)
    .bind(chain_id)
    .bind(today - Duration::days(30))
    .bind(actor_a)
    .fetch_one(&mut *db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO public.iqc_westgard_configs (tenant_id, chain_id, rules_json)
         VALUES ($1, $2, $3)",
    )
    .bind(tenant_a)
    .bind(chain_id)
    .bind(json!({"1-2s": true, "1-3s": true, "2-2s": true}))
    .execute(&mut *db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO public.iqc_schedules (tenant_id, equipment_id, chain_id, frequency, shift_rule, is_active)
         VALUES ($1, $2, $3, 'DAILY', '{\"shifts\":[\"07:30\"]}'::jsonb, TRUE)",
    )
    .bind(tenant_a)
    .bind(eq_id)
    .bind(chain_id)
    .execute(&mut *db)
    .await
    .unwrap();

    // Ghi nhận 3 điểm IQC: 1 REJECT (có chuỗi formula injection + ký tự XML đặc biệt), 1 PASS chạy lại, 1 điểm loại trừ
    let t_reject = Utc::now() - Duration::hours(3);
    let t_rerun = Utc::now() - Duration::hours(2);
    let t_excl = Utc::now() - Duration::hours(1);

    let reject_run_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.iqc_runs
            (tenant_id, equipment_id, test_id, qc_lot_id, chain_id, control_limit_id, level_no,
             value, z_score, westgard_rules, status, is_excluded, corrective_note, source, measured_at, actor_id)
         VALUES ($1, $2, $3, $4, $5, $6, 1, 6.40, 3.60, ARRAY['1-3s'], 'REJECT', FALSE,
                 '=CMD|'' /C calc''!A0 & <kiểm tra>', 'MANUAL', $7, $8)
         RETURNING id",
    )
    .bind(tenant_a)
    .bind(eq_id)
    .bind(test_id)
    .bind(lot_id)
    .bind(chain_id)
    .bind(limit_id)
    .bind(t_reject)
    .bind(actor_a)
    .fetch_one(&mut *db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO public.iqc_runs
            (tenant_id, equipment_id, test_id, qc_lot_id, chain_id, control_limit_id, level_no,
             value, z_score, westgard_rules, status, is_excluded, source, measured_at, actor_id)
         VALUES ($1, $2, $3, $4, $5, $6, 1, 5.52, 0.08, ARRAY[]::text[], 'PASS', FALSE, 'MANUAL', $7, $8)",
    )
    .bind(tenant_a)
    .bind(eq_id)
    .bind(test_id)
    .bind(lot_id)
    .bind(chain_id)
    .bind(limit_id)
    .bind(t_rerun)
    .bind(actor_a)
    .execute(&mut *db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO public.iqc_runs
            (tenant_id, equipment_id, test_id, qc_lot_id, chain_id, control_limit_id, level_no,
             value, z_score, westgard_rules, status, is_excluded, exclude_reason, source, measured_at, actor_id)
         VALUES ($1, $2, $3, $4, $5, $6, 1, 7.10, 6.40, ARRAY['1-3s'], 'REJECT', TRUE, 'Mẫu lỗi bọt khí', 'MANUAL', $7, $8)",
    )
    .bind(tenant_a)
    .bind(eq_id)
    .bind(test_id)
    .bind(lot_id)
    .bind(chain_id)
    .bind(limit_id)
    .bind(t_excl)
    .bind(actor_a)
    .execute(&mut *db)
    .await
    .unwrap();

    let capa_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.capa_tickets (tenant_id, ticket_code, source_type, source_ref_id, risk_level, status, part_a_json)
         VALUES ($1, $2, 'IQC', $3, 'HIGH', 'NEW', $4) RETURNING id",
    )
    .bind(tenant_a)
    .bind(format!("CAPA-EXP-{tag}"))
    .bind(reject_run_id)
    .bind(json!({"summary": "Thay hóa chất và hiệu chuẩn lại kênh"}))
    .fetch_one(&mut *db)
    .await
    .unwrap();

    sqlx::query(
        "INSERT INTO public.iqc_violations (tenant_id, run_id, chain_id, rule_code, severity, scope, capa_ticket_id)
         VALUES ($1, $2, $3, '1-3s', 'REJECT', 'WITHIN_LEVEL', $4)",
    )
    .bind(tenant_a)
    .bind(reject_run_id)
    .bind(chain_id)
    .bind(capa_id)
    .execute(&mut *db)
    .await
    .unwrap();

    db.commit().await.unwrap();

    // Tạo Đợt tách chiết + sinh ống D1..D3 & A1..A2 qua API thật
    let (st, batch_body) = request_json(
        &app,
        Method::POST,
        "/api/v1/iqc/aliquot-batches",
        Some(&admin_a),
        json!({
            "source_type": "EQA_SAMPLE",
            "eqa_provider": "Trung tâm Kiểm chuẩn Quốc gia",
            "eqa_round_code": format!("EQA-{tag}"),
            "eqa_result_date": from_str,
            "retest_reagent_name": "Quick Test HIV 1&2 Strip",
            "retest_reagent_lot": format!("LOT-HIV-{tag}"),
            "retest_reagent_expiry": (today + Duration::days(365)).format("%Y-%m-%d").to_string(),
            "aliquot_date": to_str,
            "expiry_date": (today + Duration::days(180)).format("%Y-%m-%d").to_string(),
            "department": dept,
            "equipment_id": eq_id,
            "test_id": test_id,
            "centrifuge_rpm": 3000,
            "centrifuge_minutes": 10.0,
            "aliquot_volume_ul": 150.0,
            "storage_temp_c": -20.0,
            "process_notes": "Ly tâm đủ 10 phút trước khi chiết",
            "comparisons": [
                {
                    "eqa_sample_code": format!("SP-{tag}-1"),
                    "sample_role": "POSITIVE",
                    "provider_result": "DƯƠNG TÍNH",
                    "retest_result": "DƯƠNG TÍNH",
                    "is_concordant": true,
                    "positive_tube_count": 3,
                    "negative_tube_count": 0
                },
                {
                    "eqa_sample_code": format!("SP-{tag}-2"),
                    "sample_role": "NEGATIVE",
                    "provider_result": "ÂM TÍNH",
                    "retest_result": "ÂM TÍNH",
                    "is_concordant": true,
                    "positive_tube_count": 0,
                    "negative_tube_count": 2
                }
            ]
        }),
    )
    .await;
    assert_eq!(
        st,
        StatusCode::CREATED,
        "create aliquot batch: {batch_body}"
    );
    let batch_id = batch_body["data"]["batch"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let (st, gen_body) = request_json(
        &app,
        Method::POST,
        &format!("/api/v1/iqc/aliquot-batches/{batch_id}/generate-tubes"),
        Some(&admin_a),
        json!({}),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "generate tubes: {gen_body}");

    // Tạo Phiếu đánh giá IQC Định tính FAIL qua API thật
    let (st, qual_body) = request_json(
        &app,
        Method::POST,
        "/api/v1/iqc/qualitative",
        Some(&admin_a),
        json!({
            "performed_date": to_str,
            "department": dept,
            "equipment_id": eq_id,
            "test_id": test_id,
            "reagent_name": "Test nhanh HBsAg",
            "reagent_lot": format!("HBS-{tag}"),
            "reagent_expiry_date": (today + Duration::days(200)).format("%Y-%m-%d").to_string(),
            "control_source": "Mẫu chứng ngoại kiểm đã mã hóa Zero-PII",
            "negative_control_code": format!("SP-{tag}-2/A1"),
            "positive_control_code": format!("SP-{tag}-1/D1"),
            "conclusion": "FAIL",
            "notes": "+Kiểm tra lại lô que thử",
            "readings": [
                {
                    "control_type": "NEGATIVE",
                    "control_code": format!("SP-{tag}-2/A1"),
                    "control_line_c": "PRESENT",
                    "test_line_t": "NEGATIVE",
                    "observed_result": "Âm tính",
                    "expected_result": "Âm tính",
                    "is_pass": true
                },
                {
                    "control_type": "POSITIVE",
                    "control_code": format!("SP-{tag}-1/D1"),
                    "control_line_c": "PRESENT",
                    "test_line_t": "NEGATIVE",
                    "observed_result": "Âm tính giả",
                    "expected_result": "Dương tính",
                    "is_pass": false
                }
            ]
        }),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "create qual record: {qual_body}");
    let qual_id = qual_body["data"]["record"]["id"]
        .as_str()
        .or_else(|| qual_body["data"]["id"].as_str())
        .unwrap()
        .to_owned();

    // -------------------------------------------------------------------------
    // 1. Kiểm tra Phôi 1: daily-ledger.docx
    // -------------------------------------------------------------------------
    let url_p1 =
        format!("{EXPORT_BASE}/daily-ledger.docx?period={period}&equipment_id={eq_id}&level_no=1");
    let (st, hdrs, bytes) = request_binary(&app, &url_p1, Some(&admin_a)).await;
    assert_eq!(st, StatusCode::OK);
    assert_ooxml_headers(&hdrs, DOCX_MIME, ".docx");
    let entries = unzip_ooxml_entries(&bytes);
    let doc_xml = entries.get("word/document.xml").expect("word/document.xml");
    assert!(doc_xml.contains("SỔ THEO DÕI KẾT QUẢ NỘI KIỂM HÀNG NGÀY"));
    assert!(doc_xml.contains("Times New Roman"));
    assert!(doc_xml.contains(&format!("GLU-{tag}")));
    assert!(doc_xml.contains("Máy Sinh hóa Tự động &lt;A&amp;B&gt;"));
    assert!(!doc_xml.contains("<A&B>"), "phải escape ký tự XML");
    assert!(doc_xml.contains("[LỖI]"));
    assert!(doc_xml.contains("[LT]"));
    assert!(doc_xml.contains("Tờ 1/1"));
    assert!(doc_xml.contains("<w:top w:val=\"none\""));
    assert!(!doc_xml.contains("PID|"));

    // -------------------------------------------------------------------------
    // 2. Kiểm tra Phôi 2: nonconforming.xlsx (kèm chống Excel formula injection)
    // -------------------------------------------------------------------------
    let url_p2 = format!(
        "{EXPORT_BASE}/nonconforming.xlsx?from={from_str}&to={to_str}&equipment_id={eq_id}"
    );
    let (st, hdrs, bytes) = request_binary(&app, &url_p2, Some(&admin_a)).await;
    assert_eq!(st, StatusCode::OK);
    assert_ooxml_headers(&hdrs, XLSX_MIME, ".xlsx");
    let entries = unzip_ooxml_entries(&bytes);
    let sheet_xml = entries
        .get("xl/worksheets/sheet1.xml")
        .expect("xl/worksheets/sheet1.xml");
    assert!(sheet_xml.contains("BẢNG GHI NHẬN KẾT QUẢ NỘI KIỂM KHÔNG ĐẠT"));
    assert!(sheet_xml.contains("state=\"frozen\""));
    assert!(sheet_xml.contains("ySplit=\"5\""));
    assert!(sheet_xml.contains(&format!("CAPA-EXP-{tag}")));
    // Kiểm tra formula injection đã bị chặn bằng dấu nháy đơn ở đầu
    assert!(
        sheet_xml.contains("&apos;=CMD|&apos; /C calc&apos;!A0"),
        "Excel formula injection =CMD phải được gắn tiền tố dấu nháy đơn"
    );
    assert!(
        sheet_xml.contains("&apos;+Kiểm tra lại lô que thử"),
        "Excel formula injection dấu + phải được gắn tiền tố dấu nháy đơn"
    );
    // Phải có cả lượt định lượng REJECT và định tính FAIL, nhưng KHÔNG lẫn điểm đã loại trừ (7.10 / bọt khí)
    assert!(sheet_xml.contains("REJECT"));
    assert!(sheet_xml.contains("FAIL"));
    assert!(sheet_xml.contains("5.52 (Đạt"));
    assert!(
        !sheet_xml.contains("7.1"),
        "điểm is_excluded = TRUE không được trộn vào bảng nội kiểm không đạt"
    );
    assert!(!sheet_xml.contains("PID|"));

    // -------------------------------------------------------------------------
    // 3. Kiểm tra Phôi 3: annual-plan.docx
    // -------------------------------------------------------------------------
    let url_p3 = format!(
        "{EXPORT_BASE}/annual-plan.docx?year={}&department={dept}",
        today.year()
    );
    let (st, hdrs, bytes) = request_binary(&app, &url_p3, Some(&admin_a)).await;
    assert_eq!(st, StatusCode::OK);
    assert_ooxml_headers(&hdrs, DOCX_MIME, ".docx");
    let entries = unzip_ooxml_entries(&bytes);
    let doc_xml = entries.get("word/document.xml").expect("word/document.xml");
    assert!(doc_xml.contains(&format!(
        "KẾ HOẠCH THỰC HIỆN NỘI KIỂM TRA CHẤT LƯỢNG XÉT NGHIỆM NĂM {}",
        today.year()
    )));
    assert!(doc_xml.contains(&dept));
    assert!(doc_xml.contains(&format!("GLU-{tag}")));
    assert!(doc_xml.contains("Hằng ngày"));
    assert!(doc_xml.contains("TEa: 10%"));
    assert!(doc_xml.contains("PHÊ DUYỆT LÃNH ĐẠO"));

    // -------------------------------------------------------------------------
    // 4. Kiểm tra Phôi 4A: qualitative-log.docx (đơn lẻ & theo khoảng ngày)
    // -------------------------------------------------------------------------
    let url_p4a_single = format!("{EXPORT_BASE}/qualitative-log.docx?record_id={qual_id}");
    let (st, hdrs, bytes) = request_binary(&app, &url_p4a_single, Some(&admin_a)).await;
    assert_eq!(st, StatusCode::OK);
    assert_ooxml_headers(&hdrs, DOCX_MIME, ".docx");
    let entries = unzip_ooxml_entries(&bytes);
    let doc_xml = entries.get("word/document.xml").expect("word/document.xml");
    assert!(doc_xml.contains("PHIẾU ĐÁNH GIÁ KẾT QUẢ NỘI KIỂM ĐỊNH TÍNH"));
    assert!(doc_xml.contains("Test nhanh HBsAg"));
    assert!(doc_xml.contains(&format!("SP-{tag}-1/D1")));
    assert!(doc_xml.contains("Không đạt"));

    let url_p4a_range = format!("{EXPORT_BASE}/qualitative-log.docx?from={from_str}&to={to_str}");
    let (st, _, _) = request_binary(&app, &url_p4a_range, Some(&admin_a)).await;
    assert_eq!(st, StatusCode::OK);

    // -------------------------------------------------------------------------
    // 5. Kiểm tra Phôi 4B: aliquot-batch/{id}.docx
    // -------------------------------------------------------------------------
    let url_p4b = format!("{EXPORT_BASE}/aliquot-batch/{batch_id}.docx");
    let (st, hdrs, bytes) = request_binary(&app, &url_p4b, Some(&admin_a)).await;
    assert_eq!(st, StatusCode::OK);
    assert_ooxml_headers(&hdrs, DOCX_MIME, ".docx");
    let entries = unzip_ooxml_entries(&bytes);
    let doc_xml = entries.get("word/document.xml").expect("word/document.xml");
    assert!(doc_xml.contains("PHIẾU TÁCH CHIẾT MẪU NỘI KIỂM"));
    assert!(doc_xml.contains("Trung tâm Kiểm chuẩn Quốc gia"));
    assert!(doc_xml.contains("3000 vòng/phút trong 10 phút"));
    assert!(doc_xml.contains("150 µL"));
    assert!(doc_xml.contains("-20 °C"));
    assert!(doc_xml.contains(&format!("SP-{tag}-1/D1")));
    assert!(doc_xml.contains(&format!("SP-{tag}-1/D3")));
    assert!(doc_xml.contains(&format!("SP-{tag}-2/A2")));

    // -------------------------------------------------------------------------
    // 6. RBAC 3 vai trò trong cùng tenant: LAB_STAFF & VIEWER đều được phép đọc (200)
    // -------------------------------------------------------------------------
    for tok in [&staff_a, &viewer_a] {
        for url in [&url_p1, &url_p2, &url_p3, &url_p4a_single, &url_p4b] {
            let (st, _, _) = request_binary(&app, url, Some(tok)).await;
            assert_eq!(
                st,
                StatusCode::OK,
                "vai trò đọc cùng tenant bị chặn ở {url}"
            );
        }
    }

    // -------------------------------------------------------------------------
    // 7. Chặn tuyệt đối IDOR chéo tenant (LABB-ADM truy cập tài nguyên LABA -> 404)
    // -------------------------------------------------------------------------
    for idor_url in [&url_p1, &url_p2, &url_p4a_single, &url_p4b] {
        let (st, _, _) = request_binary(&app, idor_url, Some(&admin_b)).await;
        assert_eq!(
            st,
            StatusCode::NOT_FOUND,
            "IDOR chéo tenant phải trả 404 ở {idor_url}"
        );
    }

    // LABB gọi annual-plan / nonconforming không truyền ID -> tuyệt đối không lộ dữ liệu LABA
    let (st, _, bytes_b) = request_binary(&app, &url_p3, Some(&admin_b)).await;
    assert_eq!(st, StatusCode::OK);
    let entries_b = unzip_ooxml_entries(&bytes_b);
    let doc_b = entries_b.get("word/document.xml").unwrap();
    assert!(
        !doc_b.contains(&format!("GLU-{tag}")),
        "rò rỉ dữ liệu LABA sang annual-plan của LABB"
    );

    // -------------------------------------------------------------------------
    // 8. Kiểm tra tham số không hợp lệ (422 / 404 / 401)
    // -------------------------------------------------------------------------
    let (st, _, _) = request_binary(&app, &url_p1, None).await;
    assert_eq!(st, StatusCode::UNAUTHORIZED);

    let (st, _, _) = request_binary(
        &app,
        &format!("{EXPORT_BASE}/daily-ledger.docx?period=2026-13"),
        Some(&admin_a),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _, _) = request_binary(
        &app,
        &format!("{EXPORT_BASE}/daily-ledger.docx?period={period}&level_no=5"),
        Some(&admin_a),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _, _) = request_binary(
        &app,
        &format!("{EXPORT_BASE}/nonconforming.xlsx?from=2026-06-10&to=2026-06-01"),
        Some(&admin_a),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _, _) = request_binary(
        &app,
        &format!("{EXPORT_BASE}/qualitative-log.docx?from=2025-01-01&to=2026-06-01"),
        Some(&admin_a),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _, _) = request_binary(
        &app,
        &format!("{EXPORT_BASE}/annual-plan.docx?year=1800"),
        Some(&admin_a),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _, _) = request_binary(
        &app,
        &format!("{EXPORT_BASE}/aliquot-batch/not-a-uuid.docx"),
        Some(&admin_a),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    let (st, _, _) = request_binary(
        &app,
        &format!("{EXPORT_BASE}/aliquot-batch/{batch_id}"),
        Some(&admin_a),
    )
    .await;
    assert_eq!(st, StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn iqc_daily_ledger_auto_paginates_when_exceeding_14_tests() {
    let (app, state) = test_env();
    let admin_a = login(&app, "LABA-ADM").await;
    let today = vietnam_today();
    let period = format!("{:04}-{:02}", today.year(), today.month());
    let tag = &Uuid::new_v4().simple().to_string()[..6];
    let dept = format!("PAG-{tag}");

    let (tenant_a, actor_a): (Uuid, Uuid) = sqlx::query_as(
        "SELECT tenant_id, id FROM public.users WHERE employee_code = 'LABA-ADM' LIMIT 1",
    )
    .fetch_one(&state.db)
    .await
    .unwrap();

    let mut db = state.db.begin().await.unwrap();
    let eq_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.equipment (tenant_id, code, name, department, group_type)
         VALUES ($1, $2, $3, $4, 'MAIN_ANALYZER') RETURNING id",
    )
    .bind(tenant_a)
    .bind(format!("EQ18-{tag}"))
    .bind(format!("Máy 18 thông số {tag}"))
    .bind(&dept)
    .fetch_one(&mut *db)
    .await
    .unwrap();

    let lot_id: Uuid = sqlx::query_scalar(
        "INSERT INTO public.qc_lots (tenant_id, lot_number, name, department, level, closed_expiry_date)
         VALUES ($1, $2, $3, $4, 'L1', $5) RETURNING id",
    )
    .bind(tenant_a)
    .bind(format!("LOT18-{tag}"))
    .bind(format!("Lô 18 chỉ số {tag}"))
    .bind(&dept)
    .bind(today + Duration::days(90))
    .fetch_one(&mut *db)
    .await
    .unwrap();

    // Seed đúng 18 xét nghiệm trên cùng 1 máy -> vượt ngưỡng 14 cột/tờ -> phải tách đúng 2 tờ (14 + 4)
    for i in 1..=18u32 {
        let code = format!("T{i:02}-{tag}");
        let test_id: Uuid = sqlx::query_scalar(
            "INSERT INTO public.test_catalogs (tenant_id, code, name, department, data_type, unit)
             VALUES ($1, $2, $3, $4, 'QUANT', 'U/L') RETURNING id",
        )
        .bind(tenant_a)
        .bind(&code)
        .bind(format!("Xét nghiệm {i:02}"))
        .bind(&dept)
        .fetch_one(&mut *db)
        .await
        .unwrap();

        let chain_id: Uuid = sqlx::query_scalar(
            "INSERT INTO public.iqc_chains (tenant_id, equipment_id, test_id, qc_lot_id, level_no, is_active)
             VALUES ($1, $2, $3, $4, 1, TRUE) RETURNING id",
        )
        .bind(tenant_a)
        .bind(eq_id)
        .bind(test_id)
        .bind(lot_id)
        .fetch_one(&mut *db)
        .await
        .unwrap();

        sqlx::query(
            "INSERT INTO public.iqc_control_limits
                (tenant_id, chain_id, effective_from, target_mean, target_sd, source_type, created_by)
             VALUES ($1, $2, $3, 100.0, 5.0, 'LAB_CALC', $4)",
        )
        .bind(tenant_a)
        .bind(chain_id)
        .bind(today - Duration::days(15))
        .bind(actor_a)
        .execute(&mut *db)
        .await
        .unwrap();
    }
    db.commit().await.unwrap();

    let url = format!("{EXPORT_BASE}/daily-ledger.docx?period={period}&equipment_id={eq_id}");
    let (st, hdrs, bytes) = request_binary(&app, &url, Some(&admin_a)).await;
    assert_eq!(st, StatusCode::OK);
    assert_ooxml_headers(&hdrs, DOCX_MIME, ".docx");

    let entries = unzip_ooxml_entries(&bytes);
    let doc_xml = entries.get("word/document.xml").expect("word/document.xml");

    assert!(doc_xml.contains("Tờ 1/2"), "phải có Tờ 1/2");
    assert!(doc_xml.contains("Tờ 2/2"), "phải có Tờ 2/2");
    assert_eq!(
        doc_xml.matches("<w:br w:type=\"page\"/>").count(),
        1,
        "18 xét nghiệm phải sinh đúng 1 ngắt trang (2 tờ)"
    );
    assert_eq!(
        doc_xml
            .matches("SỔ THEO DÕI KẾT QUẢ NỘI KIỂM HÀNG NGÀY")
            .count(),
        2,
        "tiêu đề sổ phải lặp lại trên cả 2 tờ"
    );
    assert_eq!(
        doc_xml.matches("TRƯỞNG KHOA XÉT NGHIỆM").count(),
        2,
        "khung chữ ký phải lặp lại trên cả 2 tờ"
    );
    assert!(doc_xml.contains(&format!("T01-{tag}")));
    assert!(doc_xml.contains(&format!("T14-{tag}")));
    assert!(doc_xml.contains(&format!("T15-{tag}")));
    assert!(doc_xml.contains(&format!("T18-{tag}")));
}
