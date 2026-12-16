//! Trình xác minh JWT của Supabase Auth — RS256 (RSA-PKCS1) và ES256 (ECDSA P-256).
//!
//! Tự dựng theo RFC 7515/7519 dùng `ring`.
//! - RS256: xác minh bằng `ring::signature::RSA_PKCS1_2048_8192_SHA256`.
//! - ES256: xác minh bằng `ring::signature::ECDSA_P256_SHA256_FIXED`.
//!
//! Chặn tuyệt đối `alg: none` và mọi giá trị `HS*`.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::signature::{
    ECDSA_P256_SHA256_FIXED, RSA_PKCS1_2048_8192_SHA256, RsaPublicKeyComponents, UnparsedPublicKey,
};
use serde::Deserialize;
use tokio::sync::RwLock;

use vietqora_domain::ApiError;

#[derive(Debug, Clone, PartialEq, thiserror::Error)]
pub enum JwtError {
    #[error("định dạng token không hợp lệ")]
    Malformed,
    #[error("thuật toán ký JWT không được hỗ trợ")]
    UnsupportedAlgorithm,
    #[error("không tìm thấy khóa `kid` trong JWKS")]
    UnknownKey,
    #[error("chữ ký JWT không hợp lệ")]
    BadSignature,
    #[error("token hết hạn")]
    Expired,
    #[error("claim bắt buộc thiếu: {0}")]
    MissingClaim(&'static str),
    #[error("lỗi khác: {0}")]
    Other(String),
}

impl JwtError {
    pub fn to_api_error(&self) -> ApiError {
        ApiError::unauthorized()
    }
}

/// Khóa công khai trong bộ JWKS — RSA (RS256) hoặc EC P-256 (ES256).
#[derive(Debug, Clone, Deserialize)]
pub struct Jwk {
    pub kty: String,
    pub kid: String,
    #[serde(default)]
    pub alg: Option<String>,
    // RSA fields
    #[serde(default)]
    pub n: String,
    #[serde(default)]
    pub e: String,
    // EC fields (P-256)
    #[serde(default)]
    pub crv: Option<String>,
    #[serde(default)]
    pub x: Option<String>,
    #[serde(default)]
    pub y: Option<String>,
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
    /// JWT ID dùng để ràng buộc revocation theo phiên.
    pub jti: Option<String>,
    /// Thời điểm phát hành (epoch giây) dùng để đối chiếu revocation.
    pub iat: u64,
    /// Issuer bắt buộc của Supabase Auth.
    pub iss: String,
    /// Thời điểm hết hạn (epoch giây) từ claim `exp`.
    pub exp: u64,
}

/// Xác minh một JWT với JWKS, bắt buộc `aud=authenticated` và `iss` tồn tại.
///
/// Hàm này giữ API thuần để unit test; lớp HTTP dùng
/// [`verify_with_jwks_for_issuer`] nhằm đối chiếu issuer đã cấu hình.
pub fn verify_with_jwks(token: &str, jwks: &Jwks, now: u64) -> Result<VerifiedClaims, JwtError> {
    verify_with_jwks_for_issuer(token, jwks, now, None)
}

/// Xác minh một JWT và ràng buộc issuer với Supabase Auth đang cấu hình.
pub fn verify_with_jwks_for_issuer(
    token: &str,
    jwks: &Jwks,
    now: u64,
    expected_issuer: Option<&str>,
) -> Result<VerifiedClaims, JwtError> {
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
    if alg != "RS256" && alg != "ES256" {
        return Err(JwtError::UnsupportedAlgorithm);
    }

    let jwk = jwks
        .keys
        .iter()
        .find(|k| k.kid == kid)
        .ok_or(JwtError::UnknownKey)?;

    let signature = URL_SAFE_NO_PAD
        .decode(sig_b64)
        .map_err(|_| JwtError::Malformed)?;
    let signing_input = format!("{header_b64}.{payload_b64}");

    match alg {
        "RS256" => verify_rs256(jwk, signing_input.as_bytes(), &signature)?,
        "ES256" => verify_es256(jwk, signing_input.as_bytes(), &signature)?,
        _ => return Err(JwtError::UnsupportedAlgorithm),
    }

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
    if let Some(nbf) = payload.get("nbf").and_then(|n| n.as_u64())
        && nbf > now.saturating_add(30)
    {
        return Err(JwtError::Expired);
    }
    let aud = payload.get("aud").ok_or(JwtError::MissingClaim("aud"))?;
    let valid_aud = match aud {
        serde_json::Value::String(s) => s == "authenticated",
        serde_json::Value::Array(arr) => arr.iter().any(|v| v.as_str() == Some("authenticated")),
        _ => false,
    };
    if !valid_aud {
        return Err(JwtError::MissingClaim("aud"));
    }

    let iss = payload
        .get("iss")
        .and_then(|value| value.as_str())
        .filter(|value| !value.trim().is_empty())
        .ok_or(JwtError::MissingClaim("iss"))?;
    if let Some(expected) = expected_issuer
        && iss != expected
    {
        return Err(JwtError::MissingClaim("iss"));
    }

    let iat = payload
        .get("iat")
        .and_then(|value| value.as_u64())
        .ok_or(JwtError::MissingClaim("iat"))?;
    let jti = payload
        .get("jti")
        .and_then(|value| value.as_str())
        .map(str::to_owned);
    let email = payload
        .get("email")
        .and_then(|e| e.as_str())
        .map(str::to_owned);

    Ok(VerifiedClaims {
        sub,
        email,
        jti,
        iat,
        iss: iss.to_owned(),
        exp,
    })
}

fn verify_rs256(jwk: &Jwk, msg: &[u8], sig: &[u8]) -> Result<(), JwtError> {
    if jwk.kty != "RSA" {
        return Err(JwtError::UnsupportedAlgorithm);
    }
    if let Some(alg) = &jwk.alg
        && alg != "RS256"
    {
        return Err(JwtError::UnsupportedAlgorithm);
    }
    if jwk.n.is_empty() || jwk.e.is_empty() {
        return Err(JwtError::Malformed);
    }
    let n = URL_SAFE_NO_PAD
        .decode(&jwk.n)
        .map_err(|_| JwtError::Malformed)?;
    let e = URL_SAFE_NO_PAD
        .decode(&jwk.e)
        .map_err(|_| JwtError::Malformed)?;
    RsaPublicKeyComponents { n, e }
        .verify(&RSA_PKCS1_2048_8192_SHA256, msg, sig)
        .map_err(|_| JwtError::BadSignature)
}

fn verify_es256(jwk: &Jwk, msg: &[u8], sig: &[u8]) -> Result<(), JwtError> {
    if jwk.kty != "EC" {
        return Err(JwtError::UnsupportedAlgorithm);
    }
    if let Some(alg) = &jwk.alg
        && alg != "ES256"
    {
        return Err(JwtError::UnsupportedAlgorithm);
    }
    if jwk.crv.as_deref() != Some("P-256") {
        return Err(JwtError::UnsupportedAlgorithm);
    }
    let x_b64 = jwk.x.as_deref().ok_or(JwtError::Malformed)?;
    let y_b64 = jwk.y.as_deref().ok_or(JwtError::Malformed)?;
    let x = URL_SAFE_NO_PAD
        .decode(x_b64)
        .map_err(|_| JwtError::Malformed)?;
    let y = URL_SAFE_NO_PAD
        .decode(y_b64)
        .map_err(|_| JwtError::Malformed)?;
    let mut pk_bytes = Vec::with_capacity(1 + x.len() + y.len());
    pk_bytes.push(0x04);
    pk_bytes.extend_from_slice(&x);
    pk_bytes.extend_from_slice(&y);
    UnparsedPublicKey::new(&ECDSA_P256_SHA256_FIXED, &pk_bytes)
        .verify(msg, sig)
        .map_err(|_| JwtError::BadSignature)
}

/// Bộ xác minh có cache JWKS (tự làm mới khi hết TTL hoặc gặp `kid` lạ, có cooldown & singleflight chống DoS).
#[derive(Clone)]
pub struct JwksVerifier {
    jwks_url: String,
    /// Issuer bắt buộc của Supabase Auth (ví dụ `http://127.0.0.1:54321/auth/v1`).
    expected_issuer: Option<String>,
    http: reqwest::Client,
    inner: Arc<RwLock<Cached>>,
    refresh_lock: Arc<tokio::sync::Mutex<()>>,
    refresh_interval: Duration,
    refetch_cooldown: Duration,
}

struct Cached {
    keys: HashMap<String, Jwk>,
    fetched_at: Option<Instant>,
    last_attempt: Option<Instant>,
}

impl JwksVerifier {
    pub fn new(jwks_url: String, refresh_interval: Duration) -> Result<Self, JwtError> {
        Self::new_with_issuer(jwks_url, refresh_interval, None)
    }

    pub fn new_with_issuer(
        jwks_url: String,
        refresh_interval: Duration,
        expected_issuer: Option<String>,
    ) -> Result<Self, JwtError> {
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(5))
            .build()
            .map_err(|e| JwtError::Other(format!("reqwest client build: {e}")))?;
        Ok(Self {
            jwks_url,
            expected_issuer,
            http,
            inner: Arc::new(RwLock::new(Cached {
                keys: HashMap::new(),
                fetched_at: None,
                last_attempt: None,
            })),
            refresh_lock: Arc::new(tokio::sync::Mutex::new(())),
            refresh_interval,
            refetch_cooldown: Duration::from_secs(30),
        })
    }

    async fn load_keys(&self) -> Result<HashMap<String, Jwk>, JwtError> {
        {
            let cached = self.inner.read().await;
            if !cached.keys.is_empty()
                && cached
                    .fetched_at
                    .is_some_and(|t| t.elapsed() < self.refresh_interval)
            {
                return Ok(cached.keys.clone());
            }
        }
        self.refresh_keys(false).await
    }

    async fn refresh_keys(&self, on_unknown_kid: bool) -> Result<HashMap<String, Jwk>, JwtError> {
        let _guard = self.refresh_lock.lock().await;
        {
            let cached = self.inner.read().await;
            if on_unknown_kid
                && cached
                    .last_attempt
                    .is_some_and(|t| t.elapsed() < self.refetch_cooldown)
            {
                return Ok(cached.keys.clone());
            }
            if !on_unknown_kid
                && !cached.keys.is_empty()
                && cached
                    .fetched_at
                    .is_some_and(|t| t.elapsed() < self.refresh_interval)
            {
                return Ok(cached.keys.clone());
            }
        }

        let attempt_at = Instant::now();
        match self.fetch_fresh().await {
            Ok(fresh) => {
                let mut w = self.inner.write().await;
                w.keys = fresh.clone();
                w.fetched_at = Some(attempt_at);
                w.last_attempt = Some(attempt_at);
                Ok(fresh)
            }
            Err(err) => {
                self.inner.write().await.last_attempt = Some(attempt_at);
                Err(err)
            }
        }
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

    pub async fn verify(&self, token: &str, now: u64) -> Result<VerifiedClaims, JwtError> {
        let keys = self.load_keys().await?;
        let jwks = Jwks {
            keys: keys.values().cloned().collect(),
        };
        let expected_issuer = self.expected_issuer.as_deref();
        match verify_with_jwks_for_issuer(token, &jwks, now, expected_issuer) {
            Err(JwtError::UnknownKey) => {
                let fresh = self.refresh_keys(true).await?;
                let jwks = Jwks {
                    keys: fresh.values().cloned().collect(),
                };
                verify_with_jwks_for_issuer(token, &jwks, now, expected_issuer)
            }
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ring::signature::RSA_PKCS1_SHA256;

    const TEST_PKCS8_DER_B64: &str = "MIIEvQIBADANBgkqhkiG9w0BAQEFAASCBKcwggSjAgEAAoIBAQC4y2FWitQitQafRCAk4iImPYUJoZj4hK9qxd+fhjjpeu2l4niz7W4cg25dC+lcq6cmPFJjGfZqkfjfiFNgM6FTJkuR6LuaiLzN1U66IN0bQbpn70iczwFzPecMtAEBsF8iXAWeVYQPOveMpjlEM1ZBosYkrSTimpZsbE5pgfbmmw86LZe8LHCJ8gCY196N8dyH5axaS4fFcb4dfPEhthn9nnl+HjtAlI7JTOn2BdqWYkGRdLfciJXBIsH1YdPvoCjGjv1tauoLGFSGK2waK3TgYeakYAOLSKfvCHs/pfRaiQrHmvaWAt4eKEV5n/ANn7tqk+LO1VZswapVPv6/kSINAgMBAAECggEAUrbiMmEAtCpQNQDC3I+FlpVJ07ZL6M1HUWURg++J0OQvtGUq/uqDM2sW/roCsfK5ZhFxFR+9XxVIjxGPtEtX5gaJo91G/9Q9ompci06DeZxRig0edOXpccJfBZ4apz1hT9ldwHHpowGTZZbPojnSXZ200BzaGj30n8JY1LwSHkS8Xe/amUqf9PZKOrjBgky9oZedwcU/bR4JKQJXgGmZKAiPbzXPbxlgSJGfazpjPQahHoU7L9GFL/Xgv61y0f5CJ819NpC1+ODxGerJcgev3sXqr5IV6F48xGv5/bDPJHudtUKqo980zU5/tS9OZvwq3C/By8UnFaMZ2oB7w1LkBwKBgQD3JMeui319SXoGxEUUI2QfIehf5mPn51h6syCa/B+9GfbGKADP9JcjhIfuXVw5ENBTlTxODcuI3HTRZSZoKVrsUssAYbBz5FgK5oINqaaVQmF7WMMkRIZ3DvjFTnV5hrXAd30pv7NUtYTflNWEy/onRGgZoPaGPLQ+yfwhcbLnywKBgQC/aqCvufkzehTn+rXPUN9dBigrxXrMSe7q+fZU7Vz+7OHFEBIK1aVPAuZCOGSqrVOitJmL6pR2HS5tw4Xcl6MvP3JHMrHbQISjpKVJMOlkH3D2P/x0OlxWeUuat5AX7DKIxumrtH2nFaSAeW11gPAuo4cnDfKdq1ufRZ4Mv/HyhwKBgDJX9a0ikQ+Cdi8GsCOoCe8lkxZl8hf9UlK8RnoLvdNhhJlc8L1rz5XWm3H85pphSG6eSciEmt9oOQumlSpGslTNkLilLbKN4zllNzzdQCfLe9wKesXah6GdFSPsFZYJ0OBB9ucYO8mXqFd7E/uXKX/yOVpvJYi2uOjJcGjHpm/9AoGBAKi76rfdHWKWTFWN+LSu2qca5VBofW4WAkkaXV3R+3cxA3f+SZlJabZznNxk78BQl/hGcVAYUhSodqQFhjvFY/EjYa6HbqcSgZnralRRjHtZB+/aycT/KSSFOfNBuwCLkqRli9hze4xNFLy3zZiWN6M1Pc9ciTEZu+Nzr/YXQcWDAoGAHZCVoMBXnSamTw6ALqeMXk8apvYIAqfbN0RLy/sASMWK1BVWji74YU4ubJG2p+OYbUCWF54kov5+ENgN5ZX4Rg8vcmwSh1DXwB4m176eNMbdH8kVpnzh8yMDmiyDTc64pt7y8fM9aJE/VxWqcRn+rifIJU6cLeEvF7Flbv8c2Gg=";

    fn test_key_pair() -> Result<ring::signature::RsaKeyPair, JwtError> {
        let der = base64::engine::general_purpose::STANDARD
            .decode(TEST_PKCS8_DER_B64)
            .map_err(|e| JwtError::Other(format!("decode pkcs8 b64: {e}")))?;
        ring::signature::RsaKeyPair::from_pkcs8(&der)
            .map_err(|e| JwtError::Other(format!("parse pkcs8: {e}")))
    }

    fn generate_jwk() -> Result<(Jwk, ring::signature::RsaKeyPair), JwtError> {
        let key = test_key_pair()?;
        let comps = RsaPublicKeyComponents::<Vec<u8>>::from(key.public());
        let n = URL_SAFE_NO_PAD.encode(comps.n);
        let e = URL_SAFE_NO_PAD.encode(comps.e);
        Ok((
            Jwk {
                kty: "RSA".into(),
                kid: "test-key".into(),
                alg: Some("RS256".into()),
                n,
                e,
                crv: None,
                x: None,
                y: None,
            },
            key,
        ))
    }

    fn sign(
        key: &ring::signature::RsaKeyPair,
        header: &str,
        payload: &str,
    ) -> Result<String, JwtError> {
        let rng = ring::rand::SystemRandom::new();
        let signing_input = format!("{header}.{payload}");
        let mut sig = vec![0u8; key.public().modulus_len()];
        key.sign(&RSA_PKCS1_SHA256, &rng, signing_input.as_bytes(), &mut sig)
            .map_err(|e| JwtError::Other(format!("sign: {e}")))?;
        Ok(URL_SAFE_NO_PAD.encode(sig))
    }

    fn b64(payload: &serde_json::Value) -> String {
        URL_SAFE_NO_PAD.encode(serde_json::to_string(payload).unwrap())
    }

    #[tokio::test]
    async fn valid_token_verifies() {
        let (jwk, key) = generate_jwk().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        let now = 1_700_000_000u64;
        let header = serde_json::json!({"alg": "RS256", "kid": "test-key", "typ": "JWT"});
        let payload = serde_json::json!({
            "sub": "11111111-1111-1111-1111-111111111111",
            "email": "nv@lab.vn",
            "exp": now + 3600,
            "iat": now - 1,
            "aud": "authenticated",
            "iss": "https://issuer.example/auth/v1",
        });
        let sig = sign(&key, &b64(&header), &b64(&payload)).unwrap();
        let token = format!("{}.{}.{}", b64(&header), b64(&payload), sig);

        let claims = verify_with_jwks(&token, &jwks, now).unwrap();
        assert_eq!(claims.sub, "11111111-1111-1111-1111-111111111111");
        assert_eq!(claims.email.as_deref(), Some("nv@lab.vn"));
    }

    #[tokio::test]
    async fn tampered_payload_fails() {
        let (jwk, key) = generate_jwk().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        let header = serde_json::json!({"alg": "RS256", "kid": "test-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64});
        let token = format!(
            "{}.{}.{}",
            b64(&header),
            b64(&payload),
            sign(&key, &b64(&header), &b64(&payload)).unwrap()
        );

        let other = serde_json::json!({"sub": "victim", "exp": 1_999_999_999u64});
        let forged = format!(
            "{}.{}.{}",
            b64(&header),
            b64(&other),
            token.rsplit('.').next().unwrap()
        );
        assert!(matches!(
            verify_with_jwks(&forged, &jwks, 1_700_000_000),
            Err(JwtError::BadSignature) | Err(JwtError::MissingClaim("sub"))
        ));
    }

    #[tokio::test]
    async fn expired_token_fails() {
        let (jwk, key) = generate_jwk().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        let header = serde_json::json!({"alg": "RS256", "kid": "test-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 100u64});
        let token = format!(
            "{}.{}.{}",
            b64(&header),
            b64(&payload),
            sign(&key, &b64(&header), &b64(&payload)).unwrap()
        );
        assert_eq!(verify_with_jwks(&token, &jwks, 200), Err(JwtError::Expired));
    }

    #[tokio::test]
    async fn unknown_kid_fails() {
        let (jwk, key) = generate_jwk().unwrap();
        let jwks = Jwks {
            keys: vec![Jwk {
                kid: "other".into(),
                ..jwk
            }],
        };
        let header = serde_json::json!({"alg": "RS256", "kid": "test-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64});
        let token = format!(
            "{}.{}.{}",
            b64(&header),
            b64(&payload),
            sign(&key, &b64(&header), &b64(&payload)).unwrap()
        );
        assert_eq!(
            verify_with_jwks(&token, &jwks, 0),
            Err(JwtError::UnknownKey)
        );
    }

    #[tokio::test]
    async fn wrong_alg_rejected() {
        let (jwk, _key) = generate_jwk().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        let header = serde_json::json!({"alg": "none", "kid": "test-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64});
        let token = format!("{}.{}.{}", b64(&header), b64(&payload), "");
        assert_eq!(
            verify_with_jwks(&token, &jwks, 0),
            Err(JwtError::UnsupportedAlgorithm)
        );
    }

    #[tokio::test]
    async fn malformed_token_fails() {
        let (jwk, _key) = generate_jwk().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        assert_eq!(
            verify_with_jwks("not-a-token", &jwks, 0),
            Err(JwtError::Malformed)
        );
    }

    fn es256_key() -> Result<(Jwk, ring::signature::EcdsaKeyPair), JwtError> {
        use ring::signature::{ECDSA_P256_SHA256_FIXED_SIGNING, EcdsaKeyPair, KeyPair};
        let rng = ring::rand::SystemRandom::new();
        let pkcs8 = EcdsaKeyPair::generate_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, &rng)
            .map_err(|e| JwtError::Other(format!("gen p256: {e}")))?;
        let key = EcdsaKeyPair::from_pkcs8(&ECDSA_P256_SHA256_FIXED_SIGNING, pkcs8.as_ref(), &rng)
            .map_err(|e| JwtError::Other(format!("parse p256: {e}")))?;
        let pk = key.public_key().as_ref();
        assert_eq!(pk.len(), 65);
        let jwk = Jwk {
            kty: "EC".into(),
            kid: "es-key".into(),
            alg: Some("ES256".into()),
            n: String::new(),
            e: String::new(),
            crv: Some("P-256".into()),
            x: Some(URL_SAFE_NO_PAD.encode(&pk[1..33])),
            y: Some(URL_SAFE_NO_PAD.encode(&pk[33..65])),
        };
        Ok((jwk, key))
    }

    fn es256_token(
        key: &ring::signature::EcdsaKeyPair,
        payload: &serde_json::Value,
    ) -> Result<String, JwtError> {
        let header = serde_json::json!({"alg": "ES256", "kid": "es-key", "typ": "JWT"});
        let signing_input = format!("{}.{}", b64(&header), b64(payload));
        let rng = ring::rand::SystemRandom::new();
        let sig = key
            .sign(&rng, signing_input.as_bytes())
            .map_err(|e| JwtError::Other(format!("sign es256: {e}")))?;
        Ok(format!(
            "{signing_input}.{}",
            URL_SAFE_NO_PAD.encode(sig.as_ref())
        ))
    }

    #[test]
    fn es256_valid_token_verifies() {
        let (jwk, key) = es256_key().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        let token = es256_token(
            &key,
            &serde_json::json!({
                "sub": "22222222-2222-2222-2222-222222222222",
                "exp": 1_999_999_999u64,
                "iat": 1_699_999_999u64,
                "aud": "authenticated",
                "iss": "https://issuer.example/auth/v1",
            }),
        )
        .unwrap();
        let claims = verify_with_jwks(&token, &jwks, 1_700_000_000).unwrap();
        assert_eq!(claims.sub, "22222222-2222-2222-2222-222222222222");
    }

    #[test]
    fn es256_tampered_payload_fails() {
        let (jwk, key) = es256_key().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        let token = es256_token(
            &key,
            &serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64}),
        )
        .unwrap();
        let sig = token.rsplit('.').next().unwrap();
        let header = token.split('.').next().unwrap();
        let forged = format!(
            "{header}.{}.{sig}",
            b64(&serde_json::json!({"sub": "victim", "exp": 1_999_999_999u64}))
        );
        assert_eq!(
            verify_with_jwks(&forged, &jwks, 0),
            Err(JwtError::BadSignature)
        );
    }

    #[test]
    fn issuer_and_audience_are_required_and_bound() {
        let (jwk, key) = generate_jwk().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        let header = b64(&serde_json::json!({"alg": "RS256", "kid": "test-key"}));
        let base = serde_json::json!({
            "sub": "u1",
            "exp": 1_999_999_999u64,
            "iat": 1_699_999_999u64,
            "aud": "authenticated",
            "iss": "https://issuer.example/auth/v1",
        });
        for (name, payload, expected) in [
            (
                "missing aud",
                serde_json::json!({"sub":"u1","exp":1_999_999_999u64,"iat":1_699_999_999u64,"iss":"https://issuer.example/auth/v1"}),
                Err(JwtError::MissingClaim("aud")),
            ),
            (
                "wrong aud",
                serde_json::json!({"sub":"u1","exp":1_999_999_999u64,"iat":1_699_999_999u64,"aud":"other","iss":"https://issuer.example/auth/v1"}),
                Err(JwtError::MissingClaim("aud")),
            ),
            (
                "missing iss",
                serde_json::json!({"sub":"u1","exp":1_999_999_999u64,"iat":1_699_999_999u64,"aud":"authenticated"}),
                Err(JwtError::MissingClaim("iss")),
            ),
            (
                "blank iss",
                serde_json::json!({"sub":"u1","exp":1_999_999_999u64,"iat":1_699_999_999u64,"aud":"authenticated","iss":"   "}),
                Err(JwtError::MissingClaim("iss")),
            ),
            (
                "wrong iss",
                serde_json::json!({"sub":"u1","exp":1_999_999_999u64,"iat":1_699_999_999u64,"aud":"authenticated","iss":"https://other.example/auth/v1"}),
                Err(JwtError::MissingClaim("iss")),
            ),
            (
                "missing iat",
                serde_json::json!({"sub":"u1","exp":1_999_999_999u64,"aud":"authenticated","iss":"https://issuer.example/auth/v1"}),
                Err(JwtError::MissingClaim("iat")),
            ),
            (
                "negative iat",
                serde_json::json!({"sub":"u1","exp":1_999_999_999u64,"iat":-5,"aud":"authenticated","iss":"https://issuer.example/auth/v1"}),
                Err(JwtError::MissingClaim("iat")),
            ),
        ] {
            let payload_b64 = b64(&payload);
            let token = format!(
                "{header}.{payload_b64}.{}",
                sign(&key, &header, &payload_b64).unwrap()
            );
            assert_eq!(
                verify_with_jwks_for_issuer(
                    &token,
                    &jwks,
                    1_700_000_000,
                    Some("https://issuer.example/auth/v1")
                ),
                expected,
                "{name}"
            );
        }
        let payload_b64 = b64(&base);
        let token = format!(
            "{header}.{payload_b64}.{}",
            sign(&key, &header, &payload_b64).unwrap()
        );
        assert!(
            verify_with_jwks_for_issuer(
                &token,
                &jwks,
                1_700_000_000,
                Some("https://issuer.example/auth/v1")
            )
            .is_ok()
        );
    }

    #[test]
    fn es256_header_cannot_use_rsa_key() {
        let (rsa_jwk, _) = generate_jwk().unwrap();
        let (_, ec_key) = es256_key().unwrap();
        let jwks = Jwks {
            keys: vec![Jwk {
                kid: "es-key".into(),
                ..rsa_jwk
            }],
        };
        let token = es256_token(
            &ec_key,
            &serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64}),
        )
        .unwrap();
        assert_eq!(
            verify_with_jwks(&token, &jwks, 0),
            Err(JwtError::UnsupportedAlgorithm)
        );
    }

    #[test]
    fn hs256_is_rejected() {
        let (jwk, _) = es256_key().unwrap();
        let jwks = Jwks { keys: vec![jwk] };
        let header = serde_json::json!({"alg": "HS256", "kid": "es-key"});
        let payload = serde_json::json!({"sub": "u1", "exp": 1_999_999_999u64});
        let token = format!("{}.{}.{}", b64(&header), b64(&payload), "c2ln");
        assert_eq!(
            verify_with_jwks(&token, &jwks, 0),
            Err(JwtError::UnsupportedAlgorithm)
        );
    }
}
