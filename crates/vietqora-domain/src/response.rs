//! Vỏ phản hồi thành công thống nhất.

use serde::{Deserialize, Serialize};

/// Phản hồi thành công: `{ "success": true, "data": ..., "meta": ... }`.
/// Lỗi không dùng vỏ này mà trả [`crate::ApiError`] (Problem Details).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApiResponse<T> {
    pub success: bool,
    pub data: T,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub meta: Option<serde_json::Value>,
}

impl<T> ApiResponse<T> {
    pub fn ok(data: T) -> Self {
        Self {
            success: true,
            data,
            meta: None,
        }
    }

    pub fn with_meta(mut self, meta: serde_json::Value) -> Self {
        self.meta = Some(meta);
        self
    }
}

#[cfg(feature = "axum")]
impl<T: Serialize> axum::response::IntoResponse for ApiResponse<T> {
    fn into_response(self) -> axum::response::Response {
        axum::Json(self).into_response()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ok_wraps_data() {
        let v = serde_json::to_value(ApiResponse::ok(42)).unwrap();
        assert_eq!(v, serde_json::json!({ "success": true, "data": 42 }));
    }
}
