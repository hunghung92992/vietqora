# [EV-009] Quan sát trực quan `MOD-009` — Tin tức & sự kiện (`#tin`)

- **Mã bằng chứng:** `EV-009`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 3/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript)
- **Thời điểm ghi nhận:** `2026-11-27 03:06`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn (`• Miễn phí`, email `[REDACTED]`)
- **Đối tượng liên quan:** `MOD-009`, `SCR-026`, `Q-001`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-009_mod009_tin_tuc.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Đối chiếu nhất quán với khối `Tin tức & sự kiện` trên `SCR-001` (`EV-001`) đều hiển thị trạng thái rỗng `0` tin và `0` sự kiện; tuy nhiên giao diện trạng thái có dữ liệu và trang chi tiết vẫn `UNKNOWN` do chưa có bài đăng.

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#tin` (liên kết công khai `/tin`).
- **Phương pháp thu thập:** Bấm tab sidebar `Tin tức` thuần `READ_ONLY`; không chạy JS.
- **Kiểm tra dữ liệu & PII:** Trang rỗng — **0 PII bệnh nhân**. Email header & SĐT footer đã `[REDACTED]`; không sao chép ảnh thô/recording vào kho dự án.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)
- **Tiêu đề (`h1`):** `Tin tức & sự kiện ngành xét nghiệm`.
- **Trạng thái hiển thị:** **Trạng thái rỗng (`Empty State` — 0 mục xuất bản)**.
- **2 tiểu mục quan sát được:**
  1. `Sự kiện sắp tới` (`h2`) → `"Chưa có sự kiện sắp tới."`
  2. `Tin mới` (`h2`) → `"Chưa có tin nào."`
- **Thành phần chưa xuất hiện ở trạng thái rỗng:** Không thấy bộ lọc, ô tìm kiếm, phân trang hay thẻ mục; bố cục thẻ có dữ liệu & trang chi tiết tin/sự kiện giữ nhãn **`UNKNOWN`** (không tạo dữ liệu giả lập trên Production).

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Mật khẩu, mã PIN: Không xuất hiện.
- [x] `Cookie`, `Set-Cookie`, `Session ID`: Không thu thập.
- [x] `JWT`, `Authorization` header, `API key`, token: Không thu thập.
- [x] PII người dùng thật (email header, SĐT footer): Đã thay bằng `[REDACTED]`; không có PII bệnh nhân.
- [x] Không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
