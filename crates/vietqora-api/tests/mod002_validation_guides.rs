//! PostgreSQL integration coverage for validation protocol guide overrides.
use axum::http::{Method, StatusCode};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;
const TEST_PASSWORD: &str = "VietqoraDemo#2026";

fn test_env() -> (axum::Router, vietqora_api::AppState) {
    dotenvy::from_filename("../../.env").ok();
    dotenvy::dotenv().ok();
    let cfg = vietqora_api::Config::from_env().expect("test config");
    let state = vietqora_api::AppState::from_config(&cfg).expect("test state");
    let app = vietqora_api::build_router(state.clone(), &cfg.cors_allowed_origins);
    (app, state)
}

async fn send_req(
    app: &axum::Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<serde_json::Value>,
) -> (StatusCode, serde_json::Value) {
    use axum::{
        body::Body,
        http::{Request, header},
    };
    use tower::ServiceExt;
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let request = match body {
        Some(value) => builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(value.to_string()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let response = app.clone().oneshot(request).await.unwrap();
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .unwrap();
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({})),
    )
}

async fn login_token(app: &axum::Router, identifier: &str) -> String {
    let (status, body) = send_req(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"identifier":identifier,"password":TEST_PASSWORD})),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {identifier}: {body}");
    body["data"]["access_token"]
        .as_str()
        .expect("access token")
        .to_owned()
}

#[tokio::test]
async fn guide_permissions_crud_video_validation_and_tenant_isolation() {
    let (app, state) = test_env();
    let admin = login_token(&app, "LABA-ADM").await;
    let qa = login_token(&app, "LABA-QA").await;
    let staff = login_token(&app, "LABA-KTV").await;
    let viewer = login_token(&app, "LABA-VWR").await;

    let default = json!({
        "section_ref":"CLSI EP15-A3 section 5", "sample_prep_title":"Prepare pooled control",
        "principles":["Measure five replicates"], "records_to_keep":["QC result"],
        "video_title":"Protocol overview", "video_duration_hint":"5 min",
        "video_source_type":"URL", "video_url":"https://media.example.org/ep15"
    });
    let (status, _) = send_req(
        &app,
        Method::GET,
        "/api/v1/validation/guides",
        Some(&viewer),
        None,
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "guides are readable by VIEWER per route contract"
    );
    for token in [&staff, &viewer] {
        let (status, _) = send_req(
            &app,
            Method::POST,
            "/api/v1/validation/guides/EP15_A3/ensure",
            Some(token),
            None,
        )
        .await;
        assert_eq!(status, StatusCode::FORBIDDEN);
        let (status, _) = send_req(&app, Method::POST, "/api/v1/files/presign", Some(token), Some(json!({
            "owner_module":"MOD-002", "owner_id":"11111111-0000-4000-8000-000000000099",
            "slot_code":"VALIDATION_GUIDE_VIDEO", "file_name":"guide.mp4", "mime_type":"video/mp4",
            "file_size_bytes":12, "sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        }))).await;
        assert_eq!(status, StatusCode::FORBIDDEN);
    }

    for (token, tag) in [(&admin, "ADMIN"), (&qa, "QA")] {
        run_guide_cycle(&app, &state.db, token, tag, &default).await;
    }
    let edit_email = format!("guide.editor.{}@vietqora.local", Uuid::new_v4().simple());
    let (created, editor_body) = send_req(
        &app,
        Method::POST,
        "/api/v1/system-admin/users",
        Some(&admin),
        Some(json!({
            "email":edit_email, "password":TEST_PASSWORD, "full_name":"Guide Editor",
            "employee_code":format!("GE-{}", Uuid::new_v4().simple()), "role":"LAB_STAFF",
            "scoped_permissions":{"validation_guide_editor":true}
        })),
    )
    .await;
    assert_eq!(
        created,
        StatusCode::CREATED,
        "create scoped editor {editor_body}"
    );
    let viewer_email = format!("guide.viewer.{}@vietqora.local", Uuid::new_v4().simple());
    let (viewer_created, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/system-admin/users",
        Some(&admin),
        Some(json!({
            "email":viewer_email, "password":"GuideViewer#2026", "full_name":"Guide Viewer",
            "employee_code":format!("GV-{}", Uuid::new_v4().simple()), "role":"VIEWER",
            "scoped_permissions":{"validation_guide_editor":true}
        })),
    )
    .await;
    assert_eq!(viewer_created, StatusCode::CREATED);
    let viewer_created_user = sqlx::query_scalar::<_, Option<bool>>("SELECT (scoped_permissions->>'validation_guide_editor')::boolean FROM public.users WHERE email=$1")
        .bind(&viewer_email).fetch_one(&state.db).await.expect("viewer scope row");
    assert_ne!(
        viewer_created_user,
        Some(true),
        "VIEWER scoped flag must be forced false"
    );
    let editor = login_token(&app, &edit_email).await;
    run_guide_cycle(&app, &state.db, &editor, "EDITOR", &default).await;

    let (status, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/validation/guides/EP15_A3/ensure",
        Some(&qa),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    let (status, _) = send_req(
        &app,
        Method::PUT,
        "/api/v1/validation/guides/EP15_A3",
        Some(&qa),
        Some(json!({
            "section_ref":"Patient PID|1||", "sample_prep_title":"Prep", "principles":["p"],
            "records_to_keep":["r"], "video_title":"v", "video_duration_hint":"2 min",
            "video_source_type":"NONE"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);
    for unsafe_url in [
        "http://example.org/v",
        "https://127.0.0.1/v",
        "javascript:alert(1)",
        "https://u:p@example.org/v",
    ] {
        let mut payload = default.clone();
        payload["video_url"] = json!(unsafe_url);
        let (status, _) = send_req(
            &app,
            Method::PUT,
            "/api/v1/validation/guides/EP15_A3",
            Some(&qa),
            Some(payload),
        )
        .await;
        assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY, "URL {unsafe_url}");
    }
    let mut wrong_file = default.clone();
    wrong_file["video_source_type"] = json!("UPLOAD");
    wrong_file["video_file_id"] = json!("11111111-0000-4000-8000-000000000098");
    wrong_file.as_object_mut().unwrap().remove("video_url");
    let (status, _) = send_req(
        &app,
        Method::PUT,
        "/api/v1/validation/guides/EP15_A3",
        Some(&qa),
        Some(wrong_file),
    )
    .await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let (status, _) = send_req(&app, Method::POST, "/api/v1/files/presign", Some(&qa), Some(json!({
        "owner_module":"MOD-002", "owner_id":"11111111-0000-4000-8000-000000000099",
        "slot_code":"DOSSIER_EVIDENCE", "file_name":"bad.mp4", "mime_type":"video/mp4",
        "file_size_bytes":12, "sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
    }))).await;
    assert_eq!(status, StatusCode::UNPROCESSABLE_ENTITY);

    let lab_b_admin = login_token(&app, "LABB-ADM").await;
    let (status, other_lab) = send_req(
        &app,
        Method::GET,
        "/api/v1/validation/guides",
        Some(&lab_b_admin),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK);
    assert_eq!(other_lab["data"].as_array().map_or(0, Vec::len), 0);
}

async fn run_guide_cycle(
    app: &axum::Router,
    db: &PgPool,
    token: &str,
    label: &str,
    payload: &serde_json::Value,
) {
    let (status, guide) = send_req(
        app,
        Method::POST,
        "/api/v1/validation/guides/EP15_A3/ensure",
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "ensure {label}: {guide}");
    let id = guide["data"]["id"].as_str().expect("guide id");
    let mut upload_payload = payload.clone();
    upload_payload["video_source_type"] = json!("NONE");
    upload_payload.as_object_mut().unwrap().remove("video_url");
    let (status, _) = send_req(
        app,
        Method::PUT,
        "/api/v1/validation/guides/EP15_A3",
        Some(token),
        Some(upload_payload),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "put {label}");
    let (status, file) = send_req(
        app,
        Method::POST,
        "/api/v1/files/presign",
        Some(token),
        Some(json!({
            "owner_module":"MOD-002", "owner_id":id, "slot_code":"VALIDATION_GUIDE_VIDEO",
            "file_name":"guide.mp4", "mime_type":"video/mp4", "file_size_bytes":12,
            "sha256":"aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa"
        })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "presign {label}: {file}");
    let file_id = file["data"]["file_id"].as_str().expect("presigned file id");
    let cleanup = sqlx::query("DELETE FROM public.evidence_files WHERE id=$1")
        .bind(Uuid::parse_str(file_id).expect("uuid"))
        .execute(db)
        .await;
    assert!(cleanup.is_ok(), "pending file cleanup {label}");
    let (status, result) = send_req(
        app,
        Method::DELETE,
        "/api/v1/validation/guides/EP15_A3",
        Some(token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "delete {label}: {result}");
    assert_eq!(result["data"]["restored_default"], true);
}
