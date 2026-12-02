# VIETQORA — BẢN VẼ THI CÔNG (IMPLEMENTATION PLAN `v3.0-RS`)

- **Ngày lập:** `2026-12-02`
- **Trạng thái:** `DRAFT — CHỜ CHỦ DỰ ÁN PHÊ DUYỆT` *(Chỉ cập nhật tài liệu thiết kế; chưa xóa migration cũ hay sửa mã nguồn Rust/Web ở mốc `v2.1-step8.1`)*
- **Nguồn chân lý duy nhất (Master Baseline):** [`WEB_SPEC.md`](../WEB_SPEC.md) (`v3.0-RS`), [`CLAUDE.md`](../CLAUDE.md) (`v3.0-RS`), đối chiếu bổ sung [`docs/reference/`](./reference/).
- **Nhánh Git & Mốc nền:** `feat/v3-rs-architecture` xuất phát từ tag `v2.1-step8.1` (`3acd7d0`).

> **Goal:** Xây dựng hoàn chỉnh nền tảng SaaS Quản lý Chất lượng Phòng Xét nghiệm **VIETQORA `v3.0-RS`** (19 phân hệ + Trang 00, 43 bảng PostgreSQL RLS + `Audit Hash Chain`, 9 crate `vietqora-*` khởi tạo lũy tiến) trên hạ tầng **Supabase Hybrid** (PostgreSQL 16/17 + Supabase Auth + Supabase Storage S3-compatible) và tái sử dụng tối đa tài sản đã kiểm chứng ở mốc `v2.1-step8.1`.

> **Architecture:** Modular Monolith thuần Rust (`Axum + Tokio + SQLx`) với cô lập đa Lab ở mức trình biên dịch (`TenantTx` hạ quyền về role `vietqora_api NOBYPASSRLS`) kết hợp PostgreSQL RLS trên 43/43 bảng; xác thực Supabase Auth Hybrid (`public.users.id = auth.users.id`, JWKS + nghiệp vụ Login kép/Khóa 5-11 lần/Auto-Lock 30p/TOTP 2FA tại `vietqora-api`); lưu trữ S3-compatible 2 bước (`presign` → `commit` xác thực `SHA-256`); Frontend React 19 theo Design System `Clinical Compact` (Right Drawer `480px`/`720px`, `tabular-nums`, SSE realtime).

```mermaid
flowchart TB
    subgraph Client["Frontend SPA (web/ — React 19 + TS + Tailwind + ECharts + Three.js)"]
        UI["Clinical Compact UI · Right Drawer 480/720px · Auto-Lock 30p · SSE"]
    end

    subgraph Edge["LAN Phòng Xét Nghiệm (Giai đoạn 2+)"]
        BRIDGE["vietqora-edge-bridge (Static Rust Binary · Zero-PII · SQLite WAL)"]
        SIM["vietqora-lis-sim (TCP / COM ảo / File Drop)"]
        SIM -.-> BRIDGE
    end

    subgraph API["Rust Cargo Workspace (vietqora-*)"]
        VAPI["vietqora-api (Axum REST + SSE + Supabase Auth Hybrid + RBAC 2 lớp + Zero-PII)"]
        VWORK["vietqora-worker (Tokio Cron: Alerts 6 nguồn, Escalation 3 tầng, Backup AES-256)"]
        VREP["vietqora-reports (Typst PDF + rust_xlsxwriter + ZIP SHA-256)"]
        VCALC["vietqora-calc-engine (#![forbid(unsafe_code)] · f64 · Westgard/EQA/2429 + 22 chuẩn Plugin)"]
        VDB["vietqora-db (SQLx + TenantTx RLS Guard + Repositories + Audit Hash Chain)"]
        VSTR["vietqora-storage (S3 Presign/Commit + SHA-256 + Tenant Prefix)"]
        VDOM["vietqora-domain (Entities · Type-State · 7 Flags · Scoped Perms · Zero-PII)"]

        VAPI --> VDB & VCALC & VSTR & VREP & VDOM
        VWORK --> VDB & VSTR & VREP & VDOM
        VREP --> VDOM
        VDB --> VDOM
        VSTR --> VDOM
        VCALC --> VDOM
    end

    subgraph Supa["Hạ tầng Supabase Hybrid (Local: 127.0.0.1:54321 / DB: 54322)"]
        AUTH["Supabase Auth (GoTrue · auth.users · JWKS)"]
        PG["PostgreSQL 16/17 (43 bảng · ENABLE+FORCE RLS · CREATE RULE · pgTAP)"]
        S3["Supabase Storage (S3-compatible · {tenant_id}/...)"]
    end

    UI -->|"HTTPS REST + SSE"| VAPI
    UI -->|"Presigned PUT (trực tiếp sau /files/presign)"| S3
    BRIDGE -->|"HTTPS + Ed25519 Device Token"| VAPI
    VAPI -->|"GoTrue Token & JWKS"| AUTH
    VDB -->|"SQLx + SET LOCAL ROLE vietqora_api"| PG
    VSTR -->|"S3 Presign / HeadObject / GetObject SHA-256"| S3
```

### Ràng buộc Toàn cục đã Chốt (4 Quyết định Kiến trúc)
1. **Kiến trúc 9 crate `vietqora-*`** đồng bộ 100% `WEB_SPEC.md v3.0-RS`, giữ thương hiệu **VIETQORA**, tuyệt đối không dùng `XN360`/`xn360-*` hay Python/FastAPI/NumPy/SciPy; khởi tạo crate lũy tiến theo 5 giai đoạn.
2. **Hạ tầng Supabase Hybrid** (PostgreSQL 16/17 cục bộ + Supabase Auth + Supabase Storage S3-compatible), xây lớp nghiệp vụ bổ sung trong `vietqora-api` (đăng nhập kép Email/Mã NV, khóa sai 5 lần/1p & 11 lần/30p, Auto-Lock 30p, TOTP 2FA, 7 `permission_flags`, `scoped_permissions`, tải tệp 2 bước `presign` → `commit` `SHA-256`).
3. **Viết lại sạch bộ migration CSDL** (`supabase/migrations/M00–M12`) đồng bộ 100% tên bảng/cột và cấu trúc **43 bảng** của `WEB_SPEC.md v3.0-RS` (kèm `ENABLE` + `FORCE RLS`, `pgTAP`, `CREATE RULE` bất biến + `SHA-256 Hash Chain` cho `audit_logs` và `CREATE RULE` cho `inv_stock_transactions`), sau đó ánh xạ (port) lại code `MOD-003` và `vietqora-calc-engine` từ mốc `v2.1-step8.1`.
4. **`WEB_SPEC.md` (`v3.0-RS`)** là tài liệu đặc tả duy nhất (Master Baseline).

### Trọng tâm Kiểm định (Review Focus — 5 Rủi ro Ngầm Bắt buộc Có Test Ghim)
1. **Rò rỉ đa Lab / Bỏ qua RLS:** Pool kết nối mặc định của Supabase chạy role có `BYPASSRLS`; mọi truy vấn nghiệp vụ **bắt buộc** đi qua `TenantTx` (chạy `SET LOCAL ROLE vietqora_api` + `set_config`). Test ghim ở `pgTAP` + integration test `TC-RLS-01`.
2. **Lách khóa dò mật khẩu 5/11 lần bằng đổi định danh:** Kẻ tấn công thử 4 lần bằng `email`, sau đó thử tiếp bằng `employee_code` (hoặc khác hoa/thường/khoảng trắng) của cùng một user. Bộ đếm `failed_login_attempts` phải gắn vào bản ghi `public.users(id)` đã chuẩn hóa (`lower(trim(...))`) và cập nhật nguyên tử (`UPDATE ... RETURNING`). Test ghim ở Bước `1.3`.
3. **Đứt gãy `Audit Hash Chain` khi ghi đồng thời (Race Condition):** Hai request ghi `audit_logs` cùng lúc đọc trùng `prev_hash`. Bắt buộc khóa tuần tự theo tenant (`pg_advisory_xact_lock(hashtext('audit:' || tenant_id::text))`) bên trong transaction trước khi lấy dòng cuối và chèn dòng mới. Test ghim đồng thời ở Bước `1.5`.
4. **Tải tệp vượt quyền / Giả mạo `SHA-256`:** `VIEWER` hoặc nhân sự Cấp 2 gọi thẳng `/files/presign`, hoặc client upload tệp khác rồi khai báo `sha256` giả ở `/files/commit`. Bắt buộc kiểm quyền 2 lớp ở `/files/presign` và **server tự tính lại `SHA-256` từ stream S3** (hoặc kiểm ETag/checksum thực tế từ `vietqora-storage`) trước khi chuyển `COMMITTED`. Test ghim ở Bước `1.4`.
5. **Chốt hồ sơ XNGTSD còn dữ liệu ví dụ hoặc xuất kho lô chưa nghiệm thu:** API `POST /validation/dossiers/{id}/lock` phải chặn `422` nếu bất kỳ study nào có `is_sample_data = true`; trigger DB trên `inv_stock_transactions` phải chặn `EXPORT` đối với lô có `qc_status != 'ACCEPTED'` hoặc `expiry_date < CURRENT_DATE` hoặc `qty_on_hand < qty`. Test ghim ở Bước `2.1` và `3.3`.

---

## MỤC 1 — BẢN ĐỒ 9 CRATE `vietqora-*` & LỘ TRÌNH KHỞI TẠO LŨY TIẾN

### 1.1. Danh mục 9 Crate, Trách nhiệm & Quan hệ Phụ thuộc

| STT | Crate (`crates/<tên>`) | Loại | Trách nhiệm cốt lõi | Phụ thuộc nội bộ | Thư viện nền chủ yếu | Giai đoạn khởi tạo |
| ---: | :--- | :--- | :--- | :--- | :--- | :--- |
| 1 | `vietqora-domain` | `lib` | Thực thể miền, Newtype IDs & **Zero-PII**, Type-State (`LabStatus`, `LockState`), 6 vai trò RBAC, **7 `PermissionFlag`**, `ScopedPermissions`, lỗi chuẩn `RFC 9457`, DTO chung. | *(không)* | `serde`, `uuid`, `chrono`, `thiserror`, `validator` | **Giai đoạn 1** *(Bước 1.1)* |
| 2 | `vietqora-db` | `lib` | Pool SQLx (`PostgreSQL 16/17`), `TenantTx` RLS Guard (`SET LOCAL ROLE vietqora_api`), repository chuẩn hóa theo phân hệ, bộ ghi & kiểm tra **`Audit Hash Chain`** (có advisory lock). | `vietqora-domain` | `sqlx`, `sha2`, `hex`, `uuid`, `chrono` | **Giai đoạn 1** *(Bước 1.1)* |
| 3 | `vietqora-calc-engine` | `lib` | Động cơ toán học cô lập (`#![forbid(unsafe_code)]`, `IEEE 754 f64`, 0 I/O, hỗ trợ `wasm32`): IQC (12 Westgard + `7T` + Across-Level + Sigma + CUSUM + Youden + OPSpecs), EQA (`ISO 13528`), 2429-BYT Scorer, **`ProtocolRegistry` (22 chuẩn CLSI/ISO)**. | `vietqora-domain` *(tối thiểu, chỉ enum mã luật/lỗi)* | `statrs`, `nalgebra`, `serde` | **Giai đoạn 1** *(Bước 1.1 — port từ `crates/calc-engine`)* |
| 4 | `vietqora-storage` | `lib` | Client **Supabase Storage S3-compatible** (`S3_ENDPOINT`), tạo Presigned PUT/GET URL khóa prefix `{tenant_id}/...`, xác minh tồn tại object & tính đối chiếu **`SHA-256`**, xóa rác `PENDING_UPLOAD`. | `vietqora-domain` | `aws-sdk-s3` *(hoặc `object_store`/`rusty-s3` + `reqwest`)*, `sha2`, `hex` | **Giai đoạn 1** *(Bước 1.4)* |
| 5 | `vietqora-api` | `bin` + `lib` | Máy chủ HTTP/REST + **SSE** (`Axum 0.8 + Tokio + Tower`), `utoipa` OpenAPI 3.1, tầng **Supabase Auth Hybrid** (JWKS, đăng nhập kép, khóa 5/11 lần, Auto-Lock 30p, TOTP 2FA, `Super Lab Switcher`), RBAC 2 lớp + Scoped Guards, Zero-PII middleware, các router `/api/v1/*`. | `vietqora-domain`, `vietqora-db`, `vietqora-calc-engine`, `vietqora-storage`, *(từ GĐ2+: `vietqora-reports`)* | `axum`, `tokio`, `tower`, `tower-http`, `ring`, `reqwest`, `totp-rs`, `utoipa` | **Giai đoạn 1** *(Bước 1.1 — nâng cấp từ `crates/api`)* |
| 6 | `vietqora-reports` | `lib` | Xuất PDF vector chuẩn Việt Nam (`typst` native — chân trang mã SOP động), Excel đa sheet (`rust_xlsxwriter` — Thẻ kho BYT, Sổ IQC kèm đồ thị, 16 sheet 2429-BYT), đóng gói `.zip` phân thư mục kèm `SHA-256`. | `vietqora-domain`, `vietqora-calc-engine` | `typst`, `rust_xlsxwriter`, `zip`, `sha2` | **Giai đoạn 2** *(Bước 2.4)* |
| 7 | `vietqora-edge-bridge` | `bin` | Tệp thực thi tĩnh duy nhất (~10–15MB) chạy tại PXN (Windows Service / Linux `systemd`): đọc `TCP/IP`, `COM/RS232` (`tokio-serial`), `FILE` (`notify`); parser `nom`/`winnow` (`ASTM E1394`, `HL7 v2.x`, `ASCII/CSV`) cắt sạch 100% PII; hộp đen `SQLite WAL`; ký `Ed25519 Device Token`; đẩy/đồng bộ về `vietqora-api`. | `vietqora-domain` | `tokio`, `tokio-serial`, `notify`, `nom`/`winnow`, `rusqlite`, `ed25519-dalek`, `reqwest` | **Giai đoạn 2** *(Bước 2.5)* |
| 8 | `vietqora-lis-sim` | `bin` | Trình giả lập máy xét nghiệm (AU480, Cobas, Sysmex…) phát khung tin `ASTM`/`HL7`/ASCII (cả khung hợp lệ, khung chứa PII `P`/`PID` để test lọc, khung hỏng) qua TCP/COM ảo/File Drop. | `vietqora-domain` | `tokio`, `clap`, `rand` | **Giai đoạn 2** *(Bước 2.5)* |
| 9 | `vietqora-worker` | `bin` | Tiến trình nền Tokio: quét cảnh báo 6 nguồn, Deduplication, Leo thang 3 tầng (`KTV → QA → Trưởng khoa`), `Quiet Hours` + `07:30 Daily Digest`, gửi `Email/Zalo OA/Telegram`, lịch xuất báo cáo BI, sao lưu đêm 02:00 (PG + S3 mã hóa `AES-256-GCM` + `SHA-256`), dọn `PENDING_UPLOAD`. | `vietqora-domain`, `vietqora-db`, `vietqora-storage`, `vietqora-reports` | `tokio`, `tokio-cron-scheduler`, `aes-gcm`, `lettre`, `reqwest` | **Giai đoạn 4** *(Bước 4.1)* |

### 1.2. Thứ tự Khởi tạo Workspace theo 5 Giai đoạn (Chống tạo crate thừa)

| Giai đoạn | Thành viên `[workspace] members` trong `Cargo.toml` | Số crate hoạt động |
| :--- | :--- | :---: |
| **Giai đoạn 1** *(Nền móng & Bảo mật)* | `vietqora-domain`, `vietqora-db`, `vietqora-calc-engine`, `vietqora-storage`, `vietqora-api` | **5 / 9** |
| **Giai đoạn 2** *(IQC – Kho FEFO – LIS)* | + `vietqora-reports`, `vietqora-edge-bridge`, `vietqora-lis-sim` | **8 / 9** |
| **Giai đoạn 3** *(EQA, CAPA, 22 chuẩn XNGTSD)* | Giữ nguyên 8 crate; mở rộng `ProtocolRegistry` trong `vietqora-calc-engine` & mẫu PDF/ZIP trong `vietqora-reports` | **8 / 9** |
| **Giai đoạn 4** *(Điều phối, BI & Tri thức)* | + `vietqora-worker` | **9 / 9** |
| **Giai đoạn 5** *(Tủ 2429-BYT, SOP & Go-Live)* | Đủ 9 crate; bổ sung 2429 Scorer, Excel 16 sheet & Restore Drill 5 chiều | **9 / 9** |

---

## MỤC 2 — LƯỢC ĐỒ ĐẦY ĐỦ 43 BẢNG POSTGRESQL (`M00`–`M12`), RLS & `pgTAP`

### 2.1. Quy ước Chung cho Toàn bộ 43 Bảng
1. **Khóa chính:** `id UUID PRIMARY KEY DEFAULT gen_random_uuid()` (riêng `audit_logs` dùng `id BIGSERIAL PRIMARY KEY` theo `WEB_SPEC.md §4.2` để bảo đảm thứ tự nối chuỗi băm tuyệt đối).
2. **Mốc thời gian:** Mọi cột thời gian dùng `TIMESTAMPTZ NOT NULL DEFAULT now()`; cột ngày dùng `DATE`.
3. **Liên kết Supabase Auth:** `public.users.id UUID PRIMARY KEY REFERENCES auth.users(id) ON DELETE RESTRICT` (quan hệ `1-to-1`). Không lưu `password_hash` trong `public.users` (Supabase Auth quản lý hash mật khẩu trong `auth.users`).
4. **Cô lập đa Lab & Chống tham chiếu chéo tenant:**
   - 41/43 bảng mang `tenant_id UUID NOT NULL REFERENCES tenants(id) ON DELETE RESTRICT`.
   - 2 bảng ngoại lệ có kiểm soát: `auth_sessions_log` (`tenant_id` cho phép `NULL` với sự kiện đăng nhập thất bại không xác định được tenant — chỉ `SUPER_ADMIN` xem dòng `NULL`) và `knowledge_items` (`tenant_id IS NULL` = Kho Chuẩn Hệ thống Global, chỉ `SUPER_ADMIN` ghi; `tenant_id IS NOT NULL` = Kho Nội bộ Lab).
   - Bảng cha có `UNIQUE (tenant_id, id)`; bảng con khai báo **FK kép** `(tenant_id, parent_id) REFERENCES parent(tenant_id, id) ON DELETE RESTRICT` để CSDL chặn triệt để tham chiếu chéo Lab.
5. **Bật RLS ngay trong cùng migration tạo bảng:** 100% bảng đều có `ALTER TABLE ... ENABLE ROW LEVEL SECURITY;` + `ALTER TABLE ... FORCE ROW LEVEL SECURITY;`. Thu hồi toàn bộ quyền schema `public` từ `anon` và `authenticated`; chỉ cấp quyền tối thiểu cần thiết cho role `vietqora_api` (`NOLOGIN NOBYPASSRLS`).

### 2.2. Thứ tự Migration `M00`–`M12` (Tổng cộng đúng 43 bảng)

| File Migration (`supabase/migrations/`) | Nhóm nghiệp vụ | SL bảng | Danh sách bảng |
| :--- | :--- | ---: | :--- |
| `M00` `..._m00_extensions_and_app_schema.sql` | Hạ tầng SQL, Extensions, Role & Triggers | **0** | *(Extensions `pgcrypto`, `citext`, `pg_trgm`, `unaccent`; schema `app`; role `vietqora_api NOBYPASSRLS`; enum `device_status`, `inv_tx_type`; hàm `app.touch_updated_at()`, `app.forbid_mutation()`)* |
| `M01` `..._m01_tenancy_identity.sql` | Trang 00 & `MOD-017` (Multi-Tenant & IAM) | **5** | `tenants`, `users`, `user_menu_settings`, `super_lab_sessions`, `auth_sessions_log` + các hàm RLS `app.current_tenant_id()`, `app.current_user_id()`, `app.is_super()`, `app.tenant_is_active()`, `app.is_viewer()`, `app.has_flag(text)` |
| `M02` `..._m02_audit_and_evidence.sql` | `MOD-018` & Kho Bằng chứng S3 | **2** | `audit_logs` *(Hash Chain + `CREATE RULE`)*, `evidence_files` |
| `M03` `..._m03_equipment_and_inventory.sql` | `MOD-014` (Thiết bị LIS & Kho FEFO) | **5** | `equipment`, `equipment_maintenance_logs`, `inventory_items`, `inventory_lots`, `inv_stock_transactions` *(`CREATE RULE` + trigger FEFO)* |
| `M04` `..._m04_iqc_catalogs.sql` | `MOD-003-CAT` (Danh mục XN, Lô QC, TEa) | **5** | `test_catalogs`, `qc_lots`, `iqc_chains`, `iqc_control_limits`, `iqc_westgard_configs` |
| `M05` `..._m05_iqc_operations.sql` | `MOD-003` (Nội kiểm IQC, Hard-Lock, Sigma) | **5** | `iqc_runs`, `iqc_violations`, `iqc_schedules`, `iqc_sigma_snapshots`, `iqc_month_locks` |
| `M06` `..._m06_lis_edge.sql` | `MOD-013` (LIS Bridge & Edge Sync) | **4** | `lis_driver_profiles`, `lis_device_test_maps`, `lis_device_messages` *(CHECK Zero-PII)*, `edge_sync_states` |
| `M07` `..._m07_eqa_and_capa.sql` | `MOD-011` (EQA) & `MOD-012` (SKPH/CAPA) | **5** | `eqa_programs`, `eqa_rounds`, `eqa_results`, `capa_tickets`, `capa_actions` |
| `M08` `..._m08_method_validation.sql` | `MOD-002` (22 chuẩn XNGTSD Plugin) | **2** | `validation_dossiers`, `validation_studies` |
| `M09` `..._m09_iso2429_and_documents.sql` | `MOD-004` (Tủ 2429-BYT) & `/documents` | **4** | `iso2429_cabinets`, `iso2429_evaluations`, `sop_documents`, `document_acknowledgements` |
| `M10` `..._m10_calendar_alerts_reports.sql` | `MOD-015` (Lịch, Cảnh báo, Ca) & `MOD-016` (BI) | **4** | `alerts`, `calendar_events`, `shift_handovers`, `saved_reports` |
| `M11` `..._m11_knowledge_and_cme.sql` | `MOD-005`–`MOD-010` (Tri thức & CME) | **2** | `knowledge_items`, `knowledge_practice_logs` |
| `M12` `..._m12_rls_guard_assertions.sql` | Tự kiểm chứng toàn vẹn Schema & RLS | **0** | *(Khối `DO $$` kiểm tra đủ đúng **43 bảng**, 43/43 bật `ENABLE` + `FORCE RLS` + có policy, tồn tại `RULE` bất biến trên `audit_logs` & `inv_stock_transactions`, `anon`/`authenticated` bị khóa)* |
| | **TỔNG CỘNG** | **43** | |

### 2.3. Chi tiết Toàn bộ 43 Bảng (Cột chính, `tenant_id`, Chính sách RLS & Ràng buộc Đặc thù)

> **Quy ước ký hiệu chính sách RLS chuẩn (`STD-TENANT`):**
> - `SELECT`: `tenant_id = app.current_tenant_id()`
> - `INSERT` / `UPDATE` / `DELETE`: `tenant_id = app.current_tenant_id() AND app.tenant_is_active() AND NOT app.is_viewer()`
> - `SUPER_ADMIN` **không có nhánh bỏ qua `tenant_id`** trên bảng nghiệp vụ: bắt buộc chọn Lab qua `Lab Switcher` (ghi `super_lab_sessions`) rồi set `app.current_tenant_id`.

| # | Bảng | Mig | Phân hệ | `tenant_id` | Các cột chính (khớp `WEB_SPEC.md v3.0-RS`) | Chính sách RLS & Ràng buộc bất biến |
| ---: | :--- | :--- | :--- | :---: | :--- | :--- |
| 1 | `tenants` | M01 | Trang 00 / MOD-017 | *(chính là `id`)* | `id`, `code UNIQUE`, `name`, `status` (`PENDING\|APPROVED\|REJECTED\|ACTIVE\|SUSPENDED`), `plan_code`, `expires_at`, `max_users`, `storage_quota_gb`, `enabled_modules TEXT[]`, `settings_json JSONB`, `owner_user_id` *(FK deferrable → `users`)* | SELECT: `id = app.current_tenant_id() OR app.is_super()`; INSERT: đăng ký mới (`status='PENDING'`); UPDATE `status`/`plan_code`: chỉ `app.is_super()`; UPDATE `settings_json`: `LAB_ADMIN` của Lab |
| 2 | `users` | M01 | Trang 00 / MOD-017 | `NOT NULL` | `id REFERENCES auth.users(id)`, `tenant_id`, `email`, `employee_code`, `full_name`, `role` (6 vai trò), `permission_flags TEXT[]`, `scoped_permissions JSONB`, `signature_s3_key`, `totp_secret_enc`, `failed_login_attempts`, `locked_until`, `delegation_json`, `is_active`; `UNIQUE(tenant_id, email)`, `UNIQUE(tenant_id, employee_code)` | SELECT: cùng tenant, hoặc `id = app.current_user_id()`, hoặc `app.is_super()`; INSERT/UPDATE: `LAB_ADMIN` cùng tenant hoặc `app.is_super()`; trigger cấm tự đổi `tenant_id` (`WS-BR-007`) |
| 3 | `user_menu_settings` | M01 | MOD-017 | `NOT NULL` | `id`, `tenant_id`, `user_id`, `menu_json JSONB`, `updated_at` | `STD-TENANT` (chỉ chính user xem, `LAB_ADMIN`/user sửa tùy theo cấu hình) |
| 4 | `super_lab_sessions` | M01 | Trang 00 / MOD-017 | `target_tenant_id` | `id`, `super_user_id`, `target_tenant_id`, `reason`, `started_at`, `ended_at` | SELECT: `app.is_super()` hoặc `target_tenant_id = app.current_tenant_id()`; INSERT: chỉ `app.is_super()`; UPDATE: chỉ cột `ended_at` (trigger); cấm DELETE |
| 5 | `auth_sessions_log` | M01 | Trang 00 / MOD-018 | `NULLABLE` | `id`, `tenant_id`, `user_id`, `identifier_tried`, `event_type` (`LOGIN_OK\|LOGIN_FAIL\|LOCKOUT_1M\|LOCKOUT_30M\|AUTO_LOCK\|UNLOCK\|2FA_FAIL\|FORBIDDEN`), `ip_addr`, `user_agent`, `created_at` | INSERT-only (`REVOKE UPDATE, DELETE` + trigger); SELECT: `(tenant_id = app.current_tenant_id() AND app.has_flag('VIEW_EXPORT_AUDIT_LOGS')) OR app.is_super()` |
| 6 | `audit_logs` | M02 | MOD-018 | `NOT NULL` | `id BIGSERIAL`, `tenant_id`, `actor_id`, `actor_is_super`, `module_code`, `action`, `is_high_risk`, `before_json`, `after_json`, `reason`, `ip_addr`, `prev_hash CHAR(64)`, `current_hash CHAR(64)`, `created_at` | **Bất biến 3 lớp:** `CREATE RULE audit_logs_no_update`, `CREATE RULE audit_logs_no_delete`, `REVOKE UPDATE, DELETE`. SELECT: `tenant_id = app.current_tenant_id()` (kiểm `VIEW_EXPORT_AUDIT_LOGS` tại API) |
| 7 | `evidence_files` | M02 | Toàn hệ thống | `NOT NULL` | `id`, `tenant_id`, `owner_module`, `owner_id`, `slot_code`, `file_name`, `mime_type`, `file_size_bytes`, `s3_key UNIQUE`, `sha256 CHAR(64)`, `status` (`PENDING_UPLOAD\|COMMITTED`), `uploaded_by`, `is_locked`, `uploaded_at` | `STD-TENANT`; trigger chặn `UPDATE`/`DELETE` khi `is_locked = true`; khóa `s3_key` phải bắt đầu bằng `tenant_id || '/'` (`CHECK`) |
| 8 | `equipment` | M03 | MOD-014 | `NOT NULL` | `id`, `tenant_id`, `code`, `name`, `department`, `group_type` (4 nhóm), `model`, `serial_number`, `protocol`, `connection_config JSONB`, `lis_driver_profile JSONB`, `maintenance_interval_days`, `last_maintenance_date`, `next_calibration_date`, `status` (`device_status`), `is_deleted`, `version` | `STD-TENANT`; `UNIQUE(tenant_id, code)` |
| 9 | `equipment_maintenance_logs` | M03 | MOD-014 | `NOT NULL` | `id`, `tenant_id`, `equipment_id`, `log_type` (`MAINTENANCE\|CALIBRATION\|REPAIR`), `reported_at`, `started_at`, `completed_at`, `downtime_minutes`, `cost_amount`, `performed_by`, `notes` | `STD-TENANT`; cột `cost_amount` được che/loại ở API nếu thiếu cờ `VIEW_INVENTORY_FINANCIAL` |
| 10 | `inventory_items` | M03 | MOD-014 | `NOT NULL` | `id`, `tenant_id`, `sku_code`, `name`, `category`, `unit`, `min_stock_qty`, `expiry_warn_mode` (`FIXED_DAYS\|LIFESPAN_PCT`), `expiry_warn_value`, `default_open_vial_days`, `is_iqc_material` | `STD-TENANT`; `UNIQUE(tenant_id, sku_code)` |
| 11 | `inventory_lots` | M03 | MOD-014 | `NOT NULL` | `id`, `tenant_id`, `item_id`, `item_name`, `lot_number`, `mfg_date`, `expiry_date`, `open_date`, `open_vial_days`, `open_expiry_date`, `qty_on_hand`, `unit_price`, `qc_status` (`PENDING_ACCEPTANCE\|ACCEPTED\|QUARANTINED`), `validation_dossier_id` | `STD-TENANT`; `unit_price` ẩn nếu thiếu `VIEW_INVENTORY_FINANCIAL`; `CHECK(qty_on_hand >= 0)` |
| 12 | `inv_stock_transactions` | M03 | MOD-014 | `NOT NULL` | `id`, `tenant_id`, `lot_id`, `tx_type` (`inv_tx_type`), `qty_delta`, `balance_after`, `unit_price_snapshot`, `ref_code`, `actor_id`, `reason`, `created_at` | **Bất biến:** `CREATE RULE inv_tx_no_update`, `CREATE RULE inv_tx_no_delete`, `REVOKE UPDATE, DELETE`; trigger cập nhật `inventory_lots.qty_on_hand` và chặn xuất âm / hết HSD / lô chưa `ACCEPTED` |
| 13 | `test_catalogs` | M04 | MOD-003-CAT | `NOT NULL` | `id`, `tenant_id`, `code`, `name`, `department`, `data_type` (`QUANT\|SEMI_QUANT\|QUAL`), `unit`, `tea_percent`, `ref_range_json`, `semi_quant_scale_json`, `is_active` | `STD-TENANT`; `UNIQUE(tenant_id, code)` |
| 14 | `qc_lots` | M04 | MOD-003-CAT | `NOT NULL` | `id`, `tenant_id`, `inventory_lot_id`, `lot_number`, `name`, `department`, `manufacturer`, `level` (`L1\|L2\|L3`), `closed_expiry_date`, `open_date`, `open_expiry_date`, `is_active`, `is_deleted`, `version` | `STD-TENANT`; liên kết tùy chọn `[Từ Kho]` tới `inventory_lots` |
| 15 | `iqc_chains` | M04 | MOD-003-CAT | `NOT NULL` | `id`, `tenant_id`, `equipment_id`, `test_id`, `qc_lot_id`, `level_no SMALLINT`, `method_name`, `is_active`, `is_deleted`, `version` | `STD-TENANT`; FK kép `(tenant_id, equipment_id/test_id/qc_lot_id)` |
| 16 | `iqc_control_limits` | M04 | MOD-003-CAT | `NOT NULL` | `id`, `tenant_id`, `chain_id`, `effective_from DATE`, `effective_to DATE`, `target_mean`, `target_sd`, `source_type`, `superseded_by_id`, `created_by`, `created_at` | `STD-TENANT`; mốc hiệu lực lịch sử bất biến sau khi có điểm `iqc_runs` gắn vào (trigger) |
| 17 | `iqc_westgard_configs` | M04 | MOD-003-CAT | `NOT NULL` | `id`, `tenant_id`, `chain_id UNIQUE`, `rules_json JSONB`, `across_level_enabled`, `reset_on_lot_change`, `auto_sigma_mode`, `updated_at` | `STD-TENANT` |
| 18 | `iqc_runs` | M05 | MOD-003 | `NOT NULL` | `id`, `tenant_id`, `equipment_id`, `test_id`, `qc_lot_id`, `chain_id`, `control_limit_id`, `level_no`, `value`, `qual_value`, `z_score`, `westgard_rules TEXT[]`, `status` (`PASS\|WARNING\|REJECT`), `is_excluded`, `exclude_reason`, `corrective_note`, `is_hard_locked`, `source`, `measured_at`, `month_locked_at`, `actor_id` | `STD-TENANT`; trigger chặn sửa/xóa điểm đã `month_locked_at IS NOT NULL` trừ khi có quy trình mở khóa ngược (`REOPEN_LOCKED_PERIOD`) |
| 19 | `iqc_violations` | M05 | MOD-003 | `NOT NULL` | `id`, `tenant_id`, `run_id`, `chain_id`, `rule_code` (12 luật + `7T`), `severity`, `scope` (`WITHIN_LEVEL\|ACROSS_LEVEL`), `resolved_at`, `capa_ticket_id` | `STD-TENANT`; `CHECK` danh sách 13 mã luật chuẩn |
| 20 | `iqc_schedules` | M05 | MOD-003 | `NOT NULL` | `id`, `tenant_id`, `equipment_id`, `chain_id`, `shift_rule`, `grace_minutes`, `hard_lock_enabled`, `hard_lock_active`, `emergency_unlocked_by`, `emergency_unlock_reason`, `emergency_unlocked_at` | `STD-TENANT`; mở khóa khẩn cấp yêu cầu cờ `EMERGENCY_UNLOCK_HARDLOCK` tại API + ghi `audit_logs` `is_high_risk = true` |
| 21 | `iqc_sigma_snapshots` | M05 | MOD-003 | `NOT NULL` | `id`, `tenant_id`, `chain_id`, `period_ym CHAR(7)`, `n_points`, `mean_val`, `sd_val`, `cv_pct`, `bias_pct`, `te_pct`, `sigma_val`, `cusum_json`, `approval_status` (`OPEN\|QA_CHECKED\|LOCKED`), `qa_checked_by`, `approved_by`, `locked_at` | `STD-TENANT`; `UNIQUE(tenant_id, chain_id, period_ym)` |
| 22 | `iqc_month_locks` | M05 | MOD-003 | `NOT NULL` | `id`, `tenant_id`, `department`, `period_ym CHAR(7)`, `status` (`OPEN\|LOCKED\|REOPENED`), `locked_by`, `locked_at`, `reopened_by`, `reopen_reason`, `integrity_hash CHAR(64)` | `STD-TENANT`; `UNIQUE(tenant_id, department, period_ym)` |
| 23 | `lis_driver_profiles` | M06 | MOD-013 | `NOT NULL` | `id`, `tenant_id`, `name`, `vendor`, `protocol` (`ASTM_1394\|HL7_V2\|RAW_ASCII`), `parsing_rules_json`, `hot_reload_version`, `updated_at` | `STD-TENANT`; ghi yêu cầu `MANAGE_LIS_BRIDGE_SANDBOX` / `LAB_ADMIN` |
| 24 | `lis_device_test_maps` | M06 | MOD-013 | `NOT NULL` | `id`, `tenant_id`, `equipment_id`, `lis_test_code`, `test_id`, `qc_sample_pattern`, `conversion_factor`, `is_active` | `STD-TENANT`; `UNIQUE(tenant_id, equipment_id, lis_test_code)` |
| 25 | `lis_device_messages` | M06 | MOD-013 | `NOT NULL` | `id`, `tenant_id`, `equipment_id`, `raw_payload`, `parse_status` (`PARSED\|UNMAPPED\|ERROR`), `unmapped_code`, `ingested_at`, `reprocessed_at` | `STD-TENANT`; **Zero-PII `CHECK`**: `raw_payload !~ '(\rP\||^P\||PID\|)'` |
| 26 | `edge_sync_states` | M06 | MOD-013 | `NOT NULL` | `id`, `tenant_id`, `device_name`, `public_key_ed25519`, `token_revoked_at`, `last_heartbeat_at`, `last_push_at`, `last_pull_watermark`, `pending_offline_count` | `STD-TENANT` |
| 27 | `eqa_programs` | M07 | MOD-011 | `NOT NULL` | `id`, `tenant_id`, `provider_name`, `program_name`, `department`, `stat_method`, `ocr_template_json`, `is_active` | `STD-TENANT` |
| 28 | `eqa_rounds` | M07 | MOD-011 | `NOT NULL` | `id`, `tenant_id`, `program_id`, `program_name`, `round_code`, `received_date`, `due_date`, `phase` (`PHASE_A_SUBMIT\|PHASE_B_EVAL\|LOCKED`), `results_json`, `review_form_json`, `qa_reviewed_by`, `approved_by`, `locked_at`, `integrity_hash` | `STD-TENANT`; trigger khóa cứng khi `phase = 'LOCKED'` (chỉ mở ngược qua `REOPEN_LOCKED_PERIOD`) |
| 29 | `eqa_results` | M07 | MOD-011 | `NOT NULL` | `id`, `tenant_id`, `round_id`, `test_id`, `lab_value`, `peer_mean`, `peer_sd`, `z_score`, `sdi`, `bias_pct`, `en_score`, `verdict`, `peer_tier` (`ALL_METHODS\|SAME_INSTRUMENT`) | `STD-TENANT`; trigger chặn sửa khi `eqa_rounds.phase = 'LOCKED'` |
| 30 | `capa_tickets` | M07 | MOD-012 | `NOT NULL` | `id`, `tenant_id`, `ticket_code`, `source_type` (7 nguồn), `source_ref_id`, `risk_level`, `status` (5 cột Kanban), `part_a_json`, `part_b_root_cause_json`, `effectiveness_status`, `followup_ticket_id`, `closed_at`, `integrity_hash` | `STD-TENANT`; `UNIQUE(tenant_id, ticket_code)`; trigger khóa bất biến khi `closed_at IS NOT NULL` |
| 31 | `capa_actions` | M07 | MOD-012 | `NOT NULL` | `id`, `tenant_id`, `capa_id`, `action_type` (`CORRECTION\|CORRECTIVE\|PREVENTIVE`), `description`, `assignee_id`, `due_date`, `completed_at` | `STD-TENANT`; trigger chặn sửa khi `capa_tickets.closed_at IS NOT NULL` |
| 32 | `validation_dossiers` | M08 | MOD-002 | `NOT NULL` | `id`, `tenant_id`, `dossier_code`, `target_type` (`METHOD\|REAGENT_LOT\|CONSUMABLE`), `equipment_id`, `test_id`, `inventory_lot_id`, `template_code`, `status` (`DRAFT\|REVIEW\|APPROVED\|REJECTED\|LOCKED`), `overall_verdict`, `integrity_hash CHAR(64)`, `approved_by`, `approved_at` | `STD-TENANT`; `UNIQUE(tenant_id, dossier_code)`; trigger khóa bất biến khi `status = 'LOCKED'`; duyệt cần cờ `APPROVE_VALIDATION_DOSSIER` |
| 33 | `validation_studies` | M08 | MOD-002 | `NOT NULL` | `id`, `tenant_id`, `dossier_id`, `protocol_code` (22 chuẩn + Plugin), `protocol_version`, `is_sample_data`, `input_payload JSONB`, `result_payload JSONB`, `cross_links_json JSONB`, `verdict` | `STD-TENANT`; trigger khóa bất biến khi hồ sơ cha `LOCKED`; chặn chốt hồ sơ cha nếu còn `is_sample_data = true` |
| 34 | `iso2429_cabinets` | M09 | MOD-004 | `NOT NULL` | `id`, `tenant_id`, `fiscal_year INT`, `lab_info_json`, `total_score`, `applied_max_score`, `achieved_level SMALLINT`, `status` (`OPEN\|LOCKED`), `integrity_hash CHAR(64)`, `locked_by`, `locked_at` | `STD-TENANT`; `UNIQUE(tenant_id, fiscal_year)`; trigger khóa bất biến khi `status = 'LOCKED'` |
| 35 | `iso2429_evaluations` | M09 | MOD-004 | `NOT NULL` | `id`, `tenant_id`, `cabinet_id`, `chapter_no SMALLINT` (1..12), `criterion_code`, `star_level` (`0\|1\|3`), `status` (`D\|MP\|K\|KAD`), `sub_items_json`, `score`, `comment`, `live_links_json` | `STD-TENANT`; API kiểm `scoped_permissions.iso2429_chapters` (Cấp 1 vs Cấp 2 chỉ xem); trigger khóa khi tủ cha `LOCKED` |
| 36 | `sop_documents` | M09 | `/documents` | `NOT NULL` | `id`, `tenant_id`, `doc_code`, `title`, `category` (`SOP\|FORM\|POLICY\|EXTERNAL`), `version`, `status` (`DRAFT\|PENDING\|ACTIVE\|OBSOLETE`), `effective_date`, `next_review_date`, `iso2429_criteria TEXT[]`, `s3_key`, `sha256 CHAR(64)`, `superseded_by_id`, `approved_by` | `STD-TENANT`; người xem Cấp 2 chỉ thấy `status = 'ACTIVE'` (cưỡng chế ở API + policy đọc phụ trợ); trigger `Obsolete Lock` chặn sửa bản `OBSOLETE` |
| 37 | `document_acknowledgements` | M09 | `/documents` & Tri thức | `NOT NULL` | `id`, `tenant_id`, `target_type` (`SOP\|REGULATION\|ARTICLE`), `target_id`, `user_id`, `acknowledged_at` | SELECT: cùng tenant; INSERT: `tenant_id = app.current_tenant_id() AND user_id = app.current_user_id()` *(cho phép cả `VIEWER` bấm `[Xác nhận đã đọc]`)!* |
| 38 | `alerts` | M10 | MOD-015 | `NOT NULL` | `id`, `tenant_id`, `source_module` (6 nguồn), `severity`, `is_non_dismissible`, `escalation_level SMALLINT`, `dedup_key`, `occurrence_count`, `payload_json`, `acknowledged_by`, `resolved_at` | `STD-TENANT`; trigger chặn đánh dấu `resolved_at` thủ công nếu `is_non_dismissible = true` mà chưa có cờ hệ thống |
| 39 | `calendar_events` | M10 | MOD-015 | `NOT NULL` | `id`, `tenant_id`, `title`, `event_type`, `source_module`, `source_ref_id`, `start_at`, `end_at`, `recurrence_rule`, `assignee_id`, `delegated_to_id`, `status` | `STD-TENANT` |
| 40 | `shift_handovers` | M10 | MOD-015 | `NOT NULL` | `id`, `tenant_id`, `department`, `shift_code`, `handover_date`, `from_user_id`, `to_user_id`, `hard_locked_snapshot_json`, `pending_items_json`, `notes`, `confirmed_at` | `STD-TENANT` |
| 41 | `saved_reports` | M10 | MOD-016 | `NOT NULL` | `id`, `tenant_id`, `report_type`, `period_label`, `params_json`, `schedule_cron`, `channels_json`, `s3_key`, `sha256 CHAR(64)`, `locked_at`, `created_by` | `STD-TENANT`; trigger chặn sửa/xóa khi `locked_at IS NOT NULL` |
| 42 | `knowledge_items` | M11 | MOD-005..010 *(+ Video MOD-002)* | `NULLABLE` | `id`, `tenant_id` *(NULL = Global)*, `module_code`, `title`, `slug`, `status` (`DRAFT\|PENDING\|PUBLISHED\|ARCHIVED`), `is_pinned`, `require_ack`, `content_json JSONB`, `created_by`, `published_at` + GIN index `pg_trgm`/`unaccent` | SELECT: `tenant_id IS NULL OR tenant_id = app.current_tenant_id()`; ghi bản Global: chỉ `app.is_super()`; ghi bản Nội bộ: `STD-TENANT` + kiểm `scoped_permissions.knowledge_mods` tại API |
| 43 | `knowledge_practice_logs` | M11 | MOD-005 / MOD-016 | `NOT NULL` | `id`, `tenant_id`, `user_id`, `module_code`, `item_id`, `score_pct`, `answers_json`, `completed_at` | SELECT: cùng tenant; INSERT: `tenant_id = app.current_tenant_id() AND user_id = app.current_user_id()`; cấm UPDATE/DELETE (lưu lịch sử CME) |

### 2.4. Cơ chế Bất biến `audit_logs` (`Hash Chain`) & `inv_stock_transactions`
```sql
-- Bất biến 3 lớp trên audit_logs (M02)
CREATE RULE audit_logs_no_update AS ON UPDATE TO public.audit_logs DO INSTEAD NOTHING;
CREATE RULE audit_logs_no_delete AS ON DELETE TO public.audit_logs DO INSTEAD NOTHING;
REVOKE UPDATE, DELETE ON public.audit_logs FROM vietqora_api, anon, authenticated;

-- Bất biến 3 lớp trên inv_stock_transactions (M03)
CREATE RULE inv_tx_no_update AS ON UPDATE TO public.inv_stock_transactions DO INSTEAD NOTHING;
CREATE RULE inv_tx_no_delete AS ON DELETE TO public.inv_stock_transactions DO INSTEAD NOTHING;
REVOKE UPDATE, DELETE ON public.inv_stock_transactions FROM vietqora_api, anon, authenticated;
```
- **Chống race condition cho `Hash Chain` (`vietqora-db::audit::append`):**
  1. Trong cùng transaction nghiệp vụ (`TenantTx`), gọi `SELECT pg_advisory_xact_lock(hashtext('audit:' || $tenant_id))`.
  2. Đọc `current_hash` của bản ghi `audit_logs` có `id` lớn nhất thuộc `tenant_id` (nếu chưa có bản ghi nào, `prev_hash = repeat('0', 64)`).
  3. Tính `current_hash = SHA256(prev_hash || '|' || timestamp_rfc3339_nano || '|' || actor_id || '|' || action || '|' || canonical_json(before_json) || '|' || canonical_json(after_json))` (dùng JSON chuẩn hóa sắp xếp khóa để kiểm chứng lại xác định 100%).
  4. `INSERT INTO audit_logs (...)`. Endpoint `POST /api/v1/audit-logs/verify-chain` quét tuần tự theo `id ASC` của tenant và đối chiếu lại toàn bộ chuỗi băm.

### 2.5. Kế hoạch Kiểm thử `pgTAP` (`supabase/tests/`)
| Tệp test `pgTAP` | Nội dung kiểm chứng bắt buộc |
| :--- | :--- |
| `01_rls_coverage.test.sql` | Khẳng định đủ đúng **43 bảng** `public`, 43/43 bật `ENABLE` + `FORCE RLS`, có policy cho `vietqora_api`, và `anon`/`authenticated` có `0` quyền truy cập trực tiếp. |
| `02_tenant_isolation.test.sql` | Tạo Lab A (`ACTIVE`), Lab B (`ACTIVE`), Lab C (`SUSPENDED`). Xác nhận Lab A đọc/ghi được dòng của A, thấy `0` dòng của B, không chèn/sửa được vào B; GUC rỗng trả `0` dòng; Lab C bị chặn ghi ngay ở DB. |
| `03_immutability_and_hash_chain.test.sql` | Xác nhận `UPDATE`/`DELETE` trên `audit_logs` và `inv_stock_transactions` trả `0` dòng bị ảnh hưởng (kể cả khi chạy dưới role cao hơn), và khóa bất biến trigger trên `capa_tickets`, `validation_dossiers`, `iso2429_cabinets`, `eqa_rounds` khi đã `LOCKED`. |
| `04_viewer_and_fefo_guards.test.sql` | Xác nhận `VIEWER` bị chặn `INSERT/UPDATE/DELETE` trên bảng nghiệp vụ nhưng vẫn được `INSERT` vào `document_acknowledgements` & `knowledge_practice_logs`; xác nhận `inv_stock_transactions` chặn xuất âm kho, xuất lô hết HSD và xuất lô `PENDING_ACCEPTANCE`/`QUARANTINED`. |
| `05_zero_pii_and_storage_prefix.test.sql` | Xác nhận `lis_device_messages` từ chối chuỗi chứa `\rP|` hoặc `PID|`; xác nhận `evidence_files` từ chối `s3_key` không bắt đầu bằng `tenant_id || '/'`. |

---

## MỤC 3 — LUỒNG KỸ THUẬT CHI TIẾT: SUPABASE AUTH HYBRID & SUPABASE STORAGE 2 BƯỚC

### 3.1. Luồng Supabase Auth Hybrid (`vietqora-api`)

```mermaid
sequenceDiagram
    autonumber
    actor User as Người dùng (Web SPA)
    participant API as vietqora-api (Axum)
    participant DB as Supabase PG (public.users / tenants)
    participant GoTrue as Supabase Auth (GoTrue / JWKS)

    User->>API: POST /api/v1/auth/login { identifier: Email | Mã NV, password, tenant_code? }
    API->>DB: Tra public.users (lower(email)=id OR upper(employee_code)=id) + tenants.status
    alt Đang bị khóa (locked_until > now())
        API->>DB: Ghi auth_sessions_log (LOCKOUT_1M / LOCKOUT_30M)
        API-->>User: 429 ACCOUNT_LOCKED { retry_after_seconds }
    else Chưa khóa
        API->>GoTrue: POST /auth/v1/token?grant_type=password { email: user.email, password }
        alt Mật khẩu SAI
            API->>DB: UPDATE users SET failed_login_attempts += 1, locked_until = (5→+1m, >=11→+30m)
            API->>DB: Ghi auth_sessions_log (LOGIN_FAIL)
            API-->>User: 401 INVALID_CREDENTIALS (hoặc 429 nếu vừa chạm mốc 5 / 11)
        else Mật khẩu ĐÚNG
            API->>DB: Reset failed_login_attempts = 0, locked_until = NULL, kiểm is_active & tenant.status
            alt Bật TOTP 2FA
                API-->>User: 200 { status: "MFA_REQUIRED", mfa_challenge_token (TTL 5p) }
                User->>API: POST /api/v1/auth/2fa/verify { mfa_challenge_token, totp_code }
            end
            API->>DB: Ghi auth_sessions_log (LOGIN_OK)
            API-->>User: 200 + Set-Cookie (HttpOnly; Secure; SameSite=Strict) + { access_token, user, tenant, flags, scoped_permissions }
        end
    end
```

#### Chi tiết 4 Cơ chế Nghiệp vụ Bổ sung trong `vietqora-api`
1. **Đăng nhập kép (Email hoặc Mã NV) & Chống lộ thông tin:**
   - Nếu `identifier` chứa `@`: tra theo `lower(email)`. Nếu không chứa `@`: tra theo `upper(employee_code)` (kèm `tenant_code` tùy chọn nếu trùng mã NV giữa 2 Lab; nếu trùng mà chưa nhập `tenant_code`, trả `400 TENANT_CODE_REQUIRED` không lộ mật khẩu đúng/sai).
   - Mọi lỗi sai tài khoản/mật khẩu ở lần `1–4` trả cùng một thông điệp chung `401 INVALID_CREDENTIALS`.
   - Quy tắc khóa 2 tầng trên `public.users`:
     - `failed_login_attempts == 5` → `locked_until = now() + interval '1 minute'` (`00:59`), ghi `LOCKOUT_1M`.
     - `failed_login_attempts >= 11` → `locked_until = now() + interval '30 minutes'` (`29:59`), ghi `LOCKOUT_30M`.
   - Mọi request đã xác thực đều qua middleware xác minh chữ ký JWT bằng **Supabase JWKS** (`SUPABASE_JWKS_URL`, cache trong bộ nhớ + tự làm mới khi gặp `kid` lạ), sau đó tải `TenantContext` gồm `(user_id, tenant_id, role, permission_flags, scoped_permissions, lab_status, is_active, super_session_id)`.
   - Nếu `users.is_active = false` (nhân sự nghỉ việc bị Soft Lock): thu hồi tức thời mọi request bằng `401 ACCOUNT_DISABLED` mà không cần chờ JWT hết hạn.
   - Nếu `tenants.status != 'ACTIVE'` (`PENDING` / `REJECTED` / `SUSPENDED`): chỉ cho phép gọi `GET /api/v1/me` và `GET /api/v1/lab-status`; mọi route nghiệp vụ trả `403 LAB_NOT_ACTIVE`.

2. **Auto-Lock 30 phút (`1.800s`):**
   - Frontend (`AuthProvider`) gắn bộ theo dõi tương tác (`pointerdown`, `keydown`, `scroll`, `visibilitychange`) + mốc `lastActivityAt` đồng bộ giữa các tab qua `BroadcastChannel`.
   - Ở giây `1.790` (10 giây cuối): hiện toast đếm ngược cảnh báo. Ở giây `1.800` (hoặc bấm nút `[Khóa màn hình ngay]` trên Header): bật lớp phủ **Lock Overlay** làm mờ toàn bộ trang mà **không unmount React tree** (giữ nguyên 100% dữ liệu đang nhập dở trên form/Right Drawer) và gọi `POST /api/v1/auth/lock` đánh dấu phiên đã khóa trên server (chặn gọi API nghiệp vụ cho tới khi mở khóa).
   - Mở khóa: `POST /api/v1/auth/unlock { password }` xác thực lại qua Supabase GoTrue, ghi `auth_sessions_log (UNLOCK)` và gỡ lớp phủ; hỗ trợ nút `[Đổi tài khoản / KTV ca sau]` để xóa sạch state và chuyển về `/login`.

3. **TOTP 2FA (`RFC 6238`):**
   - `POST /api/v1/auth/2fa/setup` sinh secret ngẫu nhiên 160-bit, mã hóa bằng `AES-256-GCM` (khóa lấy từ biến môi trường `TOTP_ENC_KEY`) lưu vào `users.totp_secret_enc` (trạng thái chưa kích hoạt) và trả `otpauth://` URI.
   - `POST /api/v1/auth/2fa/verify` xác thực mã 6 số (±1 bước 30s) để kích hoạt hoặc hoàn tất bước đăng nhập khi `MFA_REQUIRED`.

4. **`Super Lab Switcher` (`ACC-001`):**
   - Sau đăng nhập, `SUPER_ADMIN` vào `/super/labs` (quản lý thương mại, duyệt/từ chối/tạm ngưng Lab, hạn mức `Max Labs`).
   - Khi chọn một Lab: gọi `POST /api/v1/super/switch-lab { target_tenant_id, reason }` → API chèn bản ghi vào `super_lab_sessions`, trả `super_session_id` (đính vào header `X-Super-Session-Id` hoặc cookie phiên).
   - Trong mọi request kế tiếp, middleware xác minh `super_session_id` còn hiệu lực (`ended_at IS NULL`) thuộc chính `super_user_id`, nạp `ctx.tenant_id = target_tenant_id`, đặt `actor_is_super = true` cho `audit_logs`, và UI ghim thanh **`Super Context Banner`** màu tím đậm (`#6D28D9`, `32px`) ở trên cùng.
   - Khi thoát Lab: `POST /api/v1/super/exit-lab` cập nhật `super_lab_sessions.ended_at = now()`.

### 3.2. Luồng Supabase Storage S3-Compatible 2 Bước (`presign` → `commit` `SHA-256`)

```mermaid
sequenceDiagram
    autonumber
    actor User as Client (Web SPA)
    participant API as vietqora-api
    participant STR as vietqora-storage
    participant DB as PostgreSQL (evidence_files)
    participant S3 as Supabase Storage (S3 Endpoint)

    User->>API: 1. POST /api/v1/files/presign { owner_module, owner_id, slot_code, file_name, mime_type, file_size_bytes, client_sha256 }
    API->>API: Kiểm quyền 2 lớp (chặn 403 VIEWER/Cấp 2 + scoped_permissions + whitelist MIME + quota)
    API->>DB: INSERT evidence_files (status='PENDING_UPLOAD', s3_key='{tenant_id}/{module}/{owner_id}/{uuid}_{safe_name}')
    API->>STR: Ký Presigned PUT URL (TTL 300s, Content-Type cố định, max Content-Length)
    API-->>User: 200 { file_id, upload_url, s3_key, expires_in: 300 }
    User->>S3: 2. HTTP PUT upload_url (Binary payload trực tiếp lên S3_ENDPOINT)
    S3-->>User: 200 OK
    User->>API: 3. POST /api/v1/files/commit { file_id }
    API->>DB: SELECT evidence_files WHERE id=file_id AND tenant_id=ctx.tenant_id AND status='PENDING_UPLOAD'
    API->>STR: HeadObject + đọc stream tính SHA-256 thực tế trên S3
    alt Object không tồn tại / sai dung lượng / sai SHA-256
        API->>STR: DeleteObject(s3_key)
        API-->>User: 422 FILE_INTEGRITY_MISMATCH
    else Khớp SHA-256 100%
        API->>DB: UPDATE evidence_files SET status='COMMITTED', sha256=verified_sha256 + ghi audit_logs
        API-->>User: 200 { file_id, sha256, status: "COMMITTED" }
    end
```

- **Quy tắc bảo mật tệp bắt buộc:**
  - Bucket duy nhất `vietqora-vault` cấu hình **Private** (không public URL). Mọi lượt tải xuống đều qua `GET /api/v1/files/{id}/download-url` sinh Presigned GET URL ngắn hạn (TTL `120s`) sau khi kiểm `TenantTx` RLS + quyền đọc (đối với `/documents`, người xem Cấp 2 chỉ tải được bản `ACTIVE`).
  - Prefix khóa cứng `{tenant_id}/{owner_module}/{owner_id}/{file_id}_{sanitized_name}` có `CHECK` ở DB chống Path Traversal (`..`, `\`, ký tự điều khiển).
  - Bảng whitelist MIME chuẩn: `application/pdf`, `application/vnd.openxmlformats-officedocument.*`, `image/png`, `image/jpeg`, `image/webp`, `model/gltf-binary` (chỉ `MOD-007`), `text/csv`. Cấm tuyệt đối `.html`, `.svg` thực thi, `.exe`, `.js`.

---

## MỤC 4 — BẢN ĐỒ TÁI SỬ DỤNG & ÁNH XẠ (PORT) TÀI SẢN TỪ MỐC `v2.1-step8.1`

Mốc `v2.1-step8.1` đã xây dựng và kiểm thử thành công nhiều khối cốt lõi chất lượng cao. Không viết lại từ đầu các tài sản này; tiến hành **tái sử dụng và ánh xạ có kiểm soát** theo bảng sau:

### 4.1. Động cơ Toán học (`crates/calc-engine/` → `crates/vietqora-calc-engine/`)
- **Hiện trạng mốc `v2.1-step8.1`:** Đã cài đặt sạch `#![forbid(unsafe_code)]`, `IEEE 754 f64`, 0 I/O với **12 module IQC** (`limits`, `sdi`, `westgard`, `westgard_ext`, `descriptive`, `bias`, `total_error`, `sigma`, `sigma_rules`, `sigma_selection`, `cusum`, `charts`) + `rounding` + `error` và **`tests/iqc_test_vectors.rs` (28 hàm test** bao phủ `CALC-001..008`, `CALC-023..026`).
- **Kế hoạch port & mở rộng:**
  - **Bước 1.1:** Đổi đường dẫn thư mục sang `crates/vietqora-calc-engine/`, giữ nguyên 100% logic & toàn bộ 28 hàm test IQC (không thay đổi 1 dòng toán học đã xanh).
  - **Giai đoạn 3 (Bước 3.1 & 3.3):** Bổ sung module `eqa/` (`CALC-027..028`: Z-score/SDI, `%Bias`, $E_n$) và kiến trúc Plugin **`protocol_registry/`** với trait `ValidationProtocol` cho trọn bộ **22 phương pháp `MOD-002`** (Nhóm A: 8 chuẩn lõi `CALC-009..022`; Nhóm B: 8 mở rộng; Nhóm C: 6 sinh phẩm & hóa chất).
  - **Giai đoạn 5 (Bước 5.1):** Bổ sung module `iso2429/` (bộ chấm điểm 169 tiêu chí / 226 tiểu mục / 268 điểm / xếp 6 mức khớp `công cụ chấm điểm 2429.xlsx`).

### 4.2. Kiểu Dùng chung & Tầng Bảo mật (`crates/shared/` + `crates/api/src/auth/`)
| Tệp hiện có (`v2.1-step8.1`) | Đích `v3.0-RS` | Hành động ánh xạ |
| :--- | :--- | :--- |
| `crates/shared/src/error.rs`, `response.rs`, `westgard.rs` | `crates/vietqora-domain/src/` | Tái sử dụng 95%; bổ sung mã lỗi mới (`ACCOUNT_LOCKED`, `MFA_REQUIRED`, `FILE_INTEGRITY_MISMATCH`, `HARD_LOCK_ACTIVE`, `SAMPLE_DATA_LOCK_BLOCKED`). |
| `crates/shared/src/roles.rs`, `tenant.rs`, `sources.rs` | `crates/vietqora-domain/src/` | Nâng cấp `RoleCode` (`SUPER_ADMIN`, `LAB_ADMIN`, `TRUONG_KHOA`, `QA`, `LAB_STAFF`, `VIEWER`), bổ sung enum `PermissionFlag` (7 cờ) + struct `ScopedPermissions` + `ZeroPii` Newtype + `LabStatus` Type-State. |
| `crates/api/src/auth/tenant_tx.rs` | `crates/vietqora-db/src/tenant_tx.rs` | Giữ nguyên mẫu `begin_with_tenant` (`SET LOCAL ROLE vietqora_api` + `set_config`), bổ sung `app.is_viewer` và hàm `append_audit_log` nối chuỗi `SHA-256 Hash Chain`. |
| `crates/api/src/auth/jwks.rs`, `middleware.rs`, `rbac.rs` | `crates/vietqora-api/src/auth/` | Tái sử dụng `JwksCache` (dùng `ring`, không cần crate ngoài); nâng cấp `middleware.rs` kiểm tra `is_active`, Auto-Lock state, `Super Lab Switcher`; nâng cấp `rbac.rs` thành kiểm tra 2 lớp (`require_flag`, `require_scope`, chặn `VIEWER`). |

### 4.3. Ánh xạ Backend `MOD-003` (`crates/api/src/routes/mod003_iqc.rs` — 2.121 dòng, 19 endpoints)
| Bảng/Cột `v2.1-step8.1` | Bảng/Cột `v3.0-RS` tương ứng | Ghi chú ánh xạ ở Giai đoạn 2 (Bước 2.2–2.3) |
| :--- | :--- | :--- |
| `iqc_analytes` | `test_catalogs` | Hợp nhất thành Danh mục Xét nghiệm (thêm `data_type`: `QUANT`/`SEMI_QUANT`/`QUAL`, `tea_percent`, `ref_range_json`). |
| `iqc_instruments` | `equipment` | Dùng chung bảng thiết bị của `MOD-014` (`group_type`, `protocol`, `connection_config`). |
| `iqc_methods` + `iqc_qc_materials` | Cột `method_name` trên `iqc_chains` + `inventory_items (is_iqc_material = true)` | Giảm trùng lặp danh mục; `qc_lots` liên kết tùy chọn `inventory_lot_id` (`[Từ Kho]`). |
| `iqc_qc_lots` | `qc_lots` | Giữ nguyên `closed_expiry_date`, `open_date`, `open_expiry_date`, bổ sung `level` (`L1/L2/L3`) và `department`. |
| `iqc_chains`, `iqc_control_limits`, `iqc_westgard_configs` | Giữ nguyên tên bảng (`iqc_chains`, `iqc_control_limits`, `iqc_westgard_configs`) | Cập nhật FK sang `equipment(id)`, `test_catalogs(id)`, `qc_lots(id)`. |
| `iqc_runs` + `iqc_measurements` | Hợp nhất vào **`iqc_runs`** | Giữ đầy đủ cột `chain_id`, `control_limit_id`, `z_score`, `westgard_rules`, `is_excluded`, `corrective_note`, `is_hard_locked`, `month_locked_at`. |
| `iqc_violations` | Giữ nguyên `iqc_violations` | Đổi `measurement_id` → `run_id`, `capa_incident_id` → `capa_ticket_id`. |
| `capa_incidents` | `capa_tickets` | Ánh xạ API `POST /api/v1/iqc/violations/{id}/capa` sang bảng `capa_tickets`. |

- **Tái cấu trúc cấu trúc code:** Tách `mod003_iqc.rs` (2.121 dòng) thành repository trong `vietqora-db/src/repo/{catalogs,iqc}.rs` và 2 router gọn nhẹ trong `vietqora-api/src/routes/{catalogs,iqc}.rs` (`MOD-003-CAT` & `MOD-003`).

### 4.4. Ánh xạ Frontend (`web/src/` — React 19 + Code-Splitting)
| Tài sản hiện có (`v2.1-step8.1`) | Hướng nâng cấp lên `v3.0-RS` (`Clinical Compact`) |
| :--- | :--- |
| `web/src/App.tsx` (đã có `React.lazy` + `Suspense`) | Giữ nguyên cơ chế code-splitting; mở rộng toàn bộ 19 route chuẩn tiếng Anh (`/login`, `/register-lab`, `/lab-status`, `/super/labs`, `/dashboard`, `/catalogs`, `/iqc`, `/eqa`, `/validation`, `/capa`, `/iso-2429`, `/documents`, `/equipment-inventory`, `/lis-bridge`, `/calendar`, `/reports`, `/system-admin`, `/audit-logs`, `/slides`..`/articles`). |
| `web/src/components/charts/LeveyJenningsChart.tsx` | Giữ nguyên lõi ECharts; bổ sung vẽ điểm bị loại dạng tam giác rỗng có gạch chéo (`/!\`), mốc thay đổi `CLSI C24`, Step Chart cho bán định lượng/định tính và chế độ so sánh đa máy. |
| `web/src/pages/IqcPage.tsx` + `components/iqc/*` | Tách thành 2 trang `/catalogs` (Master–Detail 32%/68%) và `/iqc` (4 Tab: Nhập liệu 1–3 mức, L-J & Xử lý lỗi, Six Sigma/CUSUM/Youden/OPSpecs/Chốt sổ tháng, Lịch & Hard-Lock); chuyển `QuickCreateModal.tsx` thành **Right Drawer (`480px`/`720px`)** và bật `tabular-nums`. |
| `web/src/layouts/AppShell.tsx` & `contexts/auth-context.tsx` | Nâng cấp Sidebar thành Accordion 6 nhóm chuẩn `MOD-001`; thêm Header (`Lab Switcher`, `Ctrl+K`, sóng LIS, Chuông Cảnh báo 6 nguồn SSE, `Bàn giao Ca`, `Khóa màn hình ngay`); bổ sung `Super Context Banner` tím đậm `32px` và lớp phủ **Auto-Lock 30 phút**. |

---

## MỤC 5 — LỘ TRÌNH 5 GIAI ĐOẠN CHIA NHỎ TỪNG BƯỚC & CỔNG NGHIỆM THU

> **Quy tắc vận hành:** Mỗi bước nhỏ (`1.1`, `1.2`, …) kết thúc bằng một bộ lệnh kiểm chứng thực tế + báo cáo ngắn gọn để chủ dự án duyệt trước khi chuyển sang bước kế tiếp.

### GIAI ĐOẠN 1 — Nền móng, Bảo mật, Supabase Hybrid & Khung Ứng dụng *(Tuần 1–3)*

| Bước | Nội dung triển khai | Tầng AI | Cổng nghiệm thu (Definition of Done) |
| :--- | :--- | :--- | :--- |
| **1.1** | **Tái cấu trúc Cargo Workspace 5 crate Giai đoạn 1:** Tạo `vietqora-domain`, `vietqora-db`, `vietqora-storage` (khung), đổi `crates/calc-engine` → `crates/vietqora-calc-engine` (giữ 100% 28 test IQC), đổi `crates/api` → `crates/vietqora-api` (bật `GET /health` + khung router). | Tầng 3 (Claude) | `cargo check --workspace && cargo test --workspace` xanh 100% (bao gồm 28/28 test IQC); `cargo clippy --workspace -- -D warnings` sạch `0` cảnh báo. |
| **1.2** | **Viết lại sạch 13 file Migration (`M00`–`M12`, đúng 43 bảng) + 5 file `pgTAP` + `seed.sql` không PII:** Triển khai đầy đủ 43 bảng, `ENABLE+FORCE RLS`, `CREATE RULE` bất biến (`audit_logs`, `inv_stock_transactions`), trigger FEFO/Lock, kiểm chứng `Zero-PII` & prefix S3. | Tầng 3 (Claude) | `npx supabase db reset` chạy sạch từ đầu `0` lỗi; `M12` pass khẳng định đủ 43 bảng có RLS; 5/5 bộ test `pgTAP` đạt 100%. |
| **1.3** | **Supabase Auth Hybrid & Phân quyền 2 lớp (`Trang 00` + `MOD-017` API):** `POST /auth/login` (Email/Mã NV, khóa 5 lần/1p & 11 lần/30p), `POST /auth/lock`, `POST /auth/unlock`, `POST /auth/2fa/{setup,verify}`, `POST /labs/register`, `/super/labs` (duyệt/từ chối/tạm ngưng/gói), `POST /super/switch-lab`, `/system-admin/users` (6 vai trò + 7 `permission_flags` + `scoped_permissions` + Soft Lock). | Tầng 3 (Claude) | Integration test `auth_hybrid.rs` xanh: đăng nhập kép, khóa 5/11 lần kể cả đổi Email↔Mã NV, Soft Lock thu hồi tức thời, `VIEWER` bị `403`, `LAB-01/03/05` bị `403`. |
| **1.4** | **Supabase Storage 2 bước (`vietqora-storage`) & `Audit Hash Chain` (`MOD-018` API):** Triển khai `POST /files/presign`, `POST /files/commit` (tự xác thực `SHA-256` trên S3), `GET /files/{id}/download-url`; triển khai `vietqora-db::audit::append` (advisory lock) + `GET /audit-logs` + `POST /audit-logs/verify-chain`. | Tầng 3 (Claude) | Integration test xanh: upload 2 bước khớp `SHA-256`, giả mạo `SHA-256` trả `422`, `VIEWER` bị `403` ở `presign`; ghi đồng thời 20 bản ghi `audit_logs` nối chuỗi `verify-chain = VALID` 100%. |
| **1.5** | **Frontend Nền `Clinical Compact` (`Trang 00`, `App Shell`, `MOD-017`, `MOD-018`):** Dựng `RightDrawer` (`480px`/`720px`), `AppShell` (Drawer 6 nhóm + Header + `Super Context Banner`), `LoginPage` (Email/Mã NV + đồng hồ khóa), `AutoLockOverlay` (30p giữ form state), `/register-lab`, `/lab-status`, `/super/labs`, `/system-admin` (4 Tab), `/audit-logs` (JSON Diff + Verify Chain). | Tầng 3 (khung & Auth) + Tầng 2 `agy` (bảng/Drawer) | `npm --prefix web run build` sạch; Playwright E2E kiểm chứng đăng nhập, khóa 5 lần, Auto-Lock giữ form, Super chuyển Lab, Verify Audit Chain với `0` lỗi Console & `0` lỗi 4xx/5xx ngoài dự kiến. |

### GIAI ĐOẠN 2 — Vận hành Lõi: Thiết bị, Kho FEFO, Danh mục, IQC & Cầu nối LIS *(Tuần 4–7)*

| Bước | Nội dung triển khai | Tầng AI | Cổng nghiệm thu (Definition of Done) |
| :--- | :--- | :--- | :--- |
| **2.1** | **`MOD-014` Thiết bị LIS & Kho Vật tư Hóa chất FEFO:** API + UI Tab 1 (4 nhóm thiết bị, Nhật ký BT/HC/Sửa chữa tính `Downtime`) & Tab 2 (5 sub-tab FEFO, chặn xuất âm/hết HSD/`PENDING_ACCEPTANCE`, ẩn đơn giá khi thiếu cờ `VIEW_INVENTORY_FINANCIAL`). | Tầng 3 (FEFO/Flag) + Tầng 2 `agy` (CRUD & Drawer) | Test API + Playwright xanh: ẩn tiền với `LAB_STAFF`, chặn xuất lô chưa nghiệm thu, nút `[Đẩy sang Danh mục LOT]` hoạt động end-to-end. |
| **2.2** | **Port `MOD-003-CAT` (`/catalogs`) từ `v2.1-step8.1`:** Ánh xạ `mod003_iqc.rs` sang `test_catalogs`, `qc_lots`, `iqc_chains`, `iqc_control_limits`, `iqc_westgard_configs`; bổ sung Bán định lượng (`Semi-Quant`), Định tính (`Qual`), `Clone Lô`, `Inline Quick Edit`, lịch sử mốc `CLSI C24` và `Mapping LIS` (`Unmapped Inbox`). | Tầng 3 (repo/schema) + Tầng 2 `agy` (UI Master–Detail) | `cargo test --workspace` + `npm --prefix web run build` xanh; UI Master–Detail 32%/68% hiển thị đủ 3 kiểu dữ liệu và `tabular-nums`. |
| **2.3** | **Port & Nâng cấp `MOD-003` (`/iqc`) 4 Tab + `Hard-Lock`:** Nhập liệu 1–3 mức (tay/Excel/LIS), L-J & Step Chart (`LeveyJenningsChart` nâng cấp + tam giác rỗng `/!\`), So sánh đa máy, Six Sigma/CUSUM/Youden/OPSpecs, Ký duyệt chốt sổ tháng 3 bước, `Hard-Lock` & Mở khóa khẩn cấp (`EMERGENCY_UNLOCK_HARDLOCK`). | Tầng 3 (Hard-Lock/Lock) + Tầng 2 `agy` (Tab UI) | Toàn bộ test Westgard/Sigma khớp `1e-9`; test mở khóa khẩn cấp ghi `audit_logs` đỏ; Playwright kiểm chứng 4 Tab `0` lỗi Console. |
| **2.4** | **Khởi tạo `vietqora-reports`:** Xuất Sổ Nội kiểm tháng Excel (`rust_xlsxwriter` nhúng đồ thị) + PDF (`typst` chân trang SOP động) + 7 Biểu mẫu Kiểm kê Kho BYT (`.xlsx`/`.pdf` 4 cấp ký) kèm `SHA-256`. | Tầng 3 (Claude) | Unit & snapshot test sinh file `.xlsx`/`.pdf` hợp lệ, không lỗi font tiếng Việt có dấu, có mã băm `SHA-256`. |
| **2.5** | **Khởi tạo `vietqora-edge-bridge` & `vietqora-lis-sim` (`MOD-013`):** Static binary đọc TCP/COM/File, parser `nom`/`winnow` (`ASTM`/`HL7`/`ASCII`) cắt sạch 100% PII, hộp đen `SQLite WAL`, ký `Ed25519 Device Token`, `POST /lis/ingest`, `Auto-Reprocess` bản tin `UNMAPPED`, UI `/lis-bridge` 3 Tab + Sandbox (`LAB_ADMIN`). | Tầng 3 (Edge/Parser/Ed25519) + Tầng 2 `agy` (UI 3 Tab) | Chạy `vietqora-lis-sim` bắn khung tin có PII → `vietqora-edge-bridge` lọc sạch 100% PII → đẩy `vietqora-api` → tạo `iqc_runs` & đánh giá Westgard `< 2s`; rút mạng vẫn lưu `SQLite WAL` không mất bản tin. |

### GIAI ĐOẠN 3 — Ngoại kiểm EQA, SKPH/CAPA & 22 Chuẩn XNGTSD Plugin *(Tuần 8–12)*

| Bước | Nội dung triển khai | Tầng AI | Cổng nghiệm thu (Definition of Done) |
| :--- | :--- | :--- | :--- |
| **3.1** | **`MOD-011` Ngoại kiểm EQA (`ISO 13528` & `XN.QTQL.016-BM.01`):** Cài `CALC-027..028` (`Z-score/SDI`, `%Bias`, $E_n$) trong `vietqora-calc-engine`; API + UI 4 Tab (2 giai đoạn A/B, 2 tầng Peer Group, 4 vị trí tệp, 4 biểu đồ ECharts, xuất PDF `XN.QTQL.016-BM.01` & `.zip` khóa cứng). | Tầng 3 (`calc` + PDF) + Tầng 2 `agy` (CRUD & 4 Tab) | Test vector `TV-027/028` xanh 100%; luồng tạo nhanh SKPH từ chỉ tiêu `FAIL` và khóa đợt bất biến đạt 100%. |
| **3.2** | **`MOD-012` Sự cố & SKPH/CAPA (`XN.QTQL.025-BM.01`):** API + UI 2 chế độ (Bảng tổng hợp & Kanban 5 cột), 7 nguồn tiếp nhận, công cụ `5-Why` + `Xương cá 5M`, 5 vị trí bằng chứng (tùy chọn tệp — không chặn chuyển bước), xuất PDF chuẩn 2 trang + `.zip` 5 thư mục, khóa `SHA-256`. | Tầng 3 (Lock/PDF) + Tầng 2 `agy` (Kanban & Form) | Test chuyển 5 cột không cần tệp vẫn qua; đóng phiếu tự khóa cứng `capa_tickets`/`capa_actions`/`evidence_files`; xuất `.zip` đúng 5 thư mục. |
| **3.3** | **`MOD-002` Kiến trúc Plugin `ProtocolRegistry` & Nhóm A (8 chuẩn lõi):** Cài `ProtocolRegistry` + **8 chuẩn Nhóm A** (`CALC-009..022`: EP15-A3, MU ISO/TS 20914, EP06 WLS, EP28, EP17, EP12, EP09 Passing-Bablok/Deming/Bland-Altman, EP26/EP31) trong `vietqora-calc-engine` + Khung 9 Khối chuẩn trên `/validation` + kéo tự động `u_Rw` (IQC) & `u_bias` (EQA). | Tầng 3 (`calc-engine` TDD + Khung 9 Khối) | Toàn bộ test vector `TV-009..022` xanh 100%; dữ liệu ví dụ (`is_sample_data = true`) khóa cứng nút `[Chốt hồ sơ]` cả UI lẫn API `422`. |
| **3.4** | **`MOD-002` Nhóm B (8 mở rộng) & Nhóm C (6 sinh phẩm/HC) + Liên thông Kho FEFO:** Nạp 14 Plugin còn lại (`09..22`: EP05, EP07/EP37, EP10, Carry-over, EP21, EP24 ROC, EP34, EP35/EP25, EP26-A HC, EP12 Test nhanh, EP25-A mở nắp, ISO 11133, CLSI M100, MM03 PCR), 7 mẫu hồ sơ chuẩn, chốt `ĐẠT` tự mở khóa `inventory_lots` sang `ACCEPTED`, `KHÔNG ĐẠT` tự `QUARANTINED` + mở `SKPH`. | Tầng 3 (Plugin toán học + Transaction liên thông) + Tầng 2 `agy` (UI Plugin) | Đủ 22/22 Plugin có test vector xanh; E2E kiểm chứng vòng khép kín Kho `PENDING_ACCEPTANCE` ↔ `MOD-002` ↔ Mở khóa/Cách ly Kho & mở `SKPH`. |

### GIAI ĐOẠN 4 — Điều phối, Cảnh báo 6 Nguồn, BI & Kho Tri thức *(Tuần 13–16)*

| Bước | Nội dung triển khai | Tầng AI | Cổng nghiệm thu (Definition of Done) |
| :--- | :--- | :--- | :--- |
| **4.1** | **Khởi tạo `vietqora-worker` & `MOD-015` (`/calendar` + SSE):** Cron quét 6 nguồn cảnh báo, Deduplication, Leo thang 3 tầng, `Quiet Hours`, `07:30 Daily Digest`, kênh `Email/Zalo OA/Telegram`, đẩy SSE `GET /api/v1/events/stream`, Sổ Bàn giao Ca (`shift_handovers`), Lịch đa chế độ + Gantt 12 tháng + `.ics` + Ủy quyền nghỉ phép. | Tầng 3 (`worker` + SSE) + Tầng 2 `agy` (UI 4 Tab) | Cảnh báo `Hard-Lock`/Quá hạn chặn tắt tay; SSE cập nhật Chuông Header `< 1s`; test leo thang 3 tầng & Quiet Hours xanh. |
| **4.2** | **`MOD-001` (`/dashboard`) Hoàn chỉnh & `MOD-016` (`/reports` BI):** Tối ưu `GET /dashboard/summary` bằng `tokio::try_join!` (`< 150ms`), Role-Adaptive 6 KPI; dựng Kho Báo cáo BI phủ 18 MOD (5 cụm), **Gói Xem xét Lãnh đạo** (`Management Review Pack` 1 chạm), đối sánh Đa Lab (`SUPER_ADMIN`), lịch gửi định kỳ & cờ `EXPORT_RAW_BI_DATA`. | Tầng 3 (Query tối ưu + BI Pack) + Tầng 2 `agy` (ECharts) | Benchmark `GET /dashboard/summary < 150ms`, RAM `vietqora-api < 150MB`; xuất PDF/Excel BI & Management Review Pack không lỗi font. |
| **4.3** | **Nhóm Thư viện & Tri thức (`MOD-005`–`MOD-010`):** Dựng 2 khu vực *Knowledge Portal* (tìm tiếng Việt không dấu `< 100ms`, zoom tiêu bản + Tự luyện chấm điểm `MOD-005`, viewer WebGL `Three.js` `.glb/.gltf` `MOD-007`, Xác nhận đã đọc `MOD-008`/`010`) và *Content Studio* (khóa 2 lớp cho `LAB_ADMIN` & nhân sự có `scoped_permissions.knowledge_mods`), đẩy thống kê đào tạo CME về Cụm 5 `MOD-016`. | Tầng 3 (Scoped Guard + FTS) + Tầng 2 `agy` (6 trang & Studio) | Tìm kiếm không dấu `< 100ms`; `VIEWER` không thấy & bị `403` trên `/studio/knowledge/*`; hoàn thành tự luyện ghi `knowledge_practice_logs` đổ về BI. |

### GIAI ĐOẠN 5 — Tủ Hồ sơ 2429-BYT 12 Ngăn, Quản lý SOP & Go-Live *(Tuần 17–20)*

| Bước | Nội dung triển khai | Tầng AI | Cổng nghiệm thu (Definition of Done) |
| :--- | :--- | :--- | :--- |
| **5.1** | **`MOD-004` (`/iso-2429`) — Tủ Hồ sơ 2429-BYT theo Năm (12 Ngăn):** Cài bộ chấm điểm chuẩn 169 tiêu chí / 226 tiểu mục / 268 điểm / 15 `1*` / 18 `3*` / 6 mức chất lượng trong `vietqora-calc-engine`; bằng chứng sống tự động lọc theo `fiscal_year` từ 17 phân hệ; phân quyền 2 cấp (`scoped_permissions.iso2429_chapters`) + chế độ Đoàn Kiểm tra (`Inspector View`). | Tầng 3 (`Scorer` + Scoped Guard) + Tầng 2 `agy` (12 Ngăn Split-View) | 100% test case khớp bảng tính gốc `công cụ chấm điểm 2429.xlsx`; Cấp 2 bị khóa chỉ đọc 2 lớp. |
| **5.2** | **Import/Export 2429-BYT & `/documents` (Quản lý SOP & Biểu mẫu):** Xuất **Excel 16 sheet** + Import ngược Excel 2429 cũ + PDF Tổng kết + `.zip` 12 thư mục; dựng `/documents` 4 Tab, đồng bộ 2 chiều với `MOD-004`, **`Obsolete Lock`** (đóng dấu chìm đỏ `HẾT HIỆU LỰC` bản cũ), `Controlled Copy Watermark`, `[Xác nhận đã đọc]` & Bảng ký nhận phân phối. | Tầng 3 (Excel 16 sheet + Obsolete Lock) + Tầng 2 `agy` (UI 4 Tab) | Round-trip Export → Import Excel 16 sheet giữ nguyên 100% điểm & tiểu mục; người xem Cấp 2 chỉ thấy bản `ACTIVE` và bị `403` khi cố tải bản `OBSOLETE`. |
| **5.3** | **Sao lưu Tự động, Restore Drill 5 chiều & Kiểm toán An ninh Toàn diện:** Hoàn thiện job backup đêm 02:00 trong `vietqora-worker` (`pg_dump` + S3 mã hóa `AES-256-GCM` + `SHA-256`), thực hiện **Restore Drill 5 chiều** (DB, S3, RLS, Hash Chain, Auth), chạy `cargo audit`, `cargo deny`, Claude-BugHunter & Playwright E2E toàn hệ thống. | Tầng 3 (Claude) + Tầng 1 (CI) | Restore sạch 100% dữ liệu & `verify-chain = VALID`; `0` lỗ hổng High/Critical; toàn bộ cổng `cargo test`, `npm run build`, `supabase db reset` + `pgTAP`, Playwright xanh tuyệt đối. |
