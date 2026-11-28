# MOD-003 DEEP SPECIFICATION — Đặc tả Sâu Toàn diện Phân hệ Nội kiểm IQC (`A`–`T`, Clean-Room)

- **Mã phân hệ:** `MOD-003` — **Phần mềm Nội kiểm (IQC · `Internal Quality Control`)**
- **Phiên bản đặc tả:** `RL-018` (`2026-11-27`) | **Chiến lược:** `CLEAN-ROOM INDEPENDENT RECONSTRUCTION` (`ZERO-CODE / DOCUMENTATION-FIRST`)
- **Trạng thái nền tảng (`RL-017` — bảo toàn nguyên vẹn):**
  - Trạng thái khảo sát `AS-IS`: **`PARTIAL`** (`0/10` phân hệ `COMPLETE` theo Quality Gate 8 tiêu chí)
  - Màn hình (`SCR`): `5/5` (`SCR-004`–`SCR-008` `OBSERVED`) | Thành phần (`UI`): `9/11` `OBSERVED` (`UI-029`, `UI-030` `UNKNOWN`) | Chức năng (`FEAT`): `6/11` `OBSERVED` (`FEAT-022`–`027`), `0` `VERIFIED`, `5/11` `ACCESS_RESTRICTED` (`FEAT-028`–`032`)
- **Tài liệu liên kết chéo (không sao chép trùng lặp):**
  - Yêu cầu `FR-001`–`015`, `NFR-001`–`010` & Công thức `CALC-001`–`008`: `02_Requirements/IQC_MVP_REQUIREMENTS_AND_CALC_SPEC.md`
  - Mô hình dữ liệu (`ENT-005`–`007` + ERD & 14 bảng DDL `PostgreSQL`): `05_Data_Architecture/DATA_ENTITY_CATALOG.md`
  - Hợp đồng API `TO-BE` (`API-004`–`013`): `06_API_Analysis/TO_BE_API_CONTRACTS.md`
  - Kịch bản kiểm thử (`TC-025`–`044`): `09_Testing/BLACK_BOX_COMPARISON_FRAMEWORK.md`
  - Bằng chứng gốc `AS-IS` (Append-Only): `11_Evidence/EV-001_trangchu_navigation_and_modules.md`, `11_Evidence/EV-003_mod003_qc_overview.md`, `11_Evidence/EV-011_dieu_khoan_va_chinh_sach_du_lieu.md`

> **Nguyên tắc chống bịa hành vi (`RL-018`):** Mọi chi tiết thuộc hệ thống gốc XN360 đều gắn đúng nhãn (`OBSERVED` / `INFERRED` / `UNKNOWN` / `ACCESS_RESTRICTED` kèm `EV-XXX`). Tuyệt đối **không suy diễn hành vi không có bằng chứng của XN360 thành `AS-IS`**; mọi bổ sung kiến trúc/thuật toán mới đều đánh dấu tường minh là **`TO-BE / Clean-Room`** và viện dẫn chuẩn công khai (`CLSI C24-Ed4`, `Westgard Multi-Rules`, `ISO 15189:2022`).

---

## A. Vị trí Hệ thống và Điều hướng (`System Location & Navigation`)

- **Điểm vào (`AS-IS` `[OBSERVED | EV-001, EV-003]`):**
  1. Thanh điều hướng dọc trái (`UI-002`): mục thứ 3 — `Nội kiểm` (`Accessible Label: Phần mềm nội kiểm`, route `#qc`).
  2. Trang chủ `#trangchu` (`UI-004`): thẻ Bento hàng dưới bên phải `Phần mềm nội kiểm` (`#qc` — *"Levey-Jennings, quy tắc Westgard, Sigma theo từng Lab"*).
- **Cơ chế định tuyến (`AS-IS` `[OBSERVED | EV-003]`):** Toàn bộ 5 bước quy trình IQC giữ nguyên một hash URL duy nhất (`https://xn360.cloud/#qc`); chuyển bước thực hiện nội bộ SPA qua thanh stepper `navigation "Các bước nội kiểm"` (`UI-021`). Khi mở `#qc`, màn hình mặc định là **Bước 4 (`4 Biểu đồ & đánh giá`, `SCR-007`)** trên **`Lab mẫu (dữ liệu ví dụ, chỉ xem)`**.
- **6 Phân hệ con (`SUB-007`–`SUB-012`) & Điều hướng nội bộ:**

| Mã (`SUB`) | Tên phân hệ con | Màn hình (`SCR`) | Cơ chế điều hướng | Trạng thái `AS-IS` |
| --- | --- | --- | --- | --- |
| `SUB-007` | Quản lý Lab & Thanh 5 bước IQC | `SCR-004`–`SCR-008` | Combobox `Lab` + `+ Thêm Lab` + Stepper 5 bước (`UI-020`, `UI-021`) | `OBSERVED` *(chuyển bước)* / `ACCESS_RESTRICTED` *(tạo Lab)* |
| `SUB-008` | Bước 1: `1 Danh mục` (`5` danh mục con + TEa) | `SCR-004` | Menu trái `navigation "Danh mục"` (`Xét nghiệm` 3, `Thiết bị` 2, `Phương pháp` 3, `Mẫu QC & lô` 1, `Chuỗi` 6) | `OBSERVED` *(bảng `Xét nghiệm`)* / `ACCESS_RESTRICTED` *(4 mục con & tải TEa)* |
| `SUB-009` | Bước 2: `2 Khoảng kiểm soát` | `SCR-005` | Bộ lọc `Mẫu QC`, `Lô`, `Thiết bị` + bảng 9 cột + nút `Thiết lập / sửa` | `OBSERVED` *(bảng đọc)* / `ACCESS_RESTRICTED` *(modal sửa)* |
| `SUB-010` | Bước 3: `3 Nhập kết quả` | `SCR-006` | Bộ lọc `Ngày chạy`, `Lần chạy`, `Thiết bị`, `Mẫu QC`, `Lô` + bảng nhập 5 cột | `OBSERVED` *(chỉ xem trên `Lab mẫu`)* / `ACCESS_RESTRICTED` *(nhập thật)* |
| `SUB-011` | Bước 4: `4 Biểu đồ & đánh giá` *(mặc định)* | `SCR-007` | Sidebar `Xét nghiệm` (kèm badge số vi phạm) + bộ lọc Thời gian/Chuỗi/Mức + biểu đồ SDI + bảng vi phạm | `OBSERVED` *(đồ thị & bảng)* / `ACCESS_RESTRICTED` *(modal điểm & checkbox `1_2s`)* |
| `SUB-012` | Bước 5: `5 Tổng hợp` (`Sigma`) | `SCR-008` | Bộ lọc `Khoảng thời gian` (24 tháng + `Tự chọn…`) + nút `Tính` | `OBSERVED` *(khung chọn kỳ & mô tả)* / `ACCESS_RESTRICTED` *(kết quả sau `Tính`)* |

- **Định hướng Điều hướng `TO-BE` (`ADR-001`):** Tách URL chuẩn không dùng hash (`/iqc/labs/{labId}/catalog`, `/limits`, `/runs`, `/charts`, `/sigma`) hỗ trợ deep-link, bookmark và giữ nguyên ngữ cảnh bộ lọc qua query parameters.

---

## B. Cấu trúc Trang và Màn hình (`Page & Screen Structure`)

1. **Khung đầu trang dùng chung của `MOD-003` (`SCR-004`–`SCR-008` `[OBSERVED | EV-003]`):**
   - Huy hiệu chuẩn `CLSI C24 Ed4 · Westgard` + Tiêu đề `IQC · Nội kiểm`.
   - Thanh chọn không gian làm việc: Combobox `Lab` (`Lab mẫu (dữ liệu ví dụ, chỉ xem)`) + nút `+ Thêm Lab`.
   - Khối trợ giúp: Mục gập `▸ Hướng dẫn chuẩn bị mẫu và vận hành nội kiểm (5 bước, theo CLSI C24)` + nút `Video hướng dẫn`.
   - Biểu ngữ chế độ mẫu (`Demo Banner`): Thông báo dữ liệu ví dụ (`3` xét nghiệm, `2` máy, `2` lô QC, ~`5` tháng số liệu có cài lỗi, tự tạo lại mỗi ngày) + nút CTA `+ Tạo Lab của tôi để nhập số liệu`.
   - Thanh Stepper 5 bước (`1 Danh mục` → `2 Khoảng kiểm soát` → `3 Nhập kết quả` → `4 Biểu đồ & đánh giá` → `5 Tổng hợp`).
2. **`SCR-004` (Bước 1 — `1 Danh mục` `[OBSERVED | EV-003]`):** Bố cục 2 cột — cột trái là menu 5 danh mục kèm bộ đếm số bản ghi; cột phải hiển thị bảng `Xét nghiệm và yêu cầu chất lượng` (6 cột) cùng liên kết `Tải file tham khảo yêu cầu chất lượng (TEa)` (`Excel, 40 KB`, `/tai/tea`). Bố cục cột phải của 4 danh mục con còn lại (`Thiết bị`, `Phương pháp`, `Mẫu QC & lô`, `Chuỗi`) hiện **`ACCESS_RESTRICTED` / `UNKNOWN`**.
3. **`SCR-005` (Bước 2 — `2 Khoảng kiểm soát` `[OBSERVED | EV-003]`):** Thanh lọc ngang 3 trường (`Mẫu QC`, `Lô` kèm HSD, `Thiết bị`), dòng quy ước (*"Khoảng đang áp dụng hôm nay; khoảng = TB ± 2 SD"*), bảng 9 cột dữ liệu + cột hành động `Thiết lập / sửa`.
4. **`SCR-006` (Bước 3 — `3 Nhập kết quả` `[OBSERVED | EV-003]`):** Thanh lọc phiên chạy (`Ngày chạy`, `Lần chạy trong ngày`, `Thiết bị`, `Mẫu QC`), thẻ chọn `Lô`, bảng nhập 5 cột (chỉ đọc trên `Lab mẫu`) kèm cột `ĐÁNH GIÁ` tức thời cho từng mức, và thanh tổng kết cuối phiên (số kết quả, số vi phạm, cảnh báo `1_2s`, hướng dẫn xử trí lâm sàng).
5. **`SCR-007` (Bước 4 — `4 Biểu đồ & đánh giá` `[OBSERVED | EV-003]`):** Bố cục 2 cột — cột trái là sidebar danh sách `Xét nghiệm` có huy hiệu số vi phạm (`Glucose` 10, `Cholesterol` 15, `ALT` 21); cột phải gồm thanh lọc (`Thời gian`, đa chọn `Chuỗi`, chọn `Mức QC`), vùng đồ thị `Biểu đồ SDI` (`-4..+4 SD`, mốc đổi lô đứng màu đỏ, chú thích công thức `SDI = (kết quả − TB)/SD`), và bảng `Kết quả vi phạm quy tắc` (8 cột + hộp kiểm `hiện cả cảnh báo 1_2s`).
6. **`SCR-008` (Bước 5 — `5 Tổng hợp` `[OBSERVED | EV-003]`):** Khối bộ lọc `Khoảng thời gian` (24 tháng gần nhất + `Tự chọn…`) + nút `Tính`, cùng đoạn mô tả 6 chỉ số đầu ra (`TB, SD, CV, bias, TE, Sigma`) và khuyến nghị `CLSI C24`. Vùng hiển thị bảng/đồ thị sau khi bấm `Tính` chưa quan sát (**`ACCESS_RESTRICTED` / `UNKNOWN`**).

---

## C. Thành phần Giao diện (`UI Components`)

| Mã (`UI`) | Màn hình | Tên & Vai trò Thành phần | Trạng thái `AS-IS` | Ghi chú `AS-IS` vs `TO-BE` |
| --- | --- | --- | --- | --- |
| `UI-020` | `SCR-004`–`008` | Thanh chọn `Lab` + `+ Thêm Lab` / `+ Tạo Lab của tôi` | `OBSERVED` *(hiển thị)* | Nút tạo Lab `ACCESS_RESTRICTED` (Nhóm C); `TO-BE` ánh xạ `FR-001` |
| `UI-021` | `SCR-004`–`008` | Thanh Stepper 5 bước (`navigation "Các bước nội kiểm"`) | `OBSERVED` | Đã kiểm tra chuyển tự do qua 5 bước trên `Lab mẫu` |
| `UI-022` | `SCR-004` | Menu 5 danh mục + Bảng 6 cột `Xét nghiệm` + link Excel TEa | `OBSERVED` *(1/5 mục)* | 4 mục con chưa mở (`ACCESS_RESTRICTED`); `TO-BE`: `FR-002`–`005` |
| `UI-023` | `SCR-005` | Bộ lọc 3 trường + Bảng 9 cột `Khoảng kiểm soát` | `OBSERVED` | Nút `Thiết lập / sửa` chưa mở (`UI-029`); `TO-BE`: `FR-006` |
| `UI-024` | `SCR-006` | Bộ lọc phiên chạy + Bảng nhập 5 cột + Thanh tổng kết vi phạm | `OBSERVED` *(readonly)* | `TO-BE`: hỗ trợ nhập bàn phím nhanh `Enter`/`Tab` (`FR-007`, `NFR-010`) |
| `UI-025` | `SCR-007` | Sidebar xét nghiệm (badge vi phạm) + Bộ lọc Thời gian/Chuỗi/Mức | `OBSERVED` | Phân biệt mức bằng hình dạng (`● Mức 1`, `■ Mức 2`) + màu (`NFR-009`) |
| `UI-026` | `SCR-007` | `Biểu đồ SDI` đa chuỗi (Levey-Jennings `-4..+4 SD`, vạch đổi lô) | `OBSERVED` | `TO-BE`: dựng bằng `Apache ECharts` (`ADR-002`, `FR-009`), kẹp biên `±4 SD` |
| `UI-027` | `SCR-007` | Bảng 8 cột `Kết quả vi phạm quy tắc` + checkbox `1_2s` | `OBSERVED` *(bảng)* | Checkbox `1_2s` chưa kích hoạt (`ACCESS_RESTRICTED`); `TO-BE`: `FR-010` |
| `UI-028` | `SCR-008` | Dropdown `Khoảng thời gian` (24 tháng + `Tự chọn…`) + nút `Tính` | `OBSERVED` *(tĩnh)* | Nút `Tính` chưa kích hoạt (`ACCESS_RESTRICTED`); `TO-BE`: `FR-012` |
| `UI-029` | `SCR-005`, `007` | Modal `Thiết lập / sửa` khoảng kiểm soát & Modal chi tiết điểm SDI (khắc phục / loại thống kê) | **`UNKNOWN` / `ACCESS_RESTRICTED`** | Chưa mở trên Production; `TO-BE` đặc tả tường minh ở `FR-006`, `FR-011` |
| `UI-030` | `SCR-008` | Bảng & biểu đồ kết quả `Sigma` sau khi bấm `Tính` | **`UNKNOWN` / `ACCESS_RESTRICTED`** | Chưa mở trên Production; `TO-BE` đặc tả bảng Sigma + Opspecs/gợi ý ở `FR-012` |

---

## D. Mục đích Chức năng & Khái niệm Nghiệp vụ Cốt lõi (`Functional Purpose & Domain Concepts`)

- **Mục đích tổng thể:** Cung cấp hệ thống quản trị **Nội kiểm tra chất lượng xét nghiệm định lượng (Statistical IQC)** theo chu trình khép kín 5 bước dựa trên **`CLSI C24-Ed4`** (*Statistical Quality Control for Quantitative Measurement Procedures: Principles and Definitions*, 4th ed., 2016) và **Westgard Multi-Rules / Six Sigma**, giúp phòng xét nghiệm thiết lập giới hạn kiểm soát theo lô, phát hiện kịp thời sai số ngẫu nhiên/hệ thống trước khi trả kết quả bệnh nhân và tối ưu chiến lược QC dài hạn.
- **4 Khái niệm Miền Nghiệp vụ Bắt buộc (Domain Model Concepts):**
  1. **Vật liệu Nội kiểm (`QC Material` — `Mẫu QC`):** Vật liệu kiểm soát ổn định đại diện cho nền mẫu lâm sàng (ví dụ huyết thanh đông khô/lỏng của hãng thứ ba hoặc hãng thiết bị), có từ `1` đến `3` mức nồng độ (`levels_count`). Trên `Lab mẫu` quan sát có `1` Mẫu QC (`EV-003`).
  2. **Lô Nội kiểm (`QC Lot` — `Lô`):** Từng lô sản xuất cụ thể của một `Mẫu QC` (ví dụ `Lô A2401`, `Lô B2402`), gắn với **hạn sử dụng (HSD)** và **mốc chuyển lô** trên biểu đồ SDI (`EV-003`). Khi đổi lô, phòng xét nghiệm phải thiết lập khoảng kiểm soát mới (`TB`, `SD`, `ÁP DỤNG TỪ`, nhãn `Lô mới`).
  3. **Mức Kiểm soát (`Control Level` — `Mức 1`, `Mức 2`, mở rộng `Mức 3`):** Đại diện các mức nồng độ lâm sàng khác nhau (ví dụ bình thường vs bệnh lý/ngưỡng quyết định y khoa). Trên `Lab mẫu` quan sát 2 mức (`● Mức 1`, `■ Mức 2`); thiết kế `TO-BE` hỗ trợ `1..3` mức (`FR-004`) để đáp ứng cả xét nghiệm 3 mức QC.
  4. **Chuỗi Nội kiểm (`IQC Chain` — `Chuỗi`):** Đơn vị phân tích lõi kết nối 4 chiều **`(Xét nghiệm × Thiết bị × Phương pháp × Mẫu QC)`**. Trên `Lab mẫu` có `3` XN × `2` máy = `6` chuỗi (`EV-003`). Mọi khoảng kiểm soát, điểm đo, biểu đồ SDI và thống kê Sigma đều định danh theo `(Chuỗi, Mức, Lô)`.

---

## E. Tác nhân và Phân quyền (`Actors & Permissions`)

- **Hiện trạng `AS-IS` (`OBSERVED` / `UNKNOWN` — `Q-006` còn `OPEN`):**
  - Tài khoản quan sát là gói `• Miễn phí` (`EV-001`, `EV-003`); người dùng khai báo hệ thống không phân chia vai trò con trong Lab (`RL-007`, chưa kiểm chứng độc lập).
  - `Lab mẫu` bị khóa cứng chế độ **chỉ xem (`readonly`)** đối với mọi thao tác nhập/sửa (`BR-007`).
  - Hạn mức số Lab/chuỗi trên gói `Miễn phí` vs gói trả phí: **`UNKNOWN`**.
- **Thiết kế `TO-BE / PROPOSED` (`ADR-006`, `FR-001`–`015` — chờ chốt `Q-006`):**

| Vai trò đề xuất (`TO-BE`) | Bước 1 (`Danh mục`) | Bước 2 (`Khoảng KS`) | Bước 3 (`Nhập KQ`) | Bước 4 (`Biểu đồ & Khắc phục`) | Bước 5 (`Sigma & Báo cáo`) | Cấu hình Lab & Audit |
| --- | --- | --- | --- | --- | --- | --- |
| `LAB_STAFF` (KTV/NV XN) | Xem | Xem | Nhập, sửa có lý do (cửa sổ cho phép) | Xem, ghi khắc phục | Chạy `Tính`, xuất báo cáo | Xem |
| `LAB_LEAD` (Trưởng/QLCL Lab) | Tạo/Sửa/Ngưng kích hoạt | Tạo phiên bản mới (`TB`/`SD`) | Nhập, sửa/loại trừ có lý do | Xem, ghi khắc phục, duyệt loại trừ | Chạy `Tính`, lưu snapshot, xuất | Tạo Lab, cấu hình Westgard (`FR-013`), xem Audit |
| `QA_REVIEWER` (Đánh giá chất lượng) | Xem | Xem | Xem | Xem, nhận xét đánh giá | Chạy `Tính`, xuất báo cáo | Xem Audit |
| `SYS_ADMIN` (Quản trị kỹ thuật) | Quản trị tenant | Quản trị tenant | Không sửa số liệu chuyên môn | Không sửa số liệu chuyên môn | Xem kỹ thuật | Quản trị tenant/RBAC/Backup |

---

## F. Đầu vào và Trường Dữ liệu (`Inputs & Data Fields`)

| Nhóm / Bước | Trường quan sát trực tiếp (`AS-IS` `[OBSERVED | EV-003]`) | Trường chưa quan sát trên XN360 (`UNKNOWN` / `ACCESS_RESTRICTED`) | Bổ sung chuẩn hóa `TO-BE` (`FR-001`–`015`, `DATA_ENTITY_CATALOG.md`) |
| --- | --- | --- | --- |
| **Lab (`SUB-007`)** | Tên Lab (`Lab mẫu`), cờ chỉ xem | Biểu mẫu tạo Lab mới (`+ Thêm Lab`), hạn mức Lab | `tenant_id`, `is_demo_readonly`, `westgard_scope_mode`, `reset_on_lot_change` |
| **Bước 1 — Xét nghiệm (`SUB-008`)** | `Xét nghiệm`, `Đơn vị`, `TEa %`, `Bias cho phép %`, `CV cho phép %`, `Ghi chú` | Trường bắt buộc/tùy chọn khi tạo mới, nguồn gốc TEa | `code`, `quality_source` (CLIA/EFLM/RiliBÄK/nội bộ), `is_active` |
| **Bước 1 — 4 danh mục con (`SUB-008`)** | Chỉ quan sát tên nhóm & bộ đếm: `Thiết bị (2)`, `Phương pháp (3)`, `Mẫu QC & lô (1)`, `Chuỗi (6)` | **Toàn bộ tên cột & form nhập của 4 danh mục con (`FEAT-029` `ACCESS_RESTRICTED`)** | `iqc_instruments` (`code`, `name`, `manufacturer`), `iqc_methods` (`name`, `principle`), `iqc_qc_materials` (`levels_count`), `iqc_qc_lots` (`lot_code`, `opened_date`, `expiry_date`, `status`), `iqc_chains` (`display_color`) |
| **Bước 2 — Khoảng kiểm soát (`SUB-009`)** | Bộ lọc: `Mẫu QC`, `Lô (HSD)`, `Thiết bị`; Bảng: `Chuỗi`, `Mức`, `TV`, `NSX: TB (khoảng)`, `TB`, `SD`, `CV %`, `TB ± 2 SD`, `ÁP DỤNG TỪ`, nhãn `Lô mới` | Các trường bên trong modal `Thiết lập / sửa` (`UI-029` — có hỗ trợ tự tính `TB`/`SD` từ 20 điểm chạy thử ban đầu không?: **`UNKNOWN`**) | `effective_to`, `status` (`DRAFT`/`EFFECTIVE`/`SUPERSEDED`), `superseded_by_id`, `reason`, `created_by` |
| **Bước 3 — Nhập kết quả (`SUB-010`)** | `Ngày chạy`, `Lần chạy trong ngày (1, 2, 3)`, `Thiết bị`, `Mẫu QC`, `Lô`, giá trị đo `Mức 1`, `Mức 2` | Có hỗ trợ >3 lần chạy/ngày hoặc Mức 3 không? (`UNKNOWN`), nút lưu & ghi chú nhanh khi nhập | `run_index >= 1`, `level_no ∈ {1, 2, 3}`, `measured_value` (chấp nhận dấu `,` và `.` ở UI, chuẩn `float64` ở API), `engine_version` |
| **Bước 4 — Biểu đồ & Khắc phục (`SUB-011`)** | Bộ lọc: `Xét nghiệm`, `Thời gian (1/3/6/12 tháng, Tự chọn)`, `Chuỗi`, `Mức QC`, checkbox `hiện cả cảnh báo 1_2s`; Bảng vi phạm: `Ngày`, `Lần`, `Chuỗi`, `Mức`, `Kết quả`, `SDI`, `Quy tắc`, `Ghi chú khắc phục · Thống kê` | Các trường trong modal chi tiết điểm SDI (`UI-029` — có danh mục mã nguyên nhân chuẩn hóa hay chỉ ô text tự do?: **`UNKNOWN`**) | `root_cause`, `action_taken`, `is_excluded_from_stats`, `exclusion_reason`, `reviewed_by`, `reviewed_at_utc` |
| **Bước 5 — Tổng hợp Sigma (`SUB-012`)** | Bộ lọc `Khoảng thời gian` (24 tháng gần nhất + `Tự chọn…`) | Tham số tùy chọn ẩn (hệ số `z`, cách chọn `TV` khi nhiều lô, lọc chuỗi/mức): **`UNKNOWN`** | `period_from`, `period_to`, `chain_ids[]`, `z_factor ∈ {1.65, 1.96}`, tùy chọn gộp/tách theo lô |

---

## G. Quy tắc Kiểm tra Hợp lệ (`Validation Rules`)

- **`AS-IS` `[OBSERVED | EV-003, EV-011]`:**
  1. Không được nhập/sửa trực tiếp trên `Lab mẫu` (các ô Bước 3 ở trạng thái `readonly`).
  2. Cấm tuyệt đối nhập PII bệnh nhân/người hiến ở mọi trường văn bản (`BR-002`, Chính sách B.2 `EV-011`).
  3. Các ràng buộc chi tiết khác trên form tạo/sửa phía XN360: **`UNKNOWN`** (chưa mở modal nhóm C).
- **`TO-BE` Clean-Room (`FR-001`–`015`, `CALC-001`–`008`):**
  - `tea_pct > 0`, `allowable_cv_pct > 0`, `allowable_bias_pct >= 0`.
  - `levels_count ∈ [1, 3]`; `expiry_date >= opened_date` (nếu khai báo `opened_date`); cảnh báo `EXPIRED_LOT_WARNING` nếu `run_date > expiry_date`.
  - `sd > 0` bắt buộc (chặn chia 0 khi tính `SDI`), `mean` và `measured_value` là số thực hữu hạn (không `NaN`/`Inf`).
  - Duy nhất hóa chuỗi `(lab_id, analyte_id, instrument_id, method_id, qc_material_id)` và phiên bản khoảng kiểm soát hiệu lực `(chain_id, lot_id, level_no, effective_from)`.
  - `is_excluded_from_stats = true` hoặc sửa giá trị đo (`FR-008`) bắt buộc kèm `reason` (`5..500` ký tự); `action_taken` tối thiểu `5` ký tự (`FR-011`).
  - Middleware chặn mẫu PII (`CCCD 12 số`, SĐT, email cá nhân) trả `422 PII_PATTERN_BLOCKED` (`FR-015`, `NFR-002`).

---

## H. Điều kiện Tiên quyết (`Preconditions`)

1. **Toàn phân hệ:** Phiên đăng nhập hợp lệ (`AS-IS`: cookie `qc_sess`; `TO-BE`: `OAuth2/OIDC` JWT + `tenant_id`).
2. **Bước 1 → Bước 2:** Phải có ít nhất 1 `Chuỗi` hợp lệ (liên kết đủ `Xét nghiệm`, `Thiết bị`, `Phương pháp`, `Mẫu QC`) và 1 `Lô QC` trực thuộc `Mẫu QC`.
3. **Bước 2 → Bước 3:** Phải có `Khoảng kiểm soát` (`ControlLimit`) hiệu lực tại `run_date` (`effective_from <= run_date`) với `sd > 0` cho `(chain_id, lot_id, level_no)`.
4. **Bước 3 → Bước 4:** Đã có tối thiểu 1 kết quả QC được lưu và tính `SDI`/Westgard trong khoảng thời gian lọc.
5. **Bước 4 → Bước 5:** Đã có tập điểm đo hợp lệ (`is_excluded_from_stats = false`) trong khoảng thời gian chọn; để tính đủ `Bias%`, `TE%` và `Sigma` cần thêm `TEa %` (Bước 1) và `TV` (Bước 2).

---

## I. Tương tác Người dùng (`User Interactions`)

- **Tương tác đã quan sát trực tiếp (`OBSERVED` `[EV-003]`):**
  - Chuyển đổi tuần tự giữa 5 tab bước trên `navigation "Các bước nội kiểm"` (`FEAT-022`).
  - Xem bảng 6 cột `Xét nghiệm` (Bước 1), bảng 9 cột `Khoảng kiểm soát` (Bước 2), bảng nhập chỉ đọc + tổng kết vi phạm (Bước 3), biểu đồ SDI 432 điểm + bảng 8 cột vi phạm (Bước 4) và chọn kỳ Bước 5.
- **Tương tác chưa kích hoạt (`ACCESS_RESTRICTED` — Nhóm C / cổng `Q-016`):**
  - Bấm `+ Thêm Lab` / `+ Tạo Lab của tôi` (`FEAT-028`).
  - Chuyển sang 4 danh mục con Bước 1 (`Thiết bị`, `Phương pháp`, `Mẫu QC & lô`, `Chuỗi`) và tải tệp Excel TEa `/tai/tea` (`FEAT-029`).
  - Bấm `Thiết lập / sửa` ở Bước 2 (`FEAT-030`).
  - Nhập/lưu kết quả mới ở Bước 3 trên Lab thật.
  - Bấm vào điểm trên `Biểu đồ SDI` để mở modal khắc phục/loại điểm và tích chọn `hiện cả cảnh báo 1_2s` ở Bước 4 (`FEAT-031`).
  - Bấm nút `Tính` ở Bước 5 (`FEAT-032`).
  - Mở mục gập `Hướng dẫn chuẩn bị mẫu và vận hành nội kiểm` & `Video hướng dẫn`.

---

## J. Chuyển Trạng thái (`State Transitions`)

```mermaid
stateDiagram-v2
    [*] --> CatalogConfigured: Bước 1 (XN + TB + PP + Mẫu QC/Lô + Chuỗi)
    CatalogConfigured --> LimitEffective: Bước 2 (Thiết lập TB, SD, effective_from)
    LimitEffective --> LimitSuperseded: Tạo phiên bản mới (đổi lô / cập nhật TB-SD)
    LimitEffective --> RunEntered: Bước 3 (Nhập KQ ngày/lần chạy)
    RunEntered --> EvalPass: |SDI| <= 2 và 0 vi phạm
    RunEntered --> EvalWarning12s: Chỉ kích hoạt 1_2s (vàng)
    RunEntered --> EvalRejected: Kích hoạt >=1 lỗi đỏ (1_3s/2_2s/R_4s/4_1s/10_x)
    EvalRejected --> StopReleaseBanner: Khuyến cáo dừng trả KQ bệnh nhân (BR-009)
    StopReleaseBanner --> CapaLogged: Bước 4 (Ghi nguyên nhân & khắc phục)
    CapaLogged --> ExcludedFromStats: Tùy chọn loại khỏi thống kê (có lý do)
    EvalPass --> SigmaComputed: Bước 5 (Chọn kỳ -> Bấm Tính)
    EvalWarning12s --> SigmaComputed
    CapaLogged --> SigmaComputed
```

- **Lưu ý phân tách `AS-IS` / `TO-BE`:** Luồng tổng thể 5 bước và khuyến cáo dừng trả KQ đã `OBSERVED` (`EV-003`); các chuyển trạng thái chi tiết `LimitSuperseded`, `Amended(Audited)`, `ExcludedFromStats` có lý do bắt buộc và `SnapshotSaved` là chuẩn hóa **`TO-BE`** (`FR-006`, `FR-008`, `FR-011`, `FR-012`).

---

## K. Quy tắc Nghiệp vụ (`Business Rules`)

1. **`BR-007` `[OBSERVED | EV-003]`:** `Lab mẫu` ở chế độ chỉ xem, tự tái tạo hằng ngày (`3` XN, `2` máy, `2` lô, ~5 tháng số liệu cài sẵn lỗi minh họa); nhập số liệu thật phải tạo Lab riêng.
2. **`BR-008` `[OBSERVED | EV-003]`:** Khoảng kiểm soát hiển thị theo `TB ± 2 SD`, gắn theo lô và ngày hiệu lực (`ÁP DỤNG TỪ`, nhãn `Lô mới`).
3. **`BR-009` `[OBSERVED | EV-003]`:** Khi có vi phạm quy tắc từ chối Westgard ở Bước 3, bắt buộc hiển thị hướng dẫn lâm sàng: không trả kết quả bệnh nhân, tìm & khắc phục nguyên nhân, đánh giá lại kết quả bệnh nhân kể từ lần QC đạt gần nhất, ghi nhận khắc phục tại Bước 4.
4. **`BR-010` `[OBSERVED | EV-003]`:** Phân mức Westgard: `1_2s` là cảnh báo vàng (ẩn mặc định khỏi bảng vi phạm trừ khi tích hộp kiểm); `1_3s`, `2_2s`, `R_4s`, `4_1s`, `10_x` là lỗi từ chối màu đỏ.
5. **`BR-018` `[OBSERVED — công bố B.2 | EV-011]`:** Thuật toán chuyên môn của XN360 công bố thực hiện phía máy chủ.
6. **Quy tắc bổ sung tường minh ở `TO-BE` (khắc phục điểm `UNKNOWN` của `AS-IS`):**
   - **Không hồi tố `SDI` lịch sử (`FR-006`):** Tạo phiên bản `ControlLimit` mới cho lô mới/điều chỉnh chỉ áp dụng từ `effective_from` trở đi; điểm đo lịch sử vẫn giữ tham chiếu `control_limit_id` gốc.
   - **Chính sách Westgard cấu hình tường minh cấp Lab (`FR-013`):** Công khai 2 cờ `westgard_scope_mode` (`WITHIN_AND_CROSS_LEVEL` mặc định vs `WITHIN_LEVEL_ONLY`) và `reset_on_lot_change` (`true` mặc định).
   - **Không xóa ẩn dữ liệu vi phạm (`FR-008`, `FR-011`, `FR-015`):** Điểm bị loại khỏi thống kê vẫn hiển thị mờ trên biểu đồ và ghi vết kiểm toán bất biến.

---

## L. Thuật toán và Công thức (`Algorithms & Formulas`)

> **Tách biệt nghiêm ngặt:** Chi tiết đầy đủ 11 thuộc tính và test vector của `CALC-001`–`CALC-008` nằm tại `02_Requirements/IQC_MVP_REQUIREMENTS_AND_CALC_SPEC.md` (không lặp lại nguyên văn test vector). Bảng dưới đây tổng hợp ranh giới giữa những gì đã quan sát trên XN360 (`AS-IS`) và yêu cầu tính toán Clean-Room (`TO-BE`):

| Thành phần tính toán | Mã `AS-IS` / `TO-BE` | Trạng thái trên XN360 (`AS-IS`) | Chuẩn công khai & Quy ước `TO-BE` (`NumPy/SciPy`, `float64`) |
| --- | --- | --- | --- |
| **Giới hạn & CV cơ sở** | `BR-008` / `CALC-001` | `OBSERVED` hiển thị `TB ± 2 SD` & `CV%`; xử lý `TB = 0` `UNKNOWN` | $\text{CV\%} = \frac{s}{|\bar{x}|}\times 100$, $\text{Limit}_{\pm k\text{SD}} = \bar{x} \pm k\cdot s$ ($k\in\{1,2,3\}$) |
| **Chỉ số độ lệch chuẩn (`SDI`)** | `ALG-004` / `CALC-002` | **`OBSERVED` trực tiếp trên UI (`EV-003`):** $\text{SDI} = (\text{KQ} - \text{TB})/\text{SD}$; kẹp ngoài `±4 SD` `UNKNOWN` | $\text{SDI} = \frac{x - \bar{x}}{s}$ (`float64`), hiển thị `ROUND_HALF_UP(2)`, kẹp trực quan `[-4, +4]` kèm tooltip giá trị thật |
| **Đa quy tắc `Westgard`** | `ALG-005` / `CALC-003` | `OBSERVED` 6 mã (`1_2s`, `1_3s`, `2_2s`, `R_4s`, `4_1s`, `10_x`); **chưa biết (`UNKNOWN`)** quy tắc `cross_level`, reset khi đổi lô, so sánh trước/sau làm tròn | Bất đẳng thức nghiêm ngặt trên `float64` chưa làm tròn; loại điểm `is_excluded_from_stats=true` khỏi chuỗi liên tiếp; chính sách `scope_mode` & `reset_on_lot_change` tường minh (`FR-013`) |
| **Thống kê kỳ dài hạn (`TB`, `SD`, `CV%`)** | `ALG-006` / `CALC-004` | Tên chỉ số `OBSERVED` ở mô tả Bước 5; **chưa biết (`UNKNOWN`)** cách gộp nhiều lô & ngưỡng $N$ tối thiểu | Thống kê mẫu không chệch (`ddof=1`), cảnh báo `LOW_SAMPLE_SIZE_C24` khi $N < 20$; tách rõ báo cáo theo từng lô và tùy chọn tổng hợp có chú thích |
| **Độ chệch (`Bias`, `Bias%`)** | `ALG-006` / `CALC-005` | Chưa bấm `Tính` (`UNKNOWN`) | $\text{Bias} = \bar{x}_{\text{obs}} - \text{TV}$, $\text{Bias\%} = \frac{\bar{x}_{\text{obs}} - \text{TV}}{\text{TV}} \times 100$; thiếu `TV` → `null` (`MISSING_TARGET_VALUE`) |
| **Sai số toàn phần (`TE%`)** | `ALG-006` / `CALC-006` | Hệ số `z` trên XN360 `UNKNOWN` | $\text{TE\%} = |\text{Bias\%}| + z \times \text{CV\%}_{\text{obs}}$ ($z = 1.65$ mặc định cho 95% 1 phía, tùy chọn $1.96$) |
| **Chỉ số `Six Sigma`** | `ALG-006` / `CALC-007` | Đầu ra trên XN360 `UNKNOWN` | $\text{Sigma} = \frac{\text{TEa\%} - |\text{Bias\%}|}{\text{CV\%}_{\text{obs}}}$; 5 hạng (`<3`, `3–4`, `4–5`, `5–6`, `≥6`) |
| **Gợi ý Westgard & Tần suất QC** | `ALG-006` / `CALC-008` | Bảng ánh xạ XN360 `UNKNOWN` | Ánh xạ chuẩn công khai **Westgard Sigma Rules (`CLSI C24-Ed4`)** tại 4 mốc `3.0`, `4.0`, `5.0`, `6.0`; gắn cờ `PROVISIONAL` nếu $N < 20$ |

---

## M. Đầu ra và Báo cáo (`Outputs & Reports`)

- **Đầu ra trực tuyến (`AS-IS` `[OBSERVED | EV-003]`):**
  1. Bảng 6 cột chỉ tiêu chất lượng (Bước 1) & liên kết tải mẫu Excel TEa (`/tai/tea`, chưa bấm).
  2. Bảng 9 cột khoảng kiểm soát hiện hành theo lô (Bước 2).
  3. Phản hồi `SDI` + nhãn Westgard tức thời + thanh tổng kết số vi phạm & khuyến cáo dừng trả KQ bệnh nhân (Bước 3).
  4. `Biểu đồ SDI` đa chuỗi/đa mức kèm vạch đứng đổi lô + Bảng 8 cột `Kết quả vi phạm quy tắc` (Bước 4).
  5. Tổng hợp dài hạn & gợi ý Sigma (Bước 5 — **định dạng kết quả thực tế trên XN360 là `UNKNOWN`**).
- **Báo cáo & Xuất tệp (`TO-BE` — `FR-014`, `API-013`):**
  - Xuất báo cáo nội kiểm định kỳ định dạng **`PDF` / `CSV`** phục vụ đánh giá `ISO 15189:2022` (gồm metadata Lab/chuỗi/lô, biểu đồ SDI/Levey-Jennings, bảng vi phạm & hành động khắc phục, bảng thống kê Sigma & chính sách Westgard đang áp dụng, `engine_version`).
  - Mẫu bảng tham khảo `TEa` nguồn công khai (`CLIA` / `EFLM Biological Variation` / `RiliBÄK`) có trích dẫn nguồn gốc rõ ràng.

---

## N. Hành vi Lỗi và Ngoại lệ (`Error & Exception Behavior`)

- **Hiện trạng `AS-IS`:** Không phát sinh lỗi HTTP (`4xx`/`5xx`) trong lượt quan sát chỉ đọc; toàn bộ thông báo lỗi nhập liệu/tính toán biên của XN360 (`SD = 0`, thiếu khoảng kiểm soát, `N < 20`, thiếu `TV`, trùng chuỗi) đều **`UNKNOWN`**.
- **Đặc tả Ngoại lệ Độc lập (`TO-BE` — RFC 9457 Problem Details):**
  - `403 READ_ONLY_DEMO_LAB`: Mọi yêu cầu ghi vào `Demo Lab` bị từ chối.
  - `409 DUPLICATE_CHAIN` / `409 IN_USE`: Chặn trùng tổ hợp chuỗi hoặc xóa cứng danh mục đã có phép đo (chỉ cho phép chuyển `INACTIVE`/soft-delete).
  - `422 INVALID_SD` (`sd <= 0`), `422 MISSING_CONTROL_LIMIT` (chưa có giới hạn hiệu lực tại `run_date`), `422 PII_PATTERN_BLOCKED` (chứa mẫu PII), `422 NO_DATA_TO_EXPORT`.
  - **Cảnh báo không chặn nhưng bắt buộc hiển thị:** `EXPIRED_LOT_WARNING` (nhập QC trên lô đã quá HSD), `LOW_SAMPLE_SIZE_C24` ($N < 20$), `MISSING_TARGET_VALUE` / `ZERO_CV` (trả `sigma = null` kèm mã lý do thay vì lỗi sập trang).

---

## O. Thực thể Dữ liệu Liên quan (`Related Data Entities`)

- **`AS-IS` (Phân loại 5 nhãn tại `05_Data_Architecture/DATA_ENTITY_CATALOG.md` Mục 1):**
  - `ENT-005` (`IqcLab` & `IqcMasterCatalog`), `ENT-006` (`ControlLimit`), `ENT-007` (`IqcMeasurement` & `WestgardViolation`).
- **`TO-BE` (`PostgreSQL` + `SQLAlchemy`, ERD & 14 bảng DDL tại `DATA_ENTITY_CATALOG.md` Mục 3.2–3.4):**
  - `iam_tenants`, `iqc_labs`, `iqc_analytes`, `iqc_instruments`, `iqc_methods`, `iqc_qc_materials`, `iqc_qc_lots`, `iqc_chains`, `iqc_control_limits`, `iqc_runs`, `iqc_measurements`, `iqc_violations`, `iqc_corrective_actions`, `iqc_sigma_snapshots`, `audit_events` (`INSERT`-only).
- **Yêu cầu Lưu vết Kiểm toán & Lịch sử (`Audit & History Requirements` — `FR-006`, `FR-008`, `FR-015`, `NFR-003`, `NFR-006`):**
  1. Mọi thao tác tạo/sửa/loại trừ điểm đo, đổi khoảng kiểm soát và đổi cấu hình Westgard ghi 1 bản ghi bất biến (`INSERT`-only) vào `audit_events` kèm `actor_id`, `tenant_id`, `before_json`, `after_json`, `reason`, `created_at_utc`.
  2. Phiên bản hóa `iqc_control_limits` (`superseded_by_id`, `effective_from`, `effective_to`) bảo đảm tái lập chính xác `SDI` lịch sử tại mọi thời điểm quá khứ.
  3. Khuyến nghị lưu giữ hồ sơ IQC & audit tối thiểu **5 năm** theo thực hành `ISO 15189:2022` (chờ xác nhận chi tiết tại `Q-009`), kết hợp soft-delete + WAL `PITR` đáp ứng 5 chiều khôi phục (`BACKUP_RESTORE_ASSESSMENT.md`).

---

## P. Phụ thuộc và Tích hợp (`Dependencies & Integrations`)

- **Phụ thuộc nội bộ:**
  - `MOD-001` (`OAuth2/OIDC`, `tenant_id`, `RBAC`, `audit_events`, PII Guard).
  - `MOD-002` (liên kết nghiệp vụ: dùng `CLSI EP15-A3` để xác nhận độ chụm ban đầu trước khi vận hành IQC thường quy; dùng `CLSI EP26` khi đánh giá đổi lô thuốc thử; dùng dữ liệu IQC dài hạn làm thành phần $u_{Rw}$ trong ước tính độ không đảm bảo đo `ISO/TS 20914`).
  - `MOD-004` (liên kết đáp ứng yêu cầu nội kiểm `ISO 15189:2022` điều khoản `7.3.7.2` và tiêu chí `QĐ 2429`).
- **Tích hợp & Tham khảo bên ngoài (`TO-BE`):**
  - Nguồn mục tiêu chất lượng công khai: `CLIA`, `EFLM Biological Variation Database`, `RiliBÄK` (chỉ trích dẫn/nạp dữ liệu công khai hợp lệ, ghi rõ nguồn).
  - Khả năng mở rộng tương lai (ngoài MVP 1): cổng nhập bán tự động CSV/Excel và giao diện tích hợp LIS (`ASTM`/`HL7`) được tách lớp sạch qua `API-009`.

---

## Q. Tham chiếu Bằng chứng (`Evidence References`)

- **`EV-001`** (`OBSERVED` | `11_Evidence/EV-001_trangchu_navigation_and_modules.md`): Vị trí mục `Nội kiểm` (`#qc`) trên sidebar & thẻ Bento Trang chủ.
- **`EV-003`** (`OBSERVED` | `11_Evidence/EV-003_mod003_qc_overview.md`): Quan sát trực tiếp cả 5 bước (`SCR-004`–`SCR-008`) trên `Lab mẫu`, công thức `SDI = (kết quả − TB)/SD`, 6 nhãn Westgard và hướng dẫn xử trí lâm sàng.
- **`EV-011`** (`OBSERVED` | `11_Evidence/EV-011_dieu_khoan_va_chinh_sach_du_lieu.md`): Công bố tính toán server-side (B.2), cấm PII (B.2) và sao lưu 14d/30d PITR (A.8 — chưa qua restore drill).
- **Xác nhận mức kiểm chứng:** **`0` chức năng đạt `VERIFIED`** (chưa có nguồn đối chiếu độc lập thứ 2); giữ nguyên `6/11` `OBSERVED` và `5/11` `ACCESS_RESTRICTED`.

---

## R. Hành vi Chưa rõ và Bị Hạn chế (`Unknown & Restricted Behaviors` — `AS-IS`)

| # | Hạng mục bị thiếu / chưa mở trên XN360 | Mã liên kết | Nhãn | Lý do rào cản | Cách xử lý trong Clean-Room `TO-BE` |
| --- | --- | --- | --- | --- | --- |
| 1 | 4 danh mục con Bước 1 (`Thiết bị`, `Phương pháp`, `Mẫu QC & lô`, `Chuỗi`) & tệp Excel `/tai/tea` | `FEAT-029`, `SCR-004` | `ACCESS_RESTRICTED` | Dừng Lô 4 tại cổng `Q-016` | Thiết kế schema chuẩn 4 bảng (`FR-003`–`005`, `API-006`–`007`) & bảng TEa công khai |
| 2 | Hộp thoại `Thiết lập / sửa` khoảng kiểm soát Bước 2 (có tính `TB`/`SD` tự động từ 20 điểm chạy thử không?) | `UI-029`, `FEAT-030` | `ACCESS_RESTRICTED` / `UNKNOWN` | Khóa thao tác Nhóm C trên Production | Đặc tả đầy đủ tạo phiên bản không ghi đè lịch sử (`FR-006`, `API-008`) + cải tiến tính từ 20 điểm |
| 3 | Hộp thoại tạo Lab thật (`+ Thêm Lab` / `+ Tạo Lab của tôi`) & hạn mức số Lab gói Miễn phí | `FEAT-028` | `ACCESS_RESTRICTED` / `UNKNOWN` | Khóa thao tác Nhóm C trên Production | Thiết kế đa Lab theo `tenant_id` (`FR-001`, `API-004`) |
| 4 | Nhập/sửa/xóa kết quả thật Bước 3, hỗ trợ >3 lần chạy/ngày và Mức 3 | `SCR-006`, `ENT-007` | `ACCESS_RESTRICTED` / `UNKNOWN` | `Lab mẫu` chỉ đọc + khóa Nhóm C | Hỗ trợ `run_index >= 1`, `1..3` mức QC, sửa có lý do & kiểm toán (`FR-007`, `FR-008`) |
| 5 | Hộp thoại bấm điểm trên Biểu đồ SDI (ghi chú khắc phục, đánh dấu `không dùng thống kê`) & bật checkbox `1_2s` | `UI-029`, `FEAT-031` | `ACCESS_RESTRICTED` / `UNKNOWN` | Khóa thao tác Nhóm C + cổng `Q-016` | Đặc tả đầy đủ `FR-010`, `FR-011`, `API-011`–`012` |
| 6 | Bố cục bảng/biểu đồ kết quả sau bấm `Tính` Bước 5, hệ số `z`, cách gộp nhiều lô trong kỳ dài hạn và bảng ánh xạ Sigma → Westgard | `UI-030`, `FEAT-032`, `ALG-006` | `ACCESS_RESTRICTED` / `UNKNOWN` | Không kích hoạt nút `Tính` ở `READ_ONLY` + `Q-016` | Đặc tả tường minh `CALC-004`–`008` theo `CLSI C24-Ed4` & Westgard công khai; mở `Q-017` về gộp đa lô |
| 7 | Chính sách Westgard `cross_level` vs `within_level`, reset chuỗi `2_2s`/`4_1s`/`10_x` khi đổi lô, so sánh trước/sau làm tròn `SDI` và xử lý `SD = 0` | `ALG-004`, `ALG-005` | `UNKNOWN` | Logic server-side không quan sát được | Công khai chính sách cấu hình được cấp Lab (`FR-013`, `CALC-002`–`003`) |
| 8 | Nội dung mục gập `Hướng dẫn chuẩn bị mẫu và vận hành nội kiểm` & `Video hướng dẫn` | `SCR-004`–`008` | `ACCESS_RESTRICTED` | Dừng Lô 4 tại cổng `Q-016` | Tự biên soạn hướng dẫn độc lập từ `CLSI C24-Ed4` |

---

## S. Yêu cầu Tái xây dựng (`Reconstruction Requirements` — `TO-BE`)

1. **Đáp ứng toàn bộ bộ đặc tả MVP 1 đã chốt ưu tiên (`Q-001` `DECIDED`):**
   - `15` Yêu cầu chức năng **`FR-001`–`FR-015`** và `10` Yêu cầu phi chức năng **`NFR-001`–`NFR-010`** (`02_Requirements/IQC_MVP_REQUIREMENTS_AND_CALC_SPEC.md`).
   - `8` Đặc tả động cơ tính toán thuần hàm **`CALC-001`–`CALC-008`** (`NumPy + SciPy`, `float64`, `ROUND_HALF_UP` chỉ ở tầng hiển thị, gắn `engine_version`).
   - `14` bảng `PostgreSQL` DDL có RLS theo `tenant_id`, `ON DELETE RESTRICT` và `audit_events` `INSERT`-only (`05_Data_Architecture/DATA_ENTITY_CATALOG.md`).
   - `10` Hợp đồng REST API **`API-004`–`API-013`** (`06_API_Analysis/TO_BE_API_CONTRACTS.md`).
   - `20` Kịch bản kiểm thử tổng hợp **`TC-025`–`TC-044`** đạt độ phủ unit test `calc-engine ≥ 95%` và diễn tập restore drill 5 chiều (`09_Testing/BLACK_BOX_COMPARISON_FRAMEWORK.md`).
2. **Ràng buộc trước khi mở `GĐ 6` (Xây dựng mã nguồn `app/`):** Chốt `Q-006` (RBAC), `Q-008` (migration), `Q-009` (lưu giữ hồ sơ), `Q-017` (chính sách gộp đa lô Bước 5) và phê duyệt `ADR-001`–`009`.

---

## T. Cơ hội Cải tiến (`Improvement Opportunities` — `TO-BE` Vượt trội hơn `AS-IS`)

1. **Phiên bản hóa Khoảng kiểm soát bất biến & Trợ lý thiết lập 20 điểm (`CLSI C24`):** Không chỉ cho nhập tay `TB`/`SD`, hỗ trợ tính đề xuất `TB`/`SD` ban đầu từ tập chạy thử tối thiểu 20 ngày/điểm của lô mới kèm đối chiếu kiểm tra độ chụm song song (parallel testing) trước khi kích hoạt.
2. **Tường minh hóa Chính sách Westgard & Mốc Đổi lô (`FR-013`):** Cho phép phòng xét nghiệm cấu hình và in rõ lên báo cáo việc áp dụng quy tắc nội-mức/liên-mức và reset chuỗi khi đổi lô — loại bỏ hộp đen gây tranh cãi khi đánh giá `ISO 15189`.
3. **Biểu đồ Sigma / Normalized OPSpecs & Theo dõi Hiệu năng Đa lô:** Ngoài bảng số liệu Sigma Bước 5, hiển thị biểu đồ Method Decision Chart (normalized Bias% vs CV%) để nhìn trực quan vị trí từng chuỗi trên vùng `6σ`–`<3σ` và cảnh báo tự động khi lô mới có độ lệch hệ thống (`shift`) so với lô cũ.
4. **Quy trình Khắc phục Chuẩn hóa (CAPA Workflow) & Ký duyệt QA:** Phân loại mã nguyên nhân gốc chuẩn phòng xét nghiệm (hiệu chuẩn, thuốc thử, vật liệu QC, thiết bị, thao tác), bắt buộc ghi đánh giá tác động kết quả bệnh nhân trước khi đóng vi phạm và hỗ trợ `QA_REVIEWER` ký xác nhận định kỳ hằng tháng.
5. **Trải nghiệm Nhập nhanh, Truy cập Đa thiết bị & Khả năng Tích hợp:** Bảng nhập Bước 3 hỗ trợ điều hướng phím `Enter`/`Tab`/dán Excel, nhận dấu phẩy/chấm thập phân, đạt chuẩn `WCAG 2.1 AA` trên Desktop/Tablet/Mobile (`NFR-009`, `NFR-010`), xuất báo cáo `PDF`/`CSV` sẵn sàng cho đoàn đánh giá ISO 15189 và kiến trúc sẵn sàng kết nối cổng nhập từ LIS.
