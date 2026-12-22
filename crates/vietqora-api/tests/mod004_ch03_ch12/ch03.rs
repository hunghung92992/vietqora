use crate::{login, req, setup};
use axum::http::{Method, StatusCode};
use serde_json::json;
use uuid::Uuid;

#[tokio::test]
async fn mod004_ch03_personnel_matrix_and_rbac_http() {
    let (app, state) = setup();
    let (admin, staff, viewer, admin_b) = (
        login(&app, "LABA-ADM").await,
        login(&app, "LABA-KTV").await,
        login(&app, "LABA-VWR").await,
        login(&app, "LABB-ADM").await,
    );
    let staff_uid: Uuid =
        sqlx::query_scalar("SELECT id FROM public.users WHERE employee_code='LABA-KTV'")
            .fetch_one(&state.db)
            .await
            .expect("staff uid");

    let (st1, p1) = req(
        &app,
        Method::POST,
        "/api/v1/iso2429/personnel",
        Some(&admin),
        Some(json!({
            "user_id": staff_uid,
            "full_name_display": "KTV Test 51B2",
            "joined_date": "2026-01-01",
            "position_title": "KTV",
            "department": "Hoa sinh"
        })),
    )
    .await;
    assert_eq!(st1, StatusCode::OK, "create p1: {p1}");
    let p1_id = p1["data"]["id"].as_str().expect("p1 id");
    let (st2, _) = req(
        &app,
        Method::POST,
        "/api/v1/iso2429/personnel",
        Some(&admin),
        Some(json!({
            "full_name_display": "Ho tro tiep nhan 51B2",
            "joined_date": "2026-01-10",
            "position_title": "Tiep nhan",
            "department": "Tiep don"
        })),
    )
    .await;
    assert_eq!(st2, StatusCode::OK);

    // VIEWER denied on personnel + matrix; LAB_STAFF sees only own profile and cannot self-verify
    assert_eq!(
        req(
            &app,
            Method::GET,
            "/api/v1/iso2429/personnel",
            Some(&viewer),
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        req(
            &app,
            Method::GET,
            "/api/v1/iso2429/personnel/matrix?year=2026",
            Some(&viewer),
            None
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let (st_sl, sl) = req(
        &app,
        Method::GET,
        "/api/v1/iso2429/personnel",
        Some(&staff),
        None,
    )
    .await;
    assert_eq!(st_sl, StatusCode::OK);
    assert!(
        sl["data"]
            .as_array()
            .expect("arr")
            .iter()
            .all(|p| p["user_id"] == staff_uid.to_string())
    );
    let dos_url = format!("/api/v1/iso2429/personnel/{p1_id}/dossiers");
    assert_eq!(
        req(
            &app,
            Method::POST,
            &dos_url,
            Some(&staff),
            Some(json!({"record_kind": "DEGREE", "evidence_scope": "MULTI_YEAR", "valid_from_year": 2026, "status": "VERIFIED"}))
        )
        .await
        .0,
        StatusCode::FORBIDDEN
    );
    let (st_sub, dos) = req(
        &app,
        Method::POST,
        &dos_url,
        Some(&staff),
        Some(json!({"record_kind": "DEGREE", "evidence_scope": "MULTI_YEAR", "valid_from_year": 2026, "status": "SUBMITTED"})),
    )
    .await;
    assert_eq!(st_sub, StatusCode::OK, "submit: {dos}");
    let dos_id = dos["data"]["id"].as_str().expect("dos id");
    assert_eq!(
        req(
            &app,
            Method::PATCH,
            &format!("{dos_url}/{dos_id}"),
            Some(&admin),
            Some(json!({"status": "VERIFIED"}))
        )
        .await
        .0,
        StatusCode::OK
    );
    let (st_mat, mat) = req(
        &app,
        Method::GET,
        "/api/v1/iso2429/personnel/matrix?year=2026",
        Some(&admin),
        None,
    )
    .await;
    assert_eq!(st_mat, StatusCode::OK, "matrix: {mat}");
    assert!(mat["data"]["verified_count"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(
        req(&app, Method::GET, &dos_url, Some(&admin_b), None)
            .await
            .0,
        StatusCode::NOT_FOUND
    );
}
