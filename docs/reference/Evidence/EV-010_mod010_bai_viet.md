# [EV-010] Quan sát trực quan `MOD-010` — Bài viết (`#baiviet`)

- **Mã bằng chứng:** `EV-010`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 3/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript)
- **Thời điểm ghi nhận:** `2026-11-27 03:06`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn (`• Miễn phí`, email `[REDACTED]`)
- **Đối tượng liên quan:** `MOD-010`, `SCR-027`, `SCR-028`, `Q-001`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-010_mod010_bai_viet.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Chưa có nguồn đối chiếu độc lập thứ 2 (giữ `OBSERVED`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#baiviet` và `https://xn360.cloud/#baiviet/biotin-anh-huong-xet-nghiem-mien-dich` (liên kết SEO `/bai-viet/<slug>`).
- **Phương pháp thu thập:** Bấm tab sidebar `Bài viết` và mở 1 bài viết đại diện thuần `READ_ONLY`; không chạy JS.
- **Kiểm tra dữ liệu & PII:** Toàn bộ là bài viết kiến thức chuyên môn (tình huống minh họa trong bài ghi rõ giả định, không phải bệnh nhân thật) — **0 PII bệnh nhân**. Email header & SĐT footer đã `[REDACTED]`; không sao chép ảnh thô/recording vào kho dự án.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Trang Danh sách Bài viết (`SCR-027` — `#baiviet`)
- **Tiêu đề (`h1`):** `Bài viết chuyên môn` — *"Kiến thức về quản lý chất lượng, xác nhận phương pháp và nội kiểm cho cán bộ phòng xét nghiệm."*
- **Tổng số bài viết:** **`16` bài** (hiển thị trên 1 trang, không phân trang, không ô tìm kiếm, không đổi sắp xếp).
- **Thanh lọc chuyên mục (`navigation "Chuyên mục"` — 5 mục):**
  - `Tất cả` (`/bai-viet`)
  - `Quản lý chất lượng` (`9`, `/bai-viet/chu-de/quan-ly-chat-luong`)
  - `Hóa sinh lâm sàng` (`3`, `/bai-viet/chu-de/hoa-sinh-lam-sang`)
  - `Cơ sở vật chất và an toàn` (`2`, `/bai-viet/chu-de/co-so-vat-chat-va-an-toan`)
  - `Miễn dịch và tự miễn` (`2`, `/bai-viet/chu-de/mien-dich-va-tu-mien`)
- **Trường mỗi thẻ bài viết:** Tiêu đề liên kết, ngày đăng (`DD/MM/YYYY`), chuyên mục, thời lượng đọc (`X phút đọc`), lượt xem (`X lượt xem`), đoạn trích ngắn *(không ảnh đại diện/tag ở trang danh sách)*.

### 2.2. Trang Chi tiết Bài viết đại diện (`SCR-028` — `#baiviet/biotin-anh-huong-xet-nghiem-mien-dich`)
- **Breadcrumb (`navigation "Đường dẫn"`):** `Trang chủ` › `Bài viết` › `Miễn dịch và tự miễn`.
- **Metadata đầu bài:** Tiêu đề (`h1`), ngày đăng (`07/11/2026`), `6 phút đọc`, `1 lượt xem`, ảnh minh họa (`/anh/27-...jpg`), đoạn dẫn.
- **Mục lục gập/mở (`navigation "Mục lục"`):** `DisclosureTriangle` mở mặc định với 12 liên kết neo (`#h-...`).
- **Thân bài & Kết bài:** Cấu trúc mục `h2`/`h3`, hộp tình huống minh họa (ghi rõ giả định), liên kết nội bộ, `Tài liệu tham khảo` (4 nguồn), 5 thẻ từ khóa (`biotin`, `nhiễu xét nghiệm`, `xét nghiệm miễn dịch`, `streptavidin`, `an toàn người bệnh`), khối `Bài viết liên quan` (4 thẻ) + `Tất cả bài viết →`.
- **Không có trên trang:** Không bình luận, không nút chia sẻ MXH, không form đăng ký nhận tin.

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Mật khẩu, mã PIN: Không xuất hiện.
- [x] `Cookie`, `Set-Cookie`, `Session ID`: Không thu thập.
- [x] `JWT`, `Authorization` header, `API key`, token: Không thu thập.
- [x] PII người dùng thật (email header, SĐT footer): Đã thay bằng `[REDACTED]`; không có PII bệnh nhân.
- [x] Không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
