use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tower::ServiceExt;
use vietqora_api::{AppState, Config, build_router};

const PASSWORD: &str = "VietqoraDemo#2026";

fn app() -> Router {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("local test configuration");
    let state = AppState::from_config(&cfg).expect("local test state");
    build_router(state, &cfg.cors_allowed_origins)
}

async fn request(
    app: &Router,
    method: Method,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(token) = token {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {token}"));
    }
    let req = if let Some(body) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(body.to_string()))
            .expect("request")
    } else {
        builder.body(Body::empty()).expect("request")
    };
    let response = app.clone().oneshot(req).await.expect("router response");
    let status = response.status();
    let bytes = axum::body::to_bytes(response.into_body(), 2 * 1024 * 1024)
        .await
        .expect("body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({})),
    )
}

async fn login(app: &Router, code: &str) -> String {
    let (status, body) = request(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": code, "password": PASSWORD })),
    )
    .await;
    assert_eq!(status, StatusCode::OK, "login {code}: {body}");
    body["data"]["access_token"]
        .as_str()
        .expect("access token")
        .to_owned()
}

async fn find_user_by_code(app: &Router, admin_token: &str, code: &str) -> (String, Value) {
    let (status, body) = request(
        app,
        Method::GET,
        "/api/v1/system-admin/users",
        Some(admin_token),
        None,
    )
    .await;
    assert_eq!(status, StatusCode::OK, "list users: {body}");
    let user = body["data"]["users"]
        .as_array()
        .expect("users array")
        .iter()
        .find(|u| u["employee_code"].as_str() == Some(code))
        .expect("seeded user exists");
    (
        user["id"].as_str().expect("user id").to_owned(),
        user["scoped_permissions"].clone(),
    )
}

#[tokio::test]
async fn per_page_permissions_enforce_none_view_and_viewer_constraints() {
    let app = app();
    let admin = login(&app, "LABA-ADM").await;
    let staff = login(&app, "LABA-KTV").await;
    let viewer = login(&app, "LABA-VWR").await;

    let (ktv_id, ktv_orig_scoped) = find_user_by_code(&app, &admin, "LABA-KTV").await;
    let (vwr_id, vwr_orig_scoped) = find_user_by_code(&app, &admin, "LABA-VWR").await;

    // 1. Unknown page key rejected with 422
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{ktv_id}"),
        Some(&admin),
        Some(json!({
            "scoped_permissions": {
                "page_permissions": { "nonexistent-page": "NONE" }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 2. VIEWER cannot receive EDIT (422)
    let (st, _) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{vwr_id}"),
        Some(&admin),
        Some(json!({
            "scoped_permissions": {
                "page_permissions": { "iqc": "EDIT" }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::UNPROCESSABLE_ENTITY);

    // 3. Set KTV: hiv-dossier=NONE, slides=NONE, iqc=VIEW; set VWR: hiv-dossier=NONE
    let (st, body) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{ktv_id}"),
        Some(&admin),
        Some(json!({
            "scoped_permissions": {
                "iso2429_chapters": [],
                "hiv_drawers": [],
                "knowledge_mods": [],
                "documents_editor": false,
                "page_permissions": {
                    "hiv-dossier": "NONE",
                    "slides": "NONE",
                    "iqc": "VIEW"
                }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "patch ktv: {body}");

    let (st, body) = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{vwr_id}"),
        Some(&admin),
        Some(json!({
            "scoped_permissions": {
                "page_permissions": { "hiv-dossier": "NONE" }
            }
        })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "patch viewer: {body}");

    // 4. Verify live enforcement for KTV and VIEWER
    let (st_hiv_ktv, _) = request(
        &app,
        Method::GET,
        "/api/v1/hiv-dossier/cabinets/2026",
        Some(&staff),
        None,
    )
    .await;
    let (st_slides_ktv, _) = request(
        &app,
        Method::GET,
        "/api/v1/knowledge/items?module_code=MOD-005",
        Some(&staff),
        None,
    )
    .await;
    let (st_iqc_get, _) =
        request(&app, Method::GET, "/api/v1/iqc/chains", Some(&staff), None).await;
    let (st_iqc_post, _) = request(
        &app,
        Method::POST,
        "/api/v1/iqc/runs",
        Some(&staff),
        Some(json!({})),
    )
    .await;
    let (st_hiv_vwr, _) = request(
        &app,
        Method::GET,
        "/api/v1/hiv-dossier/cabinets/2026",
        Some(&viewer),
        None,
    )
    .await;

    // Always restore seeded users before asserting so DB remains clean
    let _ = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{ktv_id}"),
        Some(&admin),
        Some(json!({ "scoped_permissions": ktv_orig_scoped })),
    )
    .await;
    let _ = request(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{vwr_id}"),
        Some(&admin),
        Some(json!({ "scoped_permissions": vwr_orig_scoped })),
    )
    .await;

    assert_eq!(st_hiv_ktv, StatusCode::FORBIDDEN);
    assert_eq!(st_slides_ktv, StatusCode::FORBIDDEN);
    assert_eq!(st_iqc_get, StatusCode::OK);
    assert_eq!(st_iqc_post, StatusCode::FORBIDDEN);
    assert_eq!(st_hiv_vwr, StatusCode::FORBIDDEN);
}
