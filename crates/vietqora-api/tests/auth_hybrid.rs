//! Kiểm thử tích hợp Supabase Auth Hybrid (`Trang 00` — Bước 1.3) với cụm Supabase cục bộ.
//!
//! Chạy trong WSL2 khi Supabase cục bộ (`127.0.0.1:54321` & `127.0.0.1:54322`) đang bật:
//! `cargo test --workspace`

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use serde_json::{Value, json};
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::auth::{base32_decode, totp_code_at};
use vietqora_api::{AppState, Config, build_router};

const SEED_PASSWORD: &str = "VietqoraDemo#2026";
const LAB_A_ID: &str = "11111111-0000-4000-8000-000000000001";
const LAB_B_ID: &str = "22222222-0000-4000-8000-000000000001";

fn test_env() -> (Router, AppState) {
    // Nạp `.env` từ thư mục gốc workspace nếu đang chạy trong crate con
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg =
        Config::from_env().expect("cấu hình .env cục bộ phải đầy đủ DATABASE_URL & SUPABASE_*");
    let state = AppState::from_config(&cfg).expect("khởi tạo AppState");
    let app = build_router(state.clone(), &cfg.cors_allowed_origins);
    (app, state)
}

async fn json_req(
    app: &Router,
    method: Method,
    uri: &str,
    bearer: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, HeaderMapWrap, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(tok) = bearer {
        builder = builder.header(header::AUTHORIZATION, format!("Bearer {tok}"));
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
    let set_cookie = res
        .headers()
        .get(header::SET_COOKIE)
        .and_then(|v| v.to_str().ok())
        .map(str::to_owned);
    let bytes = axum::body::to_bytes(res.into_body(), 1024 * 1024)
        .await
        .unwrap();
    let parsed: Value = serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({}));
    (status, HeaderMapWrap { set_cookie }, parsed)
}

struct HeaderMapWrap {
    set_cookie: Option<String>,
}

async fn login_token(app: &Router, identifier: &str, password: &str) -> String {
    let (status, _, body) = json_req(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": identifier, "password": password })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::OK,
        "đăng nhập {identifier} thất bại: {body}"
    );
    body["data"]["access_token"]
        .as_str()
        .expect("phải có access_token")
        .to_owned()
}

fn rand_tag() -> String {
    Uuid::new_v4().simple().to_string()[..8].to_ascii_uppercase()
}

async fn create_temp_lab_user(
    app: &Router,
    admin_token: &str,
    role: &str,
    emp_code: &str,
) -> (Uuid, String, String) {
    let tag = rand_tag().to_ascii_lowercase();
    let email = format!("itest.{tag}@vietqora.local");
    let password = format!("Vietqora#{tag}9");
    let (status, _, body) = json_req(
        app,
        Method::POST,
        "/api/v1/system-admin/users",
        Some(admin_token),
        Some(json!({
            "email": email,
            "password": password,
            "full_name": format!("Test User {tag}"),
            "employee_code": emp_code,
            "role": role,
        })),
    )
    .await;
    assert_eq!(
        status,
        StatusCode::CREATED,
        "tạo user kiểm thử thất bại: {body}"
    );
    let uid = Uuid::parse_str(body["data"]["id"].as_str().unwrap()).unwrap();
    (uid, email, password)
}

async fn deactivate_temp_user(db: &PgPool, user_id: Uuid) {
    let _ = sqlx::query("UPDATE public.users SET is_active = false WHERE id = $1")
        .bind(user_id)
        .execute(db)
        .await;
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

// =============================================================================
// 1. Đăng nhập kép (Email & Mã NV từ seed.sql) + xử lý trùng Mã NV (`TENANT_CODE_REQUIRED`)
// =============================================================================

#[tokio::test]
async fn dual_login_email_and_employee_code_and_duplicate_code_requires_tenant_code() {
    let (app, state) = test_env();

    // 1a. Đăng nhập bằng Email mẫu (`staff.a@vietqora.local`)
    let (st_email, hdrs, body_email) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "identifier": "staff.a@vietqora.local",
            "password": SEED_PASSWORD
        })),
    )
    .await;
    assert_eq!(st_email, StatusCode::OK, "login email lỗi: {body_email}");
    assert_eq!(body_email["data"]["status"], "OK");
    assert_eq!(body_email["data"]["user"]["employee_code"], "LABA-KTV");
    assert_eq!(body_email["data"]["tenant"]["code"], "LAB-A");
    assert!(
        hdrs.set_cookie
            .as_deref()
            .unwrap_or_default()
            .contains("HttpOnly"),
        "phải gán cookie HttpOnly"
    );

    // 1b. Đăng nhập bằng Mã NV mẫu (`LABA-KTV`, không phân biệt hoa thường)
    let (st_emp, _, body_emp) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "identifier": "laba-ktv",
            "password": SEED_PASSWORD
        })),
    )
    .await;
    assert_eq!(st_emp, StatusCode::OK, "login mã NV lỗi: {body_emp}");
    let tok = body_emp["data"]["access_token"].as_str().unwrap();

    // Kiểm tra `/api/v1/me`
    let (st_me, _, body_me) = json_req(&app, Method::GET, "/api/v1/me", Some(tok), None).await;
    assert_eq!(st_me, StatusCode::OK);
    assert_eq!(body_me["data"]["role"], "LAB_STAFF");
    assert_eq!(body_me["data"]["tenant"]["id"], LAB_A_ID);
    assert_eq!(body_me["data"]["session_locked"], false);

    // 1c. Tạo 2 user ở Lab A và Lab B có cùng `employee_code` -> thiếu `tenant_code` phải trả 400 TENANT_CODE_REQUIRED
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let admin_b_tok = login_token(&app, "admin.b@vietqora.local", SEED_PASSWORD).await;
    let dup_code = format!("DUP-{}", rand_tag());
    let (uid_a, _, pwd_a) = create_temp_lab_user(&app, &admin_a_tok, "LAB_STAFF", &dup_code).await;
    let (uid_b, _, pwd_b) = create_temp_lab_user(&app, &admin_b_tok, "LAB_STAFF", &dup_code).await;

    // Không truyền tenant_code (ngay cả với mật khẩu sai) -> phải trả 400 TENANT_CODE_REQUIRED (không lộ mật khẩu)
    let (st_dup, _, body_dup) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "identifier": dup_code,
            "password": "WrongPassword123!"
        })),
    )
    .await;
    assert_eq!(st_dup, StatusCode::BAD_REQUEST);
    assert_eq!(body_dup["code"], "TENANT_CODE_REQUIRED");

    // Truyền tenant_code = LAB-A -> đăng nhập đúng tài khoản Lab A
    let (st_a, _, body_a) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "identifier": dup_code,
            "password": pwd_a,
            "tenant_code": "LAB-A"
        })),
    )
    .await;
    assert_eq!(
        st_a,
        StatusCode::OK,
        "login kèm tenant_code LAB-A lỗi: {body_a}"
    );
    assert_eq!(body_a["data"]["tenant"]["id"], LAB_A_ID);

    // Truyền tenant_code = LAB-B -> đăng nhập đúng tài khoản Lab B
    let (st_b, _, body_b) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({
            "identifier": dup_code,
            "password": pwd_b,
            "tenant_code": "LAB-B"
        })),
    )
    .await;
    assert_eq!(
        st_b,
        StatusCode::OK,
        "login kèm tenant_code LAB-B lỗi: {body_b}"
    );
    assert_eq!(body_b["data"]["tenant"]["id"], LAB_B_ID);

    deactivate_temp_user(&state.db, uid_a).await;
    deactivate_temp_user(&state.db, uid_b).await;
}

// =============================================================================
// 2. Chống dò mật khẩu 2 tầng: sai 5 lần (1 phút) & 11 lần (30 phút) xen kẽ Email <-> Mã NV
// =============================================================================

#[tokio::test]
async fn lockout_5_attempts_1m_and_11_attempts_30m_across_email_and_emp_code() {
    let (app, state) = test_env();
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let emp_code = format!("LCK-{}", rand_tag());
    let (uid, email, password) =
        create_temp_lab_user(&app, &admin_a_tok, "LAB_STAFF", &emp_code).await;

    // Lần 1..4: sai mật khẩu xen kẽ Email <-> Mã NV -> đều trả 401 INVALID_CREDENTIALS
    for attempt in 1..=4 {
        let ident = if attempt % 2 == 1 {
            email.as_str()
        } else {
            emp_code.as_str()
        };
        let (st, _, body) = json_req(
            &app,
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({ "identifier": ident, "password": "WrongPassword#1" })),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED, "lần {attempt} phải là 401");
        assert_eq!(body["code"], "INVALID_CREDENTIALS");
    }

    // Lần 5 (đổi sang Email) -> chạm mốc khóa 1 phút (429 ACCOUNT_LOCKED, retry_after <= 60)
    let (st_5, _, body_5) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": email, "password": "WrongPassword#5" })),
    )
    .await;
    assert_eq!(
        st_5,
        StatusCode::TOO_MANY_REQUESTS,
        "lần 5 phải bị 429: {body_5}"
    );
    assert_eq!(body_5["code"], "ACCOUNT_LOCKED");
    let retry_1m = body_5["errors"]["retry_after_seconds"].as_u64().unwrap();
    assert!(
        (1..=65).contains(&retry_1m),
        "khóa 1 phút bất thường: {retry_1m}"
    );

    // Đang trong thời gian khóa 1p: dù nhập đúng mật khẩu qua Mã NV vẫn bị chặn 429
    let (st_blocked, _, body_blocked) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": emp_code, "password": password })),
    )
    .await;
    assert_eq!(st_blocked, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body_blocked["code"], "ACCOUNT_LOCKED");

    // Giả lập hết 1 phút khóa (giữ nguyên failed_login_attempts = 5)
    sqlx::query(
        "UPDATE public.users SET locked_until = now() - interval '2 seconds' WHERE id = $1",
    )
    .bind(uid)
    .execute(&state.db)
    .await
    .unwrap();

    // Lần 6..10: sai tiếp xen kẽ Mã NV <-> Email -> trả 401
    for attempt in 6..=10 {
        let ident = if attempt % 2 == 0 {
            emp_code.as_str()
        } else {
            email.as_str()
        };
        let (st, _, body) = json_req(
            &app,
            Method::POST,
            "/api/v1/auth/login",
            None,
            Some(json!({ "identifier": ident, "password": "WrongPassword#N" })),
        )
        .await;
        assert_eq!(
            st,
            StatusCode::UNAUTHORIZED,
            "lần {attempt} phải là 401: {body}"
        );
        assert_eq!(body["code"], "INVALID_CREDENTIALS");
    }

    // Lần 11 -> chạm mốc khóa 30 phút (429 ACCOUNT_LOCKED, retry_after ~ 1800s)
    let (st_11, _, body_11) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": emp_code, "password": "WrongPassword#11" })),
    )
    .await;
    assert_eq!(
        st_11,
        StatusCode::TOO_MANY_REQUESTS,
        "lần 11 phải bị 429: {body_11}"
    );
    assert_eq!(body_11["code"], "ACCOUNT_LOCKED");
    let retry_30m = body_11["errors"]["retry_after_seconds"].as_u64().unwrap();
    assert!(
        (1700..=1810).contains(&retry_30m),
        "khóa 30 phút phải ~1800s, nhận: {retry_30m}"
    );

    // Xác nhận nhật ký `auth_sessions_log` đã ghi đủ LOCKOUT_1M và LOCKOUT_30M
    let events: Vec<(String,)> =
        sqlx::query_as("SELECT event_type FROM public.auth_sessions_log WHERE user_id = $1")
            .bind(uid)
            .fetch_all(&state.db)
            .await
            .unwrap();
    assert!(events.iter().any(|(e,)| e == "LOCKOUT_1M"));
    assert!(events.iter().any(|(e,)| e == "LOCKOUT_30M"));

    // Giả lập hết 30 phút -> đăng nhập đúng -> thành công và reset bộ đếm về 0
    sqlx::query(
        "UPDATE public.users SET locked_until = now() - interval '2 seconds' WHERE id = $1",
    )
    .bind(uid)
    .execute(&state.db)
    .await
    .unwrap();

    let (st_ok, _, body_ok) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": email, "password": password })),
    )
    .await;
    assert_eq!(
        st_ok,
        StatusCode::OK,
        "login sau khi hết khóa phải thành công: {body_ok}"
    );

    let (attempts_after, locked_after): (i32, Option<chrono::DateTime<chrono::Utc>>) =
        sqlx::query_as(
            "SELECT failed_login_attempts, locked_until FROM public.users WHERE id = $1",
        )
        .bind(uid)
        .fetch_one(&state.db)
        .await
        .unwrap();
    assert_eq!(attempts_after, 0);
    assert!(locked_after.is_none());

    deactivate_temp_user(&state.db, uid).await;
}

// =============================================================================
// 3. Soft Lock (`is_active = false`) thu hồi tức thời JWT đang hợp lệ (`403 ACCOUNT_DISABLED`)
// =============================================================================

#[tokio::test]
async fn soft_lock_revokes_valid_jwt_immediately() {
    let (app, state) = test_env();
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let emp_code = format!("SLK-{}", rand_tag());
    let (uid, email, password) =
        create_temp_lab_user(&app, &admin_a_tok, "LAB_STAFF", &emp_code).await;

    let user_tok = login_token(&app, &email, &password).await;

    // Trước khi Soft Lock: JWT gọi `/api/v1/ping` thành công
    let (st_before, _, _) =
        json_req(&app, Method::GET, "/api/v1/ping", Some(&user_tok), None).await;
    assert_eq!(st_before, StatusCode::OK);

    // LAB_ADMIN thực hiện Soft Lock nhân sự
    let (st_patch, _, body_patch) = json_req(
        &app,
        Method::PATCH,
        &format!("/api/v1/system-admin/users/{uid}"),
        Some(&admin_a_tok),
        Some(json!({ "is_active": false })),
    )
    .await;
    assert_eq!(st_patch, StatusCode::OK, "Soft Lock lỗi: {body_patch}");
    assert_eq!(body_patch["data"]["is_active"], false);

    // Ngay lập tức: JWT chưa hết hạn vẫn bị chặn 403 ACCOUNT_DISABLED
    let (st_after, _, body_after) =
        json_req(&app, Method::GET, "/api/v1/ping", Some(&user_tok), None).await;
    assert_eq!(st_after, StatusCode::FORBIDDEN);
    assert_eq!(body_after["code"], "ACCOUNT_DISABLED");

    // Đăng nhập lại bằng mật khẩu đúng cũng bị chặn 403 ACCOUNT_DISABLED
    let (st_relogin, _, body_relogin) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": email, "password": password })),
    )
    .await;
    assert_eq!(st_relogin, StatusCode::FORBIDDEN);
    assert_eq!(body_relogin["code"], "ACCOUNT_DISABLED");

    deactivate_temp_user(&state.db, uid).await;
}

// =============================================================================
// 4. Lab PENDING/SUSPENDED bị 403 LAB_NOT_ACTIVE & VIEWER ghi dữ liệu bị 403 FORBIDDEN
// =============================================================================

#[tokio::test]
async fn inactive_labs_and_viewer_mutations_return_403() {
    let (app, state) = test_env();
    let tag = rand_tag();
    let lab_code = format!("LAB-T{tag}");
    let owner_email = format!("owner.{}@vietqora.local", tag.to_ascii_lowercase());
    let owner_pwd = format!("Vietqora#{tag}9");

    // 4a. Đăng ký Lab mới -> PENDING (LAB-01)
    let (st_reg, _, body_reg) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/register-lab",
        None,
        Some(json!({
            "code": lab_code,
            "name": format!("Khoa XN Kiem Thu {tag}"),
            "admin_email": owner_email,
            "admin_full_name": "Chu Lab Kiem Thu",
            "admin_password": owner_pwd
        })),
    )
    .await;
    assert_eq!(st_reg, StatusCode::CREATED, "register-lab lỗi: {body_reg}");
    assert_eq!(body_reg["data"]["tenant"]["status"], "PENDING");
    assert_eq!(body_reg["data"]["tenant"]["lab_code"], "LAB-01");
    let lab_id = Uuid::parse_str(body_reg["data"]["tenant"]["id"].as_str().unwrap()).unwrap();

    // Kiểm tra `GET /api/v1/auth/lab-status?code=...`
    let (st_ls, _, body_ls) = json_req(
        &app,
        Method::GET,
        &format!("/api/v1/auth/lab-status?code={lab_code}"),
        None,
        None,
    )
    .await;
    assert_eq!(st_ls, StatusCode::OK);
    assert_eq!(body_ls["data"]["status"], "PENDING");

    // Lab PENDING đăng nhập -> bị 403 LAB_NOT_ACTIVE kèm `errors.lab_status = PENDING`
    let (st_pend_login, _, body_pend_login) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": owner_email, "password": owner_pwd })),
    )
    .await;
    assert_eq!(st_pend_login, StatusCode::FORBIDDEN);
    assert_eq!(body_pend_login["code"], "LAB_NOT_ACTIVE");
    assert_eq!(body_pend_login["errors"]["lab_status"], "PENDING");

    // 4b. Super duyệt sang ACTIVE -> chủ Lab đăng nhập thành công -> Super chuyển SUSPENDED -> JWT bị 403
    let super_tok = login_token(&app, "super@vietqora.local", SEED_PASSWORD).await;
    let (st_app, _, body_app) = json_req(
        &app,
        Method::POST,
        &format!("/api/v1/super/labs/{lab_id}/status"),
        Some(&super_tok),
        Some(json!({ "status": "ACTIVE", "plan_code": "TRIAL_6M" })),
    )
    .await;
    assert_eq!(st_app, StatusCode::OK, "duyệt Lab lỗi: {body_app}");

    let owner_tok = login_token(&app, &owner_email, &owner_pwd).await;
    let (st_ping_ok, _, _) =
        json_req(&app, Method::GET, "/api/v1/ping", Some(&owner_tok), None).await;
    assert_eq!(st_ping_ok, StatusCode::OK);

    // Super tạm ngưng Lab -> SUSPENDED
    let (st_susp, _, _) = json_req(
        &app,
        Method::POST,
        &format!("/api/v1/super/labs/{lab_id}/status"),
        Some(&super_tok),
        Some(json!({ "status": "SUSPENDED" })),
    )
    .await;
    assert_eq!(st_susp, StatusCode::OK);

    // JWT hiện hữu của chủ Lab bị chặn ngay lập tức 403 LAB_NOT_ACTIVE
    let (st_ping_susp, _, body_ping_susp) =
        json_req(&app, Method::GET, "/api/v1/ping", Some(&owner_tok), None).await;
    assert_eq!(st_ping_susp, StatusCode::FORBIDDEN);
    assert_eq!(body_ping_susp["code"], "LAB_NOT_ACTIVE");
    assert_eq!(body_ping_susp["errors"]["lab_status"], "SUSPENDED");

    // 4c. VIEWER đăng nhập bình thường, đọc được `/api/v1/me` nhưng mọi lệnh ghi bị chặn 403
    let viewer_tok = login_token(&app, "viewer.a@vietqora.local", SEED_PASSWORD).await;
    let (st_v_me, _, _) = json_req(&app, Method::GET, "/api/v1/me", Some(&viewer_tok), None).await;
    assert_eq!(st_v_me, StatusCode::OK);

    let (st_v_post, _, body_v_post) = json_req(
        &app,
        Method::POST,
        "/api/v1/system-admin/users",
        Some(&viewer_tok),
        Some(json!({
            "email": "blocked@vietqora.local",
            "password": "Password#123",
            "full_name": "Blocked",
            "role": "LAB_STAFF"
        })),
    )
    .await;
    assert_eq!(st_v_post, StatusCode::FORBIDDEN);
    assert_eq!(body_v_post["code"], "FORBIDDEN");

    let (st_v_patch, _, body_v_patch) = json_req(
        &app,
        Method::PATCH,
        "/api/v1/system-admin/lab-settings",
        Some(&viewer_tok),
        Some(json!({ "sop_footer": "hacked" })),
    )
    .await;
    assert_eq!(st_v_patch, StatusCode::FORBIDDEN);
    assert_eq!(body_v_patch["code"], "FORBIDDEN");

    soft_delete_temp_tenant(&state.db, lab_id).await;
}

// =============================================================================
// 5. Luồng Auto-Lock (`lock` / `unlock`)
// =============================================================================

#[tokio::test]
async fn auto_lock_blocks_business_routes_until_password_unlock() {
    let (app, state) = test_env();
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let emp_code = format!("ALK-{}", rand_tag());
    let (uid, email, password) =
        create_temp_lab_user(&app, &admin_a_tok, "LAB_STAFF", &emp_code).await;

    let tok = login_token(&app, &email, &password).await;

    // 1. Gọi POST /api/v1/auth/lock
    let (st_lock, _, body_lock) =
        json_req(&app, Method::POST, "/api/v1/auth/lock", Some(&tok), None).await;
    assert_eq!(st_lock, StatusCode::OK);
    assert_eq!(body_lock["data"]["locked"], true);

    // 2. Route nghiệp vụ bị chặn 423 SESSION_LOCKED
    let (st_blocked, _, body_blocked) =
        json_req(&app, Method::GET, "/api/v1/ping", Some(&tok), None).await;
    assert_eq!(st_blocked, StatusCode::LOCKED);
    assert_eq!(body_blocked["code"], "SESSION_LOCKED");

    // `/api/v1/me` vẫn trả về trạng thái `session_locked = true` cho UI hiển thị Lock Overlay
    let (st_me, _, body_me) = json_req(&app, Method::GET, "/api/v1/me", Some(&tok), None).await;
    assert_eq!(st_me, StatusCode::OK);
    assert_eq!(body_me["data"]["session_locked"], true);

    // 3. Mở khóa sai mật khẩu -> 401 INVALID_CREDENTIALS, phiên vẫn bị khóa
    let (st_bad, _, _) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/unlock",
        Some(&tok),
        Some(json!({ "password": "WrongPassword#99" })),
    )
    .await;
    assert_eq!(st_bad, StatusCode::UNAUTHORIZED);

    // 4. Mở khóa đúng mật khẩu -> 200 OK, route nghiệp vụ thông trở lại
    let (st_unlock, _, body_unlock) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/unlock",
        Some(&tok),
        Some(json!({ "password": password })),
    )
    .await;
    assert_eq!(st_unlock, StatusCode::OK, "unlock lỗi: {body_unlock}");
    assert_eq!(body_unlock["data"]["locked"], false);

    let (st_ok, _, _) = json_req(&app, Method::GET, "/api/v1/ping", Some(&tok), None).await;
    assert_eq!(st_ok, StatusCode::OK);

    deactivate_temp_user(&state.db, uid).await;
}

// =============================================================================
// 6. Luồng TOTP 2FA (`setup` -> lưu mã hóa AES-256-GCM -> `verify` -> đăng nhập MFA_REQUIRED)
// =============================================================================

#[tokio::test]
async fn totp_2fa_setup_verify_and_mfa_required_login_flow() {
    let (app, state) = test_env();
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let emp_code = format!("MFA-{}", rand_tag());
    let (uid, email, password) = create_temp_lab_user(&app, &admin_a_tok, "QA", &emp_code).await;

    let tok = login_token(&app, &email, &password).await;

    // 1. Setup 2FA
    let (st_setup, _, body_setup) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/setup",
        Some(&tok),
        None,
    )
    .await;
    assert_eq!(st_setup, StatusCode::OK, "2fa setup lỗi: {body_setup}");
    let secret_b32 = body_setup["data"]["secret_base32"]
        .as_str()
        .unwrap()
        .to_owned();
    let otpauth_uri = body_setup["data"]["otpauth_uri"].as_str().unwrap();
    assert!(otpauth_uri.starts_with("otpauth://totp/VIETQORA:"));
    assert_eq!(body_setup["data"]["totp_enabled"], false);

    // Kiểm chứng DB không lưu plaintext secret (phải là ciphertext AES-256-GCM `v1:...`)
    let (secret_enc_db, totp_enabled_db): (Option<String>, bool) =
        sqlx::query_as("SELECT totp_secret_enc, totp_enabled FROM public.users WHERE id = $1")
            .bind(uid)
            .fetch_one(&state.db)
            .await
            .unwrap();
    let secret_enc = secret_enc_db.expect("totp_secret_enc phải được lưu");
    assert!(secret_enc.starts_with("v1:"));
    assert!(!secret_enc.contains(&secret_b32));
    assert!(!totp_enabled_db);

    // 2. Xác thực kích hoạt 2FA với mã sai -> 401
    let (st_bad, _, _) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        Some(&tok),
        Some(json!({ "totp_code": "000000" })),
    )
    .await;
    assert_eq!(st_bad, StatusCode::UNAUTHORIZED);
    let attempts_after_bad: i32 =
        sqlx::query_scalar("SELECT failed_login_attempts FROM public.users WHERE id = $1")
            .bind(uid)
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert_eq!(
        attempts_after_bad, 1,
        "mã TOTP setup sai phải tăng bộ đếm chống dò"
    );

    // 3. Xác thực kích hoạt 2FA với mã RFC 6238 đúng -> 200 `{ totp_enabled: true }`
    let raw_secret = base32_decode(&secret_b32).unwrap();
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let valid_code = totp_code_at(&raw_secret, now);

    let (st_act, _, body_act) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        Some(&tok),
        Some(json!({ "totp_code": valid_code })),
    )
    .await;
    assert_eq!(st_act, StatusCode::OK, "kích hoạt 2FA lỗi: {body_act}");
    assert_eq!(body_act["data"]["totp_enabled"], true);

    // 4. Đăng nhập lại -> trả `MFA_REQUIRED` + `mfa_challenge_token` (KHÔNG cấp access_token)
    let (st_mfa, _, body_mfa) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": email, "password": password })),
    )
    .await;
    assert_eq!(st_mfa, StatusCode::OK);
    assert_eq!(body_mfa["data"]["status"], "MFA_REQUIRED");
    assert!(body_mfa["data"].get("access_token").is_none());
    let challenge = body_mfa["data"]["mfa_challenge_token"]
        .as_str()
        .expect("phải trả mfa_challenge_token")
        .to_owned();

    // 5a. Replay cùng mã OTP ở bước thời gian đã dùng lúc kích hoạt -> bị chặn 401 (RFC 6238 §5.2)
    let (st_replay_otp, _, _) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        None,
        Some(json!({
            "mfa_challenge_token": challenge,
            "totp_code": valid_code
        })),
    )
    .await;
    assert_eq!(st_replay_otp, StatusCode::UNAUTHORIZED);

    // 5b. Hoàn tất bước 2 với mã TOTP ở bước kế tiếp (+30s trong cửa sổ ±1) -> nhận `access_token` đầy đủ
    let valid_code_next = totp_code_at(&raw_secret, now + 30);

    let (st_done, _, body_done) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        None,
        Some(json!({
            "mfa_challenge_token": challenge,
            "totp_code": valid_code_next
        })),
    )
    .await;
    assert_eq!(st_done, StatusCode::OK, "hoàn tất MFA lỗi: {body_done}");
    assert_eq!(body_done["data"]["status"], "OK");
    let final_tok = body_done["data"]["access_token"].as_str().unwrap();

    // 5c. Tạo lại AppState/Router mô phỏng restart hoặc replica khác; challenge vẫn bị từ chối.
    let (app_after_restart, _) = test_env();
    let (st_restart_replay, _, _) = json_req(
        &app_after_restart,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        None,
        Some(json!({
            "mfa_challenge_token": challenge,
            "totp_code": valid_code_next
        })),
    )
    .await;
    assert_eq!(st_restart_replay, StatusCode::UNAUTHORIZED);

    // 5d. Replay cùng `mfa_challenge_token` lần thứ 2 -> phải bị từ chối 401 (single-use jti)
    let (st_replay_tok, _, _) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        None,
        Some(json!({
            "mfa_challenge_token": challenge,
            "totp_code": valid_code_next
        })),
    )
    .await;
    assert_eq!(st_replay_tok, StatusCode::UNAUTHORIZED);

    // 6. Không cho phép gọi `2fa/setup` lại để âm thầm tắt 2FA khi đã bật -> 409 CONFLICT
    let (st_resetup, _, body_resetup) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/setup",
        Some(final_tok),
        None,
    )
    .await;
    assert_eq!(
        st_resetup,
        StatusCode::CONFLICT,
        "2fa/setup lại phải trả 409: {body_resetup}"
    );

    // Token sau MFA gọi `/api/v1/me` thành công
    let (st_me, _, body_me) =
        json_req(&app, Method::GET, "/api/v1/me", Some(final_tok), None).await;
    assert_eq!(st_me, StatusCode::OK);
    assert_eq!(body_me["data"]["user"]["totp_enabled"], true);

    deactivate_temp_user(&state.db, uid).await;
}

// =============================================================================
// 7. `/auth/unlock` chịu chung cơ chế chống brute-force 5/11 lần & chống race khóa
// =============================================================================

#[tokio::test]
async fn unlock_shares_brute_force_lockout_and_concurrent_failures_preserve_lock() {
    let (app, state) = test_env();
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let emp_code = format!("ULK-{}", rand_tag());
    let (uid, email, password) =
        create_temp_lab_user(&app, &admin_a_tok, "LAB_STAFF", &emp_code).await;

    let tok = login_token(&app, &email, &password).await;
    let (st_lock, _, _) = json_req(&app, Method::POST, "/api/v1/auth/lock", Some(&tok), None).await;
    assert_eq!(st_lock, StatusCode::OK);

    // Gửi 4 lần sai mật khẩu vào `/auth/unlock` -> 401
    for _ in 1..=4 {
        let (st, _, body) = json_req(
            &app,
            Method::POST,
            "/api/v1/auth/unlock",
            Some(&tok),
            Some(json!({ "password": "WrongUnlock#1" })),
        )
        .await;
        assert_eq!(st, StatusCode::UNAUTHORIZED);
        assert_eq!(body["code"], "INVALID_CREDENTIALS");
    }

    // Gửi song song 3 request sai vào `/auth/unlock` ở mốc thứ 5 -> phải kích hoạt 429 và KHÔNG xóa `locked_until`
    let (r1, r2, r3) = tokio::join!(
        json_req(
            &app,
            Method::POST,
            "/api/v1/auth/unlock",
            Some(&tok),
            Some(json!({ "password": "WrongUnlock#5a" })),
        ),
        json_req(
            &app,
            Method::POST,
            "/api/v1/auth/unlock",
            Some(&tok),
            Some(json!({ "password": "WrongUnlock#5b" })),
        ),
        json_req(
            &app,
            Method::POST,
            "/api/v1/auth/unlock",
            Some(&tok),
            Some(json!({ "password": "WrongUnlock#5c" })),
        ),
    );
    assert_eq!(r1.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r2.0, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(r3.0, StatusCode::TOO_MANY_REQUESTS);

    // Xác minh `locked_until` vẫn còn hiệu lực trong DB (không bị xóa NULL bởi race)
    let (locked_until,): (Option<chrono::DateTime<chrono::Utc>>,) =
        sqlx::query_as("SELECT locked_until FROM public.users WHERE id = $1")
            .bind(uid)
            .fetch_one(&state.db)
            .await
            .unwrap();
    assert!(
        locked_until.is_some_and(|u| u > chrono::Utc::now()),
        "locked_until phải giữ nguyên hiệu lực sau race song song"
    );

    // Đang khóa: nhập mật khẩu ĐÚNG vào `/auth/unlock` vẫn bị chặn 429 ACCOUNT_LOCKED
    let (st_correct_while_locked, _, body_locked) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/unlock",
        Some(&tok),
        Some(json!({ "password": password })),
    )
    .await;
    assert_eq!(st_correct_while_locked, StatusCode::TOO_MANY_REQUESTS);
    assert_eq!(body_locked["code"], "ACCOUNT_LOCKED");

    deactivate_temp_user(&state.db, uid).await;
}

#[tokio::test]
async fn logout_revokes_old_token_across_endpoints_without_same_second_self_dos() {
    let (app, state) = test_env();
    let admin = login_token(&app, "LABA-ADM", SEED_PASSWORD).await;
    let emp = format!("M24-LO-{}", rand_tag());
    let (uid, email, password) = create_temp_lab_user(&app, &admin, "LAB_STAFF", &emp).await;

    let tok1 = login_token(&app, &email, &password).await;
    let (st_me_before, _, _) = json_req(&app, Method::GET, "/api/v1/me", Some(&tok1), None).await;
    assert_eq!(st_me_before, StatusCode::OK);

    let (st_out, _, _) =
        json_req(&app, Method::POST, "/api/v1/auth/logout", Some(&tok1), None).await;
    assert_eq!(st_out, StatusCode::OK);

    let (st_me_after, _, _) = json_req(&app, Method::GET, "/api/v1/me", Some(&tok1), None).await;
    assert_eq!(st_me_after, StatusCode::UNAUTHORIZED);

    let (st_2fa_after, _, _) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        Some(&tok1),
        Some(json!({ "totp_code": "123456" })),
    )
    .await;
    assert_eq!(st_2fa_after, StatusCode::UNAUTHORIZED);

    let (st_lab_after, _, _) = json_req(
        &app,
        Method::GET,
        "/api/v1/auth/lab-status",
        Some(&tok1),
        None,
    )
    .await;
    assert_eq!(st_lab_after, StatusCode::UNAUTHORIZED);

    // Re-login ngay lập tức (KHÔNG sleep) phải trả token mới hợp lệ 200 (không Self-DoS cùng giây)
    let tok2 = login_token(&app, &email, &password).await;
    let (st_me_new, _, _) = json_req(&app, Method::GET, "/api/v1/me", Some(&tok2), None).await;
    assert_eq!(st_me_new, StatusCode::OK);
    let (st_lab_new, _, _) = json_req(
        &app,
        Method::GET,
        "/api/v1/auth/lab-status",
        Some(&tok2),
        None,
    )
    .await;
    assert_eq!(st_lab_new, StatusCode::OK);

    deactivate_temp_user(&state.db, uid).await;
}

#[tokio::test]
async fn totp_step_replay_with_new_challenge_blocked_after_app_restart() {
    let (app, state) = test_env();
    let admin = login_token(&app, "LABA-ADM", SEED_PASSWORD).await;
    let emp = format!("M24-2FA-{}", rand_tag());
    let (uid, email, password) = create_temp_lab_user(&app, &admin, "LAB_STAFF", &emp).await;

    let tok = login_token(&app, &email, &password).await;
    let (st_setup, _, setup_body) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/setup",
        Some(&tok),
        None,
    )
    .await;
    assert_eq!(st_setup, StatusCode::OK, "setup 2fa lỗi: {setup_body}");
    let secret = base32_decode(setup_body["data"]["secret_base32"].as_str().unwrap()).unwrap();

    // Tránh ranh giới bước 30s giữa kích hoạt và đăng nhập
    let mut now_unix = chrono::Utc::now().timestamp() as u64;
    if now_unix % 30 >= 27 {
        tokio::time::sleep(std::time::Duration::from_secs(4)).await;
        now_unix = chrono::Utc::now().timestamp() as u64;
    }

    // Kích hoạt 2FA bằng bước (S - 1)
    let code_prev = totp_code_at(&secret, now_unix - 30);
    let (st_act, _, act_body) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        Some(&tok),
        Some(json!({ "totp_code": code_prev })),
    )
    .await;
    assert_eq!(st_act, StatusCode::OK, "kích hoạt 2FA lỗi: {act_body}");

    // Đăng nhập lần 1 -> nhận challenge jti_1 và xác thực bằng bước S
    let (st_l1, _, l1_body) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": email, "password": password })),
    )
    .await;
    assert_eq!(st_l1, StatusCode::OK);
    let jti1_token = l1_body["data"]["mfa_challenge_token"]
        .as_str()
        .expect("phải yêu cầu MFA")
        .to_owned();
    let code_curr = totp_code_at(&secret, now_unix);
    let (st_v1, _, v1_body) = json_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        None,
        Some(json!({ "mfa_challenge_token": jti1_token, "totp_code": code_curr })),
    )
    .await;
    assert_eq!(st_v1, StatusCode::OK, "xác thực 2FA lần 1 lỗi: {v1_body}");

    // Tái tạo AppState & Router (mô phỏng restart / multi-replica)
    let (app_restarted, _state_restarted) = test_env();
    let (st_l2, _, l2_body) = json_req(
        &app_restarted,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({ "identifier": email, "password": password })),
    )
    .await;
    assert_eq!(st_l2, StatusCode::OK);
    let jti2_token = l2_body["data"]["mfa_challenge_token"]
        .as_str()
        .expect("phải yêu cầu MFA sau restart")
        .to_owned();

    // Replay cùng bước TOTP S với challenge mới jti_2 sau restart -> phải bị chặn 401
    let (st_replay, _, replay_body) = json_req(
        &app_restarted,
        Method::POST,
        "/api/v1/auth/2fa/verify",
        None,
        Some(json!({ "mfa_challenge_token": jti2_token, "totp_code": code_curr })),
    )
    .await;
    assert_eq!(
        st_replay,
        StatusCode::UNAUTHORIZED,
        "replay TOTP sau restart phải trả 401: {replay_body}"
    );

    deactivate_temp_user(&state.db, uid).await;
}

#[tokio::test]
async fn concurrent_consume_mfa_challenge_without_prior_replay_row_allows_exactly_one() {
    let (app, state) = test_env();
    let admin = login_token(&app, "LABA-ADM", SEED_PASSWORD).await;
    let emp = format!("M24-RACE-{}", rand_tag());
    let (uid, _email, _password) = create_temp_lab_user(&app, &admin, "LAB_STAFF", &emp).await;
    let tenant_id = Uuid::parse_str(LAB_A_ID).unwrap();
    let jti1 = Uuid::new_v4();
    let jti2 = Uuid::new_v4();
    let exp = chrono::Utc::now() + chrono::Duration::minutes(5);

    for jti in [jti1, jti2] {
        sqlx::query(
            "INSERT INTO public.auth_mfa_challenges (jti, user_id, tenant_id, secret_hash, expires_at) VALUES ($1, $2, $3, 'race-hash', $4)",
        )
        .bind(jti)
        .bind(uid)
        .bind(tenant_id)
        .bind(exp)
        .execute(&state.db)
        .await
        .unwrap();
    }

    let (r1, r2) = tokio::join!(
        sqlx::query_scalar::<_, bool>(
            "SELECT app.consume_mfa_challenge($1, $2, clock_timestamp(), 77777)"
        )
        .bind(jti1)
        .bind(uid)
        .fetch_one(&state.db),
        sqlx::query_scalar::<_, bool>(
            "SELECT app.consume_mfa_challenge($1, $2, clock_timestamp(), 77777)"
        )
        .bind(jti2)
        .bind(uid)
        .fetch_one(&state.db),
    );
    let results = [r1.unwrap(), r2.unwrap()];
    let ok_count = results.iter().filter(|&&v| v).count();
    let fail_count = results.iter().filter(|&&v| !v).count();
    assert_eq!(
        (ok_count, fail_count),
        (1, 1),
        "2 kết nối song song không có dòng auth_totp_replay trước đó chỉ được đúng 1 true / 1 false"
    );

    let consumed_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM public.auth_mfa_challenges WHERE jti IN ($1, $2) AND consumed_at IS NOT NULL",
    )
    .bind(jti1)
    .bind(jti2)
    .fetch_one(&state.db)
    .await
    .unwrap();
    assert_eq!(
        consumed_count, 1,
        "challenge thất bại do replay không được bị cháy"
    );

    deactivate_temp_user(&state.db, uid).await;
}
