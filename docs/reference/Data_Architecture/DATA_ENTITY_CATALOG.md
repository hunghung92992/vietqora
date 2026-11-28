# DATA ENTITY CATALOG — Kiến trúc Dữ liệu Phân loại 5 Nhãn (`AS-IS`) & Mô hình Độc lập (`TO-BE`)

Tài liệu này phân tích mô hình dữ liệu theo chiến lược **`CLEAN-ROOM INDEPENDENT RECONSTRUCTION`** (`RL-014` — không có và không phụ thuộc mã nguồn gốc XN360), tuân thủ nghiêm **5 nhãn phân loại bằng chứng dữ liệu** cho mọi thực thể `ENT-001`–`ENT-014` và tách bạch tuyệt đối giữa **`AS-IS`** (quan sát hộp đen từ `EV-001`–`EV-011`) với **`TO-BE`** (thiết kế CSDL độc lập trên `PostgreSQL` đề xuất).

> **5 Nhãn phân loại dữ liệu bắt buộc (`RL-014`):**
> 1. **`Observed Field`** — Trường hiển thị trực tiếp trên UI hoặc công bố rõ ràng trong tài liệu công khai (`EV-001`–`EV-011`).
> 2. **`Inferred Entity`** — Thực thể dữ liệu suy luận hợp lý từ cấu trúc màn hình, danh sách và điều hướng (chưa thấy schema gốc).
> 3. **`Inferred Relationship`** — Quan hệ giữa các thực thể suy luận từ điều hướng, bộ lọc và liên kết chéo trên giao diện.
> 4. **`Verified Business Constraint`** — Ràng buộc nghiệp vụ có chứng cứ kiểm chứng rõ ràng (chỉ gắn khi có bằng chứng ràng buộc trực tiếp trên form/chính sách hoặc đối chiếu độc lập; **không tự gắn cho ràng buộc CSDL chưa kiểm chứng**).
> 5. **`Unknown Data Behavior`** — Hành vi lưu trữ, khóa ngoại, cascade, đồng thời hoặc vòng đời dữ liệu chưa thể quan sát ở chế độ `READ_ONLY`.

---

## 1. Hiện trạng (`AS-IS`) — Bảng Phân loại Dữ liệu 5 Nhãn (`ENT-001`–`ENT-014`)

| Mã (`ENT`) | `Inferred Entity` (`MOD`) | `Observed Field` (Trường quan sát trực tiếp) | `Inferred Relationship` (Quan hệ suy luận) | `Verified Business Constraint` (Ràng buộc có bằng chứng) | `Unknown Data Behavior` (Hành vi dữ liệu chưa rõ) | Bằng chứng |
| --- | --- | --- | --- | --- | --- | --- |
| `ENT-001` | `UserAccount` (`MOD-001`) | Email đăng nhập (`[REDACTED]`), nhãn gói (`Miễn phí` / có gói trả phí A.7), mã watermark ngắn, cookie phiên `qc_sess`, mật khẩu `PBKDF2-SHA256` (B.2/B.7) | `1 UserAccount` → `N VerificationDossier`; `1 UserAccount` → `N IqcLab` | Email thật bắt buộc (chặn tên miền dùng 1 lần + DNS); tài khoản đơn người dùng; cấm nhập PII bệnh nhân/người hiến (`BR-001`, `BR-002` — *công bố B.2/A.4*) | Giới hạn số thiết bị đồng thời chính xác, ngưỡng khóa đăng nhập, cấu trúc phân tách quyền gói trả phí | `EV-001`, `EV-011` |
| `ENT-002` | `VerificationDossier` (`MOD-002`) | Tên hồ sơ (`Hồ sơ 1`), bộ đếm hạn mức (`1/6 hồ sơ`), nút `Đổi tên`/`Chốt hồ sơ`/`Kiểm tra mã`, mốc `Tiếp tục làm việc` (`Hồ sơ 1 · mục 1`) | `N VerificationDossier` → `1 UserAccount`; `1 VerificationDossier` → `1..8 MethodVerificationStudy` | Gói `Miễn phí` hiển thị giới hạn `6` hồ sơ (`1/6 hồ sơ` trên UI `#xacnhan`) | Cơ chế sinh `mã kiểm tra`, trạng thái chỉ đọc sau `Chốt hồ sơ`, hành vi soft-delete vs hard-delete | `EV-001`, `EV-002` |
| `ENT-003` | `MethodVerificationStudy` (`MOD-002`) | Chuẩn CLSI (`EP15-A3`..`EP31`), `Xét nghiệm`, `Đơn vị`, `Thiết bị / hệ thống`, `Lô thuốc thử`, `Số ngày (k)`, `Số lần lặp/ngày (n)`, `Mức ý nghĩa α`, `Số chữ số thập phân`, `Nsample` | `N MethodVerificationStudy` → `1 VerificationDossier`; `1 Study` → `N VerificationLevelMatrix` | Ràng buộc miền nhập liệu trực tiếp trên HTML form Tab 1 (`EV-002`): `k ∈ [2, 20]`, `n ∈ [2, 20]`, `α ∈ {0,05; 0,01; 0,10}`, thập phân `[0, 5]`, `Nsample ∈ [1, 20]` *(trống = số mức có dữ liệu)* | Schema các trường nhập liệu của 7 mục CLSI còn lại (`SCR-030`–`SCR-036`), lịch sử chỉnh sửa (audit trail) | `EV-002` |
| `ENT-004` | `VerificationLevelMatrix` (`MOD-002`) | `Tên mức / mẫu`, ma trận giá trị đo `k×n`, `TB NGÀY`, `Dạng công bố` (`CV%`/`SD`), `Độ lặp lại`, `Tái lặp`, `TV`, `Kịch bản giá trị đích` (6 loại), `Sai lệch cho phép`, `Đơn vị sai lệch`, kết quả ANOVA/Grubbs/UVL/Trueness | `N VerificationLevelMatrix` → `1 MethodVerificationStudy` | Số ô ma trận đồng bộ với `k × n`; kết quả tính thực hiện phía máy chủ (B.2 `EV-011`) | Số mức QC tối đa trên 1 đợt, cách xử lý ô trống/thiếu dữ liệu, cách lưu kết quả tính (cache hay tính lại mỗi lần) | `EV-002`, `EV-011` |
| `ENT-005` | `IqcLab` & `IqcMasterCatalog` (`MOD-003`) | Tên `Lab`, cờ `Lab mẫu (chỉ xem)`; `Xét nghiệm` (6 cột: `TEa %`/`Bias %`/`CV %`), `Thiết bị` (3 cột), `Phương pháp` (1 cột), `Mẫu QC & lô` (7 cột + inline `UI-049` 8 cột × 12 dòng `tv`/`m_mean`/`m_sd`/`m_cv`/`m_lo`/`m_hi`), `Chuỗi` (8 cột), link TEa `/tai/tea?v=2a647d40c0be` | `1 IqcLab` → `N` (`Analyte`, `Instrument`, `Method`, `QcMaterialLot`, `QcChain`); `1 QcChain` liên kết (`Analyte` × `Instrument` × `Method` × `QcMaterial`) | `Lab mẫu` chỉ xem tự tạo lại mỗi ngày; tối đa **`3` Lab riêng/tài khoản** (không tính `Lab mẫu`, `RL-022`); `12` tổ hợp chuỗi × mức trên mỗi lô (`RL-023`) | Quy tắc xóa cascade & kiểm tra hợp lệ `Thấp < Cao` khi lưu trên Lab thật | `EV-003`, `RL-022`–`024` |
| `ENT-006` | `ControlLimit` (`MOD-003`) | `Chuỗi`, `Mức` (`Mức 1`/`Mức 2`), `TV`, `NSX: TB (khoảng)`, `TB`, `SD`, `CV %`, `TB ± 2 SD`, `ÁP DỤNG TỪ`, nhãn `Lần đầu` (`A2401`) / `Lô mới` (`B2402`), tổng số kết quả của lô | `N ControlLimit` → `1 QcChain` × `1 QcLot` × `1 Level` | Khoảng hiển thị `TB ± 2 SD` theo ngày hiệu lực; lô đầu `≥20` ngày, lô mới song song `≥10` ngày, hỗ trợ `Tạm theo nhà sản xuất` (`RL-022`) | Cơ chế phiên bản hóa khoảng kiểm soát cũ khi sửa `TB`/`SD` hồi tố, xử lý chồng lấn ngày hiệu lực | `EV-003`, `RL-022`–`023` |
| `ENT-007` | `IqcMeasurement` & `WestgardViolation` (`MOD-003`) | `Ngày chạy` (`max=today`), `Lần chạy` (`1`, `2`, `3`), `Chuỗi`, `Lô`, `Mức`, `Kết quả`, `SDI`, `12` quy tắc (`1_2s`..`12_x̄`), `Ghi chú khắc phục`, `không dùng thống kê`, bộ lọc B4 (`5` tùy chọn, mặc định `3 tháng gần nhất`), B5 (`25` tùy chọn, mặc định `Tháng 10/2026`, `Tự chọn…` 6 tháng) | `N IqcMeasurement` → `1 QcChain` × `1 QcLot` × `1 ControlLimit`; `1 Measurement` → `0..N WestgardViolation` | `SDI = (KQ − TB)/SD`; `1_2s` là cảnh báo ẩn mặc định (`14→27` dòng khi bật); checkbox `Mức QC hiển thị` **chỉ lọc lớp hiển thị biểu đồ**, không đổi bộ đếm/bảng vi phạm (`RL-024`) | Xử lý chuỗi `4_1s`/`10_x` khi đổi lô hoặc khi đánh dấu `không dùng thống kê`; schema bảng sau bấm `Tính` Bước 5 | `EV-003`, `RL-022`–`024` |
| `ENT-008` | `IsoDocument` & `IsoParameter` (`MOD-004`) | `190` TL (`3 ST · 21 QL · 10 KT · 21 HD · 129 BM · 6 PL`), `PB1.0` (`21/10/2026`), `TÓM TẮT NHANH`, liên kết neo `#tailieu/<CODE>/y<n>`, `PL-03` bảng 5 cột (`MÃ`, `NỘI DUNG`, `GIÁ TRỊ`, `NGUỒN`, `DÙNG TRONG` `1–35` link, `108` dòng `TS-01`..`TS-135`), bộ đếm lượt tham khảo | `M IsoDocument` ↔ `N IsoClause` (`816` ý); `M IsoDocument` ↔ `N IsoParameter` (`108` tham số, `756` viện dẫn); `PL-03` được viện dẫn trong `63` TL (`RL-024`) | Web-only kèm watermark & giới hạn lượt xem A.12; mở `PL-03`/`PL-06` cũng cộng vào bộ đếm lượt tham khảo (`1.252→1.254` `RL-024`); `PL-03` có `TS-83..92` xếp trước `TS-80..82` & 4 dòng bị cắt cụt ở dấu phẩy | Cơ chế lưu ghi chú/tiến độ lộ trình ở gói trả phí (`PL-01`) & ngưỡng rate-limit chính xác A.12 | `EV-004`, `EV-011`, `RL-022`–`024` |
| `ENT-009` | `Criterion2429Mapping` (`MOD-004`) | `Chương` (I–XII, 13 tùy chọn), `STT`, `Tiêu chí rút gọn`, `Điểm`, `Bắt buộc` (`*`/`***`/33), `ISO 15189:2022`, `Tài liệu đáp ứng`, `Biểu mẫu bằng chứng`, `Tình trạng` (`Đáp ứng 143` / `Bằng chứng thực tế 26`), `Ghi chú` (`TS-xx`) | `N Criterion2429Mapping` ↔ `M IsoDocument`; `N Criterion2429Mapping` ↔ `M IsoParameter` | `169` tiêu chí, `268` điểm tối đa, `33` bắt buộc (`15 (*)` + `18 (***)`), lọc kết hợp tức thời & trả `0/169` không có hộp thông báo trống (`RL-023`–`024`) | Định dạng tệp Excel tự chấm `PL-06` (không có nút tải trong vùng đã xem) | `EV-004`, `RL-023`–`024` |
| `ENT-010` | `MicroscopyTarget` & `MicroscopySlide` (`MOD-005`) | `4` ngành (`154` ĐT đích, `730` TB), `Tên khác`, `Đặc điểm nhận dạng`, `Dễ nhầm với`, `Căn cứ`; từng ảnh: `/tb/<hash>-<slug>.jpg`, mũi tên vàng/trắng phụ, nhuộm, đa giấy phép (`CC BY 4.0`, `CDC PHIL`, `CC0`, `CC BY-SA 3.0/4.0`); `Luyện đọc` (2 chế độ, 20 ảnh/phiên, lưu trình duyệt) | `1 Specialty` → `N MicroscopyTarget` → `N MicroscopySlide` *(ảnh đa mục tiêu trong `Cặn nước tiểu` tính lặp theo từng ĐT)* | `730` tiêu bản (`234 + 164 + 93 + 239`); bộ đếm lượt tham khảo tăng live (`173→186`); Lightbox `<details>` không đóng bằng `Escape`; tiêu bản đóng góp cấm PII (A.13) | Định dạng lưu tọa độ mũi tên chú thích & schema `localStorage` của `Luyện đọc` (`WF-010`) | `EV-005`, `EV-011`, `RL-022`–`024` |
| `ENT-011` | `LabTestReference` (`MOD-006`) | `6` ngành, `56` nhóm bệnh học, `778` XN; hỗ trợ 2 mẫu chi tiết: đầy đủ `7` khối (`Glucose`) và mẫu điều kiện `3` khối (`HIV`, `Giải phẫu bệnh`: `Nguyên lý`, `Nhận định kết quả`, `Yếu tố ảnh hưởng`, 0 bảng); ngày cập nhật `31/10/2026` | `1 Specialty` → `N ClinicalGroup` → `N LabTestReference` | `778` xét nghiệm (`345 + 109 + 67 + 102 + 88 + 67`); tìm kiếm khớp chuỗi con + viết tắt (`"glu"` → 23 KQ; `"zzzzzz"` → `"Không tìm thấy."`, giữ nguyên 6 thẻ ngành `RL-022`/`024`) | Thuật toán xếp hạng tìm kiếm & chi tiết `775/778` xét nghiệm còn lại | `EV-006`, `RL-022`–`024` |
| `ENT-012` | `Simulation3DScenario` (`MOD-007`) | `4` bài (`Calci` 5 bước đo quang cột `Độ hấp thụ thay đổi`, `Anti-HCV`/`FT4`/`TSH` 8 bước ECLIA cột `Ánh sáng`), `4–6` kịch bản mẫu, `1–2` thí nghiệm lỗi, `3–6` dock thuốc thử, `4–6` mục chú giải màu, `3` thẻ kiến thức (phương trình, thông số HDSD Roche, nguồn) | `1 Simulation3DScenario` → `N PresetScenario` & `N ReactionStep` | Hiển thị mã tài khoản `#[REDACTED]` trên canvas 3D SPA (SSR `/mo-phong` không watermark); đổi kịch bản tĩnh không đổi mô tả Bước 1 (`RL-023`–`024`) | Định dạng asset 3D (`glTF`/procedural), trạng thái động học WebGL & kết quả sau Bước cuối | `EV-007`, `EV-011`, `RL-022`–`024` |
| `ENT-013` | `LegalDocument` (`MOD-008`) | `Số ký hiệu`, `Loại văn bản`, `Cơ quan ban hành`, `Ngày ban hành`, `Ngày có hiệu lực` (tùy chọn), `Tình trạng` (`5` tùy chọn lọc gồm `Mọi tình trạng` + 4 trạng thái), trường điều kiện `THAY THẾ / SỬA ĐỔI` (trên văn bản hết hiệu lực `109/2016/NĐ-CP`), `Chủ đề`, `Nguồn chính thức`, lược trích theo chương | Độc lập (có thể được viện dẫn chéo từ `IsoDocument` & `Article`) | `29` văn bản sắp xếp mới nhất trước; lọc `Hết hiệu lực` trả `4/29`; tìm `"2429"` `1/29`, `"zzzzzz"` `0/29` `"Không có văn bản phù hợp."`; SPA `#vanban/<slug>` & SSR `/van-ban/<slug>` đồng nhất nội dung (`RL-022`/`024`) | Lịch sử cập nhật tình trạng hiệu lực & chi tiết `27/29` văn bản còn lại | `EV-008`, `RL-022`, `RL-024` |
| `ENT-014` | `Article` & `NewsEvent` (`MOD-009`, `MOD-010`) | Bài viết (`16`): `4` chuyên mục (`9`/`3`/`2`/`2`), slug `/bai-viet/chu-de/<slug>`, ngày đăng, thời lượng đọc, lượt xem tăng live (`2→3`), Mục lục neo (`#h-...` trên SPA vs `/bai-viet/<slug>#h-...` trên SSR), tags, bài liên quan; Tin/Sự kiện: `0` mục trên cả `#tin` & `/tin` | `1 Category` → `N Article`; `M Article` ↔ `N Tag`; `Article` tự liên kết bài liên quan | `9 + 3 + 2 + 2 = 16` bài; cả `#tin` và `/tin` xếp `Sự kiện sắp tới` trước `Tin mới` (ngược `#trangchu` `RL-024`); trang Tin tức rỗng (`0` sự kiện, `0` tin) | Schema thực tế của `NewsEvent` (chưa có dữ liệu) và thuật toán tính `Bài viết liên quan` | `EV-009`, `EV-010`, `RL-022`–`024` |

---

## 2. Công bố Kỹ thuật Lưu trữ & Bảo mật (`AS-IS`) `[OBSERVED | EV-011]`

- **Hạ tầng công bố (Chính sách B.5–B.6):** Máy chủ ứng dụng & CSDL đặt tại **Cloudflare, Inc. (khu vực APAC)**; email giao dịch qua **Resend**; bảo vệ biểu mẫu bằng **Cloudflare Turnstile**; font qua **Google Fonts**; video nhúng trì hoãn qua `youtube-nocookie.com`.
- **Sao lưu & lưu giữ log công bố (Mục A.8, B.2):** Sao lưu tự động hằng đêm (14 ngày) + PITR CSDL 30 ngày; nhật ký bất thường 90 ngày; lỗi JS client 30 ngày; `Góp ý / Hỏi đáp` 1 năm. *(Lưu ý: chưa có kiểm chứng restore drill thực tế — `BACKUP_RESTORE_ASSESSMENT.md` giữ `NOT READY`.)*

---

## 3. Thiết kế Mô hình Dữ liệu Độc lập (`TO-BE / PROPOSED` — `PostgreSQL` + `SQLAlchemy`)

> **Nội dung dưới đây là thiết kế mới (`TO-BE / PROPOSED`), độc lập hoàn toàn với CSDL gốc của XN360 (`Q-013`: Proposed Baseline Accepted for Design; `Q-006`/`Q-008`: còn `OPEN`).**

### 3.1. Phân vùng 3 Miền Dữ liệu (`Multi-Tenant Lab Ready`)
1. **Miền 1 — Identity, Tenant & Audit (`iam_tenants`, `iam_users`, `iam_memberships`, `audit_events`):** Cô lập cứng theo `tenant_id`, hỗ trợ `OAuth2/OIDC + RBAC` (`Q-006` chờ chốt), sổ kiểm toán bất biến `INSERT`-only.
2. **Miền 2 — Operational Lab Tools (MVP 1: `MOD-003` IQC — đặc tả ERD & DDL đầy đủ tại Mục 3.2–3.4; MVP 2: `MOD-002` EP15-A3):** Không tạo cột PII bệnh nhân; phiên bản hóa giới hạn kiểm soát & snapshot bất biến.
3. **Miền 3 — Curated Independent Knowledge (Pha mở rộng sau MVP):** `kb_lab_tests`, `kb_legal_docs`, `kb_articles`, `kb_microscopy_slides` (bắt buộc lưu `license_code` & `attribution_text` cho nguồn `CC BY 4.0`), `qms_templates` & `qms_2429_assessments`.

### 3.2. Sơ đồ ERD cho MVP 1 — `MOD-003` Internal Quality Control (`TO-BE / PROPOSED`)

```mermaid
erDiagram
    iam_tenants ||--o{ iqc_labs : owns
    iam_tenants ||--o{ audit_events : logs
    iqc_labs ||--o{ iqc_analytes : defines
    iqc_labs ||--o{ iqc_instruments : defines
    iqc_labs ||--o{ iqc_methods : defines
    iqc_labs ||--o{ iqc_qc_materials : defines
    iqc_qc_materials ||--o{ iqc_qc_lots : has_lots
    iqc_labs ||--o{ iqc_chains : configures
    iqc_analytes ||--o{ iqc_chains : measured_in
    iqc_instruments ||--o{ iqc_chains : runs_on
    iqc_methods ||--o{ iqc_chains : uses_method
    iqc_qc_materials ||--o{ iqc_chains : uses_material
    iqc_chains ||--o{ iqc_control_limits : has_versioned_limits
    iqc_qc_lots ||--o{ iqc_control_limits : applies_to_lot
    iqc_labs ||--o{ iqc_runs : executes
    iqc_runs ||--o{ iqc_measurements : records
    iqc_chains ||--o{ iqc_measurements : belongs_to
    iqc_qc_lots ||--o{ iqc_measurements : uses_lot
    iqc_control_limits ||--o{ iqc_measurements : evaluated_against
    iqc_measurements ||--o{ iqc_violations : triggers
    iqc_measurements ||--o{ iqc_corrective_actions : documents
    iqc_labs ||--o{ iqc_sigma_snapshots : summarizes
```

### 3.3. Đặc tả Định nghĩa Bảng `PostgreSQL` Đề xuất cho MVP 1 IQC (`TO-BE / PROPOSED` — `14` Bảng)

*(Quy ước chung: mọi bảng nghiệp vụ dùng khóa chính `UUID` (`gen_random_uuid()`), khóa ngoại `ON DELETE RESTRICT` chống xóa dây chuyền ngoài ý muốn, cột `tenant_id UUID NOT NULL` phục vụ cô lập đa tenant + Row-Level Security, và `created_at_utc`/`updated_at_utc` `TIMESTAMPTZ`.)*

| # | Tên bảng (`TO-BE`) | Khóa chính & Khóa ngoại (`PK`/`FK`) | Các cột chính & Kiểu dữ liệu (`PostgreSQL`) | Ràng buộc Duy nhất (`UNIQUE`) & Miền (`CHECK`) |
| ---: | --- | --- | --- | --- |
| 1 | `iam_tenants` | `PK (id)` | `id UUID`, `code VARCHAR(64)`, `name VARCHAR(160)`, `status VARCHAR(20)`, `created_at_utc`, `deleted_at` | `UNIQUE (code)` |
| 2 | `iqc_labs` | `PK (id)`, `FK tenant_id → iam_tenants(id)` | `id`, `tenant_id`, `name VARCHAR(120)`, `is_demo_readonly BOOLEAN DEFAULT FALSE`, `westgard_scope_mode VARCHAR(32)`, `reset_on_lot_change BOOLEAN DEFAULT TRUE`, `deleted_at` | `UNIQUE (tenant_id, name) WHERE deleted_at IS NULL` |
| 3 | `iqc_analytes` | `PK (id)`, `FK (tenant_id, lab_id) → iqc_labs` | `id`, `tenant_id`, `lab_id`, `code VARCHAR(40)`, `name VARCHAR(120)`, `unit VARCHAR(32)`, `tea_pct NUMERIC(8,4)`, `allowable_bias_pct NUMERIC(8,4)`, `allowable_cv_pct NUMERIC(8,4)`, `quality_source VARCHAR(120)`, `notes TEXT`, `is_active BOOLEAN`, `deleted_at` | `UNIQUE (lab_id, code) WHERE deleted_at IS NULL`; `CHECK (tea_pct > 0 AND allowable_cv_pct > 0 AND allowable_bias_pct >= 0)` |
| 4 | `iqc_instruments` | `PK (id)`, `FK (tenant_id, lab_id) → iqc_labs` | `id`, `tenant_id`, `lab_id`, `code VARCHAR(40)`, `name VARCHAR(120)`, `manufacturer VARCHAR(120)`, `is_active BOOLEAN`, `deleted_at` | `UNIQUE (lab_id, code) WHERE deleted_at IS NULL` |
| 5 | `iqc_methods` | `PK (id)`, `FK (tenant_id, lab_id) → iqc_labs` | `id`, `tenant_id`, `lab_id`, `name VARCHAR(120)`, `principle VARCHAR(160)`, `is_active BOOLEAN`, `deleted_at` | `UNIQUE (lab_id, name) WHERE deleted_at IS NULL` |
| 6 | `iqc_qc_materials` | `PK (id)`, `FK (tenant_id, lab_id) → iqc_labs` | `id`, `tenant_id`, `lab_id`, `name VARCHAR(160)`, `manufacturer VARCHAR(120)`, `levels_count SMALLINT`, `deleted_at` | `UNIQUE (lab_id, name) WHERE deleted_at IS NULL`; `CHECK (levels_count BETWEEN 1 AND 3)` |
| 7 | `iqc_qc_lots` | `PK (id)`, `FK qc_material_id → iqc_qc_materials(id)`, `FK tenant_id` | `id`, `tenant_id`, `qc_material_id`, `lot_code VARCHAR(64)`, `opened_date DATE`, `closed_expiry_date DATE NOT NULL`, `open_expiry_date DATE`, `status VARCHAR(20)`, `deleted_at` | `UNIQUE (qc_material_id, lot_code) WHERE deleted_at IS NULL`; `CHECK (opened_date IS NULL OR closed_expiry_date >= opened_date)` *(cập nhật tách Closed/Open Expiry tại `RL-025`)* |
| 8 | `iqc_chains` | `PK (id)`, `FK lab_id, analyte_id, instrument_id, method_id, qc_material_id` | `id`, `tenant_id`, `lab_id`, `analyte_id`, `instrument_id`, `method_id`, `qc_material_id`, `display_color VARCHAR(16)`, `is_active BOOLEAN`, `deleted_at` | `UNIQUE (lab_id, analyte_id, instrument_id, method_id, qc_material_id) WHERE deleted_at IS NULL` |
| 9 | `iqc_control_limits` | `PK (id)`, `FK chain_id → iqc_chains(id)`, `FK lot_id → iqc_qc_lots(id)`, `FK superseded_by_id → iqc_control_limits(id)` | `id`, `tenant_id`, `chain_id`, `lot_id`, `level_no SMALLINT`, `target_value DOUBLE PRECISION`, `mfg_mean DOUBLE PRECISION`, `mfg_range_text VARCHAR(80)`, `mean DOUBLE PRECISION NOT NULL`, `sd DOUBLE PRECISION NOT NULL`, `effective_from DATE NOT NULL`, `effective_to DATE`, `is_new_lot BOOLEAN`, `status VARCHAR(20)`, `reason TEXT`, `created_by UUID` | `UNIQUE (chain_id, lot_id, level_no, effective_from) WHERE status = 'EFFECTIVE'`; `CHECK (sd > 0 AND level_no BETWEEN 1 AND 3 AND (effective_to IS NULL OR effective_to >= effective_from))` |
| 10 | `iqc_runs` | `PK (id)`, `FK (tenant_id, lab_id) → iqc_labs` | `id`, `tenant_id`, `lab_id`, `run_date DATE NOT NULL`, `run_index SMALLINT NOT NULL`, `entered_by UUID`, `created_at_utc` | `UNIQUE (lab_id, run_date, run_index)`; `CHECK (run_index >= 1)` |
| 11 | `iqc_measurements` | `PK (id)`, `FK run_id`, `FK chain_id`, `FK lot_id`, `FK control_limit_id` | `id`, `tenant_id`, `run_id`, `chain_id`, `lot_id`, `control_limit_id`, `level_no SMALLINT`, `measured_value DOUBLE PRECISION NOT NULL`, `sdi DOUBLE PRECISION NOT NULL`, `is_excluded_from_stats BOOLEAN DEFAULT FALSE`, `exclusion_reason TEXT`, `eval_status VARCHAR(24)`, `engine_version VARCHAR(32)`, `created_by UUID`, `deleted_at` | `UNIQUE (run_id, chain_id, level_no) WHERE deleted_at IS NULL`; `CHECK (level_no BETWEEN 1 AND 3 AND (is_excluded_from_stats = FALSE OR exclusion_reason IS NOT NULL))` |
| 12 | `iqc_violations` | `PK (id)`, `FK measurement_id → iqc_measurements(id)` | `id`, `tenant_id`, `measurement_id`, `rule_code VARCHAR(16)` (`1_2s`, `1_3s`, `2_2s`, `R_4s`, `4_1s`, `10_x`), `severity VARCHAR(16)` (`WARNING` \| `REJECTION`), `detected_at_utc` | `UNIQUE (measurement_id, rule_code)` |
| 13 | `iqc_corrective_actions` | `PK (id)`, `FK measurement_id → iqc_measurements(id)` | `id`, `tenant_id`, `measurement_id`, `root_cause TEXT`, `action_taken TEXT NOT NULL`, `reviewed_by UUID`, `reviewed_at_utc`, `created_by UUID`, `created_at_utc` | `CHECK (char_length(action_taken) >= 5)` |
| 14 | `iqc_sigma_snapshots` & `audit_events` | `PK (id)`, `FK tenant_id` | `iqc_sigma_snapshots`: `lab_id`, `period_from`, `period_to`, `z_factor`, `engine_version`, `payload_json JSONB`, `created_by`; `audit_events` *(INSERT-only)*: `tenant_id`, `actor_id`, `entity_type`, `entity_id`, `action`, `before_json JSONB`, `after_json JSONB`, `reason`, `trace_id`, `created_at_utc` | Role DB ứng dụng chỉ được cấp `SELECT, INSERT` trên `audit_events` (thu hồi `UPDATE`, `DELETE`) |

### 3.4. Chiến lược Chỉ mục (Index), Cô lập Tenant, Lưu vết & Lưu giữ Dữ liệu (`TO-BE / PROPOSED`)
- **Index Strategy (tối ưu truy vấn chuỗi thời gian & `NFR-004`):**
  - `idx_iqc_meas_chain_date`: `(tenant_id, chain_id, level_no, run_id)` + chỉ mục phủ theo `(tenant_id, chain_id, is_excluded_from_stats)` để dựng `API-010` (`2.000` điểm `< 500 ms`).
  - `idx_iqc_limits_lookup`: `(tenant_id, chain_id, lot_id, level_no, effective_from DESC)` để tra nhanh khoảng kiểm soát hiệu lực tại `run_date`.
  - `idx_iqc_viol_severity`: `(tenant_id, severity, detected_at_utc DESC)` cho bảng Bước 4 (`API-011`).
  - `idx_audit_tenant_time`: `(tenant_id, entity_type, created_at_utc DESC)` cho tra cứu kiểm toán (`API-003`).
- **Tenant Isolation:** Kích hoạt **PostgreSQL Row-Level Security (RLS)** với policy `tenant_id = current_setting('app.current_tenant_id')::uuid` làm lớp bảo vệ thứ hai song song với lọc ORM `SQLAlchemy`.
- **Data Retention & Backup/Restore (5 chiều):**
  - Dữ liệu nội kiểm (`iqc_measurements`, `iqc_control_limits`, `iqc_corrective_actions`, `audit_events`): khuyến nghị lưu tối thiểu **5 năm** theo thực hành quản lý hồ sơ phòng xét nghiệm `ISO 15189:2022` (có chính sách lưu trữ lạnh sau 2 năm, chốt chi tiết ở `Q-009`).
  - Soft-delete (`deleted_at`) cho danh mục và hồ sơ, `ON DELETE RESTRICT` bảo toàn toàn vẹn tham chiếu, WAL `PITR` bảo toàn dữ liệu delta sau mốc backup (`NFR-006`).

### 3.5. Sơ đồ ERD & `5` Bảng DDL Đề xuất cho MVP 2 — `MOD-002` `CLSI EP15-A3` (`TO-BE / PROPOSED` — Bổ sung `RL-016`)

```mermaid
erDiagram
    iam_tenants ||--o{ mv_dossiers : owns
    iqc_labs ||--o{ mv_dossiers : scopes
    mv_dossiers ||--o{ mv_studies : contains
    mv_studies ||--o{ mv_levels : defines
    mv_levels ||--o{ mv_measurements : records
    mv_studies ||--o{ mv_calculation_runs : snapshots
```

| # | Tên bảng (`TO-BE`) | Khóa chính & Khóa ngoại (`PK`/`FK`) | Các cột chính (`PostgreSQL`) | Ràng buộc Duy nhất (`UNIQUE`) & Miền (`CHECK`) |
| ---: | --- | --- | --- | --- |
| 15 | `mv_dossiers` | `PK (id)`, `FK tenant_id`, `FK lab_id` | `id`, `tenant_id`, `lab_id`, `title VARCHAR(160)`, `status VARCHAR(20)` (`DRAFT`\|`LOCKED`), `verification_code VARCHAR(32)`, `locked_at_utc`, `locked_by UUID`, `deleted_at` | `UNIQUE (lab_id, title) WHERE deleted_at IS NULL`; `UNIQUE (verification_code) WHERE verification_code IS NOT NULL` |
| 16 | `mv_studies` | `PK (id)`, `FK dossier_id → mv_dossiers(id)`, `FK tenant_id` | `id`, `tenant_id`, `dossier_id`, `standard_code VARCHAR(24)` (`EP15_A3`..), `analyte VARCHAR(120)`, `unit VARCHAR(32)`, `instrument VARCHAR(120)`, `reagent_lot VARCHAR(64)`, `days_k SMALLINT`, `reps_n SMALLINT`, `alpha NUMERIC(4,2)`, `decimals SMALLINT`, `n_sample SMALLINT` | `UNIQUE (dossier_id, standard_code)`; `CHECK (days_k BETWEEN 2 AND 20 AND reps_n BETWEEN 2 AND 20 AND alpha IN (0.05, 0.01, 0.10) AND decimals BETWEEN 0 AND 5 AND (n_sample IS NULL OR n_sample BETWEEN 1 AND 20))` |
| 17 | `mv_levels` | `PK (id)`, `FK study_id → mv_studies(id)`, `FK tenant_id` | `id`, `tenant_id`, `study_id`, `level_order SMALLINT`, `level_name VARCHAR(80)`, `claim_type VARCHAR(12)` (`CV_PCT`\|`SD`), `claim_repeatability DOUBLE PRECISION`, `claim_within_lab DOUBLE PRECISION`, `target_value DOUBLE PRECISION`, `tv_scenario VARCHAR(8)` (`A1`..`DE`), `tv_params_json JSONB`, `allowable_bias DOUBLE PRECISION`, `allowable_bias_unit VARCHAR(16)` | `UNIQUE (study_id, level_order)`; `CHECK (claim_repeatability > 0 AND claim_within_lab > 0)` |
| 18 | `mv_measurements` | `PK (id)`, `FK level_id → mv_levels(id)`, `FK tenant_id` | `id`, `tenant_id`, `level_id`, `day_index SMALLINT`, `rep_index SMALLINT`, `measured_value DOUBLE PRECISION NOT NULL` | `UNIQUE (level_id, day_index, rep_index)`; `CHECK (day_index BETWEEN 1 AND 20 AND rep_index BETWEEN 1 AND 20)` |
| 19 | `mv_calculation_runs` | `PK (id)`, `FK study_id → mv_studies(id)`, `FK tenant_id` | `id`, `tenant_id`, `study_id`, `engine_version VARCHAR(32)`, `input_hash CHAR(64)`, `result_json JSONB NOT NULL`, `is_locked_snapshot BOOLEAN DEFAULT FALSE`, `created_by UUID`, `created_at_utc` | `CHECK (char_length(input_hash) = 64)`; snapshot đã chốt chỉ đọc (`INSERT`-only qua trigger/policy) |

### 3.6. Sơ đồ ERD & `12` Bảng DDL Mở rộng Hợp nhất `QC Lab Manager Pro` (`TO-BE / PROPOSED` — Bổ sung `RL-025`, Tổng `31` Bảng `PostgreSQL`)

```mermaid
erDiagram
    iam_tenants ||--o{ iam_users : has_members
    iam_users ||--o{ iam_user_menu_settings : customizes_menu
    iqc_chains ||--o{ iqc_schedules : schedules
    iam_tenants ||--o{ eqa_programs : enrolls
    eqa_programs ||--o{ eqa_rounds : runs_round
    eqa_rounds ||--o{ eqa_results : evaluates
    iam_tenants ||--o{ capa_incidents : tracks
    capa_incidents ||--o{ capa_actions : executes
    iqc_instruments ||--o{ lis_device_messages : ingests_raw
    iqc_instruments ||--o{ lis_device_test_maps : maps_codes
    iam_tenants ||--o{ system_alerts : monitors
    iam_tenants ||--o{ edge_sync_states : syncs_nodes
```

*(Mọi bảng dưới đây hỗ trợ đồng bộ tùy chọn `ADR-011` qua các cột chuẩn `version INTEGER DEFAULT 1`, `is_deleted BOOLEAN DEFAULT FALSE`, `updated_at_utc TIMESTAMPTZ` và áp dụng PostgreSQL RLS theo `tenant_id`.)*

| # | Tên bảng (`TO-BE`) | Khóa chính & Khóa ngoại (`PK`/`FK`) | Các cột chính (`PostgreSQL`) | Ràng buộc Duy nhất (`UNIQUE`) & Miền (`CHECK`) |
| ---: | --- | --- | --- | --- |
| 20 | `iam_users` | `PK (id)`, `FK tenant_id → iam_tenants(id)` | `id`, `tenant_id`, `email VARCHAR(160)`, `role_code VARCHAR(24)` (`SUPERADMIN`\|`ADMIN`\|`QA`\|`TRUONG_KHOA`\|`VIEWER`), `oidc_subject VARCHAR(160)`, `is_active BOOLEAN`, `version`, `is_deleted`, `updated_at_utc` | `UNIQUE (tenant_id, email) WHERE is_deleted = FALSE`; `CHECK (role_code IN ('SUPERADMIN','ADMIN','QA','TRUONG_KHOA','VIEWER'))` |
| 21 | `iam_user_menu_settings` | `PK (id)`, `FK user_id → iam_users(id)`, `FK tenant_id` | `id`, `tenant_id`, `user_id`, `menu_key VARCHAR(64)`, `is_visible BOOLEAN DEFAULT TRUE`, `updated_at_utc` | `UNIQUE (user_id, menu_key)` |
| 22 | `iqc_schedules` | `PK (id)`, `FK chain_id → iqc_chains(id)`, `FK tenant_id` | `id`, `tenant_id`, `chain_id`, `frequency VARCHAR(16)` (`SHIFT`\|`DAILY`\|`WEEKLY`\|`MONTHLY`), `shift_code VARCHAR(32)`, `hard_lock_enabled BOOLEAN DEFAULT FALSE`, `next_due_utc TIMESTAMPTZ`, `is_active BOOLEAN` | `UNIQUE (chain_id, frequency, shift_code)` |
| 23 | `eqa_programs` | `PK (id)`, `FK tenant_id`, `FK lab_id → iqc_labs(id)` | `id`, `tenant_id`, `lab_id`, `provider_name VARCHAR(120)`, `program_code VARCHAR(64)`, `program_name VARCHAR(160)`, `cycle_year SMALLINT`, `is_deleted` | `UNIQUE (lab_id, provider_name, program_code, cycle_year) WHERE is_deleted = FALSE` |
| 24 | `eqa_rounds` | `PK (id)`, `FK program_id → eqa_programs(id)`, `FK tenant_id` | `id`, `tenant_id`, `program_id`, `round_code VARCHAR(64)`, `received_date DATE`, `due_date DATE NOT NULL`, `report_date DATE`, `status VARCHAR(24)` (`OPEN`\|`SUBMITTED`\|`EVALUATED`) | `UNIQUE (program_id, round_code)` |
| 25 | `eqa_results` | `PK (id)`, `FK round_id → eqa_rounds(id)`, `FK tenant_id` | `id`, `tenant_id`, `round_id`, `analyte_code VARCHAR(40)`, `unit VARCHAR(32)`, `lab_value DOUBLE PRECISION`, `target_mean DOUBLE PRECISION`, `target_sd DOUBLE PRECISION`, `u_lab DOUBLE PRECISION`, `u_ref DOUBLE PRECISION`, `z_score DOUBLE PRECISION`, `bias_pct DOUBLE PRECISION`, `en_score DOUBLE PRECISION`, `verdict VARCHAR(16)` (`PASS`\|`WARNING`\|`FAIL`) | `CHECK (target_sd > 0 AND (u_lab IS NULL OR u_lab >= 0) AND (u_ref IS NULL OR u_ref >= 0))` |
| 26 | `capa_incidents` | `PK (id)`, `FK tenant_id`, `FK lab_id → iqc_labs(id)` | `id`, `tenant_id`, `lab_id`, `incident_code VARCHAR(32)`, `source_type VARCHAR(24)` (`IQC`\|`EQA`\|`AUDIT_2429`\|`MANUAL`), `source_ref_id UUID`, `risk_level VARCHAR(16)` (`LOW`\|`MEDIUM`\|`HIGH`\|`CRITICAL`), `summary TEXT NOT NULL`, `rca_5m_json JSONB`, `effectiveness_note TEXT`, `status VARCHAR(24)` (`OPEN`\|`IN_PROGRESS`\|`PENDING_VERIFICATION`\|`LOCKED`), `approved_by UUID`, `locked_at_utc TIMESTAMPTZ`, `locked_hash CHAR(64)` | `UNIQUE (tenant_id, incident_code)`; trigger DB chặn `UPDATE`/`DELETE` khi `status = 'LOCKED'` (`NFR-013`) |
| 27 | `capa_actions` | `PK (id)`, `FK incident_id → capa_incidents(id)`, `FK tenant_id` | `id`, `tenant_id`, `incident_id`, `action_type VARCHAR(24)` (`CORRECTION`\|`CORRECTIVE_ACTION`), `description TEXT NOT NULL`, `owner_user_id UUID`, `due_date DATE`, `completed_at_utc TIMESTAMPTZ`, `attachment_keys_json JSONB`, `status VARCHAR(24)` | Chặn chỉnh sửa khi `capa_incidents.status = 'LOCKED'` |
| 28 | `lis_device_messages` | `PK (id)`, `FK instrument_id → iqc_instruments(id)`, `FK tenant_id` | `id`, `tenant_id`, `instrument_id`, `edge_node_id VARCHAR(64)`, `protocol VARCHAR(16)` (`ASTM`\|`HL7`), `raw_payload TEXT NOT NULL`, `payload_checksum CHAR(64)`, `parse_status VARCHAR(24)` (`PENDING`\|`PROCESSED`\|`UNMAPPED`\|`REJECTED_PII`\|`ERROR`), `error_detail TEXT`, `received_at_utc TIMESTAMPTZ` | `UNIQUE (instrument_id, payload_checksum, received_at_utc)` chống nạp trùng; tuyệt đối không lưu phân đoạn `P` bệnh nhân (`NFR-015`) |
| 29 | `lis_device_test_maps` | `PK (id)`, `FK instrument_id`, `FK chain_id → iqc_chains(id)`, `FK tenant_id` | `id`, `tenant_id`, `instrument_id`, `device_test_code VARCHAR(64)`, `qc_sample_code VARCHAR(64)`, `chain_id`, `level_no SMALLINT`, `unit_factor DOUBLE PRECISION DEFAULT 1.0`, `is_active BOOLEAN` | `UNIQUE (instrument_id, device_test_code, qc_sample_code)`; `CHECK (level_no BETWEEN 1 AND 3 AND unit_factor > 0)` |
| 30 | `system_alerts` | `PK (id)`, `FK tenant_id`, `FK lab_id` | `id`, `tenant_id`, `lab_id`, `source_type VARCHAR(24)` (`WESTGARD`\|`LOT_EXPIRY`\|`MAINTENANCE_SCHEDULE`\|`EQA_DUE`), `source_ref_id UUID`, `severity VARCHAR(16)` (`INFO`\|`WARNING`\|`CRITICAL`), `message TEXT NOT NULL`, `status VARCHAR(16)` (`OPEN`\|`ACK`\|`RESOLVED`), `acked_by UUID`, `created_at_utc`, `resolved_at_utc` | `INDEX (tenant_id, status, severity, created_at_utc DESC)` |
| 31 | `edge_sync_states` | `PK (id)`, `FK tenant_id` | `id`, `tenant_id`, `client_node_id VARCHAR(64)`, `table_name VARCHAR(64)`, `last_pull_utc TIMESTAMPTZ NOT NULL`, `last_push_utc TIMESTAMPTZ`, `device_token_hash CHAR(64)`, `status VARCHAR(16)` | `UNIQUE (tenant_id, client_node_id, table_name)` |

---

### 3.7. Mở rộng Kiến trúc Dữ liệu `Unified v2.0` (`RL-026` — Hợp nhất `WEB SPECIFICATION v1.1`: Multi-Tenant SaaS, Thiết bị/Vật tư Hóa chất, Lịch, 2429-BYT, Báo cáo BI & Nhật ký Hệ thống — `+12` bảng, tổng `43` bảng `PostgreSQL`)

> **Tách bạch `AS-IS` / `TO-BE`:** Toàn bộ 12 bảng `#32`–`#43` dưới đây thuộc **`[TO-BE EXTENSION — WEB-SPEC]`** (`02_Requirements/UNIFIED_MASTER_SPECIFICATION_V2.md`). Mọi bảng nghiệp vụ đều bắt buộc có cột `tenant_id` và áp dụng chính sách **PostgreSQL Row-Level Security (RLS)** nhằm bảo đảm cách ly dữ liệu tuyệt đối giữa các Lab (`WS-BR-010`, `NFR-016`).

```mermaid
erDiagram
    SAAS_TENANTS ||--o{ IAM_USERS : owns
    IAM_USERS ||--o{ IAM_MEMBER_PERMISSIONS : granted
    IAM_USERS ||--o{ IAM_SUPER_LAB_SESSIONS : switches_to
    SAAS_TENANTS ||--o{ INV_EQUIPMENT_REGISTRY : manages
    INV_EQUIPMENT_REGISTRY ||--o{ INV_EQUIPMENT_MAINTENANCE_LOGS : tracks
    SAAS_TENANTS ||--o{ INV_REAGENTS_CONSUMABLES : catalogs
    INV_REAGENTS_CONSUMABLES ||--o{ INV_STOCK_LOTS : stocked_as
    INV_STOCK_LOTS ||--o{ INV_STOCK_TRANSACTIONS : moves
    SAAS_TENANTS ||--o{ CAL_EVENTS : schedules
    SAAS_TENANTS ||--o{ QMS_2429_ASSESSMENTS : evaluates
    SAAS_TENANTS ||--o{ RPT_SAVED_REPORTS : exports
    SAAS_TENANTS ||--o{ SYS_AUTH_SESSIONS_LOG : audits
```

| # | Tên bảng (`PostgreSQL`) | Khóa chính & Khóa ngoại | Các cột cốt lõi (`TO-BE` — `Unified v2.0`) | Chỉ mục & Ràng buộc |
| --- | --- | --- | --- | --- |
| 32 | `saas_tenants` | `PK (id)`, `FK owner_user_id`, `FK approved_by` | `id UUID`, `lab_code VARCHAR(32) UNIQUE`, `lab_name VARCHAR(200) NOT NULL`, `owner_user_id UUID UNIQUE`, `status VARCHAR(16)` (`LAB-01`..`LAB-05`), `rejection_reason TEXT`, `subscription_plan VARCHAR(32)`, `quota_json JSONB`, `config_json JSONB`, `approved_by UUID`, `approved_at TIMESTAMPTZ`, `created_at TIMESTAMPTZ` | `UNIQUE (owner_user_id)` đảm bảo `WS-BR-003` (1 tài khoản Lab chỉ quản trị 1 Lab); `INDEX (status)` |
| 33 | `iam_member_permissions` | `PK (id)`, `FK tenant_id`, `FK user_id` | `id UUID`, `tenant_id UUID NOT NULL`, `user_id UUID NOT NULL`, `module_code VARCHAR(16) NOT NULL` (`MOD-001`..`018`), `can_view BOOLEAN`, `can_create BOOLEAN`, `can_update BOOLEAN`, `can_delete BOOLEAN`, `can_approve BOOLEAN`, `can_export BOOLEAN`, `updated_by UUID`, `updated_at TIMESTAMPTZ` | `UNIQUE (tenant_id, user_id, module_code)`; RLS theo `tenant_id` |
| 34 | `iam_super_lab_sessions` | `PK (id)`, `FK super_user_id`, `FK target_tenant_id` | `id UUID`, `super_user_id UUID NOT NULL`, `target_tenant_id UUID NOT NULL`, `reason TEXT`, `started_at TIMESTAMPTZ NOT NULL`, `ended_at TIMESTAMPTZ`, `source_ip INET` | `INSERT`-only trừ cập nhật `ended_at`; `INDEX (super_user_id, target_tenant_id, started_at DESC)` |
| 35 | `inv_equipment_registry` | `PK (id)`, `FK tenant_id` | `id UUID`, `tenant_id UUID NOT NULL`, `equipment_code VARCHAR(64)`, `equipment_name VARCHAR(200) NOT NULL`, `manufacturer VARCHAR(120)`, `model VARCHAR(120)`, `serial_no VARCHAR(120)`, `department VARCHAR(100)`, `status VARCHAR(24)` (`ACTIVE`/`MAINTENANCE`/`BROKEN`/`RETIRED`), `calibration_cycle_days INT`, `next_calibration_date DATE`, `next_maintenance_date DATE`, `deleted_at TIMESTAMPTZ` | `UNIQUE (tenant_id, equipment_code)`; RLS theo `tenant_id`; liên kết khóa tham chiếu sang `iqc_instruments` |
| 36 | `inv_equipment_maintenance_logs` | `PK (id)`, `FK tenant_id`, `FK equipment_id` | `id UUID`, `tenant_id UUID NOT NULL`, `equipment_id UUID NOT NULL`, `log_type VARCHAR(24)` (`CALIBRATION`/`PREVENTIVE`/`REPAIR`), `performed_date DATE NOT NULL`, `performed_by VARCHAR(120)`, `result_status VARCHAR(24)`, `next_due_date DATE`, `certificate_obj_key TEXT`, `notes TEXT`, `created_at TIMESTAMPTZ` | `INDEX (tenant_id, equipment_id, performed_date DESC)`; RLS theo `tenant_id` |
| 37 | `inv_reagents_consumables` | `PK (id)`, `FK tenant_id` | `id UUID`, `tenant_id UUID NOT NULL`, `item_code VARCHAR(64)`, `item_name VARCHAR(200) NOT NULL`, `category VARCHAR(24)` (`REAGENT`/`CONSUMABLE`/`CALIBRATOR`), `unit VARCHAR(32) NOT NULL`, `storage_condition VARCHAR(100)`, `min_stock_qty NUMERIC(12,2) NOT NULL DEFAULT 0`, `supplier VARCHAR(150)`, `deleted_at TIMESTAMPTZ` | `UNIQUE (tenant_id, item_code)`; RLS theo `tenant_id` |
| 38 | `inv_stock_lots` | `PK (id)`, `FK tenant_id`, `FK item_id` | `id UUID`, `tenant_id UUID NOT NULL`, `item_id UUID NOT NULL`, `lot_number VARCHAR(64) NOT NULL`, `qty_on_hand NUMERIC(12,2) NOT NULL DEFAULT 0`, `closed_expiry_date DATE NOT NULL`, `opened_at DATE`, `open_expiry_date DATE`, `status VARCHAR(24)` (`AVAILABLE`/`OPENED`/`EXPIRED`/`DEPLETED`), `updated_at TIMESTAMPTZ` | `CHECK (qty_on_hand >= 0)`; `UNIQUE (tenant_id, item_id, lot_number)`; RLS theo `tenant_id` |
| 39 | `inv_stock_transactions` | `PK (id)`, `FK tenant_id`, `FK lot_id`, `FK actor_id` | `id UUID`, `tenant_id UUID NOT NULL`, `lot_id UUID NOT NULL`, `tx_type VARCHAR(16)` (`IN`/`OUT`/`OPEN_VIAL`/`DISCARD`/`ADJUST`), `qty_delta NUMERIC(12,2) NOT NULL`, `reason TEXT`, `actor_id UUID NOT NULL`, `created_at TIMESTAMPTZ NOT NULL` | Bất biến (`INSERT`-only); `INDEX (tenant_id, lot_id, created_at DESC)`; RLS theo `tenant_id` |
| 40 | `cal_events` | `PK (id)`, `FK tenant_id`, `FK assignee_id` | `id UUID`, `tenant_id UUID NOT NULL`, `source_type VARCHAR(24)` (`IQC`/`EQA`/`EQUIPMENT`/`CAPA`/`QMS_2429`/`MANUAL`), `source_ref_id UUID`, `title VARCHAR(200) NOT NULL`, `start_at TIMESTAMPTZ NOT NULL`, `end_at TIMESTAMPTZ`, `due_date DATE`, `priority VARCHAR(16)`, `status VARCHAR(16)` (`UPCOMING`/`OVERDUE`/`DONE`/`CANCELLED`), `assignee_id UUID`, `created_at TIMESTAMPTZ` | `INDEX (tenant_id, start_at, status)`; RLS theo `tenant_id` |
| 41 | `qms_2429_assessments` | `PK (id)`, `FK tenant_id`, `FK created_by` | `id UUID`, `tenant_id UUID NOT NULL`, `assessment_name VARCHAR(150) NOT NULL`, `period_label VARCHAR(32)`, `status VARCHAR(16)` (`DRAFT`/`FINALIZED`), `criteria_scores_json JSONB NOT NULL`, `linked_evidences_json JSONB` *(tham chiếu ID sang `MOD-002`/`003`/`011`/`012`)*, `total_score NUMERIC(6,2)`, `mandatory_passed BOOLEAN`, `created_by UUID`, `finalized_at TIMESTAMPTZ` | `INDEX (tenant_id, period_label)`; RLS theo `tenant_id`; giữ độc lập theo `ADR-016` |
| 42 | `rpt_saved_reports` | `PK (id)`, `FK tenant_id`, `FK created_by` | `id UUID`, `tenant_id UUID NOT NULL`, `report_type VARCHAR(32)` (`IQC_SUMMARY`/`EQA_SUMMARY`/`QMS_2429`/`CAPA_KPI`/`INVENTORY`/`EXECUTIVE_ALL`), `filter_params_json JSONB`, `file_format VARCHAR(8)` (`XLSX`/`PDF`), `storage_obj_key TEXT`, `sha256_hash CHAR(64)`, `created_by UUID`, `created_at TIMESTAMPTZ NOT NULL` | `INDEX (tenant_id, report_type, created_at DESC)`; RLS theo `tenant_id` |
| 43 | `sys_auth_sessions_log` | `PK (id)`, `FK tenant_id`, `FK user_id` | `id UUID`, `tenant_id UUID`, `user_id UUID`, `account_tier VARCHAR(16)` (`ACC-001`/`002`/`003`), `event_type VARCHAR(32)` (`LOGIN_OK`/`LOGIN_FAIL`/`LOGOUT`/`LAB_SWITCH`/`ACCESS_DENIED`), `actor_is_super BOOLEAN DEFAULT FALSE`, `source_ip INET`, `user_agent TEXT`, `detail_json JSONB`, `created_at TIMESTAMPTZ NOT NULL` | Bất biến (`INSERT`-only, cấm `UPDATE`/`DELETE`); `INDEX (tenant_id, created_at DESC)` |
