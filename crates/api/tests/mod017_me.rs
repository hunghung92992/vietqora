//! Integration test cho `GET /api/v1/me` (MOD-017).
//!
//! - 401 khi thiếu token hoặc token sai (không cần DB).
//! - 200 khi token hợp lệ: ký JWT RS256 bằng test key, serve JWKS qua mini
//!   HTTP server, seed `saas_tenants` + `iam_users` vào Supabase local
//!   (127.0.0.1:54322) rồi gọi router qua `oneshot`.
//! - Test 200 tự bỏ qua khi DB local không truy cập được (CI thiếu Supabase).

use std::time::Duration;

use axum::body::Body;
use axum::http::{Request, StatusCode, header};
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine;
use ring::signature::RsaKeyPair;
use ring::rand::SystemRandom;
use sqlx::postgres::PgPoolOptions;
use sqlx::PgPool;
use tower::ServiceExt;
use uuid::Uuid;
use vietqora_api::{AppState, Config, build_router};

// Cặp khóa RSA 2048 sinh bằng openssl, cùng bộ test key dùng trong
// `crates/api/src/auth/jwks.rs` (nhúng PKCS#8 DER để ký thật trong test).
const TEST_PKCS8_DER_B64: &str = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC4y2FWitQitQafRCAk4iImPYUJoZj4hK9qxd+fhjjpeu2l4niz7W4cg25dC+lcq6cmPFJjGfZqkfjfiFNgM6FTJkuR6LuaiLzN1U66IN0bQbpn70iczwFzPecMtAEBsF8iXAWeVYQPOveMpjlEM1ZBosYkrSTimpZsbE5pgfbmmw86LZe8LHCJ8gCY196N8dyH5axaS4fFcb4dfPEhthn9nnl+HjtAlI7JTOn2BdqWYkGRdLfciJXBIsH1YdPvoCjGjv1tauoLGFSGK2waK3TgYeakYAOLSKfvCHs/pfRaiQrHmvaWAt4eKEV5n/ANn7tqk+LO1VZswapVPv6/kSINAgMBAAECggEAUrbiMmEAtCpQNQDC3I+FlpVJ07ZL6M1HUWURg++J0OQvtGUq/uqDM2sW/roCsfK5ZhFxFR+9XxVIjxGPtEtX5gaJo91G/9Q9ompci06DeZxRig0edOXpccJfBZ4apz1hT9ldwHHpowGTZZbPojnSXZ200BzaGj30n8JY1LwSHkS8Xe/amUqf9PZKOrjBgky9oZedwcU/bR4JKQJXgGmZKAiPbzXPbxlgSJGfazpjPQahHoU7L9GFL/Xgv61y0f5CJ819NpC1+ODxGerJcgev3sXqr5IV6F48xGv5/bDPJHudtUKqo980zU5/tS9OZvwq3C/By8UnFaMZ2oB7w1LkBwKBgQD3JMeui319SXoGxEUUI2QfIehf5mPn51h6syCa/B+9GfbGKADP9JcjhIfuXVw5ENBTlTxODcuI3HTRZSZoKVrsUssAYbBz5FgK5oINqaaVQmF7WMMkRIZ3DvjFTnV5hrXAd30pv7NUtYTflNWEy/onRGgZoPaGPLQ+yfwhcbLnywKBgQC/aqCvufkzehTn+rXPUN9dBigrxXrMSe7q+fZU7Vz+7OHFEBIK1aVPAuZCOGSqrVOitJmL6pR2HS5tw4Xcl6MvP3JHMrHbQISjpKVJMOlkH3D2P/x0OlxWeUuat5AX7DKIxumrtH2nFaSAeW11gPAuo4cnDfKdq1ufRZ4Mv/HyhwKBgDJX9a0ikQ+Cdi8GsCOoCe8lkxZl8hf9UlK8RnoLvdNhhJlc8L1rz5XWm3H85pphSG6eSciEmt9oOQumlSpGslTNkLilLbKN4zllNzzdQCfLe9wKesXah6GdFSPsFZYJ0OBB9ucYO8mXqFd7E/uXKX/yOVpvJYi2uOjJcGjHpm/9AoGBAKi76rfdHWKWTFWN+LSu2qca5VBofW4WAkkaXV3R+3cxA3f+SZlJabZznNxk78BQl/hGcVAYUhSodqQFhjvFY/EjYa6HbqcSgZnralRRjHtZB+/aycT/KSSFOfNBuwCLkqRli9hze4xNFLy3zZiWN6M1Pc9ciTEZu+Nzr/YXQcWDAoGAHZCVoMBXnSamTw6ALqeMXk8apvYIAqfbN0RLy/sASMWK1BVWji74YU4ubJG2p+OYbUCWF54kov5+ENgN5ZX4Rg8vcmwSh1DXwB4m176eNMbdH8kVpnzh8yMDmiyDTc64pt7y8fM9aJE/VxWqcRn+rifIJU6cLeEvF7Flbv8c2Gg=";

const TEST_KID: &str = "integration-test-key";

fn test_key_pair() -> RsaKeyPair {
    let der = base64::engine::general_purpose::STANDARD
        .decode(TEST_PKCS8_DER_B64)
        .expect("decode pkcs8 b64");
    RsaKeyPair::from_pkcs8(&der).expect("parse pkcs8")
}

fn test_jwk_json() -> serde_json::Value {
    let key = test_key_pair();
    let comps = ring::signature::RsaPublicKeyComponents::<Vec<u8>>::from(key.public());
    serde_json::json!({
        "kty": "RSA",
        "kid": TEST_KID,
        "alg": "RS256",
        "use": "sig",
        "n": URL_SAFE_NO_PAD.encode(comps.n),
        "e": URL_SAFE_NO_PAD.encode(comps.e),
    })
}

fn sign_token(sub: &str, now: u64) -> String {
    let key = test_key_pair();
    let b64 = |v: &serde_json::Value| URL_SAFE_NO_PAD.encode(serde_json::to_string(v).unwrap());
    let header = serde_json::json!({"alg": "RS256", "kid": TEST_KID, "typ": "JWT"});
    let payload = serde_json::json!({
        "sub": sub,
        "email": format!("{}@lab-test.vn", &sub[..8]),
        "aud": "authenticated",
        "exp": now + 3600,
    });
    let signing_input = format!("{}.{}", b64(&header), b64(&payload));
    let rng = SystemRandom::new();
    let mut sig = vec![0u8; key.public().modulus_len()];
    key.sign(&ring::signature::RSA_PKCS1_SHA256, &rng, signing_input.as_bytes(), &mut sig)
        .expect("sign");
    format!("{signing_input}.{}", URL_SAFE_NO_PAD.encode(sig))
}

/// Mini JWKS server: serve test key trên loopback, trả về URL.
async fn spawn_jwks_server() -> String {
    use axum::routing::get;
    let jwk = test_jwk_json();
    let app = axum::Router::new().route(
        "/auth/v1/.well-known/jwks.json",
        get(move || {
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

/// Kết nối DB local; trả `None` khi không truy cập được (môi trường CI thiếu Supabase).
async fn try_connect_db() -> Option<PgPool> {
    let url = std::env::var("TEST_DATABASE_URL")
        .unwrap_or_else(|_| "postgres://postgres:postgres@127.0.0.1:54322/postgres".to_owned());
    let pool = PgPoolOptions::new()
        .max_connections(2)
        .acquire_timeout(Duration::from_secs(3))
        .connect_lazy(&url)
        .expect("connect_lazy");
    match sqlx::query_scalar::<_, i32>("select 1").fetch_one(&pool).await {
        Ok(1) => Some(pool),
        _ => None,
    }
}

/// Seed tenant + user dùng UUID cố định; xóa trước để idempotent.
async fn seed(pool: &PgPool) -> (Uuid, Uuid) {
    let tenant_id = Uuid::parse_str("00000000-0000-0000-0000-00000000a001").unwrap();
    let user_id = Uuid::parse_str("00000000-0000-0000-0000-00000000b001").unwrap();

    sqlx::query("delete from public.iam_users where id = $1")
        .bind(user_id)
        .execute(pool)
        .await
        .unwrap();
    sqlx::query("delete from public.saas_tenants where id = $1")
        .bind(tenant_id)
        .execute(pool)
        .await
        .unwrap();

    // `iam_users` FK tới `auth.users` — chèn stub user auth trước.
    sqlx::query(
        "insert into auth.users (id, email, raw_user_meta_data, encrypted_password,
             email_confirmed_at, created_at, updated_at)
         values ($1, $2, '{}'::jsonb, '', now(), now(), now())
         on conflict (id) do nothing",
    )
    .bind(user_id)
    .bind("me-test@lab-test.vn")
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "insert into public.saas_tenants (id, lab_code, lab_name, status)
         values ($1, 'me-test', 'Phòng Test /me', 'LAB-04')",
    )
    .bind(tenant_id)
    .execute(pool)
    .await
    .unwrap();

    sqlx::query(
        "insert into public.iam_users (id, tenant_id, email, role_code)
         values ($1, $2, 'me-test@lab-test.vn', 'LAB_STAFF')",
    )
    .bind(user_id)
    .bind(tenant_id)
    .execute(pool)
    .await
    .unwrap();

    (tenant_id, user_id)
}

async fn cleanup(pool: &PgPool) {
    let user_id = Uuid::parse_str("00000000-0000-0000-0000-00000000b001").unwrap();
    let tenant_id = Uuid::parse_str("00000000-0000-0000-0000-00000000a001").unwrap();
    let _ = sqlx::query("delete from public.iam_users where id = $1")
        .bind(user_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("delete from public.saas_tenants where id = $1")
        .bind(tenant_id)
        .execute(pool)
        .await;
    let _ = sqlx::query("delete from auth.users where id = $1")
        .bind(user_id)
        .execute(pool)
        .await;
}

// --------------------------- Test 401 (không cần DB) -------------------------

#[tokio::test]
async fn me_requires_token() {
    let cfg = Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://nobody:nopass@127.0.0.1:1/none".to_owned()),
        _ => None,
    })
    .unwrap();
    let app = build_router(AppState::from_config(&cfg).unwrap(), &[]);
    let res = app
        .oneshot(Request::builder().uri("/api/v1/me").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

#[tokio::test]
async fn me_rejects_invalid_token() {
    let cfg = Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://nobody:nopass@127.0.0.1:1/none".to_owned()),
        _ => None,
    })
    .unwrap();
    let app = build_router(AppState::from_config(&cfg).unwrap(), &[]);
    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/me")
                .header(header::AUTHORIZATION, "Bearer invalid-token")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(res.status(), StatusCode::UNAUTHORIZED);
}

// --------------------------- Test 200 (cần DB local) -------------------------

#[tokio::test]
async fn me_returns_user_and_lab_when_token_valid() {
    let Some(db) = try_connect_db().await else {
        eprintln!("SKIP: Supabase local (127.0.0.1:54322) không khả dụng.");
        return;
    };

    let (tenant_id, user_id) = seed(&db).await;
    let jwks_url = spawn_jwks_server().await;

    let cfg = Config::from_lookup(|k| match k {
        "DATABASE_URL" => Some("postgres://postgres:postgres@127.0.0.1:54322/postgres".to_owned()),
        "SUPABASE_JWKS_URL" => Some(jwks_url.clone()),
        _ => None,
    })
    .unwrap();
    let app = build_router(AppState::from_config(&cfg).unwrap(), &[]);

    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    let token = sign_token(&user_id.to_string(), now);

    let res = app
        .oneshot(
            Request::builder()
                .uri("/api/v1/me")
                .header(header::AUTHORIZATION, format!("Bearer {token}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    let status = res.status();
    let bytes = axum::body::to_bytes(res.into_body(), 64 * 1024).await.unwrap();
    let body: serde_json::Value = serde_json::from_slice(&bytes).unwrap();

    cleanup(&db).await;
    db.close().await;

    assert_eq!(status, StatusCode::OK, "body: {body}");
    assert_eq!(body["success"], true);
    let data = &body["data"];
    assert_eq!(data["user_id"], user_id.to_string());
    assert_eq!(data["tenant_id"], tenant_id.to_string());
    assert_eq!(data["role"], "LAB_STAFF");
    assert_eq!(data["lab_status"], "LAB-04");
    assert_eq!(data["lab_code"], "me-test");
    assert_eq!(data["lab_name"], "Phòng Test /me");
    assert_eq!(data["email"], "me-test@lab-test.vn");
}
