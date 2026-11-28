# [EV-003] Quan sát trực quan `MOD-003` — Phần mềm nội kiểm (`#qc` / IQC · Nội kiểm)

- **Mã bằng chứng:** `EV-003`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 1/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript, không `Console`, không `Network interception`, không bấm nút thay đổi trạng thái)
- **Thời điểm ghi nhận:** `2026-11-27 02:53`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn của người dùng (`• Miễn phí`, email `[REDACTED]`; chưa gán `ROLE-XXX` độc lập)
- **Đối tượng liên quan:** `MOD-003`, `SCR-004`–`SCR-008`, `Q-001`, `Q-014`, `Q-015`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-003_mod003_qc_overview.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Chưa có nguồn đối chiếu độc lập thứ 2 (giữ `OBSERVED`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#qc` (`PRODUCTION`; cả 5 bước nội kiểm đều giữ nguyên hash `#qc`).
- **Phương pháp thu thập:** Bấm tab sidebar `Nội kiểm` (`#qc`) và duyệt tuần tự 5 bước chỉ xem trên `Lab mẫu (dữ liệu ví dụ, chỉ xem)`, sau đó trả lại bước mặc định (Bước 4); không thực thi JavaScript, không bấm `+ Thêm Lab`, `+ Tạo Lab của tôi`, `Thiết lập / sửa`, `Tính` hay tải tệp.
- **Kiểm tra dữ liệu & PII (`Q-014`):**
  - Biểu ngữ xác nhận chế độ chỉ xem dữ liệu ví dụ: *"Lab mẫu, chỉ để xem. Dữ liệu ví dụ: 3 xét nghiệm trên 2 máy, 2 lô mẫu QC, khoảng 5 tháng kết quả, có cài sẵn vài lỗi để thấy cách đánh giá; tạo lại mỗi ngày."*
  - **PII bệnh nhân / tên Lab thật:** KHÔNG có. Email header và SĐT footer đã `[REDACTED]`; không sao chép ảnh thô/recording vào kho dự án.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Khung điều khiển trên & Thanh quy trình 5 bước (`CLSI C24 Ed4 · Westgard`)
- **Tiêu đề:** Huy hiệu `CLSI C24 Ed4 · Westgard`, tiêu đề `IQC · Nội kiểm`.
- **Thanh chọn Lab:** Combobox `Lab` (`Lab mẫu (dữ liệu ví dụ, chỉ xem)`) + nút `+ Thêm Lab` *(không bấm)*.
- **Trợ giúp & CTA:** Mục gập `▸ Hướng dẫn chuẩn bị mẫu và vận hành nội kiểm` (`5 bước, theo CLSI C24` — đang đóng), nút `Video hướng dẫn`, biểu ngữ `Lab mẫu` + nút `+ Tạo Lab của tôi để nhập số liệu` *(không bấm)*.
- **Thanh điều hướng 5 bước (`navigation "Các bước nội kiểm"`):** `1 Danh mục` → `2 Khoảng kiểm soát` → `3 Nhập kết quả` → `4 Biểu đồ & đánh giá` *(mặc định khi vào)* → `5 Tổng hợp`.

### 2.2. Chi tiết 5 màn hình con (`SCR-004`–`SCR-008`)

#### `SCR-004` — Bước 1: `1 Danh mục`
- **Menu con bên trái (`navigation "Danh mục"`):** 5 danh mục kèm bộ đếm: `Xét nghiệm` (`3`, mở mặc định), `Thiết bị` (`2`), `Phương pháp` (`3`), `Mẫu QC & lô` (`1`), `Chuỗi` (`6`). *(Chi tiết cột của 4 mục con chưa mở: `UNKNOWN` ở lần duyệt Lô 1.)*
- **Bảng `Xét nghiệm và yêu cầu chất lượng` (6 cột):** `XÉT NGHIỆM` | `ĐƠN VỊ` | `TEA %` | `BIAS CHO PHÉP %` | `CV CHO PHÉP %` | `GHI CHÚ` (dữ liệu ví dụ: `Glucose` `8%/3%/3%`, `Cholesterol` `10%/4%/3%`, `ALT` `15%/6%/5%`).
- **Liên kết tải tham khảo (không bấm):** `Tải file tham khảo yêu cầu chất lượng (TEa)` (`Excel, 40 KB`, route `/tai/tea`).

#### `SCR-005` — Bước 2: `2 Khoảng kiểm soát`
- **Bộ lọc:** `Mẫu QC`, `Lô` (kèm HSD), `Thiết bị` (`Tất cả` hoặc từng máy).
- **Quy tắc hiển thị:** *"Khoảng đang áp dụng hôm nay; khoảng = TB ± 2 SD"*.
- **Bảng `Khoảng kiểm soát` (9 cột + hành động):** `CHUỖI` (xét nghiệm · thiết bị · phương pháp + số kết quả của lô) | `MỨC` (`Mức 1`/`Mức 2`) | `TV` | `NSX: TB (KHOẢNG)` | `TB` | `SD` | `CV %` | `TB ± 2 SD` | `ÁP DỤNG TỪ` (ngày + nhãn `Lô mới`) + nút `Thiết lập / sửa` *(không bấm; modal bên trong `UNKNOWN`)*.

#### `SCR-006` — Bước 3: `3 Nhập kết quả`
- **Bộ lọc:** `Ngày chạy` (Date picker), `Lần chạy trong ngày` (`1`, `2`, `3`), `Thiết bị`, `Mẫu QC`; chọn `Lô` ngay trên thẻ nhập.
- **Bảng nhập liệu (5 cột, ở chế độ chỉ đọc trên Lab mẫu):** `CHUỖI` | `MỨC 1` | `ĐÁNH GIÁ` (SDI + nhãn quy tắc Westgard tức thời) | `MỨC 2` | `ĐÁNH GIÁ`.
- **Thanh tổng kết phiên chạy:** Tổng số kết quả, số vi phạm, số cảnh báo `1_2s` và hướng dẫn xử trí nghiệp vụ (*"không trả kết quả bệnh nhân, tìm và khắc phục nguyên nhân, đánh giá lại kết quả bệnh nhân từ lần QC đạt gần nhất. Ghi chú khắc phục ở bước 4."*).

#### `SCR-007` — Bước 4: `4 Biểu đồ & đánh giá` *(mặc định)*
- **Danh sách xét nghiệm bên trái (`navigation "Xét nghiệm"`):** Kèm huy hiệu số vi phạm (`Glucose` `10`, `Cholesterol` `15`, `ALT` `21`).
- **Bộ lọc:** `Thời gian` (`1`/`3`/`6`/`12 tháng gần nhất`, `Tự chọn`), chọn nhiều `Chuỗi` (màu nhận diện + bộ đếm vi phạm), chọn `Mức QC hiển thị` (`● Mức 1`, `■ Mức 2`).
- **Biểu đồ `Biểu đồ SDI` (Levey-Jennings chuẩn hóa SDI):** Trục tung `-4` đến `+4` SD kèm các dải màu/đường tham chiếu `0`, `±1`, `±2`, `±3`, `±4`; trục hoành thời gian; vạch đứng đỏ đứt nét đánh dấu đổi lô (`Lô B2402`); công thức hiển thị trực tiếp: **`SDI = (kết quả − TB)/SD`** theo khoảng kiểm soát áp dụng ngày đó. *(Modal chi tiết khi bấm điểm trên biểu đồ chưa mở: `UNKNOWN`.)*
- **Bảng `Kết quả vi phạm quy tắc` (8 cột):** `NGÀY` | `LẦN` | `CHUỖI` | `MỨC` | `KẾT QUẢ` | `SDI` | `QUY TẮC` | `GHI CHÚ KHẮC PHỤC · THỐNG KÊ` + checkbox `hiện cả cảnh báo 1_2s` *(không bấm)*.
- **Nhãn quy tắc Westgard quan sát được:** Cảnh báo vàng `1_2s`; từ chối đỏ `1_3s`, `2_2s`, `R_4s`, `4_1s`, `10_x`.

#### `SCR-008` — Bước 5: `5 Tổng hợp`
- **Bộ lọc:** `Khoảng thời gian` (24 tháng gần nhất + `Tự chọn…`) + nút `Tính` *(không bấm để giữ nguyên tắc không gửi kích hoạt tính toán)*.
- **Mô tả chức năng hiển thị:** Tính `TB, SD, CV, bias, TE, Sigma` theo từng chuỗi, so sánh yêu cầu chất lượng, gợi ý quy tắc Westgard và tần suất QC theo Sigma (khuyến nghị CLSI C24 dùng dữ liệu dài hạn).
- **Bố cục bảng/biểu đồ kết quả sau khi bấm `Tính`:** `UNKNOWN` *(do giới hạn `READ_ONLY` không bấm nút thực thi)*.

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Đã kiểm tra và thay thế mật khẩu, mã PIN bằng `[REDACTED]` (không xuất hiện).
- [x] Đã kiểm tra và thay thế `Cookie`, `Set-Cookie`, `Session ID` bằng `[REDACTED]` (không thu thập).
- [x] Đã kiểm tra và thay thế `JWT`, `Authorization` header, `API key`, token xác thực bằng `[REDACTED]` (không thu thập).
- [x] Đã kiểm tra và thay thế PII người dùng thật (email header, SĐT footer) bằng `[REDACTED]`; xác nhận dữ liệu trên `#qc` là `Lab mẫu` chỉ xem tích hợp sẵn, không chứa PII bệnh nhân.
- [x] Đã kiểm tra không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
