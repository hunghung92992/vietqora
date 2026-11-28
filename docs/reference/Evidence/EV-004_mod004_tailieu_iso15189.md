# [EV-004] Quan sát trực quan `MOD-004` — Hệ thống ISO 15189 (`#tailieu`)

- **Mã bằng chứng:** `EV-004`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 2/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript, không `Console`, không `Network interception`, không tải tệp/chỉnh sửa)
- **Thời điểm ghi nhận:** `2026-11-27 03:00`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn của người dùng (`• Miễn phí`, email `[REDACTED]`; chưa gán `ROLE-XXX` độc lập)
- **Đối tượng liên quan:** `MOD-004`, `SCR-009`–`SCR-014`, `Q-001`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-004_mod004_tailieu_iso15189.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Chưa có nguồn đối chiếu độc lập thứ 2 (giữ `OBSERVED`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#tailieu`, `#tailieu/dieu-khoan`, `#tailieu/danh-muc`, `#tailieu/PL-06`, `#tailieu/QL-401` (`PRODUCTION`).
- **Phương pháp thu thập:** Bấm tab sidebar `ISO 15189` (`#tailieu`), duyệt các tab chỉ đọc (`Tổng quan`, `Tra điều khoản`, `Tài liệu`, `Đối chiếu với 2429`) và xem 1 tài liệu đại diện (`QL-401`); không tải tệp, không chạy JS.
- **Kiểm tra dữ liệu & PII:** Toàn bộ nội dung là tài liệu chuẩn tham khảo ISO 15189:2022 / SR-04 / QĐ 2429 — **0 PII bệnh nhân**. Email header, SĐT footer và `Mã người đọc` ở chân trang tài liệu ISO đã được che `[REDACTED]`; không lưu ảnh thô/recording vào kho dự án.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Thanh điều hướng phụ & Chỉ số tổng quan (`SCR-009` — `#tailieu`)
- **Thanh điều hướng phụ (`navigation "Hệ thống ISO 15189"` — 5 tab):** `Tổng quan` (`#tailieu`) | `Tra điều khoản` (`#tailieu/dieu-khoan`) | `Tài liệu` (`#tailieu/danh-muc`) | `Tham số (PL-03)` (`#tailieu/PL-03` — *chưa bấm ở Lô 2*) | `Đối chiếu với 2429` (`#tailieu/PL-06`).
- **Tiện ích đi kèm:** Bộ đếm `Số lượt tham khảo tài liệu: 1.248`, nút `Video hệ thống ISO 15189` *(chưa bấm — ghi chú mở trong khung nổi)*.
- **Tiêu chuẩn viện dẫn:** `ISO 15189:2022` (`TCVN ISO 15189:2025`), `SR-04` của `AOSC`, `Quyết định 2429/QĐ-BYT` (12/06/2017).
- **4 thẻ KPI tổng hợp:**
  - `Tài liệu`: **`190`** (`3 ST · 21 QL · 10 KT · 21 HD · 129 BM · 6 PL`)
  - `Tham số PL-03`: **`108`** (`756 chỗ viện dẫn`)
  - `Ý điều khoản`: **`816`** (`ISO 555 · SR-04 261`)
  - `Phiên bản bộ tài liệu`: **`PB1.0`** (`21/10/2026`)
- **Cảnh báo miễn trừ (màu hổ phách):** *"Tài liệu tham khảo; phòng xét nghiệm chịu trách nhiệm khi áp dụng."*
- **Cơ chế tải/in:** Không thấy nút tải xuống hay in trực tiếp trên giao diện web; tài liệu hiển thị trực tuyến kèm watermark ký tự zero-width và chân trang `Mã người đọc: [REDACTED]`.
- **Bản đồ quá trình (`Bản đồ quá trình`) & Luồng mẫu:**
  - `Sổ tay`: `ST-01`, `ST-02`, `ST-03`.
  - Theo chương ISO 15189:2022: **Chương 4** (`QL-401`), **Chương 5** (`QL-501`–`QL-503`), **Chương 6** (`QL-601`–`QL-604`, `KT-605`, `QL-606`–`QL-608`), **Chương 7** (`KT-701`–`KT-709`, `QL-710`–`QL-713`), **Chương 8** (`QL-801`–`QL-805`), **Module 9 tùy chọn** (`QL-901 POCT`).
  - **Luồng mẫu của một xét nghiệm:** `7.2 Trước xét nghiệm` (`KT-701`, `KT-702`) → `7.3 Xét nghiệm` (`KT-703`–`KT-708`, `QL-801`) → `7.4 Sau xét nghiệm` (`KT-702`, `KT-709`).

### 2.2. Các màn hình con đã quan sát (`SCR-010`–`SCR-013`)
- **`SCR-010` — `Tra điều khoản` (`#tailieu/dieu-khoan`):** Ô tìm kiếm `searchbox "Số điều khoản"` + 6 chip ví dụ nhanh (`7.3.7.2 c`, `ISO 7.3.4`, `SR-04 8.1.2`, `6.4`, `A.2`, `PL-I`). *(Kết quả sau tìm kiếm chưa kích hoạt ở Lô 2.)*
- **`SCR-011` — `Tài liệu` (`#tailieu/danh-muc`):** Ô tìm kiếm `searchbox "Tìm tài liệu"` + danh sách phân theo 6 nhóm (`Sổ tay` 3, `Quy trình quản lý` 21, `Quy trình kỹ thuật` 10, `Hướng dẫn` 21, `Biểu mẫu` 129 — gắn nhãn `có bản điền minh họa`/`tùy chọn: POCT`, `Phụ lục hệ thống` 6 `PL-01`–`PL-06`); mỗi hàng gồm Mã tài liệu (liên kết), Tên tài liệu, Điều khoản ISO/SR-04 đáp ứng.
- **`SCR-012` — `Đối chiếu với 2429` (`#tailieu/PL-06`):**
  - 4 KPI: `169 Tiêu chí (12 chương)` | `268 Điểm tối đa` | `33 Tiêu chí bắt buộc (15 (*) · 18 (***))` | `143 Tài liệu đáp ứng (26 cần bằng chứng thực tế)`.
  - 4 bộ lọc: `Chương` (I–XII), `Tình trạng` (`Đáp ứng 143` / `Bằng chứng thực tế 26`), `Bắt buộc` (`(*)`, `(***)`, `Mọi tiêu chí bắt buộc`), ô tìm kiếm `Tìm`.
  - Bảng 9 cột: `STT` | `TIÊU CHÍ (RÚT GỌN)` | `ĐIỂM` | `BẮT BUỘC` | `ISO 15189:2022` | `TÀI LIỆU ĐÁP ỨNG` | `BIỂU MẪU BẰNG CHỨNG` | `TÌNH TRẠNG` | `GHI CHÚ` (có liên kết tham số `TS-xx`).
- **`SCR-013` — Chi tiết tài liệu đại diện (`#tailieu/QL-401`):**
  - Tiêu đề + thanh metadata (`LOẠI`, `PHIÊN BẢN`, `ĐÁP ỨNG ĐIỀU KHOẢN`), hộp `TÓM TẮT NHANH` (Mục tiêu, Áp dụng cho, Chịu trách nhiệm chính, Tần suất/thời hạn liên kết `TS-05`, Hồ sơ đầu ra liên kết `BM-401.01`–`BM-401.04`), nội dung SOP đánh số chi tiết có liên kết chéo, mục `Tài liệu liên quan` (`Tài liệu con` & `Được viện dẫn trong`), bảng `Lịch sử thay đổi` (5 cột) và chân trang `Bộ tài liệu PB1.0 · ngày 21/10/2026 · Mã người đọc: [REDACTED]`.
- **`SCR-014` — `Tham số (PL-03)` (`#tailieu/PL-03`):** Đã phát hiện trên menu phụ (108 tham số, 756 chỗ viện dẫn); bảng chi tiết chưa mở ở Lô 2 (`PENDING` cho lượt khảo sát sâu).

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Mật khẩu, mã PIN: Không xuất hiện.
- [x] `Cookie`, `Set-Cookie`, `Session ID`: Không thu thập.
- [x] `JWT`, `Authorization` header, `API key`, token: Không thu thập.
- [x] PII người dùng thật (email header, SĐT footer, `Mã người đọc` ISO): Đã thay bằng `[REDACTED]`; không có PII bệnh nhân.
- [x] Không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
