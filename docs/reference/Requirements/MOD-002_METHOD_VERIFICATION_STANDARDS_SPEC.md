# MOD-002 DEEP SPECIFICATION & STANDARDS REFERENCE — Đặc tả Sâu Phân hệ Xác nhận Phương pháp (`A`–`T` & 8 Tiêu chuẩn Độc lập)

- **Mã phân hệ:** `MOD-002` — **Phần mềm Xác nhận Phương pháp (`#xacnhan` — `Method Verification`)**
- **Phiên bản đặc tả:** `RL-018` (`2026-11-27`) | **Chiến lược:** `CLEAN-ROOM INDEPENDENT RECONSTRUCTION` (`ZERO-CODE / DOCUMENTATION-FIRST`)
- **Trạng thái nền tảng (`RL-017` — bảo toàn nguyên vẹn):**
  - Trạng thái khảo sát `AS-IS`: **`PARTIAL`** (`0/10` phân hệ `COMPLETE` theo Quality Gate 8 tiêu chí)
  - Màn hình (`SCR`): `1/8` `OBSERVED` (`SCR-003` Tab 1 `EP15-A3`), `7/8` `ACCESS_RESTRICTED` (`SCR-030`–`SCR-036` Tab 2–8)
  - Thành phần (`UI`): `9/11` `OBSERVED` (`UI-009`–`017`), `2/11` `UNKNOWN` (`UI-018`, `UI-019`)
  - Chức năng (`FEAT`): `3/13` `OBSERVED` (`FEAT-010`–`012`), `0` `VERIFIED`, `10/13` `ACCESS_RESTRICTED` (`FEAT-013`–`021`, `FEAT-065`)
- **Tài liệu liên kết chéo (không trùng lặp):**
  - Đặc tả chi tiết MVP 2 (`CLSI EP15-A3` — `FR-016`–`025`, `CALC-009`–`012`): `02_Requirements/MV_EP15_MVP2_SPECIFICATION.md`
  - Đặc tả chuyên sâu Pha 6B — 7 nhóm tiêu chuẩn, `CALC-013`–`022` & Test Vectors `TV-013`–`022` (`RL-021`): `02_Requirements/MOD-002_PHASE6B_CALC_AND_TEST_VECTORS.md`
  - Mô hình dữ liệu (`ENT-002`–`004` + ERD & 5 bảng `mv_*` DDL): `05_Data_Architecture/DATA_ENTITY_CATALOG.md`
  - Hợp đồng API `TO-BE` (`API-014`–`019`): `06_API_Analysis/TO_BE_API_CONTRACTS.md`
  - Kịch bản kiểm thử (`TC-045`–`054`): `09_Testing/BLACK_BOX_COMPARISON_FRAMEWORK.md`
  - Bằng chứng gốc `AS-IS` (Append-Only): `11_Evidence/EV-002_mod002_xacnhan_overview.md` *(đã hiệu chỉnh truy vết mã `FEAT` tại `EVIDENCE_REGISTER.md` Mục 5 `TCR-001`)*, `11_Evidence/EV-011_dieu_khoan_va_chinh_sach_du_lieu.md`

> **Tuyên bố Bản quyền & Không Tương đương (`RL-018` Priority 2 Governance):**
> 1. **Không sao chép nguyên văn tiêu chuẩn có bản quyền:** Toàn bộ nội dung tiêu chuẩn ISO/CLSI trong Phần 2 là **tóm tắt phương pháp luận độc lập (Clean-Room Methodological Summary)** phục vụ định hướng kỹ thuật; văn bản toàn văn của các tiêu chuẩn thuộc bản quyền ISO/CLSI (`ACCESS_RESTRICTED — Paywalled`) và **không được tái bản nguyên văn** trong tài liệu này.
> 2. **Không mặc định XN360 cài đặt giống hệt tiêu chuẩn:** Phương pháp khuyến nghị của một tiêu chuẩn quốc tế **KHÔNG được giả định đồng nhất với cài đặt phía máy chủ của XN360**. Trên XN360, toàn bộ giao diện, trường nhập và công thức của **Mục 2–8 (`SCR-030`–`SCR-036`) vẫn là `ACCESS_RESTRICTED` / `UNKNOWN`**, và logic nội bộ server của Mục 1 (`EP15-A3`) vẫn là `INFERRED` / `UNKNOWN`.

---

## Phần 1: Đặc tả Sâu Phân hệ `MOD-002` theo Chuẩn 20 Mục (`A`–`T`)

### A. Vị trí Hệ thống và Điều hướng
- **Điểm vào (`AS-IS` `[OBSERVED | EV-001, EV-002]`):** Tab thứ 2 trên Sidebar trái (`Xác nhận` — `#xacnhan`), thẻ Bento hàng dưới bên trái Trang chủ, hoặc nút CTA `Mở công cụ` trên trang SSR công khai (`/van-ban`, `/dieu-khoan`). Thanh `Tiếp tục làm việc` trên `#trangchu` (`FEAT-005`) cũng trỏ về `Hồ sơ 1 · mục 1`.
- **3 Phân hệ con:**
  - `SUB-004` (Quản lý Hồ sơ xác nhận `1/6 hồ sơ` — `SCR-003` thanh trên).
  - `SUB-005` (Mục 1 `CLSI EP15-A3` — `SCR-003`, `OBSERVED` trên bộ ví dụ Glucose).
  - `SUB-006` (Mục 2–8: 7 chuẩn CLSI/ISO còn lại — `SCR-030`–`SCR-036`, nhãn tab `OBSERVED`, nội dung bên trong **`ACCESS_RESTRICTED` / `UNKNOWN`**).

### B. Cấu trúc Trang và Màn hình
- **Khung đầu trang (`SCR-003` `[OBSERVED | EV-002]`):** Thanh Dossier Switcher (`HỒ SƠ`, combobox `Hồ sơ 1`, hạn mức `1/6 hồ sơ`, 4 nút `+ Hồ sơ mới`, `Đổi tên`, `Chốt hồ sơ`, `Kiểm tra mã`) + Lưới 8 thẻ mục chuẩn CLSI/ISO (`navigation "Các mục xác nhận"`, 6 thẻ hàng 1, 2 thẻ hàng 2).
- **Mục 1 (`SCR-003` — `CLSI EP15-A3` `[OBSERVED | EV-002]`):** Biểu ngữ `Dữ liệu ví dụ` (`Glucose`, 3 mức QC), nút `Nạp dữ liệu ví dụ`/`Xóa trắng`/`Video hướng dẫn`, mục gập `Hướng dẫn chuẩn bị mẫu`, Thẻ `Thông tin đợt xác nhận` (9 trường), Thẻ `Tổng hợp kết quả` đa mức (9 cột + pill chuyển mức), và vùng chi tiết 2 cột (Trái: ma trận `k×n` dán Excel + công bố NSX + 6 kịch bản TV + bảng ANOVA; Phải: thẻ KPI + Grubbs + biểu đồ theo ngày + bảng UVL 10 cột + thẻ Độ đúng).
- **Mục 2–8 (`SCR-030`–`SCR-036`):** Chưa mở trên Production do rủi ro ghi đè mốc `Tiếp tục làm việc` và cổng `Q-014`/`Q-016` (**`ACCESS_RESTRICTED` / `UNKNOWN`**).

### C. Thành phần Giao diện (`UI-009`–`UI-019`)
- **Đã quan sát (`9/11` `OBSERVED` `[EV-002]`):** `UI-009` (Dossier Switcher), `UI-010` (Lưới 8 thẻ chuẩn), `UI-011` (Biểu ngữ & nút demo), `UI-012` (Form đợt xác nhận), `UI-013` (Bảng tổng hợp 9 cột & pill mức QC), `UI-014` (Ma trận `k×n` dán Excel & `TB NGÀY`), `UI-015` (Cấu hình công bố NSX & 6 kịch bản TV), `UI-016` (Bảng ANOVA & thẻ KPI/Grubbs), `UI-017` (Biểu đồ ngày, bảng UVL 10 cột, thẻ Độ đúng).
- **Chưa mở (`2/11` `UNKNOWN` / `ACCESS_RESTRICTED`):** `UI-018` (`Hướng dẫn chuẩn bị mẫu` & khung nổi `Video hướng dẫn`), `UI-019` (Modal `Chốt hồ sơ` & `Kiểm tra mã`).

### D. Mục đích Chức năng
- Hỗ trợ phòng xét nghiệm y khoa lập **Hồ sơ xác nhận / đánh giá hiệu năng phương pháp xét nghiệm (`Method Verification / Evaluation`)** đáp ứng yêu cầu công nhận `ISO 15189:2022` (điều khoản `7.3.2` Xác nhận giá trị sử dụng / xác nhận phương pháp, `7.3.4` Độ không đảm bảo đo) qua 8 nhóm quy trình kỹ thuật theo hệ tiêu chuẩn CLSI và ISO/TS 20914.

### E. Tác nhân và Phân quyền
- **`AS-IS` `[OBSERVED | EV-002, EV-011]`:** Tài khoản đã đăng nhập (gói `Miễn phí` hiển thị hạn mức `1/6 hồ sơ`; gói trả phí được đề cập tại A.7 nhưng giới hạn hồ sơ `UNKNOWN`).
- **`TO-BE / PROPOSED` (`FR-016`–`025`, chờ chốt `Q-006`):** `LAB_STAFF` (nhập/sửa hồ sơ `DRAFT`, chạy tính, xuất nháp), `LAB_LEAD` (chốt hồ sơ bất biến `LOCKED`, cấp mã xác thực, xuất bản chính thức), `QA_REVIEWER` (xem, kiểm tra mã xác thực, xuất báo cáo).

### F. Đầu vào và Trường Dữ liệu
- **Hồ sơ (`SUB-004`):** Tên hồ sơ (`Hồ sơ 1`), mã kiểm tra (khi chốt — cấu trúc `UNKNOWN` trên `AS-IS`, `SHA-256` rút gọn ở `TO-BE`).
- **Mục 1 `EP15-A3` (`SUB-005` `[OBSERVED | EV-002]`):** `Xét nghiệm`, `Đơn vị`, `Thiết bị / hệ thống`, `Lô thuốc thử`, `k` (`2..20`), `n` (`2..20`), `α` (`0,05`/`0,01`/`0,10`), `Số chữ số thập phân` (`0..5`), `Nsample` (`1..20` hoặc trống), `Tên mức / mẫu`, ma trận đo `k×n`, `Dạng công bố` (`CV%`/`SD`), `Độ lặp lại`, `Tái lặp`, `TV`, `Kịch bản giá trị đích` (6 loại), tham số $u$/$U$/$k$/$\text{SD}$/$N_{\text{lab}}$, `Sai lệch cho phép` & đơn vị.
- **Mục 2–8 (`SUB-006`):** Trường nhập thực tế của XN360 là **`UNKNOWN` / `ACCESS_RESTRICTED`**; yêu cầu đầu vào chuẩn công khai cho từng chuẩn được đặc tả độc lập tại **Phần 2** dưới đây.

### G. Quy tắc Kiểm tra Hợp lệ (`Validation Rules`)
- **`AS-IS` `[OBSERVED | EV-002]`:** `k ∈ [2, 20]`, `n ∈ [2, 20]`, `α ∈ {0,05; 0,01; 0,10}`, `decimals ∈ [0, 5]`, `Nsample ∈ [1, 20]` (trống = tự lấy số mức có dữ liệu), cấm PII bệnh nhân (`BR-002`).
- **`TO-BE` (`FR-016`–`020`):** Chặn sửa khi `status = LOCKED` (`409`), `claim_repeatability > 0`, `claim_within_lab > 0` (cảnh báo nếu `claim_within_lab < claim_repeatability`), xác thực tham số bắt buộc riêng cho từng kịch bản `A1..DE` và từng chuẩn Mục 2–8.

### H. Điều kiện Tiên quyết (`Preconditions`)
- Đăng nhập hợp lệ; còn hạn mức hồ sơ (nếu áp dụng gói); hồ sơ đang ở trạng thái `DRAFT` để chỉnh sửa; tối thiểu đủ dữ liệu hợp lệ theo yêu cầu tối thiểu của từng tiêu chuẩn (ví dụ `k ≥ 2`, `N - k ≥ 1` cho ANOVA `EP15-A3`).

### I. Tương tác Người dùng (`User Interactions`)
- **`OBSERVED` (`EV-002`):** Xem `Hồ sơ 1` ví dụ Glucose, lưới 8 mục chuẩn, toàn bộ cấu trúc bảng/biểu đồ Mục 1.
- **`ACCESS_RESTRICTED` (chưa kích hoạt):** `+ Hồ sơ mới`, `Đổi tên`, `Chốt hồ sơ`, `Kiểm tra mã`, `Nạp dữ liệu ví dụ`, `Xóa trắng`, `+ Thêm mức`, `Xóa mức này`, `Đảo ngày ↔ lần lặp`, dán Excel, chuyển Tab 2–8, mở `Hướng dẫn`/`Video`, xuất Word (`FEAT-065`).

### J. Chuyển Trạng thái (`State Transitions`)
- **Hồ sơ (`TO-BE`):** `Draft(Editable)` → `Calculated(Preview)` → `Locked(Immutable + VerificationCode)` → `Exported(PDF/DOCX)`. (Trên `AS-IS`, cơ chế khóa sau `Chốt hồ sơ` & sinh mã là **`UNKNOWN`**.)
- **Mức QC `EP15-A3`:** `EmptyMatrix` → `PopulatedMatrix` ↔ `TransposedMatrix` → `Evaluated(Đạt | Đạt ≤ UVL | Đạt bias chấp nhận | Không đạt)`.

### K. Quy tắc Nghiệp vụ (`Business Rules`)
- `BR-004` (hạn mức `6` hồ sơ gói Miễn phí), `BR-005` (miền tham số `EP15-A3`), `BR-006` (6 kịch bản TV & 3 nhãn `Đạt`), `BR-002` (cấm PII bệnh nhân), `BR-003` (watermark ẩn trên tệp Word B.2 — `[CONFLICT] Q-016`), `BR-018` (tính toán server-side).

### L. Thuật toán và Công thức (`Algorithms & Formulas`)
- **Mục 1 (`EP15-A3`):** `ALG-001`–`003` (`AS-IS`: I/O `OBSERVED`, cài đặt server `INFERRED`/`UNKNOWN`); đặc tả Clean-Room `CALC-009`–`012` đã hoàn thiện tại `02_Requirements/MV_EP15_MVP2_SPECIFICATION.md`.
- **Mục 2–8 (`ISO/TS 20914`, `EP06`, `EP28`, `EP17`, `EP12`, `EP09`, `EP26`):** Yêu cầu thuật toán độc lập theo từng tiêu chuẩn được đặc tả đầy đủ tại **Phần 2** dưới đây.

### M. Đầu ra và Báo cáo (`Outputs & Reports`)
- **Mục 1 (`AS-IS` `[OBSERVED | EV-002]`):** Bảng tổng hợp đa mức 9 cột, bảng ANOVA 4 cột, kiểm định Grubbs, biểu đồ theo ngày, bảng độ chụm 10 cột (`UVL`), thẻ Độ đúng; công bố B.2 nêu có xuất tệp Word gắn watermark ẩn (`FEAT-065`, chưa thấy nút).
- **`TO-BE` (`FR-023`, `FR-024`, `API-018`–`019`):** Snapshot JSON bất biến kèm `SHA-256` `verification_code`, xuất báo cáo chuẩn hóa `PDF`/`DOCX` (gắn dấu `BẢN NHÁP` nếu chưa chốt).

### N. Hành vi Lỗi và Ngoại lệ (`Error & Exception Behavior`)
- **`AS-IS`:** Toàn bộ ngoại lệ nhập lỗi (`k < 2`, ô thiếu, `MS₁ ≤ MS₂`, `SD = 0`, `TV = 0`, vượt hạn mức `6/6`) đều **`UNKNOWN`**.
- **`TO-BE`:** `409 DOSSIER_LOCKED`, `422 INSUFFICIENT_ANOVA_DF`, `422 INVALID_CLAIM`, `422 ZERO_TARGET_VALUE`, `422 PII_PATTERN_BLOCKED`, xử lý biên `MS₁ ≤ MS₂ → s_b = 0` và cảnh báo ngoại lai Grubbs (không tự động xóa điểm gốc).

### O. Thực thể Dữ liệu Liên quan (`Related Data Entities`)
- **`AS-IS`:** `ENT-002` (`VerificationDossier`), `ENT-003` (`MethodVerificationStudy`), `ENT-004` (`VerificationLevelMatrix`).
- **`TO-BE` (`DATA_ENTITY_CATALOG.md` Mục 3.5):** 5 bảng nền `mv_dossiers`, `mv_studies`, `mv_levels`, `mv_measurements`, `mv_calculation_runs` (mở rộng thiết kế `study_payload_json` / bảng chuyên biệt cho Mục 2–8 ở Pha 6B mà không phá vỡ cấu trúc MVP 2).

### P. Phụ thuộc và Tích hợp (`Dependencies & Integrations`)
- Phụ thuộc `MOD-001` (Auth/RBAC/Audit/PII Guard), `MOD-003` (nguồn dữ liệu IQC dài hạn $u_{Rw}$ cho `ISO/TS 20914` và giới hạn kiểm soát ban đầu), `MOD-006` (khoảng tham chiếu tham khảo gắn miễn trừ xác nhận theo `CLSI EP28`).

### Q. Tham chiếu Bằng chứng (`Evidence References`)
- `EV-001`, `EV-002` *(hiệu chỉnh `TCR-001`, `TCR-002`, `TCR-007` tại `EVIDENCE_REGISTER.md`)*, `EV-011`. **`0` chức năng đạt `VERIFIED`.**

### R. Hành vi Chưa rõ và Bị Hạn chế (`Unknown & Restricted Behaviors`)
- 7 tab CLSI/ISO Mục 2–8 (`SCR-030`–`SCR-036`, `FEAT-019`–`021` — `ACCESS_RESTRICTED`), nút tạo/đổi tên/chốt/kiểm tra mã/xóa trắng/thêm mức/đảo trục (`FEAT-013`–`017`), `Hướng dẫn` & `Video` (`FEAT-018`), vị trí nút & mẫu tệp Word (`FEAT-065`), bậc tự do Satterthwaite/Welch-Satterthwaite, làm tròn trung gian, `α` Grubbs và xử lý thiết kế mất cân bằng trên server XN360.

### S. Yêu cầu Tái xây dựng (`Reconstruction Requirements`)
- **MVP 2 (`Q-001` `DECIDED`):** `FR-016`–`025`, `CALC-009`–`012`, `API-014`–`019`, `TC-045`–`054`, 5 bảng `mv_*` DDL (`02_Requirements/MV_EP15_MVP2_SPECIFICATION.md`).
- **Pha 6B (Mở rộng 7 chuẩn Mục 2–8):** Thiết kế và cài đặt `calc-engine` độc lập theo đặc tả tiêu chuẩn tại **Phần 2** dưới đây, kèm bộ test vector kiểm chứng bằng `Pytest` trước khi phát hành.

### T. Cơ hội Cải tiến (`Improvement Opportunities`)
- Liên thông trực tiếp dữ liệu IQC (`MOD-003`) sang ước tính `MU` (`ISO/TS 20914`) và kiểm tra đổi lô (`EP26`); hỗ trợ nhiều chuẩn hồi quy cùng lúc trong `EP09` (`Passing-Bablok` + `Deming` + `Bland-Altman`); kiểm định ngoại lai minh bạch có nhật ký lý do loại trừ; xuất báo cáo chuẩn `ISO 15189` dạng `PDF`/`DOCX` có mã băm kiểm chứng tính toàn vẹn.

---

## Phần 2: Đặc tả Độc lập Theo 8 Tiêu chuẩn Quốc tế (`Standards-Based Clean-Room Specification`)

> **Trạng thái xác minh danh mục tiêu chuẩn (`RL-018`):** Toàn bộ tên chính thức, phiên bản và năm xuất bản dưới đây đã được đối chiếu qua danh mục công khai của **ISO (`iso.org`)** và **CLSI (`clsi.org`)**. Nội dung toàn văn tiêu chuẩn thuộc bản quyền phát hành có phí (**`PAYWALLED / ACCESS_RESTRICTED`**) và **KHÔNG được sao chép nguyên văn**; mọi tóm tắt dưới đây là tổng hợp phương pháp luận độc lập (`Clean-Room`) phục vụ kiến trúc đặc tả.

### Bảng Tổng hợp Truy vết 8 Tiêu chuẩn

| # | Mã chuẩn | Tên chính thức & Phiên bản đã xác minh | Nguồn danh mục & Trạng thái truy cập | Ánh xạ Tab XN360 (`AS-IS`) | Trạng thái đặc tả `TO-BE` |
| --- | --- | --- | --- | --- | --- |
| 1 | **`ISO/TS 20914`** *(kèm lưu ý `CLSI EP29-A`)* | *Medical laboratories — Practical guidance for the estimation of measurement uncertainty* — **1st Edition (`ISO/TS 20914:2019`, 07/2019)** | `iso.org` (ISO/TC 212) — Metadata `VERIFIED`; toàn văn `PAYWALLED` (không tái bản) | Tab 2 (`SCR-030` — `ACCESS_RESTRICTED`) | Pha 6B (`RL-018` Standards Spec) |
| 2 | **`CLSI EP06`** | *Evaluation of Linearity of Quantitative Measurement Procedures* — **2nd Edition (`EP06-Ed2`, 11/2020; thay `EP06-A`)** | `clsi.org` — Metadata `VERIFIED`; toàn văn `PAYWALLED` | Tab 3 (`SCR-031` — `ACCESS_RESTRICTED`) | Pha 6B (`RL-018` Standards Spec) |
| 3 | **`CLSI EP28`** | *Defining, Establishing, and Verifying Reference Intervals in the Clinical Laboratory* — **3rd Edition (`EP28-A3c`, 10/2010; tái khẳng định 04/2020; mã cũ `C28-A3c`)** | `clsi.org` / `ansi.org` — Metadata `VERIFIED`; toàn văn `PAYWALLED` | Tab 4 (`SCR-032` — `ACCESS_RESTRICTED`) | Pha 6B (`RL-018` Standards Spec) |
| 4 | **`CLSI EP17`** | *Evaluation of Detection Capability for Clinical Laboratory Measurement Procedures* — **2nd Edition (`EP17-A2`, 06/2012; tái khẳng định 06/2017)** | `clsi.org` — Metadata `VERIFIED`; toàn văn `PAYWALLED` | Tab 5 (`SCR-033` — `ACCESS_RESTRICTED`) | Pha 6B (`RL-018` Standards Spec) |
| 5 | **`CLSI EP12`** | *Evaluation of Qualitative, Binary Output Examination Performance* — **3rd Edition (`EP12-Ed3`, 03/2023; thay `EP12-A2`)** | `clsi.org` — Metadata `VERIFIED`; toàn văn `PAYWALLED` | Tab 6 (`SCR-034` — `ACCESS_RESTRICTED`) | Pha 6B (`RL-018` Standards Spec) |
| 6 | **`CLSI EP09`** | *Measurement Procedure Comparison and Bias Estimation Using Patient Samples* — **3rd Edition (`EP09c` / `EP09-Ed3`, 06/2018)** | `clsi.org` / `ansi.org` — Metadata `VERIFIED`; toàn văn `PAYWALLED` | Tab 7 (`SCR-035` — `ACCESS_RESTRICTED`) | Pha 6B (`RL-018` Standards Spec) |
| 7 | **`CLSI EP26`** *(kèm lưu ý `CLSI EP31-A-IR`/`EP31-Ed2`)* | *User Evaluation of Acceptability of a Reagent Lot Change* — **2nd Edition (`EP26-Ed2`, 2022; thay `EP26-A` 2013/2014)** | `clsi.org` — Metadata `VERIFIED`; toàn văn `PAYWALLED` | Tab 8 (`SCR-036` — `ACCESS_RESTRICTED`) | Pha 6B (`RL-018` Standards Spec) |
| 8 | **`CLSI EP15-A3`** | *User Verification of Precision and Estimation of Bias* — **3rd Edition (`EP15-A3`, 09/2014; tái khẳng định 09/2019)** | `clsi.org` — Metadata `VERIFIED`; toàn văn `PAYWALLED` | Tab 1 (`SCR-003` — `OBSERVED` UI tĩnh) | **MVP 2 (`Q-001` `DECIDED`)** — `MV_EP15_MVP2_SPECIFICATION.md` |

---

### Tiêu chuẩn 1: `ISO/TS 20914` — Ước tính Độ không đảm bảo đo (`Measurement Uncertainty — MU`)

1. **Tên chính thức & Phiên bản đã xác minh:** **`ISO/TS 20914:2019`** — *Medical laboratories — Practical guidance for the estimation of measurement uncertainty*, First Edition (tháng 07/2019, biên soạn bởi ISO/TC 212). *(Ghi chú đồng hành trên nhãn Tab 2 XN360: `CLSI EP29-A` — Expression of Measurement Uncertainty in Laboratory Medicine; Approved Guideline, First Edition, 2012.)*
2. **Nguồn & Trạng thái truy cập:** Danh mục chính thức `iso.org` (và `clsi.org` cho `EP29-A`) — metadata đã xác minh; toàn văn tiêu chuẩn có bản quyền (**`PAYWALLED / ACCESS_RESTRICTED`**, không tái bản).
3. **Khái niệm áp dụng:** Độ không đảm bảo chuẩn ($u$), độ không đảm bảo thành phần từ độ chụm dài hạn ($u_{Rw}$), độ không đảm bảo của giá trị gán chất chuẩn/calibrator ($u_{\text{cal}}$), độ không đảm bảo liên quan đến độ chệch/hiệu chỉnh độ chệch ($u_{\text{bias}}$ khi độ chệch đã được hiệu chỉnh hoặc đánh giá theo chính sách), độ không đảm bảo kết hợp ($u_c$), hệ số phủ ($k$, thường $k=2$ cho mức tin cậy xấp xỉ 95%), độ không đảm bảo mở rộng ($U = k \cdot u_c$) và sai số/độ không đảm bảo cho phép tối đa ($U_{\max}$ / $u_{\text{APS}}$).
4. **Tóm tắt phương pháp luận được phép (Clean-Room):** Tiếp cận thực hành từ trên xuống (**top-down**) cho phòng xét nghiệm y khoa: sử dụng dữ liệu nội kiểm dài hạn (`IQC`) thu thập qua nhiều tháng, nhiều lô thuốc thử và chu kỳ hiệu chuẩn để đại diện cho biến thiên tái lặp dài hạn ($u_{Rw}$), sau đó kết hợp theo luật truyền phương sai với độ không đảm bảo từ chuỗi liên kết chuẩn đo lường của calibrator ($u_{\text{cal}}$) và thành phần liên quan đến độ chệch ($u_{\text{bias}}$, nếu áp dụng) rồi so sánh với yêu cầu chất lượng lâm sàng.
5. **Yêu cầu tính toán:**
   - Tổng hợp độ chụm tái lặp dài hạn ($u_{Rw}$, tuyệt đối hoặc tương đối `%`) từ một hoặc nhiều lô QC (có xử lý phương sai gộp khi qua nhiều lô).
   - Quy đổi độ không đảm bảo calibrator ($u_{\text{cal}} = U_{\text{cal}}/k_{\text{cal}}$ hoặc nhập trực tiếp $u_{\text{cal}}$).
   - Tùy chọn thành phần $u_{\text{bias}}$ (từ dữ liệu ngoại kiểm EQA/PT hoặc mẫu chuẩn CRM, tách bạch trường hợp bias đã hiệu chỉnh vs chưa hiệu chỉnh).
   - Tính $u_c = \sqrt{u_{Rw}^2 + u_{\text{cal}}^2 + u_{\text{bias}}^2}$ và $U = k \cdot u_c$ (mặc định $k=2$, tùy chọn $k$ theo bậc tự do hiệu dụng Welch-Satterthwaite khi $N$ nhỏ).
   - So sánh $u_c$ hoặc $U$ với ngưỡng chấp nhận mục tiêu ($u_{\text{APS}}$ / $U_{\max}$).
6. **Dữ liệu đầu vào bắt buộc:** Định danh xét nghiệm, đơn vị đo, mức nồng độ (nên gắn gần ngưỡng quyết định y khoa), chuỗi số liệu IQC dài hạn hoặc tóm tắt `(N, mean, SD/CV%)` từng lô, thông tin $u_{\text{cal}}$ từ chứng chỉ nhà sản xuất (tùy chọn có/không kèm trạng thái khai báo), thành phần $u_{\text{bias}}$ (nếu áp dụng), hệ số phủ $k$ và ngưỡng chấp nhận mục tiêu.
7. **Đầu ra kỳ vọng:** Bảng ngân sách độ không đảm bảo đo (Uncertainty Budget: từng thành phần $u_i$, tỷ trọng đóng góp phương sai $u_i^2 / u_c^2$), giá trị $u_c$ (tuyệt đối & `%`), $U$ (tuyệt đối & `%`), khoảng kết quả $x \pm U$, đánh giá đạt/không đạt mục tiêu chất lượng và mốc chu kỳ rà soát lại.
8. **Giới hạn, Diễn giải chưa chốt & Khác biệt với XN360:**
   - Cách xử lý **độ chệch chưa hiệu chỉnh (uncorrected bias)** khác nhau giữa thực hành `ISO/TS 20914` (ưu tiên kiểm soát/loại bỏ bias đáng kể thay vì cộng mù vào $U$) và một số biến thể `EP29-A` → cần chốt quy ước `TO-BE` tại `Q-018`.
   - Khi thiếu dữ liệu $u_{\text{cal}}$ từ nhà sản xuất IVD, hệ thống phải gắn cờ minh bạch thay vì tự đặt bằng 0 âm thầm.
   - **Không mặc định tương đương XN360:** Tab 2 (`SCR-030`) của XN360 chưa mở (`ACCESS_RESTRICTED`); không rõ XN360 cho chọn chế độ `ISO/TS 20914` riêng với `EP29-A` hay gộp thành 1 biểu mẫu.

---

### Tiêu chuẩn 2: `CLSI EP06` — Đánh giá Khoảng Tuyến tính (`Linearity`)

1. **Tên chính thức & Phiên bản đã xác minh:** **`CLSI EP06-Ed2`** — *Evaluation of Linearity of Quantitative Measurement Procedures*, 2nd Edition (24/11/2020; thay thế `EP06-A` 2003).
2. **Nguồn & Trạng thái truy cập:** Danh mục chính thức `clsi.org` — metadata đã xác minh; toàn văn có bản quyền (**`PAYWALLED / ACCESS_RESTRICTED`**, không tái bản).
3. **Khái niệm áp dụng:** Khoảng đo tuyến tính (`Analytical Measuring Interval — AMI`), bộ mức nồng độ pha loãng có quan hệ tỷ lệ đã biết (tối thiểu 5 mức trở lên phủ toàn dải dự kiến), hồi quy tuyến tính có trọng số (**Weighted Least Squares — WLS** xử lý phương sai thay đổi theo nồng độ), sai lệch so với đường tuyến tính (**Deviation from Linearity — DL**), và sai lệch tuyến tính cho phép (**Allowable Deviation from Linearity — ADL**).
4. **Tóm tắt phương pháp luận được phép (Clean-Room):** Chuẩn bị chuỗi mức nồng độ tăng dần (tối thiểu 5 mức, mỗi mức chạy nhiều lần lặp để ước lượng độ lặp lại tại từng mức), khớp đường thẳng tối ưu (WLS hoặc OLS tùy tính đồng nhất phương sai), tính độ lệch của trung bình quan sát tại từng mức so với đường thẳng dự đoán (kèm khoảng tin cậy của độ lệch) và so sánh với ngưỡng `ADL` đã xác định trước. *(Lưu ý sự thay đổi lớn của `EP06-Ed2` so với `EP06-A`: chuyển trọng tâm từ kiểm định đa thức bậc 2/3 sang đánh giá trực tiếp độ lệch so với đường tuyến tính `DL` và khoảng tin cậy so với `ADL`.)*
5. **Yêu cầu tính toán:**
   - Tính trung bình, `SD`, `CV%` tại từng mức nồng độ; kiểm tra độ lặp lại và phát hiện ngoại lai minh bạch.
   - Ước lượng mô hình tuyến tính có trọng số (WLS, trọng số tỷ lệ nghịch với phương sai $1/s_i^2$ hoặc mô hình hàm phương sai theo nồng độ) để thu được giá trị dự đoán $\hat{y}_i$.
   - Tính $\text{DL}_i = \bar{y}_i - \hat{y}_i$ (tuyệt đối và `%`), ước lượng sai số chuẩn và khoảng tin cậy hai phía (ví dụ 90%/95% theo quy chuẩn kiểm định tương đương) cho $\text{DL}_i$.
   - Đánh giá tuyến tính tại từng mức so với `±ADL` (tuyệt đối ở nồng độ thấp và `%` ở nồng độ cao) và xác định khoảng tuyến tính xác nhận được (khi các mức đầu/cuối không đạt có thể thu hẹp khoảng).
6. **Dữ liệu đầu vào bắt buộc:** Định danh xét nghiệm/đơn vị/thiết bị/lô, ngưỡng `ADL` (hỗ trợ ngưỡng hỗn hợp tuyệt đối + `%` và điểm chuyển ngưỡng), bảng mức nồng độ (tên mức, nồng độ kỳ vọng hoặc tỷ lệ pha loãng tương đối, tập giá trị lặp $r_i \ge 2$).
7. **Đầu ra kỳ vọng:** Bảng thống kê từng mức ($\bar{y}_i$, $s_i$, $\text{CV}_i$, $\hat{y}_i$, $\text{DL}_i$, `CI` của $\text{DL}_i$, kết luận mức), phương trình đường hồi quy WLS, biểu đồ đường tuyến tính (Quan sát vs Dự đoán) + biểu đồ độ lệch `%DL` kèm dải `±ADL`, và kết luận khoảng đo tuyến tính đạt yêu cầu (`[L_min, L_max]`).
8. **Giới hạn, Diễn giải chưa chốt & Khác biệt với XN360:**
   - Lựa chọn hàm trọng số WLS (phương sai thực nghiệm từng mức vs mô hình phương sai làm mượt khi số lặp ít) cần chuẩn hóa và kiểm chứng bằng test vector `EP06-Ed2` (`Q-018`).
   - Trường hợp ma trận mẫu pha loãng (commutability) là giới hạn thực hành phòng xét nghiệm, hệ thống cần nhắc rõ trong phần miễn trừ.
   - **Không mặc định tương đương XN360:** Tab 3 (`SCR-031`) của XN360 là `ACCESS_RESTRICTED`; chưa biết XN360 dùng WLS `EP06-Ed2` thuần túy hay vẫn giữ phần kiểm định đa thức kiểu `EP06-A`.

---

### Tiêu chuẩn 3: `CLSI EP28` — Xác nhận & Thiết lập Khoảng Tham chiếu (`Reference Intervals`)

1. **Tên chính thức & Phiên bản đã xác minh:** **`CLSI EP28-A3c`** — *Defining, Establishing, and Verifying Reference Intervals in the Clinical Laboratory*, 3rd Edition (19/10/2010; tái khẳng định tháng 04/2020; mã trước đây `C28-A3c`).
2. **Nguồn & Trạng thái truy cập:** Danh mục chính thức `clsi.org` / `ansi.org` — metadata đã xác minh; toàn văn có bản quyền (**`PAYWALLED / ACCESS_RESTRICTED`**, không tái bản).
3. **Khái niệm áp dụng:** Quần thể tham chiếu khỏe mạnh (mã hóa ẩn danh, **0 PII**), phân nhóm tham chiếu (`partitioning` theo giới/tuổi — kiểm định Harris & Boyd), hai kịch bản cốt lõi: **(1) Xác nhận chuyển giao khoảng tham chiếu (Verification / Transference)** với $n = 20$ cá thể tham chiếu, và **(2) Thiết lập mới khoảng tham chiếu (Establishing)** với $n \ge 120$ cá thể bằng phương pháp phi tham số (bách phân vị `2.5%` và `97.5%` kèm khoảng tin cậy 90% của hai giới hạn).
4. **Tóm tắt phương pháp luận được phép (Clean-Room):**
   - **Nhánh Xác nhận (`n = 20`):** Thu thập 20 mẫu tham chiếu độc lập (ẩn danh), kiểm tra ngoại lai (Dixon-Reed $D/R \ge 1/3$ hoặc Tukey $1.5 \times \text{IQR}$), đếm số mẫu rơi ngoài khoảng tham chiếu công bố: `≤ 2/20` mẫu ngoài khoảng (≤10%) → chấp nhận chuyển giao; `3–4/20` mẫu ngoài khoảng → lấy thêm 20 mẫu mới để kiểm tra vòng 2 (≤2/20 ở vòng 2 → chấp nhận); `≥ 5/20` mẫu ngoài khoảng → không chấp nhận, cần thiết lập khoảng riêng hoặc kiểm tra lại tiêu chí chọn mẫu.
   - **Nhánh Thiết lập mới (`n ≥ 120` phi tham số):** Sắp xếp dữ liệu tăng dần, xác định vị trí phân vị `2.5` và `97.5` cùng khoảng tin cậy 90% theo thống kê thứ tự phi tham số (hoặc phương pháp robust cho cỡ mẫu nhỏ hơn với cảnh báo rõ).
5. **Yêu cầu tính toán:**
   - Kiểm định ngoại lai **Dixon-Reed** ($D/R$ trên giá trị cực trị) và/hoặc **Tukey** ($Q_1 - 1.5\text{IQR}$, $Q_3 + 1.5\text{IQR}$ trên dữ liệu gốc hoặc biến đổi Box-Cox).
   - Đếm tỷ lệ ngoài khoảng tham chiếu công bố (1 phía hoặc 2 phía) và áp dụng đúng quy tắc quyết định nhị thức vòng 1 / vòng 2 ($n=20$).
   - Với nhánh thiết lập ($n \ge 120$): tính giới hạn dưới/trên phi tham số + khoảng tin cậy 90% cho từng giới hạn, và tùy chọn kiểm tra phân nhóm Harris-Boyd ($z$ và $z^*$ so sánh trung bình & SD hai phân nhóm).
6. **Dữ liệu đầu vào bắt buộc:** Mã mẫu ẩn danh nội bộ (**cấm PII bệnh nhân/người hiến theo `BR-002`**), phân nhóm (nếu có: nhóm tuổi/giới không định danh cá nhân), chế độ (`Xác nhận n=20` vs `Thiết lập n≥120`), khoảng tham chiếu công bố (giới hạn dưới/trên, 1 phía/2 phía), tập giá trị đo.
7. **Đầu ra kỳ vọng:** Kết quả sàng lọc ngoại lai (danh sách ứng viên ngoại lai, không tự xóa âm thầm), số lượng & tỷ lệ % mẫu ngoài khoảng, kết luận (`Chấp nhận chuyển giao` / `Cần lấy thêm 20 mẫu` / `Không chấp nhận`), biểu đồ histogram/dot-plot với vạch giới hạn tham chiếu; đối với nhánh thiết lập có thêm khoảng tin cậy 90% của giới hạn dưới và trên.
8. **Giới hạn, Diễn giải chưa chốt & Khác biệt với XN360:**
   - Phương pháp gián tiếp (indirect data mining trên dữ liệu bệnh viện) không phải trọng tâm của `EP28-A3c` (nếu mở rộng sau này phải gắn nhãn tách biệt).
   - Bắt buộc duy trì bộ lọc chống PII vì dữ liệu tham chiếu xuất phát từ người khỏe mạnh.
   - **Không mặc định tương đương XN360:** Tab 4 (`SCR-032`) là `ACCESS_RESTRICTED`; chưa biết XN360 hỗ trợ cả nhánh thiết lập ($n \ge 120$) hay chỉ nhánh xác nhận ($n = 20$).

---

### Tiêu chuẩn 4: `CLSI EP17` — Đánh giá Năng lực Phát hiện (`LoB`, `LoD`, `LoQ`)

1. **Tên chính thức & Phiên bản đã xác minh:** **`CLSI EP17-A2`** — *Evaluation of Detection Capability for Clinical Laboratory Measurement Procedures*, 2nd Edition (18/06/2012; tái khẳng định tháng 06/2017).
2. **Nguồn & Trạng thái truy cập:** Danh mục chính thức `clsi.org` — metadata đã xác minh; toàn văn có bản quyền (**`PAYWALLED / ACCESS_RESTRICTED`**, không tái bản).
3. **Khái niệm áp dụng:**
   - **Giới hạn mẫu trắng (`LoB` — Limit of Blank):** Giá trị cao nhất kỳ vọng quan sát được với xác suất $1 - \alpha$ (thường 95%, $\alpha = 0.05$) trên mẫu không chứa chất phân tích.
   - **Giới hạn phát hiện (`LoD` — Limit of Detection):** Nồng độ thấp nhất phân biệt được tin cậy với mẫu trắng ở xác suất $1 - \beta$ (thường 95%, $\beta = 0.05$).
   - **Giới hạn định lượng (`LoQ` — Limit of Quantitation):** Nồng độ thấp nhất đạt được đồng thời yêu cầu độ chính xác/sai số toàn phần (`TEa` hoặc `CV%` mục tiêu định trước).
   - Phân tách hai cấp độ: **Xác nhận công bố nhà sản xuất (Verification)** (nhỏ gọn cho phòng xét nghiệm) vs **Thiết lập (Establishment)** (đa lô thuốc thử, cỡ mẫu lớn hơn).
4. **Tóm tắt phương pháp luận được phép (Clean-Room):**
   - **Xác nhận `LoB`/`LoD` (User Verification):** Chạy tối thiểu 20 phép đo mẫu trắng (cho `LoB`) và 20 phép đo mẫu nồng độ thấp gần `LoD` công bố (cho `LoD`) qua nhiều ngày; tính tỷ lệ kết quả `≤ LoB` (đối với mẫu trắng) và `≥ LoB` (đối với mẫu thấp), đối chiếu ngưỡng phần trăm tối thiểu theo phân phối nhị thức (ví dụ với $N=20$, ngưỡng chấp nhận thường 85% tức $\ge 17/20$).
   - **Thiết lập `LoB`/`LoD` (Classical / Non-parametric / Probit):** Tính `LoB` theo phân vị 95% (phi tham số nếu lệch chuẩn hoặc tham số $\text{Mean}_{\text{blank}} + c_p \cdot \text{SD}_{\text{blank}}$); tính `LoD = LoB + c_p × SD_L` (với `SD_L` gộp từ nhiều mẫu nồng độ thấp và hệ số hiệu chỉnh $c_p = \frac{1.645}{1 - \frac{1}{4f}}$) hoặc hồi quy Probit cho phương pháp báo cáo nhị phân/tỷ lệ dương.
   - **Xác nhận / Thiết lập `LoQ`:** Đánh giá tại các mức nồng độ thấp xem sai số toàn phần (`Westgard RMS` / `|Bias| + 2 SD`) hoặc `CV%` có đạt tiêu chí chất lượng mục tiêu định trước không.
5. **Yêu cầu tính toán:** Kiểm tra phân phối (chuẩn vs phi tham số) cho mẫu trắng; tính `SD_L` gộp đa mẫu và bậc tự do $f = L - J$; hệ số $c_p$; tính tỷ lệ đạt nhị thức cho nhánh xác nhận; đánh giá `LoQ` theo tiêu chí `TE` hoặc `CV%` mục tiêu; hỗ trợ tổng hợp theo từng lô thuốc thử và lấy giá trị bảo thủ (lớn nhất) khi thiết lập đa lô.
6. **Dữ liệu đầu vào bắt buộc:** Chế độ (`Xác nhận` vs `Thiết lập`), giá trị công bố `LoB`/`LoD`/`LoQ` của nhà sản xuất, mục tiêu chất lượng `LoQ` (`TEa` hoặc `CV%` mục tiêu), tập dữ liệu mẫu trắng (theo ngày/lô), tập dữ liệu mẫu nồng độ thấp (kèm giá trị đích nếu đánh giá `Bias`/`TE` cho `LoQ`), mức ý nghĩa $\alpha, \beta$.
7. **Đầu ra kỳ vọng:** Bảng kết quả từng lô & tổng hợp (`LoB`, `LoD`, `LoQ`), tỷ lệ đạt so với ngưỡng nhị thức (nhánh xác nhận), biểu đồ phân bố mẫu trắng vs mẫu thấp với đường đứng `LoB`/`LoD` và biểu đồ precision/TE profile cho `LoQ`, kết luận `Đạt` / `Không đạt`.
8. **Giới hạn, Diễn giải chưa chốt & Khác biệt với XN360:**
   - Thiết bị lâm sàng thường cắt giá trị thấp thành `<0.01` hoặc `0` (censored/truncated output) — cần yêu cầu nhập giá trị tín hiệu/nồng độ thô chưa cắt hoặc chuyển sang nhánh phi tham số/Probit (`Q-018`).
   - **Không mặc định tương đương XN360:** Tab 5 (`SCR-033`) là `ACCESS_RESTRICTED`; chưa biết XN360 hỗ trợ nhánh Verification, Establishment hay cả hai (và có hỗ trợ Probit hay không).

---

### Tiêu chuẩn 5: `CLSI EP12` — Đánh giá Xét nghiệm Định tính (`Qualitative / Binary Output`)

1. **Tên chính thức & Phiên bản đã xác minh:** **`CLSI EP12-Ed3`** — *Evaluation of Qualitative, Binary Output Examination Performance*, 3rd Edition (07/03/2023; thay thế `EP12-A2` 2008).
2. **Nguồn & Trạng thái truy cập:** Danh mục chính thức `clsi.org` — metadata đã xác minh; toàn văn có bản quyền (**`PAYWALLED / ACCESS_RESTRICTED`**, không tái bản).
3. **Khái niệm áp dụng:** Kết quả đầu ra nhị phân (Dương tính / Âm tính), phân tách rạch ròi giữa:
   - **So sánh với Tiêu chuẩn chẩn đoán lâm sàng (`Clinical Reference Standard`):** Độ nhạy lâm sàng (**Sensitivity**), Độ đặc hiệu lâm sàng (**Specificity**), tỷ số khả dĩ (`LR+`, `LR-`), giá trị tiên đoán (`PPV`, `NPV` theo tỷ lệ hiện mắc).
   - **So sánh với Phương pháp so sánh không phải tiêu chuẩn vàng (`Comparative Method`):** Tỷ lệ đồng thuận dương (**PPA** — Positive Percent Agreement), Tỷ lệ đồng thuận âm (**NPA** — Negative Percent Agreement), Tỷ lệ đồng thuận tổng (**OPA** — Overall Percent Agreement) — **tuyệt đối không gọi nhầm PPA/NPA là Sensitivity/Specificity**.
   - **Vùng gần ngưỡng cắt (`C50`, `C5`–`C95`):** Đánh giá độ ổn định kết quả quanh điểm cut-off (đối với xét nghiệm định tính có giá trị ngưỡng bán định lượng).
4. **Tóm tắt phương pháp luận được phép (Clean-Room):** Lập bảng chéo `2×2` giữa phương pháp ứng viên và phương pháp chuẩn/so sánh trên tập mẫu bệnh phẩm ẩn danh (khuyến nghị đủ cả mẫu dương và mẫu âm phủ các mức nồng độ gần cut-off), tính các tỷ lệ hiệu năng kèm **khoảng tin cậy hai phía 95% theo phương pháp Wilson Score** (tránh dùng Wald truyền thống gây sai lệch khi tỷ lệ tiến gần 0% hoặc 100%), và tùy chọn so sánh hai phương pháp ứng viên ghép cặp (McNemar / khoảng tin cậy hiệu tỷ lệ) hoặc xác minh vùng `C5`–`C95`.
5. **Yêu cầu tính toán:**
   - Từ bảng `2×2` `(a, b, c, d)`: tính `Sensitivity`/`PPA` $= a/(a+c)$, `Specificity`/`NPA` $= d/(b+d)$, `OPA` $= (a+d)/N$.
   - Khoảng tin cậy 95% **Wilson Score** cho từng tỷ lệ:
     $$\text{CI}_{\text{Wilson}} = \frac{\hat{p} + \frac{z^2}{2n} \pm z\sqrt{\frac{\hat{p}(1-\hat{p})}{n} + \frac{z^2}{4n^2}}}{1 + \frac{z^2}{n}}$$
   - Tùy chọn tính **Cohen's Kappa** ($\kappa$ kèm CI), **LR+ / LR-**, **PPV / NPV** theo tỷ lệ hiện mắc nhập vào, và kiểm định **McNemar** khi so sánh hai xét nghiệm ứng viên trên cùng tập mẫu.
   - Đánh giá ngưỡng chấp nhận công bố (so sánh giới hạn dưới của CI hoặc ước lượng điểm theo tiêu chí quy định).
6. **Dữ liệu đầu vào bắt buộc:** Loại phương pháp đối chiếu (`Tiêu chuẩn chẩn đoán` vs `Phương pháp so sánh`), danh sách cặp kết quả ẩn danh (`Dương`/`Âm` + tùy chọn cờ `Không xác định/Equivocal`) hoặc nhập trực tiếp bảng `2×2` `(a, b, c, d)`, mức tin cậy (mặc định 95%), tiêu chí chấp nhận tối thiểu (`PPA`/`NPA` hoặc `Sens`/`Spec`), và tùy chọn tỷ lệ hiện mắc (`prevalence`).
7. **Đầu ra kỳ vọng:** Bảng chéo `2×2`, bảng chỉ số đúng thuật ngữ (`Sens/Spec` hoặc `PPA/NPA/OPA`, `Kappa`, `LR`, `PPV/NPV`) kèm khoảng tin cậy Wilson 95%, số mẫu không xác định (báo cáo riêng, không tự loại bỏ âm thầm), biểu đồ thanh kèm thanh sai số CI và kết luận đạt/không đạt.
8. **Giới hạn, Diễn giải chưa chốt & Khác biệt với XN360:**
   - Xử lý kết quả **không xác định (equivocal / invalid)** phải được báo cáo riêng biệt và minh bạch tỷ lệ mẫu bất định.
   - Đánh giá đường cong `C5`–`C95` quanh cut-off là mô-đun tùy chọn phức tạp hơn bảng `2×2` cơ bản (`Q-018`).
   - **Không mặc định tương đương XN360:** Tab 6 (`SCR-034`) là `ACCESS_RESTRICTED`; chưa rõ XN360 triển khai theo `EP12-Ed3` đầy đủ hay chỉ bảng `2×2` kèm Wilson CI.

---

### Tiêu chuẩn 6: `CLSI EP09` — So sánh Phương pháp Đo (`Method Comparison & Bias Estimation`)

1. **Tên chính thức & Phiên bản đã xác minh:** **`CLSI EP09c` (`EP09-Ed3`)** — *Measurement Procedure Comparison and Bias Estimation Using Patient Samples*, 3rd Edition (20/06/2018).
2. **Nguồn & Trạng thái truy cập:** Danh mục chính thức `clsi.org` / `ansi.org` — metadata đã xác minh; toàn văn có bản quyền (**`PAYWALLED / ACCESS_RESTRICTED`**, không tái bản).
3. **Khái niệm áp dụng:** So sánh cặp kết quả trên mẫu bệnh nhân ẩn danh (mã hóa nội bộ, **0 PII**) giữa phương pháp so sánh ($X$) và phương pháp thử nghiệm ($Y$), khuyến nghị tối thiểu $N \ge 40$ mẫu phủ rộng khoảng đo (nhánh phòng xét nghiệm thực hành) hoặc $N \ge 100$ (nhánh nhà sản xuất); phân tích **Biểu đồ khác biệt (`Bland-Altman` — tuyệt đối & `%`)**, **hồi quy chuyên dụng** xử lý sai số trên cả hai trục (**Weighted Deming**, **Deming**, **Passing-Bablok** phi tham số), đánh giá độ chệch y khoa (**Medical Decision Level Bias**) tại các ngưỡng quyết định lâm sàng $X_c$.
4. **Tóm tắt phương pháp luận được phép (Clean-Room):** Thu thập tối thiểu 40 cặp mẫu bệnh nhân ẩn danh phủ đều khoảng đo lâm sàng → kiểm tra trực quan biểu đồ phân tán ($Y$ vs $X$) và biểu đồ sai khác ($Y - X$ và $(Y-X)/X\%$ theo $X$ hoặc $(X+Y)/2$) → phát hiện ngoại lai minh bạch (ESD / khoảng cách chuẩn hóa) → chọn mô hình hồi quy phù hợp với cấu trúc phương sai (hằng số vs tỷ lệ theo nồng độ) → ước lượng hệ số góc (slope), tung độ gốc (intercept), độ chệch dự đoán $\hat{B}(X_c) = (\hat{a} + \hat{b}X_c) - X_c$ cùng khoảng tin cậy 95% (Bootstrap BCa / Jackknife) tại từng ngưỡng quyết định y khoa $X_c$ và đối chiếu với sai số/độ chệch cho phép.
5. **Yêu cầu tính toán:**
   - Thống kê mô tả hai chuỗi, sai khác tuyệt đối $d_i = y_i - x_i$, sai khác tương đối $\%d_i = \frac{y_i - x_i}{x_i}\times 100$ (và mẫu số $(x_i+y_i)/2$ cho Bland-Altman), giới hạn đồng thuận (`LoA`: $\bar{d} \pm 1.96 s_d$).
   - **Passing-Bablok Regression** (phi tham số, không đòi hỏi phân phối chuẩn, dùng trung vị các hệ số góc đôi, khoảng tin cậy 95% theo phân vị hoặc bootstrap; kèm kiểm tra tuyến tính Cusum).
   - **Deming & Weighted Deming Regression** (tỷ số phương sai sai số $\lambda = \sigma_x^2 / \sigma_y^2$, ước lượng `SE` bằng Jackknife hoặc Bootstrap).
   - Ước lượng **Bias tại các Medical Decision Levels ($X_c$)** kèm khoảng tin cậy 95% và so sánh với ngưỡng cho phép (`±Allowable Bias` hoặc `±TEa`).
   - Kiểm tra hệ số tương quan $r$ (chỉ dùng để đánh giá độ rộng dải nồng độ — cảnh báo nếu $r < 0.975$, **không dùng $r$ làm tiêu chí kết luận đồng nhất phương pháp**).
6. **Dữ liệu đầu vào bắt buộc:** Định danh xét nghiệm, đơn vị, phương pháp so sánh ($X$), phương pháp thử nghiệm ($Y$), danh sách cặp mẫu ẩn danh $(x_i, y_i)$ (hỗ trợ dán Excel, hỗ trợ nhập 1 hoặc nhiều lần lặp/mẫu), tùy chọn tỷ số phương sai $\lambda$ (cho Deming), danh sách ngưỡng quyết định y khoa $X_c$ và ngưỡng độ chệch cho phép (tuyệt đối hoặc `%`).
7. **Đầu ra kỳ vọng:** Biểu đồ phân tán ($Y$ vs $X$, đường đẳng thức $Y=X$, đường hồi quy + dải CI), biểu đồ sai khác tuyệt đối & `%` (Bland-Altman + dải chấp nhận), bảng tham số hồi quy (`Slope` + CI 95%, `Intercept` + CI 95%, `Cusum p-value`), bảng đánh giá `Bias` tại từng $X_c$ (kèm CI 95% & kết luận `Đạt`/`Không đạt`), danh sách điểm nghi ngoại lai.
8. **Giới hạn, Diễn giải chưa chốt & Khác biệt với XN360:**
   - Passing-Bablok đòi hỏi $X$ và $Y$ có tương quan dương mạnh và dữ liệu không quá rời rạc (nhiều giá trị trùng lặp làm phức tạp khoảng tin cậy); thuật toán Bootstrap cần cố định seed để bảo đảm tính tái lập (`NFR-007`, `Q-018`).
   - Bắt buộc chặn mọi mã bệnh nhân chứa PII (`BR-002`).
   - **Không mặc định tương đương XN360:** Tab 7 (`SCR-035`) là `ACCESS_RESTRICTED`; chưa biết XN360 triển khai cả Passing-Bablok lẫn Weighted Deming hay chỉ 1 phương pháp.

---

### Tiêu chuẩn 7: `CLSI EP26` — Đánh giá Thay đổi Lô Thuốc thử (`Reagent Lot Change`)

1. **Tên chính thức & Phiên bản đã xác minh:** **`CLSI EP26-Ed2`** — *User Evaluation of Acceptability of a Reagent Lot Change*, 2nd Edition (2022; thay thế `EP26-A` *User Evaluation of Between-Reagent Lot Variation*, 2013/2014). *(Ghi chú đồng hành trên nhãn Tab 8 XN360: `CLSI EP31-A-IR` — Verification of Comparability of Patient Results Within One Health Care System; Approved Guideline—Interim Revision, 2012; hiện CLSI đã cập nhật lên `EP31-Ed2`.)*
2. **Nguồn & Trạng thái truy cập:** Danh mục chính thức `clsi.org` — metadata đã xác minh; toàn văn có bản quyền (**`PAYWALLED / ACCESS_RESTRICTED`**, không tái bản).
3. **Khái niệm áp dụng:** Sai lệch chấp nhận tối đa giữa hai lô thuốc thử (**Critical Difference — `CD`**), sai số ngẫu nhiên trong ngày ($s_r$) và tái lặp ($s_{WL}$), mức rủi ro bỏ sót sai lệch ($\beta$, lực thống kê $1-\beta$, thường 80%–90%), mức rủi ro bác bỏ nhầm ($\alpha$, thường 5%), thiết kế cỡ mẫu bệnh nhân ẩn danh tối thiểu ($N_{\text{samples}}$) tại các mức nồng độ lâm sàng mục tiêu, giá trị ngưỡng bác bỏ (`Rejection Limit — RL`), và theo dõi xu hướng trôi dài hạn qua nhiều lô liên tiếp (**lot-to-lot drift**).
4. **Tóm tắt phương pháp luận được phép (Clean-Room):**
   - **Bước 1 (Lập kế hoạch cỡ mẫu):** Dựa vào độ chụm lịch sử của phương pháp ($s_r$, $s_{WL}$ — có thể tham chiếu từ `MOD-003` IQC / `EP15-A3`), sai lệch tới hạn `CD`, xác suất lỗi loại I ($\alpha$) và loại II ($\beta$), tính số lượng mẫu bệnh nhân ẩn danh tối thiểu cần chạy song song trên Lô cũ và Lô mới tại mỗi mức nồng độ lâm sàng quan trọng và giới hạn bác bỏ `RL` tương ứng.
   - **Bước 2 (Thực nghiệm & Đánh giá):** Chạy song song từng mẫu bệnh nhân trên Lô hiện hành ($x_i$) và Lô ứng viên ($y_i$), tính hiệu số $d_i = y_i - x_i$ (hoặc `%`), tính trung bình sai khác $\bar{d}$ (tại từng khoảng nồng độ), so sánh $|\bar{d}|$ với giới hạn bác bỏ `RL` (và kiểm tra xem từng mẫu có vượt ngưỡng bất thường hay không).
   - **Bước 3 (Theo dõi tích lũy đa lô):** Lưu vết $\bar{d}$ theo trình tự lô để phát hiện tích lũy độ trôi vượt `CD` qua nhiều đợt đổi lô liên tiếp dù mỗi đợt riêng lẻ vẫn đạt.
   - *(Ghi chú `CLSI EP31`: Khi phòng xét nghiệm vận hành nhiều máy/hệ thống trong cùng cơ sở, `EP31` bổ sung khung so sánh tính tương đương định kỳ giữa các thiết bị bằng mẫu bệnh nhân ẩn danh so với giới hạn khác biệt lâm sàng cho phép.)*
5. **Yêu cầu tính toán:**
   - Tính sai số chuẩn của chênh lệch trung bình theo thiết kế lặp ($s_r$, $s_{WL}$, số lần lặp/mẫu) để ước lượng cỡ mẫu $N$ và ngưỡng bác bỏ `RL` đáp ứng $(\alpha, \beta, \text{CD})$.
   - Tính $d_i = y_i - x_i$, $\%d_i = \frac{y_i - x_i}{x_i}\times 100$, $\bar{d}$, `SD_d`, khoảng tin cậy của $\bar{d}$ và so sánh $|\bar{d}| \le \text{RL}$.
   - Tính tổng độ trôi tích lũy qua chuỗi lịch sử các đợt đổi lô đã chốt của cùng xét nghiệm/thiết bị.
6. **Dữ liệu đầu vào bắt buộc:** Định danh xét nghiệm, đơn vị, thiết bị, mã Lô hiện hành & Lô mới, độ chụm nền ($s_r$, $s_{WL}$), `CD` (tuyệt đối hoặc `%`) theo từng dải nồng độ, $\alpha$, lực thống kê $1-\beta$, danh sách cặp kết quả mẫu bệnh nhân ẩn danh $(x_i, y_i)$ (cấm PII `BR-002`).
7. **Đầu ra kỳ vọng:** Cỡ mẫu đề xuất & giới hạn bác bỏ `RL`, bảng sai khác từng mẫu và trung bình theo dải nồng độ, biểu đồ sai khác theo nồng độ kèm vạch `±RL` và `±CD`, biểu đồ theo dõi trôi tích lũy qua các lô trước đó, kết luận `Chấp nhận lô mới` / `Từ chối lô mới`.
8. **Giới hạn, Diễn giải chưa chốt & Khác biệt với XN360:**
   - Bản `EP26-Ed2` (2022) cập nhật bảng tra/thuật toán chọn cỡ mẫu và nhấn mạnh kiểm soát trôi tích lũy so với `EP26-A` (2013); cần chốt mô hình tính `RL` và phạm vi tách/gộp `EP31` so sánh đa máy tại `Q-018`.
   - Không dùng vật liệu QC thay cho mẫu bệnh nhân khi đánh giá đổi lô do hiệu ứng nền mẫu (matrix effect / non-commutability).
   - **Không mặc định tương đương XN360:** Tab 8 (`SCR-036`) là `ACCESS_RESTRICTED`; chưa biết XN360 gộp `EP26 Ed2` và `EP31-A-IR` thành 2 chế độ chọn trong cùng tab hay tách bảng riêng.

---

### Tiêu chuẩn 8: `CLSI EP15-A3` — Xác nhận Độ chụm & Ước tính Độ đúng (Tham chiếu Cốt lõi MVP 2)

1. **Tên chính thức & Phiên bản đã xác minh:** **`CLSI EP15-A3`** — *User Verification of Precision and Estimation of Bias; Approved Guideline — Third Edition* (11/09/2014; tái khẳng định tháng 09/2019).
2. **Nguồn & Trạng thái truy cập:** Danh mục chính thức `clsi.org` — metadata đã xác minh; toàn văn có bản quyền (**`PAYWALLED / ACCESS_RESTRICTED`**, không tái bản).
3. **Khái niệm áp dụng:** Thiết kế thực nghiệm $k$ ngày × $n$ lần lặp/ngày (chuẩn tối thiểu $5 \times 5 = 25$ phép đo/mức trên $\ge 2$ mức nồng độ), phân tích phương sai 1 chiều (`One-Way ANOVA` tách phương sai trong ngày $V_W$ và giữa ngày $V_B$), độ lặp lại ($s_r$), độ chụm tái lặp trong phòng xét nghiệm ($s_{WL}$), bậc tự do Satterthwaite ($\text{df}_{WL}$), **Giới hạn Xác nhận Trên (`UVL`)** có hiệu chỉnh đa mẫu ($\alpha / N_{\text{sample}}$), kiểm định ngoại lai **Grubbs 2 phía** (mức 1%), và **Khoảng Xác nhận Độ đúng (`Verification Interval — VI`)** theo 6 kịch bản nguồn giá trị đích (Mục 3.3).
4. **Tóm tắt phương pháp luận được phép (Clean-Room):** Thu thập ma trận $k \times n$ phép đo cho từng mức → sàng lọc ngoại lai Grubbs → chạy One-Way ANOVA tính $s_r$, $s_b$, $s_{WL}$ → so sánh trực tiếp với công bố nhà sản xuất ($\sigma_R$, $\sigma_{WL}$); nếu vượt công bố thì tính `UVL` theo hệ số $F = \sqrt{\chi^2_{1-\alpha/N_{\text{sample}},\,\text{df}} / \text{df}}$ để kiểm tra đạt trong giới hạn thống kê → tính `Bias` và `Verification Interval` ($\text{TV} \pm m \cdot \text{SE}_c$) qua 1 trong 6 kịch bản `SE_RM` (`A1..A4`, `B/C`, `D/E`) kèm tiêu chí lâm sàng (`allowable_bias`).
5. **Yêu cầu tính toán, Đầu vào & Đầu ra:** Đã đặc tả hoàn chỉnh, chi tiết hóa thành **`FR-016`–`FR-025`**, **`CALC-009`–`CALC-012`** (kèm công thức đầy đủ và test vector kiểm chứng) tại **`02_Requirements/MV_EP15_MVP2_SPECIFICATION.md`**, `5` bảng DDL `mv_*` tại `DATA_ENTITY_CATALOG.md`, `API-014`–`019` tại `TO_BE_API_CONTRACTS.md` và `TC-045`–`054` tại `BLACK_BOX_COMPARISON_FRAMEWORK.md` *(không lặp lại nguyên văn tại đây để tránh trùng lặp)*.
6. **Giới hạn, Diễn giải chưa chốt & Khác biệt với XN360:**
   - Khi thiết kế bị mất cân bằng (unbalanced $n_i$ do loại 1 điểm ngoại lai được phê duyệt), cần dùng $n_0 = \frac{1}{k-1}(N - \frac{\sum n_i^2}{N})$ và công thức Welch-Satterthwaite chính xác cho $\text{df}_c$ khi $\text{SE}_{RM} > 0$.
   - Trên XN360 (`EV-002`), chỉ mới quan sát giao diện tĩnh và kết quả mẫu `Glucose` (`OBSERVED`); cài đặt máy chủ nội bộ về làm tròn bậc tự do, quy trình loại trừ ngoại lai Grubbs và xử lý mất cân bằng vẫn là **`INFERRED` / `UNKNOWN`**.
