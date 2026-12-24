# BÁO CÁO TỔNG NGHIỆM THU GO-LIVE — CỔNG CUỐI `GATE-P5` (`AGY`)

- **Dự án:** VIETQORA `v3.0-RS` (`E:\HUNG\Newapp\vietqora`, nhánh `feat/v3-rs-architecture`, nền `HEAD 9429fdd` + bộ vá HIV 8 ngăn & `GATE-P5` test suite)
- **Thời điểm nghiệm thu:** `2026-12-24 (+07)`
- **Bối cảnh 2 vòng:** Claude Code (Vòng 1) đã khởi tạo phần khung `deny.toml`, `proptest`/`insta` và smoke test trước khi bị ngắt kết nối proxy (`401 API key required`). Antigravity (`AGY`) đã tiếp quản hoàn thiện toàn bộ các hạng mục còn thiếu (`axum-test`, mở rộng `proptest` + `insta`, lưu vĩnh viễn bộ Playwright E2E `web/e2e/*.e2e.mjs`, lưu bộ test tải `deploy/loadtest/{oha,k6}` có khóa chống chạy production) và chạy **100% kiểm chứng thực chiến trên cụm thật (PostgreSQL 17 Docker + S3 + `vietqora-api` + Vite + Chromium)**.
- **Kế hoạch tham chiếu:** `docs/plans/gate-p5-test-plan.md`

---

## 1. BẢNG KẾT QUẢ TỔNG HỢP 9 TẦNG KIỂM CHỨNG

| # | Cổng kiểm chứng | Lệnh thực thi thực tế | Kết quả | Bằng chứng đo đạc |
| :---: | :--- | :--- | :---: | :--- |
| 1 | **CSDL, Migrations & RLS (`M00–M36`)** | `npx -y supabase db reset --local && npx -y supabase test db` | **PASS** | **96/96** bảng `public` bật `ENABLE+FORCE RLS`; **25/25 tệp · 558/558 assertions PASS** |
| 2 | **Rust Style, Lint & Safety** | `cargo fmt --all -- --check` & `cargo clippy --workspace --all-targets -- -D warnings` | **PASS** | **0** lỗi định dạng, **0** cảnh báo toàn 9/9 crates (`#![forbid(unsafe_code)]`) |
| 3 | **Full Workspace Tests (`nextest` + `doctest`)** | `RUST_TEST_THREADS=1 cargo nextest run --workspace --test-threads=1` + `cargo test --workspace --doc` | **PASS** | **392/392 tests PASS** (63 binaries, 0 failed, 0 skipped) trên PostgreSQL 17 thật + `doctest` PASS (gồm `6/6` `proptest`/`insta` và `2/2` `axum-test`) |
| 4 | **Độ phủ mã (`cargo llvm-cov`)** | `cargo llvm-cov -p vietqora-{domain,calc-engine,reports,worker,storage,edge-bridge} --summary-only` | **PASS** | **81.00% line coverage** · **80.59% region** · **76.78% function** trên 6 crate lõi (`12,177` dòng; `ooxml.rs` 100%, `escalation.rs` 96.55%, `ics_export.rs` 95.83%, `digest.rs` 92.86%, `dedup.rs` 92.21%) |
| 5 | **Chuỗi cung ứng (`audit` + `deny`)** | `cargo audit` & `cargo deny check` | **PASS** | **0 vulnerabilities** trên 337 dependencies (`5` cảnh báo allowed không phải lỗ hổng bảo mật: `chrono` unmaintained + 4 locked yanked); **`advisories ok, bans ok, licenses ok, sources ok`** |
| 6 | **Infra & Diễn tập Phục hồi 5 chiều** | `docker compose -f deploy/docker-compose.{prod,monitoring}.yml config -q` + `backup.sh` + `restore_drill.sh` | **PASS** | Compose prod/monitoring hợp lệ; **`RESTORE_DRILL_5D_PASS`**: **5/5 chiều** (`96/96` bảng, `11` tệp S3 SHA-256, `96/96` FORCE RLS, `440` audit rows + `3/3` trigger, `7/7` bảng Auth) + **3/3 negative fail-closed tests** (sai khóa, lệch byte, dump hỏng) |
| 7 | **Frontend Build & Unit Tests** | `npm --prefix web run typecheck && test:unit && build` | **PASS** | `0` lỗi TypeScript, **33/33 unit tests PASS**, `vite build` xanh (`index` `126.53 kB` / gzip `39.75 kB`), `0` chuỗi `Zero-PII` hiển thị trên UI |
| 8 | **Playwright E2E Lưu Repo (0 Token)** | `npm --prefix web run test:e2e` (`web/e2e/01..04.e2e.mjs`) | **PASS** | **4/4 bộ E2E PASS** (62.3s) trên 3 vai trò (`LABA-ADM`, `LABA-KTV`, `LABA-VWR`) × Desktop `1440×900` & Mobile `375×812`: **0** `console.error`, **0** `pageerror`, **0** HTTP `5xx`, **0 px** tràn ngang |
| 9 | **Kiểm thử Tải Local/Staging (`oha` + `k6`)** | `deploy/loadtest/oha_quick.sh` + `k6 run deploy/loadtest/k6_staging_flows.js` (trên `127.0.0.1:3000`, dữ liệu giả) | **PASS** | **`oha /health`**: `1,935.80 req/s`, `100%` HTTP 200 (`19,354` req), `p95 = 9.69 ms` · **`k6` đa bước có auth**: `1,033` req (`1,206/1,206` checks), `0.00%` lỗi, **`p95 = 58.53 ms`** (`< 300ms`) · **API Peak RSS = `53.1 MB`** |

---

## 2. XÁC MINH CÁC ĐIỂM LƯU Ý TỪ VÒNG 1 (CLAUDE CODE)

1. **Lỗi concurrency MFA ở một lượt `nextest` cũ của Claude Code:**
   - **Nguyên nhân:** Chạy `cargo nextest` song song nhiều tiến trình trên cùng tập tài khoản seed PostgreSQL (`LABA-*`) khiến các test Auth tranh chấp cùng bộ đếm khóa/phiên người dùng.
   - **Kết quả xác minh:** Khi chạy đúng chuẩn tuần tự DB (`RUST_TEST_THREADS=1 cargo nextest run --workspace --test-threads=1` theo `CLAUDE.md §5.2`), toàn bộ **392/392 test PASS 100%**, không lỗi bất kỳ test MFA/Auth nào.
2. **Cảnh báo `license = "Proprietary"` trong `cargo deny check`:**
   - Đã được xử lý chuẩn bằng `[licenses.private] ignore = true` trong `deny.toml` (các crate workspace là `publish = false`). Kết quả cuối: `advisories ok, bans ok, licenses ok, sources ok` (exit code 0).
3. **Lỗi thiếu native Rollup khi chạy `npm run build` trong WSL2:**
   - Đúng theo `CLAUDE.md §1` & `AGENTS.md §3`: `web/` dùng `node_modules` Windows nên chạy trực tiếp bằng PowerShell (`npm --prefix web run build`) — đã xác nhận PASS 100%.

---

## 3. PHÁT HIỆN & GHI NHẬN TỒN ĐỌNG (LOW / INFO — KHÔNG CHẶN GO-LIVE)

- **CRITICAL:** `0`
- **HIGH:** `0`
- **MEDIUM:** `0`
- **LOW / INFO (theo dõi hậu phát hành):**
  1. `RUSTSEC-2026-0543` (`chrono 0.4.45` unmaintained, không có lỗ hổng bảo mật) và 4 phiên bản locked yanked (`pin-project-lite 0.2.18`, `serde/serde_core/serde_derive 1.0.229`): đã ghi rõ lý do trong `deny.toml`; theo dõi nâng cấp cùng chu kỳ SQLx tiếp theo.
  2. Độ phủ `--lib` của `vietqora-api` là `11.37%` khi chỉ chạy `--lib` đơn lẻ vì đa số hành vi HTTP/RLS của API được phủ bởi 20+ bộ integration tests trên PostgreSQL thật (`tests/*.rs`, `392/392 PASS`); một số module phụ trợ (`vietqora-storage/src/client.rs`, `vietqora-worker/src/backup_plan.rs`) có thể nâng thêm unit coverage ở bản bảo trì `v3.1`.
  3. Bundle frontend có 2 chunk lazy > 500 kB là `echarts` (`577.53 kB` / gzip `191.21 kB`) và `simulation3dScene` Three.js (`647.44 kB` / gzip `163.11 kB`), cả hai đã tách lazy-load riêng nên không ảnh hưởng tải trang đầu (`index` `39.75 kB` gzip).

---

## 4. TỆP KIỂM THỬ BỀN VỮNG ĐÃ LƯU VÀO REPO (CHẠY LẠI 0 TOKEN)

- `deny.toml` — chính sách kiểm tra lỗ hổng, giấy phép, nguồn crate (`cargo deny check`).
- `docs/plans/gate-p5-test-plan.md` — kế hoạch kiểm thử tổng thể 6 nhóm luồng trọng yếu F1–F6.
- `crates/vietqora-calc-engine/tests/proptest_invariants.rs` — kiểm thử bất biến `proptest` (IQC limits, Westgard 12 luật, BI Pearson) & snapshot `insta` (`2429-BYT`, `ExecutiveQis` ẩn tài chính).
- `crates/vietqora-api/tests/axum_test_smoke.rs` — kiểm thử hợp đồng HTTP/Security Headers/Auth `401`/Body `413` với `axum-test 18.7`.
- `web/e2e/{helpers,01-auth-rbac,02-clinical-ops,03-dossiers-sop,04-ai-bi-knowledge}.e2e.mjs` — chạy lại toàn bộ bằng `npm --prefix web run test:e2e`.
- `deploy/loadtest/{README.md,oha_quick.sh,k6_staging_flows.js}` — chỉ chạy trên local/staging dữ liệu giả (có fail-closed guard chặn non-localhost).

---

## 5. KẾT LUẬN CỔNG CUỐI `GATE-P5`

> **KẾT LUẬN: `GO` — ĐỦ ĐIỀU KIỆN GO-LIVE & GẮN TAG `v3.0-release`.**
>
> Toàn bộ 9 tầng nghiệm thu đều đạt 100% (`0 Critical`, `0 High`, `0 Medium`), 96/96 bảng `FORCE RLS`, `25/25` pgTAP (`558/558`), `392/392` Rust tests trên Postgres thật, `5/5` chiều Restore Drill + `3/3` negative tests, `33/33` FE unit tests, `4/4` bộ Playwright E2E lưu repo (`0` lỗi / `0px` tràn ngang), `k6` `p95 = 58.53 ms` (`0%` lỗi) và `API RSS = 53.1 MB`.
