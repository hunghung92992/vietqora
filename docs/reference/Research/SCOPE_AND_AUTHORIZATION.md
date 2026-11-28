# SCOPE AND AUTHORIZATION — Phạm vi và Ủy quyền Khảo sát XN360

Tài liệu này xác định ranh giới phạm vi cụ thể, mô hình tài khoản/quyền được cấp phép, phân định thao tác theo **Survey Interaction Protocol — Controlled Interactive Survey (4 nhóm A/B/C/D)** và cổng phê duyệt trước khi bắt đầu khảo sát website XN360. Toàn bộ nguyên tắc trung tâm về Execution Guardrails, Survey Interaction Protocol — Controlled Interactive Survey, Security Boundaries, Stop-and-Ask, Evidence Protocol và Output Sanitization tuân thủ trực tiếp theo **`MASTER_PROMPT.md`** (Mục 2, 3, 4, 5, 6, 9).

> **Trạng thái hiện tại (`2026-11-27` — `RL-008`):** Khung tài liệu đã hoàn tất (`DONE`). Người dùng đã xác nhận chuyển phương pháp từ `Read-Only Survey` sang **`Controlled Interactive Survey` (Khảo sát tương tác có kiểm soát)** cho `https://xn360.cloud/` (môi trường **`PRODUCTION`** theo xác nhận người dùng; website được mô tả phục vụ mục đích thực hành với hồ sơ học tập; tài khoản nhân viên xét nghiệm quản lý toàn bộ Lab). **Lưu ý bắt buộc:** đây là **thông tin do người dùng cung cấp, chưa kiểm chứng độc lập (`OBSERVED`/`VERIFIED`) — không tự khẳng định mọi dữ liệu đều là dữ liệu giả lập**. Chế độ mặc định vẫn là `READ_ONLY`; nhóm `STATE_CHANGING` và `DESTRUCTIVE` bị cấm cho đến khi từng thao tác có phiếu phê duyệt 8 mục cụ thể. Các mục dữ liệu thực hành (`Q-014`), vùng thử nghiệm (`Q-015`), phân hệ khảo sát sâu (`Q-001`), vùng cấm (`Q-007`) và cơ chế phân quyền chi tiết (`Q-006`) vẫn **`UNKNOWN` / `WAITING_INPUT`**. **Chưa truy cập website XN360.**

---

## 1. Mục tiêu và Phạm vi khảo sát

### 1.1. Mục tiêu khảo sát
1. Ghi nhận trung thực hiện trạng `AS-IS` về phân hệ (`MOD`), vai trò (`ROLE`), màn hình (`SCR`), chức năng (`FEAT`) và quy trình nghiệp vụ (`WF`) của website XN360 trong phạm vi được cấp phép.
2. Thu thập và đăng ký bằng chứng hợp lệ đã làm sạch `[REDACTED]` vào `EVIDENCE_REGISTER.md` và `11_Evidence/`.
3. Thống kê đầy đủ độ phủ, vùng chưa khảo sát (`NOT_STARTED`/`UNKNOWN`), vùng bị chặn (`BLOCKED`/`ACCESS_RESTRICTED`) và điểm cần xác minh (`INFERRED`/`CONFLICT`) trong `SITEMAP_COVERAGE.md`.

### 1.2. Ranh giới phạm vi được cấp phép

| Hạng mục phạm vi | Nội dung khai báo | Nhãn tri thức | Trạng thái phê duyệt |
| --- | --- | --- | --- |
| **Tên hệ thống mục tiêu** | Website XN360 | Không áp dụng *(thông tin phạm vi dự án)* | `APPROVED` |
| **Cơ sở ủy quyền khảo sát** | Người dùng xác nhận (`2026-11-27`) có sự cho phép của đơn vị hoặc người quản trị XN360 để sử dụng tài khoản nhân viên được cấp nhằm khảo sát website | Không áp dụng *(xác nhận của người dùng — chưa kiểm chứng độc lập; chưa có `EV-XXX`)* | `APPROVED` |
| **Domain / Base URL được phép** | `https://xn360.cloud/` | Không áp dụng *(xác nhận của người dùng — chưa phải `OBSERVED`/`VERIFIED`)* | `APPROVED` |
| **Loại môi trường & đặc điểm dữ liệu** | **`PRODUCTION`** *(xác nhận của người dùng ngày `2026-11-27`; người dùng mô tả website phục vụ mục đích thực hành và các hồ sơ là hồ sơ học tập — **chưa kiểm chứng độc lập, không tự khẳng định mọi dữ liệu đều là dữ liệu giả lập**)* | `UNKNOWN` *(xác nhận người dùng — chưa phải `OBSERVED`/`VERIFIED`; chưa có `EV-XXX`)* | `APPROVED` *(áp dụng bắt buộc Cảnh báo rủi ro Production Mục 1.4 và Quy tắc an toàn Mục 3.2)* |
| **Phương pháp & chế độ khảo sát** | **Controlled Interactive Survey** *(nâng cấp từ `Read-Only Survey` tại `RL-008`)*: chia 4 nhóm thao tác A (`READ_ONLY`), B (`REVERSIBLE_TEST`), C (`STATE_CHANGING`), D (`DESTRUCTIVE`). Mặc định là `READ_ONLY`; nhóm C và D **bị khóa** cho đến khi từng thao tác có phê duyệt riêng 8 mục (Mục 3.3) | Không áp dụng *(xác nhận của người dùng)* | `APPROVED` *(chỉ phê duyệt chuyển phương pháp & nhóm `READ_ONLY`; **KHÔNG** phê duyệt tự động cho các thao tác nhóm C/D trong tương lai)* |
| **Xác nhận dữ liệu thực hành & tiêu chí phân biệt dữ liệu thật** | *(Chưa xác định rõ danh mục hồ sơ thực hành an toàn và dấu hiệu phân biệt tuyệt đối với dữ liệu bệnh nhân thật/PII)* | `UNKNOWN` | `WAITING_INPUT` *(`Q-014`)* |
| **Vùng / Module thử nghiệm được phép tạo hồ sơ hoặc thao tác thử** | *(Chưa xác nhận — cấm tạo hồ sơ thử nghiệm hoặc chạy nhóm B/C/D khi chưa xác nhận vùng thử nghiệm)* | `UNKNOWN` | `WAITING_INPUT` *(`Q-015`)* |
| **Phạm vi Vòng khảo sát đầu tiên** | Chỉ gồm: (1) trang đăng nhập và trạng thái truy cập, (2) trang chủ sau khi người dùng tự đăng nhập, (3) tên menu, phân hệ và cấu trúc điều hướng hiển thị (chi tiết tại Mục 1.4) | Không áp dụng *(giới hạn an toàn vòng đầu)* | `APPROVED` *(giới hạn vòng đầu; không mở rộng sang dữ liệu chi tiết)* |
| **Danh sách các phân hệ (`MOD`) cụ thể được phép khảo sát sâu** | *(Chưa xác định — không tự suy đoán hay tự chọn danh sách module; chờ sau khi có cấu trúc điều hướng và xác nhận của người dùng)* | `UNKNOWN` | `WAITING_INPUT` |
| **Các khu vực ngoài phạm vi (`OUT_OF_SCOPE`) / vùng cấm tuyệt đối** | *(Chưa khai báo danh sách khu vực bị loại trừ cụ thể; mặc định cấm vượt quyền, cấm truy cập dữ liệu người khác và cấm mọi thao tác nhóm B/C/D khi chưa đáp ứng đủ điều kiện tại Mục 3.1, 3.2 và phiếu phê duyệt 8 mục tại Mục 3.3)* | `UNKNOWN` | `WAITING_INPUT` |
| **Khung thời gian & giới hạn tốc độ truy cập trên Production** | *(Chưa khai báo — mặc định thao tác tuần tự chậm, không tự động quét)* | `UNKNOWN` | `WAITING_INPUT` |
| **Tài liệu nghiệp vụ có sẵn do chủ dự án cung cấp** | *(Chưa có thông tin)* | `UNKNOWN` | `WAITING_INPUT` |

### 1.3. Ngoài phạm vi khảo sát (`OUT_OF_SCOPE`)
- Không thực hiện kiểm thử xâm nhập (pentest), dò quét lỗ hổng, thử tải (load/stress test), crawl/scrape tự động, viết mã nguồn hay cài đặt package (chi tiết tuân thủ `MASTER_PROMPT.md` Mục 2 và Mục 4).
- Không thu thập hay lưu trữ dữ liệu cá nhân (PII) của người dùng thực.
- Không thực hiện bất kỳ quyền hạn hoặc thao tác nào ngoài phạm vi đã được xác nhận ở Mục 1.2, Mục 1.4 và Mục 2.

### 1.4. Cảnh báo rủi ro đặc thù môi trường `PRODUCTION` và Phạm vi Vòng khảo sát đầu tiên

#### A. Cảnh báo rủi ro đặc thù môi trường `PRODUCTION`
1. **Không tự khẳng định toàn bộ dữ liệu là giả lập:** Dù người dùng mô tả website phục vụ thực hành và các hồ sơ là hồ sơ học tập, đây là thông tin chưa được kiểm chứng độc lập. Mọi dữ liệu chưa được xác nhận rõ là dữ liệu thực hành vẫn phải được đối xử thận trọng như dữ liệu vận hành thật.
2. **Rủi ro tác động dữ liệu (tăng cao do tài khoản quản lý toàn bộ Lab):** Tài khoản nhân viên xét nghiệm được mô tả có thể quản lý toàn bộ Lab trên Production. Mọi thao tác nhóm C (`STATE_CHANGING`) và D (`DESTRUCTIVE`) bị cấm thực hiện cho đến khi từng thao tác có phiếu phê duyệt 8 mục riêng (Mục 3.3) và phương án khôi phục rõ ràng; không thực hiện thao tác hàng loạt hay gửi thông báo/giao dịch ra ngoài.
3. **Rủi ro lộ lọt dữ liệu thật & PII:** Nếu phát hiện dữ liệu bệnh nhân thật, PII hoặc nguy cơ ảnh hưởng người dùng khác, phải **dừng ngay lập tức** theo Stop-and-Ask và thay mọi giá trị nhạy cảm bằng `[REDACTED]`.
4. **Rủi ro hiệu năng & bảo mật phiên đăng nhập:** Cấm crawler, scraper, script tự động; dừng ngay nếu gặp `429` hoặc lỗi `500`/`502`/`503` liên tiếp. AI **không tự đăng nhập**, **không yêu cầu, không tiếp nhận và không lưu** mật khẩu, mã OTP/2FA, cookie hay token xác thực.

#### B. Phạm vi giới hạn của Vòng khảo sát đầu tiên (Thuần `READ_ONLY`)
- **Chỉ bao gồm đúng 3 hạng mục `READ_ONLY` cấp tổng quan:**
  1. Trang đăng nhập và trạng thái truy cập công khai.
  2. Trang chủ sau khi **người dùng tự đăng nhập** bằng tài khoản nhân viên được cấp.
  3. Tên menu, tên phân hệ và cấu trúc điều hướng hiển thị trong đúng quyền tài khoản.
- **Chưa thực hiện trong Vòng khảo sát đầu tiên:**
  - **Chưa mở hồ sơ bệnh nhân**, dữ liệu nghiệp vụ chi tiết hoặc bản ghi chưa được xác nhận là dữ liệu thực hành (`Q-014`).
  - **Chưa thực hiện bất kỳ thao tác nhóm B/C/D** nào (chưa tạo hồ sơ thử nghiệm, chưa sửa/xóa/duyệt/phát hành) khi chưa có vùng thử nghiệm được xác nhận (`Q-015`) và phiếu phê duyệt từng thao tác (Mục 3.3).
  - **Chưa tự xác định danh sách phân hệ (`MOD`) được phép khảo sát sâu** (chờ người dùng phê duyệt riêng sau khi có kết quả vòng đầu).

---

## 2. Đối tượng, Tài khoản và Mô hình Phân quyền (`ROLE-XXX`)

> **Tuân thủ Output Sanitization (`MASTER_PROMPT.md` Mục 9):** Tuyệt đối không ghi mật khẩu, mã PIN, OTP, cookie, JWT, session ID, API key hoặc PII vào bảng này; nếu cần che giá trị, thay bằng `[REDACTED]`.

### 2.1. Điều chỉnh mô hình phân quyền theo xác nhận người dùng (`2026-11-27` — `RL-007`)
- **Mô hình ghi nhận hiện tại (chưa kiểm chứng độc lập):** Người dùng xác nhận website `https://xn360.cloud/` **không phân chia vai trò tài khoản**; **tài khoản nhân viên xét nghiệm** sau khi đăng nhập có thể **quản lý toàn bộ Lab** (mô hình tài khoản dùng chung phạm vi quản lý Lab).
- **Không tiếp tục mặc định mô hình đa vai trò:** Không tự tạo nhiều mã `ROLE-XXX` (`ROLE-001`, `ROLE-002`...) khi chưa có bằng chứng quan sát thực tế trên hệ thống.
- **Tách biệt phạm vi quản lý Lab với quản trị kỹ thuật / toàn hệ thống:** Phạm vi quản lý nghiệp vụ Lab của tài khoản nhân viên xét nghiệm **không đồng nghĩa** với quyền quản trị kỹ thuật, hạ tầng hoặc toàn hệ thống (trạng thái quyền quản trị kỹ thuật/toàn hệ thống hiện vẫn `UNKNOWN`).
- **Không suy luận quyền chi tiết:** Không suy luận rằng quyền xem dữ liệu đồng nghĩa với quyền sửa, xóa, duyệt hoặc phát hành; toàn bộ các quyền chi tiết (xem/tạo/sửa/xóa/duyệt/phát hành) vẫn giữ nhãn **`UNKNOWN`** cho đến khi có bằng chứng chỉ đọc an toàn — **tuyệt đối không thử quyền** bằng cách thực hiện thao tác thay đổi dữ liệu trên Production.

### 2.2. Bảng tài khoản và phạm vi truy cập

| Mã vai trò (`ROLE-XXX`) | Mô hình / Nhóm tài khoản | Môi trường áp dụng | Tài khoản được cấp (không ghi mật khẩu) | Phạm vi được phép quan sát | Nhãn tri thức | Trạng thái phê duyệt / Vòng đời |
| --- | --- | --- | --- | --- | --- | --- |
| *(Chưa gán `ROLE-XXX` — không tự tạo mã trước khi có bằng chứng)* | **Tài khoản dùng chung phạm vi quản lý toàn bộ Lab** (nhân viên xét nghiệm; theo xác nhận người dùng website không phân chia vai trò tài khoản) | `PRODUCTION` *(xác nhận người dùng — mô tả mục đích thực hành/hồ sơ học tập; chưa kiểm chứng độc lập; URL: `https://xn360.cloud/`)* | Tài khoản nhân viên xét nghiệm được cấp *(do người dùng tự đăng nhập; không lưu mật khẩu/OTP/cookie/token)* | Mặc định **`READ_ONLY`** cho giao diện, chức năng và quy trình nghiệp vụ (Vòng đầu giới hạn theo Mục 1.4). **Mọi thao tác nhóm B (`REVERSIBLE_TEST`) trên Production** (kể cả khi dự kiến không làm thay đổi trạng thái), nhóm C (`STATE_CHANGING`) và nhóm D (`DESTRUCTIVE`) đều **bị khóa** cho đến khi vùng thử nghiệm (`Q-015`), dữ liệu thực hành (`Q-014`), phương án khôi phục kiểm tra được và **phiếu phê duyệt 8 mục riêng cho từng thao tác** được chấp thuận theo Mục 3.1–3.3 | `UNKNOWN` *(xác nhận người dùng — cơ chế phân quyền & quyền chi tiết chưa kiểm chứng độc lập)* | `APPROVED` *(chỉ cho `READ_ONLY` và chuyển phương pháp Controlled Interactive Survey; **KHÔNG** tự động mở khóa nhóm B hay phê duyệt tự động nhóm C/D)* |
| *(Không áp dụng — phạm vi khác)* | **Quyền quản trị kỹ thuật / toàn hệ thống** *(tách biệt với phạm vi quản lý nghiệp vụ Lab)* | `UNKNOWN` | Không có | Không được cấp phép; không tự suy luận tài khoản quản lý Lab có quyền này | `UNKNOWN` | `WAITING_INPUT` |
| *(Bản ghi lịch sử trước `RL-007`)* | *(Các vai trò khác — nếu có; giả định mô hình đa vai trò ở `RL-005`/`RL-006`)* | `UNKNOWN` | `UNKNOWN` | Không được cấp phép | `UNKNOWN` | `SUPERSEDED` *(từ `2026-11-27`, `RL-007`: thay thế bởi xác nhận của người dùng rằng website không phân chia vai trò tài khoản; giữ nguyên dấu vết lịch sử)* |

**Nguyên tắc áp dụng:** Chỉ sử dụng đúng tài khoản nhân viên xét nghiệm đã được phê duyệt trong bảng trên (mặc định `READ_ONLY`; ngoại lệ tương tác có kiểm soát thuộc nhóm B/C/D chỉ được xem xét khi đáp ứng đầy đủ Mục 3.1, 3.2 và 3.3); AI không tự đăng nhập và không yêu cầu hay lưu mật khẩu, OTP, cookie hay token. Mọi khu vực hoặc chức năng nằm ngoài quyền tài khoản (nếu phát hiện khi khảo sát) phải ghi nhận `ACCESS_RESTRICTED` tại `SITEMAP_COVERAGE.md` và mở `Q-XXX` tại `OPEN_QUESTIONS.md`.

---

## 3. Phân loại Thao tác, Quy tắc An toàn và Quy trình Phê duyệt Từng Thao tác

Áp dụng **Controlled Interactive Survey** theo **`MASTER_PROMPT.md` Mục 3** (nâng cấp từ `Read-Only Survey` tại `RL-008`):

### 3.1. Phân loại 4 nhóm thao tác

| Nhóm | Phân loại | Ví dụ thao tác thực tế | Quy tắc kiểm soát |
| --- | --- | --- | --- |
| **A** | `READ_ONLY` | Xem trang, chuyển tab, mở menu, xem chi tiết được phép, lọc/tìm kiếm/phân trang thuần đọc (`GET`/`HEAD`/`OPTIONS`). | Được phép trong phạm vi đã phê duyệt (chế độ mặc định của Vòng khảo sát đầu tiên). |
| **B** | `REVERSIBLE_TEST` | Thao tác thử có thể hoàn tác/khôi phục cụ thể, kiểm tra được về đúng trạng thái trước đó trên vùng thử nghiệm và dữ liệu thực hành đã xác nhận. | **Bị khóa mặc định** (không tự động mở khóa chỉ vì đã có quy trình phê duyệt). Trên Production, **mọi thao tác nhóm B** (kể cả khi dự kiến không làm thay đổi trạng thái) bắt buộc đáp ứng đủ: (1) dữ liệu thực hành (`Q-014`) và vùng thử nghiệm (`Q-015`) đã xác nhận rõ ràng, (2) có cách khôi phục cụ thể, kiểm tra được, và (3) có phiếu phê duyệt đủ 8 mục (Mục 3.3) trước khi thực hiện. Không hiểu phê duyệt nhóm B là phê duyệt nhóm C hoặc D. Khi thiếu bất kỳ điều kiện nào, chuyển về `READ_ONLY` hoặc kích hoạt `STOP_AND_ASK`. |
| **C** | `STATE_CHANGING` | Tạo hồ sơ, sửa, lưu, duyệt, xác nhận, phát hành kết quả, gửi biểu mẫu ghi dữ liệu (`POST`/`PUT`/`PATCH`). | **CẤM thực hiện** cho đến khi **từng thao tác** được lập phiếu 8 mục (Mục 3.3) và được người dùng phê duyệt cụ thể. |
| **D** | `DESTRUCTIVE` | Xóa, hủy, ghi đè dữ liệu hoặc thao tác khó/không thể khôi phục (`DELETE` hoặc thao tác ghi đè). | **CẤM thực hiện** nếu chưa có phương án khôi phục cụ thể, kiểm tra được, phiếu 8 mục (Mục 3.3) và phê duyệt cụ thể cho từng thao tác. |

> **Nguyên tắc thận trọng:** Mọi thao tác chưa xác định chắc chắn là `READ_ONLY` đều mặc định xếp vào nhóm `STATE_CHANGING`/`DESTRUCTIVE`, không thực hiện và chuyển sang Mục 5.

### 3.2. Quy tắc an toàn bắt buộc khi khảo sát tương tác có kiểm soát
1. Chỉ sử dụng **dữ liệu thực hành** đã được xác định rõ (`Q-014`); không tự khẳng định mọi dữ liệu là giả lập.
2. Không sử dụng dữ liệu bệnh nhân thật hoặc PII.
3. Không tạo hồ sơ thử nghiệm khi chưa có **vùng/module thử nghiệm được xác nhận** (`Q-015`).
4. Không xóa hoặc ghi đè dữ liệu nếu chưa có **phương án khôi phục** rõ ràng.
5. Không thực hiện giao dịch hoặc gửi thông báo ra bên ngoài.
6. Không thực hiện thao tác hàng loạt (bulk/batch).
7. Không vượt quyền, dò endpoint hoặc truy cập dữ liệu ngoài phạm vi.
8. **Dừng ngay lập tức** (Mục 5) nếu phát hiện dữ liệu thật, thông tin nhạy cảm hoặc nguy cơ ảnh hưởng người dùng khác.

### 3.3. Mẫu phiếu phê duyệt từng thao tác (Per-Action Approval — 8 mục bắt buộc)

> **Quy tắc then chốt:** Không coi sự đồng ý chuyển phương pháp sang `Controlled Interactive Survey` là phê duyệt cho tất cả các thao tác trong tương lai, và không tự động mở khóa nhóm B chỉ vì đã có quy trình phê duyệt. Trước **mọi thao tác nhóm B (`REVERSIBLE_TEST`) trên Production** (kể cả khi dự kiến không làm thay đổi trạng thái) và **mỗi thao tác nhóm C (`STATE_CHANGING`), nhóm D (`DESTRUCTIVE`)**, bắt buộc điền đủ 8 mục sau và chờ người dùng phê duyệt riêng:

```markdown
### [PHIẾU PHÊ DUYỆT THAO TÁC — CONTROLLED INTERACTIVE SURVEY]
1. **Mục tiêu khảo sát:** ...
2. **Module và màn hình:** `MOD-XXX` / `SCR-XXX`
3. **Đối tượng thử nghiệm:** *(dữ liệu thực hành đã được xác nhận theo `Q-014`; vùng thử nghiệm theo `Q-015`)*
4. **Loại thao tác:** `REVERSIBLE_TEST` / `STATE_CHANGING` / `DESTRUCTIVE`
5. **Trạng thái trước thao tác:** ...
6. **Kết quả mong đợi:** ...
7. **Khả năng và phương án khôi phục:** *(nêu rõ các bước hoàn tác hoặc xác nhận lý do/phương án khôi phục)*
8. **Phê duyệt cụ thể của người dùng:** `WAITING_INPUT` *(chỉ thực hiện khi người dùng xác nhận `APPROVED` riêng cho thao tác này)*
```

---

## 4. Những hành vi bị cấm

Áp dụng đầy đủ các điều cấm trong **`MASTER_PROMPT.md`** (Mục 2 — Execution Guardrails, Mục 3 — Survey Interaction Protocol — Controlled Interactive Survey, Mục 4 — Security Boundaries, Mục 9 — Output Sanitization), nhấn mạnh 4 ranh giới tác nghiệp trực tiếp:

1. **Không vượt quyền hoặc dò quét:** Cấm vượt quyền (privilege escalation), sửa tham số ID xem dữ liệu người khác (IDOR), dò endpoint ẩn, fuzzing hay kiểm thử xâm nhập.
2. **Không vượt qua cơ chế xác thực:** Tuyệt đối không tự xử lý/giải `CAPTCHA`, không vượt qua `2FA`/`OTP` hoặc bất kỳ cổng bảo vệ đăng nhập nào.
3. **Không tự động hóa gây tải và không thực hiện thao tác tương tác trái quy trình:** Cấm chạy crawler, scraper, thao tác hàng loạt hoặc gửi giao dịch/thông báo ra bên ngoài. *(Lưu ý chuyển tiếp: lệnh cấm tuyệt đối mọi thao tác ghi dữ liệu trước đây thuộc lịch sử phạm vi giai đoạn Read-Only tại `RL-005`/`RL-006`, không phải cấm vĩnh viễn; theo phương pháp hiện hành từ `RL-008`, mọi thao tác nhóm B/C/D bị cấm nếu chưa đáp ứng đủ Mục 3.1, 3.2 và phiếu phê duyệt 8 mục riêng tại Mục 3.3).*
4. **Không lưu/hiển thị dữ liệu nhạy cảm:** Mọi thông tin đăng nhập, cookie, JWT, session ID, khóa bí mật và PII phải thay bằng `[REDACTED]`.

---

## 5. Quy trình Dừng và Xin xác nhận (Stop-and-Ask Protocol)

Áp dụng **`MASTER_PROMPT.md` Mục 5** và cụ thể hóa các tình huống kỹ thuật phát sinh khi khảo sát:

### 5.1. Tình huống bắt buộc dừng ngay lập tức
1. **Rào cản xác thực & phiên:** Gặp `CAPTCHA`, `2FA`/`OTP`, **hết phiên đăng nhập (`session timeout`)** hoặc yêu cầu đăng nhập mới ngoài ủy quyền (tuyệt đối không tự xử lý CAPTCHA/OTP hay tìm cách vượt qua cơ chế xác thực).
2. **Lỗi truy cập, giới hạn tần suất & lỗi máy chủ:** Gặp `401`, `403`, `429`, hoặc **lỗi máy chủ `500`/`502`/`503` xảy ra liên tiếp**.
3. **Phát hiện dữ liệu bệnh nhân thật, PII hoặc bí mật hệ thống:** Bất kỳ dấu hiệu nào cho thấy dữ liệu hiển thị là dữ liệu bệnh nhân thật, PII người dùng thực hoặc bí mật hệ thống ngoài dự kiến.
4. **Nguy cơ ảnh hưởng người dùng khác:** Thao tác hoặc tình huống có nguy cơ làm gián đoạn, lộ lọt hoặc thay đổi dữ liệu/trải nghiệm của người dùng khác trên hệ thống.
5. **Thao tác chưa có phê duyệt cần thiết hoặc thiếu phương án khôi phục:** Thao tác thuộc nhóm B (`REVERSIBLE_TEST` trên Production), nhóm C (`STATE_CHANGING`) hoặc nhóm D (`DESTRUCTIVE`) chưa có đủ phiếu phê duyệt 8 mục tại Mục 3.3, chưa có xác nhận dữ liệu thực hành (`Q-014`)/vùng thử nghiệm (`Q-015`), hoặc thiếu phương án khôi phục cụ thể, kiểm tra được (khi thiếu điều kiện nhóm B, chuyển về `READ_ONLY` hoặc dừng tại đây).
6. **Mâu thuẫn bằng chứng hoặc phát sinh phạm vi ngoài danh sách đã phê duyệt** tại Mục 1.2.

### 5.2. Quy tắc gắn trạng thái khi dừng
- **Do giới hạn quyền / cổng xác thực (`401`/`403`/CAPTCHA/2FA/vai trò chưa cấp):** Gắn tiến độ `BLOCKED` và nhãn tri thức `ACCESS_RESTRICTED` trong `SITEMAP_COVERAGE.md`; mở `Q-XXX` tại `OPEN_QUESTIONS.md`.
- **Do `session timeout`, `429` hoặc lỗi máy chủ `500`/`502`/`503` liên tiếp:** Dừng ngay thao tác, gắn tiến độ `BLOCKED` (giữ nguyên nhãn tri thức hiện có hoặc `UNKNOWN` nếu chưa kịp quan sát), báo người dùng để xác nhận cách xử lý an toàn.
- **Do mâu thuẫn bằng chứng:** Thực hiện theo `MASTER_PROMPT.md` Mục 6.4 — giữ nguyên cả hai bằng chứng, gắn nhãn **`OBSERVED` kèm `[CONFLICT — CẦN XÁC MINH]`** (vòng đời `CONFLICT`), **không thay bằng `ACCESS_RESTRICTED`**, mở `Q-XXX` và chờ xác minh.
- Ghi nhận tóm tắt sự kiện vào `RESEARCH_LOG.md` (append-only) và che mọi dữ liệu nhạy cảm bằng `[REDACTED]`.

### 5.3. Mẫu báo cáo xin xác nhận

```markdown
### [YÊU CẦU XÁC NHẬN — STOP-AND-ASK]
- **Thời điểm:** YYYY-MM-DD HH:MM
- **Phiên khảo sát:** RL-XXX
- **Vị trí / Phân hệ liên quan:** MOD-XXX / SCR-XXX / ROLE-XXX (nếu đã có)
- **Tình huống gặp phải:** (CAPTCHA / 2FA-OTP / Session timeout / 401 / 403 / 429 / 500-502-503 liên tiếp / Dữ liệu bệnh nhân thật hoặc PII / Nguy cơ ảnh hưởng người dùng khác / Thao tác nhóm B-C-D chưa đủ phê duyệt 8 mục hoặc thiếu phương án khôi phục / Mâu thuẫn bằng chứng / Ngoài phạm vi)
- **Ảnh hưởng tới độ phủ khảo sát:** ...
- **Trạng thái tiến độ tạm gắn:** `BLOCKED` (hoặc giữ nguyên trạng thái hiện có nếu là mâu thuẫn bằng chứng)
- **Nhãn tri thức tạm gắn:** `ACCESS_RESTRICTED` / `UNKNOWN` / `OBSERVED` kèm `[CONFLICT — CẦN XÁC MINH]`
- **Phương án đề xuất (an toàn):**
  1. Dừng tại điểm gặp rào cản (hoặc chuyển về `READ_ONLY` nếu thiếu điều kiện nhóm B), chờ người dùng xác nhận/xử lý hoặc cung cấp tài liệu thay thế.
  2. Chuyển sang khảo sát phân hệ `READ_ONLY` khác đã được phê duyệt.
- **Nội dung cần người dùng xác nhận:** ...
```

---

## 6. Cổng Phê duyệt Trước khi Bắt đầu Khảo sát

Chỉ được phép xem **toàn bộ phạm vi khảo sát** đã phê duyệt đầy đủ khi tất cả các hạng mục dưới đây đạt trạng thái tiến độ `DONE` và trạng thái phê duyệt `APPROVED`:

| Hạng mục kiểm tra trước khảo sát | Trạng thái tiến độ | Trạng thái phê duyệt | Ghi chú |
| --- | --- | --- | --- |
| Xác nhận ủy quyền của đơn vị/quản trị XN360 cho tài khoản nhân viên được cấp ở chế độ chỉ đọc | `DONE` | `APPROVED` | Người dùng xác nhận `2026-11-27`; chỉ đọc giao diện, chức năng, quy trình nghiệp vụ; không tạo/sửa/xóa hay thay đổi dữ liệu thật (một phần `Q-006`). *Ghi chú chuyển tiếp (`RL-008`/`RL-009`): đây là lịch sử phạm vi giai đoạn Read-Only tại `RL-005`/`RL-006`, không phải cấm vĩnh viễn; từ `RL-008` áp dụng chuyển tiếp sang Controlled Interactive Survey theo Mục 3.1–3.3* |
| Xác nhận Base URL được phép (`https://xn360.cloud/`) | `DONE` | `APPROVED` | Người dùng xác nhận `2026-11-27` (một phần `Q-012`) |
| Xác nhận loại môi trường khảo sát (Production / Staging / UAT) | `DONE` | `APPROVED` | Người dùng xác nhận môi trường **`PRODUCTION`** ngày `2026-11-27` (chưa kiểm chứng độc lập; bắt buộc tuân thủ cảnh báo rủi ro Production Mục 1.4; `Q-012` giữ `OPEN`) |
| Xác định giới hạn an toàn cho Vòng khảo sát đầu tiên (chỉ đọc: trang đăng nhập, trang chủ sau khi người dùng tự đăng nhập, menu/phân hệ/điều hướng) | `DONE` | `APPROVED` | Chưa mở hồ sơ bệnh nhân, dữ liệu nghiệp vụ chi tiết hay chức năng thay đổi trạng thái; AI không tự đăng nhập và không lưu mật khẩu/OTP/cookie/token |
| Xác nhận mô hình tài khoản áp dụng (tài khoản nhân viên xét nghiệm dùng chung quản lý toàn bộ Lab; thay thế giả định đa `ROLE` trước đó) | `DONE` *(ghi nhận xác nhận người dùng)* | `APPROVED` *(chỉ cho phạm vi chỉ đọc tại `RL-007`; chuyển tiếp sang Mục 3.1–3.3 từ `RL-008`)* | Người dùng xác nhận `2026-11-27` (`RL-007`) website không phân chia vai trò tài khoản; thay thế (`SUPERSEDED`) giả định nhiều nhóm `ROLE` trước đó. **Chưa kiểm chứng độc lập**; không tự tạo nhiều `ROLE-XXX`. *Ghi chú chuyển tiếp (`RL-008`/`RL-009`): thao tác nhóm B/C/D vẫn bị khóa cho đến khi đáp ứng Mục 3.1–3.3* |
| Xác minh cơ chế phân quyền thực tế, quyền chi tiết (xem/sửa/xóa/duyệt/phát hành) và ranh giới với quản trị kỹ thuật/toàn hệ thống | `NOT_STARTED` | `WAITING_INPUT` | Chưa có bằng chứng an toàn — giữ `UNKNOWN` (`Q-006`); cấm thử quyền trên Production |
| Xác nhận chuyển phương pháp sang **Controlled Interactive Survey** (4 nhóm A/B/C/D; quy trình phê duyệt từng thao tác 8 mục) | `DONE` | `APPROVED` *(chỉ phê duyệt chuyển phương pháp; **KHÔNG** tự động mở khóa nhóm B hay phê duyệt nhóm C/D)* | Người dùng xác nhận `2026-11-27` (`RL-008`); mọi thao tác nhóm B (trên Production) và nhóm C/D phải đáp ứng Mục 3.1–3.2 và lập phiếu 8 mục riêng tại Mục 3.3 |
| Xác nhận danh mục dữ liệu thực hành an toàn và tiêu chí phân biệt với dữ liệu thật/PII | `NOT_STARTED` | `WAITING_INPUT` | Chưa xác nhận — giữ `UNKNOWN` (`Q-014`); không tự khẳng định mọi dữ liệu là giả lập |
| Xác nhận vùng / module thử nghiệm được phép tạo hồ sơ hoặc thao tác thử (nhóm B/C/D) | `NOT_STARTED` | `WAITING_INPUT` | Chưa xác nhận — giữ `UNKNOWN` (`Q-015`); cấm tạo hồ sơ thử nghiệm trước khi chốt |
| Xác nhận danh sách phân hệ cụ thể được phép khảo sát sâu và mục tiêu ưu tiên | `NOT_STARTED` | `WAITING_INPUT` | Chưa xác nhận — không tự xác định danh sách module; giữ `UNKNOWN` (`Q-001`) |
| Xác nhận danh sách khu vực loại trừ (`OUT_OF_SCOPE`) / vùng cấm tuyệt đối | `NOT_STARTED` | `WAITING_INPUT` | Chưa xác nhận — giữ `UNKNOWN` (`Q-007`) |
| Lệnh chính thức cho phép truy cập website và chạy Vòng khảo sát đầu tiên (`RL-XXX`) | `NOT_STARTED` | `WAITING_INPUT` | Chưa truy cập website XN360 trong nhiệm vụ hiện tại |

### Lịch sử ghi nhận xác nhận (Append-Only)
- **2026-11-27 (`RL-005`):** Ghi nhận xác nhận của người dùng về sự cho phép của đơn vị/quản trị XN360 cho việc sử dụng tài khoản nhân viên được cấp để khảo sát chỉ đọc giao diện, chức năng và quy trình nghiệp vụ tại `https://xn360.cloud/` (không thay đổi dữ liệu thật, không vượt quyền, không truy cập dữ liệu người khác, không tạo/sửa/xóa hoặc giao dịch làm thay đổi trạng thái hệ thống). Các thông tin chưa xác nhận tiếp tục giữ `UNKNOWN` / `WAITING_INPUT`; không tạo mã `EV-XXX`.
- **2026-11-27 (`RL-006`):** Ghi nhận người dùng xác nhận `https://xn360.cloud/` thuộc môi trường **`PRODUCTION`** (thông tin do người dùng xác nhận, chưa kiểm chứng độc lập `OBSERVED`/`VERIFIED`); bổ sung cảnh báo rủi ro đặc thù Production và xác định phạm vi giới hạn Vòng khảo sát đầu tiên (chỉ trang đăng nhập, trang chủ sau khi người dùng tự đăng nhập, tên menu/phân hệ/cấu trúc điều hướng; chưa mở hồ sơ bệnh nhân hay dữ liệu nghiệp vụ chi tiết; AI không tự đăng nhập và không yêu cầu/lưu mật khẩu/OTP/cookie/token). Toàn bộ phạm vi khảo sát chưa `APPROVED` toàn phần; chưa truy cập website; không tạo `EV-XXX`.
- **2026-11-27 (`RL-007`):** Điều chỉnh mô hình phân quyền theo xác nhận mới của người dùng: website không phân chia vai trò tài khoản; tài khoản nhân viên xét nghiệm sau đăng nhập có thể quản lý toàn bộ Lab (chưa kiểm chứng độc lập). **Nội dung thay thế (`SUPERSEDED`):** Giả định trước đó tại `RL-005`/`RL-006` về khả năng tồn tại nhiều nhóm vai trò (`Các vai trò khác — nếu có` và yêu cầu khai báo danh sách nhiều `ROLE-XXX`) được đánh dấu `SUPERSEDED` vì người dùng xác định mô hình tài khoản dùng chung phạm vi quản lý Lab; không tự tạo nhiều `ROLE-XXX`. Tách biệt phạm vi quản lý Lab với quyền quản trị kỹ thuật/toàn hệ thống (`UNKNOWN`); không suy luận quyền xem đồng nghĩa quyền sửa/xóa/duyệt/phát hành (quyền chi tiết giữ `UNKNOWN`); cấm thử quyền trên Production; không tạo `EV-XXX`.
- **2026-11-27 (`RL-008`):** Chuyển phương pháp khảo sát từ `Read-Only Survey` sang **`Controlled Interactive Survey`** theo xác nhận người dùng (mô tả website phục vụ thực hành, hồ sơ học tập — chưa kiểm chứng độc lập, không tự khẳng định mọi dữ liệu là giả lập). Bổ sung 4 nhóm thao tác (`READ_ONLY`, `REVERSIBLE_TEST`, `STATE_CHANGING`, `DESTRUCTIVE`), 8 quy tắc an toàn và quy trình phê duyệt từng thao tác 8 mục; khóa nhóm C và D cho đến khi từng thao tác được phê duyệt cụ thể; bổ sung `Q-014` (dữ liệu thực hành) và `Q-015` (vùng thử nghiệm). Chưa truy cập website; không tự phê duyệt thao tác nghiệp vụ; không tạo `EV-XXX`.
- **2026-11-27 (`RL-009`):** Khắc phục 7 phát hiện của báo cáo POST-RL-008 CONSISTENCY AUDIT: cập nhật tham chiếu tên giao thức `Survey Interaction Protocol — Controlled Interactive Survey`, làm rõ tính lịch sử chuyển tiếp của giai đoạn `Read-Only` (`RL-005`/`RL-006`), bổ sung liên kết Mục 3.1–3.3, đồng bộ Stop-and-Ask với `MASTER_PROMPT.md` và siết chặt quy tắc nhóm B (`REVERSIBLE_TEST` trên Production bắt buộc đủ phiếu 8 mục, xác nhận `Q-014`/`Q-015` và phương án khôi phục kiểm tra được; thiếu điều kiện chuyển về `READ_ONLY` hoặc `STOP_AND_ASK`). Giữ nguyên lịch sử `RL-005`–`RL-008`; không mở rộng quyền ủy quyền; chưa truy cập website; không tạo `EV-XXX`.
