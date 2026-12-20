use crate::mod016_helpers::{login, send, setup};
use axum::http::{Method, StatusCode};
use chrono::Datelike;
use serde_json::json;

#[tokio::test]
async fn mod015_plan_and_calendar_exports_allow_viewer() {
    let (app, _) = setup();
    let admin = login(&app, "LABA-ADM").await;
    let viewer = login(&app, "LABA-VWR").await;
    let year = chrono::Utc::now().year() as i16;
    let (status, _, _) = send(&app, Method::PUT, &format!("/api/v1/calendar/annual-plans/{year}"), Some(&admin), Some(json!({"title":"Plan export","items_json":[{"name":"IQC","months":[1,4],"progress":25}]}))).await;
    assert_eq!(status, StatusCode::OK);
    for format in ["docx", "xlsx"] {
        let (status, headers, bytes) = send(
            &app,
            Method::GET,
            &format!("/api/v1/calendar/annual-plans/{year}/export?format={format}"),
            Some(&viewer),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::OK);
        assert_eq!(&bytes[..4], b"PK");
        assert_eq!(
            headers
                .get("x-content-type-options")
                .and_then(|x| x.to_str().ok()),
            Some("nosniff")
        );
        assert_eq!(
            headers.get("cache-control").and_then(|x| x.to_str().ok()),
            Some("no-store")
        );
    }
    let (status, _, _) = send(
        &app,
        Method::GET,
        "/api/v1/calendar/annual-plans/2201/export?format=docx",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    let (status, _, _) = send(
        &app,
        Method::GET,
        "/api/v1/calendar/annual-plans/2200/export?format=docx",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::NOT_FOUND);
    let (status, headers, bytes) = send(
        &app,
        Method::GET,
        &format!("/api/v1/calendar/monthly/export?year={year}&month=12"),
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(&bytes[..4], b"PK");
    assert_eq!(
        headers
            .get("x-content-type-options")
            .and_then(|x| x.to_str().ok()),
        Some("nosniff")
    );
    assert_eq!(
        headers.get("cache-control").and_then(|x| x.to_str().ok()),
        Some("no-store")
    );
}
