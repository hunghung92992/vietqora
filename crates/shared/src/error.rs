//! Lỗi API chuẩn hóa theo RFC 9457 (`application/problem+json`).

use serde::{Deserialize, Serialize};

/// Mã lỗi nghiệp vụ ổn định (client dựa vào mã này, không dựa vào câu chữ).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum ErrorCode {
    BadRequest,
    ValidationFailed,
    Unauthorized,
    Forbidden,
    LabNotActive,
    NotFound,
    Conflict,
    RecordLocked,
    PiiRejected,
    CalculationError,
    DatabaseUnavailable,
    Internal,
}

impl ErrorCode {
    /// HTTP status tương ứng.
    pub const fn http_status(self) -> u16 {
        match self {
            Self::BadRequest => 400,
            Self::Unauthorized => 401,
            Self::Forbidden | Self::LabNotActive => 403,
            Self::NotFound => 404,
            Self::Conflict | Self::RecordLocked => 409,
            Self::ValidationFailed | Self::PiiRejected | Self::CalculationError => 422,
            Self::DatabaseUnavailable => 503,
            Self::Internal => 500,
        }
    }

    /// Chuỗi mã (ví dụ `LAB_NOT_ACTIVE`).
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::BadRequest => "BAD_REQUEST",
            Self::ValidationFailed => "VALIDATION_FAILED",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::Forbidden => "FORBIDDEN",
            Self::LabNotActive => "LAB_NOT_ACTIVE",
            Self::NotFound => "NOT_FOUND",
            Self::Conflict => "CONFLICT",
            Self::RecordLocked => "RECORD_LOCKED",
            Self::PiiRejected => "PII_REJECTED",
            Self::CalculationError => "CALCULATION_ERROR",
            Self::DatabaseUnavailable => "DATABASE_UNAVAILABLE",
            Self::Internal => "INTERNAL",
        }
    }
}

/// Lỗi trả về cho client, tuần tự hóa thành Problem Details (RFC 9457).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, thiserror::Error)]
#[error("{code:?}: {detail}")]
pub struct ApiError {
    /// URI định danh loại lỗi.
    #[serde(rename = "type")]
    pub type_uri: String,
    /// Tiêu đề ngắn (mã lỗi).
    pub title: String,
    /// HTTP status.
    pub status: u16,
    /// Mô tả cho người dùng (tiếng Việt).
    pub detail: String,
    /// Mã lỗi máy đọc được.
    pub code: ErrorCode,
    /// Trace ID để đối chiếu log.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub trace_id: Option<String>,
    /// Chi tiết lỗi theo trường (validation).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub errors: Option<serde_json::Value>,
}

impl ApiError {
    pub fn new(code: ErrorCode, detail: impl Into<String>) -> Self {
        Self {
            type_uri: format!(
                "https://vietqora.vn/problems/{}",
                code.as_str().to_ascii_lowercase()
            ),
            title: code.as_str().to_owned(),
            status: code.http_status(),
            detail: detail.into(),
            code,
            trace_id: None,
            errors: None,
        }
    }

    pub fn with_trace_id(mut self, trace_id: impl Into<String>) -> Self {
        self.trace_id = Some(trace_id.into());
        self
    }

    pub fn with_errors(mut self, errors: serde_json::Value) -> Self {
        self.errors = Some(errors);
        self
    }

    pub fn bad_request(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::BadRequest, detail)
    }
    pub fn validation(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::ValidationFailed, detail)
    }
    pub fn unauthorized() -> Self {
        Self::new(
            ErrorCode::Unauthorized,
            "Chưa xác thực hoặc phiên đăng nhập đã hết hạn.",
        )
    }
    pub fn forbidden() -> Self {
        Self::new(
            ErrorCode::Forbidden,
            "Bạn không có quyền thực hiện thao tác này.",
        )
    }
    pub fn lab_not_active() -> Self {
        Self::new(
            ErrorCode::LabNotActive,
            "Phòng xét nghiệm chưa ở trạng thái hoạt động (LAB-04).",
        )
    }
    pub fn not_found(detail: impl Into<String>) -> Self {
        Self::new(ErrorCode::NotFound, detail)
    }
    pub fn database_unavailable() -> Self {
        Self::new(
            ErrorCode::DatabaseUnavailable,
            "Không kết nối được cơ sở dữ liệu.",
        )
    }
    pub fn internal() -> Self {
        Self::new(ErrorCode::Internal, "Lỗi hệ thống. Vui lòng thử lại sau.")
    }
}

#[cfg(feature = "axum")]
impl axum::response::IntoResponse for ApiError {
    fn into_response(self) -> axum::response::Response {
        use axum::http::{HeaderValue, StatusCode, header};
        let status = StatusCode::from_u16(self.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
        let mut res = (status, axum::Json(self)).into_response();
        res.headers_mut().insert(
            header::CONTENT_TYPE,
            HeaderValue::from_static("application/problem+json"),
        );
        res
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lab_not_active_maps_to_403() {
        let e = ApiError::lab_not_active();
        assert_eq!(e.status, 403);
        assert_eq!(e.title, "LAB_NOT_ACTIVE");
    }

    #[test]
    fn serializes_as_problem_details() {
        let v = serde_json::to_value(ApiError::validation("sai")).unwrap();
        assert_eq!(v["status"], 422);
        assert_eq!(v["code"], "VALIDATION_FAILED");
        assert_eq!(v["type"], "https://vietqora.vn/problems/validation_failed");
        assert!(v.get("trace_id").is_none());
    }
}
