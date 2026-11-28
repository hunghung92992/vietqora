# [EV-005] Quan sát trực quan `MOD-005` — Tiêu bản (`#tieuban`)

- **Mã bằng chứng:** `EV-005`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 2/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript, không `Console`, không `Network interception`)
- **Thời điểm ghi nhận:** `2026-11-27 03:00`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn của người dùng (`• Miễn phí`, email `[REDACTED]`; chưa gán `ROLE-XXX` độc lập)
- **Đối tượng liên quan:** `MOD-005`, `SCR-015`–`SCR-017`, `Q-001`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-005_mod005_tieuban.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Chưa có nguồn đối chiếu độc lập thứ 2 (giữ `OBSERVED`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#tieuban` và `https://xn360.cloud/#tieuban/huyet-hoc/bach-cau-trung-tinh` (liên kết SEO sạch tương ứng `/tieu-ban/<nganh>/<slug>`).
- **Phương pháp thu thập:** Bấm tab sidebar `Tiêu bản` (`#tieuban`) và mở 1 nhóm tiêu bản đại diện (`Bạch cầu trung tính`), thử bật/xem hộp phóng to ảnh thuần `READ_ONLY`; không chạy JS.
- **Kiểm tra dữ liệu & PII:** Hình ảnh từ bộ dữ liệu học thuật mã mở `CC BY 4.0` (Matek et al., TCIA 2021; Acevedo et al., 2020) — **0 PII bệnh nhân**. Email header và SĐT footer đã `[REDACTED]`; không sao chép ảnh thô/recording vào kho dự án.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Tổng quan & Điều hướng Chuyên ngành (`SCR-015` — `#tieuban`)
- **Tổng số tiêu bản trên toàn phân hệ:** **`730` tiêu bản** chia qua 4 chuyên ngành + 1 chế độ luyện đọc:
  1. `Huyết học` (`234` tiêu bản, `20` đối tượng đích — mở mặc định)
  2. `Vi khuẩn` (`164` tiêu bản — *chưa mở ở Lô 2*)
  3. `Cặn nước tiểu` (`93` tiêu bản — *chưa mở ở Lô 2*)
  4. `Kí sinh trùng` (`239` tiêu bản — *chưa mở ở Lô 2*)
  5. `Luyện đọc tế bào` (`/tieu-ban/luyen-doc` — *chưa mở ở Lô 2*)
- **Bộ đếm sử dụng:** `173 lượt tham khảo · 6 lượt luyện đọc` (tăng lên `174` khi mở 1 đối tượng tiêu bản).
- **Tìm kiếm / Sắp xếp:** Không có thanh tìm kiếm hay sắp xếp; điều hướng bằng thanh chuyên ngành phía trên + danh mục phân nhóm bên trái.
- **Bố cục 2 cột (`Huyết học`):**
  - Cột trái (`navigation "Đối tượng đích"`): 4 nhóm (`DÒNG BẠCH CẦU` 11 mục, `DÒNG HỒNG CẦU` 2 mục, `TIỂU CẦU` 1 mục, `TẾ BÀO NON, TẾ BÀO BẤT THƯỜNG` 6 mục).
  - Cột phải: Lưới thẻ 5 cột (20 thẻ); mỗi thẻ có ảnh đại diện (`/tb/<hash>-<slug>.jpg`), tên đối tượng và số tiêu bản.

### 2.2. Màn hình Chi tiết Tiêu bản đại diện (`SCR-016` — `#tieuban/huyet-hoc/bach-cau-trung-tinh`)
- **Cột trái cố định:** Danh sách `Đối tượng đích` đánh dấu mục đang xem.
- **Thẻ 1 — Mô tả hình thái học lâm sàng:**
  - Tiêu đề (`h1`): `Bạch cầu trung tính` | Huy hiệu: `Huyết học · 15 tiêu bản` | `Tên khác`.
  - Các tiểu mục: `Đặc điểm nhận dạng`, `Dễ nhầm với` (chẩn đoán phân biệt), `Căn cứ` (giáo trình & nguồn dữ liệu CC BY 4.0).
- **Thẻ 2 — Thư viện `Tiêu bản tham khảo`:**
  - Checkbox bật/tắt mũi tên chú thích: `[x] Hiện mũi tên` (mũi tên vàng chỉ trực tiếp vào tế bào đích trên từng ảnh).
  - Lưới 3 cột ảnh tiêu bản: mỗi thẻ gồm ảnh bấm được (`Bấm để phóng to`), metadata bệnh phẩm/phương pháp nhuộm/vật kính (ví dụ `Tủy xương · May-Grünwald-Giemsa/Pappenheim · vật kính 40× dầu`), ghi chú nhãn dữ liệu, trích dẫn nguồn & giấy phép (`CC BY 4.0`, `TCIA`).
  - **Hành vi phóng to (Lightbox):** Bấm ảnh mở khung phóng to độ phân giải cao kèm chú thích, đóng bằng bấm nền ngoài; không có thanh công cụ zoom/pan đa cấp trong cây trợ năng (*chi tiết CSS/canvas zoom: `UNKNOWN` do cấm JS*).

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Mật khẩu, mã PIN: Không xuất hiện.
- [x] `Cookie`, `Set-Cookie`, `Session ID`: Không thu thập.
- [x] `JWT`, `Authorization` header, `API key`, token: Không thu thập.
- [x] PII người dùng thật (email header, SĐT footer): Đã thay bằng `[REDACTED]`; không có PII bệnh nhân.
- [x] Không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
