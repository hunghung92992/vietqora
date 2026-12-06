//! Kiểm thử tích hợp phân hệ `MOD-017` (`/api/v1/system-admin/*`) và Cổng Quản trị Đa Lab
//! (`/api/v1/super/*`) với cụm Supabase cục bộ (RLS + `TenantTx`).

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::{AppState, Config, build_router};

const SEED_PASSWORD: &str = "VietqoraDemo#2026";
const SYSTEM_TENANT_ID: &str = "00000000-0000-4000-8000-000000000001";
const LAB_A_ID: &str = "11111111-0000-4000-8000-000000000001";
const ADMIN_B_USER_ID: &str = "22222222-0000-4000-8000-000000000011";

fn test_env() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("cấu hình .env cục bộ phải đầy đủ");
    let state = AppState::from_config(&cfg).expect("khởi tạo AppState");
    let app = build_router(state.clone(), &cfg.cors_allowed_origins);
    (app, state)
}

async fn send_req(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    super_session_id: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
    }
    if let Some(sid) = super_session_id {
        builder = builder.header("x-super-session-id", sid);
    }
    let req = if let Some(b) = body {
        builder
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(b.to_string()))
            .unwrap()
    } else {
        builder.body(Body::empty()).unwrap()
    };

    let res = app.clone().oneshot(req).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, parsed)
}

async fn login_token(app: &Router, identifier: &str, password: &str) -> String {
    let (st, body) = send_req(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        None,
        Some(json!({ "identifier": identifier, "password": password })),
    )
    .await;
    assert_eq!(st, StatusCode::OK, "login {identifier} lỗi: {body}");
    body["data"]["access_token"].as_str().unwrap().to_owned()
}

fn rand_tag() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_ascii_uppercase()
}

async fn soft_delete_temp_tenant(db: &PgPool, tenant_id: Uuid) {
    let _ = sqlx::query("UPDATE public.users SET is_active = false WHERE tenant_id = $1")
        .bind(tenant_id)
        .execute(db)
        .await;
    let _ = sqlx::query("UPDATE public.tenants SET deleted_at = now() WHERE id = $1")
        .bind(tenant_id)
        .execute(db)
        .await;
}

async fn deactivate_temp_user(db: &PgPool, user_id: Uuid) {
    let _ = sqlx::query("UPDATE public.users SET is_active = false WHERE id = $1")
        .bind(user_id)
        .execute(db)
        .await;
}

// =============================================================================
// 1. SUPER_ADMIN duyệt Lab mới, cấu hình gói & chuyển ngữ cảnh qua Super Lab Switcher
// =============================================================================

#[tokio::test]
async fn super_admin_approves_new_lab_and_switches_lab_context_safely() {
    let (app, state) = test_env();
    let super_tok = login_token(&app, "super@vietqora.local", SEED_PASSWORD).await;
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;

    // Non-Super bị chặn 403 trên `/api/v1/super/*`
    let (st_forbid, _) = send_req(
        &app,
        Method::GET,
        "/api/v1/super/labs",
        Some(&admin_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_forbid, StatusCode::FORBIDDEN);

    // 1. Đăng ký Lab mới PENDING
    let tag = rand_tag();
    let lab_code = format!("LAB-S{tag}");
    let owner_email = format!("super.test.{}@vietqora.local", tag.to_ascii_lowercase());
    let owner_pwd = format!("Vietqora#{tag}9");

    let (st_reg, body_reg) = send_req(
        &app,
        Method::POST,
        "/api/v1/auth/register-lab",
        None,
        None,
        Some(json!({
            "code": lab_code,
            "name": format!("Khoa XN Duyet Moi {tag}"),
            "admin_email": owner_email,
            "admin_full_name": "Admin Lab Moi",
            "admin_password": owner_pwd
        })),
    )
    .await;
    assert_eq!(st_reg, StatusCode::CREATED, "register-lab lỗi: {body_reg}");
    let new_lab_id = Uuid::parse_str(body_reg["data"]["tenant"]["id"].as_str().unwrap()).unwrap();

    // 2. Super xem danh sách Lab PENDING và duyệt sang ACTIVE + cấu hình gói
    let (st_list, body_list) = send_req(
        &app,
        Method::GET,
        "/api/v1/super/labs?status=PENDING",
        Some(&super_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_list, StatusCode::OK);
    let labs_arr = body_list["data"]["labs"].as_array().unwrap();
    assert!(
        labs_arr
            .iter()
            .any(|l| l["id"].as_str() == Some(&new_lab_id.to_string())),
        "Lab mới đăng ký phải xuất hiện trong danh sách PENDING"
    );

    let (st_approve, body_approve) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/super/labs/{new_lab_id}/status"),
        Some(&super_tok),
        None,
        Some(json!({
            "status": "ACTIVE",
            "plan_code": "PRO_1Y",
            "storage_quota_gb": 200,
            "max_users": 80,
            "enabled_modules": ["MOD-001", "MOD-003", "MOD-014", "MOD-017", "MOD-018"]
        })),
    )
    .await;
    assert_eq!(st_approve, StatusCode::OK, "PATCH duyệt Lab lỗi: {body_approve}");
    assert_eq!(body_approve["data"]["status"], "ACTIVE");
    assert_eq!(body_approve["data"]["plan_code"], "PRO_1Y");
    assert_eq!(body_approve["data"]["storage_quota_gb"], 200);
    assert_eq!(body_approve["data"]["max_users"], 80);

    // 2b. Super khởi tạo trực tiếp Lab mới qua `POST /api/v1/super/labs`
    let tag2 = rand_tag();
    let direct_code = format!("LAB-D{tag2}");
    let direct_email = format!("direct.{}@vietqora.local", tag2.to_ascii_lowercase());
    let direct_pwd = format!("Vietqora#{tag2}9");
    let (st_direct, body_direct) = send_req(
        &app,
        Method::POST,
        "/api/v1/super/labs",
        Some(&super_tok),
        None,
        Some(json!({
            "code": direct_code,
            "name": format!("Khoa XN Khoi Tao Truc Tiep {tag2}"),
            "admin_email": direct_email,
            "admin_full_name": "Admin Truc Tiep",
            "admin_password": direct_pwd,
            "plan_code": "PRO_2Y",
            "max_users": 60,
            "storage_quota_gb": 150
        })),
    )
    .await;
    assert_eq!(st_direct, StatusCode::CREATED, "POST /super/labs lỗi: {body_direct}");
    assert_eq!(body_direct["data"]["lab"]["status"], "ACTIVE");
    assert_eq!(body_direct["data"]["lab"]["plan_code"], "PRO_2Y");
    let direct_lab_id = Uuid::parse_str(body_direct["data"]["lab"]["id"].as_str().unwrap()).unwrap();
    let _direct_owner_tok = login_token(&app, &direct_email, &direct_pwd).await;

    // Chủ Lab mới giờ đăng nhập thành công
    let _owner_tok = login_token(&app, &owner_email, &owner_pwd).await;

    // 3. Super chuyển ngữ cảnh sang LAB-A qua `POST /api/v1/super/switch-lab`
    let (st_sw, body_sw) = send_req(
        &app,
        Method::POST,
        "/api/v1/super/switch-lab",
        Some(&super_tok),
        None,
        Some(json!({
            "target_tenant_id": LAB_A_ID,
            "reason": "Ho tro kiem tra nhan su va cau hinh Lab A"
        })),
    )
    .await;
    assert_eq!(st_sw, StatusCode::OK, "switch-lab lỗi: {body_sw}");
    let session_id = body_sw["data"]["session_id"].as_str().unwrap().to_owned();
    assert_eq!(body_sw["data"]["tenant_code"], "LAB-A");

    // Gọi `/api/v1/me` kèm `X-Super-Session-Id` -> ngữ cảnh trỏ đúng về LAB-A
    let (st_me, body_me) = send_req(
        &app,
        Method::GET,
        "/api/v1/me",
        Some(&super_tok),
        Some(&session_id),
        None,
    )
    .await;
    assert_eq!(st_me, StatusCode::OK);
    assert_eq!(body_me["data"]["tenant"]["id"], LAB_A_ID);
    assert_eq!(body_me["data"]["super_context"]["session_id"], session_id);

    // Gọi `GET /api/v1/system-admin/users` trong ngữ cảnh Super Lab Switcher -> chỉ thấy user Lab A
    let (st_users, body_users) = send_req(
        &app,
        Method::GET,
        "/api/v1/system-admin/users",
        Some(&super_tok),
        Some(&session_id),
        None,
    )
    .await;
    assert_eq!(st_users, StatusCode::OK, "super xem user Lab A lỗi: {body_users}");
    let users = body_users["data"]["users"].as_array().unwrap();
    assert!(users.iter().any(|u| u["email"] == "admin.a@vietqora.local"));
    assert!(
        users
            .iter()
            .all(|u| u["tenant_id"].as_str() == Some(LAB_A_ID)),
        "khi vào Lab A chỉ được thấy user thuộc Lab A"
    );

    // 4. Thoát Lab (`POST /api/v1/super/exit-lab`) -> đóng phiên & quay về SYSTEM
    let (st_exit, body_exit) = send_req(
        &app,
        Method::POST,
        "/api/v1/super/exit-lab",
        Some(&super_tok),
        Some(&session_id),
        Some(json!({ "session_id": session_id })),
    )
    .await;
    assert_eq!(st_exit, StatusCode::OK, "exit-lab lỗi: {body_exit}");
    assert_eq!(body_exit["data"]["exited"], true);
    assert!(body_exit["data"]["closed_sessions"].as_u64().unwrap() >= 1);

    // Gọi lại với `X-Super-Session-Id` đã đóng -> bị chặn 403
    let (st_stale, _) = send_req(
        &app,
        Method::GET,
        "/api/v1/me",
        Some(&super_tok),
        Some(&session_id),
        None,
    )
    .await;
    assert_eq!(st_stale, StatusCode::FORBIDDEN);

    // Gọi `/api/v1/me` bình thường -> quay về tenant SYSTEM, `super_context` = null
    let (st_me_after, body_me_after) = send_req(
        &app,
        Method::GET,
        "/api/v1/me",
        Some(&super_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_me_after, StatusCode::OK);
    assert_eq!(body_me_after["data"]["tenant"]["id"], SYSTEM_TENANT_ID);
    assert!(body_me_after["data"]["super_context"].is_null());

    soft_delete_temp_tenant(&state.db, new_lab_id).await;
    soft_delete_temp_tenant(&state.db, direct_lab_id).await;
}

// =============================================================================
// 2. LAB_ADMIN quản lý nhân sự + 7 flags + scoped_permissions & cách ly chéo Lab A <-> Lab B
// =============================================================================

#[tokio::test]
async fn lab_admin_manages_users_two_layer_rbac_and_isolated_from_other_labs() {
    let (app, state) = test_env();
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let staff_a_tok = login_token(&app, "staff.a@vietqora.local", SEED_PASSWORD).await;

    // 2a. LAB_STAFF bị chặn 403 trên `/api/v1/system-admin/users`
    let (st_staff, _) = send_req(
        &app,
        Method::GET,
        "/api/v1/system-admin/users",
        Some(&staff_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_staff, StatusCode::FORBIDDEN);

    // 2b. LAB_ADMIN Lab A chỉ thấy user Lab A, tuyệt đối không thấy user Lab B (RLS + TenantTx)
    let (st_list, body_list) = send_req(
        &app,
        Method::GET,
        "/api/v1/system-admin/users",
        Some(&admin_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_list, StatusCode::OK);
    let users = body_list["data"]["users"].as_array().unwrap();
    assert!(users.iter().any(|u| u["email"] == "admin.a@vietqora.local"));
    assert!(
        users
            .iter()
            .all(|u| u["tenant_id"].as_str() == Some(LAB_A_ID)),
        "LAB_ADMIN Lab A không được thấy bất kỳ user nào của Lab B"
    );
    assert!(!users.iter().any(|u| u["email"] == "admin.b@vietqora.local"));

    // 2c. LAB_ADMIN Lab A cố PATCH user của Lab B -> bị 404 (cách ly RLS) và user Lab B không đổi
    let (st_cross, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{ADMIN_B_USER_ID}"),
        Some(&admin_a_tok),
        None,
        Some(json!({ "full_name": "Pwned By Lab A", "is_active": false })),
    )
    .await;
    assert_eq!(st_cross, StatusCode::NOT_FOUND);

    let (admin_b_active, admin_b_name): (bool, String) =
        sqlx::query_as("SELECT is_active, full_name FROM public.users WHERE id = $1")
            .bind(Uuid::parse_str(ADMIN_B_USER_ID).unwrap())
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert!(admin_b_active);
    assert_ne!(admin_b_name, "Pwned By Lab A");

    // 2d. LAB_ADMIN không thể tạo hoặc nâng quyền lên SUPER_ADMIN -> 403
    let (st_esc_create, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/system-admin/users",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "email": format!("esc.{}@vietqora.local", rand_tag().to_ascii_lowercase()),
            "password": "Password#2026",
            "full_name": "Escalation Attempt",
            "role": "SUPER_ADMIN"
        })),
    )
    .await;
    assert_eq!(st_esc_create, StatusCode::FORBIDDEN);

    // 2e. Tạo thành viên mới với 7 flags & scoped_permissions -> đăng nhập và kiểm chứng `/api/v1/me`
    let tag = rand_tag();
    let new_email = format!("qa.{}@vietqora.local", tag.to_ascii_lowercase());
    let new_pwd = format!("Vietqora#{tag}9");
    let new_emp = format!("QA-{tag}");

    let (st_create, body_create) = send_req(
        &app,
        Method::POST,
        "/api/v1/system-admin/users",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "email": new_email,
            "password": new_pwd,
            "full_name": "QA Phan Quyen 2 Lop",
            "employee_code": new_emp,
            "role": "QA",
            "permission_flags": ["VIEW_INVENTORY_FINANCIAL", "VIEW_EXPORT_AUDIT_LOGS"],
            "scoped_permissions": {
                "iso2429_chapters": [1, 2, 12],
                "knowledge_mods": ["MOD-005", "MOD-008"],
                "documents_editor": true
            }
        })),
    )
    .await;
    assert_eq!(st_create, StatusCode::CREATED, "tạo QA user lỗi: {body_create}");
    let new_uid = Uuid::parse_str(body_create["data"]["id"].as_str().unwrap()).unwrap();

    // Không được nâng quyền user này lên SUPER_ADMIN qua PATCH
    let (st_esc_patch, _) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{new_uid}"),
        Some(&admin_a_tok),
        None,
        Some(json!({ "role": "SUPER_ADMIN" })),
    )
    .await;
    assert_eq!(st_esc_patch, StatusCode::FORBIDDEN);

    // Cập nhật vai trò lên TRUONG_KHOA + thêm cờ `REOPEN_LOCKED_PERIOD`
    let (st_upd, body_upd) = send_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{new_uid}"),
        Some(&admin_a_tok),
        None,
        Some(json!({
            "role": "TRUONG_KHOA",
            "permission_flags": ["VIEW_INVENTORY_FINANCIAL", "REOPEN_LOCKED_PERIOD", "APPROVE_VALIDATION_DOSSIER"],
            "scoped_permissions": {
                "iso2429_chapters": [1, 2, 3, 12],
                "knowledge_mods": ["MOD-005"],
                "documents_editor": true
            }
        })),
    )
    .await;
    assert_eq!(st_upd, StatusCode::OK, "cập nhật phân quyền lỗi: {body_upd}");
    assert_eq!(body_upd["data"]["role"], "TRUONG_KHOA");

    // Đăng nhập bằng tài khoản mới qua Mã NV và xác minh đầy đủ cờ quyền trên `/api/v1/me`
    let new_tok = login_token(&app, &new_emp, &new_pwd).await;
    let (st_me, body_me) = send_req(&app, Method::GET, "/api/v1/me", Some(&new_tok), None, None).await;
    assert_eq!(st_me, StatusCode::OK);
    assert_eq!(body_me["data"]["role"], "TRUONG_KHOA");
    assert_eq!(body_me["data"]["scoped_permissions"]["documents_editor"], true);
    let flags = body_me["data"]["permission_flags"].as_array().unwrap();
    assert!(flags.iter().any(|f| f == "REOPEN_LOCKED_PERIOD"));
    assert!(flags.iter().any(|f| f == "APPROVE_VALIDATION_DOSSIER"));

    deactivate_temp_user(&state.db, new_uid).await;
}

// =============================================================================
// 3. Cấu hình Lab & Bảo mật (`GET/PATCH /api/v1/system-admin/lab-settings`)
// =============================================================================

#[tokio::test]
async fn lab_admin_reads_and_updates_lab_settings() {
    let (app, state) = test_env();
    let tag = rand_tag();
    let lab_code = format!("LAB-C{tag}");
    let owner_email = format!("cfg.{}@vietqora.local", tag.to_ascii_lowercase());
    let owner_pwd = format!("Vietqora#{tag}9");

    // Tạo Lab mới & Super kích hoạt để không làm bẩn cấu hình Lab A mẫu
    let (st_reg, body_reg) = send_req(
        &app,
        Method::POST,
        "/api/v1/auth/register-lab",
        None,
        None,
        Some(json!({
            "code": lab_code,
            "name": format!("Khoa XN Cau Hinh {tag}"),
            "admin_email": owner_email,
            "admin_full_name": "Admin Cau Hinh",
            "admin_password": owner_pwd
        })),
    )
    .await;
    assert_eq!(st_reg, StatusCode::CREATED);
    let lab_id = Uuid::parse_str(body_reg["data"]["tenant"]["id"].as_str().unwrap()).unwrap();

    let super_tok = login_token(&app, "super@vietqora.local", SEED_PASSWORD).await;
    let (st_act, _) = send_req(
        &app,
        Method::POST,
        &format!("/api/v1/super/labs/{lab_id}/status"),
        Some(&super_tok),
        None,
        Some(json!({ "status": "ACTIVE" })),
    )
    .await;
    assert_eq!(st_act, StatusCode::OK);

    let owner_tok = login_token(&app, &owner_email, &owner_pwd).await;

    // GET lab-settings
    let (st_get, body_get) = send_req(
        &app,
        Method::GET,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_get, StatusCode::OK);
    assert_eq!(body_get["data"]["code"], lab_code);

    // PATCH lab-settings với cấu hình hợp lệ
    let (st_patch, body_patch) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({
            "name": format!("Khoa Xet Nghiem Da Cap Nhat {tag}"),
            "sop_footer": "XN.QTQL.016-BM.01 — Ban hanh 02",
            "auto_lock_minutes": 30,
            "require_2fa": true,
            "quiet_hours": { "enabled": true, "start": "22:00", "end": "06:00" }
        })),
    )
    .await;
    assert_eq!(st_patch, StatusCode::OK, "update lab-settings lỗi: {body_patch}");
    assert_eq!(
        body_patch["data"]["settings_json"]["sop_footer"],
        "XN.QTQL.016-BM.01 — Ban hanh 02"
    );
    assert_eq!(body_patch["data"]["settings_json"]["auto_lock_minutes"], 30);
    assert_eq!(body_patch["data"]["settings_json"]["require_2fa"], true);
    assert_eq!(
        body_patch["data"]["settings_json"]["quiet_hours"]["start"],
        "22:00"
    );

    // PATCH với `auto_lock_minutes` ngoài miền cho phép -> 422 VALIDATION_FAILED
    let (st_bad, body_bad) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({ "auto_lock_minutes": 1 })),
    )
    .await;
    assert_eq!(st_bad, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body_bad["code"], "VALIDATION_FAILED");

    // PATCH với `logo_s3_key` trỏ sang Lab khác, Path Traversal, staging hoặc SVG -> 422 VALIDATION_FAILED
    let (st_xtenant_logo, _) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({ "logo_s3_key": format!("{LAB_A_ID}/branding/stolen.png") })),
    )
    .await;
    assert_eq!(st_xtenant_logo, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_trav_logo, _) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({ "logo_s3_key": format!("{lab_id}/../other/logo.png") })),
    )
    .await;
    assert_eq!(st_trav_logo, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_svg_logo, _) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({ "logo_s3_key": format!("{lab_id}/branding/xss.svg") })),
    )
    .await;
    assert_eq!(st_svg_logo, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_staging_logo, _) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({ "logo_s3_key": format!("{lab_id}/_staging/tmp.png") })),
    )
    .await;
    assert_eq!(st_staging_logo, StatusCode::UNPROCESSABLE_ENTITY);

    // Chặn gán đường dẫn logo tùy ý chưa qua luồng 2 bước presign/commit (422)
    let (st_unverified_logo, _) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({ "logo_s3_key": format!("{lab_id}/branding/unverified.png") })),
    )
    .await;
    assert_eq!(st_unverified_logo, StatusCode::UNPROCESSABLE_ENTITY);

    // Chặn gắn tệp ảnh PNG đã COMMITTED từ phân hệ khác (MOD-012) làm logo cơ quan (422)
    let http = reqwest::Client::new();
    let png_1x1_mod12: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let png_mod12_sha = vietqora_storage::compute_sha256_hex(png_1x1_mod12);
    let (st_pre_m12, body_pre_m12) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&owner_tok),
        None,
        Some(json!({
            "owner_module": "MOD-012",
            "owner_id": Uuid::new_v4(),
            "file_name": "capa-photo.png",
            "mime_type": "image/png",
            "file_size_bytes": png_1x1_mod12.len(),
            "client_sha256": png_mod12_sha,
        })),
    )
    .await;
    assert_eq!(st_pre_m12, StatusCode::OK);
    let m12_fid = body_pre_m12["data"]["file_id"].as_str().unwrap();
    let m12_url = body_pre_m12["data"]["upload_url"].as_str().unwrap();
    let m12_key = body_pre_m12["data"]["s3_key"].as_str().unwrap().to_owned();
    assert!(
        http.put(m12_url)
            .header("Content-Type", "image/png")
            .body(png_1x1_mod12.to_vec())
            .send()
            .await
            .unwrap()
            .status()
            .is_success()
    );
    let (st_cm_m12, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&owner_tok),
        None,
        Some(json!({ "file_id": m12_fid })),
    )
    .await;
    assert_eq!(st_cm_m12, StatusCode::CREATED);
    let (st_xmod_logo, _) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({ "logo_s3_key": m12_key })),
    )
    .await;
    assert_eq!(
        st_xmod_logo,
        StatusCode::UNPROCESSABLE_ENTITY,
        "không được gắn tệp từ phân hệ khác (MOD-012) làm logo cơ quan"
    );
    if let Some(storage) = state.storage.as_ref() {
        let _ = storage.delete_object(&m12_key).await;
    }

    // Chặn SVG, PDF và tệp > 2MB ngay ở /files/presign khi slot_code = LAB_LOGO
    let png_1x1: &[u8] = &[
        0x89, 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0x00, 0x00, 0x00, 0x0D, 0x49, 0x48, 0x44,
        0x52, 0x00, 0x00, 0x00, 0x01, 0x00, 0x00, 0x00, 0x01, 0x08, 0x06, 0x00, 0x00, 0x00, 0x1F,
        0x15, 0xC4, 0x89, 0x00, 0x00, 0x00, 0x0A, 0x49, 0x44, 0x41, 0x54, 0x78, 0x9C, 0x63, 0x00,
        0x01, 0x00, 0x00, 0x05, 0x00, 0x01, 0x0D, 0x0A, 0x2D, 0xB4, 0x00, 0x00, 0x00, 0x00, 0x49,
        0x45, 0x4E, 0x44, 0xAE, 0x42, 0x60, 0x82,
    ];
    let png_sha = vietqora_storage::compute_sha256_hex(png_1x1);

    for (fname, mime, size) in [
        ("logo.svg", "image/svg+xml", png_1x1.len() as u64),
        ("doc.pdf", "application/pdf", png_1x1.len() as u64),
        ("huge.png", "image/png", 2 * 1024 * 1024 + 1),
    ] {
        let (st_rej, _) = send_req(
            &app,
            Method::POST,
            "/api/v1/files/presign",
            Some(&owner_tok),
            None,
            Some(json!({
                "owner_module": "MOD-017",
                "owner_id": lab_id,
                "slot_code": "LAB_LOGO",
                "file_name": fname,
                "mime_type": mime,
                "file_size_bytes": size,
                "client_sha256": png_sha,
            })),
        )
        .await;
        assert_eq!(
            st_rej,
            StatusCode::UNPROCESSABLE_ENTITY,
            "phải chặn 422 cho logo ({fname}, {mime}, {size})"
        );
    }

    // Luồng đầy đủ 2 bước tải PNG logo (presign -> PUT S3 -> commit -> PATCH lab-settings -> GET /me)
    let (st_pre, body_pre) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&owner_tok),
        None,
        Some(json!({
            "owner_module": "MOD-017",
            "owner_id": lab_id,
            "slot_code": "LAB_LOGO",
            "file_name": "benh-vien-logo.png",
            "mime_type": "image/png",
            "file_size_bytes": png_1x1.len(),
            "client_sha256": png_sha,
        })),
    )
    .await;
    assert_eq!(st_pre, StatusCode::OK, "presign logo lỗi: {body_pre}");
    let logo_file_id = body_pre["data"]["file_id"].as_str().unwrap().to_owned();
    let logo_upload_url = body_pre["data"]["upload_url"].as_str().unwrap().to_owned();
    let logo_s3_key = body_pre["data"]["s3_key"].as_str().unwrap().to_owned();

    let put_res = http
        .put(&logo_upload_url)
        .header("Content-Type", "image/png")
        .body(png_1x1.to_vec())
        .send()
        .await
        .expect("PUT logo PNG lên S3");
    assert!(put_res.status().is_success());

    let (st_commit, body_commit) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&owner_tok),
        None,
        Some(json!({ "file_id": logo_file_id, "s3_key": logo_s3_key, "sha256": png_sha })),
    )
    .await;
    assert_eq!(st_commit, StatusCode::CREATED, "commit logo lỗi: {body_commit}");

    // PATCH với organization_name + logo_s3_key đã COMMITTED -> 200 OK & sinh logo_url Presigned GET
    let (st_ok_logo, body_ok_logo) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({
            "organization_name": "Bệnh viện Đa khoa Thử nghiệm",
            "logo_s3_key": logo_s3_key,
        })),
    )
    .await;
    assert_eq!(st_ok_logo, StatusCode::OK, "patch logo lỗi: {body_ok_logo}");
    assert_eq!(
        body_ok_logo["data"]["organization_name"],
        "Bệnh viện Đa khoa Thử nghiệm"
    );
    assert_eq!(body_ok_logo["data"]["logo_s3_key"], logo_s3_key);
    assert_eq!(body_ok_logo["data"]["settings_json"]["logo_s3_key"], logo_s3_key);
    let settings_logo_url = body_ok_logo["data"]["logo_url"]
        .as_str()
        .expect("lab-settings phải trả về logo_url Presigned GET");
    assert!(settings_logo_url.contains("X-Amz-Signature="));

    // GET /api/v1/me cũng phải trả organization_name + logo_url tải được đúng byte PNG gốc
    let (st_me, body_me) = send_req(
        &app,
        Method::GET,
        "/api/v1/me",
        Some(&owner_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_me, StatusCode::OK);
    assert_eq!(
        body_me["data"]["tenant"]["organization_name"],
        "Bệnh viện Đa khoa Thử nghiệm"
    );
    let me_logo_url = body_me["data"]["tenant"]["logo_url"]
        .as_str()
        .expect("/api/v1/me phải trả về tenant.logo_url");
    let fetched_bytes = http
        .get(me_logo_url)
        .send()
        .await
        .expect("tải ảnh logo từ Presigned GET URL")
        .bytes()
        .await
        .unwrap();
    assert_eq!(fetched_bytes.as_ref(), png_1x1);

    // Xóa logo bằng logo_s3_key = null -> logo_s3_key và logo_url trở về null
    let (st_clear, body_clear) = send_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&owner_tok),
        None,
        Some(json!({ "logo_s3_key": null })),
    )
    .await;
    assert_eq!(st_clear, StatusCode::OK, "xóa logo lỗi: {body_clear}");
    assert!(body_clear["data"]["logo_s3_key"].is_null());
    assert!(body_clear["data"]["logo_url"].is_null());

    if let Some(storage) = state.storage.as_ref() {
        let _ = storage.delete_object(&logo_s3_key).await;
    }

    soft_delete_temp_tenant(&state.db, lab_id).await;
}
