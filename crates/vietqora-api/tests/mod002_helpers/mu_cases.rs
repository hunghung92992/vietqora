//! Kịch bản kéo dữ liệu sống MU (`u_Rw` IQC + `u_bias` EQA loại `VOID`) & CRUD/lọc hồ sơ.

use axum::http::{Method, StatusCode};
use chrono::Utc;
use serde_json::json;
use uuid::Uuid;

use crate::helpers::{
    LAB_A_EQUIPMENT_ID, LAB_A_QC_LOT_ID, LAB_A_TENANT_ID, LAB_A_TEST_ID, create_dossier,
    ep26_pass_payload, login_token, send_req, tag, test_env,
};

#[tokio::test]
async fn mu_pull_fetches_iqc_urw_and_excludes_void_eqa_rounds() {
    let (app, state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();

    let (st, test_cat) = send_req(
        &app,
        Method::POST,
        "/api/v1/catalogs/tests",
        Some(&admin),
        Some(json!({
            "code": format!("MU{suffix}"),
            "name": format!("Chỉ tiêu MU {suffix}"),
            "department": "BIOCHEMISTRY",
            "data_type": "QUANT",
            "unit": "mmol/L",
            "tea_percent": 10.0
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo test_catalogs lỗi: {test_cat}");
    let test_id: Uuid = test_cat["data"]["id"].as_str().unwrap().parse().unwrap();

    // Seed trực tiếp 4 điểm IQC hợp lệ + 1 điểm is_excluded = true (outlier 999.0)
    let tenant_id: Uuid = LAB_A_TENANT_ID.parse().unwrap();
    let eq_id: Uuid = LAB_A_EQUIPMENT_ID.parse().unwrap();
    let qc_lot_id: Uuid = LAB_A_QC_LOT_ID.parse().unwrap();
    let chain_id = Uuid::new_v4();
    let limit_id = Uuid::new_v4();

    sqlx::query("INSERT INTO public.iqc_chains(id,tenant_id,equipment_id,test_id,qc_lot_id,level_no) VALUES($1,$2,$3,$4,$5,1)")
        .bind(chain_id).bind(tenant_id).bind(eq_id).bind(test_id).bind(qc_lot_id)
        .execute(&state.db).await.unwrap();
    sqlx::query("INSERT INTO public.iqc_control_limits(id,tenant_id,chain_id,effective_from,target_mean,target_sd) VALUES($1,$2,$3,CURRENT_DATE - 30,5.50,0.10)")
        .bind(limit_id).bind(tenant_id).bind(chain_id)
        .execute(&state.db).await.unwrap();

    let now = Utc::now();
    for (val, excluded) in [
        (5.40, false),
        (5.50, false),
        (5.60, false),
        (5.50, false),
        (999.0, true),
    ] {
        sqlx::query("INSERT INTO public.iqc_runs(tenant_id,equipment_id,test_id,qc_lot_id,chain_id,control_limit_id,level_no,value,status,is_excluded,measured_at) VALUES($1,$2,$3,$4,$5,$6,1,$7,'PASS',$8,$9)")
            .bind(tenant_id).bind(eq_id).bind(test_id).bind(qc_lot_id)
            .bind(chain_id).bind(limit_id).bind(val).bind(excluded).bind(now)
            .execute(&state.db).await.unwrap();
    }

    let (st, prog) = send_req(
        &app,
        Method::POST,
        "/api/v1/eqa/programs",
        Some(&admin),
        Some(json!({
            "provider_name": "VEQAS",
            "program_name": format!("EQA MU {suffix}"),
            "department": "BIOCHEMISTRY",
            "stat_method": "ISO_13528",
            "program_code": format!("EQMU-{suffix}"),
            "cycle_year": 2026,
            "plan_meta_json": {}
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo program EQA lỗi: {prog}");
    let prog_id = prog["data"]["id"].as_str().unwrap();

    let today = Utc::now().format("%Y-%m-%d").to_string();
    let (st, r_ok) = send_req(
        &app,
        Method::POST,
        "/api/v1/eqa/rounds",
        Some(&admin),
        Some(json!({
            "program_id": prog_id,
            "round_code": format!("OK-{suffix}"),
            "due_date": today,
            "received_date": today,
            "analyzed_date": today,
            "report_received_date": today
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let r_ok_id = r_ok["data"]["id"].as_str().unwrap();

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{r_ok_id}/results"),
        Some(&admin),
        Some(json!({
            "test_id": test_id,
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "sample_code": "S1",
            "assessment_type": "QUANT",
            "peer_tier": "SAME_INSTRUMENT",
            "lab_value": 5.60,
            "peer_mean": 5.50,
            "peer_sd": 0.10
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo EQA result OK lỗi");

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{r_ok_id}/phase-b"),
        Some(&admin),
        Some(json!({})),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    // Đợt VOID với bias khổng lồ (50.0 vs 5.50) — PHẢI bị loại bỏ
    let (st, r_void) = send_req(
        &app,
        Method::POST,
        "/api/v1/eqa/rounds",
        Some(&admin),
        Some(json!({
            "program_id": prog_id,
            "round_code": format!("VOID-{suffix}"),
            "due_date": today,
            "analyzed_date": today
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED);
    let r_void_id = r_void["data"]["id"].as_str().unwrap();

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{r_void_id}/results"),
        Some(&admin),
        Some(json!({
            "test_id": test_id,
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "sample_code": "S1",
            "assessment_type": "QUANT",
            "peer_tier": "SAME_INSTRUMENT",
            "lab_value": 50.0,
            "peer_mean": 5.50,
            "peer_sd": 0.10
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "tạo EQA result VOID lỗi");

    let (st, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/eqa/rounds/{r_void_id}/void"),
        Some(&admin),
        Some(json!({ "reason": "Mẫu ngoại kiểm vỡ khi vận chuyển" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK);

    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-MU-{suffix}"),
            "target_type": "METHOD",
            "title": "Ước tính MU Glucose",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": test_id
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    let (st, pulled) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/mu/pull-iqc-eqa"),
        Some(&admin),
        Some(json!({ "unit_mode": "ABSOLUTE" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "mu pull lỗi: {pulled}");
    let data = &pulled["data"];
    assert_eq!(data["iqc_n_points"], 4, "phải bỏ điểm is_excluded = true");
    let u_rw = data["u_rw"].as_f64().unwrap();
    assert!((u_rw - 0.081_649_658).abs() < 1e-4, "u_Rw sai: {u_rw}");
    assert_eq!(data["eqa_n_points"], 1, "phải loại hoàn toàn đợt VOID");
    let u_bias = data["u_bias"].as_f64().unwrap();
    assert!((u_bias - 0.10).abs() < 1e-4, "u_bias sai: {u_bias}");
    assert!(
        data["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w == "SHORT_TERM_DATA_ONLY")
    );
}

#[tokio::test]
async fn study_crud_upsert_and_dossier_filtering_pagination() {
    let (app, _state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let suffix = tag();

    let dossier = create_dossier(
        &app,
        &admin,
        json!({
            "dossier_code": format!("VAL-CRUD-{suffix}"),
            "target_type": "METHOD",
            "title": "Hồ sơ CRUD và lọc",
            "equipment_id": LAB_A_EQUIPMENT_ID,
            "test_id": LAB_A_TEST_ID
        }),
    )
    .await;
    let dossier_id = dossier["id"].as_str().unwrap();

    let (st, patched) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/validation/dossiers/{dossier_id}"),
        Some(&admin),
        Some(json!({ "title": "Hồ sơ CRUD đã cập nhật", "status": "REVIEW" })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "PATCH dossier lỗi: {patched}");
    assert_eq!(patched["data"]["status"], "REVIEW");

    let (st, s1) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&admin),
        Some(json!({
            "protocol_code": "EP26_ED2",
            "is_sample_data": false,
            "input_payload": {
                "mode": "ABSOLUTE",
                "cd": 4.0,
                "rl": 2.6,
                "x_current": [98.123456789012, 100.0, 102.0],
                "y_candidate": [98.223456789012, 100.1, 102.1],
                "prior_lot_drifts": []
            },
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::CREATED, "study f64 precision lỗi: {s1}");
    let study_id = s1["data"]["id"].as_str().unwrap();

    let (st, s1_up) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/validation/dossiers/{dossier_id}/studies"),
        Some(&admin),
        Some(json!({
            "protocol_code": "ep26_ed2",
            "is_sample_data": false,
            "display_order": 5,
            "input_payload": ep26_pass_payload(),
            "run_compute": true
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "upsert study lỗi: {s1_up}");
    assert_eq!(s1_up["data"]["id"], study_id);
    assert_eq!(s1_up["data"]["display_order"], 5);

    let (st, list) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/validation/dossiers?status=REVIEW&q=VAL-CRUD-{suffix}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK, "list dossiers lỗi: {list}");
    assert_eq!(list["data"]["total"], 1);
    assert_eq!(list["data"]["items"][0]["study_count"], 1);

    let (st, _) = send_req(
        &app,
        Method::DELETE,
        &format!("/api/v1/validation/studies/{study_id}"),
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st, StatusCode::OK);
}
