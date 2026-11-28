# VIETQORA — BẢN VẼ THI CÔNG (IMPLEMENTATION PLAN) — Pha 7.1

- **Ngày lập:** 2026-11-28
- **Căn cứ:** `CLAUDE.md`, `docs/WEB_SPEC.md` (v2.1), `docs/reference/**` (đối chiếu `DATA_ENTITY_CATALOG.md`, `IQC_MVP_REQUIREMENTS_AND_CALC_SPEC.md`, `MV_EP15_MVP2_SPECIFICATION.md`, `MOD-002_PHASE6B_CALC_AND_TEST_VECTORS.md`, `QCLAB_MERGED_MODULES_SPECIFICATION.md`, `UNIFIED_MASTER_SPECIFICATION_V2.md`, `OPEN_QUESTIONS.md`, `UI_COMPONENT_AND_STATE_CATALOG.md`).
- **Trạng thái:** `APPROVED — Phương án 1` (chủ dự án chốt ngày 2026-11-29, xem **Mục 7**). Mục 7 có hiệu lực cao hơn mọi nội dung đề xuất ở Mục 1–6 nếu khác nhau.
- **Quy ước tên:** Toàn bộ tiền tố `xn360-*` trong tài liệu gốc được thay bằng tên VIETQORA và chỉ còn 3 crate theo `CLAUDE.md` (`shared`, `calc-engine`, `api`).

> Các điểm có nhãn **[QUYẾT ĐỊNH CẦN DUYỆT]** là chỗ tài liệu gốc mâu thuẫn và bản vẽ đề xuất một phương án. Danh sách đầy đủ ở **Mục 6**.

---

## 0. Hiện trạng môi trường (khảo sát 2026-11-28)

| Hạng mục | Kết quả |
| --- | --- |
| Supabase MCP | **Kết nối OK** — `http://127.0.0.1:54321`, `PostgreSQL 17.12`, schema `auth` có sẵn |
| Bảng trong `public` | `0` |
| Migration đã áp dụng | `0` (`supabase/migrations/` chưa tồn tại) |
| `crates/`, `web/`, `Cargo.toml` | Chưa khởi tạo |

---

## 1. Danh mục chuẩn hóa 45 bảng dữ liệu

### 1.1. Nguyên tắc chuẩn hóa

1. **Danh sách 43 bảng lấy theo `WEB_SPEC.md §6.1`** (nguồn chân lý), cột/ràng buộc lấy theo `DATA_ENTITY_CATALOG.md §3.3–3.7`.
2. **Khóa cô lập là `tenant_id`**, không phải `organization_id`/`lab_id`. Mọi tài liệu gốc (`WEB_SPEC §3.2`, `DATA_ENTITY_CATALOG §3.4`, `FR-048`, `NFR-016`) đều dùng `tenant_id`. Ở VIETQORA, **1 tenant = 1 Lab** (`saas_tenants`, `WS-BR-003`).
   - `lab_id` vẫn tồn tại nhưng trỏ tới `iqc_labs`, tức **khu vực/phòng IQC bên trong một tenant** (AS-IS cho phép tối đa 3 lab IQC + `Lab mẫu` chỉ xem trên mỗi tài khoản). Cột này **không** dùng làm khóa RLS. **[QUYẾT ĐỊNH CẦN DUYỆT — D-02]**
3. Khóa chính `UUID DEFAULT gen_random_uuid()`. Mốc thời gian dùng `TIMESTAMPTZ` (`created_at_utc`/`updated_at_utc`). Khóa ngoại để `ON DELETE RESTRICT`. Danh mục xóa mềm qua `deleted_at`; các bảng đồng bộ Edge dùng `is_deleted` + `version`.
4. **Chống tham chiếu chéo tenant:** mọi bảng con mang `tenant_id` dư thừa và khai báo **FK kép** `(tenant_id, parent_id) → parent(tenant_id, id)`. Bảng cha có `UNIQUE (tenant_id, id)`. Nhờ đó, kể cả khi lớp ứng dụng có lỗi, dòng của Lab A không thể trỏ tới dòng của Lab B.
5. `iam_users.id` **= `auth.users.id`** (FK sang `auth.users(id) ON DELETE RESTRICT`); cột `oidc_subject` của tài liệu gốc thành thừa.
6. **Cấm PII bệnh nhân:** không có cột họ tên, ngày sinh hay CCCD của bệnh nhân. Riêng `lis_device_messages.raw_payload` chỉ lưu sau khi đã cắt phân đoạn `P` và có `CHECK` chặn mẫu `\rP|` cùng `PID|`.

### 1.2. Thứ tự migration theo nhóm (đảm bảo không lỗi FK)

Mỗi tệp migration tạo bảng **phải bật RLS, tạo policy và cấp/thu hồi quyền ngay trong cùng tệp**, để không có thời điểm nào một bảng tồn tại mà thiếu RLS.

| Bước | Tệp migration (đề xuất) | Bảng (số `#` theo `WEB_SPEC`/catalog) | SL | Ghi chú phụ thuộc |
| --- | --- | --- | ---: | --- |
| M00 | `0000_extensions_and_app_schema.sql` | — | 0 | `pgcrypto`, `citext`; schema `app`; hàm trigger dùng chung `app.touch_updated_at()`, `app.forbid_update_delete()`; role `vietqora_api` (`NOLOGIN NOBYPASSRLS`) |
| M01 | `0001_tenancy_identity.sql` | `saas_tenants` (#32), `iam_users` (#20), `iam_member_permissions` (#33), `iam_user_menu_settings` (#21), `iam_super_lab_sessions` (#34) | 5 | Có **vòng FK**: `iam_users.tenant_id → saas_tenants`, còn `saas_tenants.owner_user_id/approved_by → iam_users`. Cách xử lý: tạo `saas_tenants` trước (chưa có FK owner) → tạo `iam_users` → `ALTER TABLE saas_tenants ADD CONSTRAINT … DEFERRABLE INITIALLY DEFERRED`. Sau khi có `iam_users` mới tạo các hàm RLS `app.current_tenant_id()`, `app.current_user_id()`, `app.is_super()` |
| M02 | `0002_audit_logs.sql` | `audit_events` (#2), `sys_auth_sessions_log` (#43) | 2 | Chỉ `INSERT`: trigger `forbid_update_delete` + `REVOKE UPDATE, DELETE` |
| M03 | `0003_iqc_master.sql` | `iqc_labs` (#3), `iqc_analytes`, `iqc_instruments`, `iqc_methods`, `iqc_qc_materials`*, `iqc_qc_lots`, `iqc_chains`, `iqc_westgard_configs`, `iqc_control_limits` | 9 | Thứ tự trong tệp: labs → analytes/instruments/methods/materials → lots → chains → westgard_configs → control_limits (có FK tự trỏ `superseded_by_id`). *Xem D-01 |
| M04 | `0004_iqc_operations.sql` | `iqc_runs`, `iqc_measurements`, `iqc_violations`, `iqc_sigma_snapshots`, `iqc_schedules` (#22) | 5 | `measurements → runs, chains, lots, control_limits`; `violations → measurements`; `schedules → chains` |
| M05 | `0005_method_verification.sql` | `mv_dossiers` (#15), `mv_studies` (#16), `mv_level_matrices` (#17), `mv_result_snapshots` (#18), `mv_verification_codes` (#19) | 5 | `dossiers → iqc_labs`; trigger khóa khi `status='LOCKED'`; snapshot chỉ `INSERT`. Xem D-03 |
| M06 | `0006_eqa.sql` | `eqa_programs` (#23), `eqa_rounds` (#24), `eqa_results` (#25) | 3 | `programs → iqc_labs` |
| M07 | `0007_capa.sql` | `capa_incidents` (#26), `capa_actions` (#27) | 2 | `source_ref_id` là liên kết lỏng (không FK) theo `ADR-016`; trigger chặn sửa khi `LOCKED` + `locked_hash` SHA-256 |
| M08 | `0008_equipment_inventory.sql` | `inv_equipment_registry` (#35), `inv_equipment_maintenance_logs` (#36), `inv_reagents_consumables` (#37), `inv_stock_lots` (#38), `inv_stock_transactions` (#39) | 5 | `equipment_registry.iqc_instrument_id → iqc_instruments` (cho phép NULL); `stock_transactions` chỉ `INSERT`; trigger cập nhật `qty_on_hand` |
| M09 | `0009_lis_edge.sql` | `lis_device_messages` (#28), `lis_device_test_maps` (#29), `edge_sync_states` (#31) | 3 | `→ iqc_instruments`, `→ iqc_chains` |
| M10 | `0010_ops_calendar_reports.sql` | `cal_events` (#40), `system_alerts` (#30), `qms_2429_assessments` (#41), `rpt_saved_reports` (#42) | 4 | `source_ref_id` lỏng; `assignee_id → iam_users` |
| M11 | `0011_knowledge_base.sql` | `kb_categories` (#44), `kb_articles` (#45) | 2 | **Đã chốt D-07:** `tenant_id IS NULL` = nội dung chung toàn hệ thống (chỉ Super ghi), `tenant_id IS NOT NULL` = nội dung nội bộ của Lab |
| M12 | `0012_rls_guard_assertions.sql` | — | 0 | Khối `DO $$` báo lỗi nếu có bảng `public` nào chưa bật `relrowsecurity`/`relforcerowsecurity` hoặc chưa có policy; đồng thời kiểm tra đủ đúng **45** bảng |
| | | **Tổng** | **45** | |

\* `iqc_qc_materials` chiếm vị trí của `tenants` trong danh sách `WEB_SPEC` (xem D-01).

### 1.3. Danh mục 45 bảng, theo nhóm nghiệp vụ của `WEB_SPEC §6.1`

| # | Bảng | Nhóm | Phân hệ | Phạm vi RLS | Đặc tính |
| ---: | --- | --- | --- | --- | --- |
| 1 | `saas_tenants` *(thay cho `tenants`, D-01)* | 1→4 | MOD-017 | Đặc biệt (xem 1.4) | Vòng đời `LAB-01..05` |
| 2 | `audit_events` | 1 | MOD-018 | tenant | INSERT-only |
| 3 | `iqc_labs` | 1 | MOD-003 | tenant | |
| 4 | `iqc_analytes` | 1 | MOD-003 | tenant | |
| 5 | `iqc_instruments` | 1 | MOD-003/013/014 | tenant | |
| 6 | `iqc_methods` | 1 | MOD-003 | tenant | |
| 7 | `iqc_qc_materials` *(D-01)* | 1 | MOD-003 | tenant | |
| 8 | `iqc_qc_lots` | 1 | MOD-003 | tenant | Closed/Open Expiry |
| 9 | `iqc_chains` | 1 | MOD-003 | tenant | |
| 10 | `iqc_control_limits` | 1 | MOD-003 | tenant | Có phiên bản |
| 11 | `iqc_runs` | 1 | MOD-003 | tenant | |
| 12 | `iqc_measurements` | 1 | MOD-003 | tenant | Thêm `corrective_note` (D-04) |
| 13 | `iqc_westgard_configs` | 1 | MOD-003 | tenant | Bộ quy tắc theo chuỗi/Sigma (`CALC-024`) |
| 14 | `iqc_violations` | 1 | MOD-003 | tenant | `scope` `WITHIN_LEVEL`/`ACROSS_LEVEL` |
| 15 | `iqc_sigma_snapshots` | 1 | MOD-003 | tenant | |
| 16 | `mv_dossiers` | 2 | MOD-002 | tenant | Khóa bất biến, `verification_code` UNIQUE |
| 17 | `mv_studies` | 2 | MOD-002 | tenant | 8 chuẩn CLSI/ISO |
| 18 | `mv_levels` | 2 | MOD-002 | tenant | Mức đo + tham số `k×n` (D-03) |
| 19 | `mv_measurements` | 2 | MOD-002 | tenant | Ma trận giá trị đo thô `k×n` |
| 20 | `mv_calculation_runs` | 2 | MOD-002 | tenant | Snapshot INSERT-only khi đã chốt |
| 21 | `iam_users` | 3 | MOD-017 | tenant / tự thân | `id = auth.users.id` |
| 22 | `iam_user_menu_settings` | 3 | MOD-017 | tenant | |
| 23 | `iqc_schedules` | 3 | MOD-003 | tenant | Hard-Lock |
| 24 | `eqa_programs` | 3 | MOD-011 | tenant | |
| 25 | `eqa_rounds` | 3 | MOD-011 | tenant | |
| 26 | `eqa_results` | 3 | MOD-011 | tenant | |
| 27 | `capa_incidents` | 3 | MOD-012 | tenant | Khóa + SHA-256 |
| 28 | `capa_actions` | 3 | MOD-012 | tenant | |
| 29 | `lis_device_messages` | 3 | MOD-013 | tenant | Không lưu PII |
| 30 | `lis_device_test_maps` | 3 | MOD-013 | tenant | |
| 31 | `system_alerts` | 3 | MOD-015/001 | tenant | 6 nguồn (D-06) |
| 32 | `edge_sync_states` | 3 | MOD-013 | tenant | |
| 33 | `iam_member_permissions` | 4 | MOD-017 | tenant | |
| 34 | `iam_super_lab_sessions` | 4 | MOD-017/018 | chỉ Super + Lab đích được xem | INSERT-only, riêng `ended_at` được cập nhật |
| 35 | `inv_equipment_registry` | 4 | MOD-014 | tenant | |
| 36 | `inv_equipment_maintenance_logs` | 4 | MOD-014 | tenant | |
| 37 | `inv_reagents_consumables` | 4 | MOD-014 | tenant | |
| 38 | `inv_stock_lots` | 4 | MOD-014 | tenant | |
| 39 | `inv_stock_transactions` | 4 | MOD-014 | tenant | INSERT-only |
| 40 | `cal_events` | 4 | MOD-015 | tenant | |
| 41 | `qms_2429_assessments` | 4 | MOD-004 | tenant | |
| 42 | `rpt_saved_reports` | 4 | MOD-016 | tenant | SHA-256 |
| 43 | `sys_auth_sessions_log` | 4 | MOD-018 | tenant (NULL = toàn cục, chỉ Super xem) | INSERT-only |
| 44 | `kb_categories` | 5 | MOD-005..010 | tenant / toàn hệ thống (NULL) | D-07, `tenant_id` cho phép NULL |
| 45 | `kb_articles` | 5 | MOD-005..010 | tenant / toàn hệ thống (NULL) | D-07, `kind` + `metadata_json` |

### 1.4. Chiến lược RLS cô lập theo Lab (`tenant_id`)

**Hai đường truy cập DB:**

1. **Đường chính, qua `crates/api` (SQLx):** API dùng role `vietqora_api` (`NOBYPASSRLS`, không phải `postgres`/`service_role`). Mỗi request đã xác thực JWT (Supabase JWKS) mở một `TenantTx`, tương đương `BEGIN` cộng:
   ```sql
   SELECT set_config('app.current_user_id',   $1, true),
          set_config('app.current_tenant_id', $2, true),   -- Lab đang làm việc
          set_config('app.is_super',          $3, true);
   ```
   Các hàm repository chỉ nhận `&mut TenantTx`, không bao giờ nhận `PgPool` (theo `WEB_SPEC §3.2`).
2. **Đường phụ, qua PostgREST/Supabase client:** **Mặc định khóa.** `REVOKE ALL ON ALL TABLES IN SCHEMA public FROM anon, authenticated`. Web chỉ dùng Supabase cho Auth/Storage, còn dữ liệu nghiệp vụ đi qua Rust API. Policy vẫn viết sao cho an toàn nếu sau này có mở quyền (vì hàm helper đọc được `auth.uid()`).

**Hàm helper (`SECURITY DEFINER`, `STABLE`, `search_path` cố định):**
- `app.current_tenant_id()`: lấy `current_setting('app.current_tenant_id', true)`; nếu rỗng thì lấy `iam_users.tenant_id` của `auth.uid()`; nếu vẫn không có thì trả `NULL`, khi đó mọi policy đều từ chối.
- `app.is_super()`: `app.is_super` đã set **và** `iam_users.role_code = 'SUPERADMIN'`.
- `app.tenant_is_active()`: `saas_tenants.status = 'LAB-04'`, dùng cho policy ghi (Lab ở `LAB-01/03/05` sẽ bị chặn ghi ngay ở DB).

**Mẫu policy cho bảng nghiệp vụ** (áp dụng 43/45 bảng có `tenant_id NOT NULL`):
```sql
ALTER TABLE x ENABLE ROW LEVEL SECURITY;
ALTER TABLE x FORCE ROW LEVEL SECURITY;
CREATE POLICY x_tenant_select ON x FOR SELECT TO vietqora_api
  USING (tenant_id = app.current_tenant_id());
CREATE POLICY x_tenant_write  ON x FOR INSERT TO vietqora_api   -- (và UPDATE/DELETE nếu bảng cho phép)
  WITH CHECK (tenant_id = app.current_tenant_id() AND app.tenant_is_active());
```
Super **không có policy bỏ qua tenant**. Super chỉ thấy dữ liệu của Lab đang chọn trong `Lab Switcher`: API ghi `iam_super_lab_sessions` rồi mới set `app.current_tenant_id` (`WS-BR-011`, `FR-064`).

**Bảng đặc biệt:**

| Bảng | Policy |
| --- | --- |
| `saas_tenants` | SELECT: `id = app.current_tenant_id() OR app.is_super()`; INSERT: chủ Lab tự đăng ký (`owner_user_id = app.current_user_id()`, `status = 'LAB-01'`); UPDATE `status`/`approved_by`: chỉ `app.is_super()`; UPDATE `config_json`: ADMIN của chính Lab |
| `iam_users` | SELECT: cùng tenant, hoặc chính mình, hoặc Super; ghi: ADMIN của tenant (`WS-BR-006`), không cho tự đổi `tenant_id` (`WS-BR-007`, trigger) |
| `iam_super_lab_sessions` | Chỉ Super được INSERT; SELECT: Super, hoặc ADMIN của `target_tenant_id` (minh bạch); UPDATE chỉ cho cột `ended_at` (trigger) |
| `sys_auth_sessions_log` | INSERT bởi API; SELECT: `tenant_id = current` hoặc Super; `tenant_id IS NULL` chỉ Super xem |
| `audit_events`, `inv_stock_transactions`, `mv_result_snapshots` (đã chốt) | Không tạo policy UPDATE/DELETE + `REVOKE UPDATE, DELETE` + trigger `forbid_update_delete` (3 lớp) |
| `capa_incidents`/`capa_actions`, `mv_dossiers`/`mv_*` | Trigger `BEFORE UPDATE/DELETE` báo lỗi nếu hồ sơ cha đã `LOCKED` |

**Kiểm chứng bắt buộc** (pha migration): bộ test SQL/Rust gồm (a) Lab A không đọc/ghi được dòng của Lab B (`TC-083`); (b) GUC rỗng thì trả 0 dòng; (c) Lab `LAB-05` bị chặn ghi; (d) UPDATE/DELETE trên bảng INSERT-only đều thất bại; (e) M11 xác nhận đủ 45 bảng có RLS; (f) `supabase db reset` chạy sạch.

---

## 2. Danh mục 28 phép tính thuần Rust — `crates/calc-engine`

Ràng buộc chung: `#![forbid(unsafe_code)]`, `f64`, **không** phụ thuộc I/O/HTTP/DB, phụ thuộc toán học `statrs` (phân phối t/F/χ²/chuẩn), `nalgebra` (WLS/hồi quy). Lỗi trả về `CalcError` (mã như `INVALID_SD`, `INSUFFICIENT_ANOVA_DF`, …) để API ánh xạ sang `422`. Làm tròn chỉ ở tầng hiển thị (`ROUND_HALF_UP`). Mỗi phép tính phải có unit test lấy **test vector từ tài liệu gốc** (TDD: viết test đỏ trước) và `proptest` cho bất biến.

| CALC | Tên | Module Rust | Nguồn đặc tả | Test vector | Pha |
| --- | --- | --- | --- | --- | --- |
| 001 | Giới hạn kiểm soát `TB ± kSD`, `CV%` | `iqc::limits` | IQC_MVP §D | inline (`5.50/0.11 → CV 2.00%`) | 7.2 |
| 002 | `SDI` / Z-score (+ kẹp ±4) | `iqc::sdi` | IQC_MVP §D | inline (`-2.68`) | 7.2 |
| 003 | Westgard đa quy tắc | `iqc::westgard` | IQC_MVP §D | inline | 7.2 |
| 004 | Thống kê mô tả dài hạn `N/TB/SD/CV%` | `iqc::descriptive` | IQC_MVP §D | inline | 7.2 |
| 005 | `Bias` & `Bias%` | `iqc::bias` | IQC_MVP §D | inline | 7.2 |
| 006 | Sai số toàn phần `TE%` | `iqc::total_error` | IQC_MVP §D | inline | 7.2 |
| 007 | Sigma metric | `iqc::sigma` | IQC_MVP §D | inline | 7.2 |
| 008 | Gợi ý quy tắc & tần suất QC theo Sigma | `iqc::sigma_rules` | IQC_MVP §D | inline | 7.2 |
| 009 | One-way ANOVA (`s_r`, `s_b`, `s_WL`) | `mv::ep15::anova` | MV_EP15 | inline | 7.3 |
| 010 | UVL + bậc tự do Satterthwaite | `mv::ep15::uvl` | MV_EP15 | inline | 7.3 |
| 011 | Grubbs 2 phía (chỉ cảnh báo) | `mv::outliers::grubbs` | MV_EP15 | inline | 7.3 |
| 012 | Độ đúng 6 kịch bản TV | `mv::ep15::trueness` | MV_EP15 | inline | 7.3 |
| 013 | MU kết hợp & mở rộng (ISO/TS 20914) | `mv::mu` | PHASE6B | TV-013a/b | 7.3 |
| 014 | WLS & độ lệch tuyến tính (EP06) | `mv::linearity` | PHASE6B | TV-014 | 7.3 |
| 015 | Dixon-Reed + xác nhận KTC n=20 (EP28) | `mv::reference_interval::verify` | PHASE6B | TV-015a/b | 7.3 |
| 016 | KTC phi tham số n≥120 (EP28) | `mv::reference_interval::establish` | PHASE6B | TV-016 | 7.3 |
| 017 | LoB/LoD (EP17) | `mv::detection::lob_lod` | PHASE6B | TV-017a/b | 7.3 |
| 018 | LoQ theo TE & CV% (EP17) | `mv::detection::loq` | PHASE6B | TV-018 | 7.3 |
| 019 | Định tính: Wilson 95% CI & Cohen κ (EP12) | `mv::qualitative` | PHASE6B | TV-019 | 7.3 |
| 020 | Bland-Altman (EP09) | `mv::comparison::bland_altman` | PHASE6B | TV-020 | 7.3 |
| 021 | Passing-Bablok (+ nhánh Deming) & Bias tại MDL | `mv::comparison::passing_bablok` | PHASE6B | TV-021 | 7.3 |
| 022 | Đổi lô thuốc thử & trôi tích lũy (EP26) | `mv::reagent_lot` | PHASE6B | TV-022 | 7.3 |
| 023 | Quy tắc `7T` & Across-Level | `iqc::westgard_ext` | QCLAB_MERGED | TV-023 | 7.2 |
| 024 | Chọn bộ Westgard động theo Sigma | `iqc::sigma_selection` | QCLAB_MERGED | TV-024 | 7.2 |
| 025 | Tabular CUSUM (`k=0.5`, `h=2.7`) | `iqc::cusum` | QCLAB_MERGED | TV-025 | 7.2 |
| 026 | Youden plot & OPSpecs | `iqc::charts` | QCLAB_MERGED | TV-026 | 7.2 |
| 027 | EQA Z-score/SDI & `%Bias` (ISO 13528) | `eqa::zscore` | QCLAB_MERGED | TV-027 | 7.3 |
| 028 | EQA `En` score | `eqa::en_score` | QCLAB_MERGED | TV-028 | 7.3 |

Các mục cần chốt trước khi viết hàm (xem Mục 6): danh sách quy tắc của CALC-003 (D-05), chính sách gộp đa lô của CALC-004..007 (`Q-017` còn mở), phương pháp luận Pha 6B (`Q-018` còn mở). Test vector của CALC-009 chỉ cho số liệu tóm tắt (`SS₂`, trung bình ngày) mà không có ma trận thô, nên cần dựng dữ liệu thô khớp các giá trị đó và kiểm chéo độc lập.

---

## 3. Sơ đồ 18 phân hệ → endpoint `crates/api` → route `web/`

> Tài liệu gốc chỉ có **mã** `API-001..050` (truy vết từ FR) mà **không có đường dẫn/phương thức**: tệp `06_API_Analysis/TO_BE_API_CONTRACTS.md` không có trong `docs/reference/`. Vì vậy các đường dẫn dưới đây là **đề xuất**. Tiền tố chung là `/api/v1`, lỗi theo RFC 9457, tài liệu sinh bằng `utoipa`.

| MOD | Phân hệ | Mã API (truy vết FR) | Nhóm endpoint `crates/api` (đề xuất) | Route `web/` | Bảng chính | Pha |
| --- | --- | --- | --- | --- | --- | --- |
| MOD-001 | Trang chính & Dashboard | API-001, 003, 004, 014, 031 | `GET /me`, `GET /dashboard/summary`, `GET/PUT /me/continue-work` | `/app` | tổng hợp | 7.4 |
| MOD-002 | Xác nhận phương pháp | API-015..019 | `/mv/dossiers`, `/mv/dossiers/{id}/studies`, `/mv/studies/{id}/levels`, `POST /mv/studies/{id}/calculate`, `POST /mv/dossiers/{id}/lock`, `GET /mv/verify/{code}` | `/app/xac-nhan` | `mv_*` | 7.5 |
| MOD-003 | Nội kiểm IQC | API-005..013, 025, 026 | `/iqc/labs`, `/iqc/{analytes,instruments,methods,materials,lots,chains}`, `/iqc/control-limits`, `/iqc/runs`, `/iqc/measurements`, `GET /iqc/chart` (L-J), `/iqc/violations`, `/iqc/sigma`, `/iqc/schedules`, `GET /iqc/release-check` (Hard-Lock), `/iqc/cusum`, `/iqc/youden`, `/iqc/opspecs`, `POST /iqc/exports` | `/app/noi-kiem/{danh-muc,khoang-kiem-soat,nhap-ket-qua,bieu-do,thong-ke,lich}` | `iqc_*` | 7.4 |
| MOD-011 | Ngoại kiểm EQA | API-027, 028, 029 | `/eqa/programs`, `/eqa/rounds`, `/eqa/rounds/{id}/results`, `GET /eqa/trends` | `/app/ngoai-kiem` | `eqa_*` | 7.5 |
| MOD-004 | 2429-BYT, ISO 15189, SOP | API-020, 048 | `/qms/2429-assessments`, `/qms/2429-assessments/{id}/finalize`, `/qms/criteria` (tĩnh) | `/app/iso-2429` | `qms_2429_assessments` | 7.6 |
| MOD-012 | Sự cố & CAPA | API-029, 030 | `/capa/incidents`, `/capa/incidents/{id}/actions`, `POST /capa/incidents/{id}/lock` | `/app/capa` | `capa_*` | 7.5 |
| MOD-014 | Thiết bị & vật tư hóa chất | API-040..043 | `/inventory/equipment`, `/inventory/equipment/{id}/maintenance-logs`, `/inventory/items`, `/inventory/lots`, `/inventory/transactions` | `/app/thiet-bi`, `/app/kho` | `inv_*` | 7.5 |
| MOD-015 | Lịch & cảnh báo 6 nguồn | API-031, 044, 045 | `/calendar/events`, `/alerts`, `POST /alerts/{id}/ack` + Tokio scheduler | `/app/lich`, `/app/canh-bao` | `cal_events`, `system_alerts` | 7.6 |
| MOD-016 | Báo cáo BI | API-046, 047 | `GET /reports/kpi`, `POST /reports` (xlsx/pdf), `GET /reports/{id}/download` | `/app/bao-cao` | `rpt_saved_reports` | 7.6 |
| MOD-013 | LIS Bridge & Edge Sync | API-032..035 | `POST /lis/ingest` (Ed25519 device token), `/lis/messages`, `/lis/test-maps`, `POST /edge/sync/push`, `GET /edge/sync/pull`, `/edge/devices` | `/app/lis` | `lis_*`, `edge_sync_states` | 7.7 |
| MOD-005 | Tiêu bản hình thái | API-021 | `/kb/microscopy` | `/tri-thuc/tieu-ban` | **ngoài 43 bảng** (D-07) | 7.8 |
| MOD-006 | Thư viện xét nghiệm | API-020 | `/kb/lab-tests` | `/tri-thuc/xet-nghiem` | **ngoài 43 bảng** (D-07) | 7.8 |
| MOD-007 | Mô phỏng 3D | — | tài sản tĩnh | `/tri-thuc/mo-phong` | — | 7.8 (tùy chọn) |
| MOD-008 | Văn bản pháp quy & nội bộ | API-021, 022 | `/kb/legal-docs`, `/lab/documents` | `/tri-thuc/van-ban`, `/app/van-ban-noi-bo` | **ngoài 43 bảng** (D-07) | 7.8 |
| MOD-009 | Tin tức & thông báo nội bộ | API-021, 022 | `/kb/news`, `/lab/announcements` | `/tri-thuc/tin`, `/app/thong-bao` | **ngoài 43 bảng** (D-07) | 7.8 |
| MOD-010 | Bài viết chuyên môn | API-022 | `/kb/articles` | `/tri-thuc/bai-viet` | **ngoài 43 bảng** (D-07) | 7.8 |
| MOD-017 | Quản trị hệ thống & đa Lab | API-001, 023, 024, 036..039 | `POST /labs/register`, `/admin/labs` (+ `approve`/`reject`/`suspend`/`reactivate`), `POST /session/switch-lab`, `/lab/settings`, `/lab/members`, `/lab/members/{id}/permissions`, `/lab/members/{id}/menu` | `/dang-nhap`, `/cho-duyet`, `/admin/labs`, `/app/quan-tri/{thanh-vien,phan-quyen,cau-hinh}` | `saas_tenants`, `iam_*` | 7.4 |
| MOD-018 | Nhật ký & kiểm toán | API-003, 049, 050 | `GET /audit/events`, `GET /audit/auth-sessions`, `GET /audit/super-sessions`, `POST /audit/exports` | `/app/nhat-ky` | `audit_events`, `sys_auth_sessions_log`, `iam_super_lab_sessions` | 7.6 |

**Tower middleware chung** (theo thứ tự): TraceId → RateLimit → JWT (Supabase JWKS, có cache) → `TenantContext` (tra `iam_users`/`saas_tenants`, chặn `403 LAB_NOT_ACTIVE`) → `Permission` extractor (`iam_member_permissions`, `VIEWER` chỉ đọc) → `PiiGuard` (từ chối payload chứa trường PII) → handler mở `TenantTx`.

---

## 4. Cấu trúc thư mục chuẩn

```text
vietqora/
├── Cargo.toml                      # [workspace] members = crates/*; pin version chung; lints (unsafe_code = forbid)
├── rust-toolchain.toml
├── deny.toml                       # cargo deny (license/advisory)
├── .sqlx/                          # cache truy vấn offline (cargo sqlx prepare)
├── crates/
│   ├── shared/                     # vietqora-shared
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── ids.rs              # Newtype ID: TenantId, UserId, ChainId… (chống nhầm ID)
│   │       ├── enums.rs            # LabStatus(LAB-01..05), AccountTier, RoleCode, ModuleCode(MOD-001..018), Permission
│   │       ├── error.rs            # ErrorCode chuẩn hóa + ProblemDetails (RFC 9457)
│   │       ├── pii.rs              # Kiểu QcSampleCode ẩn danh, validator chặn PII
│   │       └── dto/                # DTO request/response theo module (serde + validator)
│   │           ├── iqc.rs  mv.rs  eqa.rs  capa.rs  inventory.rs  calendar.rs  reports.rs  iam.rs  audit.rs
│   ├── calc-engine/                # vietqora-calc-engine — #![forbid(unsafe_code)], 0 I/O
│   │   ├── src/
│   │   │   ├── lib.rs  error.rs  stats.rs (mean/sd/quantile dùng chung)
│   │   │   ├── iqc/   limits.rs sdi.rs westgard.rs westgard_ext.rs descriptive.rs bias.rs total_error.rs
│   │   │   │          sigma.rs sigma_rules.rs sigma_selection.rs cusum.rs charts.rs
│   │   │   ├── mv/    ep15/{anova,uvl,trueness}.rs outliers/{grubbs,dixon}.rs mu.rs linearity.rs
│   │   │   │          reference_interval/{verify,establish}.rs detection/{lob_lod,loq}.rs qualitative.rs
│   │   │   │          comparison/{bland_altman,passing_bablok}.rs reagent_lot.rs
│   │   │   └── eqa/   zscore.rs en_score.rs
│   │   └── tests/vectors/          # calc_001.rs … calc_028.rs (TV từ docs/reference) + proptest
│   └── api/                        # vietqora-api (bin)
│       ├── src/
│       │   ├── main.rs  config.rs (đọc tên biến từ .env.example)  state.rs
│       │   ├── auth/      jwks.rs claims.rs
│       │   ├── middleware/ tenant.rs permission.rs pii_guard.rs trace.rs
│       │   ├── db/        tenant_tx.rs  repo/<module>.rs
│       │   ├── routes/    me.rs dashboard.rs iqc.rs mv.rs eqa.rs capa.rs inventory.rs calendar.rs alerts.rs
│       │   │              reports.rs lis.rs edge.rs qms.rs kb.rs labs.rs admin.rs members.rs audit.rs
│       │   ├── jobs/      scheduler.rs (cảnh báo 6 nguồn, Hard-Lock, HSD)
│       │   ├── exports/   xlsx.rs pdf.rs (D-08)
│       │   └── openapi.rs (utoipa)
│       └── tests/         rls_isolation.rs  auth_flow.rs  <module>_api.rs
├── supabase/
│   ├── config.toml / config.jsonc
│   ├── migrations/                 # 0000 … 0011 (Mục 1.2)
│   ├── seed.sql                    # dữ liệu mẫu, không PII
│   └── tests/                      # pgTAP: kiểm thử RLS & INSERT-only
└── web/
    ├── package.json  vite.config.ts  tailwind.config.ts  components.json (shadcn)
    └── src/
        ├── main.tsx  router.tsx (React Router)  providers.tsx (TanStack Query, Supabase Auth)
        ├── lib/       api-client.ts  supabase.ts  permissions.ts  format-vi.ts
        ├── components/ui/          # shadcn/ui
        ├── components/charts/      # ECharts: LeveyJennings, Youden, OPSpecs, Cusum, ZTrend
        ├── layouts/   AppShell (sidebar/topbar/bottom-bar 3 breakpoint, LabSwitcher, AlertBell)
        ├── features/  dashboard/ iqc/ mv/ eqa/ iso2429/ capa/ inventory/ calendar/ reports/ lis/
        │              knowledge/ admin/ members/ audit/   # mỗi feature: api.ts, schemas.ts (Zod), pages/, components/
        └── routes/    # map route của Mục 3
```

---

## 5. Lộ trình pha đề xuất (mỗi pha dừng lại để chủ dự án xác nhận)

| Pha | Nội dung | Cổng hoàn thành |
| --- | --- | --- |
| 7.2 | Khởi tạo Cargo workspace (3 crate) + `calc-engine` IQC: CALC-001..008, 023..026 theo TDD | `cargo check --workspace && cargo test --workspace` |
| 7.3 | `calc-engine` MV + EQA: CALC-009..022, 027..028 | như trên + toàn bộ TV xanh |
| 7.4a | Migration M00–M04 + test RLS (pgTAP) | `npx supabase db reset` sạch, test cô lập đạt |
| 7.4b | `api` nền: JWKS, TenantTx, middleware, MOD-017 (đăng ký/duyệt Lab, thành viên, quyền) + MOD-003 | build/test + `cargo audit` |
| 7.4c | Khởi tạo `web/` + đăng nhập, Lab Switcher, AppShell, MOD-001, MOD-003 | `npm --prefix web run build` + Playwright không lỗi console/4xx/5xx |
| 7.5 | M05–M08 + MOD-002, 011, 012, 014 (CRUD lặp lại giao cho `agy`, Claude review) | đủ 3 cổng |
| 7.6 | M10 + MOD-004, 015, 016, 018 | đủ 3 cổng |
| 7.7 | M09 + MOD-013 (ingest API; edge-bridge binary để pha riêng, D-09) | đủ 3 cổng |
| 7.8 | MOD-005..010 kho tri thức (sau khi chốt D-07) | đủ 3 cổng |

---

## 6. Mâu thuẫn giữa `WEB_SPEC.md` và `docs/reference/`, kèm đề xuất xử lý

| Mã | Mâu thuẫn | Đề xuất trong bản vẽ |
| --- | --- | --- |
| **D-01** | Danh sách bảng Nhóm 1 khác nhau. `WEB_SPEC` có `tenants`, `iqc_westgard_configs`; catalog có `iam_tenants`, `iqc_qc_materials`, `iqc_corrective_actions`, và gộp `iqc_sigma_snapshots` + `audit_events` vào cùng dòng #14 (thực tế là 15 bảng). Ngoài ra `tenants`/`iam_tenants` trùng chức năng với `saas_tenants` (#32). | Gộp 3 bảng tenant thành **một bảng `saas_tenants`**, dùng chỗ trống cho `iqc_qc_materials` (bắt buộc cho FK của `iqc_qc_lots`/`iqc_chains`). Giữ `iqc_westgard_configs`. Tổng vẫn là 43. |
| **D-02** | Prompt yêu cầu `organization_id`/`lab_id`; tài liệu gốc chỉ dùng `tenant_id`. `iqc_labs.lab_id` (nhiều lab IQC trong một tài khoản) chồng nghĩa với "Lab = tenant" của v2. | RLS theo `tenant_id` (= Lab). `iqc_labs` hiểu là khu vực IQC/khoa phòng bên trong tenant. |
| **D-03** | Nhóm MV: `WEB_SPEC` gồm `mv_level_matrices`, `mv_result_snapshots`, `mv_verification_codes`; catalog gồm `mv_levels`, `mv_measurements`, `mv_calculation_runs` và để `verification_code` là cột của `mv_dossiers`. | Dùng tên theo `WEB_SPEC`. `mv_level_matrices` = metadata mức + ma trận đo (`DOUBLE PRECISION[]`/JSONB, vì 8 chuẩn có hình dạng dữ liệu khác nhau); `mv_result_snapshots` = `mv_calculation_runs`; `mv_verification_codes` tách bảng (một hồ sơ có thể có nhiều mã/lịch sử tra cứu). |
| **D-04** | `iqc_corrective_actions` có trong catalog nhưng không có trong 43 bảng của `WEB_SPEC`. | Ghi chú khắc phục đặt thành cột `corrective_note` trên `iqc_measurements`; hành động khắc phục chính thức đi qua `capa_incidents` (`source_type = 'IQC'`). |
| **D-05** | Westgard: `WEB_SPEC`/EV-003 ghi **12 quy tắc** (`1_2s`..`12_x̄`) + `7T` + Across-Level; CALC-003 và `iqc_violations.rule_code` chỉ có **6** quy tắc. | Mở rộng CALC-003 đủ 12 quy tắc (CALC-023 bổ sung `7T`/Across-Level); `rule_code VARCHAR(16)` dùng CHECK với danh sách đầy đủ + cột `scope`. |
| **D-06** | Nguồn cảnh báo/sự cố: `system_alerts.source_type` có 4 giá trị trong khi Trung tâm Cảnh báo cần 6 nguồn; `capa_incidents.source_type` có 4 giá trị (thiếu `EQUIPMENT`) trong khi spec ghi 5 nguồn. | Mở rộng CHECK: alerts thêm `LOW_STOCK`, `CAPA_2429_OVERDUE` (HSD lô QC và lô hóa chất dùng chung `LOT_EXPIRY`, phân biệt qua `source_ref`); capa thêm `EQUIPMENT`. |
| **D-07** | MOD-005..010 (kho tri thức + văn bản/tin tức **nội bộ theo Lab**, `FR-060`) **không có bảng nào trong 43 bảng**; catalog §3.1 nhắc tới `kb_*`, `qms_templates`, `iam_memberships` nhưng không đặc tả. | Không tự thêm bảng. Đề xuất bổ sung spec "bảng #44+" (ví dụ `kb_documents`, `lab_announcements`) trước Pha 7.8, hoặc tạm phục vụ tri thức dùng chung bằng nội dung tĩnh trong `web/`. **Cần chủ dự án quyết định.** |
| **D-08** | `WEB_SPEC §1.4` có 7 crate `xn360-*` (domain, db, reports, edge-bridge, lis-sim…); `CLAUDE.md` chỉ có 3 crate và cấm tên cũ. Migration: `WEB_SPEC` nói `sqlx migrate` trong `xn360-db`, còn `CLAUDE.md` đặt tại `supabase/migrations/`. | Theo `CLAUDE.md`: 3 crate; domain đặt trong `shared`, db/reports đặt thành module trong `api`; migration chỉ nằm ở `supabase/migrations/` (Supabase CLI), SQLx chỉ dùng để query. |
| **D-09** | MOD-013 yêu cầu binary `edge-bridge` (tokio-serial, SQLite) và `lis-sim`, nhưng `CLAUDE.md` không có crate tương ứng. | Pha 7.7 chỉ làm API ingest/sync phía server; crate `edge-bridge` cần chủ dự án phê duyệt bổ sung vào workspace. |
| **D-10** | Vai trò: `iam_users.role_code` CHECK có 5 giá trị và thiếu `LAB_STAFF`, trong khi `WEB_SPEC §2/§3` và `FR-050` có `LAB_STAFF`. | CHECK gồm 6 giá trị: `SUPERADMIN, ADMIN, TRUONG_KHOA, QA, LAB_STAFF, VIEWER`. |
| **D-11** | Không có hợp đồng API chi tiết (`06_API_Analysis/` không nằm trong `docs/reference/`); `WEB_SPEC §10` còn tham chiếu `docs/WEB_SPEC_RUST.md`, `05_Data_Architecture/`, `08_Technical_Architecture/`, `09_Testing/` (TC-001..096) cũng không có trong repo. Catalog vẫn ghi `SQLAlchemy` (đã bị v2.1 ghi đè). | Đường dẫn endpoint ở Mục 3 là đề xuất; TC chỉ truy vết theo mã. |
| **D-12** | Câu hỏi còn mở có ảnh hưởng trực tiếp: `Q-006` (mô hình quyền), `Q-008`/`Q-009` (migration & thời hạn lưu log), `Q-017` (gộp đa lô CALC-004..007), `Q-018` (phương pháp luận CALC-013+), `Q-019` (bản quyền nội dung MOD-004..010). `WEB_SPEC §8` đòi chốt các câu này **trước khi khởi tạo `crates/`**. | Cần chủ dự án xác nhận đóng (hoặc chấp nhận giả định của bản vẽ) trước Pha 7.2. |
| **D-13** | `WEB_SPEC §5.2` (MOD-002) nhắc ngoại lai "ESD" và "Deming", nhưng CALC không có mục riêng cho hai phương pháp này (Deming chỉ là nhánh trong CALC-021; ESD không có đặc tả). | Deming cài trong CALC-021; ESD chờ đặc tả, không tự suy diễn. |

---

## 7. QUYẾT ĐỊNH ĐÃ CHỐT (Phương án 1 — 2026-11-29)

Mục này **ghi đè** các đề xuất tương ứng ở Mục 1–6.

| Mã | Quyết định chính thức |
| --- | --- |
| **D-01** | Chỉ còn **một bảng tenant là `saas_tenants`** (bỏ `tenants`/`iam_tenants`). Giữ `iqc_qc_materials`. Cấu hình Westgard lưu dạng **JSONB** (`iqc_westgard_configs.rules_json`, cộng `westgard_scope_mode`/`reset_on_lot_change` trên `iqc_labs`). Khắc phục IQC: cột `corrective_note` trên `iqc_measurements`, hành động chính thức liên kết sang `capa_incidents` (`source_type='IQC'`, `source_ref_id = measurement.id`). **Không** tạo `iqc_corrective_actions`. |
| **D-02** | Dùng **100% `tenant_id`** (1 tenant = 1 Lab = `saas_tenants.id`) cho mọi bảng và mọi policy RLS. Không có `organization_id`. `iqc_labs` chỉ là khu vực IQC bên trong tenant. |
| **D-03** | Nhóm MV dùng tên theo `Data_Architecture`: **`mv_dossiers`, `mv_studies`, `mv_levels`, `mv_measurements`, `mv_calculation_runs`**. Mã kiểm tra là cột `mv_dossiers.verification_code` (`UNIQUE`). Tên `mv_level_matrices`/`mv_result_snapshots`/`mv_verification_codes` trong WEB_SPEC bị thay thế. |
| **D-05** | `iqc_violations.rule_code` nhận đủ **12 quy tắc Westgard** (`BR-010`): `1_2s`, `1_3s`, `2_2s`, `R_4s`, `2of3_2s`, `3_1s`, `4_1s`, `6_x`, `8_x`, `9_x`, `10_x`, `12_x`, cộng quy tắc mở rộng `7T` (CALC-023) và cột `scope` (`WITHIN_LEVEL`/`ACROSS_LEVEL`). Danh sách mã chuẩn nằm ở `vietqora_shared::WestgardRule`. |
| **D-06** | `system_alerts.source_type` gồm đủ 6 nguồn: `WESTGARD`, `LOT_EXPIRY`, `LOW_STOCK`, `EQUIPMENT_MAINTENANCE`, `EQA_DUE`, `CAPA_2429_OVERDUE`. `capa_incidents.source_type` gồm `IQC`, `EQA`, `AUDIT_2429`, `EQUIPMENT`, `MANUAL`. |
| **D-10** | `iam_users.role_code` gồm `SUPERADMIN`, `ADMIN`, `TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`. |
| **D-07** | Bổ sung **`kb_categories` (#44)** và **`kb_articles` (#45)**. Hai bảng này dùng `tenant_id` cho phép NULL: NULL là văn bản/tin/bài chung toàn hệ thống (Super quản trị), khác NULL là nội dung nội bộ của Lab. RLS: SELECT `tenant_id IS NULL OR tenant_id = app.current_tenant_id()`; ghi bản chung chỉ khi `app.is_super()`. **Tổng chuẩn: 45 bảng.** MOD-005..010 dùng `kb_articles.kind` (`MICROSCOPY`, `LAB_TEST`, `SIMULATION`, `LEGAL_DOC`, `NEWS`, `ARTICLE`) cộng `metadata_json`. |
| **D-08 / D-09** | Workspace gồm đúng 3 crate: **`vietqora-shared`**, **`vietqora-calc-engine`**, **`vietqora-api`** (thư mục `crates/shared`, `crates/calc-engine`, `crates/api`). Chưa tạo `edge-bridge`/`lis-sim`. |
| **D-11** | Hợp đồng REST `/api/v1/...` ở Mục 3 là **chuẩn chính thức**. Riêng `GET /health` nằm ngoài `/api/v1` (dùng cho probe). |
| **D-12** | Đóng `Q-006`..`Q-019` theo giả định an toàn dưới đây. |

### 7.1. Giả định chốt cho các câu hỏi mở

| Câu hỏi | Giả định chốt |
| --- | --- |
| `Q-006` | Mô hình quyền là 3 loại tài khoản (`ACC-001..003`) + 6 mã vai trò (D-10) + ma trận CRUD từng module trong `iam_member_permissions`. |
| `Q-008` | Không di chuyển dữ liệu từ hệ thống cũ; khởi tạo sạch. |
| `Q-009` | Dữ liệu IQC/MV/EQA/CAPA và log kiểm toán giữ tối thiểu 5 năm, không xóa cứng. Log chỉ được `INSERT`. |
| `Q-013` | Ngăn xếp công nghệ theo `CLAUDE.md`/WEB_SPEC v2.1. |
| `Q-017` | **CALC-004..007 tính tách riêng từng `(chuỗi, mức, lô)` trên các điểm không bị loại khỏi thống kê. Mặc định không gộp đa lô; khi người dùng chọn gộp thì gộp trên giá trị đã chuẩn hóa và ghi rõ cờ `POOLED` trong kết quả.** |
| `Q-018` | **CALC-013..022 cài đúng công thức và test vector trong `MOD-002_PHASE6B_CALC_AND_TEST_VECTORS.md`. Kiểm định ngoại lai chỉ cảnh báo, không tự loại điểm. Phương pháp chưa có đặc tả (ESD) chưa cài.** |
| `Q-019` | Nội dung tri thức MOD-004..010 chỉ dùng nguồn tự biên soạn, `CC BY 4.0`/`CC0` hoặc văn bản công khai Nhà nước, bắt buộc lưu `license_code` và `attribution_text` trong `kb_articles.metadata_json`. |
| `Q-001..005`, `Q-007`, `Q-010..012`, `Q-014..016` | Thuộc phạm vi khảo sát hệ thống cũ, đã đóng, không ảnh hưởng thi công. |

### 7.2. Ghi chú hiện thực CALC (Pha 7.2)

- **CALC-003** đánh giá đủ 12 quy tắc trên từng mức theo thứ tự thời gian (cửa sổ bỏ qua điểm bị loại, ngắt khi đổi lô nếu `reset_on_lot_change`). Các quy tắc `2of3_2s`, `3_1s`, `6_x`, `8_x`, `9_x`, `12_x` theo định nghĩa Westgard công khai (cùng phía, bất đẳng thức nghiêm ngặt), vì tài liệu gốc chỉ liệt kê tên mà không ghi công thức.
- **R_4s nội-phiên** (CALC-003) theo định nghĩa cổ điển `z_a > 2 ∧ z_b < −2 ∧ |Δ| > 4`. **R_4s Across-Level** (CALC-023) theo cấu hình QC Lab Manager Pro `Zmax − Zmin ≥ 4.0`, đúng `TV-023` (`+2.25/−1.85 → TRUE`).
- **CALC-008/024** có ngưỡng giống nhau ở mức ≥ 4σ nhưng khác nhau ở mức < 4σ: CALC-008 chia `[3,4)` và `< 3`, còn CALC-024 trả bộ luật phòng thủ. Cả hai được cài riêng, đúng như đặc tả.
