# VIETQORA v3.0-RS — Go-Live Verification Sign-Off (AGY)

- **Ngày kiểm định:** 2026-12-26 (+07)
- **Nhánh / Commit:** `feat/v3-rs-architecture` · HEAD `95fdf58` (`chore(deploy,security): harden Go-Live stack (CIDR proxy, S3 public endpoint, TLS/CSP, GoTrue, monitoring) and stabilize 404/404 tests`)
- **Mục tiêu:** Đóng toàn bộ 4 cổng runtime mà phiên chỉ-đọc bên WSL2 của Claude Code ([GO_LIVE_VERIFICATION_CLAUDE.md](GO_LIVE_VERIFICATION_CLAUDE.md)) đánh `BLOCKED` do giới hạn môi trường, và chốt quyết định phát hành Pilot / Production.
- **Kết luận cuối cùng:** **GO (Sẵn sàng triển khai Pilot / Production theo [GO_LIVE_RUNBOOK.md](GO_LIVE_RUNBOOK.md))**

---

## 1. Bảng tổng hợp toàn bộ cổng kiểm định trên HEAD `95fdf58`

| Cổng kiểm định | Nguồn xác minh | Trạng thái | Bằng chứng thực tế |
|---|---|---|---|
| `cargo fmt --all -- --check` | Claude + AGY | **PASS** | Exit 0 |
| `cargo clippy --workspace --all-targets -- -D warnings` | Claude + AGY | **PASS** | Exit 0 · `0 warnings` |
| `cargo nextest run --workspace --test-threads=1` | Claude + AGY | **PASS** | **404/404 PASS**, `0` failed, `0` skipped |
| `cargo test --workspace --doc` | Claude + AGY | **PASS** | Exit 0 |
| `cargo audit` & `cargo deny check` | Claude | **PASS / WARN** | `0 CVE`; `cargo deny` 4/4 policy ok (`advisories`, `bans`, `licenses`, `sources`). Cảnh báo chấp nhận có theo dõi: `chrono 0.4.45` (`RUSTSEC-2026-0543` unmaintained, chưa có bản nâng cấp upstream) và duplicate transitive crates. |
| Deploy scripts (`bash -n`) & 3 Docker Compose configs (`prod`, `cloud`, `monitoring`) | Claude + AGY | **PASS** | 4/4 script & 3/3 compose `config --quiet` exit 0; không còn `docker.sock`, có `user:` non-root, `mem_limit`/`cpus`/`pids_limit`, `healthcheck`, `env_file.required: true`, TLS 1.2/1.3 + HSTS + CSP + S3 SigV4. |
| **DB Migrations (`M00–M36`) & FORCE RLS** | **AGY (Runtime)** | **PASS** | `supabase db reset` áp dụng sạch 39 tệp migration; truy vấn `pg_tables`/`pg_class` xác nhận **`96/96` bảng `public` bật `ENABLE + FORCE ROW LEVEL SECURITY`**. |
| **pgTAP Suite (`supabase test db`)** | **AGY (Runtime)** | **PASS** | **`25/25` tệp · `558/558` assertions PASS** (`3s`, `Result: PASS`). |
| **Frontend `typecheck` & `test:unit` (Windows)** | **AGY (Runtime)** | **PASS** | `tsc --noEmit` exit 0 · **`37/37` unit tests PASS** (`538ms`). |
| **Frontend Production Build (Windows)** | **AGY (Runtime)** | **PASS** | `tsc -b && vite build` hoàn tất trong `29.47s` (`2,622 modules`); `web/dist` = `4,283,288 bytes` (`4.08 MB`); SHA-256 `web/dist/index.html` = `78AF46E4DEF2009AC453A09C05841A0952DAD0D4B0B8D904D9D9B6AFEFFA91BE`. |
| **API `/health` & Security Headers** | **AGY (Runtime)** | **PASS** | `HTTP/1.1 200 OK`, `database.latency_ms = 1`, đầy đủ `x-content-type-options: nosniff`, `x-frame-options: DENY`, `referrer-policy: strict-origin-when-cross-origin`. |
| **Playwright E2E (Desktop 1440×900 & Mobile 375×812)** | **AGY (Runtime)** | **PASS** | **`4/4` bộ E2E PASS** (`67.6s`): `01-auth-rbac` (`18.3s`), `02-clinical-ops` (`16.7s`), `03-dossiers-sop` (`18.6s`), `04-ai-bi-knowledge` (`13.5s`); `0` console error, `0` pageerror, `0` HTTP 5xx, `0px` tràn ngang, `0` chữ `Zero-PII` hiển thị. |
| **Load Test `oha` (`/health`, 10s, 20 conns)** | **AGY (Runtime)** | **PASS** | **`3,280.58 req/s`** (`32,800` responses HTTP 200, `100.00%` thành công), `p50 = 5.77 ms`, `p95 = 8.99 ms`, `p99 = 11.50 ms`. |
| **Load Test `k6` (`deploy/loadtest/k6_staging_flows.js`, 6 VUs, 20s)** | **AGY (Runtime)** | **PASS** | **`1,165` requests · `0.00%` lỗi · `1,360/1,360` checks PASS (100%)** (`login + health + dashboard + EQA + ISO 2429 + HIV Dossier + Assistant status`), `med = 11.84 ms`, **`p95 = 27.34 ms`** (ngưỡng `< 300 ms`). |
| **API Memory Footprint (RSS)** | **AGY (Runtime)** | **PASS** | Trước tải: `59.73 MB` (`61,160 KB`) · Sau `33,965` requests (`oha + k6`): `62.67 MB` (`64,176 KB`) — tăng `+2.94 MB`, không rò rỉ bộ nhớ. |

---

## 2. Đối chiếu khép kín các điều kiện từ [GO_LIVE_VERIFICATION_CLAUDE.md](GO_LIVE_VERIFICATION_CLAUDE.md)

| Điều kiện tiên quyết của Claude (§5) | Trạng thái sau phiên xác minh này |
|---|---|
| 1. Build frontend thành công và lưu artifact/hash | **ĐÃ ĐÓNG** (`web/dist` = `4.08 MB`, SHA-256 `index.html` đã ghi nhận) |
| 2. Chạy DB reset/pgTAP xác nhận RLS/Zero-PII/revoke/audit | **ĐÃ ĐÓNG** (`96/96` bảng FORCE RLS · `25/25` pgTAP · `558/558` assertions PASS) |
| 3. Khởi động runtime và kiểm tra `/health` + API flows | **ĐÃ ĐÓNG** (`200 OK`, `database.latency_ms = 1`, `k6` `1,360/1,360` checks PASS) |
| 4. Chạy Playwright E2E desktop/mobile 3 vai trò | **ĐÃ ĐÓNG** (`4/4` bộ PASS, `0` lỗi, `0px` overflow) |
| 5. Xử lý/ghi nhận `cargo audit` warning & duplicate deps | **ĐÃ GHI NHẬN** (`0 CVE`; `chrono` unmaintained chưa có bản vá upstream, theo dõi định kỳ) |

---

## 3. Quyết định cuối cùng & Khuyến nghị Go-Live

- **Quyết định:** **GO** cho **Pilot (1 Phòng Xét nghiệm chạy song song 1–2 tuần)** và triển khai Production theo đúng trình tự tại [GO_LIVE_RUNBOOK.md](GO_LIVE_RUNBOOK.md).
- **Lưu ý thực thi trên VPS thật (Ngày 0):**
  1. Không chạy `supabase/seed.sql`; chỉ dùng `deploy/scripts/init_prod.sh`.
  2. Sinh khóa ngẫu nhiên mạnh (`openssl rand -hex 32`) cho `TOTP_ENC_KEY`, `BACKUP_ENC_KEY`, `GOTRUE_JWT_SECRET`; đặt `chmod 600 deploy/.env.prod`.
  3. Nếu dùng Phương án A (1-VPS tự host có `gotrue`), đảm bảo mật khẩu role `supabase_auth_admin` khớp `POSTGRES_PASSWORD` ngay khi khởi tạo container DB.
  4. Bật TLS 443 (`fullchain.pem`/`privkey.pem` cho cả domain chính và `s3.<domain>` nếu tự host MinIO), cài `install_backup_cron.sh`, chạy thử `restore_drill.sh` 1 lần trên VPS thật, và bật **TOTP 2FA** cho tài khoản `SUPER_ADMIN` đầu tiên trước khi mở cho các Lab sử dụng.
