# [EV-007] Quan sát trực quan `MOD-007` — Mô phỏng 3D (`#mophong`)

- **Mã bằng chứng:** `EV-007`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 3/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript, không `Console`, không `Network interception`)
- **Thời điểm ghi nhận:** `2026-11-27 03:06`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn của người dùng (`• Miễn phí`, email `[REDACTED]`; chưa gán `ROLE-XXX` độc lập)
- **Đối tượng liên quan:** `MOD-007`, `SCR-021`, `SCR-022`, `Q-001`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-007_mod007_mophong_3d.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Chưa có nguồn đối chiếu độc lập thứ 2 (giữ `OBSERVED`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#mophong` và `https://xn360.cloud/#mophong/tsh` (liên kết SEO `/mo-phong/<slug>`).
- **Phương pháp thu thập:** Bấm tab sidebar `Mô phỏng` (`#mophong`) và mở 1 bài mô phỏng đại diện (`TSH`); không bấm `Tự chạy`/`Làm lại`/phát video, không chạy JS.
- **Kiểm tra dữ liệu & PII:** Toàn bộ là kịch bản phản ứng xét nghiệm 3D học thuật — **0 PII bệnh nhân**. Email header, SĐT footer và mã tài khoản ngắn hiển thị trên bàn thí nghiệm 3D (`#[REDACTED]`) đã che `[REDACTED]`; không sao chép ảnh thô/recording vào kho dự án.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Danh mục Mô phỏng (`SCR-021` — `#mophong`)
- **Tiêu đề:** `Mô phỏng` — *"Phản ứng xét nghiệm dựng 3D: kéo mẫu và thuốc thử theo đúng thứ tự, nhìn phản ứng ở mức phân tử, rồi thấy vì sao kết quả có thể sai."*
- **Tổng số bài mô phỏng:** **`4`** (lưới ngang 4 cột, không có tìm kiếm/lọc/sắp xếp):
  1. `Anti-HCV` (`ECLIA · bắt cặp kháng nguyên kép`, `#mophong/anti-hcv`)
  2. `Calci toàn phần` (`Đo quang hóa sinh · tạo phức hai bước`, `#mophong/calci`)
  3. `FT4` (`ECLIA · cạnh tranh`, `#mophong/ft4`)
  4. `TSH` (`ECLIA · bắt cặp (sandwich)`, `#mophong/tsh`)
- **Khối dưới:** `Video giới thiệu phần Mô phỏng` (nút phát video chưa bấm).

### 2.2. Trình chạy Mô phỏng 3D đại diện (`SCR-022` — `#mophong/tsh`)
- **Điều hướng & Tiêu đề:** Nút `← Quay lại` (`/mo-phong`), tiêu đề `Mô phỏng TSH`, huy hiệu `ECLIA · nguyên lý bắt cặp (sandwich)`, mô tả cơ chế nhiễu biotin liều cao (TSH giảm giả vs FT4 tăng giả).
- **Thanh chọn kịch bản & điều khiển chạy:**
  - **4 kịch bản mẫu:** `TSH thấp` | `TSH bình thường` *(mặc định)* | `TSH cao` | `TSH bình thường + biotin liều cao`.
  - **2 thí nghiệm giả định lỗi (`Thí nghiệm giả định:`):** `TSH bình thường, bỏ bước rửa` | `TSH bình thường, bỏ ủ`.
  - **Nút điều khiển (không bấm):** `▶ Tự chạy` | `↺ Làm lại`.
- **Khung hiển thị 3D chia đôi (Split-Screen):**
  - *Cơ chế render WebGL/Three.js, xoay/zoom camera bên trong canvas: **`UNKNOWN` (giới hạn cấm JS)**.*
  - **Khung trái (`Bàn thí nghiệm 3D`):** Huy hiệu `Bước 1/8 · Cho mẫu, R1 và R2`, dấu nhận diện tài khoản `XN360.cloud · Mô phỏng xét nghiệm · #[REDACTED]`, vùng `Cốc phản ứng` & `Buồng đo`, thanh dock 6 nút kéo-thả/chọn (`Mẫu`, `R1 Ab~biotin`, `R2 Ab~Ru`, `M Vi hạt`, `DD Rửa`, `Cốc → buồng đo`).
  - **Khung phải (`Kính phóng đại · trong cốc phản ứng`):** Canvas cận cảnh phân tử, thanh đo cường độ phát quang dọc `Ánh sáng`, thông báo trạng thái trống, chú giải màu 5 thành phần (`Kháng thể kháng TSH`, `Ruthenium`, `Biotin`, `TSH của mẫu`, `Streptavidin trên vi hạt`).
- **Thanh tiến trình 8 bước:** `1. Cho mẫu, R1 và R2` → `2. Ủ lần 1` → `3. Thêm M` → `4. Ủ lần 2` → `5. Sang buồng đo` → `6. Rửa` → `7. Cấp điện áp` → `8. Đọc kết quả` + hộp hướng dẫn động (`aria-live="polite"`).
- **3 thẻ tài liệu chuyên môn bên dưới:** `Các bước phản ứng` (kèm phương trình phản ứng 8 bước), `Thông số theo tài liệu` (10 dòng thông số kỹ thuật tờ hướng dẫn thuốc thử: thể tích mẫu 30 µL, thời gian 18 phút, ngưỡng nhiễu biotin, hook effect, khoảng đo, khoảng tham chiếu), `Lưu ý và nguồn` (miễn trừ & trích dẫn khoa học).

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Mật khẩu, mã PIN: Không xuất hiện.
- [x] `Cookie`, `Set-Cookie`, `Session ID`: Không thu thập.
- [x] `JWT`, `Authorization` header, `API key`, token: Không thu thập.
- [x] PII người dùng thật (email header, SĐT footer, mã tài khoản 3D `#[REDACTED]`): Đã thay bằng `[REDACTED]`; không có PII bệnh nhân.
- [x] Không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
