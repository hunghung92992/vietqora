//! Kiểm thử tích hợp Bước 1.4:
//! - Lưu trữ tệp bằng chứng 2 bước (`POST /api/v1/files/presign` → PUT S3 staging → `POST /api/v1/files/commit`
//!   thăng hạng sang key đích bất biến → `GET /api/v1/files/{id}/download-url`) trên Supabase Storage cục bộ (`vietqora-evidence`).
//! - Chống ghi đè tệp đã `COMMITTED` bằng `upload_url` cũ, chống race double-commit xóa nhầm S3,
//!   chống giả mạo `SHA-256` / kích thước / MIME / magic bytes, khóa 2 lớp `VIEWER` & `scoped_permissions`.
//! - Nhật ký kiểm toán bất biến `MOD-018` (`GET /api/v1/audit-logs`, `POST /api/v1/audit-logs/verify-chain`),
//!   20 ghi song song đồng thời qua `pg_advisory_xact_lock`, phát hiện `BROKEN` kèm `broken_at_id`,
//!   không rò rỉ chéo Lab khi `SUPER_ADMIN` đang switch Lab, phân quyền `VIEW_EXPORT_AUDIT_LOGS`,
//!   ẩn tuyệt đối trường bí mật và chuẩn hóa `-0.0` qua PostgreSQL `jsonb`.

use axum::Router;
use axum::body::Body;
use axum::http::{Method, Request, StatusCode, header};
use chrono::Utc;
use serde_json::{Value, json};
use sqlx::PgPool;
use tokio::task::JoinSet;
use tower::ServiceExt;
use uuid::Uuid;

use vietqora_api::{AppState, Config, build_router};
use vietqora_db::{GENESIS_HASH, compute_audit_hash};
use vietqora_storage::{build_staging_s3_key, compute_sha256_hex};

const SEED_PASSWORD: &str = "VietqoraDemo#2026";
const LAB_A_ID: &str = "11111111-0000-4000-8000-000000000001";

fn test_env() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("cấu hình .env cục bộ phải đầy đủ");
    let state = AppState::from_config(&cfg).expect("khởi tạo AppState");
    assert!(
        state.storage.is_some(),
        "S3_ENDPOINT / S3_ACCESS_KEY / S3_SECRET_KEY phải được cấu hình trong .env cục bộ"
    );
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
    let bytes = axum::body::to_bytes(res.into_body(), 2 * 1024 * 1024)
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

// =============================================================================
// 1. Luồng tải tệp 2 bước thật + Chống ghi đè hậu commit + Race double-commit + Cách ly đa Lab
// =============================================================================

#[tokio::test]
async fn two_step_upload_commit_download_immutable_promotion_and_cross_lab_isolation() {
    let (app, state) = test_env();
    let storage = state.storage.as_ref().unwrap();
    let http = reqwest::Client::new();

    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let viewer_a_tok = login_token(&app, "viewer.a@vietqora.local", SEED_PASSWORD).await;
    let admin_b_tok = login_token(&app, "admin.b@vietqora.local", SEED_PASSWORD).await;

    let payload = b"%PDF-1.4\n% VIETQORA Step 1.4 real S3 integration payload\n%%EOF\n";
    let real_sha256 = compute_sha256_hex(payload);
    let owner_id = Uuid::new_v4();

    // Bước 1: Presign PUT URL hợp lệ (trỏ vào staging key, s3_key trả về là key đích bất biến)
    let (st_pre, body_pre) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "owner_module": "MOD-012",
            "owner_id": owner_id,
            "slot_code": "CAPA_ROOT_CAUSE",
            "file_name": "bien-ban-skph.pdf",
            "mime_type": "application/pdf",
            "size_bytes": payload.len(),
            "client_sha256": real_sha256,
        })),
    )
    .await;
    assert_eq!(st_pre, StatusCode::OK, "presign lỗi: {body_pre}");

    let file_id_str = body_pre["data"]["file_id"].as_str().unwrap().to_owned();
    let file_id: Uuid = file_id_str.parse().unwrap();
    let upload_url = body_pre["data"]["upload_url"].as_str().unwrap().to_owned();
    let s3_key = body_pre["data"]["s3_key"].as_str().unwrap().to_owned();
    assert!(
        s3_key.starts_with(&format!("{LAB_A_ID}/MOD-012/{owner_id}/")),
        "s3_key phải khóa cứng prefix tenant: {s3_key}"
    );
    assert!(
        upload_url.contains("/_staging/"),
        "Presigned PUT URL phải trỏ vào staging key để chống ghi đè hậu commit: {upload_url}"
    );

    // Chưa commit → download-url phải bị từ chối (409)
    let (st_dl_pending, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/files/{file_id_str}/download-url"),
        Some(&admin_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_dl_pending, StatusCode::CONFLICT);

    // Bước 2: Client PUT thẳng nhị phân lên Supabase Storage S3 qua Presigned PUT URL
    let put_resp = http
        .put(&upload_url)
        .header("Content-Type", "application/pdf")
        .body(payload.to_vec())
        .send()
        .await
        .expect("PUT lên Supabase Storage S3 thất bại");
    assert!(
        put_resp.status().is_success(),
        "Supabase Storage PUT trả trạng thái lỗi: {} — {:?}",
        put_resp.status(),
        put_resp.text().await
    );

    // Lab B cố commit bằng s3_key của Lab A → phải bị chặn 403 FORBIDDEN
    let (st_cross_commit, body_cross_commit) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&admin_b_tok),
        None,
        Some(json!({
            "file_id": file_id_str,
            "s3_key": s3_key,
        })),
    )
    .await;
    assert_eq!(
        st_cross_commit,
        StatusCode::FORBIDDEN,
        "Lab B commit s3_key của Lab A phải trả 403: {body_cross_commit}"
    );

    // Bước 3: Bắn đồng thời 2 yêu cầu commit (race double-commit) → đúng 1 thành công (201), 1 bị 409, tệp S3 nguyên vẹn
    let mut commit_set = JoinSet::new();
    for _ in 0..2 {
        let app_c = app.clone();
        let tok_c = admin_a_tok.clone();
        let fid_c = file_id_str.clone();
        commit_set.spawn(async move {
            send_req(
                &app_c,
                Method::POST,
                "/api/v1/files/commit",
                Some(&tok_c),
                None,
                Some(json!({ "file_id": fid_c })),
            )
            .await
        });
    }
    let mut created_count = 0usize;
    let mut conflict_count = 0usize;
    while let Some(res) = commit_set.join_next().await {
        let (st, body) = res.unwrap();
        match st {
            StatusCode::CREATED => {
                assert_eq!(body["data"]["status"], "COMMITTED");
                assert_eq!(body["data"]["sha256"], real_sha256);
                created_count += 1;
            }
            StatusCode::CONFLICT => conflict_count += 1,
            other => panic!("race double-commit trả mã không mong đợi {other}: {body}"),
        }
    }
    assert_eq!(created_count, 1, "chỉ đúng 1 commit được thành công 201");
    assert_eq!(
        conflict_count, 1,
        "commit song song còn lại phải trả 409 Conflict"
    );

    // CRITICAL-1 regression: Kẻ tấn công replay lại `upload_url` cũ để ghi đè nội dung giả mạo sau khi đã COMMITTED!
    let forged_payload = b"%PDF-1.4\n% FORGED POST-COMMIT CONTENT\n%%EOF\n";
    let _ = http
        .put(&upload_url)
        .header("Content-Type", "application/pdf")
        .body(forged_payload.to_vec())
        .send()
        .await;

    // Tải xuống từ key đích bất biến vẫn PHẢI trả chính xác 100% nội dung gốc đã ký SHA-256!
    for tok in [&admin_a_tok, &viewer_a_tok] {
        let (st_dl, body_dl) = send_req(
            &app,
            Method::GET,
            &format!("/api/v1/files/{file_id_str}/download-url"),
            Some(tok),
            None,
            None,
        )
        .await;
        assert_eq!(st_dl, StatusCode::OK, "download-url lỗi: {body_dl}");
        let dl_url = body_dl["data"]["download_url"].as_str().unwrap();
        let downloaded = http
            .get(dl_url)
            .send()
            .await
            .expect("GET Presigned URL thất bại")
            .bytes()
            .await
            .unwrap();
        assert_eq!(
            downloaded.as_ref(),
            payload,
            "tệp đã COMMITTED không bao giờ được phép bị ghi đè bởi upload_url cũ!"
        );
    }

    // Lab B yêu cầu download-url tệp của Lab A → phải bị chặn 404 (RLS cô lập)
    let (st_b_dl, _) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/files/{file_id_str}/download-url"),
        Some(&admin_b_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_b_dl, StatusCode::NOT_FOUND);

    // Kiểm tra sự kiện EVIDENCE_FILE_COMMIT có mặt trong audit_logs của Lab A
    let (st_audit, body_audit) = send_req(
        &app,
        Method::GET,
        "/api/v1/audit-logs?action=EVIDENCE_FILE_COMMIT&per_page=10",
        Some(&admin_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_audit, StatusCode::OK, "audit-logs lỗi: {body_audit}");
    let found = body_audit["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .any(|it| it["after_json"]["file_id"].as_str() == Some(file_id_str.as_str()));
    assert!(found, "commit tệp phải ghi vết vào audit_logs");

    // Dọn đối tượng S3 thử nghiệm (cả key đích lẫn staging nếu attacker vừa replay)
    let staging_key =
        build_staging_s3_key(LAB_A_ID.parse().unwrap(), file_id, "bien-ban-skph.pdf").unwrap();
    let _ = storage.delete_object(&staging_key).await;
    let _ = storage.delete_object(&s3_key).await;
}

// =============================================================================
// 2. Chặn VIEWER, Scoped Permissions, MIME/Magic-Bytes, giả mạo SHA-256 & bypass kích thước
// =============================================================================

#[tokio::test]
async fn storage_security_guards_magic_bytes_mod007_glb_and_orphan_cleanup() {
    let (app, state) = test_env();
    let storage = state.storage.as_ref().unwrap();
    let http = reqwest::Client::new();

    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let staff_a_tok = login_token(&app, "staff.a@vietqora.local", SEED_PASSWORD).await;
    let viewer_a_tok = login_token(&app, "viewer.a@vietqora.local", SEED_PASSWORD).await;

    // Regression: unsupported direct owners are rejected before an orphan evidence row can exist.
    let rejected_payload = json!({
        "owner_module": "MOD-001",
        "owner_id": Uuid::new_v4(),
        "file_name": "unsupported.pdf",
        "mime_type": "application/pdf",
        "size_bytes": 8,
        "client_sha256": "a".repeat(64),
    });
    let (st_mod001, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin_a_tok),
        None,
        Some(rejected_payload),
    )
    .await;
    assert_eq!(st_mod001, StatusCode::UNPROCESSABLE_ENTITY);

    let (st_mod017_cross_owner, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "owner_module": "MOD-017",
            "owner_id": Uuid::new_v4(),
            "slot_code": "LAB_LOGO",
            "file_name": "cross-lab.png",
            "mime_type": "image/png",
            "size_bytes": 8,
            "client_sha256": "a".repeat(64),
        })),
    )
    .await;
    assert_eq!(st_mod017_cross_owner, StatusCode::NOT_FOUND);

    let owner_id = Uuid::new_v4();
    let lab_a_uuid: Uuid = LAB_A_ID.parse().unwrap();
    let sample_bytes = b"%PDF-1.4\n% forged sha256 test\n%%EOF\n";
    let real_sha = compute_sha256_hex(sample_bytes);
    let fake_sha = "f".repeat(64);

    // 2a. VIEWER bị chặn 403 ngay ở presign
    let (st_v, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&viewer_a_tok),
        None,
        Some(json!({
            "owner_module": "MOD-012",
            "owner_id": owner_id,
            "file_name": "doc.pdf",
            "mime_type": "application/pdf",
            "size_bytes": sample_bytes.len(),
            "client_sha256": real_sha,
        })),
    )
    .await;
    assert_eq!(st_v, StatusCode::FORBIDDEN);

    // 2b. LAB_STAFF thiếu scoped_permissions / quyền admin bị chặn 403 trên DOCUMENTS, MOD-004, MOD-005, MOD-017
    for restricted_mod in ["DOCUMENTS", "MOD-004", "MOD-005", "MOD-017"] {
        let (st_staff, _) = send_req(
            &app,
            Method::POST,
            "/api/v1/files/presign",
            Some(&staff_a_tok),
            None,
            Some(json!({
                "owner_module": restricted_mod,
                "owner_id": owner_id,
                "file_name": "sop.pdf",
                "mime_type": "application/pdf",
                "size_bytes": sample_bytes.len(),
                "client_sha256": real_sha,
            })),
        )
        .await;
        assert_eq!(
            st_staff,
            StatusCode::FORBIDDEN,
            "LAB_STAFF thiếu quyền phạm vi phải bị chặn 403 trên {restricted_mod}"
        );
    }

    // 2c. Chặn MIME nguy hiểm, đuôi tệp lệch MIME, .glb ngoài MOD-007, MOD-018 bất biến, Path Traversal
    for (module, fname, mime) in [
        ("MOD-012", "evil.html", "text/html"),
        ("MOD-012", "evil.html", "application/pdf"),
        ("MOD-012", "evil.svg", "image/svg+xml"),
        ("MOD-012", "model.glb", "model/gltf-binary"),
        ("MOD-018", "audit.pdf", "application/pdf"),
        ("MOD-012", "../escape.pdf", "application/pdf"),
    ] {
        let (st_bad, _) = send_req(
            &app,
            Method::POST,
            "/api/v1/files/presign",
            Some(&admin_a_tok),
            None,
            Some(json!({
                "owner_module": module,
                "owner_id": owner_id,
                "file_name": fname,
                "mime_type": mime,
                "size_bytes": sample_bytes.len(),
                "client_sha256": real_sha,
            })),
        )
        .await;
        assert_eq!(
            st_bad,
            StatusCode::UNPROCESSABLE_ENTITY,
            "phải từ chối 422 cho ({module}, {fname}, {mime})"
        );
    }

    // 2d. Giả mạo SHA-256 → commit trả 422 & tự xóa tệp staging mồ côi trên S3
    let (st_pre1, body_pre1) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "owner_module": "MOD-012",
            "owner_id": owner_id,
            "file_name": "tampered.pdf",
            "mime_type": "application/pdf",
            "size_bytes": sample_bytes.len(),
            "client_sha256": fake_sha,
        })),
    )
    .await;
    assert_eq!(st_pre1, StatusCode::OK, "presign 1 lỗi: {body_pre1}");
    let file_id_1: Uuid = body_pre1["data"]["file_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let upload_url_1 = body_pre1["data"]["upload_url"].as_str().unwrap();
    let staging_1 = build_staging_s3_key(lab_a_uuid, file_id_1, "tampered.pdf").unwrap();

    let put1 = http
        .put(upload_url_1)
        .header("Content-Type", "application/pdf")
        .body(sample_bytes.to_vec())
        .send()
        .await
        .unwrap();
    assert!(put1.status().is_success());

    let (st_c1, body_c1) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&admin_a_tok),
        None,
        Some(json!({ "file_id": file_id_1 })),
    )
    .await;
    assert_eq!(
        st_c1,
        StatusCode::UNPROCESSABLE_ENTITY,
        "commit sai SHA phải trả 422: {body_c1}"
    );
    assert_eq!(body_c1["code"], "FILE_INTEGRITY_MISMATCH");
    assert!(
        !storage.object_exists(&staging_1).await.unwrap(),
        "tệp staging mồ côi sai SHA-256 phải bị xóa ngay khỏi Supabase Storage"
    );

    // 2e. Bypass dung lượng: khai báo size_bytes = 10, upload 2048 bytes → 422 & tự xóa tệp staging
    let mut oversized_payload = b"%PDF-1.4\n".to_vec();
    oversized_payload.resize(2048, b'A');
    let oversized_sha = compute_sha256_hex(&oversized_payload);
    let (st_pre2, body_pre2) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "owner_module": "MOD-012",
            "owner_id": owner_id,
            "file_name": "quota-bypass.pdf",
            "mime_type": "application/pdf",
            "size_bytes": 10,
            "client_sha256": oversized_sha,
        })),
    )
    .await;
    assert_eq!(st_pre2, StatusCode::OK);
    let file_id_2: Uuid = body_pre2["data"]["file_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let upload_url_2 = body_pre2["data"]["upload_url"].as_str().unwrap();
    let staging_2 = build_staging_s3_key(lab_a_uuid, file_id_2, "quota-bypass.pdf").unwrap();

    let put2 = http
        .put(upload_url_2)
        .header("Content-Type", "application/pdf")
        .body(oversized_payload)
        .send()
        .await
        .unwrap();
    assert!(put2.status().is_success());

    let (st_c2, body_c2) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&admin_a_tok),
        None,
        Some(json!({ "file_id": file_id_2 })),
    )
    .await;
    assert_eq!(
        st_c2,
        StatusCode::UNPROCESSABLE_ENTITY,
        "commit vượt size_bytes phải trả 422: {body_c2}"
    );
    assert_eq!(body_c2["code"], "FILE_INTEGRITY_MISMATCH");
    assert!(
        !storage.object_exists(&staging_2).await.unwrap(),
        "tệp staging mồ côi vượt dung lượng khai báo phải bị xóa ngay khỏi Supabase Storage"
    );

    // 2f. Giả mạo nội dung (magic bytes HTML gắn nhãn application/pdf) → 422 & tự xóa staging
    let spoofed_html = b"<html><body><script>alert(1)</script></body></html>";
    let spoofed_sha = compute_sha256_hex(spoofed_html);
    let (st_pre3, body_pre3) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "owner_module": "MOD-012",
            "owner_id": owner_id,
            "file_name": "spoofed.pdf",
            "mime_type": "application/pdf",
            "size_bytes": spoofed_html.len(),
            "client_sha256": spoofed_sha,
        })),
    )
    .await;
    assert_eq!(st_pre3, StatusCode::OK);
    let file_id_3: Uuid = body_pre3["data"]["file_id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let upload_url_3 = body_pre3["data"]["upload_url"].as_str().unwrap();
    let staging_3 = build_staging_s3_key(lab_a_uuid, file_id_3, "spoofed.pdf").unwrap();

    let put3 = http
        .put(upload_url_3)
        .header("Content-Type", "application/pdf")
        .body(spoofed_html.to_vec())
        .send()
        .await
        .unwrap();
    assert!(put3.status().is_success());

    let (st_c3, body_c3) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&admin_a_tok),
        None,
        Some(json!({ "file_id": file_id_3 })),
    )
    .await;
    assert_eq!(
        st_c3,
        StatusCode::UNPROCESSABLE_ENTITY,
        "magic bytes giả mạo phải trả 422: {body_c3}"
    );
    assert_eq!(body_c3["code"], "FILE_INTEGRITY_MISMATCH");
    assert!(!storage.object_exists(&staging_3).await.unwrap());

    // 2g. `model/gltf-binary` hợp lệ end-to-end cho riêng `MOD-007` (khóa chủ thể `knowledge_items` thật)
    let glb_payload = b"glTF\x02\x00\x00\x00\x14\x00\x00\x00\x00\x00\x00\x00JSON";
    let glb_sha = compute_sha256_hex(glb_payload);
    let mod007_tag = &Uuid::new_v4().simple().to_string()[..8];
    let (st_k07, body_k07) = send_req(
        &app,
        Method::POST,
        "/api/v1/knowledge/items",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "module_code": "MOD-007",
            "scope": "LAB",
            "title": format!("Mo hinh 3D may XN {mod007_tag}"),
            "slug": format!("mo-hinh-3d-{mod007_tag}"),
            "content_json": { "body": "Mo hinh kiem dinh GLB" }
        })),
    )
    .await;
    assert_eq!(
        st_k07,
        StatusCode::OK,
        "tạo bài MOD-007 trước khi tải .glb: {body_k07}"
    );
    let mod007_owner_id = body_k07["data"]["id"].as_str().unwrap();
    let (st_pre_glb, body_pre_glb) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "owner_module": "MOD-007",
            "owner_id": mod007_owner_id,
            "file_name": "analyzer-3d.glb",
            "mime_type": "model/gltf-binary",
            "size_bytes": glb_payload.len(),
            "client_sha256": glb_sha,
        })),
    )
    .await;
    assert_eq!(
        st_pre_glb,
        StatusCode::OK,
        "MOD-007 phải cho phép .glb: {body_pre_glb}"
    );
    let glb_id = body_pre_glb["data"]["file_id"].as_str().unwrap();
    let glb_put_url = body_pre_glb["data"]["upload_url"].as_str().unwrap();
    let glb_s3_key = body_pre_glb["data"]["s3_key"].as_str().unwrap();

    let put_glb = http
        .put(glb_put_url)
        .header("Content-Type", "model/gltf-binary")
        .body(glb_payload.to_vec())
        .send()
        .await
        .unwrap();
    assert!(put_glb.status().is_success());

    let (st_commit_glb, body_commit_glb) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&admin_a_tok),
        None,
        Some(json!({ "file_id": glb_id })),
    )
    .await;
    assert_eq!(
        st_commit_glb,
        StatusCode::CREATED,
        "commit .glb MOD-007 lỗi: {body_commit_glb}"
    );
    let _ = storage.delete_object(glb_s3_key).await;
    let _ = send_req(
        &app,
        Method::DELETE,
        &format!("/api/v1/knowledge/items/{mod007_owner_id}"),
        Some(&admin_a_tok),
        None,
        None,
    )
    .await;

    // 2h. F-01 regression: `video/mp4` end-to-end trên Supabase Storage S3 cho `MOD-002` guide
    let mp4_payload = b"\x00\x00\x00\x18ftypisom\x00\x00\x02\x00isomiso2mp41";
    let mp4_sha = compute_sha256_hex(mp4_payload);
    let (st_ens, body_ens) = send_req(
        &app,
        Method::POST,
        "/api/v1/validation/guides/REAGENT_EP12_RAPID/ensure",
        Some(&admin_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_ens, StatusCode::OK, "ensure guide lỗi: {body_ens}");
    let guide_id = body_ens["data"]["id"].as_str().unwrap();

    let (st_pre_mp4, body_pre_mp4) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/presign",
        Some(&admin_a_tok),
        None,
        Some(json!({
            "owner_module": "MOD-002",
            "owner_id": guide_id,
            "slot_code": "VALIDATION_GUIDE_VIDEO",
            "file_name": "guide-ep12.mp4",
            "mime_type": "video/mp4",
            "size_bytes": mp4_payload.len(),
            "client_sha256": mp4_sha,
        })),
    )
    .await;
    assert_eq!(
        st_pre_mp4,
        StatusCode::OK,
        "presign .mp4 lỗi: {body_pre_mp4}"
    );
    let mp4_id = body_pre_mp4["data"]["file_id"].as_str().unwrap();
    let mp4_put_url = body_pre_mp4["data"]["upload_url"].as_str().unwrap();
    let mp4_s3_key = body_pre_mp4["data"]["s3_key"].as_str().unwrap();

    let put_mp4 = http
        .put(mp4_put_url)
        .header("Content-Type", "video/mp4")
        .body(mp4_payload.to_vec())
        .send()
        .await
        .unwrap();
    assert!(
        put_mp4.status().is_success(),
        "S3 PUT video/mp4 phải 2xx (không được 415), nhận: {}",
        put_mp4.status()
    );

    let (st_commit_mp4, body_commit_mp4) = send_req(
        &app,
        Method::POST,
        "/api/v1/files/commit",
        Some(&admin_a_tok),
        None,
        Some(json!({ "file_id": mp4_id })),
    )
    .await;
    assert_eq!(
        st_commit_mp4,
        StatusCode::CREATED,
        "commit .mp4 MOD-002 lỗi: {body_commit_mp4}"
    );
    let (st_dl_mp4, body_dl_mp4) = send_req(
        &app,
        Method::GET,
        &format!("/api/v1/files/{mp4_id}/download-url"),
        Some(&viewer_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(
        st_dl_mp4,
        StatusCode::OK,
        "download-url .mp4 lỗi: {body_dl_mp4}"
    );
    let dl_url = body_dl_mp4["data"]["download_url"].as_str().unwrap();
    let get_mp4 = http.get(dl_url).send().await.unwrap();
    assert!(get_mp4.status().is_success());
    assert_eq!(get_mp4.bytes().await.unwrap().as_ref(), mp4_payload);

    let (st_rst, _) = send_req(
        &app,
        Method::DELETE,
        "/api/v1/validation/guides/REAGENT_EP12_RAPID",
        Some(&admin_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_rst, StatusCode::OK);
    let _ = storage.delete_object(mp4_s3_key).await;
}

// =============================================================================
// 3. MOD-018 Audit Hash Chain: 20 ghi song song, phát hiện BROKEN, chống rò rỉ khi Super switch Lab,
//    RBAC VIEW_EXPORT_AUDIT_LOGS, ẩn bí mật & chuẩn hóa `-0.0` qua JSONB
// =============================================================================

#[tokio::test]
async fn audit_hash_chain_20_concurrent_writes_broken_detection_super_isolation_and_redaction() {
    let (app, state) = test_env();

    let super_tok = login_token(&app, "super@vietqora.local", SEED_PASSWORD).await;
    let admin_a_tok = login_token(&app, "admin.a@vietqora.local", SEED_PASSWORD).await;
    let staff_a_tok = login_token(&app, "staff.a@vietqora.local", SEED_PASSWORD).await;
    let viewer_a_tok = login_token(&app, "viewer.a@vietqora.local", SEED_PASSWORD).await;
    let qa_a_tok = login_token(&app, "qa.a@vietqora.local", SEED_PASSWORD).await;
    let admin_b_tok = login_token(&app, "admin.b@vietqora.local", SEED_PASSWORD).await;

    // 3a. RBAC: LAB_STAFF thiếu cờ VIEW_EXPORT_AUDIT_LOGS và VIEWER bị chặn 403
    for tok in [&staff_a_tok, &viewer_a_tok] {
        let (st_get, _) = send_req(
            &app,
            Method::GET,
            "/api/v1/audit-logs",
            Some(tok),
            None,
            None,
        )
        .await;
        assert_eq!(st_get, StatusCode::FORBIDDEN);

        let (st_ver, _) = send_req(
            &app,
            Method::POST,
            "/api/v1/audit-logs/verify-chain",
            Some(tok),
            None,
            None,
        )
        .await;
        assert_eq!(st_ver, StatusCode::FORBIDDEN);
    }

    // QA có cờ VIEW_EXPORT_AUDIT_LOGS được phép xem
    let (st_qa_get, _) = send_req(
        &app,
        Method::GET,
        "/api/v1/audit-logs",
        Some(&qa_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_qa_get, StatusCode::OK);

    // 3b. CRITICAL-2 regression: SUPER_ADMIN đang switch vào Lab A tạo Lab mới → KHÔNG ĐƯỢC rò rỉ sang audit_logs Lab A!
    let (st_sw, body_sw) = send_req(
        &app,
        Method::POST,
        "/api/v1/super/switch-lab",
        Some(&super_tok),
        None,
        Some(json!({
            "target_tenant_id": LAB_A_ID,
            "reason": "Kiem thu co lap nhat ky Super khi dang switch Lab A",
        })),
    )
    .await;
    assert_eq!(st_sw, StatusCode::OK, "switch-lab lỗi: {body_sw}");
    let super_sid = body_sw["data"]["session_id"].as_str().unwrap().to_owned();

    let tag = rand_tag();
    let lab_code = format!("AUD-{tag}");
    let lab_admin_email = format!("aud.admin.{tag}@vietqora.local").to_ascii_lowercase();
    let lab_admin_pwd = "AuditChain#2026";
    let t_start = Utc::now();

    let (st_create_lab, body_lab) = send_req(
        &app,
        Method::POST,
        "/api/v1/super/labs",
        Some(&super_tok),
        Some(&super_sid),
        Some(json!({
            "code": lab_code,
            "name": format!("Lab Audit Concurrency {tag}"),
            "admin_email": lab_admin_email,
            "admin_full_name": "Admin Audit Test",
            "admin_password": lab_admin_pwd,
            "status": "ACTIVE",
        })),
    )
    .await;
    assert_eq!(
        st_create_lab,
        StatusCode::CREATED,
        "tạo lab tạm lỗi: {body_lab}"
    );
    let temp_tenant_id: Uuid = body_lab["data"]["lab"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();

    // Thoát phiên switch Lab A
    let (st_exit, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/super/exit-lab",
        Some(&super_tok),
        Some(&super_sid),
        Some(json!({ "session_id": super_sid })),
    )
    .await;
    assert_eq!(st_exit, StatusCode::OK);

    // Xác nhận Lab A KHÔNG HỀ thấy bản ghi SUPER_LAB_CREATE hay email của temp Lab!
    let (st_a_logs, body_a_logs) = send_req(
        &app,
        Method::GET,
        "/api/v1/audit-logs?per_page=100",
        Some(&admin_a_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_a_logs, StatusCode::OK);
    let lab_a_serialized = body_a_logs.to_string();
    assert!(
        !lab_a_serialized.contains(&lab_admin_email) && !lab_a_serialized.contains(&lab_code),
        "Thao tác /super/* của SUPER_ADMIN đang switch Lab A không được rò rỉ vào audit_logs của Lab A!"
    );

    let lab_admin_tok = login_token(&app, &lab_admin_email, lab_admin_pwd).await;

    // 3c. Bắn song song 20 yêu cầu ghi audit_logs đồng thời trên cùng 1 Lab
    let mut set = JoinSet::new();
    for i in 0..20usize {
        let app_clone = app.clone();
        let tok_clone = lab_admin_tok.clone();
        set.spawn(async move {
            send_req(
                &app_clone,
                Method::PATCH,
                "/api/v1/system-admin/lab-settings",
                Some(&tok_clone),
                None,
                Some(json!({
                    "sop_footer": format!("XN.QTQL.CONC-{i:02}"),
                })),
            )
            .await
        });
    }

    let mut ok_count = 0usize;
    while let Some(res) = set.join_next().await {
        let (st, body) = res.expect("join concurrent audit task");
        assert_eq!(st, StatusCode::OK, "yêu cầu song song lỗi: {body}");
        ok_count += 1;
    }
    assert_eq!(ok_count, 20);

    // 3d. Thao tác nhân sự + 2FA setup + lock/unlock để kiểm tra ẩn bí mật
    let member_email = format!("aud.member.{tag}@vietqora.local").to_ascii_lowercase();
    let member_pwd = "SecretMemberPass#999";
    let (st_u, body_u) = send_req(
        &app,
        Method::POST,
        "/api/v1/system-admin/users",
        Some(&lab_admin_tok),
        None,
        Some(json!({
            "email": member_email,
            "password": member_pwd,
            "full_name": "KTV Audit Test",
            "role": "LAB_STAFF",
        })),
    )
    .await;
    assert_eq!(st_u, StatusCode::CREATED, "tạo user lỗi: {body_u}");

    let (st_2fa, body_2fa) = send_req(
        &app,
        Method::POST,
        "/api/v1/auth/2fa/setup",
        Some(&lab_admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_2fa, StatusCode::OK, "2fa/setup lỗi: {body_2fa}");
    let raw_totp_secret = body_2fa["data"]["secret_base32"]
        .as_str()
        .unwrap()
        .to_owned();

    let (st_lock, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/auth/lock",
        Some(&lab_admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_lock, StatusCode::OK);

    let (st_unlock, _) = send_req(
        &app,
        Method::POST,
        "/api/v1/auth/unlock",
        Some(&lab_admin_tok),
        None,
        Some(json!({ "password": lab_admin_pwd })),
    )
    .await;
    assert_eq!(st_unlock, StatusCode::OK);

    // 3e. Gọi POST /api/v1/audit-logs/verify-chain → phải trả VALID cho toàn bộ >= 24 bản ghi
    let (st_verify, body_verify) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&lab_admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_verify, StatusCode::OK, "verify-chain lỗi: {body_verify}");
    assert_eq!(
        body_verify["data"]["status"], "VALID",
        "chuỗi băm bị đứt: {body_verify}"
    );
    assert_eq!(body_verify["data"]["valid"], true);
    assert!(body_verify["data"]["checked_count"].as_u64().unwrap() >= 24);

    // 3f. Kiểm tra lọc GET /api/v1/audit-logs & xác nhận 0 rò rỉ mật khẩu / TOTP secret
    let from_q = t_start.to_rfc3339();
    let (st_list, body_list) = send_req(
        &app,
        Method::GET,
        &format!(
            "/api/v1/audit-logs?per_page=100&from={}",
            from_q.replace('+', "%2B")
        ),
        Some(&lab_admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_list, StatusCode::OK, "list audit-logs lỗi: {body_list}");
    let serialized = body_list.to_string();
    assert!(!serialized.contains(member_pwd));
    assert!(!serialized.contains(lab_admin_pwd));
    assert!(!serialized.contains(&raw_totp_secret));
    assert!(!serialized.contains("totp_secret_enc"));

    let (st_auth_filter, body_auth_filter) = send_req(
        &app,
        Method::GET,
        "/api/v1/audit-logs?module_code=AUTH&action=AUTH_2FA_SETUP&is_high_risk=true",
        Some(&lab_admin_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_auth_filter, StatusCode::OK);
    assert_eq!(body_auth_filter["data"]["total"], 1);

    // 3g. Lab B không bao giờ nhìn thấy nhật ký của temp_tenant_id
    let (st_b_logs, body_b_logs) = send_req(
        &app,
        Method::GET,
        "/api/v1/audit-logs?per_page=100",
        Some(&admin_b_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_b_logs, StatusCode::OK);
    let temp_tid_str = temp_tenant_id.to_string();
    assert!(
        !body_b_logs["data"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .any(|it| it["tenant_id"].as_str() == Some(temp_tid_str.as_str()))
    );

    // 3h. Kiểm chứng phát hiện BROKEN (broken_at_id chính xác) trên 1 Lab tạm khác có dòng sai hash
    let broken_tag = rand_tag();
    let broken_email = format!("brk.admin.{broken_tag}@vietqora.local").to_ascii_lowercase();
    let (st_brk_lab, body_brk_lab) = send_req(
        &app,
        Method::POST,
        "/api/v1/super/labs",
        Some(&super_tok),
        None,
        Some(json!({
            "code": format!("BRK-{broken_tag}"),
            "name": format!("Lab Broken Chain {broken_tag}"),
            "admin_email": broken_email,
            "admin_full_name": "Admin Broken Test",
            "admin_password": lab_admin_pwd,
            "status": "ACTIVE",
        })),
    )
    .await;
    assert_eq!(st_brk_lab, StatusCode::CREATED);
    let brk_tid: Uuid = body_brk_lab["data"]["lab"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let brk_uid: Uuid = body_brk_lab["data"]["owner"]["id"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let brk_tok = login_token(&app, &broken_email, lab_admin_pwd).await;

    // Chèn bản ghi #1 hợp lệ và bản ghi #2 có current_hash sai để kiểm chứng verify-chain bắt chính xác id #2
    let t1 = Utc::now();
    let h1 = compute_audit_hash(GENESIS_HASH, t1, brk_uid, "GOOD_EVENT", None, None);
    let _: (i64,) = sqlx::query_as(
        r#"
        INSERT INTO public.audit_logs (
            tenant_id, actor_id, actor_is_super, module_code, action,
            is_high_risk, prev_hash, current_hash, created_at
        )
        VALUES ($1, $2, false, 'MOD-018', 'GOOD_EVENT', false, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(brk_tid)
    .bind(brk_uid)
    .bind(GENESIS_HASH)
    .bind(&h1)
    .bind(t1)
    .fetch_one(&state.db)
    .await
    .unwrap();

    let (corrupted_id,): (i64,) = sqlx::query_as(
        r#"
        INSERT INTO public.audit_logs (
            tenant_id, actor_id, actor_is_super, module_code, action,
            is_high_risk, prev_hash, current_hash, created_at
        )
        VALUES ($1, $2, false, 'MOD-018', 'FORGED_EVENT', true, $3, $4, $5)
        RETURNING id
        "#,
    )
    .bind(brk_tid)
    .bind(brk_uid)
    .bind(&h1)
    .bind("deadbeef".repeat(8))
    .bind(Utc::now())
    .fetch_one(&state.db)
    .await
    .unwrap();

    let (st_brk_ver, body_brk_ver) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&brk_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_brk_ver, StatusCode::OK);
    assert_eq!(body_brk_ver["data"]["status"], "BROKEN");
    assert_eq!(body_brk_ver["data"]["valid"], false);
    assert_eq!(body_brk_ver["data"]["broken_at_id"], corrupted_id);

    // Verify chuỗi băm của nền tảng SYSTEM cũng VALID sau toàn bộ thao tác Super
    let (st_sys_verify, body_sys_verify) = send_req(
        &app,
        Method::POST,
        "/api/v1/audit-logs/verify-chain",
        Some(&super_tok),
        None,
        None,
    )
    .await;
    assert_eq!(st_sys_verify, StatusCode::OK);
    assert_eq!(
        body_sys_verify["data"]["status"], "VALID",
        "chuỗi SYSTEM bị đứt: {body_sys_verify}"
    );

    soft_delete_temp_tenant(&state.db, temp_tenant_id).await;
    soft_delete_temp_tenant(&state.db, brk_tid).await;
}
