use crate::mod016_helpers::{json_body, login, send, setup};
use axum::http::{Method, StatusCode};

#[tokio::test]
async fn dashboard_qis_clusters_and_role_redaction() {
    let (app, state) = setup();
    let admin = login(&app, "LABA-ADM").await;
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    for (token, group) in [
        (&admin, "ADMIN_QA_TK"),
        (&staff, "LAB_STAFF"),
        (&viewer, "VIEWER"),
    ] {
        let (warm_status, _, _) = send(
            &app,
            Method::GET,
            "/api/v1/dashboard/summary",
            Some(token),
            None,
        )
        .await;
        assert_eq!(warm_status, StatusCode::OK);
        let (status, _, bytes) = send(
            &app,
            Method::GET,
            "/api/v1/dashboard/summary",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        let data = json_body(&bytes)["data"].clone();
        assert_eq!(data["role_group"], group);
        for key in [
            "iqc",
            "eqa",
            "capa",
            "equipment",
            "inventory",
            "validation",
            "alerts",
        ] {
            assert!(data.get(key).is_some());
        }
        assert!(data["query_ms"].as_u64().unwrap_or(u64::MAX) < 150);
        if group != "ADMIN_QA_TK" {
            assert!(data["inventory"].get("inventory_value_vnd").is_none());
        }
    }
    let (status, _, bytes) = send(
        &app,
        Method::GET,
        "/api/v1/reports/qis?from=2026-01-01&to=2026-12-01",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let qis = json_body(&bytes)["data"]["pillars"].clone();
    for key in [
        "iqc",
        "eqa",
        "capa",
        "equipment",
        "inventory",
        "validation_lis_alerts",
    ] {
        assert!(qis.get(key).is_some());
    }
    assert!(qis["inventory"].get("inventory_value_vnd").is_none());
    let (status, _, bytes) = send(
        &app,
        Method::GET,
        "/api/v1/reports/qis?from=2026-01-01&to=2026-12-01",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert!(
        json_body(&bytes)["data"]["pillars"]["inventory"]
            .get("inventory_value_vnd")
            .is_some()
    );
    let (status, _, bytes) = send(
        &app,
        Method::GET,
        "/api/v1/reports/clusters",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let clusters = json_body(&bytes)["data"]["clusters"].clone();
    assert!(clusters[1]["metrics"].get("inventory_value_vnd").is_some());
    let (status, _, bytes) = send(
        &app,
        Method::GET,
        "/api/v1/reports/clusters",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let body = json_body(&bytes);
    let clusters = body["data"]["clusters"].as_array().expect("clusters");
    assert_eq!(clusters.len(), 5);
    assert!(
        clusters
            .iter()
            .any(|x| x["label"] == "Đào tạo Liên tục CME")
    );
    assert_eq!(body["data"]["include_financial"], false);
    assert!(clusters[1]["metrics"].get("inventory_value_vnd").is_none());
    let (status, _, _) = send(
        &app,
        Method::GET,
        "/api/v1/reports/qis?from=2025-01-01&to=2026-12-31",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _, _) = send(
        &app,
        Method::GET,
        "/api/v1/reports/clusters?from=2025-01-01&to=2026-12-31",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let tenant: uuid::Uuid =
        sqlx::query_scalar("SELECT tenant_id FROM public.users WHERE employee_code='LABA-ADM'")
            .fetch_one(&state.db)
            .await
            .expect("test tenant");
    let existing: Option<uuid::Uuid> = sqlx::query_scalar(
        "SELECT id FROM public.eqa_programs WHERE tenant_id=$1 AND is_active LIMIT 1",
    )
    .bind(tenant)
    .fetch_optional(&state.db)
    .await
    .expect("query EQA program");
    let program = match existing {
        Some(id) => id,
        None => {
            let suffix = &uuid::Uuid::new_v4().simple().to_string()[..8];
            let (prog_st, _, prog_body) = send(
                &app,
                Method::POST,
                "/api/v1/eqa/programs",
                Some(&admin),
                Some(serde_json::json!({
                    "provider_name": "VEQAS",
                    "program_name": format!("QIS Test EQA {suffix}"),
                    "department": "BIOCHEMISTRY",
                    "stat_method": "ISO_13528",
                    "program_code": format!("QIS-EQA-{suffix}"),
                    "cycle_year": 2026,
                    "plan_meta_json": {
                        "participation_fee": 0,
                        "items": [{
                            "name": "Glucose",
                            "standard": "VEQAS",
                            "reagent": "QC",
                            "frequency": "2 lần/năm",
                            "annual_quantity": 2,
                            "unit_price": 0
                        }],
                        "auto_reminder_days": [5, 1]
                    }
                })),
            )
            .await;
            assert_eq!(prog_st, StatusCode::CREATED);
            uuid::Uuid::parse_str(
                json_body(&prog_body)["data"]["id"]
                    .as_str()
                    .expect("created EQA program ID"),
            )
            .expect("valid UUID")
        }
    };
    let (created, _, created_body) = send(
        &app,
        Method::POST,
        "/api/v1/eqa/rounds",
        Some(&admin),
        Some(serde_json::json!({"program_id":program,"round_code":format!("QIS-VOID-{}",&uuid::Uuid::new_v4().to_string()[..8]),"due_date":"2026-12-31"})),
    )
    .await;
    assert_eq!(created, StatusCode::CREATED);
    let round_id = json_body(&created_body)["data"]["id"]
        .as_str()
        .expect("round ID")
        .to_owned();
    let (voided, _, _) = send(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{round_id}/void"),
        Some(&admin),
        Some(serde_json::json!({"reason":"Integration QIS VOID exclusion test"})),
    )
    .await;
    assert_eq!(voided, StatusCode::OK);
    let day = chrono::Utc::now().date_naive();
    let expected: serde_json::Value = sqlx::query_scalar("SELECT jsonb_build_object('valid_rounds', count(*), 'passed_rounds', count(*) FILTER (WHERE EXISTS (SELECT 1 FROM public.eqa_results x WHERE x.tenant_id=r.tenant_id AND x.round_id=r.id AND x.verdict='PASS' AND x.is_assessable))) FROM public.eqa_rounds r WHERE r.tenant_id=$1 AND r.phase <> 'VOID' AND r.created_at::date=$2")
        .bind(tenant).bind(day).fetch_one(&state.db).await.expect("expected EQA summary");
    let uri = format!("/api/v1/reports/qis?from={day}&to={day}");
    let (status, _, bytes) = send(&app, Method::GET, &uri, Some(&admin), None).await;
    assert_eq!(status, StatusCode::OK);
    let eqa = json_body(&bytes)["data"]["pillars"]["eqa"].clone();
    assert_eq!(eqa["valid_rounds"], expected["valid_rounds"]);
    assert_eq!(eqa["passed_rounds"], expected["passed_rounds"]);
}
