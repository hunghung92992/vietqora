# [EV-011] Quan sát trực quan Trang Điều khoản Sử dụng & Chính sách Dữ liệu (`/dieu-khoan`) — Phát hiện Ranh giới Pháp lý/IP & Kỹ thuật

- **Mã bằng chứng:** `EV-011`
- **Phiên khảo sát:** `RL-013` (`AUTO-002` — Lô 3/3)
- **Nguồn bằng chứng:** Quan sát UI trực tiếp + cây trợ năng (Accessibility Tree) thuần `READ_ONLY` qua `browser` subagent trên trang công khai SSR `https://xn360.cloud/dieu-khoan` (không thực thi JavaScript)
- **Thời điểm ghi nhận:** `2026-11-27 03:06`
- **Người ghi nhận:** Antigravity (`Read-Only Browser Inspector` + Orchestration Engine)
- **Vai trò sử dụng khi quan sát (`ROLE-XXX`):** Công khai (trang SSR độc lập không hiển thị email tài khoản)
- **Đối tượng liên quan:** `SCR-029`, `Q-006`, `Q-007`, `Q-012`, `Q-016` *(mở mới — `[CONFLICT — CẦN XÁC MINH]`)*, `BACKUP_RESTORE_ASSESSMENT.md`
- **Nhãn tri thức:** `OBSERVED` *(kèm cờ `[CONFLICT — CẦN XÁC MINH]` về ranh giới điều khoản A.5/A.12 vs khai báo ủy quyền tại `Q-016`)*
- **Trạng thái vòng đời:** `ACTIVE`
- **Vị trí lưu trữ:** `11_Evidence/EV-011_dieu_khoan_va_chinh_sach_du_lieu.md` *(đã đăng ký tại `EVIDENCE_REGISTER.md`)*
- **Điểm đối chiếu độc lập (nếu nâng lên `VERIFIED`):** Tài liệu công bố chính thức trên website; chưa có xác nhận văn bản đối chiếu từ chủ sở hữu về ngoại lệ điều khoản A.5/A.12 (`Q-016`).

---

## 1. Ngữ cảnh thu thập
- **Môi trường & Mẫu URL (đã làm sạch):** `https://xn360.cloud/dieu-khoan` (`#dieu-khoan` & `#du-lieu`, `PRODUCTION`).
- **Phương pháp thu thập:** Mở liên kết chân trang `Điều khoản sử dụng` / `Chính sách dữ liệu` thuần `READ_ONLY`, đọc cả Phần A và Phần B, sau đó điều hướng quay lại `https://xn360.cloud/#trangchu`.
- **Kiểm tra dữ liệu & PII:** Trang công khai không hiển thị email tài khoản; số điện thoại liên hệ tại Mục B.11 và chân trang đã che `[REDACTED]`; **không sao chép ảnh thô/recording vào kho dự án**.

---

## 2. Nội dung quan sát (`AS-IS`, đã làm sạch)

### 2.1. Cấu trúc tài liệu pháp lý (`SCR-029`)
- **Tiêu đề trang:** `XN360.cloud · Điều khoản và dữ liệu`
- **Tiêu đề chính (`h1`):** `Điều khoản sử dụng và Chính sách dữ liệu`
- **Phiên bản & Hiệu lực:** **`Phiên bản 11 · có hiệu lực từ ngày 07/11/2026`**
- **Cấu trúc 2 phần:** `Phần A. Điều khoản sử dụng` (13 mục: A.1–A.13) và `Phần B. Chính sách bảo vệ dữ liệu cá nhân` (11 mục: B.1–B.11, viện dẫn Luật 91/2025/QH15 và Nghị định 356/2025/NĐ-CP).

### 2.2. Các công bố trọng yếu về Sản phẩm, Sao lưu & Kiến trúc Kỹ thuật
- **Tên miền cũ & Phạm vi sản phẩm (A.1–A.2):** `xn360.cloud` (trước đây `qc.xn360.cloud`), gồm 3 trụ cột phần mềm (`Xác nhận phương pháp` theo CLSI + ISO/TS 20914, `Nội kiểm IQC` theo CLSI C24 + Westgard + Sigma, `Hệ thống ISO 15189` theo ISO 15189:2022 / TCVN ISO 15189:2025 + AOSC SR-04; đề cập tính năng tài khoản/trả phí như tự đánh giá `PL-01`, theo dõi lộ trình, ghi chú từng tài liệu). Độc lập với CLSI/ISO/AOSC/Bộ Y tế.
- **Công bố Sao lưu (A.8 — ghi nhận phục vụ `BACKUP_RESTORE_ASSESSMENT.md`):** Nêu có sao lưu tự động hằng đêm (lưu vòng **14 ngày**) + khôi phục CSDL theo thời điểm (**30 ngày PITR**), nhưng yêu cầu người dùng tự xuất/lưu hồ sơ chính thức ra ngoài. *(Lưu ý: đây là tuyên bố trong điều khoản, chưa phải bằng chứng `restore drill` cho 5 chiều nhóm D.)*
- **Gói dịch vụ (A.7, A.13):** Ngoài gói `Miễn phí`, điều khoản xác nhận có *"các gói dịch vụ có thu phí"* (giới hạn trách nhiệm theo khoản phí 12 tháng gần nhất).
- **Bảo mật, Xác thực & Hạ tầng công bố công khai (Phần B — B.2, B.5, B.6, B.7):**
  - **Cấm tuyệt đối nhập PII bệnh nhân/người hiến (B.2):** Khuyến nghị dùng mã nội bộ ẩn danh của phòng xét nghiệm.
  - **Xác thực & Phiên:** Mật khẩu băm `PBKDF2-SHA256`; token phiên dạng băm; 1 cookie phiên `HttpOnly`/`Secure` (`qc_sess`, cộng cookie di chuyển 60 giây `qc_mv` từ `qc.xn360.cloud`); không cookie quảng cáo/theo dõi; `youtube-nocookie.com` chỉ tải khi bấm; `Cloudflare Turnstile` ở đăng ký/quên mật khẩu; khóa đăng nhập & giới hạn thiết bị đồng thời; tính toán thuật toán thực hiện phía máy chủ (server-side).
  - **Watermark & Nhật ký giám sát (B.2):** Gắn mã tài khoản ngắn dạng ẩn trên trang ứng dụng, báo cáo sao chép, tệp Word xuất ra, tài liệu ISO và văn bản mô phỏng; gắn dạng hiển thị trên khung 3D; lưu nhật ký bất thường **90 ngày**, lỗi JS phía client **30 ngày**, `Góp ý / Hỏi đáp` **1 năm**.
  - **Nhà cung cấp xử lý dữ liệu (B.5–B.6):** `Cloudflare, Inc.` (máy chủ ứng dụng & CSDL vùng APAC, kiểm tra DNS, Turnstile), `Resend` (email giao dịch), `Google Fonts`, `YouTube (Google)`.

### 2.3. PHÁT HIỆN XUNG ĐỘT PHÁP LÝ / QUẢN TRỊ BẮT BUỘC DỪNG HỎI (`[CONFLICT — CẦN XÁC MINH]` → `Q-016`)
- **Mục A.5 (`Hành vi bị cấm`):** Nghiêm cấm truy cập tự động/bot/script/thu thập hàng loạt, **dịch ngược (reverse-engineering) thuật toán/giao diện/nội dung**, và **sao chép/chụp màn hình/đưa giao diện, mã nguồn trang, công thức, báo cáo hoặc đầu ra vào công cụ AI để xây dựng phần mềm tương tự/cạnh tranh hoặc huấn luyện AI**, cũng như gỡ bỏ watermark.
- **Mục A.12 (`Bản quyền bộ tài liệu ISO 15189`):** Chỉ dùng nội bộ 1 phòng xét nghiệm, cấm phân phối lại/huấn luyện AI, áp dụng **giới hạn lượt xem theo phút và theo ngày** kèm watermark tài khoản ẩn.
- **Tác động vận hành (`STOP-AND-ASK`):** Do phát hiện điều khoản A.5/A.12 mâu thuẫn với mục tiêu khảo sát sâu tự động bằng AI để tái dựng hệ thống (dù người dùng đã khai báo ủy quyền tại `RL-005`/`RL-010`) và có cơ chế giới hạn tốc độ/nhật ký bất thường 90 ngày, hệ thống **tạm dừng ngay lượt duyệt sâu bổ sung (Lô 4)** sau khi hoàn tất ghi nhận đủ 10 phân hệ `MOD-001`–`MOD-010` + `/dieu-khoan`, mở **`Q-016` (`P0`)** để người dùng xác minh quyền sở hữu/ngoại lệ văn bản và định hướng triển khai `clean-room` từ các tiêu chuẩn mở (CLSI, ISO 15189, QĐ 2429, Westgard, CC BY 4.0).

---

## 3. Checklist làm sạch dữ liệu nhạy cảm (`[REDACTED]`) — Bắt buộc trước khi lưu
- [x] Mật khẩu, mã PIN: Không xuất hiện.
- [x] `Cookie`, `Set-Cookie`, `Session ID`: Không thu thập giá trị phiên (chỉ ghi tên cookie công bố công khai trong Chính sách B.7).
- [x] `JWT`, `Authorization` header, `API key`, token: Không thu thập.
- [x] PII người dùng thật (SĐT liên hệ tại B.11 & footer): Đã thay bằng `[REDACTED]`; trang công khai không chứa email tài khoản hay PII bệnh nhân.
- [x] Không sao chép ảnh chụp màn hình thô hoặc bản ghi phiên vào `11_Evidence/`.
