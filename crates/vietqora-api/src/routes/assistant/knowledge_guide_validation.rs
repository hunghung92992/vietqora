//! Hướng dẫn thao tác màn hình `/validation` cho sổ tay nhúng.

use super::knowledge_guide::GuideEntry;

pub const GUIDE_VALIDATION_ENTRIES: &[GuideEntry] = &[GuideEntry {
    id: "guide-validation",
    route: Some("/validation"),
    title: "Xác nhận phương pháp, sinh phẩm và hóa chất (/validation)",
    keywords: &[
        "validation",
        "xngtsd",
        "xac nhan phuong phap",
        "clsi",
        "ep05",
        "ep24",
        "reagent",
        "sha-256",
        "dữ liệu ví dụ",
        "u_rw",
        "u_bias",
    ],
    summary: "Theo dõi hồ sơ xác nhận theo Khung 9 Khối và 22 chuẩn CLSI/ISO thuộc ba nhóm.",
    viewer_steps: &[
        "Chọn một trong ba nhóm chuẩn để xem hướng dẫn chuẩn bị mẫu, kết quả đã tính, cảnh báo và bằng chứng đính kèm theo từng mục.",
        "Tra cứu mã hồ sơ, trạng thái, kết luận, thời điểm cập nhật và dấu toàn vẹn SHA-256; VIEWER chỉ xem, không nhập hoặc thay đổi dữ liệu.",
        "Hồ sơ đạt có thể liên kết nghiệm thu lô FEFO; hồ sơ không đạt được cách ly lô theo quy trình của phòng xét nghiệm.",
    ],
    staff_steps: &[
        "Khung 9 Khối gồm thông tin hồ sơ, thao tác nhanh, hướng dẫn chuẩn bị mẫu, video, cảnh báo dữ liệu mẫu, liên kết chéo, thông tin, tổng hợp và nhập liệu kèm biểu đồ/bằng chứng S3 theo từng mục.",
        "Dùng [Nạp dữ liệu ví dụ] để kiểm tra biểu mẫu. Dữ liệu mẫu khóa thao tác chốt và máy chủ trả 422 nếu yêu cầu chốt khi vẫn còn dữ liệu mẫu.",
        "Với MU, dùng liên kết chéo để lấy u_Rw từ IQC và u_bias từ EQA; xem nguồn, số điểm và cảnh báo trước khi lưu.",
        "Sau khi thay dữ liệu ví dụ bằng số liệu thật, bấm [Tính toán & Lưu], đối chiếu cảnh báo và kết quả trước khi bàn giao QA.",
    ],
    admin_steps: &[
        "QA rà soát phương pháp, dữ liệu nguồn, cảnh báo, bằng chứng S3 và kết luận; người có quyền duyệt mới thực hiện phê duyệt hoặc chốt hồ sơ.",
        "Chốt hồ sơ ghi dấu toàn vẹn SHA-256. Hồ sơ LOCKED chỉ được mở lại theo quyền và lý do đã được kiểm soát.",
        "Khi hồ sơ đạt, hệ thống cập nhật lô kho FEFO sang trạng thái đã nghiệm thu; nếu không đạt, lô được cách ly và liên kết xử lý SKPH/CAPA.",
    ],
}];
