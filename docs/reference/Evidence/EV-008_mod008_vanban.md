# [EV-008] Quan sát trực quan `MOD-008` — Văn bản (`#vanban` & `/van-ban`)

- **Mã bằng chứng:** `EV-008`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 3/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript, không `Console`, không `Network interception`)
- **Thời điểm ghi nhận:** `2026-11-27 03:06`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập (trên `#vanban`) & giao diện công khai SSR (trên `/van-ban`); email/SĐT `[REDACTED]`
- **Đối tượng liên quan:** `MOD-008`, `SCR-023`, `SCR-024`, `SCR-025`, `Q-001`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-008_mod008_vanban.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Đã quan sát đối chiếu 2 điểm giao diện (`#vanban` SPA & `/van-ban` SSR) cho danh mục 29 văn bản và bộ lọc; giữ `OBSERVED` cho chi tiết từng văn bản vì mới xem 1 văn bản đại diện.

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#vanban`, `https://xn360.cloud/van-ban`, `https://xn360.cloud/#vanban/33-2026-tt-byt-...` (`PRODUCTION`).
- **Phương pháp thu thập:** Bấm tab sidebar `Văn bản`, kiểm thử 1 bộ lọc thuần đọc (`Tình trạng hiệu lực = Hết hiệu lực` rồi trả về `Mọi tình trạng`), xem 1 văn bản đại diện (`33/2026/TT-BYT`) và đối chiếu trang công khai `/van-ban`; không bấm liên kết tải tệp ngoài.
- **Kiểm tra dữ liệu & PII:** Toàn bộ là văn bản pháp quy công khai ngành y tế — **0 PII bệnh nhân**. Email header (trên `#vanban`) & SĐT footer đã `[REDACTED]`; không sao chép ảnh thô/recording vào kho dự án.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. So sánh kiến trúc `#vanban` (SPA) vs `/van-ban` (SSR công khai)
- **`SCR-023` (`#vanban`):** Chạy trong khung SPA đã đăng nhập (có thanh header tài khoản, sidebar SPA).
- **`SCR-024` (`/van-ban`):** Trang HTML công khai/SSR độc lập phục vụ SEO (`title: Văn bản quy định về xét nghiệm · XN360`), dùng thanh đầu trang rút gọn có nút CTA `Mở công cụ` (`#xacnhan`), **không hiển thị email tài khoản**, cùng chia sẻ danh mục 29 văn bản và bộ lọc giống hệt `#vanban`.

### 2.2. Danh sách & Kiểm thử Trạng thái Bộ lọc (`SCR-023`/`SCR-024`)
- **Tổng số văn bản:** **`29 văn bản`** trên 1 trang duy nhất, sắp xếp cố định `Mới ban hành trước` (không phân trang, không đổi chiều sắp xếp).
- **Bộ lọc (`search` landmark):**
  - Ô tìm kiếm `searchbox "Tìm văn bản"`.
  - Combobox `Tình trạng hiệu lực` (5 tùy chọn): `Mọi tình trạng`, `Còn hiệu lực`, `Hết hiệu lực một phần`, `Hết hiệu lực`, `Chưa có hiệu lực`.
  - Bộ đếm động (`aria-live="polite"`): `29 văn bản`.
- **Trạng thái lọc đã quan sát (thuần đọc, đã đặt lại mặc định):** Chọn `Hết hiệu lực` → hiển thị ngay **`Tìm thấy 4 / 29 văn bản`** (`109/2016/NĐ-CP`, `54/2015/TT-BYT`, `25/2012/TT-BYT`, `35/2005/QĐ-BYT`); chọn lại `Mọi tình trạng` → khôi phục `29 văn bản`.
- **Trường mỗi mục:** Tiêu đề có liên kết (`/van-ban/<slug>`), số ký hiệu, cơ quan ban hành, ngày ban hành, huy hiệu hiệu lực, tóm tắt áp dụng.

### 2.3. Trang Chi tiết Văn bản đại diện (`SCR-025` — `33/2026/TT-BYT`)
- **9 trường metadata:** `SỐ, KÝ HIỆU`, `LOẠI VĂN BẢN`, `CƠ QUAN BAN HÀNH`, `NGÀY BAN HÀNH`, `NGÀY CÓ HIỆU LỰC`, `TÌNH TRẠNG`, `THAY THẾ / SỬA ĐỔI`, `CHỦ ĐỀ`, `NGUỒN CHÍNH THỨC` (liên kết ngoài cổng chính phủ — không bấm).
- **Nội dung:** Tóm tắt điều hành + lược trích cấu trúc theo chương (`Chương I`–`Chương VII`) + mục `Điểm cần lưu ý với phòng xét nghiệm` + ghi chú miễn trừ kiểm tra hiệu lực (`28/10/2026`).
- **Không có trên trang:** Không đăng toàn văn nguyên bản, không nút tải tệp nội bộ, không TOC riêng, không danh sách văn bản liên quan.

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Mật khẩu, mã PIN: Không xuất hiện.
- [x] `Cookie`, `Set-Cookie`, `Session ID`: Không thu thập.
- [x] `JWT`, `Authorization` header, `API key`, token: Không thu thập.
- [x] PII người dùng thật (email header, SĐT footer): Đã thay bằng `[REDACTED]`; không có PII bệnh nhân.
- [x] Không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
