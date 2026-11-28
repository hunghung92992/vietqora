# OPEN QUESTIONS — Danh mục Câu hỏi Mở và Điểm Cần Xác minh

Tài liệu này là sổ quản lý tập trung toàn bộ câu hỏi cần làm rõ, khoảng trống tri thức (`UNKNOWN`), suy luận cần xác minh (`INFERRED`) và khu vực bị giới hạn quyền (`ACCESS_RESTRICTED`) phát sinh trong quá trình khảo sát và phân tích website XN360.

> **Nguyên tắc áp dụng (`MASTER_PROMPT.md`):**
> - Không tự giả định hoặc điền câu trả lời khi chưa có bằng chứng (`EV-XXX`) hoặc xác nhận chính thức từ chủ dự án.
> - Chỉ bổ sung (Append-Only): không xóa câu hỏi đã tạo; khi câu hỏi được giải quyết hoặc không còn phù hợp, cập nhật trạng thái thành `CLOSED` hoặc `DEPRECATED` kèm ngày đóng và lý do.

---

## 1. Quy ước phân loại, ưu tiên, thời gian và trạng thái

- **Mã định danh:** `Q-001`, `Q-002`, ... (đánh số tăng dần 3 chữ số, không tái sử dụng).
- **Nhóm phân loại (6 nhóm chuẩn):** `Nghiệp vụ`, `Giao diện`, `Phân quyền`, `Dữ liệu`, `API`, `Kỹ thuật`.
- **Mức độ ưu tiên:**
  - `P0 - Khẩn cấp`: Chặn tiến độ khảo sát hoặc quyết định phạm vi an toàn.
  - `P1 - Cao`: Ảnh hưởng trực tiếp đến chức năng cốt lõi, quy trình nghiệp vụ hoặc thiết kế chính.
  - `P2 - Trung bình`: Cần làm rõ trước khi chốt đặc tả chi tiết hoặc thiết kế kỹ thuật.
  - `P3 - Thấp`: Chi tiết phụ trợ, tối ưu hóa cho giai đoạn sau.
- **Trạng thái xử lý câu hỏi:**
  - `OPEN`: Mới mở, chưa gửi hoặc chưa có phản hồi.
  - `WAITING_INPUT`: Đã gửi cho chủ dự án/bên liên quan, đang chờ trả lời.
  - `ANSWERED_UNVERIFIED`: Đã có thông tin trả lời nhưng chưa đối chiếu bằng chứng thực tế.
  - `CLOSED`: Đã được trả lời rõ ràng và gắn bằng chứng/xác nhận hợp lệ.
  - `DEPRECATED`: Không còn liên quan do thay đổi phạm vi (ghi rõ lý do).
- **Trường truy vết thời gian & phiên:**
  - `Ngày mở`: Định dạng `YYYY-MM-DD`.
  - `Phiên phát sinh (RL-XXX)`: Mã phiên `RL-XXX` tại `RESEARCH_LOG.md` khi câu hỏi được mở (các câu hỏi khởi tạo trước khi đồng bộ phiên ghi `Chờ gán RL-XXX`).
  - `Ngày đóng`: Định dạng `YYYY-MM-DD` khi chuyển `CLOSED`/`DEPRECATED`, để `—` khi còn mở.

---

## 2. Danh sách câu hỏi mở hiện có

> **Lưu ý khởi tạo:** Các câu hỏi dưới đây được khởi tạo thuần túy từ trạng thái chưa có dữ liệu của dự án (chưa khảo sát website XN360). Không có giả định nào về nghiệp vụ, giao diện hay công nghệ của XN360.

### 2.1. Nhóm Nghiệp vụ

| Mã | Nhóm | Câu hỏi cần xác minh | Ưu tiên | Trạng thái | Nhãn tri thức | Ngày mở | Phiên phát sinh (`RL-XXX`) | Ngày đóng | Liên kết bằng chứng / Đối tượng | Ghi chú / Câu trả lời xác nhận |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Q-001` | Nghiệp vụ | Phạm vi chính thức, danh sách phân hệ nghiệp vụ cốt lõi và mục tiêu ưu tiên khi tái xây dựng website XN360 là gì? | `P0 - Khẩn cấp` | `CLOSED` *(DECIDED — Product Priority)* | `OBSERVED` *(quyết định quản trị `RL-015`)* | `2026-11-27` | Chờ gán `RL-XXX` | `2026-11-27` | `REBUILD_PLAN.md`, `IQC_MVP_REQUIREMENTS_AND_CALC_SPEC.md` | Cập nhật `RL-005`: Đã xác nhận nội dung khảo sát chung. Cập nhật `RL-014`: Ghi nhận đề xuất ưu tiên MVP. **[Cập nhật `RL-015` — `DECIDED` / `CLOSED` cho ưu tiên sản phẩm]:** Chốt thứ tự ưu tiên MVP: **MVP 1: `MOD-003` — Internal Quality Control (IQC)**; **MVP 2: `MOD-002` — Method Verification (`CLSI EP15-A3` scope)**. Lưu ý: đây là quyết định phê duyệt ưu tiên sản phẩm, **KHÔNG phải phê duyệt bắt đầu viết mã nguồn (`GĐ 6`)**. |
| `Q-002` | Nghiệp vụ | Có tài liệu đặc tả nghiệp vụ, hướng dẫn sử dụng hoặc sơ đồ quy trình hiện có của XN360 để đối chiếu trước khi khảo sát trực tiếp không? | `P0 - Khẩn cấp` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng *(kế thừa `PROJECT_STATUS.md`)* | Chưa có dữ liệu |
| `Q-003` | Nghiệp vụ | Những quy trình nghiệp vụ nào cần giữ nguyên theo hiện trạng (`AS-IS`) và những quy trình nào dự kiến thay đổi hoặc cải tiến ở bản tái xây dựng (`TO-BE`)? | `P1 - Cao` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng | Chưa có dữ liệu |
| `Q-015` | Nghiệp vụ | Những vùng, phân hệ (`MOD`) hoặc khu vực thử nghiệm nào trên `https://xn360.cloud/` được phép thực hiện thao tác khảo sát tương tác có kiểm soát (tạo hồ sơ thử nghiệm, `REVERSIBLE_TEST`, `STATE_CHANGING`), và phương án khôi phục/dọn dẹp dữ liệu thử nghiệm sau khi kiểm tra là gì? | `P0 - Khẩn cấp` | `OPEN` | `UNKNOWN` | `2026-11-27` | `RL-008` | `—` | Không áp dụng *(`SCOPE_AND_AUTHORIZATION.md`)* | Bổ sung tại `RL-008` khi chuyển sang Controlled Interactive Survey; cấm tạo hồ sơ thử nghiệm hoặc chạy nhóm B/C/D khi chưa xác nhận vùng thử nghiệm và phê duyệt từng thao tác. |
| `Q-017` | Nghiệp vụ | Trong `MOD-003` IQC Bước 5 (`Tổng hợp Sigma`), khi kỳ báo cáo dài hạn (`6–24` tháng) trải qua nhiều lô QC khác nhau, chính sách tính `TB`, `SD`, `CV%`, `Bias%` và `Sigma` trong hệ thống `TO-BE` nên tách riêng từng lô, gộp phương sai có trọng số theo lô hay gộp chuẩn hóa `SDI` (và chọn `TV` nào)? | `P1 - Cao` | `OPEN` | `UNKNOWN` | `2026-11-27` | `RL-018` | `—` | `MOD-003_IQC_DEEP_SPECIFICATION.md`, `ALG-006`, `CALC-004`–`007` | Bổ sung tại `RL-018`: Hành vi gộp đa lô của XN360 chưa quan sát (`UNKNOWN` do không bấm `Tính`); cần chốt quy tắc thống kê chuẩn phòng xét nghiệm cho bản `TO-BE` trước khi cài đặt `CALC-004`–`007`. |
| `Q-018` | Nghiệp vụ | Cần chốt các lựa chọn diễn giải phương pháp luận cho 7 tiêu chuẩn mở rộng Pha 6B của `MOD-002` (`ISO/TS 20914`: xử lý độ chệch chưa hiệu chỉnh & thiếu `u_cal`; `EP06-Ed2`: hàm trọng số WLS; `EP17-A2`: phạm vi Verification vs Establishment/Probit & xử lý giá trị bị cắt `<LoD`; `EP12-Ed3`: có gồm đường cong `C5`–`C95` không; `EP09c`: chọn mặc định Passing-Bablok/Weighted Deming & cố định seed Bootstrap; `EP26-Ed2`/`EP31`: tách hay gộp so sánh đa thiết bị)? | `P1 - Cao` | `OPEN` | `UNKNOWN` | `2026-11-27` | `RL-018` | `—` | `MOD-002_METHOD_VERIFICATION_STANDARDS_SPEC.md`, `SCR-030`–`036` | Bổ sung tại `RL-018`: Toàn bộ Mục 2–8 của XN360 là `ACCESS_RESTRICTED`/`UNKNOWN`; cần chốt lựa chọn phương pháp luận Clean-Room trước khi lập `CALC-013+` cho Pha 6B. |

### 2.2. Nhóm Giao diện

| Mã | Nhóm | Câu hỏi cần xác minh | Ưu tiên | Trạng thái | Nhãn tri thức | Ngày mở | Phiên phát sinh (`RL-XXX`) | Ngày đóng | Liên kết bằng chứng / Đối tượng | Ghi chú / Câu trả lời xác nhận |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Q-004` | Giao diện | Website XN360 hiện phục vụ trên những loại thiết bị và độ phân giải màn hình nào (desktop, tablet, di động), và bản tái xây dựng có yêu cầu tương thích đa thiết bị cụ thể nào không? | `P1 - Cao` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng | Chưa có dữ liệu |
| `Q-005` | Giao diện | Bản tái xây dựng cần giữ nguyên bố cục/nhận diện thương hiệu hiện tại (`AS-IS`) hay cho phép thiết kế lại UI/UX (`TO-BE`) theo bộ tiêu chuẩn mới? | `P2 - Trung bình` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng | Chưa có dữ liệu |
| `Q-020` | Giao diện | **Bất nhất bộ lọc `Thời gian` tại `MOD-003` (`[CONFLICT]` đã giải quyết ở `RL-024`):** Trên `#qc` Bước 4 (`SCR-007`), `EV-003` / `FEAT-026` ghi `1`/`3`/`6`/`12 tháng gần nhất` + `Tự chọn` (mặc định **`3 tháng`**) trong khi `RL-023` / `FEAT-067` ghi nhầm **`30 ngày`**; tại Bước 5 (`SCR-008`), `EV-003` / `FEAT-027` ghi **`Tháng 10/2026`** trong khi `RL-023` ghi **`mặc định 6 tháng`**. | `P2 - Trung bình` | `CLOSED` | `OBSERVED` *(đã đối chiếu trực tiếp `RL-024`)* | `2026-11-27` | `RL-024` | `2026-11-27` | `EV-003`, `SCR-007`, `SCR-008`, `FEAT-026`, `FEAT-027`, `FEAT-067`, `TCR-009` | **[Đóng tại `RL-024` — Xác minh trực tiếp `VISUAL READ_ONLY` qua `/browser`]:** (1) Bước 4 có đúng **5 `<option>`** (`1`/`3`/`6`/`12 tháng gần nhất`, `Tự chọn`), mặc định **`3 tháng gần nhất`** (`432` điểm, `10/216` lần chạy, `14` dòng), **KHÔNG có tùy chọn `30 ngày`** (lỗi ghi chép ở `RL-023` đã được hiệu chỉnh theo `TCR-009`); chọn `Tự chọn` kế thừa dải ngày của preset ngay trước đó. (2) Bước 5 có **25 `<option>`** (`24` tháng dương lịch `11/2026→12/2024` + `Tự chọn…`), mặc định dropdown là **`Tháng 10/2026`**, còn khi chọn `Tự chọn…` thì 2 ô ngày tự khởi tạo cố định **`6 tháng gần nhất`** (`28/05–27/11/2026`). |

### 2.3. Nhóm Phân quyền

| Mã | Nhóm | Câu hỏi cần xác minh | Ưu tiên | Trạng thái | Nhãn tri thức | Ngày mở | Phiên phát sinh (`RL-XXX`) | Ngày đóng | Liên kết bằng chứng / Đối tượng | Ghi chú / Câu trả lời xác nhận |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Q-006` | Phân quyền | Hệ thống XN360 có bao nhiêu nhóm vai trò người dùng chính thức, và những vai trò/tài khoản kiểm thử nào sẽ được cấp phép cho hoạt động khảo sát chỉ đọc? | `P0 - Khẩn cấp` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng *(`SCOPE_AND_AUTHORIZATION.md`)* | **[Lịch sử `RL-005` — `2026-11-27`]:** Người dùng xác nhận được phép dùng tài khoản nhân viên được cấp khảo sát chỉ đọc; trước đó ghi nhận còn thiếu tổng số nhóm vai trò chính thức, vai trò cụ thể và các vai trò khác *(phần giả định nhiều nhóm vai trò bị `SUPERSEDED` bởi `RL-007`)*. **[Cập nhật `RL-007` — `2026-11-27`, trả lời một phần, giữ `OPEN`]:** Người dùng xác định website **không phân chia vai trò tài khoản**; **tài khoản nhân viên xét nghiệm** sau đăng nhập có thể **quản lý toàn bộ Lab** (mô hình tài khoản dùng chung phạm vi quản lý Lab; chưa kiểm chứng độc lập, không tự tạo nhiều `ROLE-XXX`). **Lý do giữ `OPEN`/`UNKNOWN`:** chưa có bằng chứng kiểm chứng độc lập trên hệ thống (`OBSERVED`/`VERIFIED`) về cơ chế phân quyền thực tế, chưa rõ ranh giới giữa quản lý Lab với quyền quản trị kỹ thuật/toàn hệ thống và các quyền chi tiết (xem/sửa/xóa/duyệt/phát hành — không suy luận quyền xem đồng nghĩa quyền ghi/duyệt/phát hành; cấm thử quyền trên Production). |
| `Q-007` | Phân quyền | Có khu vực quản trị hoặc chức năng nhạy cảm nào bị đặt vào vùng cấm khảo sát (`ACCESS_RESTRICTED`) và sẽ chỉ được cung cấp thông tin qua tài liệu thay thế không? | `P0 - Khẩn cấp` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng *(`SCOPE_AND_AUTHORIZATION.md`)* | Cập nhật `2026-11-27`: Đã xác nhận nguyên tắc chung không vượt quyền, không truy cập dữ liệu người khác, không tạo/sửa/xóa hay tạo giao dịch *(lịch sử giai đoạn Read-Only `RL-005`)*. **[Ghi chú chuyển tiếp `RL-008` — `2026-11-27`]:** Phương pháp hiện hành đã chuyển sang `Controlled Interactive Survey` (mọi thao tác nhóm B trên Production và nhóm C/D chỉ được xem xét sau khi chốt `Q-014`, `Q-015` và có phiếu phê duyệt 8 mục riêng theo `SCOPE_AND_AUTHORIZATION.md` Mục 3.1–3.3). **Còn thiếu:** danh sách cụ thể các khu vực quản trị/nhạy cảm bị loại trừ hoặc đặt vào vùng cấm (`ACCESS_RESTRICTED`) — giữ `OPEN`/`UNKNOWN`. |
| `Q-016` | Phân quyền | **Quản trị truy cập Production & Ranh giới Điều khoản (`[CONFLICT — CẦN XÁC MINH]`):** Điều khoản sử dụng công bố trên `https://xn360.cloud/dieu-khoan` (`Phiên bản 11`, hiệu lực `07/11/2026`, Mục A.5, A.6, A.12, B.2) nêu hạn chế đối với truy cập tự động, dịch ngược, sử dụng AI trên giao diện/công thức và áp dụng watermark/giới hạn lượt xem ISO/nhật ký 90 ngày, trong khi hồ sơ quản trị (`RL-005`, `RL-010`) đã ghi nhận tuyên bố ủy quyền của người dùng. | `P0 - Khẩn cấp` | `OPEN` | `OBSERVED` *(kèm `[CONFLICT — CẦN XÁC MINH]`)* | `2026-11-27` | `RL-013` | `—` | `EV-011`, `SCR-029`, `SCOPE_AND_AUTHORIZATION.md` | Bổ sung `RL-013`: Tạm dừng Lô 4. Cập nhật `RL-014`: Xác nhận chiến lược `CLEAN-ROOM INDEPENDENT RECONSTRUCTION`. **[Cập nhật `RL-015` — Chuẩn hóa Quản trị Production]:** Bảo lưu nguyên vẹn tuyên bố ủy quyền của người dùng trong hồ sơ quản trị (`RL-005`/`RL-010`) và **không yêu cầu người dùng xác nhận lại ủy quyền**; không tuyên bố đã kiểm tra độc lập hồ sơ tài liệu pháp lý (vì chưa có đợt rà soát tài liệu độc lập); **duy trì cổng kiểm soát truy cập Production hiện hành (`OPEN` / `BLOCKING`)** cho đến khi phạm vi và kiểm soát áp dụng được tài liệu hóa và đánh giá đầy đủ; **không mở rộng quyền truy cập Production** trong `RL-015`. |

### 2.4. Nhóm Dữ liệu

| Mã | Nhóm | Câu hỏi cần xác minh | Ưu tiên | Trạng thái | Nhãn tri thức | Ngày mở | Phiên phát sinh (`RL-XXX`) | Ngày đóng | Liên kết bằng chứng / Đối tượng | Ghi chú / Câu trả lời xác nhận |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Q-008` | Dữ liệu | Dự án tái xây dựng có bao gồm yêu cầu chuyển đổi/di chuyển dữ liệu (data migration) từ hệ thống XN360 hiện tại sang hệ thống mới không? | `P1 - Cao` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng | Chưa có dữ liệu |
| `Q-009` | Dữ liệu | Có yêu cầu đặc thù nào về lưu trữ lịch sử, lưu vết kiểm toán (audit log) hoặc bảo vệ dữ liệu cá nhân/dữ liệu nhạy cảm đối với dữ liệu nghiệp vụ của XN360 không? | `P1 - Cao` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng | Chưa có dữ liệu |
| `Q-014` | Dữ liệu | Những hồ sơ/dữ liệu thực hành nào trên `https://xn360.cloud/` được xác nhận rõ là dữ liệu học tập an toàn cho khảo sát tương tác, và tiêu chí/dấu hiệu nào giúp phân biệt tuyệt đối với dữ liệu bệnh nhân thật hoặc PII (nếu có)? | `P0 - Khẩn cấp` | `OPEN` | `UNKNOWN` | `2026-11-27` | `RL-008` | `—` | Không áp dụng *(`SCOPE_AND_AUTHORIZATION.md`)* | Bổ sung tại `RL-008`: Người dùng mô tả các hồ sơ là hồ sơ học tập (chưa kiểm chứng độc lập); không tự khẳng định mọi dữ liệu trên Production đều là dữ liệu giả lập — giữ `OPEN`/`UNKNOWN`. |
| `Q-019` | Dữ liệu | Đối với 7 phân hệ mở rộng `MOD-004`–`MOD-010` (Pha 6C Clean-Room), chủ dự án xác nhận nguồn cấp phép hợp pháp nào cho bộ tiêu chuẩn gốc (`ISO 15189:2022`/CLSI), bảng `TEa` ưu tiên (`CLIA`/`EFLM`/`RiliBÄK`), và quyết định có triển khai `MOD-007` Mô phỏng 3D hay tiếp tục giữ `DEFERRED`? | `P2 - Trung bình` | `OPEN` | `UNKNOWN` | `2026-11-27` | `RL-018` | `—` | `MOD-004_TO_MOD-010_DOCUMENTATION_BACKLOG.md`, `Q-016` | Bổ sung tại `RL-018`: Bảo đảm 100% nội dung tri thức & tiêu bản của Pha 6C tuân thủ bản quyền (`Clean-Room` / `CC BY 4.0` / nguồn công khai Chính phủ) và không sao chép tài sản biên soạn của XN360. |

### 2.5. Nhóm API

| Mã | Nhóm | Câu hỏi cần xác minh | Ưu tiên | Trạng thái | Nhãn tri thức | Ngày mở | Phiên phát sinh (`RL-XXX`) | Ngày đóng | Liên kết bằng chứng / Đối tượng | Ghi chú / Câu trả lời xác nhận |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Q-010` | API | Website XN360 có tích hợp với hệ thống nội bộ hoặc dịch vụ bên thứ ba nào không, và có tài liệu mô tả API/hợp đồng tích hợp hiện có để đối chiếu không? | `P1 - Cao` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng | Chưa có dữ liệu |
| `Q-011` | API | Bản tái xây dựng có cần giữ tương thích ngược với các điểm giao tiếp API hoặc hệ thống khách (client/đối tác) đang gọi vào XN360 không? | `P2 - Trung bình` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng | Chưa có dữ liệu |

### 2.6. Nhóm Kỹ thuật

| Mã | Nhóm | Câu hỏi cần xác minh | Ưu tiên | Trạng thái | Nhãn tri thức | Ngày mở | Phiên phát sinh (`RL-XXX`) | Ngày đóng | Liên kết bằng chứng / Đối tượng | Ghi chú / Câu trả lời xác nhận |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `Q-012` | Kỹ thuật | Môi trường nào được phê duyệt cho việc khảo sát an toàn (môi trường Staging/UAT hay Production ở chế độ chỉ đọc nghiêm ngặt) và đường dẫn truy cập hợp lệ là gì? | `P0 - Khẩn cấp` | `OPEN` | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | Không áp dụng *(`SCOPE_AND_AUTHORIZATION.md`)* | Cập nhật `2026-11-27` (`RL-006` — **trả lời một phần**, giữ `OPEN`): Người dùng xác nhận URL hợp lệ là `https://xn360.cloud/`, môi trường **`PRODUCTION`** và chế độ chỉ đọc nghiêm ngặt (không thay đổi dữ liệu thật); vòng khảo sát đầu tiên giới hạn ở trang đăng nhập, trang chủ sau khi người dùng tự đăng nhập và tên menu/phân hệ/cấu trúc điều hướng. **[Ghi chú chuyển tiếp `RL-008` — `2026-11-27`]:** Phương pháp khảo sát hiện hành là `Controlled Interactive Survey` (vòng đầu vẫn thuần `READ_ONLY`; mọi thao tác nhóm B trên Production và nhóm C/D chỉ được xem xét sau khi chốt `Q-014`, `Q-015` và có phiếu phê duyệt 8 mục riêng). **Lý do giữ `OPEN`/`UNKNOWN` (không chuyển `CLOSED`):** đây là thông tin do người dùng xác nhận, chưa được quan sát/kiểm chứng độc lập (`OBSERVED`/`VERIFIED`), chưa có `EV-XXX` và chưa có quy định khung giờ/giới hạn tốc độ truy cập an toàn trên Production. |
| `Q-013` | Kỹ thuật | Có ràng buộc nào về hạ tầng triển khai, ngôn ngữ/công nghệ mục tiêu, hiệu năng, bảo mật hoặc mốc thời gian nghiệm thu cho giai đoạn tái xây dựng không? | `P1 - Cao` | `OPEN` *(PROPOSED BASELINE ACCEPTED FOR DESIGN)* | `UNKNOWN` | `2026-11-27` | Chờ gán `RL-XXX` | `—` | `REBUILD_PLAN.md`, `INDEPENDENT_ARCHITECTURE.md` | Cập nhật `RL-014`: Ghi nhận đề xuất stack `TO-BE`. **[Cập nhật `RL-015` — `PROPOSED BASELINE ACCEPTED FOR DESIGN`, giữ `OPEN`]:** Ghi nhận nền tảng công nghệ đề xuất được chấp nhận làm cơ sở thiết kế (`React + TypeScript`, `Python + FastAPI`, `PostgreSQL`, `SQLAlchemy`, `NumPy + SciPy`, `Apache ECharts`, `OAuth2/OIDC + RBAC`, `Pytest + Playwright`, `Docker`, `GitHub Actions`). Giữ toàn bộ `ADR-001`–`ADR-009` ở trạng thái **`PROPOSED`** cho đến khi có phê duyệt kiến trúc riêng; **không hiểu đây là phê duyệt triển khai mã nguồn (`GĐ 6`)**. |

---

## 3. Thống kê nhanh câu hỏi mở

| Nhóm | Tổng số | `OPEN` | `WAITING_INPUT` | `ANSWERED_UNVERIFIED` | `CLOSED` | `DEPRECATED` |
| --- | ---: | ---: | ---: | ---: | ---: | ---: |
| Nghiệp vụ | 6 | 5 | 0 | 0 | 1 | 0 |
| Giao diện | 3 | 2 | 0 | 0 | 1 | 0 |
| Phân quyền | 3 | 3 | 0 | 0 | 0 | 0 |
| Dữ liệu | 4 | 4 | 0 | 0 | 0 | 0 |
| API | 2 | 2 | 0 | 0 | 0 | 0 |
| Kỹ thuật | 2 | 2 | 0 | 0 | 0 | 0 |
| **Tổng cộng** | **20** | **18** | **0** | **0** | **2** | **0** |
