//! TOTP 2FA chuẩn RFC 6238 + mã hóa AES-256-GCM cho `totp_secret_enc` & `mfa_challenge_token`.
//!
//! - Tuyệt đối không lưu TOTP secret ở dạng văn bản thuần (plain text) trong CSDL.
//! - Dùng `ring::aead::AES_256_GCM` với nonce 96-bit ngẫu nhiên cho mỗi lần mã hóa.
//! - Chấp nhận cửa sổ ±1 bước thời gian (30 giây) theo RFC 6238, so sánh thời gian hằng
//!   bằng `ring::constant_time::verify_slices_are_equal` và trả về bước thời gian khớp
//!   để chống replay theo RFC 6238 §5.2.

use base64::Engine as _;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use ring::aead::{AES_256_GCM, Aad, LessSafeKey, Nonce, UnboundKey};
use ring::hmac;
use ring::rand::{SecureRandom, SystemRandom};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use uuid::Uuid;
use vietqora_domain::ApiError;

const TOTP_SECRET_AAD: &[u8] = b"vietqora:totp_secret:v1";
const MFA_CHALLENGE_AAD: &[u8] = b"vietqora:mfa_challenge:v1";
const TOTP_PERIOD_SECS: u64 = 30;
const BASE32_ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";

/// Khóa ứng dụng dùng mã hóa AES-256-GCM cho `totp_secret_enc` và `mfa_challenge_token`.
#[derive(Clone)]
pub struct TotpCrypto {
    key_bytes: [u8; 32],
}

impl std::fmt::Debug for TotpCrypto {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("TotpCrypto")
            .field("key_bytes", &"<redacted>")
            .finish()
    }
}

/// Dữ liệu đóng gói bên trong `mfa_challenge_token` ngắn hạn (TTL 5 phút, single-use qua `jti`).
#[derive(Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct MfaChallengePayload {
    /// Định danh đơn lần (`jti`) để chống replay.
    pub jti: Uuid,
    pub user_id: Uuid,
    pub tenant_id: Uuid,
    /// SHA-256 của `totp_secret_enc` tại thời điểm phát hành challenge (khóa chặt phiên bản secret).
    pub secret_hash: String,
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
    pub exp: u64,
}

impl std::fmt::Debug for MfaChallengePayload {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("MfaChallengePayload")
            .field("jti", &self.jti)
            .field("user_id", &self.user_id)
            .field("tenant_id", &self.tenant_id)
            .field("secret_hash", &"<redacted>")
            .field("access_token", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("expires_in", &self.expires_in)
            .field("exp", &self.exp)
            .finish()
    }
}

impl TotpCrypto {
    /// Tạo khóa 32 byte từ biến môi trường `TOTP_ENC_KEY`.
    /// - Nếu là chuỗi 64 ký tự hex hợp lệ: giải mã trực tiếp 32 byte.
    /// - Nếu là chuỗi passphrase khác: băm SHA-256 lấy 32 byte.
    pub fn from_raw_key(raw: &str) -> Self {
        let trimmed = raw.trim();
        let mut key_bytes = [0u8; 32];
        if trimmed.len() == 64
            && let Ok(decoded) = hex::decode(trimmed)
            && decoded.len() == 32
        {
            key_bytes.copy_from_slice(&decoded);
            return Self { key_bytes };
        }
        let digest = Sha256::digest(trimmed.as_bytes());
        key_bytes.copy_from_slice(&digest);
        Self { key_bytes }
    }

    /// Khóa mặc định CHỈ dùng cho môi trường development/test cục bộ khi chưa đặt `TOTP_ENC_KEY`.
    /// Ở môi trường production/staging, `Config::from_lookup` sẽ từ chối khởi động nếu thiếu `TOTP_ENC_KEY`.
    pub fn dev_fallback() -> Self {
        tracing::warn!(
            "TOTP_ENC_KEY chưa được cấu hình — đang dùng khóa dự phòng chỉ dành cho development/test"
        );
        Self::from_raw_key("vietqora-local-dev-totp-key-v3-do-not-use-in-production")
    }

    fn less_safe_key(&self) -> Result<LessSafeKey, ApiError> {
        let unbound =
            UnboundKey::new(&AES_256_GCM, &self.key_bytes).map_err(|_| ApiError::internal())?;
        Ok(LessSafeKey::new(unbound))
    }

    fn seal(&self, aad: &[u8], prefix: &str, plaintext: &[u8]) -> Result<String, ApiError> {
        let rng = SystemRandom::new();
        let mut nonce_bytes = [0u8; 12];
        rng.fill(&mut nonce_bytes)
            .map_err(|_| ApiError::internal())?;
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);
        let key = self.less_safe_key()?;

        let mut in_out = plaintext.to_vec();
        key.seal_in_place_append_tag(nonce, Aad::from(aad), &mut in_out)
            .map_err(|_| ApiError::internal())?;

        Ok(format!(
            "{prefix}:{}:{}",
            URL_SAFE_NO_PAD.encode(nonce_bytes),
            URL_SAFE_NO_PAD.encode(in_out)
        ))
    }

    fn open(&self, aad: &[u8], prefix: &str, encoded: &str) -> Result<Vec<u8>, ApiError> {
        let parts: Vec<&str> = encoded.split(':').collect();
        if parts.len() != 3 || parts[0] != prefix {
            return Err(ApiError::unauthorized());
        }
        let nonce_raw = URL_SAFE_NO_PAD
            .decode(parts[1])
            .map_err(|_| ApiError::unauthorized())?;
        if nonce_raw.len() != 12 {
            return Err(ApiError::unauthorized());
        }
        let mut nonce_bytes = [0u8; 12];
        nonce_bytes.copy_from_slice(&nonce_raw);
        let nonce = Nonce::assume_unique_for_key(nonce_bytes);

        let mut ciphertext = URL_SAFE_NO_PAD
            .decode(parts[2])
            .map_err(|_| ApiError::unauthorized())?;
        let key = self.less_safe_key()?;

        let plain = key
            .open_in_place(nonce, Aad::from(aad), &mut ciphertext)
            .map_err(|_| ApiError::unauthorized())?;
        Ok(plain.to_vec())
    }

    /// Mã hóa secret có miền AAD riêng thành token `sc1:<nonce>:<ct>`.
    pub fn encrypt_scoped_secret(&self, aad: &[u8], plaintext: &str) -> Result<String, ApiError> {
        self.seal(aad, "sc1", plaintext.as_bytes())
    }

    /// Giải mã secret có miền AAD riêng; AAD không khớp sẽ bị từ chối.
    pub fn decrypt_scoped_secret(&self, aad: &[u8], token: &str) -> Result<String, ApiError> {
        let plaintext = self.open(aad, "sc1", token)?;
        String::from_utf8(plaintext).map_err(|_| ApiError::unauthorized())
    }

    /// Mã hóa TOTP secret (20 byte) thành chuỗi `v1:<nonce>:<ct>` để lưu vào `users.totp_secret_enc`.
    pub fn encrypt_secret(&self, raw_secret: &[u8]) -> Result<String, ApiError> {
        self.seal(TOTP_SECRET_AAD, "v1", raw_secret)
    }

    /// Giải mã `users.totp_secret_enc` về mảng byte gốc của TOTP secret.
    pub fn decrypt_secret(&self, encoded: &str) -> Result<Vec<u8>, ApiError> {
        self.open(TOTP_SECRET_AAD, "v1", encoded)
    }

    /// Đóng gói phiên GoTrue vào `mfa_challenge_token` ngắn hạn (mã hóa & xác thực toàn vẹn).
    pub fn seal_mfa_challenge(&self, payload: &MfaChallengePayload) -> Result<String, ApiError> {
        let json = serde_json::to_vec(payload).map_err(|_| ApiError::internal())?;
        self.seal(MFA_CHALLENGE_AAD, "mfa1", &json)
    }

    /// Giải mã và kiểm tra hạn dùng của `mfa_challenge_token`.
    pub fn open_mfa_challenge(
        &self,
        token: &str,
        now_unix: u64,
    ) -> Result<MfaChallengePayload, ApiError> {
        let plain = self.open(MFA_CHALLENGE_AAD, "mfa1", token)?;
        let payload: MfaChallengePayload =
            serde_json::from_slice(&plain).map_err(|_| ApiError::unauthorized())?;
        if payload.exp <= now_unix {
            return Err(ApiError::unauthorized());
        }
        Ok(payload)
    }
}

/// Băm SHA-256 của `totp_secret_enc` để ràng buộc phiên bản secret vào `mfa_challenge_token`.
pub fn hash_totp_secret_enc(secret_enc: &str) -> String {
    hex::encode(Sha256::digest(secret_enc.as_bytes()))
}

/// Sinh khóa bí mật TOTP ngẫu nhiên 160-bit (20 byte) chuẩn RFC 4226/6238.
pub fn generate_secret() -> Result<Vec<u8>, ApiError> {
    let rng = SystemRandom::new();
    let mut buf = vec![0u8; 20];
    rng.fill(&mut buf).map_err(|_| ApiError::internal())?;
    Ok(buf)
}

/// Mã hóa RFC 4648 Base32 (không padding) cho ứng dụng Authenticator.
pub fn base32_encode(input: &[u8]) -> String {
    let mut out = String::with_capacity((input.len() * 8).div_ceil(5));
    let mut buffer: u32 = 0;
    let mut bits_left: u8 = 0;

    for &byte in input {
        buffer = (buffer << 8) | u32::from(byte);
        bits_left += 8;
        while bits_left >= 5 {
            bits_left -= 5;
            let idx = ((buffer >> bits_left) & 0x1F) as usize;
            out.push(BASE32_ALPHABET[idx] as char);
        }
    }
    if bits_left > 0 {
        let idx = ((buffer << (5 - bits_left)) & 0x1F) as usize;
        out.push(BASE32_ALPHABET[idx] as char);
    }
    out
}

/// Giải mã RFC 4648 Base32 (chấp nhận có hoặc không padding `=`).
pub fn base32_decode(input: &str) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(input.len() * 5 / 8);
    let mut buffer: u32 = 0;
    let mut bits_left: u8 = 0;

    for ch in input.trim().bytes() {
        if ch == b'=' || ch == b' ' || ch == b'-' {
            continue;
        }
        let val: u32 = match ch.to_ascii_uppercase() {
            b'A'..=b'Z' => u32::from(ch.to_ascii_uppercase() - b'A'),
            b'2'..=b'7' => u32::from(ch - b'2') + 26,
            _ => return None,
        };
        buffer = (buffer << 5) | val;
        bits_left += 5;
        if bits_left >= 8 {
            bits_left -= 8;
            out.push(((buffer >> bits_left) & 0xFF) as u8);
        }
    }
    Some(out)
}

/// Tính mã TOTP 6 chữ số tại thời điểm `unix_secs` (HMAC-SHA1, bước 30s, RFC 6238).
pub fn totp_code_at(secret: &[u8], unix_secs: u64) -> String {
    let counter = unix_secs / TOTP_PERIOD_SECS;
    hotp_sha1(secret, counter)
}

fn hotp_sha1(secret: &[u8], counter: u64) -> String {
    let key = hmac::Key::new(hmac::HMAC_SHA1_FOR_LEGACY_USE_ONLY, secret);
    let tag = hmac::sign(&key, &counter.to_be_bytes());
    let hash = tag.as_ref();
    let offset = usize::from(hash[hash.len() - 1] & 0x0F);
    let binary = (u32::from(hash[offset] & 0x7F) << 24)
        | (u32::from(hash[offset + 1]) << 16)
        | (u32::from(hash[offset + 2]) << 8)
        | u32::from(hash[offset + 3]);
    let otp = binary % 1_000_000;
    format!("{otp:06}")
}

/// Kiểm tra mã TOTP 6 số với độ lệch ±1 bước (±30 giây) bằng so sánh thời gian hằng.
/// Trả về `Some(matched_step)` nếu hợp lệ để chống replay theo RFC 6238 §5.2.
pub fn verify_totp_code(secret: &[u8], code: &str, unix_secs: u64) -> Option<u64> {
    let trimmed = code.trim();
    if trimmed.len() != 6 || !trimmed.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    let counter = unix_secs / TOTP_PERIOD_SECS;
    let candidates = [
        counter.saturating_sub(1),
        counter,
        counter.saturating_add(1),
    ];
    let mut matched_step: Option<u64> = None;
    for c in candidates {
        let expected = hotp_sha1(secret, c);
        if constant_time_eq(expected.as_bytes(), trimmed.as_bytes()) {
            matched_step = Some(c);
        }
    }
    matched_step
}

fn constant_time_eq(a: &[u8], b: &[u8]) -> bool {
    if a.len() != b.len() {
        return false;
    }
    let mut diff = 0u8;
    for (&x, &y) in a.iter().zip(b.iter()) {
        diff |= x ^ y;
    }
    diff == 0
}

/// Tạo URI `otpauth://totp/...` (percent-encode đầy đủ RFC 3986 cho `email`).
pub fn build_otpauth_uri(email: &str, secret_base32: &str) -> String {
    let label = percent_encode_uri_component(email);
    format!(
        "otpauth://totp/VIETQORA:{label}?secret={secret_base32}&issuer=VIETQORA&algorithm=SHA1&digits=6&period={TOTP_PERIOD_SECS}"
    )
}

fn percent_encode_uri_component(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 8);
    for &b in input.as_bytes() {
        let unreserved = b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~');
        if unreserved {
            out.push(b as char);
        } else {
            out.push('%');
            out.push_str(&format!("{b:02X}"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rfc6238_sha1_test_vectors() {
        let secret = b"12345678901234567890";
        assert_eq!(totp_code_at(secret, 59), "287082");
        assert_eq!(totp_code_at(secret, 1_111_111_109), "081804");
        assert_eq!(totp_code_at(secret, 1_111_111_111), "050471");
        assert_eq!(totp_code_at(secret, 1_234_567_890), "005924");
    }

    #[test]
    fn totp_accepts_plus_minus_one_step_and_rejects_two_steps() {
        let secret = generate_secret().unwrap();
        let t = 1_700_000_100u64;
        let code_prev = totp_code_at(&secret, t - 30);
        let code_now = totp_code_at(&secret, t);
        let code_next = totp_code_at(&secret, t + 30);
        let code_old = totp_code_at(&secret, t - 60);

        assert_eq!(verify_totp_code(&secret, &code_prev, t), Some(t / 30 - 1));
        assert_eq!(verify_totp_code(&secret, &code_now, t), Some(t / 30));
        assert_eq!(verify_totp_code(&secret, &code_next, t), Some(t / 30 + 1));
        assert!(verify_totp_code(&secret, &code_old, t).is_none());
        assert!(verify_totp_code(&secret, "12345", t).is_none());
        assert!(verify_totp_code(&secret, "abcdef", t).is_none());
    }

    #[test]
    fn base32_roundtrip() {
        let secret = generate_secret().unwrap();
        let encoded = base32_encode(&secret);
        assert_eq!(encoded.len(), 32);
        let decoded = base32_decode(&encoded).unwrap();
        assert_eq!(decoded, secret);
    }

    #[test]
    fn aes_gcm_secret_and_mfa_challenge_roundtrip_and_redacted_debug() {
        let crypto = TotpCrypto::from_raw_key(&"ab".repeat(32));
        let secret = generate_secret().unwrap();
        let enc = crypto.encrypt_secret(&secret).unwrap();
        assert!(enc.starts_with("v1:"));
        assert!(!enc.contains(&base32_encode(&secret)));

        let dec = crypto.decrypt_secret(&enc).unwrap();
        assert_eq!(dec, secret);

        // Giả mạo ciphertext phải bị từ chối
        let mut tampered = enc.clone();
        tampered.push('A');
        assert!(crypto.decrypt_secret(&tampered).is_err());

        // MFA challenge token + kiểm chứng Debug không lộ token
        let payload = MfaChallengePayload {
            jti: Uuid::new_v4(),
            user_id: Uuid::new_v4(),
            tenant_id: Uuid::new_v4(),
            secret_hash: hash_totp_secret_enc(&enc),
            access_token: "acc_secret_tok".to_owned(),
            refresh_token: "ref_secret_tok".to_owned(),
            expires_in: 3600,
            exp: 2_000_000_000,
        };
        let dbg = format!("{payload:?}");
        assert!(!dbg.contains("acc_secret_tok"));
        assert!(!dbg.contains("ref_secret_tok"));

        let token = crypto.seal_mfa_challenge(&payload).unwrap();
        let opened = crypto.open_mfa_challenge(&token, 1_999_999_000).unwrap();
        assert_eq!(opened, payload);

        // Quá hạn phải bị từ chối
        assert!(crypto.open_mfa_challenge(&token, 2_000_000_001).is_err());
    }

    #[test]
    fn otpauth_uri_percent_encodes_plus_and_at() {
        let uri = build_otpauth_uri("qa+lab1@vietqora.vn", "ABCDEF");
        assert!(uri.contains("qa%2Blab1%40vietqora.vn"));
    }
}
