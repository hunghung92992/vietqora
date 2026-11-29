//! Hạ tầng integration test dùng chung: ký JWT RS256, serve JWKS cục bộ,
//! kết nối Supabase local và seed dữ liệu tenant/user.
//!
//! Mọi test tự bỏ qua (return sớm) khi `127.0.0.1:54322` không truy cập được.

#![allow(dead_code)]

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::rand::SystemRandom;
use ring::signature::RsaKeyPair;
use serde_json::Value;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;
use vietqora_api::{AppState, Config, build_router};

const TEST_PKCS8_DER_B64: &str = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC4y2FWitQitQafRCAk4iImPYUJoZj4hK9qxd+fhjjpeu2l4niz7W4cg25dC+lcq6cmPFJjGfZqkfjfiFNgM6FTJkuR6LuaiLzN1U66IN0bQbpn70iczwFzPecMtAEBsF8iXAWeVYQPOveMpjlEM1ZBosYkrSTimpZsbE5pgfbmmw86LZe8LHCJ8gCY196N8dyH5axaS4fFcb4dfPEhthn9nnl+HjtAlI7JTOn2BdqWYkGRdLfciJXBIsH1YdPvoCjGjv1tauoLGFSGK2waK3TgYeakYAOLSKfvCHs/pfRaiQrHmvaWAt4eKEV5n/ANn7tqk+LO1VZswapVPv6/kSINAgMBAAECggEAUrbiMmEAtCpQNQDC3I+FlpVJ07ZL6M1HUWURg++J0OQvtGUq/uqDM2sW/roCsfK5ZhFxFR+9XxVIjxGPtEtX5gaJo91G/9Q9ompci06DeZxRig0edOXpccJfBZ4apz1hT9ldwHHpowGTZZbPojnSXZ200BzaGj30n8JY1LwSHkS8Xe/amUqf9PZKOrjBgky9oZedwcU/bR4JKQJXgGmZKAiPbzXPbxlgSJGfazpjPQahHoU7L9GFL/Xgv61y0f5CJ819NpC1+ODxGerJcgev3sXqr5IV6F48xGv5/bDPJHudtUKqo980zU5/tS9OZvwq3C/By8UnFaMZ2oB7w1LkBwKBgQD3JMeui319SXoGxEUUI2QfIehf5mPn51h6syCa/B+9GfbGKADP9JcjhIfuXVw5ENBTlTxODcuI3HTRZSZoKVrsUssAYbBz5FgK5oINqaaVQmF7WMMkRIZ3DvjFTnV5hrXAd30pv7NUtYTflNWEy/onRGgZoPaGPLQ+yfwhcbLnywKBgQC/aqCvufkzehTn+rXPUN9dBigrxXrMSe7q+fZU7Vz+7OHFEBIK1aVPAuZCOGSqrVOitJmL6pR2HS5tw4Xcl6MvP3JHMrHbQISjpKVJMOlkH3D2P/x0OlxWeUuat5AX7DKIxumrtH2nFaSAeW11gPAuo4cnDfKdq1ufRZ4Mv/HyhwKBgDJX9a0ikQ+Cdi8GsCOoCe8lkxZl8hf9UlK8RnoLvdNhhJlc8L1rz5XWm3H85pphSG6eSciEmt9oOQumlSpGslTNkLilLbKN4zllNzzdQCfLe9wKesXah6GdFSPsFZYJ0OBB9ucYO8mXqFd7E/uXKX/yOVpvJYi2uOjJcGjHpm/9AoGBAKi76rfdHWKWTFWN+LSu2qca5VBofW4WAkkaXV3R+3cxA3f+SZlJabZznNxk78BQl/hGcVAYUhSodqQFhjvFY/EjYa6HbqcSgZnralRRjHtZB+/aycT/KSSFOfNBuwCLkqRli9hze4xNFLy3zZiWN6M1Pc9ciTEZu+Nzr/YXQcWDAoGAHZCVoMBXnSamTw6ALqeMXk8apvYIAqfbN0RLy/sASMWK1BVWji74YU4ubJG2p+OYbUCWF54kov5+ENgN5ZX4Rg8vcmwSh1DXwB4m176eNMbdH8kVpnzh8yMDmiyDTc64pt7y8fM9aJE/VxWqcRn+rifIJU6cLeEvF7Flbv8c2Gg=";

const TEST_KID: &str = "integration-test-key";

pub fn test_key_pair() -> RsaKeyPair {
    let der = base64::engine::general_purpose::STANDARD
        .decode(TEST_PKCS8_DER_B64)
        .expect("decode pkcs8 b64");
    RsaKeyPair::from_pkcs8(&der).expect("parse pkcs8")
}

pub fn sign_token(sub: &str, now: u64) -> String {
    let key = test_key_pair();
    let b64 = |v: &Value| URL_SAFE_NO_PAD.encode(serde_json::to_string(v).unwrap());
    let header = serde_json::json!({"alg": "RS256", "kid": TEST_KID, "typ": "JWT"});
    let payload = serde_json::json!({
        "sub": sub,
        "aud": "authenticated",
        "exp": now + 3600,
    });
    let signing_input = format!("{}.{}", b64(&header), b64(&payload));
    let rng = SystemRandom::new();
    let mut sig = vec![0u8; key.public().modulus_len()];
    key.sign(
        &ring::signature::RSA_PKCS1_SHA256,
        &rng,
        signing_input.as_bytes(),
        &mut sig,
    )
    .expect("sign");
    format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(sig))
}

pub fn now_epoch() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs()
}

/// Serve JWKS test trên loopback; trả URL.
pub async fn spawn_jwks_server() -> String {
    let key = test_key_pair();
    let comps = ring::signature::RsaPublicKeyComponents::<Vec<u8>>::from(key.public());
    let jwk = serde_json::json!({
        "kty": "RSA",
        "kid": TEST_KID,
        "alg": "RS256",
        "use": "sig",
        "n": URL_SAFE_NO_PAD.encode(comps.n),
        "e": URL_SAFE_NO_PAD.encode(comps.e),
    });
    let app = axum::Router::new().route(
        "/auth/v1/.well-known/jwks.json",
        axum::routing::get(move || {
            let jwk = jwk.clone();
            async move { axum::Json(serde_json::json!({ "keys": [jwk] })) }
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("bind jwks server");
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        axum::serve(listener, app).await.expect("jwks server");
    });
    format!("http://{addr}/auth/v1/.well-known/jwks.json")
}

pub const DEFAULT_DB_URL: &str =
    "postgres://postgres:postgres@127.0.0.1:54322/postgres";

/// Test DB dùng chung tenant/UUID cố định nên phải chạy tuần tự, không song song.
pub async fn db_lock() -> tokio::sync::MutexGuard<'static, ()> {
    static LOCK: std::sync::OnceLock<tokio::sync::Mutex<()>> = std::sync::OnceLock::new();
    LOCK.get_or_init(|| tokio::sync::Mutex::new(()))
        .lock()
        .await
}

/// Kết nối Supabase local; `None` khi không truy cập được (CI không có DB).
pub async fn try_connect_db() -> Option<PgPool> {
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| DEFAULT_DB_URL.to_owned());
    let pool = PgPoolOptions::new()
        .max_connections(3)
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy(&url)
        .ok()?;
    match sqlx::query_scalar::<_, i32>("select 1").fetch_one(&pool).await {
        Ok(1) => Some(pool),
        _ => None,
    }
}

/// Router thật trỏ DB local + JWKS test.
pub fn app_with(jwks_url: String) -> axum::Router {
    let cfg = Config::from_lookup(move |k| match k {
        "DATABASE_URL" => Some(DEFAULT_DB_URL.to_owned()),
        "SUPABASE_JWKS_URL" => Some(jwks_url.clone()),
        _ => None,
    })
    .unwrap();
    build_router(AppState::from_config(&cfg).unwrap(), &[])
}

pub async fn call(
    app: &axum::Router,
    method: &str,
    uri: &str,
    token: Option<&str>,
    body: Option<Value>,
) -> (StatusCode, Value) {
    let mut builder = Request::builder().method(method).uri(uri);
    if let Some(t) = token {
        builder = builder.header(axum::http::header::AUTHORIZATION, format!("Bearer {t}"));
    }
    let request = match body {
        Some(b) => builder
            .header(axum::http::header::CONTENT_TYPE, "application/json")
            .body(Body::from(serde_json::to_vec(&b).unwrap()))
            .unwrap(),
        None => builder.body(Body::empty()).unwrap(),
    };
    let res = app.clone().oneshot(request).await.unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 256 * 1024).await.unwrap();
    let v = if bytes.is_empty() {
        Value::Null
    } else {
        serde_json::from_slice(&bytes).unwrap_or(Value::Null)
    };
    (status, v)
}

/// Một Lab test: tenant + user + quyền MOD-003.
pub struct TestLab {
    pub tenant_id: Uuid,
    pub user_id: Uuid,
    pub iqc_lab_id: Uuid,
    pub token: String,
}

/// Dọn sạch mọi dữ liệu IQC + CAPA của tenant (thứ tự FK).
pub async fn purge_tenant(pool: &PgPool, tenant_id: Uuid) {
    let statements = [
        "delete from public.capa_actions where tenant_id = $1",
        "delete from public.capa_incidents where tenant_id = $1",
        "delete from public.iqc_violations where tenant_id = $1",
        "delete from public.iqc_measurements where tenant_id = $1",
        "delete from public.iqc_runs where tenant_id = $1",
        "delete from public.iqc_westgard_configs where tenant_id = $1",
        "delete from public.iqc_control_limits where tenant_id = $1 and superseded_by_id is null",
        "delete from public.iqc_control_limits where tenant_id = $1",
        "delete from public.iqc_chains where tenant_id = $1",
        "delete from public.iqc_qc_lots where tenant_id = $1",
        "delete from public.iqc_qc_materials where tenant_id = $1",
        "delete from public.iqc_instruments where tenant_id = $1",
        "delete from public.iqc_methods where tenant_id = $1",
        "delete from public.iqc_analytes where tenant_id = $1",
        "delete from public.iqc_labs where tenant_id = $1",
        "delete from public.iam_member_permissions where tenant_id = $1",
        "delete from public.iam_users where tenant_id = $1",
        "delete from public.saas_tenants where id = $1",
    ];
    for sql in statements {
        let _ = sqlx::query(sql).bind(tenant_id).execute(pool).await;
    }
}

/// Seed một Lab hoàn chỉnh: tenant LAB-04, iqc_lab, user LAB_STAFF có quyền
/// ghi MOD-003 (hoặc role tuỳ chọn / không quyền).
pub async fn seed_lab(
    pool: &PgPool,
    tag: &str,
    tenant_id: Uuid,
    user_id: Uuid,
    role_code: &str,
    grant_module_permission: bool,
) -> TestLab {
    purge_tenant(pool, tenant_id).await;
    let _ = sqlx::query("delete from auth.users where id = $1")
        .bind(user_id)
        .execute(pool)
        .await;

    sqlx::query(
        "insert into auth.users (id, email, raw_user_meta_data, encrypted_password,
             email_confirmed_at, created_at, updated_at)
         values ($1, $2, '{}'::jsonb, '', now(), now(), now())",
    )
    .bind(user_id)
    .bind(format!("{tag}@iqc-test.vn"))
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "insert into public.saas_tenants (id, lab_code, lab_name, status)
         values ($1, $2, $3, 'LAB-04')",
    )
    .bind(tenant_id)
    .bind(format!("iqc-{tag}"))
    .bind(format!("Phòng IQC test {tag}"))
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "insert into public.iam_users (id, tenant_id, email, role_code)
         values ($1, $2, $3, $4)",
    )
    .bind(user_id)
    .bind(tenant_id)
    .bind(format!("{tag}@iqc-test.vn"))
    .bind(role_code)
    .execute(pool)
    .await
    .unwrap();

    if grant_module_permission {
        sqlx::query(
            "insert into public.iam_member_permissions
                (tenant_id, user_id, module_code, can_view, can_create, can_update, can_delete, can_approve)
             values ($1, $2, 'MOD-003', true, true, true, true, false)",
        )
        .bind(tenant_id)
        .bind(user_id)
        .execute(pool)
        .await
        .unwrap();
    }

    let iqc_lab_id: Uuid = sqlx::query_scalar(
        "insert into public.iqc_labs (tenant_id, name) values ($1, $2) returning id",
    )
    .bind(tenant_id)
    .bind(format!("Khu vực IQC {tag}"))
    .fetch_one(pool)
    .await
    .unwrap();

    TestLab {
        tenant_id,
        user_id,
        iqc_lab_id,
        token: sign_token(&user_id.to_string(), now_epoch()),
    }
}
