# WORKFLOW CATALOG — Danh mục Quy trình Nghiệp vụ XN360 (`WF-001`–`WF-010`)

Tài liệu này mô tả chi tiết các quy trình nghiệp vụ quan sát được trong đợt **`AUTO-002 — FUNCTION-LEVEL DEEP SURVEY`** (`RL-012`–`RL-013`), tuân thủ chuẩn `CONVENTIONS_AND_TEMPLATES.md` Mục 5.4 và phân tách rõ:
1. **Bước quan sát trực tiếp (`OBSERVED`)**
2. **Bước suy luận từ giao diện (`INFERRED`)**
3. **Bước chưa thể khảo sát do giới hạn `READ_ONLY` / cần ghi dữ liệu / `Q-014` / `Q-016` (`UNKNOWN` / `ACCESS_RESTRICTED`)**

> **Tuyên bố trung thực:** Không xác nhận bất kỳ logic xử lý phía máy chủ (server-side) nào ở mức `VERIFIED` chỉ từ quan sát giao diện.

---

## [WF-001] Điều hướng Đa phân hệ & Truy cập Song song SPA / SSR Công khai
- **Phân hệ:** `MOD-001` (`SCR-001`, `SCR-002`, `SCR-023`, `SCR-024`, `SCR-029`) | **Phiên:** `RL-012`, `RL-013` | **Bằng chứng:** `EV-001`, `EV-008`, `EV-011`
- **Trạng thái:** `PARTIAL` | **Nhãn tri thức:** `OBSERVED` *(nhánh đọc)* / `UNKNOWN` *(nhánh xác thực)*

### Hiện trạng (`AS-IS`)
```mermaid
flowchart LR
    U["Người dùng truy cập xn360.cloud"] --> P{"Kênh truy cập"}
    P -->|"Trang công khai SSR (/van-ban, /dieu-khoan)"| SSR["Đọc tài liệu công khai (không cần phiên)"]
    SSR -->|"Bấm Mở công cụ (#xacnhan)"| AUTH{"Đã có phiên qc_sess?"}
    P -->|"Vào SPA (#trangchu..#baiviet)"| AUTH
    AUTH -->|"Chưa (UNKNOWN UI)"| LOGIN["Đăng nhập / Đăng ký + Turnstile (chưa khảo sát)"]
    AUTH -->|"Đã đăng nhập (OBSERVED)"| HOME["SCR-001 Trang chủ (#trangchu)"]
    HOME --> NAV["Sidebar 10 phân hệ / 7 thẻ Bento Grid"]
    NAV --> MODS["MOD-002 .. MOD-010"]
```
- **Điểm bắt đầu:** Truy cập `https://xn360.cloud/` hoặc 1 trong `7` đường dẫn SEO công khai (`/van-ban`, `/tieu-ban`, `/xet-nghiem`, `/mo-phong`, `/tin`, `/bai-viet`, `/dieu-khoan` — xác nhận đủ ở `RL-023`–`024`).
- **Các bước quan sát trực tiếp (`OBSERVED`):** (1) Từ `#trangchu`, chọn 1 trong 10 tab Sidebar hoặc 7 thẻ Bento để chuyển tức thời sang phân hệ đích; thanh `Tiếp tục làm việc` (`UI-003`, `FEAT-071`) đổi động sang `IQC · Lab mẫu` trong bộ nhớ SPA khi vừa ghé `#qc` và tự hoàn nguyên về `Hồ sơ 1 · mục 1` khi tải lại SPA (`RL-024`); (2) Mở 6 tuyến SSR tri thức dùng vỏ `UI-052` sạch email & không watermark ẩn; riêng `/dieu-khoan` dùng vỏ tối giản chỉ giữ sidebar trái (bỏ header & footer).
- **Các bước chưa thể xác minh (`UNKNOWN`):** Biểu mẫu đăng nhập (`SCR-002`), luồng `Cloudflare Turnstile`, luồng `Đổi mật khẩu`, `Đăng xuất` và `Góp ý / Hỏi đáp` (không kích hoạt để giữ phiên & tránh thao tác nhóm C).

---

## [WF-002] Quy trình Xác nhận Độ chụm & Độ đúng Phương pháp Xét nghiệm (`CLSI EP15-A3`)
- **Phân hệ:** `MOD-002` (`SCR-003`, `SCR-030`–`SCR-036`) | **Phiên:** `RL-013` | **Bằng chứng:** `EV-002`, `EV-011`
- **Trạng thái:** `PARTIAL` | **Nhãn tri thức:** `OBSERVED` *(khung hiển thị)* / `INFERRED` *(luồng tính & chốt)*

### Hiện trạng (`AS-IS`)
```mermaid
flowchart TD
    S["1. Chọn/Tạo Hồ sơ (Hồ sơ 1 — 1/6 hồ sơ)"] --> T["2. Chọn 1/8 mục CLSI (đã quan sát Mục 1: EP15-A3)"]
    T --> CFG["3. Nhập Thông tin đợt xác nhận (k, n, α, Nsample, thập phân)"]
    CFG --> MAT["4. Nhập/Dán Excel ma trận k×n cho từng mức QC"]
    MAT --> CLAIM["5. Nhập Công bố NSX (CV%/SD) & Chọn 1/6 kịch bản Giá trị đích (TV)"]
    CLAIM --> CALC["6. Tính toán server-side (INFERRED): ANOVA, Grubbs, UVL, Độ đúng"]
    CALC --> VIEW["7. Xem Tổng hợp đa mức, KPI, Biểu đồ theo ngày, Bảng UVL & Thẻ Độ đúng (OBSERVED)"]
    VIEW --> LOCK["8. Chốt hồ sơ / Kiểm tra mã / Xuất Word có watermark (UNKNOWN — bị khóa ghi)"]
```
- **Vai trò/tài khoản:** Tài khoản đã đăng nhập (gói `Miễn phí`: tối đa `6` hồ sơ).
- **Dữ liệu đầu vào quan sát được:** Thông tin đợt xác nhận (9 trường), ma trận `k×n` kết quả đo, công bố NSX (`repeatability`, `within-lab`), giá trị đích `TV` + kịch bản (6 loại) + sai lệch cho phép.
- **Kết quả đầu ra quan sát được:** Bảng tổng hợp đa mức 9 cột, Bảng ANOVA (`MS₁`, `MS₂`), kết quả Grubbs, Biểu đồ kết quả theo ngày, Bảng độ chụm 10 cột (`UVL`), Thẻ độ đúng (`Bias`, `SE_c`, `df_c`, `m`, `Khoảng xác nhận`), nhãn kết luận `Đạt` / `Đạt (≤ UVL)` / `Đạt (bias chấp nhận)`.
- **Phân tách trung thực:**
  - *Quan sát trực tiếp (`OBSERVED`):* Toàn bộ cấu trúc đầu vào & kết quả hiển thị trên bộ dữ liệu ví dụ `Glucose` (`Hồ sơ 1`).
  - *Suy luận từ giao diện (`INFERRED`):* Thứ tự nhập liệu → tự động tính toán lại server-side (theo công bố B.2 `EV-011`) → cập nhật bảng tổng hợp.
  - *Chưa thể khảo sát do khóa ghi (`ACCESS_RESTRICTED`/`UNKNOWN`):* Tạo/đổi tên/chốt hồ sơ, xóa trắng/thêm mức, xuất Word, và 7 quy trình CLSI ở Mục 2–8 (`SCR-030`–`SCR-036`).

---

## [WF-003] Quy trình Vận hành Nội kiểm 5 Bước (`CLSI C24 Ed4` · `Westgard` · `Sigma`)
- **Phân hệ:** `MOD-003` (`SCR-004`–`SCR-008`) | **Phiên:** `RL-013` | **Bằng chứng:** `EV-003`, `EV-011`
- **Trạng thái:** `PARTIAL` | **Nhãn tri thức:** `OBSERVED` *(khung 5 bước trên `Lab mẫu`)* / `UNKNOWN` *(thao tác ghi & chạy `Tính`)*

### Hiện trạng (`AS-IS`)
```mermaid
flowchart LR
    L["Chọn Lab (Lab mẫu chỉ xem / Tạo Lab riêng)"] --> B1["Bước 1: Danh mục (XN & TEa, Thiết bị, PP, Mẫu QC & lô, Chuỗi)"]
    B1 --> B2["Bước 2: Khoảng kiểm soát (TB ± 2 SD theo Lô)"]
    B2 --> B3["Bước 3: Nhập kết quả ngày/lần chạy + Đánh giá tức thời"]
    B3 --> V{"Vi phạm Westgard?"}
    V -->|"Có lỗi đỏ (1_3s, 2_2s, R_4s, 4_1s, 10_x)"| STOP["Cảnh báo: Không trả KQ bệnh nhân, tìm nguyên nhân, đánh giá lại KQ"]
    V -->|"Đạt / Chỉ cảnh báo 1_2s"| B4["Bước 4: Biểu đồ SDI & Bảng vi phạm"]
    STOP --> B4
    B4 --> B5["Bước 5: Tổng hợp dài hạn (Chọn kỳ → Tính TB/SD/CV/Bias/TE/Sigma)"]
```
- **Điều kiện chuyển bước:** Tuần tự từ thiết lập danh mục nền (Bước 1) → khoảng kiểm soát hiệu lực của lô (Bước 2) → kết quả chạy hằng ngày (Bước 3) → theo dõi biểu đồ SDI & xử lý vi phạm (Bước 4) → tổng hợp kỳ & đề xuất Sigma/Westgard (Bước 5).
- **Nhánh xử lý quan sát được (`OBSERVED`, cập nhật `RL-022`–`024`):** Đã quan sát đủ 4 danh mục con Bước 1 + bảng inline `UI-049` (`B2402`/`A2401`), đổi lô/máy Bước 2, `Lần 2` Bước 3, vi phạm Westgard kèm khuyến cáo dừng trả KQ, lọc động Bước 4 (mặc định `3 tháng gần nhất` `432` điểm, `1 tháng` `124` điểm, `Tự chọn` kế thừa preset trước, checkbox `1_2s` `14→27` dòng, bỏ `HS-02` `432→216` điểm) và Bước 5 (mặc định `Tháng 10/2026`, `Tự chọn…` khởi tạo cố định 6 tháng).
- **Chưa thể khảo sát (`UNKNOWN`/`ACCESS_RESTRICTED`):** Tạo Lab thật, modal `Thiết lập / sửa` Bước 2, lưu kết quả thật Bước 3, modal ghi chú khắc phục/loại điểm thống kê Bước 4 và kết quả sau khi bấm `Tính` Bước 5.

---

## [WF-004] Quy trình Tra cứu Hệ thống Tài liệu `ISO 15189:2022` & Đối chiếu `QĐ 2429`
- **Phân hệ:** `MOD-004` (`SCR-009`–`014`) | **Phiên:** `RL-013`, `RL-022`–`024` | **Bằng chứng:** `EV-004`, `RL-022`–`024`
- **Trạng thái:** `PARTIAL` | **Nhãn tri thức:** `OBSERVED`

### Hiện trạng (`AS-IS`)
1. **Điểm bắt đầu (`SCR-009`):** Vào `#tailieu` xem tổng quan `190` tài liệu (`PB1.0`), `Bản đồ quá trình` (`3` ST + `31` QT: `21 QL + 10 KT` qua Chương 4–8 & Module 9 POCT) và `Luồng mẫu xét nghiệm` (`7.2`: 2 link → `7.3`: 7 link → `7.4`: 2 link).
2. **4 nhánh tra cứu đã kiểm thử (`OBSERVED` `RL-022`–`024`):**
   - Nhánh A: Mở `Tài liệu` (`SCR-011`) tìm kiếm tách từ không dấu (`"nội kiểm"` → `8` TL, `"zzzzzz"` → `0` TL không thông báo trống) → mở trang SOP chi tiết (`SCR-013`, mẫu `QL-401`).
   - Nhánh B: Vào `Tra điều khoản` (`SCR-010`) bấm chip `7.3.7.2 c` (`5 ý/2 ĐK`), `SR-04 8.1.2` (`3 ý/1 ĐK`), `ISO 7.3.4` (`8 ý/1 ĐK`); phân biệt 2 nhánh lỗi rõ ràng (`"zzzzzz"` → `"Không hiểu số điều khoản..."` vs `"9.9.9"` → `"Không có ý nào của điều khoản 9.9.9."`).
   - Nhánh C: Vào `Tham số (PL-03)` (`SCR-014`) xem đủ `108` dòng `TS-xx` (không bộ lọc; `TS-83..92` xếp trước `TS-80..82`; 4 dòng cắt cụt ở dấu phẩy).
   - Nhánh D: Vào `Đối chiếu với 2429` (`SCR-012`, `PL-06`) lọc đủ 3 combobox (`Chương I` `15/169`, `Đáp ứng` `143/169`, `Bằng chứng thực tế` `26/169`, `(*)` `15/169`, `(***)` `18/169`, `"nội kiểm"` `12/169`, `"zzzzzz"` `0/169` ẩn hết bảng không thông báo trống).
3. **Đọc tài liệu trực tuyến & Bộ đếm A.12:** Đọc `QL-401` web-only kèm watermark; lưu ý mở phụ lục `PL-03`/`PL-06` cũng tăng `Số lượt tham khảo tài liệu` (`1.252→1.254` khi tải lại `#tailieu`, `RL-024`).
4. **Chưa khảo sát (`ACCESS_RESTRICTED`):** Tính năng gói trả phí (`PL-01` tự đánh giá/ghi chú nêu tại A.2), khung nổi video và 189 tài liệu còn lại (tôn trọng A.12).

---

## [WF-005] Quy trình Tra cứu Tiêu bản Kính hiển vi (`MOD-005`)
- **Phân hệ:** `MOD-005` (`SCR-015`–`017`, `SCR-037`–`039`, `SCR-041`) | **Phiên:** `RL-013`, `RL-022`–`024` | **Bằng chứng:** `EV-005`, `RL-022`–`024`
- **Trạng thái:** `PARTIAL` | **Nhãn tri thức:** `OBSERVED` *(tra cứu 4/4 ngành)* / `ACCESS_RESTRICTED` *(luyện đọc động)*

### Hiện trạng (`AS-IS`)
1. Vào `#tieuban` (mở thẳng `Huyết học`) hoặc SSR `/tieu-ban` (Hub 4 thẻ: `154` ĐT đích · `730` tiêu bản) → chọn 1 trong 4 ngành (`Huyết học` 234, `Vi khuẩn` 164, `Cặn nước tiểu` 93, `Kí sinh trùng` 239 — cả 4 đều không có tìm kiếm).
2. Mở đối tượng đích (`SCR-016` — đã khảo sát đủ 4 ngành: `Bạch cầu trung tính`, `S. aureus`, `Hồng cầu đĩa lõm`, `E. histolytica`) → bộ đếm lượt tham khảo tăng live (`182→185`) → đọc `Đặc điểm nhận dạng`, `Dễ nhầm với`, `Căn cứ`.
3. Quan sát thư viện ảnh → checkbox `[x] Hiện mũi tên` (render cố định kể cả trên đối tượng không có overlay mũi tên như `E. histolytica`; một số ảnh đa mục tiêu có thêm mũi tên trắng phụ) → bấm ảnh mở Lightbox `<details>`/`<summary>` (chỉ hiện ảnh + 1 dòng chú thích đáy, không nút `×`/Prev-Next, phím `Escape` không đóng được — `RL-024`).
4. **Chưa khảo sát (`ACCESS_RESTRICTED`):** Phiên làm bài động 20 ảnh của `Luyện đọc tế bào` (`WF-010`) và zoom/pan JS.

---

## [WF-006] Quy trình Tra cứu Thư viện `778` Xét nghiệm (`MOD-006`)
- **Phân hệ:** `MOD-006` (`SCR-018`–`020`, `SCR-042`) | **Phiên:** `RL-013`, `RL-022`–`023` | **Bằng chứng:** `EV-006`, `RL-022`–`023`
- **Trạng thái:** `PARTIAL` | **Nhãn tri thức:** `OBSERVED`

### Hiện trạng (`AS-IS`)
1. Vào `#xetnghiem` (`SCR-018`) hoặc SSR `/xet-nghiem` (`SCR-042`) → chọn 1 trong 6 chuyên ngành (`56` nhóm bệnh học đã kiểm kê đủ ở `RL-022`) hoặc gõ ô `Tìm xét nghiệm` (`"glu"` → danh sách phẳng 23 kết quả qua 5 ngành khớp chuỗi con + viết tắt).
2. Trên trang chuyên ngành (`SCR-019`) → mở nhóm bệnh học → chọn xét nghiệm.
3. Trên trang chi tiết (`SCR-020`) → hỗ trợ 2 biến thể mẫu: đầy đủ 7 khối (`Glucose`) hoặc mẫu hiển thị điều kiện 3 khối (`HIV`: `Nguyên lý`, `Nhận định kết quả`, `Yếu tố ảnh hưởng`, 0 bảng — `RL-022`).

---

## [WF-007] Quy trình Học & Thực hành Mô phỏng Phản ứng 3D (`MOD-007`)
- **Phân hệ:** `MOD-007` (`SCR-021`, `SCR-022`, `SCR-043`) | **Phiên:** `RL-013`, `RL-022`–`024` | **Bằng chứng:** `EV-007`, `RL-022`–`024`
- **Trạng thái:** `PARTIAL` | **Nhãn tri thức:** `OBSERVED` *(khung tĩnh đủ 4/4 bài)* / `ACCESS_RESTRICTED` *(thực thi động WebGL)*

### Hiện trạng (`AS-IS`)
1. Chọn 1 trong 4 bài mô phỏng trên `#mophong` (`SCR-021`) hoặc SSR `/mo-phong` (`SCR-043`): `Anti-HCV` (8 bước, 5 kịch bản + 2 lỗi), `Calci` (5 bước đo quang, 6 kịch bản + 1 lỗi, cột `Độ hấp thụ thay đổi`), `FT4` (8 bước cạnh tranh, 4 kịch bản + 1 lỗi), `TSH` (8 bước, 4 kịch bản + 2 lỗi).
2. Chọn kịch bản mẫu hoặc thí nghiệm lỗi: đổi kịch bản tĩnh trên cả `TSH` và `Calci` đổi trạng thái `pressed` nhưng giữ nguyên văn bản Bước 1 (`RL-023`–`024`).
3. Thực hiện tuần tự 5 hoặc 8 bước bằng kéo-thả dock thuốc thử hoặc `▶ Tự chạy` *(chưa kích hoạt ở `READ_ONLY`)* → đối chiếu kết quả (`Ánh sáng` / `Độ hấp thụ thay đổi`) với 3 thẻ `Các bước phản ứng`, `Thông số theo tài liệu`, `Lưu ý và nguồn`.

---

## [WF-008] Quy trình Lọc & Đọc Tri thức Chuẩn hóa (Văn bản Pháp quy & Bài viết)
- **Phân hệ:** `MOD-008`, `MOD-010` (`SCR-023`–`025`, `SCR-027`–`028`, `SCR-045`) | **Phiên:** `RL-013`, `RL-022`–`023` | **Bằng chứng:** `EV-008`, `EV-010`, `RL-022`–`023`
- **Trạng thái:** `PARTIAL` | **Nhãn tri thức:** `OBSERVED`

### Hiện trạng (`AS-IS`)
- **Nhánh Văn bản (`MOD-008`):** Mở `#vanban` hoặc `/van-ban` → lọc theo `Tình trạng hiệu lực` (`Hết hiệu lực`: `4/29`) hoặc tìm kiếm `Tìm văn bản` (`"2429"` → `1/29`, `"zzzzzz"` → `0/29` `"Không có văn bản phù hợp."`, `RL-022`) → mở trang chi tiết (`33/2026/TT-BYT`) đọc 9 metadata, lược trích theo chương, điểm lưu ý PXN → link nguồn chính phủ bên ngoài *(không bấm)*.
- **Nhánh Bài viết (`MOD-010`):** Mở `#baiviet` (`16` bài) hoặc SSR `/bai-viet` → lọc theo 4 chuyên mục đổi hash `#baiviet/chu-de/<slug>`, thêm breadcrumb & đổi `h1` động (`3`/`9`/`16`, `RL-022`) → mở chi tiết bài viết (`biotin`) → dùng `Mục lục` 12 mục, đọc `Tài liệu tham khảo` và điều hướng sang `Bài viết liên quan`.

---

## Phần 9: Phân tích các Quy trình Còn thiếu (`WF-009` & `WF-010` — Bổ sung `RL-017`)

> **Nguyên tắc chống suy diễn (`RL-017`):** Tuyệt đối **KHÔNG suy diễn hành vi xác thực chưa có tài liệu**; chỉ ghi nhận đúng các công bố công khai từ `/dieu-khoan` (`EV-011`) và đánh dấu rõ mọi bước giao diện chưa quan sát là `UNKNOWN` hoặc `ACCESS_RESTRICTED`.

### [WF-009] Quy trình Xác thực & Vòng đời Phiên Đăng nhập (`Authentication & Session Lifecycle`)
- **Phân hệ:** `MOD-001` (`SCR-002`, `FEAT-007`, `FEAT-008`, `FEAT-009`) | **Phiên:** `RL-017` | **Bằng chứng:** `EV-001`, `EV-011`
- **Trạng thái:** `NOT_STARTED` / `BLOCKED` | **Nhãn tri thức:** `UNKNOWN` *(UI & luồng thực thi chưa quan sát)* / `OBSERVED` *(chỉ các công bố văn bản trong `/dieu-khoan` B.2 & B.7)*
- **Những gì CHỈ được công bố công khai tại `/dieu-khoan` (`EV-011` — không phải quan sát UI trực tiếp):**
  - Đăng ký yêu cầu email thật (chặn tên miền dùng 1 lần + kiểm tra DNS), có `Cloudflare Turnstile` ở đăng ký/quên mật khẩu, có thể áp dụng phê duyệt quản trị (A.4).
  - Mật khẩu băm `PBKDF2-SHA256`; phiên dùng cookie `HttpOnly`/`Secure` `qc_sess` (kèm cookie di chuyển 60 giây `qc_mv` từ `qc.xn360.cloud`); áp dụng giới hạn thiết bị đồng thời và khóa đăng nhập khi sai nhiều lần (B.2, B.7).
- **Toàn bộ các bước chưa quan sát & KHÔNG suy diễn (`UNKNOWN` / `ACCESS_RESTRICTED`):**
  - Bố cục & đường dẫn cụ thể của biểu mẫu Đăng nhập / Đăng ký / Quên mật khẩu (`SCR-002` — không bấm `Đăng xuất` để bảo toàn phiên người dùng).
  - Thông báo lỗi khi sai mật khẩu, bị khóa tài khoản, hết phiên `qc_sess` hoặc vượt số thiết bị đồng thời (`UNKNOWN`).
  - Chính sách độ dài/độ phức tạp mật khẩu, thời hạn phiên (TTL) và giao diện modal `Đổi mật khẩu` (`FEAT-007` — `ACCESS_RESTRICTED`).
- **Định hướng `TO-BE` độc lập (Clean-Room):** Thiết kế luồng xác thực riêng bằng **`OAuth2/OIDC + RBAC`** (`ADR-006`, `API-001`–`002`, `TC-009`, `TC-021`–`022`), không sao chép hay phụ thuộc cơ chế cookie phiên của XN360.

### [WF-010] Quy trình `Luyện đọc tế bào` (`MOD-005` Practice Mode)
- **Phân hệ:** `MOD-005` (`SUB-017`, `SCR-017`, `FEAT-046`) | **Phiên:** `RL-017`, cập nhật `RL-022` | **Bằng chứng:** `EV-005`, `RL-022`
- **Trạng thái:** `PARTIAL` *(Landing `SCR-017` `OBSERVED` ở `RL-022`; phiên làm bài động giữ `BLOCKED`/`ACCESS_RESTRICTED`)* | **Nhãn tri thức:** `OBSERVED` *(màn hình chọn chế độ)* / `ACCESS_RESTRICTED` *(luồng làm bài & chấm điểm)*
- **Quan sát trực tiếp (`EV-005`, `RL-022`):** Trên `#tieuban/luyen-doc` hiển thị tiêu đề `Luyện đọc tế bào`, quy ước `Mỗi phiên 20 ảnh`, **2 nút chọn chế độ** (`Tủy xương · 13 loại tế bào, có tế bào non` và `Máu ngoại vi · 8 nhóm tế bào của người khỏe mạnh`), lưu ý `Kết quả chỉ lưu trên trình duyệt này` (local storage; không có nút Start riêng) và bộ đếm tổng thể (`6 lượt luyện đọc`).
- **Phần chưa quan sát (`UNKNOWN` / `ACCESS_RESTRICTED`):** Màn hình hiển thị câu hỏi từng ảnh, cơ chế chọn đáp án, chấm điểm, giải thích đáp án và xem lại cuối phiên (không bấm chạy bài thi để giữ thuần `READ_ONLY`).
- **Định hướng `TO-BE` độc lập (Clean-Room):** Đã đặc tả chi tiết tại `02_Requirements/MOD-005_MICROSCOPY_DEEP_SPECIFICATION.md` (Pha 6C, nguồn mở `CC BY 4.0`).
