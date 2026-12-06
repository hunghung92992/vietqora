//! Kho trạng thái bảo mật trong tiến trình cho luồng xác thực (`v3.0-RS`):
//! - Khóa tuần tự theo `user_id` (`per_user_lock`) để triệt tiêu TOCTOU burst khi đăng nhập/mở khóa song song.
//! - Sổ theo dõi `mfa_challenge_token` đơn lần (`jti` single-use + giới hạn 5 lần nhập sai + thu hồi khi đổi secret).
//! - Chống replay mã TOTP 6 số trong cùng bước thời gian 30s (`last_used_totp_step` theo RFC 6238 §5.2).

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::Mutex;
use uuid::Uuid;

const MFA_MAX_ATTEMPTS: u32 = 5;

#[derive(Debug, Clone)]
struct ChallengeState {
    user_id: Uuid,
    exp: u64,
    attempts: u32,
    consumed: bool,
}

#[derive(Default)]
struct InnerState {
    challenges: HashMap<Uuid, ChallengeState>,
    last_totp_step: HashMap<Uuid, u64>,
    user_locks: HashMap<Uuid, Arc<Mutex<()>>>,
}

/// Trạng thái bảo mật chia sẻ trong `AppState` (an toàn đa luồng).
#[derive(Clone, Default)]
pub struct AuthSecurityStore {
    inner: Arc<Mutex<InnerState>>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChallengeCheckError {
    NotFoundOrExpired,
    AlreadyConsumed,
    AttemptsExceeded,
    UserMismatch,
}

impl AuthSecurityStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lấy khóa tuần tự theo `user_id` nhằm tránh race condition giữa nhiều request đăng nhập/unlock song song.
    pub async fn user_lock(&self, user_id: Uuid) -> Arc<Mutex<()>> {
        let mut guard = self.inner.lock().await;
        // Dọn dẹp nhẹ các lock không còn ai giữ nếu bản đồ lớn
        if guard.user_locks.len() > 4096 {
            guard
                .user_locks
                .retain(|_, lock| Arc::strong_count(lock) > 1);
        }
        guard
            .user_locks
            .entry(user_id)
            .or_insert_with(|| Arc::new(Mutex::new(())))
            .clone()
    }

    /// Đăng ký một `mfa_challenge_token` mới (single-use `jti`).
    pub async fn register_mfa_challenge(&self, jti: Uuid, user_id: Uuid, exp: u64, now_unix: u64) {
        let mut guard = self.inner.lock().await;
        guard.challenges.retain(|_, v| v.exp > now_unix);
        guard.challenges.insert(
            jti,
            ChallengeState {
                user_id,
                exp,
                attempts: 0,
                consumed: false,
            },
        );
    }

    /// Kiểm tra `jti` còn hợp lệ, đúng `user_id`, chưa tiêu thụ và chưa vượt quá số lần thử.
    pub async fn verify_challenge_active(
        &self,
        jti: Uuid,
        user_id: Uuid,
        now_unix: u64,
    ) -> Result<(), ChallengeCheckError> {
        let mut guard = self.inner.lock().await;
        guard.challenges.retain(|_, v| v.exp > now_unix);
        let Some(entry) = guard.challenges.get(&jti) else {
            return Err(ChallengeCheckError::NotFoundOrExpired);
        };
        if entry.user_id != user_id {
            return Err(ChallengeCheckError::UserMismatch);
        }
        if entry.consumed {
            return Err(ChallengeCheckError::AlreadyConsumed);
        }
        if entry.attempts >= MFA_MAX_ATTEMPTS {
            return Err(ChallengeCheckError::AttemptsExceeded);
        }
        Ok(())
    }

    /// Tăng bộ đếm sai mã 2FA cho `jti`; nếu đạt 5 lần thì vô hiệu hóa `jti` ngay lập tức.
    pub async fn record_challenge_failure(&self, jti: Uuid) -> u32 {
        let mut guard = self.inner.lock().await;
        if let Some(entry) = guard.challenges.get_mut(&jti) {
            entry.attempts = entry.attempts.saturating_add(1);
            if entry.attempts >= MFA_MAX_ATTEMPTS {
                entry.consumed = true;
            }
            return entry.attempts;
        }
        MFA_MAX_ATTEMPTS
    }

    /// Tiêu thụ nguyên tử `mfa_challenge_token` (single-use) đồng thời kiểm tra chống replay bước TOTP.
    /// Trả về `Err` nếu `jti` đã bị dùng hoặc bước thời gian `totp_step` đã từng được dùng cho `user_id`.
    pub async fn consume_challenge_and_totp_step(
        &self,
        jti: Uuid,
        user_id: Uuid,
        totp_step: u64,
        now_unix: u64,
    ) -> Result<(), ChallengeCheckError> {
        let mut guard = self.inner.lock().await;
        guard.challenges.retain(|_, v| v.exp > now_unix);
        let Some(entry) = guard.challenges.get(&jti) else {
            return Err(ChallengeCheckError::NotFoundOrExpired);
        };
        if entry.user_id != user_id {
            return Err(ChallengeCheckError::UserMismatch);
        }
        if entry.consumed {
            return Err(ChallengeCheckError::AlreadyConsumed);
        }
        if entry.attempts >= MFA_MAX_ATTEMPTS {
            return Err(ChallengeCheckError::AttemptsExceeded);
        }
        if let Some(&last_step) = guard.last_totp_step.get(&user_id)
            && totp_step <= last_step
        {
            return Err(ChallengeCheckError::AlreadyConsumed);
        }
        if let Some(entry_mut) = guard.challenges.get_mut(&jti) {
            entry_mut.consumed = true;
        }
        guard.last_totp_step.insert(user_id, totp_step);
        Ok(())
    }

    /// Kiểm tra và ghi nhận bước TOTP đã dùng (cho luồng kích hoạt 2FA).
    pub async fn claim_totp_step(&self, user_id: Uuid, totp_step: u64) -> bool {
        let mut guard = self.inner.lock().await;
        if let Some(&last_step) = guard.last_totp_step.get(&user_id)
            && totp_step <= last_step
        {
            return false;
        }
        guard.last_totp_step.insert(user_id, totp_step);
        true
    }

    /// Thu hồi toàn bộ `mfa_challenge_token` đang chờ của `user_id` (khi đổi/kích hoạt 2FA).
    pub async fn revoke_user_challenges(&self, user_id: Uuid) {
        let mut guard = self.inner.lock().await;
        guard.challenges.retain(|_, v| v.user_id != user_id);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn mfa_challenge_is_single_use_and_prevents_totp_step_replay() {
        let store = AuthSecurityStore::new();
        let uid = Uuid::new_v4();
        let jti1 = Uuid::new_v4();
        let jti2 = Uuid::new_v4();
        let now = 1_700_000_000;

        store.register_mfa_challenge(jti1, uid, now + 300, now).await;
        assert!(store.verify_challenge_active(jti1, uid, now).await.is_ok());

        // Tiêu thụ lần 1 -> thành công
        assert!(
            store
                .consume_challenge_and_totp_step(jti1, uid, 50_000, now)
                .await
                .is_ok()
        );
        // Replay cùng jti1 -> bị chặn
        assert_eq!(
            store
                .consume_challenge_and_totp_step(jti1, uid, 50_001, now)
                .await,
            Err(ChallengeCheckError::AlreadyConsumed)
        );

        // Đăng ký challenge mới jti2 nhưng replay cùng bước TOTP 50_000 -> bị chặn (RFC 6238 §5.2)
        store.register_mfa_challenge(jti2, uid, now + 300, now).await;
        assert_eq!(
            store
                .consume_challenge_and_totp_step(jti2, uid, 50_000, now)
                .await,
            Err(ChallengeCheckError::AlreadyConsumed)
        );
        // Bước kế tiếp 50_001 -> thành công
        assert!(
            store
                .consume_challenge_and_totp_step(jti2, uid, 50_001, now)
                .await
                .is_ok()
        );
    }

    #[tokio::test]
    async fn mfa_challenge_burns_after_5_failed_attempts() {
        let store = AuthSecurityStore::new();
        let uid = Uuid::new_v4();
        let jti = Uuid::new_v4();
        let now = 1_700_000_000;

        store.register_mfa_challenge(jti, uid, now + 300, now).await;
        for i in 1..=5 {
            assert_eq!(store.record_challenge_failure(jti).await, i);
        }
        assert!(store.verify_challenge_active(jti, uid, now).await.is_err());
    }
}
