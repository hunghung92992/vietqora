//! Sổ tay Hướng dẫn sử dụng VIETQORA nhúng sẵn (0 DB I/O).
//!
//! Lọc nghiêm ngặt bước thao tác theo vai trò: tuyệt đối không hiển thị nút ghi/duyệt/xóa
//! cho `VIEWER`, và ưu tiên thao tác ca trực cho `LAB_STAFF`.

pub struct GuideEntry {
    pub id: &'static str,
    pub route: Option<&'static str>,
    pub title: &'static str,
    pub keywords: &'static [&'static str],
    pub summary: &'static str,
    pub viewer_steps: &'static [&'static str],
    pub staff_steps: &'static [&'static str],
    pub admin_steps: &'static [&'static str],
}

pub const GUIDE_ENTRIES: &[GuideEntry] = &[
    GuideEntry {
        id: "guide-dashboard",
        route: Some("/dashboard"),
        title: "Bảng điều khiển tổng quan (/dashboard)",
        keywords: &[
            "dashboard",
            "tong quan",
            "ca truc",
            "canh bao",
            "trang chu",
            "khoa man hinh",
        ],
        summary: "Theo dõi nhanh tình trạng vận hành Khoa Xét nghiệm theo vai trò và danh sách cảnh báo thực tế.",
        viewer_steps: &[
            "Xem các thẻ chỉ số đọc nhanh về tình trạng vận hành phòng xét nghiệm.",
            "Dùng lối tắt tra cứu để chuyển sang IQC, EQA, Thiết bị & Kho, Danh mục hoặc SKPH ở chế độ chỉ xem.",
            "Bấm nút Khóa màn hình trên thanh trên cùng khi rời máy (tự khóa sau 30 phút không thao tác).",
        ],
        staff_steps: &[
            "Kiểm tra danh sách việc trong ca: máy đang Hard-Lock IQC, lô cận/hết HSD, tồn dưới mức tối thiểu và thiết bị đến hạn bảo trì/hiệu chuẩn.",
            "Bấm trực tiếp vào từng mục cảnh báo để mở đúng phân hệ xử lý.",
        ],
        admin_steps: &[
            "Theo dõi toàn cảnh chỉ số QA, phiếu CAPA đang mở, đợt EQA sắp hạn nộp và trạng thái thiết bị/kho.",
            "Điều hướng nhanh sang Quản trị hệ thống hoặc Nhật ký kiểm toán khi cần rà soát quyền.",
        ],
    },
    GuideEntry {
        id: "guide-iqc",
        route: Some("/iqc"),
        title: "Nội kiểm tra chất lượng IQC & Hard-Lock (/iqc)",
        keywords: &[
            "iqc",
            "noi kiem",
            "hard lock",
            "hard-lock",
            "khoa cung",
            "westgard",
            "levey jennings",
            "staging",
            "mo khoa",
            "chot thang",
        ],
        summary: "Quản lý dây chuyền IQC, biểu đồ Levey-Jennings, 12 quy tắc Westgard + 7T + Across-Level, hàng đợi LIS/Edge và cơ chế Hard-Lock.",
        viewer_steps: &[
            "Chọn Khoa/Thiết bị/Xét nghiệm để xem biểu đồ Levey-Jennings, bảng lịch sử chạy IQC và phân tích Six Sigma/CUSUM.",
            "Xem trạng thái lịch chạy và lý do Hard-Lock đang kích hoạt trên từng máy phân tích.",
        ],
        staff_steps: &[
            "Nhập điểm IQC thủ công, nhập lô từ Excel hoặc duyệt điểm từ Hàng đợi LIS/Edge.",
            "Khi máy bị Hard-Lock do vi phạm REJECT: kiểm tra nguyên nhân, khắc phục và chạy lại mẫu QC đạt (PASS) để hệ thống tự mở khóa.",
        ],
        admin_steps: &[
            "QA/Trưởng khoa/Admin cấu hình Lịch IQC & chính sách Hard-Lock, loại trừ điểm sai có lý do và khóa sổ tháng (LOCKED SHA-256).",
            "Mở khóa khẩn cấp Hard-Lock yêu cầu cờ quyền EMERGENCY_UNLOCK_HARDLOCK kèm lý do bắt buộc.",
        ],
    },
    GuideEntry {
        id: "guide-eqa",
        route: Some("/eqa"),
        title: "Ngoại kiểm tra chất lượng EQA (/eqa)",
        keywords: &[
            "eqa",
            "ngoai kiem",
            "iso 13528",
            "z-score",
            "sdi",
            "bias",
            "en",
            "dot ngoai kiem",
        ],
        summary: "Theo dõi chương trình và đợt ngoại kiểm (Pha A nộp kết quả → Pha B đánh giá → Chốt hồ sơ LOCKED).",
        viewer_steps: &[
            "Xem danh sách chương trình, tiến độ đợt ngoại kiểm (đã loại trừ đợt hủy VOID) và kết quả đánh giá Z-score/SDI/%Bias/En.",
            "Xem báo cáo tổng hợp và tải phiếu đánh giá khi được cấp quyền xem.",
        ],
        staff_steps: &[
            "Cập nhật ngày nhận mẫu, nhập kết quả phân tích Pha A trước hạn nộp (due_date) và kiểm tra mã mẫu.",
            "Ghi nhận báo cáo phản hồi từ đơn vị tổ chức ngoại kiểm để chuyển sang Pha B đánh giá.",
        ],
        admin_steps: &[
            "QA rà soát kết quả đánh giá ISO 13528, liên kết phiếu SKPH/CAPA với các chỉ tiêu WARNING/FAIL.",
            "Trưởng khoa/Admin duyệt và chốt LOCKED đợt ngoại kiểm (mở lại yêu cầu cờ REOPEN_LOCKED_PERIOD).",
        ],
    },
    GuideEntry {
        id: "guide-equipment-inventory",
        route: Some("/equipment-inventory"),
        title: "Quản lý Thiết bị & Kho Hóa chất FEFO (/equipment-inventory)",
        keywords: &[
            "thiet bi",
            "equipment",
            "hieu chuan",
            "bao tri",
            "kho",
            "inventory",
            "hoa chat",
            "fefo",
            "hsd",
            "han su dung",
            "ton kho",
            "lo",
        ],
        summary: "Theo dõi lý lịch thiết bị (QTQL-014), lịch hiệu chuẩn/bảo trì và quản lý kho hóa chất/vật tư theo nguyên tắc FEFO (QTQL-020).",
        viewer_steps: &[
            "Tra cứu danh sách thiết bị, trạng thái hoạt động, ngày hiệu chuẩn kế tiếp và số lượng tồn kho theo lô (không hiển thị đơn giá/thành tiền).",
            "Xem nhật ký bảo trì/sử dụng thiết bị và lịch sử xuất nhập kho ở chế độ chỉ đọc.",
        ],
        staff_steps: &[
            "Ghi nhật ký vận hành/bảo trì thiết bị và thực hiện xuất kho theo gợi ý FEFO (ưu tiên lô hết hạn sớm nhất, tính cả hạn sau mở nắp).",
            "Ghi nhận mở lọ (OPEN_VIAL) để tự tính open_expiry_date và theo dõi cảnh báo cận HSD/tồn tối thiểu.",
        ],
        admin_steps: &[
            "Tạo/cập nhật thiết bị, mã vật tư, nhập lô mới và nghiệm thu QC lô (PENDING_ACCEPTANCE → ACCEPTED/QUARANTINED).",
            "Chỉ tài khoản có cờ VIEW_INVENTORY_FINANCIAL mới xem và ghi nhận đơn giá/thành tiền tồn kho.",
        ],
    },
    GuideEntry {
        id: "guide-catalogs",
        route: Some("/catalogs"),
        title: "Danh mục Xét nghiệm, Lô QC & Dây chuyền IQC (/catalogs)",
        keywords: &[
            "danh muc",
            "catalog",
            "xet nghiem",
            "lo qc",
            "qc lot",
            "day chuyen",
            "chain",
            "tea",
        ],
        summary: "Khai báo danh mục xét nghiệm (TEa%, đơn vị), lô vật liệu QC, dây chuyền IQC và ngưỡng Mean/SD hiệu lực.",
        viewer_steps: &[
            "Tra cứu danh mục xét nghiệm, ngưỡng TEa%, danh sách lô QC đang hoạt động và cấu hình Mean/SD của từng dây chuyền.",
        ],
        staff_steps: &[
            "Tra cứu mã xét nghiệm, hạn sử dụng đóng/mở nắp lô QC và dây chuyền IQC đang áp dụng trên máy.",
        ],
        admin_steps: &[
            "Tạo/cập nhật xét nghiệm, mở lô QC mới, thiết lập dây chuyền IQC (Máy × Xét nghiệm × Lô QC × Mức) và phê duyệt dải kiểm soát Mean/SD mới.",
        ],
    },
    GuideEntry {
        id: "guide-lis-bridge",
        route: Some("/lis-bridge"),
        title: "Cầu nối LIS / Edge Bridge (/lis-bridge)",
        keywords: &[
            "lis",
            "bridge",
            "edge",
            "mapping",
            "quarantine",
            "cach ly",
            "astm",
            "hl7",
            "heartbeat",
        ],
        summary: "Giám sát tiến trình VIETQORA Edge Bridge tại phòng xét nghiệm, ánh xạ mã xét nghiệm máy/LIS và xử lý bản tin cách ly.",
        viewer_steps: &[
            "Theo dõi trạng thái trực tuyến (heartbeat) của các Edge Agent và số lượng điểm IQC đã nhận trong ngày.",
        ],
        staff_steps: &[
            "Theo dõi trạng thái kết nối máy và kiểm tra danh sách bản tin bị cách ly (NO_MAPPING) để báo QA/Admin bổ sung ánh xạ.",
        ],
        admin_steps: &[
            "Tài khoản có cờ MANAGE_LIS_BRIDGE_SANDBOX cấu hình kênh Serial/TCP/Drop-folder, bảng Mapping LIS và chạy lại (reprocess) mục cách ly.",
        ],
    },
    GuideEntry {
        id: "guide-capa",
        route: Some("/capa"),
        title: "Sự cố, Không phù hợp & CAPA (/capa)",
        keywords: &[
            "capa",
            "skph",
            "su co",
            "khong phu hop",
            "5-why",
            "5m",
            "khac phuc",
            "phong ngua",
        ],
        summary: "Ghi nhận sự cố/SKPH, phân tích nguyên nhân gốc (5-Why/5M), giao đầu việc hành động và đóng phiếu đánh giá hiệu quả.",
        viewer_steps: &[
            "Tra cứu danh sách phiếu SKPH/CAPA, mức rủi ro, trạng thái xử lý và các hành động khắc phục/phòng ngừa.",
        ],
        staff_steps: &[
            "Báo cáo sự cố mới (tuyệt đối không nhập tên/SĐT/CCCD bệnh nhân) và cập nhật hoàn thành các đầu việc CAPA được giao.",
        ],
        admin_steps: &[
            "QA/Trưởng khoa chuyển trạng thái NEW → ANALYZING → IN_PROGRESS → VERIFYING → CLOSED, đính kèm minh chứng SHA-256 và đánh giá hiệu quả.",
            "Mở lại phiếu đã đóng bắt buộc cờ REOPEN_LOCKED_PERIOD kèm lý do.",
        ],
    },
    GuideEntry {
        id: "guide-system-admin",
        route: Some("/system-admin"),
        title: "Quản trị tài khoản & Phân quyền 2 lớp (/system-admin)",
        keywords: &[
            "quan tri",
            "admin",
            "phan quyen",
            "rbac",
            "permission",
            "tai khoan",
            "2fa",
            "totp",
        ],
        summary: "Quản lý nhân sự phòng xét nghiệm, 6 vai trò RBAC, 7 cờ quyền lớp 2 và phạm vi tài liệu/2429-BYT.",
        viewer_steps: &[
            "Mục Quản trị hệ thống chỉ dành cho Quản trị phòng xét nghiệm (LAB_ADMIN/SUPER_ADMIN).",
        ],
        staff_steps: &[
            "Liên hệ Quản trị phòng xét nghiệm khi cần cấp lại mật khẩu, bật 2FA hoặc điều chỉnh quyền.",
        ],
        admin_steps: &[
            "Tạo/khóa tài khoản nhân viên, gán vai trò (LAB_ADMIN, TRUONG_KHOA, QA, LAB_STAFF, VIEWER).",
            "Bật/tắt 7 cờ quyền nhạy cảm (như VIEW_INVENTORY_FINANCIAL, EMERGENCY_UNLOCK_HARDLOCK) và phạm vi documents_editor/2429-BYT.",
        ],
    },
    GuideEntry {
        id: "guide-audit-logs",
        route: Some("/audit-logs"),
        title: "Nhật ký kiểm toán & Chuỗi băm SHA-256 (/audit-logs)",
        keywords: &[
            "audit",
            "kiem toan",
            "nhat ky",
            "hash chain",
            "sha-256",
            "verify chain",
        ],
        summary: "Tra cứu dấu vết thao tác bất biến và kiểm chứng toàn vẹn chuỗi băm SHA-256 theo ISO 15189.",
        viewer_steps: &["Truy cập Nhật ký kiểm toán yêu cầu cờ quyền VIEW_EXPORT_AUDIT_LOGS."],
        staff_steps: &[
            "Mọi thao tác nghiệp vụ đều tự động lưu dấu vết; tra cứu nhật ký yêu cầu cờ VIEW_EXPORT_AUDIT_LOGS.",
        ],
        admin_steps: &[
            "Lọc nhật ký theo hành động/đối tượng/thời gian và chạy Kiểm chứng chuỗi băm (verify-chain) để xác nhận 0 dấu hiệu bị chỉnh sửa.",
        ],
    },
];
