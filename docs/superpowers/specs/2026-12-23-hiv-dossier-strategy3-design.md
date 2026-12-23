# Thiết kế Chính thức: Tủ Hồ sơ Cơ sở Xét nghiệm Khẳng định HIV — Chiến lược III (`GÓI 5.5`, `M35`)

- **Trạng thái:** Đã được Chủ dự án chốt thống nhất theo 21 biểu mẫu/SOP thực tế (`E:\HUNG\New folder\HIV KHẲNG ĐỊNH`).
- **Vị trí điều hướng:** Nhóm **3. QL Chất lượng** — ngay dưới **Tủ Hồ sơ 2429-BYT (`/iso-2429`)** với tuyến `/hiv-dossier`.
- **Kiến trúc:** **Phương án A — Migration `M35` độc lập** (`6` bảng mới `89 → 95` bảng `public`, 100% `ENABLE + FORCE RLS`, `REVOKE DELETE`, Zero-PII CHECK).

## 1. Cấu trúc 8 Ngăn Hồ sơ chuẩn NĐ 75/2016 + QĐ 2674/QĐ-BYT + TT 04/2023
1. **Ngăn 1 — Pháp lý & Thẩm định cơ sở khẳng định HIV** (Giấy phép hoạt động, QĐ thành lập/phân công, GCN đủ điều kiện XN khẳng định HIV, Biên bản thẩm định).
2. **Ngăn 2 — Tư vấn XN HIV (Trước & Sau XN)** (Phòng/góc tư vấn bí mật, Chứng chỉ TVV, SOP tư vấn trước/sau XN, Phiếu đồng ý & chuyển gửi điều trị ARV/PrEP — Zero-PII).
3. **Ngăn 3 — Xét nghiệm Sàng lọc HIV (SP1)** (SOP sàng lọc, Hồ sơ SP1 độ nhạy cao, Biên bản đánh giá tương đồng sinh phẩm `BB-đánh giá sinh phẩm` ↔ `MOD-002`, Sổ XN sàng lọc `HIVBM011`).
4. **Ngăn 4 — Xét nghiệm Khẳng định HIV — Chiến lược III (SP1 + SP2 + SP3)** (Bảng cấu hình Phác đồ 3 sinh phẩm khác nguyên lý `hiv_strategy_panels`, Lưu đồ phiên giải Dương tính / Âm tính / Không xác định hẹn lại 14 ngày `HIVBM010`, SOP trả kết quả lưu 5 năm `HIV Trả kết quả`, Sổ khẳng định `HIVBM013`).
5. **Ngăn 5 — Quản lý Mẫu, Sơ đồ hộp lưu mẫu -20°C (`HIVBM005`) & Hủy mẫu** (SOP lấy/bảo quản/lưu/hủy mẫu, Lưới 7×10 = 70 vị trí tủ -20°C `hiv_storage_boxes` theo Mã số PXN ẩn danh — 0 PII, Nhật ký nhận/gửi/từ chối/hủy mẫu `hiv_specimen_logs` tương ứng `HIVBM003/004/006/007/008/009/014`).
6. **Ngăn 6 — Nhân sự & Đào tạo chuyên sâu HIV** (Chứng chỉ đào tạo XN khẳng định HIV Viện VSDTTW/Pasteur, đào tạo ATSH, đánh giá năng lực & phân công nhiệm vụ).
7. **Ngăn 7 — CSVC, ATSH Cấp II, Khử nhiễm, Rác thải Y tế, PCCC & Thiết bị** (Sơ đồ 1 chiều & ATSH cấp II, Đánh giá nguy cơ, Nội quy ATSH, SOP khử nhiễm, Phân loại rác thải y tế, PCCC, Thiết bị tủ âm -20°C/tủ ATSH ↔ `MOD-014`).
8. **Ngăn 8 — Nội kiểm HIV (Vạch C/T), Ngoại kiểm HIV & Khảo sát / Báo cáo Tổng hợp** (Phiếu đánh giá nội kiểm vạch C/T, Kết quả Ngoại kiểm VSDTTW/Pasteur ↔ `MOD-011`, Khảo sát PXN & Báo cáo thống kê định kỳ — 0 PII).

## 2. Thư viện 13 Phôi Biểu mẫu `.docx` chuẩn (tự điền tên Cơ quan/Khoa XN của từng Lab)
- `HIVBM003`, `HIVBM004`, `HIVBM005`, `HIVBM006`, `HIVBM007`, `HIVBM008`, `HIVBM009`, `HIVBM010`, `HIVBM011`, `HIVBM013`, `HIVBM014`, `HIV_IQC_SHEET` (Phiếu nội kiểm Vạch C/T), `HIV_REAGENT_EVAL` (Biên bản đánh giá tương đồng sinh phẩm).
- Xuất trực tiếp thuần Rust (`vietqora-reports`) để Lab in sổ giấy ghi thông tin hành chính cục bộ tại cơ sở, **tuyệt đối không lưu PII bệnh nhân lên server**.

## 3. Xuất gói thẩm định & Phân quyền
- Xuất **Excel tổng hợp 5 sheet** & **ZIP 8 thư mục + `cabinet_snapshot.json` + `manifest_sha256.txt`** phục vụ Đoàn thẩm định.
- `VIEWER` (Đoàn thẩm định) chỉ đọc toàn bộ 8 ngăn, xem trực tiếp 6 định dạng media, xem phác đồ SP1–SP3, xem sơ đồ hộp `-20°C` ẩn danh và tải phôi `.docx`/Excel/ZIP; mọi thao tác ghi đều trả `403`.
