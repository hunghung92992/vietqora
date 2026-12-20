use crate::mod016_helpers::{json_body, login, send, setup};
use axum::http::{Method, StatusCode};

#[tokio::test]
async fn raw_multi_lab_permissions_and_anonymous_rankings() {
    let (app, _) = setup();
    let admin = login(&app, "LABA-ADM").await;
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;
    let (status, _, _) = send(
        &app,
        Method::GET,
        "/api/v1/reports/raw?format=json",
        Some(&staff),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::FORBIDDEN);
    let super_admin = login(&app, "SUP001").await;
    for token in [&admin, &staff, &viewer] {
        let (status, _, _) = send(
            &app,
            Method::GET,
            "/api/v1/reports/multi-lab",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }
    let (status, _, bytes) = send(
        &app,
        Method::GET,
        "/api/v1/reports/multi-lab",
        Some(&super_admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let body = json_body(&bytes);
    let labs = body["data"]["labs"].as_array().expect("labs");
    assert!(labs.iter().all(|lab| {
        lab["lab_code"]
            .as_str()
            .is_some_and(|s| s.starts_with("LAB-"))
    }));
    assert!(labs.iter().all(|lab| lab.get("rank").is_some()));
    let response_text = String::from_utf8_lossy(&bytes);
    assert!(!response_text.contains("Khoa Xét nghiệm"));
    assert!(!response_text.contains("VietQora Platform Administration"));
    assert!(!response_text.contains("Bệnh viện Đa khoa A"));
    assert!(!response_text.contains("Bệnh viện Chuyên khoa B"));
    for key in ["median_score", "p25_score", "p75_score"] {
        assert!(body["data"].get(key).is_some());
    }
    for format in ["csv", "json"] {
        let (status, _, _) = send(
            &app,
            Method::GET,
            &format!("/api/v1/reports/raw?format={format}"),
            Some(&viewer),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, headers, _) = send(
            &app,
            Method::GET,
            &format!("/api/v1/reports/raw?format={format}"),
            Some(&admin),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(
            headers.get("cache-control").and_then(|x| x.to_str().ok()),
            Some("no-store")
        );
        assert_eq!(
            headers
                .get("x-content-type-options")
                .and_then(|x| x.to_str().ok()),
            Some("nosniff")
        );
    }
}
