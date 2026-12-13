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
    /// Peer SD không dương.
    #[error("peer SD phải > 0")]
    ZeroPeerSd,
    /// Thiếu mẫu hoặc giá trị mẫu.
    #[error("thiếu mẫu hoặc giá trị mẫu")]
    MissingSampleValue,
    /// Thiếu peer group tương ứng.
    #[error("thiếu peer group")]
    MissingPeerGroup,
    /// Thiếu hoặc không hợp lệ độ không đảm bảo.
    #[error("thiếu độ không đảm bảo")]
    MissingUncertainty,
    /// Độ không đảm bảo âm.
    #[error("độ không đảm bảo phải >= 0")]
    InvalidUncertainty,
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
            Self::ZeroPeerSd => "ZERO_PEER_SD",
            Self::MissingSampleValue => "MISSING_SAMPLE_VALUE",
            Self::MissingPeerGroup => "MISSING_PEER_GROUP",
            Self::MissingUncertainty => "MISSING_UNCERTAINTY",
            Self::InvalidUncertainty => "INVALID_UNCERTAINTY",
            Self::MissingTea => "MISSING_TEA",
            Self::InvalidParameter(_) => "INVALID_PARAMETER",
        }
    }
}
