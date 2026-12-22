use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use vietqora_api::{AppState, Config, build_router};

const PASSWORD: &str = "VietqoraDemo#2026";
const LAB_A: &str = "11111111-0000-4000-8000-000000000001";
const SHA_V1: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA_V2: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

fn setup() -> (Router, AppState) {
    let _ = dotenvy::from_filename("../../.env");
    let _ = dotenvy::dotenv();
    let cfg = Config::from_env().expect("local test config");
    let state = AppState::from_config(&cfg).expect("local test state");
    (
        build_router(state.clone(), &cfg.cors_allowed_origins),
        state,
    )
}

async fn req(
    app: &Router,
    m: Method,
    uri: &str,
    tok: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut b = Request::builder().method(m).uri(uri);
    if let Some(t) = tok {
        b = b.header(header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let r = match body {
        Some(v) => b
            .header(header::CONTENT_TYPE, "application/json")
            .body(Body::from(v.to_string()))
            .expect("req"),
        None => b.body(Body::empty()).expect("req"),
    };
    let resp = app.clone().oneshot(r).await.expect("resp");
    let status = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 2 * 1024 * 1024)
        .await
        .expect("body");
    (
        status,
        serde_json::from_slice(&bytes).unwrap_or_else(|_| json!({})),
    )
}

async fn st(app: &Router, m: Method, uri: &str, tok: &str, body: Option<Value>) -> StatusCode {
    req(app, m, uri, Some(tok), body).await.0
}

async fn login(app: &Router, code: &str) -> String {
    let (s, body) = req(
        app,
        Method::POST,
        "/api/v1/auth/login",
        None,
        Some(json!({"identifier":code,"password":PASSWORD})),
    )
    .await;
    assert_eq!(s, StatusCode::OK, "login {code}: {body}");
    body["data"]["access_token"]
        .as_str()
        .expect("token")
        .to_owned()
}

async fn seed_file(
    db: &sqlx::PgPool,
    tenant: Uuid,
    owner: Uuid,
    uploader: Uuid,
    name: &str,
    sha: &str,
) -> Uuid {
    let id = Uuid::new_v4();
    let key = format!("{tenant}/DOCUMENTS/{owner}/{id}_{name}");
    sqlx::query("INSERT INTO public.evidence_files(id,tenant_id,owner_module,owner_id,file_name,mime_type,file_size_bytes,s3_key,sha256,status,uploaded_by) VALUES($1,$2,'DOCUMENTS',$3,$4,'application/pdf',1024,$5,$6,'COMMITTED',$7)")
        .bind(id).bind(tenant).bind(owner).bind(name).bind(key).bind(sha).bind(uploader)
        .execute(db).await.expect("seed file");
    id
}

#[tokio::test]
async fn documents_full_lifecycle_idor_pii_criteria_sync_and_controlled_copy() {
    let (app, state) = setup();
    let (admin, viewer, admin_b) = (
        login(&app, "LABA-ADM").await,
        login(&app, "LABA-VWR").await,
        login(&app, "LABB-ADM").await,
    );
    let tenant_a = Uuid::parse_str(LAB_A).expect("lab a");
    let admin_id: Uuid =
        sqlx::query_scalar("SELECT id FROM public.users WHERE employee_code='LABA-ADM'")
            .fetch_one(&state.db)
            .await
            .expect("admin id");

    let code = format!("SOP-T-{}", &Uuid::new_v4().simple().to_string()[..8]);
    let f_v1 = seed_file(&state.db, tenant_a, tenant_a, admin_id, "v1.pdf", SHA_V1).await;

    // 1. Zero-PII & invalid 2429 criterion rejection (422)
    assert_eq!(st(&app, Method::POST, "/api/v1/documents", &admin, Some(json!({"doc_code":&code,"title":"PID|1|BN 079099123456","category":"SOP","version":"1.0","evidence_file_id":f_v1}))).await, StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(st(&app, Method::POST, "/api/v1/documents", &admin, Some(json!({"doc_code":&code,"title":"Hop le","category":"SOP","version":"1.0","iso2429_criteria":["99.9"],"evidence_file_id":f_v1}))).await, StatusCode::UNPROCESSABLE_ENTITY);

    // 2. Create DRAFT v1 with tenant_id-owned COMMITTED file + next_review_date
    let (st_c1, c1) = req(&app, Method::POST, "/api/v1/documents", Some(&admin), Some(json!({"doc_code":&code,"title":"Quy trinh kiem thu tai lieu","category":"SOP","version":"1.0","next_review_date":"2027-06-30","iso2429_criteria":["2.1","8.1"],"evidence_file_id":f_v1}))).await;
    assert_eq!(st_c1, StatusCode::OK, "create v1: {c1}");
    let id1 = c1["data"]["id"].as_str().expect("v1 id").to_owned();
    let (u1, u1_sub, u1_pub, u1_ack, u1_acks, u1_cc) = (
        format!("/api/v1/documents/{id1}"),
        format!("/api/v1/documents/{id1}/submit"),
        format!("/api/v1/documents/{id1}/publish"),
        format!("/api/v1/documents/{id1}/ack"),
        format!("/api/v1/documents/{id1}/acknowledgements"),
        format!("/api/v1/documents/{id1}/controlled-copy"),
    );

    // VIEWER cannot see DRAFT or download DRAFT file
    assert_eq!(
        st(&app, Method::GET, &u1, &viewer, None).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        st(
            &app,
            Method::GET,
            &format!("/api/v1/files/{f_v1}/download-url"),
            &viewer,
            None
        )
        .await,
        StatusCode::FORBIDDEN
    );

    // 3. Submit + Publish v1 -> creates SOP_REVIEW calendar event + syncs 2429 evidence
    assert_eq!(
        st(&app, Method::POST, &u1_sub, &admin, None).await,
        StatusCode::OK
    );
    assert_eq!(
        st(&app, Method::POST, &u1_pub, &admin, None).await,
        StatusCode::OK
    );
    let cal_cnt: i64 = sqlx::query_scalar("SELECT count(*) FROM public.calendar_events WHERE tenant_id=$1 AND source_ref_id=$2::uuid AND event_type='SOP_REVIEW'")
        .bind(tenant_a).bind(&id1).fetch_one(&state.db).await.expect("cal");
    assert_eq!(cal_cnt, 1);

    // 4. VIEWER detail hides s3_key, controlled-copy returns evidence_file_id + no s3_key, download-url 200, ACK idempotent, ack list 403
    let (st_vd, vd) = req(&app, Method::GET, &u1, Some(&viewer), None).await;
    assert_eq!(st_vd, StatusCode::OK);
    assert!(vd["data"]["s3_key"].is_null());
    let (st_cc, cc) = req(&app, Method::GET, &u1_cc, Some(&viewer), None).await;
    assert_eq!(st_cc, StatusCode::OK, "cc: {cc}");
    assert_eq!(
        cc["data"]["evidence_file_id"].as_str(),
        Some(f_v1.to_string().as_str())
    );
    assert!(cc["data"].get("s3_key").is_none());
    assert_eq!(
        st(
            &app,
            Method::GET,
            &format!("/api/v1/files/{f_v1}/download-url"),
            &viewer,
            None
        )
        .await,
        StatusCode::OK
    );
    assert_eq!(
        st(&app, Method::POST, &u1_ack, &viewer, None).await,
        StatusCode::OK
    );
    assert_eq!(
        st(&app, Method::POST, &u1_ack, &viewer, None).await,
        StatusCode::OK
    );
    assert_eq!(
        st(&app, Method::GET, &u1_acks, &viewer, None).await,
        StatusCode::FORBIDDEN
    );

    // 5. Cross-lab IDOR: Lab B gets 404 on Lab A SOP
    assert_eq!(
        st(&app, Method::GET, &u1, &admin_b, None).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        st(&app, Method::POST, &u1_ack, &admin_b, None).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        st(&app, Method::GET, &u1_cc, &admin_b, None).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        st(
            &app,
            Method::PATCH,
            &u1,
            &admin_b,
            Some(json!({"iso2429_criteria":["1.1"]}))
        )
        .await,
        StatusCode::NOT_FOUND
    );

    // 6. PATCH ACTIVE criteria syncs iso2429_evidence_items + blocks upload on ACTIVE SOP (409)
    assert_eq!(
        st(
            &app,
            Method::PATCH,
            &u1,
            &admin,
            Some(json!({"iso2429_criteria":["2.1","1.1"]}))
        )
        .await,
        StatusCode::OK
    );
    let crits: Vec<String> = sqlx::query_scalar("SELECT criterion_code FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND sop_document_id=$2::uuid AND status='ACTIVE' ORDER BY criterion_code")
        .bind(tenant_a).bind(&id1).fetch_all(&state.db).await.expect("crits");
    assert_eq!(crits, vec!["1.1".to_owned(), "2.1".to_owned()]);
    let up_body = json!({"owner_module":"DOCUMENTS","owner_id":&id1,"file_name":"extra.pdf","mime_type":"application/pdf","file_size_bytes":100,"client_sha256":SHA_V2});
    assert_eq!(
        st(
            &app,
            Method::POST,
            "/api/v1/files/presign",
            &admin,
            Some(up_body.clone())
        )
        .await,
        StatusCode::CONFLICT
    );

    // 7. Publish v2 -> auto-OBSOLETES v1, supersedes v1 evidence, locks PATCH & upload (409), hides v1 from VIEWER (404)
    let f_v2 = seed_file(&state.db, tenant_a, tenant_a, admin_id, "v2.pdf", SHA_V2).await;
    let (st_c2, c2) = req(&app, Method::POST, "/api/v1/documents", Some(&admin), Some(json!({"doc_code":&code,"title":"Quy trinh kiem thu tai lieu v2","category":"SOP","version":"2.0","iso2429_criteria":["2.1"],"evidence_file_id":f_v2}))).await;
    assert_eq!(st_c2, StatusCode::OK, "create v2: {c2}");
    let id2 = c2["data"]["id"].as_str().expect("v2 id").to_owned();
    assert_eq!(
        st(
            &app,
            Method::POST,
            &format!("/api/v1/documents/{id2}/publish"),
            &admin,
            None
        )
        .await,
        StatusCode::OK
    );

    let (_, v1_after) = req(&app, Method::GET, &u1, Some(&admin), None).await;
    assert_eq!(v1_after["data"]["status"].as_str(), Some("OBSOLETE"));
    assert_eq!(
        v1_after["data"]["superseded_by_id"].as_str(),
        Some(id2.as_str())
    );
    let v1_ev: i64 = sqlx::query_scalar("SELECT count(*) FROM public.iso2429_evidence_items WHERE tenant_id=$1 AND sop_document_id=$2::uuid AND status='ACTIVE'")
        .bind(tenant_a).bind(&id1).fetch_one(&state.db).await.expect("v1 ev");
    assert_eq!(v1_ev, 0);
    assert_eq!(
        st(
            &app,
            Method::PATCH,
            &u1,
            &admin,
            Some(json!({"iso2429_criteria":["2.1"]}))
        )
        .await,
        StatusCode::CONFLICT
    );
    assert_eq!(
        st(
            &app,
            Method::POST,
            "/api/v1/files/presign",
            &admin,
            Some(up_body)
        )
        .await,
        StatusCode::CONFLICT
    );
    assert_eq!(
        st(&app, Method::GET, &u1, &viewer, None).await,
        StatusCode::NOT_FOUND
    );
}
