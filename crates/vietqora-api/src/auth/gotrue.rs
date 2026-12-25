//! Client gọi Supabase Auth (GoTrue) cho luồng Supabase Auth Hybrid (`v3.0-RS`).
//!
//! - `sign_in_with_password`: Ủy nhiệm xác thực mật khẩu qua `/auth/v1/token?grant_type=password`.
//! - `admin_create_user` / `admin_delete_user`: Quản trị đồng bộ `auth.users` cho `register-lab`
//!   và `MOD-017` (`/system-admin/users`).

use std::time::Duration;

use serde::Deserialize;
use uuid::Uuid;
use vietqora_domain::ApiError;

#[derive(Clone)]
pub struct GoTrueSession {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_in: u64,
    pub token_type: String,
    pub user_id: Uuid,
}

impl std::fmt::Debug for GoTrueSession {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("GoTrueSession")
            .field("access_token", &"<redacted>")
            .field("refresh_token", &"<redacted>")
            .field("expires_in", &self.expires_in)
            .field("token_type", &self.token_type)
            .field("user_id", &self.user_id)
            .finish()
    }
}

#[derive(Debug, thiserror::Error)]
pub enum GoTrueError {
    #[error("thông tin đăng nhập không hợp lệ")]
    InvalidCredentials,
    #[error("email đã tồn tại trên hệ thống xác thực")]
    EmailAlreadyExists,
    #[error("chưa cấu hình khóa quản trị Supabase Auth")]
    MissingConfig(&'static str),
    #[error("lỗi kết nối Supabase Auth: {0}")]
    Upstream(String),
}

impl GoTrueError {
    pub fn to_api_error(&self) -> ApiError {
        match self {
            Self::InvalidCredentials => ApiError::invalid_credentials(),
            Self::EmailAlreadyExists => {
                ApiError::conflict("Email đã tồn tại trên hệ thống xác thực.")
            }
            Self::MissingConfig(key) => {
                tracing::error!(missing_env = key, "GoTrue client thiếu cấu hình bắt buộc");
                ApiError::internal()
            }
            Self::Upstream(msg) => {
                tracing::error!(error = %msg, "Lỗi giao tiếp Supabase GoTrue");
                ApiError::internal()
            }
        }
    }
}

#[derive(Clone)]
pub struct GoTrueClient {
    base_url: String,
    publishable_key: Option<String>,
    secret_key: Option<String>,
    http: reqwest::Client,
}

impl GoTrueClient {
    pub fn new(
        base_url: String,
        publishable_key: Option<String>,
        secret_key: Option<String>,
    ) -> Self {
        let base_url = base_url.trim_end_matches('/').to_owned();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(10))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        Self {
            base_url,
            publishable_key,
            secret_key,
            http,
        }
    }

    fn public_api_key(&self) -> Result<&str, GoTrueError> {
        self.publishable_key
            .as_deref()
            .or(self.secret_key.as_deref())
            .ok_or(GoTrueError::MissingConfig("SUPABASE_PUBLISHABLE_KEY"))
    }

    fn admin_api_key(&self) -> Result<&str, GoTrueError> {
        self.secret_key
            .as_deref()
            .ok_or(GoTrueError::MissingConfig("SUPABASE_SECRET_KEY"))
    }

    /// Xác thực email + mật khẩu qua GoTrue `/auth/v1/token?grant_type=password`.
    pub async fn sign_in_with_password(
        &self,
        email: &str,
        password: &str,
    ) -> Result<GoTrueSession, GoTrueError> {
        let api_key = self.public_api_key()?;
        let url = format!("{}/auth/v1/token?grant_type=password", self.base_url);

        let res = self
            .http
            .post(&url)
            .header("apikey", api_key)
            .json(&serde_json::json!({
                "email": email,
                "password": password,
            }))
            .send()
            .await
            .map_err(|e| GoTrueError::Upstream(e.to_string()))?;

        let status = res.status();
        if status.as_u16() == 400 || status.as_u16() == 401 {
            return Err(GoTrueError::InvalidCredentials);
        }
        if !status.is_success() {
            let body = res.text().await.unwrap_or_default();
            return Err(GoTrueError::Upstream(format!("HTTP {status}: {body}")));
        }

        #[derive(Deserialize)]
        struct TokenResp {
            access_token: String,
            refresh_token: String,
            expires_in: u64,
            #[serde(default = "default_bearer")]
            token_type: String,
            user: TokenUser,
        }
        #[derive(Deserialize)]
        struct TokenUser {
            id: Uuid,
        }
        fn default_bearer() -> String {
            "bearer".to_owned()
        }

        let parsed: TokenResp = res
            .json()
            .await
            .map_err(|e| GoTrueError::Upstream(e.to_string()))?;

        Ok(GoTrueSession {
            access_token: parsed.access_token,
            refresh_token: parsed.refresh_token,
            expires_in: parsed.expires_in,
            token_type: parsed.token_type,
            user_id: parsed.user.id,
        })
    }

    /// Tạo tài khoản trên `auth.users` qua Supabase Auth Admin API (đã xác nhận email).
    pub async fn admin_create_user(
        &self,
        email: &str,
        password: &str,
        full_name: &str,
        employee_code: Option<&str>,
    ) -> Result<Uuid, GoTrueError> {
        let secret_key = self.admin_api_key()?;
        let url = format!("{}/auth/v1/admin/users", self.base_url);

        let mut metadata = serde_json::Map::new();
        metadata.insert(
            "full_name".to_owned(),
            serde_json::Value::String(full_name.to_owned()),
        );
        if let Some(code) = employee_code {
            metadata.insert(
                "employee_code".to_owned(),
                serde_json::Value::String(code.to_owned()),
            );
        }

        let res = self
            .http
            .post(&url)
            .header("apikey", secret_key)
            .bearer_auth(secret_key)
            .json(&serde_json::json!({
                "email": email,
                "password": password,
                "email_confirm": true,
                "user_metadata": serde_json::Value::Object(metadata),
            }))
            .send()
            .await
            .map_err(|e| GoTrueError::Upstream(e.to_string()))?;

        let status = res.status();
        if status.as_u16() == 409 || status.as_u16() == 422 {
            let body = res.text().await.unwrap_or_default();
            let lower = body.to_ascii_lowercase();
            if lower.contains("already") || lower.contains("exists") || lower.contains("duplicate")
            {
                return Err(GoTrueError::EmailAlreadyExists);
            }
            return Err(GoTrueError::Upstream(format!("HTTP {status}: {body}")));
        }
        if !status.is_success() {
            let body = res.text().await.unwrap_or_default();
            return Err(GoTrueError::Upstream(format!("HTTP {status}: {body}")));
        }

        #[derive(Deserialize)]
        struct CreatedUser {
            id: Uuid,
        }
        let parsed: CreatedUser = res
            .json()
            .await
            .map_err(|e| GoTrueError::Upstream(e.to_string()))?;

        Ok(parsed.id)
    }

    /// Xóa tài khoản trên `auth.users` (dùng rollback khi chèn `public.users` thất bại).
    pub async fn admin_delete_user(&self, user_id: Uuid) -> Result<(), GoTrueError> {
        let secret_key = self.admin_api_key()?;
        let url = format!("{}/auth/v1/admin/users/{user_id}", self.base_url);

        let res = self
            .http
            .delete(&url)
            .header("apikey", secret_key)
            .bearer_auth(secret_key)
            .send()
            .await
            .map_err(|e| GoTrueError::Upstream(e.to_string()))?;

        if !res.status().is_success() && res.status().as_u16() != 404 {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();
            return Err(GoTrueError::Upstream(format!("HTTP {status}: {body}")));
        }
        Ok(())
    }

    /// Thu hồi phiên hiện tại trên Supabase GoTrue (`POST /auth/v1/logout`).
    pub async fn logout(&self, access_token: &str) -> Result<(), GoTrueError> {
        let api_key = self.public_api_key()?;
        let url = format!("{}/auth/v1/logout", self.base_url);

        let res = self
            .http
            .post(&url)
            .header("apikey", api_key)
            .bearer_auth(access_token)
            .send()
            .await
            .map_err(|e| GoTrueError::Upstream(e.to_string()))?;

        if !res.status().is_success() && res.status().as_u16() != 401 {
            let status = res.status();
            let body = res.text().await.unwrap_or_default();
            return Err(GoTrueError::Upstream(format!("HTTP {status}: {body}")));
        }
        Ok(())
    }
}
