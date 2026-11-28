# SITEMAP COVERAGE — Kiểm kê và Theo dõi Độ phủ Khảo sát XN360

Tài liệu này dùng để kiểm kê toàn bộ phân hệ (`MOD`), trang/URL, màn hình (`SCR`), chức năng (`FEAT`) theo vai trò (`ROLE`) và theo dõi mức độ bao phủ khảo sát website XN360 theo đúng **Traceability** và **Survey Completion Criteria** trong `MASTER_PROMPT.md` (Mục 11, 12).

> **Trạng thái hiện tại (`2026-11-27` — `FINAL MASTER SURVEY: CLOSED` tại `RL-024`, giữ nguyên cổng `Q-014`/`Q-016` cho thao tác ghi & Tab 2–8):**
> - Đã hoàn tất chiến dịch khảo sát toàn diện thuần `VISUAL READ_ONLY` không JS trên cả **`10` phân hệ (`MOD-001`–`MOD-010`)**, **`7` tuyến SSR cấp 1 + `3` lớp tuyến SSR con** và **Responsive 3 breakpoint** (Desktop / Tablet `768×1024` / Mobile `390×844`), kiểm kê **`24` phân hệ con (`SUB-001`–`SUB-024`)**, **`48` màn hình (`SCR-001`–`SCR-048`, `39/48` `OBSERVED` `81.3%`)**, **`53` thành phần (`UI-001`–`UI-053`, `48/53` `OBSERVED` `90.6%`)**, **`72` chức năng (`FEAT-001`–`FEAT-072`, `49/72` `OBSERVED` `68.1%`, `21` `ACCESS_RESTRICTED`, `2` `UNKNOWN`)**, **`10` quy trình (`WF-001`–`WF-010`)**, **`18` quy tắc nghiệp vụ (`BR-001`–`BR-018`)** và **`6` thuật toán (`ALG-001`–`ALG-006`)**.
> - Tuân thủ điều kiện hoàn thành nghiêm ngặt: **KHÔNG** phân hệ nào được gắn `FUNCTION-LEVEL SURVEYED` / `COMPLETE` khi vẫn còn trang con/chức năng bị khóa ghi hoặc chưa khảo sát (cả `10/10` phân hệ giữ `PARTIAL`; chiến dịch khảo sát `VISUAL READ_ONLY` chính thức đánh dấu **`CLOSED`**). Chi tiết 7 bảng kiểm kê nằm tại `01_Research/FUNCTION_LEVEL_INVENTORY.md`.

---

## 1. Quy ước Tách biệt Trạng thái Tiến độ và Nhãn Tri thức

Tuyệt đối không dùng lẫn **Trạng thái tiến độ khảo sát** với **Nhãn độ tin cậy tri thức**, và **không đưa `ACCESS_RESTRICTED` vào nhóm trạng thái tiến độ**.

### 1.1. Trạng thái tiến độ khảo sát (Work Progress)
| Mã trạng thái | Ý nghĩa |
| --- | --- |
| `SURVEYED` | Đã hoàn tất quan sát các phần trong phạm vi quyền cho phép của đối tượng. |
| `IN_PROGRESS` | Đang khảo sát dở dang trong phiên hiện tại hoặc cần thêm phiên tiếp theo. |
| `NOT_STARTED` | Đã phát hiện sự tồn tại (qua menu/tài liệu) nhưng chưa bắt đầu khảo sát. |
| `BLOCKED` | Tạm dừng do rào cản kỹ thuật/xác thực/quyền truy cập/rủi ro tác dụng phụ (cần Stop-and-Ask). |
| `OUT_OF_SCOPE` | Nằm ngoài phạm vi khảo sát theo phê duyệt tại `SCOPE_AND_AUTHORIZATION.md`. |

### 1.2. Nhãn độ tin cậy tri thức (Knowledge / Evidence Status — theo `MASTER_PROMPT.md` Mục 6)
| Nhãn | Ý nghĩa tóm tắt |
| --- | --- |
| `VERIFIED` | Đã xác minh nhất quán qua tối thiểu 2 nguồn hoặc 2 điểm đối chiếu độc lập, có thể kiểm tra (`EV-XXX`). |
| `OBSERVED` | Đã quan sát trực tiếp 1 nguồn hợp lệ, có mã `EV-XXX`, chưa đủ điều kiện đối chiếu độc lập cho `VERIFIED`. |
| `INFERRED` | Suy luận hợp lý từ dữ liệu `OBSERVED`/`VERIFIED`; bắt buộc nêu căn cứ `EV-XXX` và mở `Q-XXX` xác minh. |
| `UNKNOWN` | Chưa có dữ liệu quan sát hoặc chưa đủ căn cứ kết luận. |
| `ACCESS_RESTRICTED` | Không thể/không được phép tiếp cận hợp lệ do giới hạn quyền hoặc cơ chế xác thực. |

### 1.3. Quy tắc xử lý `UNKNOWN`, `INFERRED` và `CONFLICT`
- **`UNKNOWN`:** Giữ nguyên trong mẫu số phạm vi khảo sát (nếu không thuộc `OUT_OF_SCOPE`), ghi nhận đầy đủ tại Mục 4.1, tuyệt đối không tự điền giả định và mở `Q-XXX` tại `OPEN_QUESTIONS.md` khi cần chủ dự án làm rõ.
- **`INFERRED`:** Không tính vào tử số **Tỷ lệ xác minh tri thức**, liệt kê đầy đủ tại Mục 4.3, bắt buộc ghi rõ căn cứ `EV-XXX` và gắn `Q-XXX` để kiểm chứng thực tế.
- **`CONFLICT` (Mâu thuẫn bằng chứng):** Không tự ý xóa bản ghi cũ và **không đổi sang `ACCESS_RESTRICTED`**. Hạ nhãn đối tượng về `OBSERVED` kèm ghi chú `[CONFLICT — CẦN XÁC MINH]` (không gắn `VERIFIED`), liệt kê cả hai bằng chứng (`EV-cũ` vs `EV-mới`) tại Mục 4.3, mở `Q-XXX` và kích hoạt **Stop-and-Ask Protocol**.

---

## 2. Bảng kiểm kê tổng hợp (Module / Trang / Màn hình / URL / Chức năng)

> **Quy tắc nhập liệu:** Chỉ điền dòng mới khi có quan sát hợp lệ hoặc tài liệu chính thức từ chủ dự án. Không tự điền tên module, URL, vai trò hay chức năng giả định của XN360. Mọi tham số URL chứa dữ liệu nhạy cảm phải thay bằng `[REDACTED]`.

| Mã Module | Mã Màn hình | Mã Chức năng | Tên trang / Màn hình / Chức năng (`AS-IS`) | Mẫu URL / Route (`AS-IS`) | Vai trò (`ROLE-XXX`) | Trạng thái tiến độ | Nhãn tri thức | Trạng thái vòng đời | Mã bằng chứng (`EV-XXX`) | Câu hỏi mở (`Q-XXX`) | Ghi chú |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| *(Khởi tạo)* | — | — | *(Chưa có dữ liệu khảo sát thực tế về XN360 — mốc khởi tạo)* | — | — | `NOT_STARTED` | `UNKNOWN` | `SUPERSEDED` *(từ `2026-11-27`, `RL-012`)* | — | — | Giữ dấu vết lịch sử khởi tạo |
| `MOD-001` | `SCR-001`, `002`, `029` | `FEAT-001`–`009`, `070`–`072` | **Trang chủ, Khung ứng dụng, 7 tuyến SSR, Responsive & Pháp lý (`/dieu-khoan`)** | `#trangchu`, `/dieu-khoan` | Tài khoản đã đăng nhập *(gói `Miễn phí`)* / Công khai | `CLOSED` *(PARTIAL)* | `OBSERVED` *(7/12 `FEAT`; `SCR-002` `UNKNOWN`)* | `ACTIVE` | `EV-001`, `EV-011`, `RL-023`–`024` | `Q-006`, `Q-016` | Đủ 7 thẻ Bento, 14 liên kết ngoài, hành vi in-memory `UI-003` (`FEAT-071`), vỏ tối giản `/dieu-khoan`, Responsive Bottom Bar `UI-053` (`FEAT-072`); `SCR-002` & nút C-write khóa |
| `MOD-002` | `SCR-003`, `030`–`036` | `FEAT-010`–`021`, `065`, `068` | **Phần mềm xác nhận phương pháp** (`8` chuẩn CLSI; khảo sát sâu Tab 1 `EP15-A3` & 3 mức QC) | `#xacnhan` | Tài khoản đã đăng nhập | `IN_PROGRESS` *(PARTIAL)* | `OBSERVED` *(5/14 `FEAT`; 9 `ACCESS_RESTRICTED`)* | `ACTIVE` | `EV-001`, `EV-002`, `EV-011`, `RL-022`–`023` | `Q-001` *(CLOSED)*, `Q-014`, `Q-016` | Mục 2–8 (`SCR-030`–`036`) & nút ghi bị chặn bởi `Q-014`/`Q-016` |
| `MOD-003` | `SCR-004`–`008` | `FEAT-022`–`032`, `066`, `067` | **Phần mềm nội kiểm (IQC)** (`5` bước `CLSI C24`/`Westgard`/`Sigma`, `4` danh mục con, `UI-049`–`050` trên `Lab mẫu`) | `#qc` | Tài khoản đã đăng nhập | `IN_PROGRESS` *(PARTIAL)* | `OBSERVED` *(9/13 `FEAT`; 4 `ACCESS_RESTRICTED`)* | `ACTIVE` | `EV-001`, `EV-003`, `RL-022`–`024` | `Q-001` *(CLOSED)*, `Q-020` *(CLOSED)*, `Q-016` | Đã xác minh bộ lọc Thời gian B4 (`3 tháng gần nhất`) & B5 (`Tháng 10/2026`, `Tự chọn…` 6 tháng); modal ghi & `Tính` khóa |
| `MOD-004` | `SCR-009`–`014` | `FEAT-033`–`040`, `069` | **Hệ thống ISO 15189** (`190` TL, `31` QT + `3` ST, `108` tham số `PL-03`, `169` tiêu chí `PL-06`, 2 nhánh lỗi `Tra điều khoản`) | `#tailieu` | Tài khoản đã đăng nhập | `IN_PROGRESS` *(PARTIAL)* | `OBSERVED` *(8/9 `FEAT`; 1 `ACCESS_RESTRICTED`)* | `ACTIVE` | `EV-001`, `EV-004`, `EV-011`, `RL-022`–`024` | `Q-016` | Ghi nhận `PL-03`/`PL-06` tăng bộ đếm ISO (`1.252→1.254`), `TS-83..92` trước `TS-80..82`; gói trả phí `PL-01` & video khóa |
| `MOD-005` | `SCR-015`–`017`, `037`–`039`, `041` | `FEAT-041`–`046` | **Tiêu bản** (`154` ĐT / `730` tiêu bản đủ `4` ngành + landing `Luyện đọc` + SSR `/tieu-ban`) | `#tieuban`, `/tieu-ban` | Đăng nhập / Công khai | `IN_PROGRESS` *(PARTIAL)* | `OBSERVED` *(5/6 `FEAT`; 1 `ACCESS_RESTRICTED`)* | `ACTIVE` | `EV-001`, `EV-005`, `EV-011`, `RL-022`–`024` | `Q-016` | Đã mở 4/4 ngành & 4 mẫu chi tiết gồm `Kí sinh trùng`, Lightbox `<details>` không đóng bằng `Escape`; phiên động `Luyện đọc` khóa |
| `MOD-006` | `SCR-018`–`020`, `042` | `FEAT-047`–`050` | **Thư viện xét nghiệm** (`778` XN đủ `6` ngành / `56` nhóm, `Tìm xét nghiệm`, `Glucose` & `HIV`, SSR `/xet-nghiem`) | `#xetnghiem`, `/xet-nghiem` | Đăng nhập / Công khai | `IN_PROGRESS` *(PARTIAL)* | `OBSERVED` *(4/4 `FEAT`)* | `ACTIVE` | `EV-001`, `EV-006`, `RL-022`–`023` | `Q-016` | Giữ `PARTIAL` do mới mở mẫu `2/778` trang chi tiết |
| `MOD-007` | `SCR-021`, `022`, `043` | `FEAT-051`–`054` | **Mô phỏng 3D** (`4` bài tĩnh đầy đủ `Calci`/`Anti-HCV`/`FT4`/`TSH` + SSR `/mo-phong`) | `#mophong`, `/mo-phong` | Đăng nhập / Công khai | `IN_PROGRESS` *(PARTIAL)* | `OBSERVED` *(2/4 `FEAT`; 2 `ACCESS_RESTRICTED`)* | `ACTIVE` | `EV-001`, `EV-007`, `RL-022`–`024` | `Q-016` | `Calci` dùng cột `Độ hấp thụ thay đổi`; WebGL nội bộ (cấm JS) & chạy động `Tự chạy`/kéo-thả giữ `ACCESS_RESTRICTED` |
| `MOD-008` | `SCR-023`–`025` | `FEAT-055`–`058` | **Văn bản** (`29` văn bản SPA + SSR `/van-ban`, lọc hiệu lực & `Tìm văn bản`, mẫu `33/2026/TT-BYT`) | `#vanban`, `/van-ban` | Đăng nhập / Công khai | `IN_PROGRESS` *(PARTIAL)* | `OBSERVED` *(4/4 `FEAT`)* | `ACTIVE` | `EV-001`, `EV-008`, `RL-022` | `Q-016` | Giữ `PARTIAL` do mới mở mẫu `1/29` chi tiết & không bấm tải `.doc` ngoài |
| `MOD-009` | `SCR-026`, `040`, `044` | `FEAT-059`–`060` | **Tin tức & sự kiện** (`0` tin mới, `0` sự kiện — SPA `#tin` & SSR `/tin` đều xếp Sự kiện trước Tin mới) | `#tin`, `/tin` | Đăng nhập / Công khai | `IN_PROGRESS` *(PARTIAL — Empty)* | `OBSERVED` *(1/2 `FEAT`; 1 `UNKNOWN`)* | `ACTIVE` | `EV-001`, `EV-009`, `RL-023`–`024` | — | Trạng thái rỗng trên Production; `SCR-040` giữ `UNKNOWN` |
| `MOD-010` | `SCR-027`, `028`, `045` | `FEAT-061`–`064` | **Bài viết** (`16` bài lọc đủ `4` chuyên mục, mẫu `biotin` 12 mục lục, SSR `/bai-viet`) | `#baiviet`, `/bai-viet` | Đăng nhập / Công khai | `IN_PROGRESS` *(PARTIAL)* | `OBSERVED` *(4/4 `FEAT`)* | `ACTIVE` | `EV-001`, `EV-010`, `RL-022`–`023` | `Q-016` | Giữ `PARTIAL` do mới mở mẫu `1/16` chi tiết bài viết |

*(Lưu ý phụ: Các tiện ích header/footer quan sát được trên `SCR-001` gồm `Góp ý / Hỏi đáp`, `Đổi mật khẩu`, `Đăng xuất`, `Điều khoản sử dụng` (`/dieu-khoan#dieu-khoan`) và `Chính sách dữ liệu` (`/dieu-khoan#du-lieu`) — chưa kích hoạt và sẽ được phân loại ở `AUTO-002`/`AUTO-004`.)*

---

## 3. Công thức và Theo dõi Mức độ Bao phủ

### 3.1. Công thức chuẩn bắt buộc

- **Tổng đối tượng thuộc phạm vi khảo sát (`In-Scope`)** `= Tổng đối tượng phát hiện − Số đối tượng OUT_OF_SCOPE`
  *(Các mục `OUT_OF_SCOPE` **không nằm trong mẫu số** nhưng vẫn được thống kê ở cột riêng để minh bạch phạm vi).*
- **Tỷ lệ hoàn thành khảo sát (%)** `= (Số đối tượng có trạng thái tiến độ SURVEYED / Tổng đối tượng thuộc phạm vi khảo sát) × 100%`
- **Tỷ lệ xác minh tri thức (%)** `= (Số đối tượng có nhãn tri thức OBSERVED hoặc VERIFIED / Tổng đối tượng thuộc phạm vi khảo sát) × 100%`
- **Nguyên tắc bảo toàn rào cản:** Các đối tượng có trạng thái tiến độ **`BLOCKED`** hoặc nhãn tri thức **`ACCESS_RESTRICTED`** vẫn nằm trong mẫu số `In-Scope` (trừ khi chủ dự án chính thức chuyển sang `OUT_OF_SCOPE`) và **bắt buộc được thống kê riêng**, tuyệt đối không âm thầm loại bỏ.
- Khi mẫu số `= 0`, ghi `N/A (0%)` và ghi rõ chưa xác định quy mô thực tế (`UNKNOWN`).

### 3.2. Chỉ số bao phủ tổng hợp riêng theo `MOD`, `SCR` và `FEAT`

| Loại đối tượng | Tổng phát hiện | `OUT_OF_SCOPE` | Thuộc phạm vi (`In-Scope`) | `SURVEYED` | `IN_PROGRESS` | `NOT_STARTED` | `BLOCKED` | `VERIFIED` | `OBSERVED` | `INFERRED` | `UNKNOWN` | `ACCESS_RESTRICTED` | `CONFLICT` | Tỷ lệ hoàn thành khảo sát (%) | Tỷ lệ xác minh tri thức (%) |
| --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| Phân hệ (`MOD`) | 10 | 0 | 10 | 0 *(0 đạt `FUNCTION-LEVEL SURVEYED`)* | 10 *(PARTIAL)* | 0 | 0 | 0 | 10 *(mức tổng quan/đại diện)* | 0 | 0 *(phần con còn `UNKNOWN`)* | 0 | 1 *(`Q-016`)* | `0.0%` (`0/10` đầy đủ; `10/10` `PARTIAL`) | `100.0%` *(cấp khung)* / xem 10 chỉ số tại `COVERAGE_AUDIT.md` |
| Màn hình (`SCR`) | 48 | 0 | 48 | 39 | 0 | 2 | 7 | 0 | 39 | 0 | 2 | 7 | 1 *(`SCR-029`)* | `81.3%` (`39/48`) | `81.3%` (`39/48` `OBSERVED`; `0%` `VERIFIED`) |
| Thành phần (`UI`) | 53 | 0 | 53 | 48 | 0 | 5 | 0 | 0 | 48 | 0 | 5 | 0 | 0 | `90.6%` (`48/53`) | `90.6%` (`48/53`) |
| Chức năng (`FEAT`) | 72 | 0 | 72 | 49 | 0 | 2 | 21 | 0 | 49 | 0 | 2 | 21 | 0 | `68.1%` (`49/72`) | `68.1%` (`49/72` `OBSERVED`; `0%` `VERIFIED`) |

### 3.3. Độ phủ chi tiết 6 Chiều theo từng Phân hệ (`MOD`) — Đồng bộ `FUNCTION_LEVEL_INVENTORY.md` (`RL-024 FINAL CLOSEOUT`)

| Mã Module | Tên phân hệ (`AS-IS`) | Trạng thái sâu | Page Coverage (`SCR`) | Component Coverage (`UI`) | Function Coverage (`FEAT`) | Workflow Coverage (`WF`) | Evidence Coverage | Restricted / Uninspected | Bằng chứng (`EV-XXX`) |
| --- | --- | --- | --- | --- | --- | --- | --- | --- | --- |
| `MOD-001` | Trang chủ, Khung & Pháp lý | `PARTIAL` | `2/3` (`66.7%`) | `8/10` (`80.0%`) | `7/12` (`58.3%`) | `1/2` (`50.0%`) | `7/7` (`100%`) | `5/12` | `EV-001`, `EV-011`, `RL-023`–`024` |
| `MOD-002` | Xác nhận phương pháp (`#xacnhan`) | `PARTIAL` | `1/8` (`12.5%`) | `11/12` (`91.7%`) | `5/14` (`35.7%`) | `1/2` (`50.0%`) | `5/5` (`100%`) | `9/14` | `EV-001`, `EV-002`, `EV-011`, `RL-022`–`024` |
| `MOD-003` | Nội kiểm IQC (`#qc`) | `PARTIAL` | `5/5` (`100%`) | `11/13` (`84.6%`) | `9/13` (`69.2%`) | `1/1` (`100%` *khung*) | `9/9` (`100%`) | `4/13` | `EV-001`, `EV-003`, `RL-022`–`024` |
| `MOD-004` | Hệ thống ISO 15189 (`#tailieu`) | `PARTIAL` | `6/6` (`100%`) | `7/7` (`100%`) | `8/9` (`88.9%`) | `1/1` (`100%` *tra cứu/lọc*) | `8/8` (`100%`) | `1/9` | `EV-001`, `EV-004`, `EV-011`, `RL-022`–`024` |
| `MOD-005` | Tiêu bản (`#tieuban`, `/tieu-ban`) | `PARTIAL` | `8/8` (`100%`) | `5/5` (`100%`) | `5/6` (`83.3%`) | `1/2` (`50.0%`) | `5/5` (`100%`) | `1/6` | `EV-001`, `EV-005`, `RL-022`–`024` |
| `MOD-006` | Thư viện xét nghiệm (`#xetnghiem`, `/xet-nghiem`) | `PARTIAL` | `4/4` *(loại trang + SSR)* | `2/2` (`100%`) | `4/4` (`100%`) | `1/1` (`100%` *tra cứu*) | `4/4` (`100%`) | `0/4` | `EV-001`, `EV-006`, `RL-022`–`024` |
| `MOD-007` | Mô phỏng 3D (`#mophong`, `/mo-phong`) | `PARTIAL` | `3/3` *(loại trang + SSR)* | `2/2` *(tĩnh)* | `2/4` (`50.0%`) | `1/1` (`100%` *khung 4/4 bài*) | `2/2` (`100%`) | `2/4` | `EV-001`, `EV-007`, `RL-022`–`024` |
| `MOD-008` | Văn bản (`#vanban` / `/van-ban`) | `PARTIAL` | `4/4` *(loại trang + SSR chi tiết)* | `1/1` (`100%`) | `4/4` (`100%`) | `1/1` (`100%` *lọc/tìm/xem*) | `4/4` (`100%`) | `0/4` | `EV-001`, `EV-008`, `RL-022`, `RL-024` |
| `MOD-009` | Tin tức & sự kiện (`#tin`, `/tin`) | `PARTIAL` *(Empty)* | `2/3` (`66.7%`) | `1/1` *(gộp `UI-048`)* | `1/2` (`50.0%`) | `0/0` (`N/A`) | `1/1` (`100%`) | `1/2` | `EV-001`, `EV-009`, `RL-023`–`024` |
| `MOD-010` | Bài viết (`#baiviet`, `/bai-viet`) | `PARTIAL` | `4/4` *(loại trang + SSR chi tiết)* | *(gộp `UI-048`)* | `4/4` (`100%`) | `1/1` (`100%` *lọc & đọc*) | `4/4` (`100%`) | `0/4` | `EV-001`, `EV-010`, `RL-022`–`024` |

*(Ghi chú: Tương tự có thể bổ sung bảng con theo `FEAT` cho từng `MOD` khi bắt đầu có dữ liệu khảo sát thực tế).*

### 3.4. Độ phủ theo Vai trò người dùng (`ROLE`)

| Mã vai trò (`ROLE-XXX`) | Tên vai trò (`AS-IS`) | Trạng thái phê duyệt tài khoản | `MOD` thuộc phạm vi | `SCR` `In-Scope` | `SCR` `SURVEYED` | `SCR` `BLOCKED` | `SCR` `OBSERVED`/`VERIFIED` | `SCR` `ACCESS_RESTRICTED` | Hoàn thành khảo sát (%) | Xác minh tri thức (%) | Ghi chú |
| --- | --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | --- |
| *(Chưa khai báo)* | `UNKNOWN` | `WAITING_INPUT` | 0 | 0 | 0 | 0 | 0 | 0 | `N/A (0%)` | `N/A (0%)` | Chờ danh sách vai trò tại `SCOPE_AND_AUTHORIZATION.md` |

---

## 4. Danh mục Vùng Chưa khảo sát, Bị chặn/Giới hạn quyền và Chưa xác minh

Các bảng dưới đây phục vụ trực tiếp **Tiêu chí hoàn tất khảo sát** (`MASTER_PROMPT.md` Mục 12). Tuân thủ **Append-Only**: không xóa bản ghi cũ; khi trạng thái thay đổi, cập nhật trạng thái hoặc đánh dấu `SUPERSEDED`/`DEPRECATED` kèm ngày và lý do.

### 4.1. Khu vực / Chức năng chưa khảo sát (`NOT_STARTED` / `UNKNOWN`)

| Mã liên kết (`MOD`/`SCR`/`FEAT`) | Mô tả khu vực chưa khảo sát | Nguồn phát hiện | Lý do chưa khảo sát | Phiên dự kiến (`RL-XXX`) | Mã câu hỏi mở (`Q-XXX`) |
| --- | --- | --- | --- | --- | --- |
| *(Khởi tạo)* | Toàn bộ website XN360 chưa được khảo sát *(mốc khởi tạo — `SUPERSEDED` từng phần từ `RL-012` khi đã quan sát `SCR-001`)* | Khởi tạo dự án | Chưa có ủy quyền phạm vi và phê duyệt bắt đầu khảo sát *(lịch sử)* | Chưa ấn định | `Q-001`, `Q-012` |
| `SCR-002` | Trang đăng nhập `https://xn360.cloud/` | `EV-001` (`RL-012`) | Phiên trình duyệt của người dùng đã đăng nhập sẵn vào `#trangchu`; không bấm `Đăng xuất` để tránh ngắt phiên | Chờ phiên phù hợp | `Q-006`, `Q-012` |
| `MOD-002`–`MOD-010` | Nội dung chi tiết bên trong 9 phân hệ đã phát hiện trên sidebar *(mốc `RL-012` — `SUPERSEDED` bởi `RL-013` khi đã khảo sát đủ 10 phân hệ ở mức đại diện/chức năng cơ bản)* | `EV-001` (`RL-012`) | Đã hoàn tất Lô 1–3 (`EV-002`–`EV-011`); phần còn thiếu được tách chi tiết bên dưới | `RL-013` | `Q-001` |
| `SCR-030`–`SCR-036` (`MOD-002`) | 7 tab xác nhận CLSI (Mục 2–8: `MU`, `EP06`, `EP28`, `EP17`, `EP12`, `EP09`, `EP26/31`) | `EV-002` (`RL-013`) | Nguy cơ ghi đè trạng thái `Tiếp tục làm việc` trên `Hồ sơ 1` & chưa chốt `Q-014`/`Q-016` | Chờ chốt `Q-014`, `Q-016` | `Q-014`, `Q-016` |
| `SCR-014`, `SCR-017`, `SCR-037`–`SCR-039`, `FEAT-029`, `FEAT-039`, `FEAT-050`, `FEAT-053`–`054`, `FEAT-058`, `FEAT-064` | Lô 4 đọc sâu còn lại (`#tailieu/PL-03`, 3 ngành Tiêu bản + `Luyện đọc`, tìm kiếm trực tiếp, 4 danh mục con Bước 1 `#qc`, WebGL 3D & nút `Tự chạy`, lọc chuyên mục Bài viết) | `EV-003`–`EV-010` (`RL-013`) | Tạm dừng Lô 4 theo Stop-and-Ask do phát hiện Điều khoản A.5/A.12 (cấm tự động/reverse-engineering, giới hạn tốc độ ISO & log 90 ngày) và giới hạn cấm JS (WebGL) | Chờ chốt `Q-016` | `Q-016` |
| `SCR-040` (`MOD-009`) | Danh sách có dữ liệu & trang chi tiết Tin tức/Sự kiện | `EV-009` (`RL-013`) | Trang Production hiện ở trạng thái rỗng (`0` tin, `0` sự kiện); cấm tạo dữ liệu giả lập | Không ấn định | `Q-001` |

### 4.2. Khu vực / Chức năng bị chặn (`BLOCKED`) hoặc giới hạn quyền (`ACCESS_RESTRICTED`)

| Mã liên kết (`MOD`/`SCR`/`FEAT`) | Mô tả khu vực | Trạng thái tiến độ (`BLOCKED`) | Nhãn tri thức (`ACCESS_RESTRICTED` / `UNKNOWN`) | Cơ chế chặn (`401`/`403`/`429`/`5xx`/2FA/CAPTCHA/Vai trò) | Vai trò/quyền cần có (`ROLE-XXX`) | Mã phiên (`RL-XXX`) | Mã câu hỏi mở (`Q-XXX`) |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `FEAT-006`–`008`, `FEAT-013`–`017`, `FEAT-028`, `FEAT-030`, `FEAT-065` | Toàn bộ thao tác ghi/xóa/tài khoản (Nhóm C/D: `+ Hồ sơ mới`, `Đổi tên`, `Chốt hồ sơ`, `Xóa trắng`, `+ Thêm mức`/`Xóa mức`, `+ Tạo Lab`, `Thiết lập/sửa`, `Góp ý`, `Đổi mật khẩu`, `Đăng xuất`) | `BLOCKED` | `ACCESS_RESTRICTED` | Chính sách Production `READ_ONLY` (Nhóm B/C/D bị khóa mặc định khi chưa có `Q-014`/`Q-015`/phiếu 8 mục) | Phê duyệt riêng từng thao tác (`ACT-XXX`) | `RL-013` | `Q-014`, `Q-015` |
| `FEAT-040` (`MOD-004`) | Tính năng gói trả phí (`PL-01` tự đánh giá, theo dõi lộ trình, ghi chú từng tài liệu nêu tại A.2) | `BLOCKED` | `ACCESS_RESTRICTED` | Giới hạn gói tài khoản `• Miễn phí` | Gói trả phí | `RL-013` | `Q-006`, `Q-016` |
| `MOD-001`–`MOD-010` *(Lô 4)* | Tạm dừng duyệt tự động sâu bổ sung (Lô 4) | `BLOCKED` | `OBSERVED` `[CONFLICT]` | Điều khoản sử dụng `Phiên bản 11` Mục A.5 & A.12 (cấm bot/reverse-engineering/AI, giới hạn lượt xem ISO theo phút/ngày) | Xác nhận chủ sở hữu IP / miễn trừ văn bản hoặc chuyển clean-room | `RL-013` | `Q-016` |

### 4.3. Hạng mục chưa xác minh (`INFERRED` và `CONFLICT`)

| Mã liên kết (`MOD`/`SCR`/`FEAT`) | Loại (`INFERRED` / `CONFLICT`) | Nội dung đang suy luận hoặc điểm mâu thuẫn | Nhãn tri thức hiện tại | Căn cứ / Bằng chứng (`EV-XXX`) | Điểm cần kiểm chứng thêm | Mã câu hỏi mở (`Q-XXX`) | Trạng thái vòng đời |
| --- | --- | --- | --- | --- | --- | --- | --- |
| `SCR-029` / `SCOPE_AND_AUTHORIZATION.md` | `CONFLICT` | Khai báo ủy quyền vận hành từ người dùng (`RL-005`/`RL-010`) mâu thuẫn với Điều khoản A.5 & A.12 trên website (`Phiên bản 11`, cấm tự động/reverse-engineering/đưa UI vào AI) | `OBSERVED` `[CONFLICT — CẦN XÁC MINH]` | `EV-011` vs `RL-005`/`RL-010` | Xác nhận quyền sở hữu IP hoặc phê duyệt lộ trình clean-room | `Q-016` | `CONFLICT` |
| `SCR-007`, `SCR-008` (`FEAT-026`, `027`, `067`) | `CONFLICT` *(ĐÃ GIẢI QUYẾT `RL-024`)* | Bất nhất tài liệu giữa `EV-003` (`3 tháng`, `Tháng 10/2026`) và ghi chép `RL-023` (`"30 ngày"`, `"mặc định 6 tháng"`) | `OBSERVED` *(đã xác minh trực tiếp `RL-024`)* | `EV-003`, `RL-024`, `TCR-009` | Đã xác minh: B4 mặc định `3 tháng gần nhất` (không có `30 ngày`, `Tự chọn` kế thừa preset); B5 mặc định `Tháng 10/2026`, còn `Tự chọn…` khởi tạo 6 tháng | `Q-020` *(CLOSED)* | `RESOLVED_IN_RL-024` |
| `ALG-001`–`ALG-003`, `ALG-005`, `WF-002` | `INFERRED` | Logic cài đặt công thức server-side (`ANOVA`, `Grubbs`, 6 kịch bản `EP15-A3`, quy tắc Westgard qua mốc đổi lô) | `INFERRED` | `EV-002`, `EV-003`, `EV-011` | Chỉ quan sát I/O UI & mô tả; không xác minh mã nguồn server | `Q-002`, `Q-016` | `ACTIVE` |

---

## 5. Danh sách kiểm tra Hoàn tất Khảo sát (Survey Completion Gate)

Chỉ được đề xuất kết thúc giai đoạn khảo sát khi toàn bộ 4 điều kiện sau đạt `DONE` (theo `MASTER_PROMPT.md` Mục 12):

| # | Điều kiện bắt buộc | Trạng thái hiện tại (`RL-024 FINAL CLOSEOUT` — Chiến dịch Khảo sát `CLOSED`) |
| --- | --- | --- |
| 1 | Có thống kê đầy đủ và tách bạch **Tỷ lệ hoàn thành khảo sát (`SURVEYED`)** và **Tỷ lệ xác minh tri thức (`OBSERVED`/`VERIFIED`)** riêng cho `MOD`, `SCR`, `UI`, `FEAT` (đã loại `OUT_OF_SCOPE` khỏi mẫu số, giữ thống kê riêng `BLOCKED` và `ACCESS_RESTRICTED`) | Đạt ở mốc đóng chiến dịch `RL-024`: `39/48` `SCR` (`81.3%`), `48/53` `UI` (`90.6%`), `49/72` `FEAT` (`68.1%`, `0%` `VERIFIED`) *(toàn website giữ trung thực `0/10` `MOD` `COMPLETE` do vùng bị khóa an toàn)* |
| 2 | Có danh sách đầy đủ các khu vực chưa khảo sát (`NOT_STARTED` / `UNKNOWN`) kèm lý do tại Mục 4.1 | Đạt ở mốc đóng chiến dịch (`2` `SCR` & `2` `FEAT` `UNKNOWN`: `SCR-002`/`FEAT-009` & `SCR-040`/`FEAT-060`) |
| 3 | Có danh sách đầy đủ các khu vực bị chặn (`BLOCKED`) và giới hạn quyền (`ACCESS_RESTRICTED`) tại Mục 4.2 | Đạt ở mốc đóng chiến dịch (`7` `SCR` & `21` `FEAT` `ACCESS_RESTRICTED` gồm C/D, Tab 2–8, Paid, `Luyện đọc` động & WebGL) |
| 4 | Có danh sách đầy đủ các mục chưa xác minh (`INFERRED`, `OBSERVED [CONFLICT — CẦN XÁC MINH]` và câu hỏi `Q-XXX` còn mở) tại Mục 4.3 và `OPEN_QUESTIONS.md` | Đạt ở mốc đóng chiến dịch (`18` câu `OPEN`, `2` câu `CLOSED`: `Q-001`, `Q-020`; giữ nguyên `Q-014`/`Q-016` `OPEN`; **Chiến dịch khảo sát XN360: `CLOSED`**) |
