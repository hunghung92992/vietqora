//! Kho khóa tuần tự theo `user_id` trong tiến trình (`v3.0-RS`):
//! - Dùng để triệt tiêu TOCTOU burst giữa các request đăng nhập/mở khóa/khóa màn hình song song.
//! - Trạng thái MFA/TOTP/revocation đã chuyển sang PostgreSQL bền vững (`M24`).

use std::collections::HashMap;
use std::sync::Arc;

use tokio::sync::Mutex;
use uuid::Uuid;

#[derive(Default)]
struct InnerState {
    user_locks: HashMap<Uuid, Arc<Mutex<()>>>,
}

/// Khóa chia sẻ theo `user_id` trong `AppState` (an toàn đa luồng).
#[derive(Clone, Default)]
pub struct AuthSecurityStore {
    inner: Arc<Mutex<InnerState>>,
}

impl AuthSecurityStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Lấy khóa tuần tự theo `user_id` nhằm tránh race condition giữa nhiều request auth song song.
    pub async fn user_lock(&self, user_id: Uuid) -> Arc<Mutex<()>> {
        let mut guard = self.inner.lock().await;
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
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn user_lock_returns_same_mutex_per_user() {
        let store = AuthSecurityStore::new();
        let u1 = Uuid::new_v4();
        let u2 = Uuid::new_v4();
        let l1a = store.user_lock(u1).await;
        let l1b = store.user_lock(u1).await;
        let l2 = store.user_lock(u2).await;
        assert!(Arc::ptr_eq(&l1a, &l1b));
        assert!(!Arc::ptr_eq(&l1a, &l2));
    }
}
