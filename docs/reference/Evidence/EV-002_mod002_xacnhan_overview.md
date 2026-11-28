# [EV-002] Quan sát trực quan `MOD-002` — Phần mềm xác nhận phương pháp (`#xacnhan`)

- **Mã bằng chứng:** `EV-002`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 1/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript, không `Console`, không `Network interception`, không bấm nút thay đổi trạng thái)
- **Thời điểm ghi nhận:** `2026-11-27 02:53`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn của người dùng (`• Miễn phí`, email `[REDACTED]`; chưa gán `ROLE-XXX` độc lập)
- **Đối tượng liên quan:** `MOD-002`, `SCR-003`, `FEAT-001`–`FEAT-008`, `Q-001`, `Q-014`, `Q-015`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-002_mod002_xacnhan_overview.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Chưa có nguồn đối chiếu độc lập thứ 2 (giữ `OBSERVED`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#xacnhan` (`PRODUCTION`, không có tham số nhạy cảm).
- **Phương pháp thu thập:** Bấm tab thanh điều hướng trái `Xác nhận` (`#xacnhan`) thuần `READ_ONLY`, quan sát trực quan và Accessibility Tree, không chạy JavaScript, không bấm nút tạo/sửa/xóa/lưu/chốt/tính.
- **Kiểm tra dữ liệu & PII (`Q-014`):**
  - Khi mở `#xacnhan`, hệ thống tự động tải `Hồ sơ 1` (`1/6 hồ sơ`) tại Mục 1 (`CLSI EP15-A3`).
  - Biểu ngữ trên màn hình xác nhận đây là **dữ liệu ví dụ tích hợp sẵn**: *"Dữ liệu ví dụ. Đây là số liệu minh họa (Glucose, 3 mức QC), không phải kết quả của phòng xét nghiệm. Nhấn 'Xóa trắng' rồi nhập hoặc dán dữ liệu của bạn."* (Metadata mẫu: `Glucose`, `mmol/L`, `Máy hóa sinh A`, `RG-2409`).
  - **PII bệnh nhân / tên Lab thật / thông tin nhạy cảm nghiệp vụ:** KHÔNG có.
  - **PII khung ứng dụng cố định (Header/Footer):** Email tài khoản đăng nhập ở header và hình ảnh số điện thoại ở footer đã được che `[REDACTED]`; **không sao chép ảnh chụp thô hay bản ghi phiên vào kho tài liệu**.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Thanh quản lý Hồ sơ (`Dossier Switcher Bar`)
- Nhãn `HỒ SƠ` + combobox chọn hồ sơ (`Hồ sơ 1`).
- Hạn mức gói hiện tại: `1/6 hồ sơ` *(cho thấy gói `Miễn phí` hiển thị giới hạn tối đa 6 hồ sơ)*.
- Các nút hành động (nhóm C/D — **KHÔNG bấm**): `+ Hồ sơ mới`, `Đổi tên`, `Chốt hồ sơ`, `Kiểm tra mã`.

### 2.2. Hệ thống 8 Mục Xác nhận theo chuẩn CLSI (`navigation "Các mục xác nhận"`)
Trình bày dạng lưới 2 hàng thẻ (6 thẻ hàng 1, 2 thẻ hàng 2):
1. **`1` — Xác nhận độ chụm & độ đúng** (`CLSI EP15-A3`) — *(Mục đang mở, quan sát chi tiết bên dưới)*
2. **`2` — Ước tính độ không đảm bảo đo (MU)** (`ISO/TS 20914`, `CLSI EP29-A`) — *Chi tiết bên trong: `UNKNOWN` (chưa bấm chuyển tab để tránh ghi đè trạng thái `Tiếp tục làm việc`)*
3. **`3` — Xác nhận khoảng tuyến tính** (`CLSI EP06 Ed2`) — *Chi tiết bên trong: `UNKNOWN`*
4. **`4` — Xác nhận khoảng tham chiếu** (`CLSI EP28-A3c`) — *Chi tiết bên trong: `UNKNOWN`*
5. **`5` — Xác nhận LoB – LoD – LoQ** (`CLSI EP17-A2`) — *Chi tiết bên trong: `UNKNOWN`*
6. **`6` — Xác nhận xét nghiệm định tính** (`CLSI EP12 Ed3`) — *Chi tiết bên trong: `UNKNOWN`*
7. **`7` — So sánh phương pháp đo** (`CLSI EP09 Ed3`) — *Chi tiết bên trong: `UNKNOWN`*
8. **`8` — Đánh giá thay đổi lô thuốc thử** (`CLSI EP26 Ed2`, `CLSI EP31-A-IR`) — *Chi tiết bên trong: `UNKNOWN`*

### 2.3. Chi tiết Màn hình `SCR-003` — Mục 1 `CLSI EP15-A3` (`Xác nhận độ chụm & độ đúng`)
- **Thanh tiêu đề & Trợ giúp:**
  - Huy hiệu `CLSI EP15-A3`, tiêu đề `Xác nhận độ chụm & độ đúng`.
  - Nút tiện ích (không bấm): `Nạp dữ liệu ví dụ`, `Xóa trắng`, `Video hướng dẫn`.
  - Mục gập `▸ Hướng dẫn chuẩn bị mẫu` *(đang đóng; nội dung chi tiết `UNKNOWN`)*.
- **Thẻ 1 — `Thông tin đợt xác nhận`:**
  - Trường văn bản: `Xét nghiệm`, `Đơn vị`, `Thiết bị / hệ thống`, `Lô thuốc thử`.
  - Trường số/chọn: `Số ngày (k)` (`2`–`20`, mẫu `5`), `Số lần lặp/ngày (n)` (`2`–`20`, mẫu `5`), `Mức ý nghĩa α` (`0,05` | `0,01` | `0,10`), `Số chữ số thập phân` (`0`–`5`, mẫu `2`), `Số mẫu trong nghiên cứu (Nsample)` (`1`–`20`; để trống tự lấy theo số mức có dữ liệu).
- **Thẻ 2 — `Tổng hợp kết quả` (Bảng đa mức):**
  - 9 cột: `MỨC` | `N` | `TRUNG BÌNH (MMOL/L)` | `CV LẶP LẠI` | `CV TÁI LẶP` | `BIAS` | `LẶP LẠI` | `TÁI LẶP` | `ĐỘ ĐÚNG`.
  - Nhãn trạng thái quan sát: `Đạt`, `Đạt (≤ UVL)`, `Đạt (bias chấp nhận)`.
  - Thanh chuyển mức: `QC mức 1`, `QC mức 2`, `QC mức 3`, `+ Thêm mức` *(không bấm)*.
- **Vùng chi tiết 2 cột cho mức đang chọn (`QC mức 1`):**
  - **Cột trái (Nhập liệu & ANOVA):**
    - `Tên mức / mẫu` + nút `Xóa mức này` *(không bấm)*.
    - Lưới ma trận `Kết quả đo (mmol/L)`: `NGÀY 1`..`NGÀY 5` × `LẦN 1`..`LẦN 5` + hàng tính `TB NGÀY`; hỗ trợ dán khối từ Excel (`5×5` hoặc 1 cột 25 giá trị) + nút `Đảo ngày ↔ lần lặp` *(không bấm)*.
    - `Công bố độ chụm của nhà sản xuất`: `Dạng công bố` (`CV (%)` | `SD`), `Độ lặp lại (repeatability)`, `Tái lặp (within-lab)`.
    - `Giá trị đích cho độ đúng`: `Giá trị đích (TV)`, `Kịch bản giá trị đích (EP15-A3 mục 3.3)` gồm 6 tùy chọn (`A · Mẫu chuẩn: U và hệ số phủ k`; `A · Mẫu chuẩn: U và độ phủ %`; `A · Mẫu chuẩn: giới hạn dưới/trên và độ phủ %`; `A · Mẫu chuẩn: u chuẩn`; `B/C · PT hoặc nhóm peer: SD và số PXN`; `D/E · Giá trị quy ước hoặc QC không có u (u = 0)`), `Sai lệch cho phép`, `Đơn vị sai lệch` (`%` | đơn vị đo).
    - `Bảng ANOVA`: 4 cột (`NGUỒN BIẾN THIÊN` | `DF` | `SS` | `MS`), 3 hàng (`Giữa ngày (MS₁)`, `Trong ngày (MS₂)`, `Tổng`).
  - **Cột phải (Kết quả tính toán & Biểu đồ):**
    - Thẻ KPI kết luận (`N = 25 · 5 ngày · Nsample = 3`): 3 ô kết luận (`ĐỘ LẶP LẠI: s_r ≤ σ`, `ĐỘ CHỤM TÁI LẶP: s_WL ≤ σ`, `ĐỘ ĐÚNG`), 4 chỉ số (`Trung bình`, `s_r lặp lại`, `s_b giữa ngày`, `s_WL tái lặp`), thông báo kiểm định ngoại lai `Grubbs` (`G = 2,141 ≤ 3,135`).
    - `Biểu đồ kết quả theo ngày`: biểu đồ phân tán theo Ngày 1–5 với `Trung bình ngày`, `Trung bình chung`, `Giá trị đích` + vùng tô `khoảng xác nhận`, đường đứt đỏ `TV ± sai lệch cho phép`.
    - Bảng `Độ chụm so với công bố` (10 cột): `THÀNH PHẦN` | `SD` | `CV` | `DF` | `CÔNG BỐ SD` | `CÔNG BỐ CV` | `HỆ SỐ F` | `UVL SD` | `UVL CV` | `KẾT LUẬN` cho `Lặp lại (s_r)` và `Tái lặp (s_WL)`.
    - Thẻ `Độ đúng`: `Giá trị đích (TV)`, `Trung bình đo được`, `Bias`, `Bias %`, `Kịch bản`, `SE_x̄`, `SE_RM giá trị đích`, `SE_c kết hợp`, `df_c`, `Hệ số m`, `Khoảng xác nhận`.

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Đã kiểm tra và thay thế mật khẩu, mã PIN bằng `[REDACTED]` (không xuất hiện).
- [x] Đã kiểm tra và thay thế `Cookie`, `Set-Cookie`, `Session ID` bằng `[REDACTED]` (không thu thập).
- [x] Đã kiểm tra và thay thế `JWT`, `Authorization` header, `API key`, token xác thực bằng `[REDACTED]` (không thu thập).
- [x] Đã kiểm tra và thay thế PII người dùng thật (email header, SĐT footer) bằng `[REDACTED]`; xác nhận dữ liệu trên `#xacnhan` là bộ ví dụ `Glucose` tích hợp sẵn, không chứa PII bệnh nhân.
- [x] Đã kiểm tra không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
