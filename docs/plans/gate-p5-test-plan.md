# KẾ HOẠCH KIỂM THỬ TỔNG THỂ CỔNG CUỐI `GATE-P5` — VIETQORA `v3.0-RS`

- **Mục tiêu:** Tổng nghiệm thu Go-Live toàn hệ thống (`9` Rust crates · `M00–M36` `96` bảng `FORCE RLS` · `25` tệp `pgTAP` · `17` phân hệ Frontend React 19 · Infra 1 VPS + Restore Drill 5 chiều) trước khi gắn tag **`v3.0-release`**.
- **Quy trình 2 vòng độc lập bắt buộc:**
  1. **Vòng 1 — Claude Code:** Dùng toàn bộ skill & plugin đã cài (`rust-analyzer-lsp`, `design-testing-strategy`, `test-coverage`, `security-auditor`, `bug-hunter`, `code-reviewer`, `hunt-*`, `a11y-debugging`, `chrome-devtools`, `verification-before-completion`), bổ sung test thiếu (`proptest`/`insta`/`axum-test`, bộ Playwright E2E lưu vĩnh viễn trong repo, bộ `k6`/`oha` local-staging), chạy các cổng trong phạm vi cho phép và xuất **`GATE_P5_CLAUDE.md`**.
  2. **Vòng 2 — Antigravity (`AGY`):** Chạy lại độc lập toàn bộ 100% cổng trên cụm thật (Docker Supabase `25/25` pgTAP, full `nextest` + `cargo test --doc` + `llvm-cov` + `audit` + `deny`, Restore Drill 5 chiều, chạy thật bộ Playwright E2E đã lưu trong repo + Chrome DevTools a11y/perf, chạy thật `k6` & `oha` trên local staging dữ liệu giả), đối chiếu `GATE_P5_CLAUDE.md`, vá mọi lỗi thật còn sót, xuất **`GATE_P5_AGY.md`** và chốt Go-Live `v3.0-release`.
- **Luật thép bất biến:**
  > **Sau mỗi lần sửa, chạy `fmt`, `clippy`, `nextest` (kèm `cargo test --doc`). Không xóa hoặc nới lỏng test để cho qua; test lỗi thì báo nguyên nhân trước.**
  > **Test tải (`k6` / `oha`) chỉ chạy trên `127.0.0.1` / staging với dữ liệu giả, tuyệt đối không chạy trên bản thật.**

---

## 1. DANH MỤC 6 NHÓM LUỒNG TRỌNG YẾU CẦN KIỂM THỬ

| Nhóm | Luồng trọng yếu | Mức độ rủi ro (`Criticality`) | Phân hệ / Bề mặt liên quan |
| :---: | :--- | :---: | :--- |
| **F1** | **Đăng nhập, 2FA, Auto-Lock & Quản lý phiên** | `HIGH` | Email/Mã NV login, khóa 5/11 lần, TOTP 2FA setup+verify+lockout, Auto-Lock 30p & unlock giữ form dở, Logout thu hồi GoTrue + `auth_revoked_tokens`, `Super Lab Switcher`. |
| **F2** | **Phân quyền 2 lớp, Scoped Permissions & Cô lập Đa Lab** | `HIGH` | 6 vai trò RBAC (`SUPER_ADMIN`..`VIEWER`), 7 cờ nhạy cảm (`permission_flags`), 12 ngăn 2429 (`iso2429_chapters`), **8 ngăn HIV (`hiv_drawers: N1..N8`)**, `/documents`, `validation_guide_editor`, 6 Tri thức, khóa chỉ đọc 2 lớp `VIEWER`, `TenantTx` + `96/96` bảng `FORCE RLS`. |
| **F3** | **Nhập liệu & Tính toán Chuyên môn Lõi** | `HIGH` | `MOD-003` IQC (12 luật Westgard + `7T`, Six Sigma, Hard-Lock & mở khóa khẩn cấp), `MOD-011` EQA (ISO 13528, phân công, loại `VOID`, CAPA link), `MOD-002` XNGTSD (22 chuẩn CLSI/ISO, chốt SHA-256 mở khóa Lô Kho FEFO), `MOD-014` Thiết bị/Kho FEFO/Mua sắm, `MOD-012` CAPA, `MOD-013` Edge Bridge & Zero-PII 2 chiều. |
| **F4** | **Tủ Hồ sơ 2429-BYT, Tủ HIV Chiến Lược III & Quản lý SOP** | `HIGH` | `/iso-2429` (12 ngăn, 169 tiêu chí/226 tiểu mục, gộp minh chứng đa tiêu chí, Export/Import Excel 16 sheet + ZIP 12 thư mục, khóa SHA-256), `/hiv-dossier` (8 ngăn, Chiến Lược III SP1–SP3, hộp lưu `-20°C` đa kích thước, 13 Biểu Mẫu `.docx`, khóa SHA-256, XLSX/ZIP), `/documents` (`Obsolete Lock`, Controlled Copy cho `VIEWER`, ký nhận ACK, AI Reindex `pgvector`). |
| **F5** | **Vận hành Trợ lý AI, Cảnh báo 6 nguồn, BI & Tri thức** | `MEDIUM-HIGH` | `/calendar` + Chuông SSE 6 nguồn + `.ics` + bàn giao ca + kế hoạch năm, `/dashboard` (Role-Adaptive `< 150ms`, ẩn VNĐ với `VIEWER`), `/reports` (6 trụ cột BI, Management Review Pack, Multi-Lab), 6 trang Tri thức (`/slides`..`/articles`, 3D WebGL), `MOD-AI` (10 tools + `SOP_RAG` + IM/MCP + Cấu hình AI theo Lab `M36`: `SYSTEM_DEFAULT`/`DISABLED`/`LAB_API_KEY` AES-256-GCM/`OPENROUTER_OAUTH` PKCE). |
| **F6** | **An toàn Chuỗi cung ứng, Hạ tầng, Phục hồi & Chịu tải** | `HIGH` | `cargo audit`, `cargo deny check`, `25/25` pgTAP (`558` assertions), `Restore Drill` 5 chiều + 3 negative tests, `docker-compose.prod.yml` / `monitoring.yml` config check, test tải `oha` + `k6` nhiều bước trên local staging dữ liệu giả. |

---

## 2. MA TRẬN CHIẾN LƯỢC KIỂM THỬ (`design-testing-strategy` — 7 Decision Gates)

### 2.1. Động cơ Tính toán & Parser Thuần Rust (`vietqora-calc-engine`, `vietqora-reports`, `vietqora-domain::pii`, `vietqora-edge-bridge::scrubber`)

```yaml
test_strategy:
  artifact: "crates/{vietqora-calc-engine,vietqora-reports,vietqora-domain,vietqora-edge-bridge}"
  rationale: "Clinical statistics (Westgard, ISO 13528, 22 CLSI/ISO protocols, BI, 2429 scorer), pure-Rust OOXML/PDF/ZIP parsers, and Zero-PII scrubbers operate on unbounded numeric/text domains with strict regulatory accuracy and zero-panic invariants."
  criticality: "HIGH"

  selected_types:
    - rationale: "Pure computation, parsers, and scrubbers contain dense branching and IEEE 754 edge cases (NaN/Inf, BVA boundaries, formula injection)."
      type: "unit"
      size: "small"
      framework: "cargo-nextest + cargo test --doc"
      dependencies: []
      gate: "Gate 1"
    - rationale: "Unbounded numeric ranges (IQC/EQA/CLSI/BI) and arbitrary UTF-8/HL7/ASTM/XML strings have stable invariants (no panic, finite clamping, Zero-PII idempotency, ZIP/XLSX round-trip)."
      type: "property-based"
      size: "small"
      framework: "proptest"
      dependencies: ["proptest (dev-dependency)"]
      gate: "Gate 6"
    - rationale: "Canonical JSON snapshots for 2429-BYT scorer, BI QIs, and DOCX/XLSX XML structure prevent unintended drift across refactors."
      type: "unit"
      size: "small"
      framework: "insta (snapshot testing)"
      dependencies: ["insta (dev-dependency)"]
      gate: "Gate 1"

  rejected_types:
    - reason: "Pure crates have zero DB/HTTP I/O; adding Postgres containers adds zero fidelity (Strategic Skip Heuristic)."
      type: "integration"
    - reason: "No UI surface — Gate 3 OFF."
      type: "component"
    - reason: "No UI surface — Gate 3 OFF."
      type: "e2e"
    - reason: "Internal workspace libraries compiled together — Gate 4 OFF."
      type: "contract"
    - reason: "Non-deployable library crates — Gate 5 OFF."
      type: "smoke"

  deliberately_skipped:
    - why: "Fuzzing multi-gigabyte archives exceeds local CI budget; bounded 2–10 MiB guard tests already cover zip-bomb limits."
      what: "Unbounded libFuzzer corpus runs beyond 10 MiB"
```

### 2.2. Backend API, Bảo mật, RLS & Storage (`vietqora-api`, `vietqora-db`, `supabase/`)

```yaml
test_strategy:
  artifact: "crates/vietqora-api + supabase/migrations (M00-M36)"
  rationale: "Handles authentication, multi-tenant FORCE RLS isolation across 96 tables, 2-layer RBAC + scoped permissions, immutable SHA-256 locks, and 2-step S3 uploads."
  criticality: "HIGH"

  selected_types:
    - rationale: "JWT/JWKS verification, TOTP RFC 6238, AES-GCM AAD isolation, SSRF guards, rate limiter, and RBAC helpers are pure logic."
      type: "unit"
      size: "small"
      framework: "cargo-nextest + cargo test --doc"
      dependencies: []
      gate: "Gate 1"
    - rationale: "Real PostgreSQL 17 FORCE RLS, pgTAP (25 files / 558 assertions), S3 presign/commit, and HTTP route security cannot be faithfully mocked."
      type: "integration"
      size: "medium"
      framework: "cargo-nextest (--test-threads=1) + axum-test + pgTAP"
      dependencies: ["Local Supabase PostgreSQL 17 + S3 (127.0.0.1:54321/54322)", "axum-test (dev-dependency)"]
      gate: "Gate 2"
    - rationale: "Deployable HTTP API needs post-start health, auth, dashboard SLA, and concurrency verification on local staging."
      type: "smoke"
      size: "large"
      framework: "oha + k6 (local/staging fake data only)"
      dependencies: ["Local vietqora-api on 127.0.0.1:3000 with seeded fake labs"]
      gate: "Gate 5"

  rejected_types:
    - reason: "No UI surface in backend crate — Gate 3 OFF."
      type: "component"
    - reason: "Browser E2E is owned by the web SPA suite — Gate 3 OFF."
      type: "e2e"
    - reason: "Single-repo SPA + API deployed together in one release — Gate 4 OFF (Strategic Skip Heuristic)."
      type: "contract"
    - reason: "HTTP handlers delegate heavy parsing/math to domain & calc-engine where Gate 6 is ON — Gate 6 OFF for thin route glue."
      type: "property-based"

  deliberately_skipped:
    - why: "Production traffic load testing is forbidden by policy; load tests run strictly against 127.0.0.1 staging with synthetic seeded data."
      what: "Load testing against any production or external endpoint"
```

### 2.3. Frontend SPA & Trải nghiệm 3 Vai trò (`web/src/**`)

```yaml
test_strategy:
  artifact: "web/src/features/* (17 features) + web/src/layouts/AppShell.tsx"
  rationale: "Clinical multi-role web UI serving LAB_ADMIN, LAB_STAFF, and VIEWER across Desktop (1440x900) and Mobile (375x812) with strict a11y, zero console/network errors, and 0px horizontal overflow."
  criticality: "HIGH"

  selected_types:
    - rationale: "Pure client validators, PKCE S256 helpers, Zero-PII detectors, RBAC permission helpers, and formula/HTML escapers contain critical logic."
      type: "unit"
      size: "small"
      framework: "node --test"
      dependencies: []
      gate: "Gate 1"
    - rationale: "Critical user-facing flows (login, RBAC 3 roles, IQC/EQA/Validation/2429/HIV/SOP/AI Settings) must be verified end-to-end in real Chromium and persisted in repo for zero-token re-runs."
      type: "e2e"
      size: "large"
      framework: "Playwright (web/playwright.config.ts + web/e2e/*.spec.ts) + Chrome DevTools MCP (a11y/perf)"
      dependencies: ["Local Vite :5173 + vietqora-api :3000 + Supabase :54321"]
      gate: "Gate 3"
    - rationale: "Post-build production bundle check verifies zero broken chunks and zero runtime errors on key routes."
      type: "smoke"
      size: "large"
      framework: "Playwright smoke tag (@smoke)"
      dependencies: ["Built SPA + live local API"]
      gate: "Gate 5"

  rejected_types:
    - reason: "API/DB integration is owned by Rust integration tests — Gate 2 OFF."
      type: "integration"
    - reason: "SPA deploys together with vietqora-api — Gate 4 OFF."
      type: "contract"
    - reason: "Bounded UI inputs are adequately covered by unit EP+BVA — Gate 6 OFF."
      type: "property-based"

  deliberately_skipped:
    - why: "Legacy IE11/Edge Legacy browsers are unsupported; target is modern Chromium/Edge/Safari/Firefox."
      what: "Legacy browser compatibility matrix"
```

---

## 3. DANH SÁCH TEST CASES BẮT BUỘC (`Test Cases to Cover`)

### AC-1: Đăng nhập, khóa 5/11, 2FA TOTP & Auto-Lock
- `[integration]` Login rejects invalid credentials and locks account at BVA attempt 5 (1 min) and attempt 11 (30 min)
- `[integration]` TOTP setup activation counts failed codes against the 5/11 lockout store
- `[integration]` Logout revokes token in `auth_revoked_tokens` and rejects subsequent requests with 401
- `[e2e]` User logs in with `LABA-ADM`, locks screen, unlocks with password, and retains route state (`web/e2e/01-auth-rbac.spec.ts`)

### AC-2: Phân quyền 2 lớp, Scoped Permissions (12 ngăn 2429 + 8 ngăn HIV) & Cô lập Đa Lab
- `[unit]` `ScopedPermissions::can_edit_hiv_drawer` rejects 0 and 9 [BVA: B-1/B+1] and accepts 1 and 8 [BVA: B]
- `[integration]` `LABA-KTV` granted `hiv_drawers: [4]` updates HIV item `4.1` (200), is blocked on `1.1` (403), and is blocked on cabinet lock (403)
- `[integration]` `LABB-ADM` cannot read or mutate Lab A records across all 96 FORCE RLS tables (25/25 pgTAP)
- `[e2e]` `LABA-ADM` toggles HIV drawer `N4` for `LABA-KTV` on `/system-admin`, sees `1/8 ngăn HIV`, and restores cleanly (`web/e2e/01-auth-rbac.spec.ts`)
- `[e2e]` `LABA-KTV` and `LABA-VWR` see `AccessDeniedCard` without technical IT codes on `/system-admin?tab=ai` and zero mobile horizontal overflow at 375px (`web/e2e/01-auth-rbac.spec.ts`)

### AC-3: Nhập liệu & Tính toán Cốt lõi (IQC, EQA, XNGTSD 22 chuẩn, Kho FEFO, CAPA, LIS)
- `[property-based]` Westgard evaluator never panics and returns deterministic rule flags for arbitrary finite `f64` control series
- `[property-based]` Zero-PII scrubber catches HL7 `PID`/`P`/`PD1`/`NK1`/`GT1`/`IN1` case-insensitively and 10–12 digit VN ID/phone patterns across arbitrary UTF-8 strings
- `[unit]` Snapshot (`insta`) verifies canonical 2429-BYT score summary and BI Executive QIs JSON structure
- `[integration]` EQA rejects direct `LOCKED`/`VOID` insert, excludes `VOID` from BI QIs, and exports valid OOXML `.docx`
- `[e2e]` Core clinical pages (`/dashboard`, `/iqc`, `/eqa`, `/validation`, `/capa`, `/equipment-inventory`, `/catalogs`, `/lis-bridge`) render cleanly for 3 roles with 0 console/network errors (`web/e2e/02-clinical-ops.spec.ts`)

### AC-4: Tủ 2429-BYT, Tủ HIV Chiến Lược III & Quản lý SOP (`/documents`)
- `[property-based]` Pure-Rust ZIP/XLSX reader and SOP DOCX/PDF extractor reject malformed/oversized/XXE inputs without panicking
- `[e2e]` `/iso-2429` displays 12 chapters, 226 sub-items, grouped evidence rows, and exports Excel/ZIP cleanly (`web/e2e/03-dossiers-sop.spec.ts`)
- `[e2e]` `/hiv-dossier` displays `Chiến Lược III` and `Biểu Mẫu` tabs with 0 visible `Zero-PII` strings, creates a custom `9×9` `-20°C` box, and renders 81 slots (`web/e2e/03-dossiers-sop.spec.ts`)
- `[e2e]` `/documents` enforces `VIEWER` Controlled Copy read-only view and hides `Lập chỉ mục AI` from non-editors (`web/e2e/03-dossiers-sop.spec.ts`)

### AC-5: Cấu hình Trợ lý AI theo Lab (`M36`), Cảnh báo SSE, BI & Tri thức
- `[integration]` `PUT /api/v1/assistant/settings` encrypts BYOK key with AES-256-GCM AAD, hides raw key in response and `audit_logs`, blocks SSRF (422), and saves `DISABLED` cleanly even with empty model/URL
- `[e2e]` `LABA-ADM` opens `/system-admin?tab=ai` from `AssistantDrawer` gear shortcut, saves BYOK OpenRouter key (sees masked `sk-o…1234`, raw secret absent), saves `DISABLED`, and restores `SYSTEM_DEFAULT` (`web/e2e/04-ai-bi-knowledge.spec.ts`)
- `[e2e]` `/calendar`, `/reports`, and 6 knowledge pages (`/slides`..`/articles`) load cleanly across Desktop 1440px and Mobile 375px with 0 console/pageerror (`web/e2e/04-ai-bi-knowledge.spec.ts`)

### AC-6: Chuỗi cung ứng, Restore Drill 5 chiều & Kiểm thử Tải (`k6` / `oha` — Local/Staging Only)
- `[smoke]` `cargo audit` (0 high/critical vulns) and `cargo deny check` (advisories/bans/licenses/sources pass per `deny.toml`)
- `[smoke]` `cargo llvm-cov --workspace --summary-only` reports line/function coverage per crate and highlights uncovered risk paths
- `[smoke]` `deploy/scripts/restore_drill.sh` passes 5/5 dimensions + 3/3 negative fail-closed checks on real PostgreSQL 17
- `[smoke]` `oha` quick benchmark against `127.0.0.1:3000/health` and `/api/v1/dashboard/summary` confirms p95 < 150ms, 0 5xx
- `[smoke]` `k6 run deploy/loadtest/k6_staging_flows.js` executes multi-step staging scenario (login → dashboard → IQC/EQA/HIV/2429 read → assistant status) against `127.0.0.1:3000` with fake seeded users, verifying p95 < 300ms and error rate < 1%

---

## 4. CẤU TRÚC TỆP KIỂM THỬ LƯU VĨNH VIỄN TRONG REPO (CHẠY LẠI 0 TOKEN)

```text
vietqora/
├── deny.toml                                # Cấu hình cargo-deny (licenses, advisories, bans, sources)
├── docs/plans/gate-p5-test-plan.md          # Tài liệu kế hoạch kiểm thử chuẩn GATE-P5 (tệp này)
├── crates/vietqora-calc-engine/tests/
│   └── proptest_invariants.rs               # Property-based tests (proptest) + snapshot (insta)
├── crates/vietqora-api/tests/
│   └── axum_test_smoke.rs                   # HTTP contract/auth smoke tests với axum-test
├── web/
│   ├── playwright.config.ts                 # Cấu hình Playwright cố định (Desktop 1440 + Mobile 375)
│   └── e2e/
│       ├── helpers.ts                       # Helper đăng nhập & kiểm tra console/overflow dùng chung
│       ├── 01-auth-rbac.spec.ts             # Đăng nhập, Auto-Lock, phân quyền 2 lớp + 8 ngăn HIV
│       ├── 02-clinical-ops.spec.ts          # Dashboard, IQC, EQA, Validation, CAPA, Kho, LIS
│       ├── 03-dossiers-sop.spec.ts          # Tủ 2429-BYT, Tủ HIV CL3 (hộp 9×9), Tài liệu SOP
│       └── 04-ai-bi-knowledge.spec.ts       # Cấu hình AI Lab (BYOK/DISABLED), Lịch SSE, BI, 6 Tri thức
└── deploy/loadtest/
    ├── README.md                            # Cảnh báo cứng CHỈ CHẠY TRÊN LOCAL/STAGING DỮ LIỆU GIẢ
    ├── oha_quick.sh                         # Benchmark nhanh /health & /dashboard/summary (local)
    └── k6_staging_flows.js                  # Kịch bản k6 nhiều bước (chặn cứng nếu target != localhost/staging)
```
