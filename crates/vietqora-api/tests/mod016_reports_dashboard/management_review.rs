use crate::mod016_helpers::{json_body, login, send, setup};
use axum::http::{Method, StatusCode};
use serde_json::json;
use vietqora_reports::read_zip_map;

#[tokio::test]
async fn management_review_exports_lock_audit_and_permissions() {
    let (app, state) = setup();
    let admin = login(&app, "LABA-ADM").await;
    let tk = login(&app, "LABA-TK").await;
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    for format in ["docx", "xlsx", "zip"] {
        for lock in [false, true] {
            let (status, headers, bytes) = send(
                &app,
                Method::POST,
                "/api/v1/reports/management-review/export",
                Some(&tk),
                Some(json!({"period_label":"2026","format":format,"lock":lock})),
            )
            .await;
            assert_eq!(
                status,
                StatusCode::OK,
                "{}",
                String::from_utf8_lossy(&bytes)
            );
            assert_eq!(&bytes[..4], b"PK");
            let hash = headers
                .get("x-report-sha256")
                .and_then(|x| x.to_str().ok())
                .expect("hash");
            assert_eq!(hash.len(), 64);
            assert!(
                hash.bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b))
            );
            if lock && format == "docx" {
                let entries = read_zip_map(&bytes).expect("docx package");
                let doc = String::from_utf8_lossy(
                    entries.get("word/document.xml").expect("document XML"),
                );
                assert!(doc.contains("ĐÃ CHỐT BẤT BIẾN · SHA-256"));
                let saved_sha: String = sqlx::query_scalar(
                    "SELECT sha256 FROM public.saved_reports WHERE tenant_id=(SELECT tenant_id FROM public.users WHERE employee_code='LABA-ADM') AND report_type='MANAGEMENT_REVIEW' AND period_label='2026' ORDER BY created_at DESC LIMIT 1",
                )
                .fetch_one(&state.db)
                .await
                .expect("saved SHA-256");
                assert_eq!(hash, saved_sha);
            }
            if lock && format == "zip" {
                let entries = read_zip_map(&bytes).expect("review zip package");
                let document = entries
                    .get("management_review.docx")
                    .and_then(|docx| read_zip_map(docx).ok())
                    .and_then(|parts| parts.get("word/document.xml").cloned())
                    .expect("locked DOCX in package");
                assert!(String::from_utf8_lossy(&document).contains("ĐÃ CHỐT BẤT BIẾN · SHA-256"));
                let workbook = entries
                    .get("management_review.xlsx")
                    .expect("locked workbook");
                let sheets = read_zip_map(workbook).expect("xlsx package");
                assert!(
                    String::from_utf8_lossy(
                        sheets
                            .get("xl/worksheets/sheet1.xml")
                            .expect("overview sheet")
                    )
                    .contains("ĐÃ CHỐT BẤT BIẾN · SHA-256")
                );
            }
            if lock && format == "xlsx" {
                let sheets = read_zip_map(&bytes).expect("locked workbook");
                assert!(
                    String::from_utf8_lossy(
                        sheets
                            .get("xl/worksheets/sheet1.xml")
                            .expect("overview sheet")
                    )
                    .contains("ĐÃ CHỐT BẤT BIẾN · SHA-256")
                );
            }
            if !lock && format == "docx" {
                let entries = read_zip_map(&bytes).expect("draft DOCX package");
                let document = entries.get("word/document.xml").expect("draft XML");
                assert!(String::from_utf8_lossy(document).contains("BẢN NHÁP — CHƯA CHỐT KỲ"));
            }
        }
    }
    let (status, _, _) = send(
        &app,
        Method::POST,
        "/api/v1/reports/management-review/export",
        Some(&staff),
        Some(json!({"period_label":"2026","format":"docx","lock":false})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, headers, bytes) = send(
        &app,
        Method::POST,
        "/api/v1/reports/management-review/export",
        Some(&tk),
        Some(json!({"period_label":"LOCKED-BANNER-2026","format":"docx","lock":true})),
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let locked_doc = read_zip_map(&bytes).expect("new locked docx");
    assert!(
        String::from_utf8_lossy(locked_doc.get("word/document.xml").expect("document"))
            .contains("ĐÃ CHỐT BẤT BIẾN · SHA-256")
    );
    assert_eq!(
        headers
            .get("x-report-sha256")
            .and_then(|x| x.to_str().ok())
            .map(str::len),
        Some(64)
    );
    for token in [&staff, &viewer] {
        let (status, _, _) = send(
            &app,
            Method::POST,
            "/api/v1/reports/management-review/export",
            Some(token),
            Some(json!({"period_label":"2026","format":"docx","lock":true})),
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, _, bytes) = send(
        &app,
        Method::GET,
        "/api/v1/reports/saved",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        json_body(&bytes)["data"]
            .as_array()
            .is_some_and(|xs| xs.iter().any(|x| x["report_type"] == "MANAGEMENT_REVIEW"))
    );
    let tenant: uuid::Uuid =
        sqlx::query_scalar("SELECT tenant_id FROM public.users WHERE employee_code='LABA-ADM'")
            .fetch_one(&state.db)
            .await
            .expect("tenant");
    let saved: i64 = sqlx::query_scalar("SELECT count(*) FROM public.saved_reports WHERE tenant_id=$1 AND report_type='MANAGEMENT_REVIEW' AND locked_at IS NOT NULL").bind(tenant).fetch_one(&state.db).await.expect("saved report");
    let audit: i64 = sqlx::query_scalar("SELECT count(*) FROM public.audit_logs WHERE tenant_id=$1 AND module_code='MOD-016' AND action='LOCK_MANAGEMENT_REVIEW'").bind(tenant).fetch_one(&state.db).await.expect("audit entry");
    assert!(saved > 0 && audit > 0);
    let saved_sha: String = sqlx::query_scalar(
        "SELECT sha256 FROM public.saved_reports WHERE tenant_id=$1 AND report_type='MANAGEMENT_REVIEW' AND locked_at IS NOT NULL ORDER BY created_at DESC LIMIT 1",
    )
    .bind(tenant)
    .fetch_one(&state.db)
    .await
    .expect("locked SHA-256");
    let saved_body = json_body(
        &send(
            &app,
            Method::GET,
            "/api/v1/reports/saved",
            Some(&viewer),
            None,
        )
        .await
        .2,
    );
    assert!(
        saved_body["data"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["sha256"] == saved_sha))
    );
    let locked_export = send(
        &app,
        Method::POST,
        "/api/v1/reports/management-review/export",
        Some(&tk),
        Some(json!({"period_label":"2026","format":"docx","lock":true})),
    )
    .await;
    assert_eq!(locked_export.0, StatusCode::OK);
    assert_eq!(&locked_export.2[..4], b"PK");
    let locked_hash = locked_export
        .1
        .get("x-report-sha256")
        .and_then(|x| x.to_str().ok())
        .expect("locked header SHA-256");
    assert_eq!(locked_hash.len(), 64);
    let saved_after_tk = json_body(
        &send(
            &app,
            Method::GET,
            "/api/v1/reports/saved",
            Some(&viewer),
            None,
        )
        .await
        .2,
    );
    assert!(
        saved_after_tk["data"]
            .as_array()
            .is_some_and(|items| items.iter().any(|item| item["sha256"] == locked_hash))
    );
    let (status, _, _) = send(
        &app,
        Method::POST,
        "/api/v1/reports/management-review/export",
        Some(&admin),
        Some(json!({"period_label":"0912345678","format":"docx"})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _, body) = send(
        &app,
        Method::POST,
        "/api/v1/reports/management-review/export",
        Some(&admin),
        Some(json!({"period_label":"09012345678","format":"docx","lock":true})),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    assert!(String::from_utf8_lossy(&body).contains("PII_REJECTED"));
}
