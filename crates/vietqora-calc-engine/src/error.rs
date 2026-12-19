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
    /// Không đủ bậc tự do ANOVA (`k < 2` hoặc `N - k < 1`).
    #[error("không đủ bậc tự do ANOVA (cần k >= 2 và N - k >= 1)")]
    InsufficientAnovaDf,
    /// Công bố độ chụm nhà sản xuất không dương (`<= 0`).
    #[error("giá trị công bố nhà sản xuất phải > 0")]
    InvalidClaim,
    /// Không đủ mẫu cho kiểm định Grubbs (`N < 3`).
    #[error("cần tối thiểu 3 giá trị cho kiểm định ngoại lai Grubbs")]
    InsufficientGrubbsSamples,
    /// `u_Rw <= 0` trong ước tính MU `ISO/TS 20914`.
    #[error("u_Rw phải > 0")]
    InvalidUrw,
    /// Trộn lẫn đơn vị tuyệt đối và `%` trong ngân sách MU.
    #[error("đơn vị các thành phần độ không đảm bảo không đồng nhất")]
    UnitMismatch,
    /// Số mức nồng độ tuyến tính `< 5` hoặc số lần lặp `< 2`.
    #[error("đánh giá tuyến tính EP06 yêu cầu tối thiểu 5 mức và mỗi mức >= 2 lần lặp")]
    InsufficientLevelsEp06,
    /// Cỡ mẫu xác nhận chuyển giao EP28 khác 20.
    #[error("xác nhận chuyển giao khoảng tham chiếu EP28 yêu cầu đúng 20 mẫu")]
    InvalidVerificationSampleSize,
    /// Khoảng tham chiếu công bố không hợp lệ (`L >= U` hoặc thiếu cả hai giới hạn).
    #[error("khoảng tham chiếu công bố không hợp lệ")]
    InvalidInterval,
    /// Cỡ mẫu thiết lập khoảng tham chiếu phi tham số `< 120`.
    #[error("thiết lập khoảng tham chiếu phi tham số EP28 yêu cầu n >= 120")]
    InsufficientNonParametricN,
    /// Độ lệch chuẩn gộp mẫu nồng độ thấp bằng 0 (`EP17-A2`).
    #[error("độ lệch chuẩn gộp mẫu thấp (SD_L) phải > 0")]
    ZeroLowSampleVariance,
    /// Mẫu số lớp dương (`a + c`) hoặc lớp âm (`b + d`) bằng 0 (`EP12-Ed3`).
    #[error("mẫu số lớp dương hoặc lớp âm bằng 0")]
    ZeroClassDenominator,
    /// Hai chuỗi cặp mẫu so sánh không cùng độ dài (`EP09c`/`EP26-Ed2`).
    #[error("độ dài hai chuỗi giá trị so sánh không khớp")]
    PairLengthMismatch,
    /// Không đủ cặp mẫu để so sánh (`N < 3` hoặc `N < 5`).
    #[error("không đủ cặp mẫu để thực hiện phân tích")]
    InsufficientPairs,
    /// Dữ liệu suy biến không thể ước lượng hồi quy (`EP09c`).
    #[error("dữ liệu đầu vào suy biến, không thể ước lượng đường hồi quy")]
    DegenerateRegressionInput,
    /// Giá trị lô hiện hành bằng 0 khi đánh giá `%` (`EP26-Ed2`).
    #[error("giá trị lô hiện hành bằng 0, không thể tính sai khác phần trăm")]
    ZeroCurrentLotValue,
    /// Giới hạn bác bỏ không thỏa `0 < RL <= CD` (`EP26-Ed2`).
    #[error("giới hạn bác bỏ RL phải thỏa 0 < RL <= CD")]
    InvalidRejectionLimit,
    /// Không tìm thấy mã phương pháp trong `ProtocolRegistry`.
    #[error("không tìm thấy phương pháp trong ProtocolRegistry")]
    UnknownProtocol,
    /// Đăng ký trùng mã phương pháp trong `ProtocolRegistry`.
    #[error("mã phương pháp đã tồn tại trong ProtocolRegistry")]
    DuplicateProtocol,
    /// Payload JSON đầu vào không đúng lược đồ của phương pháp.
    #[error("payload đầu vào không hợp lệ theo lược đồ phương pháp")]
    InvalidPayload,
    #[error("manifest ISO 2429 không hợp lệ")]
    InvalidManifest,
    #[error("mã tiêu chí ISO 2429 không tồn tại")]
    UnknownCriterion,
    #[error("mã tiêu chí ISO 2429 bị lặp")]
    DuplicateCriterion,
    #[error("mã tiểu mục không hợp lệ hoặc bị lặp")]
    InvalidSubItem,
    #[error("MP không hợp lệ: cần ít nhất 50% tiểu mục đạt")]
    InvalidPartialScore,
    #[error("KAD không được phép cho tiêu chí này")]
    KadNotAllowed,
    #[error("ô văn bản chứa công thức Excel nguy hiểm")]
    ExcelFormulaInjection,
    #[error("không thể tạo canonical JSON")]
    CanonicalJsonFailed,
    #[error("bằng chứng ISO 2429 còn thiếu hoặc không hợp lệ")]
    InvalidEvidence,
    #[error("snapshot ISO 2429 không hợp lệ")]
    InvalidSnapshot,
    #[error("ô Excel ISO 2429 không hợp lệ")]
    InvalidExcelImport,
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
            Self::InsufficientAnovaDf => "INSUFFICIENT_ANOVA_DF",
            Self::InvalidClaim => "INVALID_CLAIM",
            Self::InsufficientGrubbsSamples => "INSUFFICIENT_N_GRUBBS",
            Self::InvalidUrw => "INVALID_URW",
            Self::UnitMismatch => "UNIT_MISMATCH",
            Self::InsufficientLevelsEp06 => "INSUFFICIENT_LEVELS_EP06",
            Self::InvalidVerificationSampleSize => "INVALID_VERIFICATION_SAMPLE_SIZE",
            Self::InvalidInterval => "INVALID_INTERVAL",
            Self::InsufficientNonParametricN => "INSUFFICIENT_N_NONPARAMETRIC",
            Self::ZeroLowSampleVariance => "ZERO_LOW_SAMPLE_VARIANCE",
            Self::ZeroClassDenominator => "ZERO_CLASS_DENOMINATOR",
            Self::PairLengthMismatch => "PAIR_LENGTH_MISMATCH",
            Self::InsufficientPairs => "INSUFFICIENT_PAIRS",
            Self::DegenerateRegressionInput => "DEGENERATE_REGRESSION_INPUT",
            Self::ZeroCurrentLotValue => "ZERO_CURRENT_LOT_VALUE",
            Self::InvalidRejectionLimit => "INVALID_REJECTION_LIMIT",
            Self::UnknownProtocol => "UNKNOWN_PROTOCOL",
            Self::DuplicateProtocol => "DUPLICATE_PROTOCOL",
            Self::InvalidPayload => "INVALID_PAYLOAD",
            Self::InvalidManifest => "INVALID_MANIFEST",
            Self::UnknownCriterion => "UNKNOWN_CRITERION",
            Self::DuplicateCriterion => "DUPLICATE_CRITERION",
            Self::InvalidSubItem => "INVALID_SUB_ITEM",
            Self::InvalidPartialScore => "INVALID_PARTIAL_SCORE",
            Self::KadNotAllowed => "KAD_NOT_ALLOWED",
            Self::ExcelFormulaInjection => "EXCEL_FORMULA_INJECTION",
            Self::CanonicalJsonFailed => "CANONICAL_JSON_FAILED",
            Self::InvalidEvidence => "INVALID_EVIDENCE",
            Self::InvalidSnapshot => "INVALID_SNAPSHOT",
            Self::InvalidExcelImport => "INVALID_EXCEL_IMPORT",
        }
    }
}
