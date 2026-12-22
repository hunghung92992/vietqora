use axum::http::{Method, Request, StatusCode, header};
use axum::{Router, body::Body};
use serde_json::{Value, json};
use tower::ServiceExt;
use uuid::Uuid;
use vietqora_api::{AppState, Config, build_router};

const PASSWORD: &str = "VietqoraDemo#2026";
const LAB_A: &str = "11111111-0000-4000-8000-000000000001";
const SHA_A: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";
const SHA_B: &str = "bbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbbb";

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
    let st = resp.status();
    let bytes = axum::body::to_bytes(resp.into_body(), 4 * 1024 * 1024)
        .await
        .expect("body");
    (st, serde_json::from_slice(&bytes).unwrap_or(json!({})))
}

async fn st(app: &Router, m: Method, uri: &str, tok: &str, body: Option<Value>) -> StatusCode {
    req(app, m, uri, Some(tok), body).await.0
}

async fn login(app: &Router, code: &str) -> String {
    let body = json!({"identifier": code, "password": PASSWORD});
    let (code_st, res) = req(app, Method::POST, "/api/v1/auth/login", None, Some(body)).await;
    assert_eq!(code_st, StatusCode::OK, "login {code}: {res}");
    res["data"]["access_token"]
        .as_str()
        .expect("tok")
        .to_owned()
}

async fn seed_file(db: &sqlx::PgPool, tenant: Uuid, uploader: Uuid, sha: &str) -> Uuid {
    let id = Uuid::new_v4();
    let key = format!("{tenant}/MOD-004/{tenant}/{id}_doc.pdf");
    sqlx::query("INSERT INTO public.evidence_files(id,tenant_id,owner_module,owner_id,file_name,mime_type,file_size_bytes,s3_key,sha256,status,uploaded_by) VALUES($1,$2,'MOD-004',$2,'doc_2429.pdf','application/pdf',1024,$3,$4,'COMMITTED',$5)")
        .bind(id).bind(tenant).bind(key).bind(sha).bind(uploader).execute(db).await.expect("seed file");
    id
}

#[tokio::test]
async fn mod004_lifecycle_inherit_lock_verify_tamper_reopen_and_rbac() {
    let (app, state) = setup();
    let (admin_a, staff_a, viewer_a, admin_b) = (
        login(&app, "LABA-ADM").await,
        login(&app, "LABA-KTV").await,
        login(&app, "LABA-VWR").await,
        login(&app, "LABB-ADM").await,
    );
    let tenant_a = Uuid::parse_str(LAB_A).expect("lab a");
    let admin_id: Uuid =
        sqlx::query_scalar("SELECT id FROM public.users WHERE employee_code='LABA-ADM'")
            .fetch_one(&state.db)
            .await
            .expect("admin id");

    let max_y: Option<i32> = sqlx::query_scalar(
        "SELECT MAX(fiscal_year) FROM public.iso2429_cabinets WHERE fiscal_year >= 2040",
    )
    .fetch_one(&state.db)
    .await
    .expect("max year");
    let y1 = max_y.map_or(2040, |y| y + 1);
    let y2 = y1 + 1;
    let u_c1 = format!("/api/v1/iso2429/cabinets/{y1}");
    let u_c2 = format!("/api/v1/iso2429/cabinets/{y2}");
    let u_lock1 = format!("/api/v1/iso2429/cabinets/{y1}/lock");
    let u_ver1 = format!("/api/v1/iso2429/cabinets/{y1}/verify");
    let u_reopen1 = format!("/api/v1/iso2429/cabinets/{y1}/reopen");

    // 1. Viewer 404 before cabinet exists; Admin auto-creates + seeds 169 evals
    assert_eq!(
        st(&app, Method::GET, &u_c1, &viewer_a, None).await,
        StatusCode::NOT_FOUND
    );
    let (s_c1, c1) = req(&app, Method::GET, &u_c1, Some(&admin_a), None).await;
    assert_eq!(s_c1, StatusCode::OK, "create y1: {c1}");
    let cab1_id = Uuid::parse_str(c1["data"]["id"].as_str().expect("cab1")).expect("uuid");
    let evals = c1["data"]["evaluations"].as_array().expect("evals");
    assert_eq!(evals.len(), 169);
    let eval_id = evals
        .iter()
        .find(|e| e["criterion_code"] == "1.1")
        .expect("1.1")["id"]
        .as_str()
        .expect("id")
        .to_owned();
    let u_eval = format!("/api/v1/iso2429/evaluations/{eval_id}");

    // 2. Scoped chapter RBAC + Zero-PII + Lab B IDOR
    let ok_p = json!({"status":"D","sub_items_json":[],"comment":"Dat tieu chi 1.1"});
    let pii_p = json!({"status":"D","sub_items_json":[],"comment":"PID|1234567890|BN"});
    assert_eq!(
        st(&app, Method::PATCH, &u_eval, &staff_a, Some(ok_p.clone())).await,
        StatusCode::FORBIDDEN
    );
    assert_eq!(
        st(&app, Method::PATCH, &u_eval, &admin_a, Some(pii_p)).await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    assert_eq!(
        st(&app, Method::PATCH, &u_eval, &admin_b, Some(ok_p.clone())).await,
        StatusCode::NOT_FOUND
    );
    assert_eq!(
        st(&app, Method::PATCH, &u_eval, &admin_a, Some(ok_p)).await,
        StatusCode::OK
    );

    // 3. Committed S3 files + MULTI_YEAR & ANNUAL evidence; VIEWER forbidden on write
    let f_multi = seed_file(&state.db, tenant_a, admin_id, SHA_A).await;
    let f_ann = seed_file(&state.db, tenant_a, admin_id, SHA_B).await;
    let m_body = json!({"criterion_code":"1.1","chapter_no":1,"evidence_scope":"MULTI_YEAR","valid_from_year":y1,"source_kind":"S3","evidence_file_id":f_multi,"file_name_snapshot":"org.pdf","sha256":SHA_A});
    assert_eq!(
        st(
            &app,
            Method::POST,
            "/api/v1/iso2429/evidence",
            &viewer_a,
            Some(m_body.clone())
        )
        .await,
        StatusCode::FORBIDDEN
    );
    let (st_em, em) = req(
        &app,
        Method::POST,
        "/api/v1/iso2429/evidence",
        Some(&admin_a),
        Some(m_body),
    )
    .await;
    assert_eq!(st_em, StatusCode::OK, "multi: {em}");
    let multi_id = em["data"]["id"].as_str().expect("multi id").to_owned();
    let a_body = json!({"cabinet_id":cab1_id,"criterion_code":"1.2","chapter_no":1,"evidence_scope":"ANNUAL","fiscal_year":y1,"valid_from_year":y1,"valid_until_year":y1,"source_kind":"S3","evidence_file_id":f_ann,"file_name_snapshot":"plan.pdf","sha256":SHA_B});
    assert_eq!(
        st(
            &app,
            Method::POST,
            "/api/v1/iso2429/evidence",
            &admin_a,
            Some(a_body)
        )
        .await,
        StatusCode::OK
    );

    // 4. TV-2429-08: Inherit to Y+1 (idempotent, cloned_s3_objects=0, creates ANNUAL MISSING)
    assert_eq!(
        st(&app, Method::GET, &u_c2, &admin_a, None).await,
        StatusCode::OK
    );
    let u_inh2 = format!("/api/v1/iso2429/cabinets/{y2}/inherit-multi-year");
    let (st_inh1, inh1) = req(&app, Method::POST, &u_inh2, Some(&admin_a), None).await;
    assert_eq!(st_inh1, StatusCode::OK, "inh1: {inh1}");
    assert_eq!(inh1["data"]["cloned_s3_objects"], 0);
    assert!(inh1["data"]["inherited"].as_u64().unwrap_or(0) >= 1);
    assert_eq!(inh1["data"]["annual_missing"], 1);
    let (st_inh2, inh2) = req(&app, Method::POST, &u_inh2, Some(&admin_a), None).await;
    assert_eq!(
        (st_inh2, inh2["data"]["annual_missing"].as_u64()),
        (StatusCode::OK, Some(0))
    );

    // 5. Lock Y2 with ANNUAL MISSING blocked (409)
    let u_lock2 = format!("/api/v1/iso2429/cabinets/{y2}/lock");
    assert_eq!(
        st(&app, Method::POST, &u_lock2, &admin_a, None).await,
        StatusCode::CONFLICT
    );

    // 6. Concurrent Lock Y1 -> exactly 1 OK, 1 CONFLICT (RECORD_LOCKED)
    let (r1, r2) = tokio::join!(
        req(&app, Method::POST, &u_lock1, Some(&admin_a), None),
        req(&app, Method::POST, &u_lock1, Some(&admin_a), None),
    );
    assert_eq!(
        (
            [r1.0, r2.0]
                .iter()
                .filter(|&&s| s == StatusCode::OK)
                .count(),
            [r1.0, r2.0]
                .iter()
                .filter(|&&s| s == StatusCode::CONFLICT)
                .count()
        ),
        (1, 1),
        "race lock: {r1:?} | {r2:?}"
    );

    // 7. PATCH on LOCKED -> 409; TV-2429-09: supersede MULTI_YEAR -> Y1 verify still VALID
    assert_eq!(
        st(
            &app,
            Method::PATCH,
            &u_eval,
            &admin_a,
            Some(json!({"status":"K","sub_items_json":[]}))
        )
        .await,
        StatusCode::CONFLICT
    );
    let u_sup = format!("/api/v1/iso2429/evidence/{multi_id}/supersede");
    assert_eq!(
        st(&app, Method::POST, &u_sup, &admin_a, None).await,
        StatusCode::OK
    );
    let (st_ver, ver) = req(&app, Method::POST, &u_ver1, Some(&admin_a), None).await;
    assert_eq!(
        (st_ver, ver["data"]["status"].as_str()),
        (StatusCode::OK, Some("VALID"))
    );

    // 8. VIEWER list evidence sees ACTIVE only and no s3_key / evidence_file_id
    let u_ev1 = format!("/api/v1/iso2429/cabinets/{y1}/evidence");
    let (st_vl, vl) = req(&app, Method::GET, &u_ev1, Some(&viewer_a), None).await;
    assert_eq!(st_vl, StatusCode::OK);
    for item in vl["data"].as_array().expect("viewer list") {
        assert_eq!(item["status"], "ACTIVE");
        assert!(item.get("s3_key").is_none() && item["evidence_file_id"].is_null());
    }

    // 9. Reopen short reason -> 422; DB tamper -> TAMPERED; Reopen valid -> OPEN
    assert_eq!(
        st(
            &app,
            Method::POST,
            &u_reopen1,
            &admin_a,
            Some(json!({"reason":"ngan qua"}))
        )
        .await,
        StatusCode::UNPROCESSABLE_ENTITY
    );
    sqlx::query(
        "ALTER TABLE public.iso2429_cabinets DISABLE TRIGGER iso2429_cabinets_guard_locked",
    )
    .execute(&state.db)
    .await
    .expect("dis");
    sqlx::query("UPDATE public.iso2429_cabinets SET integrity_hash=repeat('f',64) WHERE id=$1")
        .bind(cab1_id)
        .execute(&state.db)
        .await
        .expect("tamper");
    sqlx::query("ALTER TABLE public.iso2429_cabinets ENABLE TRIGGER iso2429_cabinets_guard_locked")
        .execute(&state.db)
        .await
        .expect("en");
    let (st_tam, tam) = req(&app, Method::POST, &u_ver1, Some(&admin_a), None).await;
    assert_eq!(
        (st_tam, tam["data"]["status"].as_str()),
        (StatusCode::OK, Some("TAMPERED"))
    );
    let ro_body = json!({"reason":"Mo khoa tu 2429 de bo sung minh chung sau danh gia noi bo"});
    let (st_ro, ro) = req(
        &app,
        Method::POST,
        &u_reopen1,
        Some(&admin_a),
        Some(ro_body),
    )
    .await;
    assert_eq!(
        (st_ro, ro["data"]["status"].as_str()),
        (StatusCode::OK, Some("OPEN"))
    );
}
