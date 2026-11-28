# [EV-006] Quan sát trực quan `MOD-006` — Thư viện xét nghiệm (`#xetnghiem`)

- **Mã bằng chứng:** `EV-006`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 2/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript, không `Console`, không `Network interception`)
- **Thời điểm ghi nhận:** `2026-11-27 03:00`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn của người dùng (`• Miễn phí`, email `[REDACTED]`; chưa gán `ROLE-XXX` độc lập)
- **Đối tượng liên quan:** `MOD-006`, `SCR-018`–`SCR-020`, `Q-001`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-006_mod006_xetnghiem.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Chưa có nguồn đối chiếu độc lập thứ 2 (giữ `OBSERVED`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#xetnghiem`, `#xetnghiem/nganh/hoa-sinh`, `#xetnghiem/glucose` (liên kết SEO sạch `/xet-nghiem/<slug>`).
- **Phương pháp thu thập:** Bấm tab sidebar `Thư viện` (`#xetnghiem`), mở danh sách chuyên ngành `Hóa sinh` và trang chi tiết xét nghiệm đại diện `Glucose`; không chạy JS.
- **Kiểm tra dữ liệu & PII:** Toàn bộ là tri thức tham khảo chuyên môn xét nghiệm — **0 PII bệnh nhân**. Email header và SĐT footer đã `[REDACTED]`; không lưu ảnh thô/recording vào kho dự án.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Trang chủ Thư viện (`SCR-018` — `#xetnghiem`)
- **Tiêu đề:** `Thư viện xét nghiệm` | Bộ đếm tổng: **`778 xét nghiệm`** (tổng hợp từ hướng dẫn quy trình kỹ thuật Bộ Y tế và tài liệu chuyên môn).
- **Tìm kiếm toàn cục:** `searchbox "Tìm xét nghiệm"` (*"Tìm xét nghiệm, tên viết tắt, tên thường gọi..."*).
- **Lưới 6 thẻ chuyên ngành (3 cột, đồng thời là thanh pill ở các trang con):**
  1. `Hóa sinh` — `345 xét nghiệm · 20 nhóm` (`#xetnghiem/nganh/hoa-sinh`)
  2. `Huyết học` — `109 xét nghiệm · 7 nhóm` (`#xetnghiem/nganh/huyet-hoc`)
  3. `Miễn dịch` — `67 xét nghiệm · 9 nhóm` (`#xetnghiem/nganh/mien-dich`)
  4. `Vi sinh` — `102 xét nghiệm · 7 nhóm` (`#xetnghiem/nganh/vi-sinh`)
  5. `Sinh học phân tử` — `88 xét nghiệm · 7 nhóm` (`#xetnghiem/nganh/sinh-hoc-phan-tu`)
  6. `Giải phẫu bệnh` — `67 xét nghiệm · 6 nhóm` (`#xetnghiem/nganh/giai-phau-benh`)

### 2.2. Trang Danh sách theo Chuyên ngành (`SCR-019` — `#xetnghiem/nganh/hoa-sinh`)
- Thanh pill 6 chuyên ngành phía trên + tiêu đề `Xét nghiệm Hóa sinh (345 xét nghiệm)` + ô tìm kiếm nội bộ `Tìm xét nghiệm`.
- Phân nhóm theo 20 nhóm bệnh học/lâm sàng (`Chuyển hóa bẩm sinh`, `Dấu ấn ung thư`, `Dị ứng`, `Dịch cơ thể`, `Đái tháo đường`, `Điện giải, khí máu`, `Độc chất`, `Gan, mật`, `Lipid`, `Nội tiết khác`, `Nội tiết sinh sản`, `Protein`, `Sắt/vitamin`, `Thận/nước tiểu`, `Theo dõi nồng độ thuốc`, `Tim mạch`, `Tụy/tiêu hóa`, `Tuyến giáp`, `Viêm/cytokine`, `Xương`).
- Mỗi mục hiển thị tên xét nghiệm + tên viết tắt/tiếng Anh kèm liên kết tới `/xet-nghiem/<slug>`.

### 2.3. Trang Chi tiết Xét nghiệm đại diện (`SCR-020` — `#xetnghiem/glucose`)
- **Bố cục 2 cột:**
  - Cột trái (`navigation "Xét nghiệm cùng ngành"`): Ô `Tìm xét nghiệm` + 20 nhóm dạng accordion gập/mở (tự mở nhóm chứa xét nghiệm hiện tại).
  - Cột phải gồm **7 khối thông tin chuyên môn**:
    1. **Tổng quan & Metadata:** Tiêu đề (`Glucose`), breadcrumb (`Hóa sinh · Đái tháo đường`), mô tả ngắn, các trường `Tên khác`, `Loại mẫu`, `Đơn vị`, `Phương pháp` *(không có tiện ích quy đổi đơn vị tương tác; hai hệ đơn vị `mmol/L` & `mg/dL` hiển thị song song trong văn bản)*.
    2. **`Nguyên lý`:** Nguyên lý đo điện hóa & đo quang enzym hexokinase (`340 nm`).
    3. **`Khoảng tham chiếu`:** Bảng 3 cột (`Đối tượng` | `Mẫu` | `Khoảng`) + ghi chú yêu cầu xác nhận theo `CLSI EP28`.
    4. **`Giới hạn quyết định lâm sàng`:** Ngưỡng chẩn đoán (đái tháo đường, tiền đái tháo đường, OGTT 2 giờ, đường huyết bất kỳ).
    5. **`Giá trị cảnh báo` (Critical Values):** Bảng 4 cột (`Đối tượng` | `Thấp` | `Cao` | `Đơn vị`) + ghi chú danh mục tự thống nhất với lâm sàng.
    6. **`Yếu tố ảnh hưởng`:** Tiền phân tích & phân tích (chống đông NaF, thời gian ly tâm, mẫu đục/huyết tán).
    7. **`Ý nghĩa`:** Ý nghĩa lâm sàng theo từng loại mẫu (máu, nước tiểu, dịch não tủy, dịch màng — dịch thấm/dịch tiết).
  - **Mốc cập nhật:** `Cập nhật 31/10/2026.` *(không có khối danh mục tài liệu tham khảo riêng ở chân trang chi tiết)*.

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Mật khẩu, mã PIN: Không xuất hiện.
- [x] `Cookie`, `Set-Cookie`, `Session ID`: Không thu thập.
- [x] `JWT`, `Authorization` header, `API key`, token: Không thu thập.
- [x] PII người dùng thật (email header, SĐT footer): Đã thay bằng `[REDACTED]`; không có PII bệnh nhân.
- [x] Không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
