# Backup, Restore Drill 5 chiều và GATE-P5

## 1. Backup 02:00 — Chi tiết kỹ thuật

### 1.1. Job `vietqora-worker::backup::daily_0200` (idempotent, cron `0 2 * * *`)

| Bước | Công cụ / Lệnh | Output | Kiểm soát |
|---|---|---|---|
| **1.1 PG Dump** | `pg_dump --format=custom --no-owner --no-privileges --dbname=$DATABASE_URL --file=/tmp/backup_${DATE}.dump` | `backup_YYYYMMDD.dump` (custom format) | `pg_restore --list` kiểm tra schema/table count. |
| **1.2 Migration Manifest** | `sqlx migrate list --source supabase/migrations` → JSON | `migrations_manifest.json` (checksum, name, applied_at) | So khớp với `M00`–`M31` đã apply. |
| **1.3 S3 Object Manifest** | `aws s3api list-objects-v2 --bucket vietqora-vault --prefix ${tenant_id}/ --query 'Contents[].{Key:Key,Size:Size,ETag:ETag,LastModified:LastModified}'` | `s3_manifest_${tenant_id}.json` | Chỉ object `status='COMMITTED'` (`evidence_files`). |
| **1.4 Audit + Cabinet Snapshot** | `COPY (SELECT * FROM audit_logs WHERE tenant_id=$tid ORDER BY id) TO '/tmp/audit_${tid}.csv' HEADER CSV` + `COPY (SELECT * FROM iso2429_cabinets WHERE tenant_id=$tid AND status='LOCKED') TO '/tmp/cabinet_snapshot_${tid}.json'` | `audit_${tid}.csv`, `cabinet_snapshot_${tid}.json` | `verify-chain` trước khi nén. |
| **1.5 Nén & Mã hóa** | `tar -czf /tmp/bundle_${DATE}.tar.gz backup_${DATE}.dump migrations_manifest.json s3_manifest_*.json audit_*.csv cabinet_snapshot_*.json` → `openssl enc -aes-256-gcm -K $ENC_KEY -iv $IV -in /tmp/bundle_${DATE}.tar.gz -out /tmp/bundle_${DATE}.tar.gz.enc` | `bundle_YYYYMMDD.tar.gz.enc` | Sinh `SHA-256` file `.enc` → `bundle_${DATE}.sha256`. |
| **1.6 Upload Cold Storage** | `aws s3 cp /tmp/bundle_${DATE}.tar.gz.enc s3://vietqora-backup-vault/${DATE}/` + `.sha256` | S3 versioned, lifecycle 30d/12m/5y | Tag `tenant_id`, `backup_date`, `sha256`. |
| **1.7 Dọn dẹp** | Xóa file tạm `/tmp/*`; giữ log job (không secret/PII). | — | Retention log 90 ngày. |

### 1.2. Key Management
- `ENC_KEY` (AES-256-GCM 32 bytes) từ `SUPABASE_VAULT` / HashiCorp Vault; rotate 90 ngày.
- `IV` ngẫu nhiên 12 bytes mỗi backup; lưu kèm trong metadata S3 object.

## 2. Restore Drill 5 chiều — Kịch bản chi tiết

### 2.1. Môi trường Restore
- Isolated PostgreSQL instance (Supabase local hoặc staging DB riêng).
- S3 bucket `vietqora-restore-test` (độc lập production).
- `vietqora-api` build từ commit hiện tại, config trỏ môi trường restore.

### 2.2. 5 Chiều kiểm chứng

| Chiều | Script kiểm tra | Pass criteria |
|---|---|---|
| **1. DB & Migration** | `pg_restore --clean --if-exists -d $RESTORE_DB /tmp/bundle.dump` → `sqlx migrate list` → `SELECT COUNT(*) FROM information_schema.tables WHERE table_schema='public'` | Đủ toàn bộ bảng `public` sau `M31` (`>= 86` bảng: `70` bảng `M00–M28` + bảng `M29` + `15` bảng `M30` + `1` bảng `M31`); migration checksum khớp `M00–M31`; FK count = kỳ vọng; row count khớp manifest. |
| **2. S3 Object** | `aws s3 sync s3://vietqora-backup-vault/${DATE}/ s3://vietqora-restore-test/ --prefix ${tenant_id}/` → `SELECT count(*) FROM evidence_files WHERE tenant_id=$tid AND status='COMMITTED'` vs S3 object count | Số lượng khớp; `sha256` tính từ S3 object (`HeadObject` + stream) = `evidence_files.sha256`; prefix đúng `tenant_id/`. |
| **3. RLS Tenant Isolation** | Chạy suite `pgTAP 02_tenant_isolation.test.sql` + `04_viewer_and_fefo_guards.test.sql` trên DB restore | Tenant A/B cách ly; `VIEWER`/`Cấp 2` bị chặn INSERT/UPDATE/DELETE nghiệp vụ; presign denial 403. |
| **4. Audit Hash Chain + Cabinet Snapshot** | `POST /api/v1/audit-logs/verify-chain` → `VALID`; `SELECT pinned_evidence_snapshot_json FROM iso2429_cabinets WHERE status='LOCKED'` → JSON parse, kiểm tra `sha256` trùng khớp `evidence_files` | Chain VALID; snapshot LOCKED không đổi dù `MULTI_YEAR` phiên bản mới (Y+1) tồn tại; `integrity_hash` cabinet khớp canonical JSON. |
| **5. Auth/JWKS/Session/Soft-lock** | 1. JWKS endpoint trả đúng key; 2. `POST /auth/login` → JWT verify; 3. `failed_login_attempts` reset sau restore; 4. `users.is_active=false` → request trả `401 ACCOUNT_DISABLED`; 5. `tenants.status='SUSPENDED'` → `403 LAB_NOT_ACTIVE`; 6. Revoked user (deleted từ `auth.users`) → `401` fail closed. | Tất cả pass; không leak session cũ. |

### 2.3. Kịch bản lỗi bắt buộc (Negative Tests)

| Kịch bản | Hành động | Kỳ vọng |
|---|---|---|
| Dump hỏng (truncated) | `dd if=/dev/zero of=bundle.dump bs=1M count=10` | Restore dừng ngay, ghi `audit_logs` `action='RESTORE_FAILED'`, `reason='dump_corrupt'` |
| Object S3 thiếu | Xóa 1 object khỏi manifest trước restore | Restore dừng, liệt kê object thiếu, `action='RESTORE_FAILED'` |
| SHA-256 sai | Sửa 1 byte object S3 sau upload | `evidence_files` đối chiếu fail, rollback, `FILE_INTEGRITY_MISMATCH` |
| Migration lệch | Apply thêm 1 migration giả sau restore | `sqlx migrate list` phát hiện drift, dừng restore |
| Tenant chéo | Thử restore tenant A vào DB tenant B | RLS chặn, row count = 0, audit `CROSS_TENANT_ATTEMPT` |
| Khóa sai (wrong key) | Dùng key cũ đã rotate | `openssl` fail decrypt, dừng sớm |
| SOP OBSOLETE | Restore có SOP `OBSOLETE` | Cấp 2/VIEWER không thấy; chunk AI `doc_status_cache='OBSOLETE'` |
| Backup chạy 2× cùng lúc | Trigger cron thủ công lần 2 khi job 1 đang chạy | Advisory lock `pg_advisory_xact_lock('backup_daily')` chặn lần 2, log `SKIPPED_CONCURRENT` |

**Fail closed:** Bất kỳ lỗi nào → dừng toàn bộ, ghi audit đỏ, không phục vụ dữ liệu nửa phục hồi.

## 3. Cargo audit và Dependency Hygiene

- Chạy **trước Go-Live**: `cargo audit --json > audit_report.json`, `cargo deny check advisories licenses bans sources` → 0 `deny`.
- **Nhóm cảnh báo đã ghi nhận từ Phase 3 (`cargo audit`):** `chrono` (unmaintained advisory — theo dõi lộ trình nâng/chuyển `jiff`/`time` hoặc risk acceptance có hạn) và các crate bị `yanked` trong `Cargo.lock` (`pin-project-lite`, `serde`, `serde_core`, `serde_derive` — chạy `cargo update` có kiểm soát trước Go-Live).
- Mỗi cảnh báo: phân loại `advisory`/`license`/`source`, quyết định `nâng pin` / `ghi risk acceptance (hạn 90 ngày)` / `thay crate`.
- **Cấm** `allowlist` vô thời hạn. Chạy lại sau mỗi `Cargo.lock` thay đổi.

## 4. GATE-P5 — Cổng nghiệm thu cuối Phase 5

| Cổng | Lệnh / Kiểm tra | Pass criteria |
|---|---|---|
| **DB/RLS** | `supabase db reset && supabase test db` *(CHỈ chạy trên DB local / DB diễn tập cô lập — tuyệt đối KHÔNG chạy `--linked` vào production)* | 100% pgTAP pass; 100% bảng `public` (`>= 86` + bảng `M29`) đều `ENABLE+FORCE RLS`; `REVOKE DELETE` trên `audit_logs`, `inv_stock_transactions`, `ai_document_chunks` và 15 bảng `M30`; Zero-PII CHECK (`lis_device_messages`, `evidence_files.s3_key`, `sample_rejection_logs`, `critical_value_logs`); mọi hàm `SECURITY DEFINER` có `SET search_path = public, pg_catalog`. |
| **Rust/Security** | `cargo fmt --all -- --check` + `cargo clippy --workspace --all-targets -- -D warnings` + `RUST_TEST_THREADS=1 cargo test --workspace -- --test-threads=1` + `cargo audit` + `cargo deny` | 0 warning; test serial pass (Postgres thật + E2E); 0 vulnerabilities; TV-2429-01..10 pass. |
| **Frontend/Bundle** | `npm --prefix web run typecheck` + `npm --prefix web run build` | 0 lỗi TS; 0 `any`/`@ts-ignore`/`@ts-expect-error`; route mới dùng `React.lazy` + `ErrorBoundary`. |
| **Playwright E2E** | `npx playwright test --project=desktop,mobile --grep @phase5` | 3 vai trò (`LAB_ADMIN`, `LAB_STAFF`, `VIEWER`) × 2 viewport (`1440×900`, `375×812`): 0 `console.error`, 0 `pageerror`, 0 Network 4xx/5xx bất thường, `scrollWidth <= innerWidth`, RBAC 3 lớp khớp. |
| **Records Regression** | Test suite chuyên biệt: `MULTI_YEAR` không duplicate S3; `ANNUAL` sinh `MISSING`; snapshot LOCK immutable; Obsolete Lock/ack/presign/RBAC/tenant isolation/PII | Mỗi record có test ghim vĩnh viễn (tên `test_regression_*`). |

> **Chỉ sau khi TẤT CẢ cổng xanh + chủ dự án/kiến trúc sư duyệt 100%** mới pilot, lập biên bản bàn giao và chốt tag `v3.0-release`. **Không commit/push/tag trong gói lập kế hoạch.**
