# MOD-004 TO MOD-010 DOCUMENTATION BACKLOG — Kế hoạch Đặc tả Sâu 7 Phân hệ Mở rộng (Theo Thứ tự Chuẩn)

- **Phạm vi:** 7 phân hệ mở rộng theo đúng thứ tự thiết lập của dự án: **`MOD-004` → `MOD-005` → `MOD-006` → `MOD-007` → `MOD-008` → `MOD-009` → `MOD-010`**.
- **Phiên bản:** `RL-018` (`2026-11-27`) | **Chiến lược:** `CLEAN-ROOM INDEPENDENT RECONSTRUCTION` (`ZERO-CODE / DOCUMENTATION-FIRST`, `0` tương tác Production, duy trì cổng `Q-016` & `Q-014`).
- **Mục tiêu:** Chuyển hóa khoảng trống đã kiểm toán ở `RL-017` (`FUNCTION_LEVEL_INVENTORY.md` Mục 8) thành **hàng đợi đặc tả sâu có cấu trúc (`Structured Documentation Backlog`)** gắn chuẩn 20 mục **`A`–`T`** (`RL-018` Mục 4), phân tách rõ tài sản tri thức tự biên soạn/mã mở hợp pháp (`Clean-Room`) với các vùng bị chặn quyền/bản quyền (`ACCESS_RESTRICTED` / `UNKNOWN`).

> **Nguyên tắc Quản trị IP & Bản quyền cho `MOD-004`–`MOD-010`:**
> - **Tuyệt đối không sao chép nội dung biên soạn có bản quyền của XN360** (đặc biệt bộ `190` tài liệu ISO 15189 có watermark & điều khoản A.12 tại `EV-011`, văn bản lược trích tự viết, bài viết chuyên môn và mã/asset 3D).
> - Toàn bộ dữ liệu `TO-BE` của 7 phân hệ này phải được **tự biên soạn độc lập** hoặc xây dựng từ **nguồn công khai/mã mở hợp pháp** (`ISO 15189:2022` gốc được mua bản quyền sử dụng, `QĐ 2429/QĐ-BYT`, văn bản quy phạm pháp luật từ Cổng Thông tin Chính phủ/Bộ Y tế, tập ảnh tiêu bản `CC BY 4.0` / `TCIA` có ghi công đầy đủ).

---

## Tổng quan Hàng đợi Đặc tả (`MOD-004` → `MOD-010`)

| Thứ tự & `MOD` | Tên phân hệ | Nền `RL-017` (`AS-IS`) | Bằng chứng gốc | Hạng mục `A`–`T` đã có đủ nền | Hạng mục `A`–`T` cần đặc tả sâu | Độ ưu tiên tài liệu hóa | Lộ trình `TO-BE` |
| --- | --- | --- | --- | --- | --- | --- | --- |
| **1. `MOD-004`** | Hệ thống ISO 15189 | `PARTIAL` (`5/6` SCR, `5/8` FEAT OBS, `3` AR) | `EV-001`, `004`, `011` | `A, B, C, D, K, O, Q` | **ĐÃ LẬP ĐẶC TẢ SÂU (`RL-021`)** → `MOD-004_ISO15189_DEEP_SPECIFICATION.md` | `P1` *(DONE Clean-Room Spec)* | `API-022`, Khung QMS + Tự chấm QĐ 2429 |
| **2. `MOD-005`** | Tiêu bản | `PARTIAL` (`2/6` SCR, `4/6` FEAT OBS, `2` AR) | `EV-001`, `005`, `011` | `A, B, C, D, K, O, Q` | **ĐÃ LẬP ĐẶC TẢ SÂU (`RL-021`)** → `MOD-005_MICROSCOPY_DEEP_SPECIFICATION.md` | `P1` *(DONE Clean-Room Spec)* | `API-021`, Kho ảnh `CC BY 4.0` + Luyện đọc |
| **3. `MOD-006`** | Thư viện xét nghiệm | `PARTIAL` (`3/3` loại SCR, `3/4` FEAT OBS, `1` AR) | `EV-001`, `006` | `A, B, C, D, K, O, Q` | **ĐÃ LẬP ĐẶC TẢ SÂU (`RL-021`)** → `MOD-006_LAB_TEST_LIBRARY_DEEP_SPECIFICATION.md` | `P1` *(DONE Clean-Room Spec)* | `API-020`, Thư viện tự biên soạn + Tìm kiếm |
| **4. `MOD-007`** | Mô phỏng 3D | `PARTIAL` (`2/2` loại SCR, `2/4` FEAT OBS, `2` AR) | `EV-001`, `007`, `011` | `A, B, D, K, Q` | `C (WebGL), E, F, G, H, I, J (động), L (động học), M, N, O, P, R, S, T` | `P3` *(DEFERRED sau MVP)* | Mở rộng Pha 4 (nếu duyệt) |
| **5. `MOD-008`** | Văn bản | `PARTIAL` (`3/3` loại SCR, `3/4` FEAT OBS, `1` AR) | `EV-001`, `008` | `A, B, C, D, I (lọc), K, O, Q` | `E, F, G, H, J, M, N, P, R, S, T` | `P2` *(Pha 6C)* | `API-021`, Cổng VB nguồn Chính phủ/BYT |
| **6. `MOD-009`** | Tin tức & sự kiện | `PARTIAL` (`1/2` SCR Empty, `1/2` FEAT OBS, `1` UNK) | `EV-001`, `009` | `A, D, Q` | Toàn bộ `B, C, E, F, G, H, I, J, K, M, N, O, P, R, S, T` *(do Empty State)* | `P3` *(Pha 6C)* | `API-021`, CMS Tin/Sự kiện gọn |
| **7. `MOD-010`** | Bài viết | `PARTIAL` (`2/2` loại SCR, `3/4` FEAT OBS, `1` AR) | `EV-001`, `010` | `A, B, C, D, O, Q` | `E, F, G, H, I (lọc), J, K, L (bài liên quan), M, N, P, R, S, T` | `P2` *(Pha 6C)* | `API-021`, Cổng bài viết tự biên soạn |

---

## 1. Backlog `MOD-004` — Hệ thống ISO 15189 (`#tailieu`)

- **Nền tảng `AS-IS` đã quan sát (`EV-004`, `EV-011`):** 5 tab phụ (`Tổng quan`, `Tra điều khoản`, `Tài liệu`, `Tham số PL-03`, `Đối chiếu với 2429`), 4 KPI (`190` tài liệu `PB1.0`, `108` tham số `PL-03`, `816` ý điều khoản ISO/SR-04, `169` tiêu chí QĐ 2429 / `268` điểm / `33` bắt buộc), mẫu SOP `QL-401` web-only kèm watermark `Mã người đọc` & giới hạn lượt xem A.12.
- **Vùng `UNKNOWN` / `ACCESS_RESTRICTED` cần ghi rõ không suy diễn:** Bảng `108` tham số `PL-03` (`SCR-014`, `FEAT-038`), hành vi tìm kiếm thực tế (`FEAT-039`), khung nổi `Video` & tính năng gói trả phí `PL-01` tự đánh giá/ghi chú (`FEAT-040`), ngưỡng rate-limit thực tế của Mục A.12.
- **Gói công việc Đặc tả Sâu (`A`–`T`):**
  - **`DOC-BL-004A` (Kiến trúc QMS Độc lập & Ranh giới IP — mục `D, E, K, R`):** Thiết kế mô hình kho tài liệu QMS do từng Lab sở hữu/tự tải lên (`tenant_id`), ánh xạ điều khoản `ISO 15189:2022` / `AOSC SR-04` và ma trận tự đánh giá `169` tiêu chí `QĐ 2429/QĐ-BYT` (268 điểm, đạt một phần = 1/2 điểm, tách 33 tiêu chí bắt buộc `*`/`***`).
  - **`DOC-BL-004B` (Đặc tả Màn hình, Tìm kiếm & Bảng Tham số — mục `A, B, C, F, G, H, I, J`):** Thiết kế luồng tạo/phiên bản hóa tài liệu nội bộ Lab (`Draft → Review → Approved → Superseded`), đặc tả ô tra cứu số điều khoản (hỗ trợ chuẩn hóa chuỗi `7.3.7.2 c`, không dấu), đặc tả bảng tham số kiểm soát tần suất (`TS-xx` nội bộ Lab).
  - **`DOC-BL-004C` (Công thức Tự chấm điểm QĐ 2429, Báo cáo & Cải tiến — mục `L, M, N, O, P, S, T`):** Công thức tính tổng điểm theo 12 chương + kiểm tra điều kiện tiên quyết của 33 tiêu chí bắt buộc, xuất báo cáo GAP Analysis `PDF`/`Excel`, mở rộng `API-022` và bảng DDL `qms_*` cho Pha 6C.

---

## 2. Backlog `MOD-005` — Tiêu bản (`#tieuban`)

- **Nền tảng `AS-IS` đã quan sát (`EV-005`, `EV-011`):** `730` tiêu bản qua 4 chuyên ngành (`Huyết học` 234 đã mở; `Vi khuẩn` 164, `Cặn nước tiểu` 93, `Kí sinh trùng` 239 chưa mở), trang chi tiết `Bạch cầu trung tính` (mô tả hình thái học + `Dễ nhầm với` + `Căn cứ` + thư viện ảnh `CC BY 4.0`/`TCIA` + checkbox `[x] Hiện mũi tên` vàng + Lightbox phóng to), liên kết `Luyện đọc tế bào` (`/tieu-ban/luyen-doc`).
- **Vùng `UNKNOWN` / `ACCESS_RESTRICTED`:** Toàn bộ cấu trúc 3 chuyên ngành còn lại (`SCR-037`–`039`, `FEAT-045`), toàn bộ luồng trắc nghiệm **`WF-010` (`Luyện đọc tế bào`, `SCR-017`, `FEAT-046`)**, định dạng lưu tọa độ mũi tên và cơ chế zoom/pan JS trong Lightbox.
- **Gói công việc Đặc tả Sâu (`A`–`T`):**
  - **`DOC-BL-005A` (Mô hình Kho Tiêu bản Mở `CC BY 4.0` — mục `A, B, C, D, F, G, K, O`):** Chuẩn hóa schema ảnh tiêu bản bắt buộc trường bản quyền (`license_code`, `source_dataset`, `attribution_text`, `pii_verified_clean`), hệ tọa độ chuẩn hóa (`normalized x, y ∈ [0, 1]`) cho lớp chú thích mũi tên/khung khoanh vùng, và bộ lọc/tìm kiếm nâng cao (cải tiến so với `AS-IS` không có tìm kiếm).
  - **`DOC-BL-005B` (Đặc tả Độc lập `WF-010` Chế độ Luyện đọc Tế bào — mục `E, H, I, J, L, M, N`):** Thiết kế hoàn toàn Clean-Room cho chế độ luyện đọc: chọn chuyên ngành/mức khó, ẩn nhãn & ẩn/hiện gợi ý mũi tên, chấm điểm & giải thích chẩn đoán phân biệt (`Dễ nhầm với`), lưu lịch sử tiến độ cá nhân (không lộ dữ liệu sang người khác).
  - **`DOC-BL-005C` (Nâng cấp Trình xem Kính hiển vi & API — mục `P, Q, R, S, T`):** Bổ sung trình xem phóng đại mượt (`zoom/pan`, so sánh 2 tế bào dễ nhầm song song), đặc tả endpoint trong `API-021` và quy trình kiểm duyệt đóng góp tiêu bản không PII (`BR-013`).

---

## 3. Backlog `MOD-006` — Thư viện Xét nghiệm (`#xetnghiem`)

- **Nền tảng `AS-IS` đã quan sát (`EV-006`):** `778` xét nghiệm chia `6` chuyên ngành (`Hóa sinh` 345, `Huyết học` 109, `Miễn dịch` 67, `Vi sinh` 102, `Sinh học phân tử` 88, `Giải phẫu bệnh` 67), `56` nhóm bệnh học; chi tiết `Glucose` gồm 7 khối chuẩn hóa (`Tổng quan`, `Nguyên lý`, `Khoảng tham chiếu`, `Giới hạn quyết định lâm sàng`, `Giá trị cảnh báo`, `Yếu tố ảnh hưởng`, `Ý nghĩa`) kèm miễn trừ xác nhận `CLSI EP28` (`BR-014`).
- **Vùng `UNKNOWN` / `ACCESS_RESTRICTED`:** Trạng thái & thuật toán ô tìm kiếm `Tìm xét nghiệm` (`FEAT-050` — không dấu/viết tắt/từ đồng nghĩa), biến thể cấu trúc 7 khối ở 5 chuyên ngành ngoài `Hóa sinh` (đặc biệt Vi sinh định danh/kháng sinh đồ, Sinh học phân tử, Giải phẫu bệnh).
- **Gói công việc Đặc tả Sâu (`A`–`T`):**
  - **`DOC-BL-006A` (Chuẩn hóa Schema Đa Chuyên ngành — mục `A, B, C, D, F, G, K, O`):** Thiết kế lược đồ linh hoạt cho cả xét nghiệm định lượng (`Hóa sinh`/`Miễn dịch`/`Huyết học`) và định tính/mô tả (`Vi sinh`/`SHPT`/`GPB`), bắt buộc trường nguồn tham khảo khoa học và ngày rà soát chuyên môn.
  - **`DOC-BL-006B` (Đặc tả Tìm kiếm Toàn văn & Tiện ích Quy đổi Đơn vị — mục `H, I, J, L, M, N`):** Tìm kiếm full-text tiếng Việt không dấu + đồng nghĩa/viết tắt (`GLU`/`FPG`/`HbA1c`...), phân trang/lọc nhóm, và **tiện ích quy đổi đơn vị tương tác (`SI ↔ Conventional`, ví dụ `mmol/L ↔ mg/dL`)** với hệ số quy đổi kiểm chứng độc lập.
  - **`DOC-BL-006C` (Liên kết Chéo & Tái xây dựng — mục `P, Q, R, S, T`):** Liên kết trực tiếp từ `Khoảng tham chiếu` sang công cụ xác nhận `CLSI EP28` (`MOD-002`) và từ xét nghiệm sang cấu hình `IQC` (`MOD-003`), chi tiết hóa `API-020`.

---

## 4. Backlog `MOD-007` — Mô phỏng 3D (`#mophong`) *(Xếp loại `DEFERRED` sau MVP 1–2 & Pha 6C)*

- **Nền tảng `AS-IS` đã quan sát (`EV-007`, `EV-011`):** `4` bài mô phỏng (`Anti-HCV`, `Calci`, `FT4`, `TSH`), trình chạy chia đôi màn hình `TSH` (4 kịch bản mẫu + 2 thí nghiệm giả định lỗi + 8 bước stepper + 6 nút dock thuốc thử + cột `Ánh sáng` + 3 thẻ kiến thức phương trình/thông số/nguồn; khung 3D hiển thị mã `#[REDACTED]`).
- **Vùng `UNKNOWN` / `ACCESS_RESTRICTED`:** Toàn bộ cơ chế render WebGL/Three.js, điều khiển camera/orbit (chặn bởi chính sách cấm JS), hoạt ảnh động học khi chạy `▶ Tự chạy`/kéo-thả (`FEAT-053`), và nội dung `3` bài còn lại (`Anti-HCV`, `Calci`, `FT4`, `FEAT-054`).
- **Gói công việc Đặc tả Sâu (`A`–`T` — Chỉ triển khai nếu chủ dự án duyệt mở rộng Pha 4):**
  - **`DOC-BL-007A` (Kiến trúc Trình chạy Mô phỏng Khai báo — mục `A, B, C, D, F, J`):** Thiết kế mô hình máy trạng thái hữu hạn (FSM 8 bước) tách rời khỏi engine đồ họa 3D, cho phép định nghĩa kịch bản phản ứng và thí nghiệm lỗi qua cấu hình JSON thuần túy (hỗ trợ cả chế độ 2D minh họa nhẹ cho thiết bị yếu lẫn 3D WebGL).
  - **`DOC-BL-007B` (Mô hình Phản ứng & Quy tắc Sai sót — mục `G, H, I, K, L, M, N`):** Quy tắc kiểm tra đúng thứ tự thêm mẫu/thuốc thử/ủ/rửa và hiệu ứng định tính lên tín hiệu đo (ví dụ hiệu ứng biotin liều cao `BR-015`, hiệu ứng hook, bỏ bước rửa).
  - **`DOC-BL-007C` (Tài nguyên Đồ họa Độc lập & Ràng buộc — mục `O, P, Q, R, S, T`):** Danh mục asset 3D (`glTF`) tự thiết kế mới hoàn toàn (0 tái sử dụng asset XN360), tiêu chí hiệu năng FPS và chuẩn trợ năng fallback cho người dùng không dùng WebGL.

---

## 5. Backlog `MOD-008` — Văn bản (`#vanban` & `/van-ban`)

- **Nền tảng `AS-IS` đã quan sát (`EV-008`):** Đối chiếu SPA `#vanban` và SSR công khai `/van-ban` (`29` văn bản sắp xếp mới nhất trước, không phân trang), lọc hiệu lực 5 tùy chọn đã kiểm thử `Hết hiệu lực` (`4/29`), trang chi tiết `33/2026/TT-BYT` (9 trường metadata + lược trích theo chương + lưu ý PXN + liên kết nguồn chính phủ + ngày kiểm tra hiệu lực).
- **Vùng `UNKNOWN` / `ACCESS_RESTRICTED`:** Trạng thái tìm kiếm từ khóa `Tìm văn bản` (`FEAT-058` — 0 kết quả / khớp số hiệu vs nội dung) và cơ chế quản trị cập nhật tình trạng hiệu lực.
- **Gói công việc Đặc tả Sâu (`A`–`T`):**
  - **`DOC-BL-008A` (Đặc tả Kho Văn bản Pháp quy Công khai — mục `A, B, C, D, F, G, K, O`):** Chuẩn hóa 9+ trường metadata bắt buộc, quan hệ **thay thế / sửa đổi / bãi bỏ** dạng đồ thị liên kết giữa các văn bản (cải tiến từ chuỗi văn bản tĩnh `AS-IS`), trường `last_verified_date` và URL nguồn chính thức (`vbpl.vn`, `chinhphu.vn`, `moh.gov.vn`).
  - **`DOC-BL-008B` (Tìm kiếm, Lọc Đa chiều & SEO SSR — mục `E, H, I, J, M, N`):** Lọc kết hợp theo `Tình trạng hiệu lực` + `Loại văn bản` + `Cơ quan ban hành` + `Chủ đề` + tìm kiếm không dấu, phân trang chuẩn và SSR sạch không rò rỉ dữ liệu người dùng.
  - **`DOC-BL-008C` (Liên kết Chéo & Quy trình Biên tập — mục `P, Q, R, S, T`):** Liên kết văn bản pháp quy sang `MOD-004` (QĐ 2429/ISO) và `MOD-010` (Bài viết); quy trình biên tập & nhắc lịch rà soát hiệu lực định kỳ (`API-021`).

---

## 6. Backlog `MOD-009` — Tin tức & Sự kiện (`#tin` & `/tin`)

- **Nền tảng `AS-IS` đã quan sát (`EV-001`, `EV-009`):** Chỉ quan sát được **Trạng thái rỗng (`Empty State`)**: `0` sự kiện sắp tới (`"Chưa có sự kiện sắp tới."`) và `0` tin mới (`"Chưa có tin nào."`).
- **Vùng `UNKNOWN`:** Toàn bộ bố cục thẻ có dữ liệu, bộ lọc/phân trang khi có tin, và cấu trúc trang chi tiết `SCR-040` (`FEAT-060` giữ **`UNKNOWN`** — không tạo dữ liệu giả trên Production).
- **Gói công việc Đặc tả Sâu (`A`–`T` — Thiết kế Clean-Room mới cho trạng thái có dữ liệu):**
  - **`DOC-BL-009A` (Mô hình Thực thể `NewsItem` & `EventItem` — mục `B, C, D, F, G, O`):** Tách rõ loại bài `Tin tức` (tiêu đề, slug, tóm tắt, nội dung, ngày xuất bản, nguồn) với `Sự kiện` (ngày/giờ bắt đầu–kết thúc, múi giờ, hình thức trực tuyến/trực tiếp, đơn vị tổ chức, liên kết đăng ký ngoài).
  - **`DOC-BL-009B` (Vòng đời Xuất bản & Trạng thái Tự động — mục `E, H, I, J, K, M, N`):** Vòng đời `Draft → Published → Archived`, tự động chuyển sự kiện quá hạn sang mục `Sự kiện đã diễn ra`, giữ rõ thông báo Empty State khi không có mục nào.
  - **`DOC-BL-009C` (Tích hợp Trang chủ & API — mục `A, P, Q, R, S, T`):** Đồng bộ feed Trang chủ (`MOD-001`), SSR công khai (`/tin`, `/tin/<slug>`) và endpoint trong `API-021`.

---

## 7. Backlog `MOD-010` — Bài viết (`#baiviet` & `/bai-viet`)

- **Nền tảng `AS-IS` đã quan sát (`EV-010`):** `16` bài viết qua `4` chuyên mục (`Quản lý chất lượng` 9, `Hóa sinh lâm sàng` 3, `Cơ sở vật chất và an toàn` 2, `Miễn dịch và tự miễn` 2), không phân trang/tìm kiếm ở danh sách; trang chi tiết (`biotin`) có breadcrumb, metadata (ngày, thời lượng đọc, lượt xem), `Mục lục` 12 neo `#h-...` gập/mở, hộp tình huống giả định (không PII), `Tài liệu tham khảo`, 5 tags và 4 `Bài viết liên quan`.
- **Vùng `UNKNOWN` / `ACCESS_RESTRICTED`:** Trạng thái giao diện sau khi lọc từng chuyên mục `/bai-viet/chu-de/<slug>` (`FEAT-064`), quy tắc tính `Bài viết liên quan` và cơ chế chống đếm trùng lượt xem.
- **Gói công việc Đặc tả Sâu (`A`–`T`):**
  - **`DOC-BL-010A` (Mô hình Nội dung & Biên tập Độc lập — mục `A, B, C, D, E, F, G, K, O`):** Schema bài viết Markdown/rich-text có `tài liệu tham khảo` chuẩn trích dẫn khoa học, cờ xác nhận tình huống minh họa là **giả định / 0 PII** (`BR-002`), tự động sinh `Mục lục` từ `h2`/`h3` và ước lượng thời lượng đọc.
  - **`DOC-BL-010B` (Tìm kiếm, Lọc Chuyên mục/Tag & Bài liên quan — mục `H, I, J, L, M, N`):** Bổ sung ô tìm kiếm toàn văn, lọc kết hợp Chuyên mục + Tag, phân trang khi kho bài mở rộng, và thuật toán gợi ý bài liên quan minh bạch theo độ trùng khớp Tag + Chuyên mục.
  - **`DOC-BL-010C` (Liên kết Chéo & Tái xây dựng — mục `P, Q, R, S, T`):** Gắn liên kết bối cảnh từ bài viết sang công cụ thực hành (`MOD-002`, `MOD-003`) và Thư viện xét nghiệm (`MOD-006`), chuẩn hóa SSR SEO và hợp đồng trong `API-021`.
