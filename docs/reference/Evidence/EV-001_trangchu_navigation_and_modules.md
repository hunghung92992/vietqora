# [EV-001] Quan sát trực quan Trang chủ, Thanh điều hướng và Danh mục Phân hệ XN360 (`#trangchu`)

- **Mã bằng chứng:** `EV-001`
- **Phiên khảo sát:** `RL-012` (`AUTO-001`)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent (không thực thi JavaScript, không `Console`, không `Network interception`, không bấm nút/gửi biểu mẫu)
- **Thời điểm ghi nhận:** `2026-11-27 02:41`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Tài khoản đã đăng nhập sẵn của người dùng trên `https://xn360.cloud/` *(hiển thị nhãn gói `• Miễn phí`; email tài khoản đã `[REDACTED]`; chưa gán mã `ROLE-XXX` độc lập)*
- **Đối tượng liên quan:** `MOD-001`–`MOD-010`, `SCR-001`, `SCR-002`, `Q-001`, `Q-006`, `Q-012`, `Q-014`
- **Nhãn tri thức:** `OBSERVED`
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-001_trangchu_navigation_and_modules.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Chưa có nguồn đối chiếu độc lập thứ 2 (giữ `OBSERVED`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/#trangchu` (`PRODUCTION` theo xác nhận người dùng; không chứa tham số nhạy cảm).
- **Phương pháp thu thập:** Thuần `READ_ONLY` trực quan (không gọi `EvaluateScript`, `ExecuteScript`, `Console`, `Network interception`; không thực hiện click, cuộn gây side effect hay gửi request ghi dữ liệu; tab đã mở sẵn ở trạng thái đăng nhập).
- **Trạng thái phiên & xác thực quan sát được:**
  - Người dùng đã tự đăng nhập sẵn vào Trang chủ (`#trangchu`), hiển thị trạng thái đồng bộ `Đã lưu`, nhãn gói `• Miễn phí` và các nút tài khoản `Đổi mật khẩu`, `Đăng xuất` (không tương tác).
  - Không gặp lỗi HTTP (`401`/`403`/`429`/`5xx`) hay cổng `CAPTCHA`/`2FA`.
  - Trang đăng nhập (`SCR-002`) chưa quan sát trực tiếp do phiên đang đăng nhập (không bấm `Đăng xuất` để bảo toàn phiên người dùng).
- **Lưu ý bảo mật tệp ảnh chụp thô:** Ảnh chụp viewport và full-page do `browser` subagent tạo ra nằm **ngoài kho dự án** và có chứa email tài khoản đăng nhập ở góc trên phải + hình ảnh số điện thoại liên hệ ở footer, do đó **KHÔNG sao chép ảnh thô hay bản ghi phiên (recording) vào `E:\XN360-Rebuild\11_Evidence\`** theo đúng `MASTER_PROMPT.md` Mục 3.8 và Mục 8.3.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Nhận diện trang & Thanh tiêu đề trên (`Sticky Top Header Bar`)
- **Tiêu đề trang (`title`):** `XN360.cloud Công cụ tham khảo ngành xét nghiệm miễn phí`
- **Nhận diện thương hiệu bên trái:** Logo vòng tròn chữ lồng `XN`, tên `XN360.cloud` *(accessibility heading: `· Xác nhận phương pháp xét nghiệm`)*, khẩu hiệu `Nâng tầm xét nghiệm Việt`.
- **Cụm điều khiển bên phải:**
  - Trạng thái lưu: `Đã lưu`
  - Email tài khoản đăng nhập: `[REDACTED]`
  - Nhãn gói tài khoản: `• Miễn phí`
  - Các nút: `Góp ý / Hỏi đáp`, `Đổi mật khẩu`, `Đăng xuất` *(chưa kích hoạt)*.
- **Thông tin phiên bản phần mềm hiển thị trên trang:** Không hiển thị (`UNKNOWN`).

### 2.2. Thanh điều hướng dọc bên trái (`navigation`: "Các phần của XN360.cloud" — 10 mục)
| # | Nhãn hiển thị trên Sidebar | Nhãn đầy đủ (`Accessible Label`) | Route / Đường dẫn quan sát được | Mã phân hệ ánh xạ |
| ---: | --- | --- | --- | --- |
| 1 | **Trang chủ** *(đang chọn)* | `Trang chủ` | `#trangchu` | `MOD-001` |
| 2 | **Xác nhận** | `Phần mềm xác nhận phương pháp` | `#xacnhan` | `MOD-002` |
| 3 | **Nội kiểm** | `Phần mềm nội kiểm` | `#qc` | `MOD-003` |
| 4 | **ISO 15189** | `Hệ thống ISO 15189` | `#tailieu` | `MOD-004` |
| 5 | **Tiêu bản** | `Tiêu bản` | `#tieuban` | `MOD-005` |
| 6 | **Thư viện** | `Thư viện xét nghiệm` | `#xetnghiem` | `MOD-006` |
| 7 | **Mô phỏng** | `Mô phỏng` | `#mophong` | `MOD-007` |
| 8 | **Văn bản** | `Văn bản` | `#vanban` | `MOD-008` |
| 9 | **Tin tức** | `Tin & sự kiện` | `/tin` | `MOD-009` |
| 10 | **Bài viết** | `Bài viết` | `/bai-viet` | `MOD-010` |

### 2.3. Khu vực nội dung chính (`main` trên `#trangchu`)
1. **Thanh tiếp tục làm việc (Resume Work Strip):**
   - Hiển thị: `Tiếp tục làm việc: Hồ sơ 1 · mục 1 “Xác nhận độ chụm & độ đúng”` kèm nút `Mở →` *(không bấm mở trong Vòng 1; cho thấy tài khoản có hồ sơ xác nhận phương pháp đã lưu)*.
2. **Khối Hero & 7 Thẻ Phân hệ Cốt lõi (Bento Grid):**
   - Tiêu đề: `Công cụ tham khảo ngành Xét nghiệm miễn phí`
   - Mô tả: `Tra cứu xét nghiệm, tiêu bản, mô phỏng 3D, tài liệu và văn bản quy định, cùng hai phần mềm xác nhận phương pháp và nội kiểm cho phòng xét nghiệm.`
   - **Thẻ nổi bật nền tối (trái, 2 hàng):** **Mô phỏng 3D** (`3D TƯƠNG TÁC`, CTA `Xem phản ứng →`, `#mophong`) — *"Phản ứng xét nghiệm dựng 3D từng bước theo tờ hướng dẫn thuốc thử"*.
   - **Lưới 2×2 bên phải:**
     - **Thư viện xét nghiệm** (`#xetnghiem`) — *"Nguyên lý, khoảng tham chiếu, ý nghĩa của các xét nghiệm"*
     - **Tiêu bản** (`#tieuban`) — *"Hình ảnh tiêu bản huyết học, cặn nước tiểu kèm mũi tên chỉ đối tượng"*
     - **Hệ thống ISO 15189** (`#tailieu`) — *"Bộ tài liệu theo ISO 15189:2022, có đối chiếu tiêu chí 2429"*
     - **Văn bản** (`#vanban`) — *"Văn bản quy định về xét nghiệm, kèm tình trạng hiệu lực"*
   - **Hàng 2 cột phần mềm phía dưới:**
     - **Phần mềm xác nhận phương pháp** (`#xacnhan`) — *"8 mục theo CLSI: độ chụm, độ đúng, tuyến tính, LoB/LoD/LoQ, so sánh phương pháp"*
     - **Phần mềm nội kiểm** (`#qc`) — *"Levey-Jennings, quy tắc Westgard, Sigma theo từng Lab"*
3. **Hàng Feed 2 cột (Hàng 1):**
   - **Văn bản mới** (liên kết `Tất cả văn bản →` `/van-ban`): Danh sách cuộn 6 văn bản pháp quy (`33/2026/TT-BYT`, `25/2026/TT-BYT`, `1954/QĐ-BYT`, `15/2026/TT-BYT`, `165/2026/NĐ-CP`, `90/2026/NĐ-CP`) kèm cơ quan ban hành, ngày ban hành, nhãn `Còn hiệu lực`, tóm tắt; URL chi tiết dạng `/van-ban/<slug>`.
   - **Bài viết mới** (liên kết `Tất cả bài viết →` `/bai-viet`): Danh sách cuộn 6 bài viết chuyên môn QMS/xét nghiệm kèm ngày đăng, chuyên mục, thời lượng đọc, lượt xem, đoạn trích; URL chi tiết dạng `/bai-viet/<slug>`.
4. **Hàng Feed 2 cột (Hàng 2):**
   - **Liên kết:** 5 nhóm liên kết ngoài (`CƠ QUAN QUẢN LÝ`: Bộ Y tế, Cục QL KCB; `NGOẠI KIỂM`: QCC ĐH Y Hà Nội, QCC ĐH Y Dược TPHCM; `CÔNG NHẬN & TIÊU CHUẨN`: BoA, TCVN, AOSC; `VĂN BẢN PHÁP LUẬT`: VBPL, Chính phủ; `QUỐC TẾ`: CLSI, IFCC, EFLM Biological Variation Database, Westgard QC, WHO Biosafety Manual 4th ed.).
   - **Tin tức & sự kiện** (liên kết `Tin & sự kiện →` `/tin`): 2 mục con `TIN MỚI` (`Chưa có tin nào.`) và `SỰ KIỆN SẮP TỚI` (`Chưa có sự kiện sắp tới.`).
5. **Khối Video giới thiệu (`Video giới thiệu XN360`):**
   - Ảnh poster có thể phát (`Phát video: Video giới thiệu XN360.cloud`, không bấm phát), minh họa biểu đồ mẫu SDI Glucose & cảnh báo vi phạm quy tắc Westgard.

### 2.4. Chân trang (`Footer / contentinfo`)
- Biểu ngữ đào tạo: `Training 1-1 theo nhu cầu về Quản lý chất lượng xét nghiệm` kèm hình ảnh số điện thoại liên hệ `[REDACTED]`.
- Liên kết pháp lý: `Điều khoản sử dụng` (`https://xn360.cloud/dieu-khoan#dieu-khoan`) · `Chính sách dữ liệu` (`https://xn360.cloud/dieu-khoan#du-lieu`).
- Mạng xã hội: YouTube (`XN360 trên YouTube`), Facebook (`XN360 trên Facebook`).
- Bản quyền: `© 2026 XN360. All rights reserved.`

### 2.5. Ghi nhận bố cục & phong cách UI sơ bộ (`AS-IS`)
- Giao diện SaaS y tế/xét nghiệm nền sáng (gradient xanh xám nhạt), thẻ nội dung trắng bo góc có đổ bóng nhẹ, thanh header mờ (frosted), tông màu nhấn xanh navy đậm và xanh ngọc/cyan; riêng thẻ `Mô phỏng 3D` dùng nền xanh navy đậm nổi bật.
- Kết cấu 4 vùng: Sticky Top Header Bar + Fixed Left Vertical Icon Sidebar + Centered Main Card Stack + Bottom Footer.
- Mô hình định tuyến lai: SPA hash-routing (`#trangchu`, `#xacnhan`, `#qc`, `#tailieu`, `#tieuban`, `#xetnghiem`, `#mophong`, `#vanban`) kết hợp đường dẫn tĩnh (`/van-ban`, `/bai-viet`, `/tin`, `/dieu-khoan`).

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Đã kiểm tra và thay thế mật khẩu, mã PIN bằng `[REDACTED]` (xác nhận không xuất hiện trên màn hình).
- [x] Đã kiểm tra và thay thế `Cookie`, `Set-Cookie`, `Session ID` bằng `[REDACTED]` (xác nhận không thu thập/không xuất hiện).
- [x] Đã kiểm tra và thay thế `JWT`, `Authorization` header, `API key`, token xác thực bằng `[REDACTED]` (xác nhận không thu thập/không xuất hiện).
- [x] Đã kiểm tra và thay thế PII người dùng thật (email tài khoản đăng nhập ở thanh header và số điện thoại liên hệ ở footer) bằng `[REDACTED]`; xác nhận không có dữ liệu bệnh nhân thật/hồ sơ lâm sàng trên màn hình `#trangchu`.
- [x] Đã kiểm tra URL/trích đoạn không để lộ bí mật hệ thống hoặc dữ liệu người dùng khác; **không** sao chép ảnh chụp màn hình thô chứa email tài khoản hoặc bản ghi phiên vào kho tài liệu.
