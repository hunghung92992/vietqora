//! Trình xác minh JWT của Supabase Auth bằng JWKS (RS256).
//!
//! Không dùng crate `jsonwebtoken` (không có trong cache offline): tự dựng
//! theo RFC 7515/7519 — tách token, giải mã header/payload, tra khóa theo
//! `kid` trong JWKS và xác minh chữ ký RSA-PKCS1-v1_5-SHA256 bằng `ring`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::signature::{RsaPublicKeyComponents, RSA_PKCS1_2048_8192_SHA256};
use serde::Deserialize;
use tokio::sync::RwLock;

use vietqora_shared::error::ApiError;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum JwtError {
    #[error("định dạng token không hợp lệ")]
    Malformed,
    #[error("không tìm thấy khóa `kid` trong JWKS")]
    UnknownKey,
    #[error("chữ ký JWT không hợp lệ")]
    BadSignature,
    #[error("token hết hạn")]
    Expired,
    #[error("claim bắt buộc thiếu: {0}")]
    MissingClaim(&'static str),
}

impl JwtError {
    pub fn to_api_error(&self) -> ApiError {
        ApiError::unauthorized()
    }
}

/// Khóa công khai trong bộ JWKS (chỉ hỗ trợ RSA/RS256 — mặc định của Supabase).
#[derive(Debug, Clone, Deserialize)]
pub struct Jwk {
    pub kty: String,
    pub kid: String,
    #[serde(default)]
    pub alg: Option<String>,
    /// Modulus (base64url không đệm).
    pub n: String,
    /// Exponent (base64url không đệm).
    pub e: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct Jwks {
    pub keys: Vec<Jwk>,
}

/// Payload JWT cần cho việc xác thực + dựng `TenantContext`.
#[derive(Debug, Clone, PartialEq)]
pub struct VerifiedClaims {
    pub sub: String,
    pub email: Option<String>,
    /// Thời điểm hết hạn (epoch giây) từ claim `exp`.
    pub exp: u64,
}

/// D dựng khóa xác minh từ một JWK. Trả về `None` nếu không phải RSA/RS256.
fn rsa_components(jwk: &Jwk) -> Result<RsaPublicKeyComponents<Vec<u8>>, JwtError> {
    if jwk.kty != "RSA" {
        return Err(JwtError::UnknownKey);
    }
    if let Some(alg) = &jwk.alg {
        if alg != "RS256" {
            return Err(JwtError::UnknownKey);
        }
    }
    let n = URL_SAFE_NO_PAD
        .decode(&jwk.n)
        .map_err(|_| JwtError::Malformed)?;
    let e = URL_SAFE_NO_PAD
        .decode(&jwk.e)
        .map_err(|_| JwtError::Malformed)?;
    Ok(RsaPublicKeyComponents { n, e })
}

/// Xác minh một JWT (RS256) với bộ khóa JWKS cho trước và trả về claims.
pub fn verify_with_jwks(token: &str, jwks: &Jwks, now: u64) -> Result<VerifiedClaims, JwtError> {
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 {
        return Err(JwtError::Malformed);
    }
    let (header_b64, payload_b64, sig_b64) = (parts[0], parts[1], parts[2]);

    let header: serde_json::Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(header_b64)
            .map_err(|_| JwtError::Malformed)?,
    )
    .map_err(|_| JwtError::Malformed)?;

    let kid = header
        .get("kid")
        .and_then(|k| k.as_str())
        .ok_or(JwtError::MissingClaim("kid"))?;
    let alg = header.get("alg").and_then(|a| a.as_str()).unwrap_or("");
    if alg != "RS256" {
        return Err(JwtError::UnknownKey);
    }

    let jwk = jwks
        .keys
        .iter()
        .find(|k| k.kid == kid)
        .ok_or(JwtError::UnknownKey)?;
    let key = rsa_components(jwk)?;

    let signature = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| JwtError::Malformed)?;
    let signing_input = format!("{header_b64}.{payload_b64}");
    key.verify(&RSA_PKCS1_2048_8192_SHA256, signing_input.as_bytes(), &signature)
        .map_err(|_| JwtError::BadSignature)?;

    let payload: serde_json::Value = serde_json::from_slice(
        &URL_SAFE_NO_PAD
            .decode(payload_b64)
            .map_err(|_| JwtError::Malformed)?,
    )
    .map_err(|_| JwtError::Malformed)?;

    let sub = payload
        .get("sub")
        .and_then(|s| s.as_str())
        .ok_or(JwtError::MissingClaim("sub"))?
        .to_owned();
    let exp = payload
        .get("exp")
        .and_then(|e| e.as_u64())
        .ok_or(JwtError::MissingClaim("exp"))?;
    if exp <= now {
        return Err(JwtError::Expired);
    }
    let email = payload
        .get("email")
        .and_then(|e| e.as_str())
        .map(str::to_owned);

    Ok(VerifiedClaims { sub, email, exp })
}

/// Bộ xác minh có cache JWKS (làm mới định kỳ để xoay khóa không cần restart).
#[derive(Clone)]
pub struct JwksVerifier {
    jwks_url: String,
    http: reqwest::Client,
    inner: Arc<RwLock<Cached>>,
    refresh_interval: Duration,
}

struct Cached {
    keys: HashMap<String, Jwk>,
    fetched_at: Instant,
}

impl JwksVerifier {
    pub fn new(jwks_url: String, refresh_interval: Duration) -> Self {
        Self {
            jwks_url,
            http: reqwest::Client::builder()
                .timeout(Duration::from_secs(5))
                .build()
                .expect("reqwest client build"),
            inner: Arc::new(RwLock::new(Cached {
                keys: HashMap::new(),
                fetched_at: Instant::now() - refresh_interval,
            })),
            refresh_interval,
        }
    }

    /// Lấy JWKS từ Supabase (hoặc cache nếu còn hạn).
    async fn load_keys(&self) -> Result<HashMap<String, Jwk>, JwtError> {
        {
            let cached = self.inner.read().await;
            if !cached.keys.is_empty() && cached.fetched_at.elapsed() < self.refresh_interval {
                return Ok(cached.keys.clone());
            }
        }
        let keys = self.fetch_fresh().await?;
        *self.inner.write().await = Cached {
            keys: keys.clone(),
            fetched_at: Instant::now(),
        };
        Ok(keys)
    }

    async fn fetch_fresh(&self) -> Result<HashMap<String, Jwk>, JwtError> {
        let jwks: Jwks = self
            .http
            .get(&self.jwks_url)
            .send()
            .await
            .map_err(|_| JwtError::UnknownKey)?
            .error_for_status()
            .map_err(|_| JwtError::UnknownKey)?
            .json()
            .await
            .map_err(|_| JwtError::UnknownKey)?;
        let mut keys = HashMap::new();
        for k in jwks.keys {
            keys.insert(k.kid.clone(), k);
        }
        Ok(keys)
    }

    /// Xác minh token (nếu `kid` lạ thì buộc làm mới JWKS một lần rồi thử lại).
    pub async fn verify(&self, token: &str, now: u64) -> Result<VerifiedClaims, JwtError> {
        let keys = self.load_keys().await?;
        let jwks = Jwks {
            keys: keys.values().cloned().collect(),
        };
        match verify_with_jwks(token, &jwks, now) {
            Err(JwtError::UnknownKey) => {
                // Làm mới và thử lại (khóa vừa xoay chưa vào cache).
                let fresh = self.fetch_fresh().await?;
                *self.inner.write().await = Cached {
                    keys: fresh.clone(),
                    fetched_at: Instant::now(),
                };
                let jwks = Jwks {
                    keys: fresh.values().cloned().collect(),
                };
                verify_with_jwks(token, &jwks, now)
            }
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use ring::signature::RSA_PKCS1_SHA256;

    // Cặp khóa RSA 2048 sinh sẵn bằng openssl, nhúng PKCS#8 DER để test ký
    // thật (ring 0.17 không có API sinh khóa runtime).
    const TEST_PKCS8_DER_B64: &str = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC4y2FWitQitQafRCAk4iImPYUJoZj4hK9qxd+fhjjpeu2l4niz7W4cg25dC+lcq6cmPFJjGfZqkfjfiFNgM6FTJkuR6LuaiLzN1U66IN0bQbpn70iczwFzPecMtAEBsF8iXAWeVYQPOveMpjlEM1ZBosYkrSTimpZsbE5pgfbmmw86LZe8LHCJ8gCY196N8dyH5axaS4fFcb4dfPEhthn9nnl+HjtAlI7JTOn2BdqWYkGRdLfciJXBIsH1YdPvoCjGjv1tauoLGFSGK2waK3TgYeakYAOLSKfvCHs/pfRaiQrHmvaWAt4eKEV5n/ANn7tqk+LO1VZswapVPv6/kSINAgMBAAECggEAUrbiMmEAtCpQNQDC3I+FlpVJ07ZL6M1HUWURg++J0OQvtGUq/uqDM2sW/roCsfK5ZhFxFR+9XxVIjxGPtEtX5gaJo91G/9Q9ompci06DeZxRig0edOXpccJfBZ4apz1hT9ldwHHpowGTZZbPojnSXZ200BzaGj30n8JY1LwSHkS8Xe/amUqf9PZKOrjBgky9oZedwcU/bR4JKQJXgGmZKAiPbzXPbxlgSJGfazpjPQahHoU7L9GFL/Xgv61y0f5CJ819NpC1+ODxGerJcgev3sXqr5IV6F48xGv5/bDPJHudtUKqo980zU5/tS9OZvwq3C/By8UnFaMZ2oB7w1LkBwKBgQD3JMeui319SXoGxEUUI2QfIehf5mPn51h6syCa/B+9GfbGKADP9JcjhIfuXVw5ENBTlTxODcuI3HTRZSZoKVrsUssAYbBz5FgK5oINqaaVQmF7WMMkRIZ3DvjFTnV5hrXAd30pv7NUtYTflNWEy/onRGgZoPaGPLQ+yfwhcbLnywKBgQC/aqCvufkzehTn+rXPUN9dBigrxXrMSe7q+fZU7Vz+7OHFEBIK1aVPAuZCOGSqrVOitJmL6pR2HS5tw4Xcl6MvP3JHMrHbQISjpKVJMOlkH3D2P/x0OlxWeUuat5AX7DKIxumrtH2nFaSAeW11gPAuo4cnDfKdq1ufRZ4Mv/HyhwKBgDJX9a0ikQ+Cdi8GsCOoCe8lkxZl8hf9UlK8RnoLvdNhhJlc8L1rz5XWm3H85pphSG6eSciEmt9oOQumlSpGslTNkLilLbKN4zllNzzdQCfLe9wKesXah6GdFSPsFZYJ0OBB9ucYO8mXqFd7E/uXKX/yOVpvJYi2uOjJcGjHpm/9AoGBAKi76rfdHWKWTFWN+LSu2qca5VBofW4WAkkaXV3R+3cxA3f+SZlJabZznNxk78BQl/hGcVAYUhSodqQFhjvFY/EjYa6HbqcSgZnralRRjHtZB+/aycT/KSSFOfNBuwCLkqRli9hze4xNFLy3zZiWN6M1Pc9ciTEZu+Nzr/YXQcWDAoGAHZCVoMBXnSamTw6ALqeMXk8apvYIAqfbN0RLy/sASMWK1BVWji74YU4ubJG2p+OYbUCWF54kov5+ENgN5ZX4Rg8vcmwSh1DXwB4m176eNMbdH8kVpnzh8yMDmiyDTc64pt7y8fM9aJE/VxWqcRn+rifIJU6cLeEvF7Flbv8c2Gg=";

    fn test_key_pair() -> ring::signature::RsaKeyPair {
        let der = base64::engine::general_purpose::STANDARD
            .decode(TEST_PKCS8_DER_B64)
            .expect("decode pkcs8 b64");
        ring::signature::RsaKeyPair::from_pkcs8(&der).expect("parse pkcs8")
    }

    fn generate_jwk() -> (Jwk, ring::signature::RsaKeyPair) {
        let key = test_key_pair();
        let comps = RsaPublicKeyComponents::<Vec<u8>>::from(key.public());
        let n = URL_SAFE_NO_PAD.encode(comps.n);
        let e = URL_SAFE_NO_PAD.encode(comps.e);
        (
            Jwk {
                kty: "RSA".into(),
                kid: "test-key".into(),
                alg: Some("RS256".into()),
                n,
                e,
            },
            key,
        )
    }

    fn sign(key: &ring::signature::RsaKeyPair, header: &str, payload: &str) -> String {
        let rng = ring::rand::SystemRandom::new();
        let signing_input = format!("{header}.{payload}");
        let mut sig = vec![0u8; key.public().modulus_len()];
        key.sign(&RSA_PKCS1_SHA256, &rng, signing_input.as_bytes(), &mut sig)
            .expect("sign");
        URL_SAFE_NO_PAD.encode(sig)
    }

    fn b64(payload: &serde_json::Value) -> String {
        URL_SAFE_NO_PAD.encode(serde_json::to_string(payload).unwrap())
    }

    #[tokio::test]
    async fn valid_token_verifies() {
        let (jwk, key) = generate_jwk();
        let jwks = Jwks { keys: vec![jwk] };
        let now = 1_700_000_000u64;
        let header = serde_json::json!({"alg": "RS256", "kid": "test-key", "typ": "JWT"});
        let payload = serde_json::json!({
            "sub": "11111111-1111-1111-1111-111111111111",
            "email": "nv@lab.vn",
            "exp": now + 3600,
        });
        let sig = sign(&key, &b64(&header), &b64(&payload));
        let token = format!("{}.{}.{}", b64(&header), b64(&payload), sig);

        let claims = verify_with_jwks(&token, &jwks, now).unwrap();
        assert_eq!(claims.sub, "11111111-1111-1111-1111-111111111111");
        assert_eq!(claims.email.as_deref(), Some("nv@lab.vn"));
    }

    #[tokio::test]
    async fn tampered_payload_fails() {
        let (jwk, key) = generate_jwk();
        let jwks = Jwks { keys: vec![jwk] };
        let header = serde_json::json!({"alg": "RS256", "kid": "test-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64});
        let token = format!("{}.{}.{}", b64(&header), b64(&payload), sign(&key, &b64(&header), &b64(&payload)));

        // Đổi payload sau khi ký.
        let other = serde_json::json!({"sub": "victim", "exp": 1_999_999_999u64});
        let forged = format!("{}.{}.{}", b64(&header), b64(&other), token.rsplit('.').next().unwrap());
        assert!(matches!(
            verify_with_jwks(&forged, &jwks, 1_700_000_000),
            Err(JwtError::BadSignature) | Err(JwtError::MissingClaim("sub"))
        ));
    }

    #[tokio::test]
    async fn expired_token_fails() {
        let (jwk, key) = generate_jwk();
        let jwks = Jwks { keys: vec![jwk] };
        let header = serde_json::json!({"alg": "RS256", "kid": "test-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 100u64});
        let token = format!("{}.{}.{}", b64(&header), b64(&payload), sign(&key, &b64(&header), &b64(&payload)));
        assert_eq!(
            verify_with_jwks(&token, &jwks, 200),
            Err(JwtError::Expired)
        );
    }

    #[tokio::test]
    async fn unknown_kid_fails() {
        let (jwk, key) = generate_jwk();
        let jwks = Jwks { keys: vec![Jwk { kid: "other".into(), ..jwk }] };
        let header = serde_json::json!({"alg": "RS256", "kid": "test-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64});
        let token = format!("{}.{}.{}", b64(&header), b64(&payload), sign(&key, &b64(&header), &b64(&payload)));
        assert_eq!(verify_with_jwks(&token, &jwks, 0), Err(JwtError::UnknownKey));
    }

    #[tokio::test]
    async fn wrong_alg_rejected() {
        let (jwk, _key) = generate_jwk();
        let jwks = Jwks { keys: vec![jwk] };
        let header = serde_json::json!({"alg": "none", "kid": "test-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64});
        let token = format!("{}.{}.{}", b64(&header), b64(&payload), "");
        assert_eq!(
            verify_with_jwks(&token, &jwks, 0),
            Err(JwtError::UnknownKey)
        );
    }

    #[tokio::test]
    async fn malformed_token_fails() {
        let (jwk, _key) = generate_jwk();
        let jwks = Jwks { keys: vec![jwk] };
        assert_eq!(
            verify_with_jwks("not-a-token", &jwks, 0),
            Err(JwtError::Malformed)
        );
    }
}
