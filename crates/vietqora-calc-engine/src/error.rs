//! Lỗi tính toán — API ánh xạ sang HTTP `422` kèm [`CalcError::code`].

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CalcError {
    /// `sd <= 0`.
    #[error("độ lệch chuẩn phải > 0")]
    InvalidSd,
    /// Đầu vào chứa `NaN`/`Inf`.
    #[error("đầu vào không phải số hữu hạn")]
    NonFiniteInput,
    /// Thiếu giá trị đích (TV).
    #[error("thiếu giá trị đích (TV)")]
    MissingTargetValue,
    /// `CV% <= 0` hoặc thiếu.
    #[error("CV% bằng 0 hoặc bị thiếu")]
    ZeroOrMissingCv,
    /// Thiếu `TEa%`.
    #[error("thiếu TEa%")]
    MissingTea,
    /// Tham số cấu hình không hợp lệ (tên tham số).
    #[error("tham số không hợp lệ: {0}")]
    InvalidParameter(&'static str),
}

impl CalcError {
    /// Mã lỗi ổn định theo đặc tả (`422 INVALID_SD`, …).
    pub const fn code(self) -> &'static str {
        match self {
            Self::InvalidSd => "INVALID_SD",
            Self::NonFiniteInput => "NON_FINITE_INPUT",
            Self::MissingTargetValue => "MISSING_TARGET_VALUE",
            Self::ZeroOrMissingCv => "ZERO_OR_MISSING_CV",
            Self::MissingTea => "MISSING_TEA",
            Self::InvalidParameter(_) => "INVALID_PARAMETER",
        }
    }
}
