# VIETQORA Phase 5 — Bộ đặc tả & kế hoạch thi công (`5.0-PLAN`)

**Phiên bản:** `v3.0-RS` · **Phạm vi:** chỉ lập kế hoạch, không phải mã sản xuất · **Migration mới:** `M30+`, không sửa `M00–M29`

## 0. Câu hỏi mở và quyết định khóa

1. **Đã có workbook gốc:** `docs/templates/iso2429/công cụ chấm điểm 2429.xlsx`; đã đọc đủ 16 sheet bằng bộ đọc XML chỉ-đọc. Không được thay thế bằng bảng tự gõ.
2. **Quyết định cần chủ dự án chốt trước code:** `M30` có thể dùng một bảng `iso2429_evidence_items` cho cả tệp S3/SOP/live-link metadata, và `personnel_dossier_records` cho hồ sơ nghề nghiệp theo năm; tên cột/API cuối cùng phải được khóa trong migration design review.
3. **Cần xác nhận nghiệp vụ:** năm tài chính là năm dương lịch hay có ngày bắt đầu tùy Lab; kế hoạch dưới đây dùng `fiscal_year` và khoảng `[YYYY-01-01, (YYYY+1)-01-01)`.
4. **Bảo mật:** workbook mẫu có dữ liệu liên hệ/người thật trong sheet `Thông tin PXN`; các dữ liệu đó chỉ là nguồn để kiểm thử import/export, tuyệt đối không seed vào hệ thống hoặc đưa vào tài liệu kế hoạch phát hành.

## 0.1. 12 Quyết định Chủ dự án đã chốt (Áp dụng bắt buộc vào CH01–CH12)

| CH | Quyết định chốt | Tệp/Migration liên quan |
|---|---|---|
| **CH01** | Sơ đồ tổ chức & JD cập nhật đè phiên bản mới vào kho `MULTI_YEAR` (giữ lịch sử `SUPERSEDED`); mục tiêu/kế hoạch/phân công năm theo `ANNUAL`. | `sop_documents`, `iso2429_cabinets.lab_info_json`, `calendar_events` |
| **CH02** | Gỡ sạch mọi nhắc nhở "Personnel Matrix trong CH02"; bổ sung Split-View mở trực tiếp SOP/BM kèm dấu `Bản đang hiệu lực` + trạng thái ký nhận đọc + **theo dõi thời hạn lưu giữ tối thiểu** (`retention_years`: 2/5/10 năm/Vĩnh viễn + cảnh báo đến hạn tiêu hủy). | `sop_documents`, `evidence_files` (thêm cột `retention_years`, `retention_expires_at`, `disposition_method`) |
| **CH03** | Nâng cấp `M30` thêm bảng **`public.personnel_profiles` độc lập** (`user_id uuid NULLABLE`, `joined_date`, `left_date`, `position_title`, `department`, `is_active` — quản lý hộ lý/tiếp nhận mẫu/BS kiêm nhiệm không có tài khoản đăng nhập); `personnel_dossier_records` trỏ `personnel_id` và đủ loại `DEGREE`, `LICENSE`, `APPOINTMENT`, `JOB_DESCRIPTION`, `PROBATION_ORIENTATION`, `SIGN_AUTHORIZATION`, `SIGNATURE_SPECIMEN`, `FOUNDATION_TRAINING` (`MULTI_YEAR`) vs `HEALTH_CHECK`, `COMPETENCE_ASSESSMENT`, `CME`, `VACCINATION_EXPOSURE` (`ANNUAL`); **RLS & API bảo mật chặt**: `LAB_ADMIN`/`TRUONG_KHOA`/`QA` & `Inspector View` xem toàn bộ, **`LAB_STAFF` CHỈ xem hồ sơ chính mình**. | **M30**: `personnel_profiles`, `personnel_dossier_records` (thêm cột `personnel_id`) |
| **CH04** | Thêm `satisfaction_surveys` + `satisfaction_responses` (**Link Form Khảo sát hài lòng trực tuyến**, token theo đợt năm, 0 PII, tự tổng hợp `%` đẩy sang BI/CH11) + bảng riêng **Xét nghiệm gửi mẫu ngoài (`external_referral_labs`)**. | **M30**: `satisfaction_surveys`, `satisfaction_responses`, `external_referral_labs` |
| **CH05** | Kéo sống `MOD-014`; **tách bộ lọc 2 nhóm** (*Thiết bị XN chính* vs *Thiết bị/Dụng cụ phụ trợ*: pipette, nhiệt kế, tủ lạnh, cân, ly tâm); thiết bị thanh lý/ngừng dùng năm `{Y}` giữ lịch sử Tủ `{Y}` và tự ẩn khỏi yêu cầu hiệu chuẩn năm `{Y+1}`. | `equipment` (thêm `group_subtype`), `equipment_maintenance_logs`, `calendar_events` |
| **CH06** | Kết hợp trực tiếp bộ 169 tiêu chí & bộ chấm điểm từ Excel 16 sheet (nhiều đợt tự đánh giá/năm + 1 chạm `[+ Lập SKPH/CAPA]`); thêm công tắc cấu hình **`strict_auditor_independence`** (mặc định `false` = cảnh báo, bật `true` = khóa cứng). | `iso2429_cabinets` (thêm `self_assessment_rounds_json`, `strict_auditor_independence`), `capa_tickets` |
| **CH07** | **`Inspector View` mặc định ẨN đơn giá/thành tiền**; thêm bảng riêng **Giấy phép lưu hành & CO/CQ gốc theo mặt hàng hóa chất (`inventory_item_regulatory_docs`, `MULTI_YEAR`, có `expires_at`)**. | **M30**: `inventory_item_regulatory_docs`; UI flag `hide_financial_inspector_view` |
| **CH08** | Quy tắc `MOD-002`: `METHOD` gốc = `MULTI_YEAR`, `REAGENT_LOT` & `MU` = `ANNUAL`; **Sổ từ chối mẫu & Sổ báo Giá trị nguy kịch hỗ trợ cả 2 chế độ** (bảng sự kiện ẩn danh 0 PII + đính kèm file do khoa lập). | `validation_dossiers` (thêm `target_type` enum), **M30**: `sample_rejection_logs`, `critical_value_logs` |
| **CH09** | Biên bản kiểm tra truyền dữ liệu máy XN ↔ LIS ↔ HIS định kỳ (`ANNUAL`, nối lịch nhắc `/calendar`) + nút xuất nhanh **"Báo cáo Tuân thủ Bảo mật & Kiểm toán Năm `{Y}`"**. | **M30**: `data_transmission_audit_logs`; `calendar_events`; báo cáo xuất PDF |
| **CH10** | Kéo sống `/capa` + bảng **Sổ Quản lý Rủi ro (`risk_register_items`, ma trận Xác suất 1..5 × Mức độ 1..5, rà soát hằng năm)**. | **M30**: `risk_register_items` |
| **CH11** | Kéo sống 6 trụ cột BI (`MOD-016`) + Khảo sát CH04 + bảng **chỉ số QI tùy chỉnh (`custom_quality_indicators`)**, gom chung vào **Gói Xem xét Lãnh đạo** + dự án cải tiến PDCA. | `saved_reports`, **M30**: `custom_quality_indicators`, `improvement_projects` |
| **CH12** | Bảng **Ghi nhanh Nhiệt độ – Độ ẩm hằng ngày (`env_monitoring_logs`)** cho phòng XN/tủ lạnh 2–8°C/tủ âm -20°C (cảnh báo vượt ngưỡng + xuất bảng tháng + đính kèm file tự ghi); gắn **Kho phiếu MSDS** trực tiếp danh mục hóa chất `MOD-014` + hiện link chéo CH12; nối lịch kiểm tra bồn rửa mắt/tủ cấp cứu sang `/calendar`. | **M30**: `env_monitoring_logs`, `safety_equipment_checks`; `inventory_items` link MSDS; `calendar_events` |

## 1. Baseline workbook và phạm vi bất biến

| Hạng mục | Giá trị khóa |
|---|---:|
| Sheet | 16: `HOME`, `Hướng dẫn`, `Thông tin PXN`, `Tổng kết`, 12 sheet Chương |
| Tiêu chí cấp 1 | **169** |
| Tiểu mục | **226** |
| Điểm tối đa | **268** |
| Tiêu chí `1*` | **15** |
| Tiêu chí `3*` | **18** |
| Trạng thái chấm | `Đ`, `MP`, `K`, `KAD` |
| Mức chất lượng | Chưa xếp mức, Mức 1, Mức 2, Mức 3, Mức 4, Mức 5 |

Phân bổ chương được chốt từ workbook: `CH01 15/25/23`, `CH02 8/13/10`, `CH03 17/19/21`, `CH04 10/14/13`, `CH05 19/10/30`, `CH06 9/0/13`, `CH07 17/13/23`, `CH08 27/58/57`, `CH09 6/4/11`, `CH10 6/27/14`, `CH11 8/5/21`, `CH12 27/38/32` (tiêu chí/tiểu mục/điểm).

> Workbook có một điểm cần giữ nguyên khi dựng test vector: sheet `Tổng kết` hiển thị tổng nhãn 267 ở ô A16 nhưng tổng điểm 268 ở C16. Đây là nhãn trình bày, không được tự sửa dữ liệu nguồn; test phải khóa tổng điểm và tổng tiêu chí độc lập.

### Công thức scorer

- Mỗi tiêu chí: `applied_max = KAD ? 0 : max_score`; `earned = Đ ? applied_max : MP ? applied_max / 2 : 0`; `K = 0`.
- `MP` chỉ hợp lệ khi tiêu chí có tiểu mục và ít nhất 50% tiểu mục đạt theo quy ước workbook; trạng thái từng tiểu mục phải được lưu, không suy ra từ nhận xét.
- `percentage = sum(earned) / sum(applied_max) * 100`; trước KAD mẫu số là 268.
- Theo sheet `Hướng dẫn`: `<20%` hoặc không đạt đủ sao bắt buộc → **Chưa xếp mức**; `20–<35%` + đủ `1*` → Mức 1; `35–<65%` + đủ `1*` → Mức 2; `65–<85%` + đủ `1*` và `3*` → Mức 3; `85–<95%` + đủ `1*`/`3*` → Mức 4; `≥95%` + đủ `1*`/`3*` → Mức 5.
- Nếu thiếu điều kiện sao ở Mức 3–5, mức tổng hợp bị hạ về Mức 2 theo công thức workbook; KAD phải đồng thời giảm mẫu số và giảm số sao áp dụng.

## 2. Kiến trúc bằng chứng: bốn nhãn và ba nguồn

Mỗi `iso2429_evaluations` phải có các liên kết phân loại rõ ràng:

1. **`MULTI_YEAR`** — hồ sơ gốc dùng nhiều năm; `valid_from_year`, `valid_until_year`, `status = ACTIVE|SUPERSEDED|ARCHIVED`; một object S3 duy nhất; tự kế thừa vào tủ mới khi `OPEN` và còn hiệu lực.
2. **`ANNUAL`** — hồ sơ bắt buộc của riêng `fiscal_year`; khi tạo tủ mới sinh `MISSING`, không kế thừa điểm/trạng thái hoặc file của năm trước.
3. **`SOP_SYNC`** — hai chiều với `sop_documents.iso2429_criteria`; chỉ `ACTIVE` được Cấp 2/VIEWER nhìn thấy; ban hành bản mới phải chuyển bản cũ thành `OBSOLETE`, đóng dấu đỏ, giữ SHA-256 và lịch phân phối.
4. **`LIVE_LINK`** — link đọc-chỉ tới 17 phân hệ; truy vấn đúng `tenant_id` và fiscal-year range, không sao chép dữ liệu nghiệp vụ vào JSON đánh giá.

Ba nguồn phải hiện đồng thời khi có dữ liệu: `evidence_files` (S3), SOP/biểu mẫu `/documents`, và live links. `evidence_files` chỉ cho upload qua `presign → PUT → commit SHA-256`; không cấp presign cho Cấp 2/VIEWER.

## 3. M30 — MOD-004/SOP hardening và snapshot bất biến

### 3.1. `iso2429_evidence_items`

Đề xuất bảng mới, có `tenant_id`, `id`, `cabinet_id` nullable, `criterion_code`, `chapter_no`, `evidence_scope`, `valid_from_year`, `valid_until_year`, `status`, `source_kind` (`S3|SOP|LIVE_LINK`), `evidence_file_id` nullable, `sop_document_id` nullable, `live_link_json` nullable, `file_name_snapshot`, `sha256`, `created_by`, `created_at`, `updated_at`. Ràng buộc:

- `evidence_scope IN ('MULTI_YEAR','ANNUAL')`; `source_kind` bắt buộc khớp loại link.
- `ANNUAL` bắt buộc `fiscal_year`/`cabinet_id`; `MULTI_YEAR` không được tạo object trùng khi chuyển năm.
- FK kép `(tenant_id, cabinet_id)` và `(tenant_id, evidence_file_id)` để chặn IDOR; `CHECK sha256` 64 hex; `CHECK valid_until_year >= valid_from_year`.
- `ENABLE + FORCE ROW LEVEL SECURITY`; policy theo `app.current_tenant_id()`; `REVOKE DELETE` khỏi `vietqora_api`, `anon`, `authenticated`, `public`; trigger immutable cho bản đã pin.

### 3.2. `personnel_profiles` & `personnel_dossier_records`

- **`public.personnel_profiles` (M30):** `tenant_id`, `id`, `user_id uuid NULLABLE` (FK cùng tenant — hỗ trợ hộ lý/nhân viên tiếp nhận mẫu/BS kiêm nhiệm không có tài khoản đăng nhập), `full_name_display`, `position_title`, `department`, `joined_date`, `left_date`, `is_active`, timestamps.
- **`public.personnel_dossier_records` (M30):** `tenant_id`, `id`, `personnel_id` FK kép `(tenant_id, personnel_id)` → `personnel_profiles`, `fiscal_year` nullable, `record_kind` gồm 8 loại `MULTI_YEAR` (`DEGREE|LICENSE|APPOINTMENT|JOB_DESCRIPTION|PROBATION_ORIENTATION|SIGN_AUTHORIZATION|SIGNATURE_SPECIMEN|FOUNDATION_TRAINING`) và 4 loại `ANNUAL` (`HEALTH_CHECK|COMPETENCE_ASSESSMENT|CME|VACCINATION_EXPOSURE`), `evidence_scope`, `valid_from_year`, `valid_until_year`, `status` (`MISSING|SUBMITTED|VERIFIED|EXPIRED|SUPERSEDED`), `evidence_file_id`, `sha256`, `verified_by`, `verified_at`, timestamps.
- **Bảo mật & Zero-PII:** Không lưu bệnh án, kết quả XN, chẩn đoán, CCCD hoặc PII bệnh nhân; RLS chặt (`LAB_ADMIN`/`TRUONG_KHOA`/`QA` & `Inspector View` xem toàn bộ trong tenant; **`LAB_STAFF` CHỈ xem hồ sơ của chính mình** qua `personnel_profiles.user_id = app.current_user_id()`).

### 3.3. Snapshot khi `OPEN → LOCKED`

Trong cùng transaction và trước khi tính `integrity_hash`, service:

1. khóa dòng cabinet `FOR UPDATE`, kiểm tra quyền chốt (`LAB_ADMIN`/`TRUONG_KHOA`) và mọi `ANNUAL` bắt buộc;
2. chụp toàn bộ evidence hiệu lực vào `pinned_evidence_snapshot_json`: `id`, `file_name`, `sha256`, `evidence_scope`, `source_kind`, `valid_at_lock`, criterion/chapter, SOP version;
3. tính hash trên canonical JSON + score/subitem/live-link snapshot + cabinet metadata;
4. cập nhật `status='LOCKED'`, `locked_by`, `locked_at`, `pinned_evidence_snapshot_json`, `integrity_hash` trong một transaction;
5. trigger cấm sửa/xóa cabinet/evaluations/evidence đã pin, trừ luồng `REOPEN_LOCKED_PERIOD` có audit đỏ và không sửa snapshot cũ.

Sửa/thay thế `MULTI_YEAR` ở năm Y+1 chỉ tạo phiên bản mới/đổi trạng thái cho bản dùng từ Y+1; snapshot năm Y vẫn nguyên vẹn và `verify-chain` phải tiếp tục VALID.

### 3.4. M30 endpoints và RBAC

- `GET /api/v1/iso2429/cabinets/{year}`: mọi thành viên đúng tenant; filter Inspector View.
- `GET /api/v1/iso2429/cabinets/{year}/evidence`: Cấp 2 chỉ ACTIVE/đúng hiệu lực.
- `PATCH /api/v1/iso2429/evaluations/{id}`: Cấp 1 + scoped chapter, chặn cabinet LOCKED.
- `POST /api/v1/iso2429/cabinets/{year}/inherit-multi-year`: chỉ Cấp 1, transaction idempotent, không nhân bản S3.
- `POST /api/v1/iso2429/cabinets/{year}/lock`: chỉ `LAB_ADMIN`/`TRUONG_KHOA`, kiểm tra đủ annual và snapshot.
- `POST /api/v1/iso2429/cabinets/{year}/verify`: đọc-chỉ, trả score/hash/snapshot validity.
- `/documents`: `POST /documents/sync-2429`, `POST /documents/{id}/publish`, `POST /documents/{id}/ack`; bản `OBSOLETE` không được tải bởi Cấp 2.

## 4. Kế hoạch gói nhỏ và phụ thuộc

| Gói | Phạm vi | Phụ thuộc | Cổng nghiệm thu |
|---|---|---|---|
| 5.1A | Khóa manifest workbook, schema criterion/subitem, scorer thuần Rust | Không | Test vectors TV-2429-01..10 khớp workbook |
| 5.1B | M30 evidence lifecycle + Personnel Matrix + inheritance/snapshot | 5.1A | pgTAP tenant/RLS/REVOKE DELETE, snapshot hash bất biến |
| 5.1C | API Axum + live links 17 phân hệ | 5.1B | IDOR, fiscal-year, locked cabinet, Cấp 2 403 |
| 5.1D | UI 12 ngăn Split-View/Inspector View | 5.1C | 3 role × desktop/mobile, không tràn ngang |
| 5.2A | `/documents`, Obsolete Lock, ack, review calendar | M30 | ACTIVE-only viewer, version/SHA, ack chính chủ |
| 5.2B | Excel 16 sheet import/export và reports | 5.1A, 5.2A | round-trip không đổi điểm/tiểu mục/công thức |
| 5.3 | `MOD-AI` Pha 2 — `M31` (`pgvector`, `ai_document_chunks`, Obsolete Lock, Hybrid RAG RRF + 2 tools 2429/SOP) | 5.2A | pgTAP tenant/ACTIVE-only/Obsolete, worker idempotent, Playwright drawer + citation |
| 5.4 | Backup 02:00 (`AES-256-GCM` + `SHA-256`), dọn `cargo audit`/`deny`, Restore Drill 5 chiều | 5.1B–5.3 | DB/S3/RLS/hash/auth restore sạch + 8 kịch bản lỗi fail-closed |
| 5.5 | Pilot và Go-Live (`GATE-P5`) | mọi gói | GATE-P5 100%, chờ chủ dự án chốt tag `v3.0-release` |

Mỗi file code phát sinh sau khi duyệt phải nhỏ hơn 300 dòng; migration mới bắt đầu `M30` cho MOD-004/SOP hardening và `M31` cho AI phase 2, không chạm `M00–M29`.

## 4.1. Danh sách bảng mới M30 và tổng số bảng `public` dự kiến

| STT | Bảng mới M30 | Phân hệ | Vòng đời | FK/Khóa chính |
|---|---|---|---|---|
| 1 | `iso2429_evidence_items` | CH01–12 (MOD-004) | MULTI_YEAR / ANNUAL | `(tenant_id, cabinet_id)`, `(tenant_id, evidence_file_id)` |
| 2 | `personnel_profiles` | CH03 | MULTI_YEAR | `id`, `user_id` nullable, `tenant_id` |
| 3 | `personnel_dossier_records` | CH03 | MULTI_YEAR / ANNUAL | `personnel_id` → `personnel_profiles.id` |
| 4 | `satisfaction_surveys` | CH04 | ANNUAL | `id`, `tenant_id`, `fiscal_year` |
| 5 | `satisfaction_responses` | CH04 | ANNUAL | `survey_id`, `respondent_token` |
| 6 | `external_referral_labs` | CH04 | MULTI_YEAR | `id`, `tenant_id` |
| 7 | `inventory_item_regulatory_docs` | CH07 | MULTI_YEAR | `inventory_item_id`, `expires_at` |
| 8 | `sample_rejection_logs` | CH08 | ANNUAL | `id`, `tenant_id`, `fiscal_year` (0 PII) |
| 9 | `critical_value_logs` | CH08 | ANNUAL | `id`, `tenant_id`, `fiscal_year` (0 PII) |
| 10 | `data_transmission_audit_logs` | CH09 | ANNUAL | `id`, `tenant_id`, `fiscal_year` |
| 11 | `risk_register_items` | CH10 | MULTI_YEAR | `id`, `tenant_id`, `probability` 1..5, `severity` 1..5 |
| 12 | `custom_quality_indicators` | CH11 | MULTI_YEAR | `id`, `tenant_id`, `formula_json` |
| 13 | `improvement_projects` | CH11 | ANNUAL | `id`, `tenant_id`, `fiscal_year`, `pdca_stage` |
| 14 | `env_monitoring_logs` | CH12 | ANNUAL | `id`, `tenant_id`, `location_code`, `measured_at` |
| 15 | `safety_equipment_checks` | CH12 | ANNUAL | `id`, `tenant_id`, `equipment_type`, `checked_at` |

> **Tổng bảng `public` dự kiến:** Hiện có **70 bảng** (`M00–M27`, giữ 70 sau `M28`) + bảng mới Phase 4 (`M29`) + **15 bảng `M30`** + **1 bảng `M31`** (`ai_document_chunks`) = **tối thiểu 86 bảng + bảng mới `M29`**. Mọi bảng `M30`/`M31` đều bắt buộc `ENABLE + FORCE ROW LEVEL SECURITY`, `REVOKE ALL` từ `anon`/`authenticated`/`public`, `REVOKE DELETE` khỏi `vietqora_api`, FK kép `(tenant_id, ...)`, và `CHECK` SHA-256 64 hex.

## 4.2. 10 Test Vectors chuẩn `TV-2429-01..10`

| Vector | Mục tiêu kiểm chứng | Đầu vào workbook | Kỳ vọng |
|---|---|---|---|
| **TV-2429-01** | Baseline toàn bộ workbook | File gốc `công cụ chấm điểm 2429.xlsx` | Đọc 16 sheet, 169 tiêu chí, 226 tiểu mục, 268 điểm, 15 sao 1*, 18 sao 3*; tổng điểm khớp ô C16 |
| **TV-2429-02** | Tất cả `Đ` (100%) | Tất cả tiêu chí = `Đ` | `applied = 268`, `earned = 268`, `% = 100`, Mức 5 (đủ 1*/3*) |
| **TV-2429-03** | Tất cả `K` (0%) | Tất cả tiêu chí = `K` | `earned = 0`, `% = 0`, Chưa xếp mức |
| **TV-2429-04** | `MP` đúng ngưỡng 50% tiểu mục | Tiêu chí có tiểu mục: 50% đạt → `MP`; <50% → `K` | `earned = applied/2` chỉ khi ≥50% tiểu mục đạt; lưu trạng thái từng tiểu mục |
| **TV-2429-05** | `KAD` giảm mẫu số & số sao | Chọn tiêu chí không áp dụng = `KAD` | `applied_max = 0`, trừ khỏi mẫu số 268, sao 1*/3* của tiêu chí đó không còn yêu cầu |
| **TV-2429-06** | Thiếu tiêu chí `1*` → Chưa xếp mức | Đạt 95% điểm nhưng thiếu 1 tiêu chí `1*` áp dụng | Tổng hợp = **Chưa xếp mức** (khớp sheet `Hướng dẫn` & §1: không đạt đủ sao `1*` bắt buộc không được xếp mức) |
| **TV-2429-07** | Thiếu tiêu chí `3*` → hạ Mức 2 | Đạt 95% điểm + đủ 100% `1*` nhưng thiếu `3*` | Tổng hợp = **Mức 2** (không lên Mức 3/4/5) |
| **TV-2429-08** | `MULTI_YEAR` kế thừa không copy S3 | Tạo tủ năm Y+1, inherit từ Y | Evidence `MULTI_YEAR` hiển thị cùng `sha256`, không tạo object S3 mới; `ANNUAL` sinh `MISSING` |
| **TV-2429-09** | Snapshot LOCKED bất biến | Chốt tủ năm Y → sửa `MULTI_YEAR` ở Y+1 | `pinned_evidence_snapshot_json` năm Y không đổi; `verify-chain` = VALID |
| **TV-2429-10** | Excel round-trip + Formula Injection | Export → Import workbook đã chỉnh | Canonical JSON 169 tiêu chí khớp 100%; ô text bắt đầu bằng `=`, `+`, `-`, `@` bị escape/từ chối; công thức tổng hợp được sinh lại bởi server |

## 5. Excel 16 sheet và báo cáo

Giữ thứ tự/name sheet nguyên gốc. `HOME`, `Hướng dẫn`, `Thông tin PXN`, `Tổng kết` là metadata/tổng hợp; `Chương 1–12` là manifest tiêu chí. Import phải whitelist mã tiêu chí, trạng thái validation theo sheet, kiểm tra công thức và từ chối Formula Injection (`=`, `+`, `-`, `@` ở ô text). Export phải tạo công thức tương đương nhưng không thực thi công thức nhập từ người dùng; round-trip so sánh canonical JSON gồm criterion, subitems, status, applied, earned, stars.

`vietqora-reports` xuất PDF vector, `.xlsx`, rồi `.zip` 12 thư mục; tạo `manifest_sha256.txt` gồm hash từng file, workbook và snapshot. Không đưa dữ liệu mẫu có PII trong seed/test vector.

## 6. MOD-AI Phase 2 — M31

- Bật `vector`, tạo `ai_document_chunks` với FK kép tenant/document, `embedding vector(768)`, HNSW, `ENABLE + FORCE RLS`, không DELETE trực tiếp.
- Worker đọc PDF/DOCX từ S3 sau commit, tách chunk có `doc_code/version/page_no/section_label`, loại PII trước embedding.
- Khi SOP đổi sang `OBSOLETE`, trigger/outbox đồng bộ ngay: chunk cũ bị loại khỏi truy vấn; không cho AI trích dẫn bản hết hiệu lực.
- Hybrid RRF: lexical `pg_trgm/unaccent` + vector, lọc `tenant_id`, `status=ACTIVE`, `documents_editor` và `fiscal_year` trước khi xếp hạng. Thêm typed read-only tools cho MOD-004 và `/documents`; không text-to-SQL, không tool ghi.
- Giữ nguyên `ai_conversations`, `ai_messages`, `ai_usage_daily` M25 và scoped IM token M26; không gửi PII/secret cho provider.

## 7. Backup, Restore Drill và GATE-P5

Backup lúc 02:00: PostgreSQL dump + S3 manifest, mã hóa AES-256-GCM, SHA-256, retention 30 ngày/12 tháng/5 năm. Restore Drill 5 chiều: (1) DB và migration; (2) object S3 + hash; (3) RLS tenant isolation; (4) audit hash chain + cabinet snapshot; (5) Auth/JWKS/session/soft-lock. Thử cả backup lỗi, object thiếu, hash sai, tenant chéo và revoked user; fail closed.

GATE-P5 chỉ PASS khi: `cargo fmt --all -- --check`; clippy/test/audit/deny xanh; frontend typecheck/build xanh; `supabase db reset` + pgTAP xanh; Playwright 3 vai trò Desktop/Mobile không console/page/network lỗi và không tràn ngang; test `MULTI_YEAR` không copy S3; `ANNUAL` không kế thừa; Obsolete Lock/ack/RBAC/Zero-PII/snapshot đều có test vĩnh viễn.

**Không commit/push/tag trong gói lập kế hoạch.** Sau khi chủ dự án và kiến trúc sư duyệt 100%, mới mở pha code.
